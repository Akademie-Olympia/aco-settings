//! Bildschirme: arrange monitors by dragging them, set resolution, scale,
//! rotation, on/off and mirroring, and how workspaces behave.
//!
//! Live data comes from `hyprctl monitors all -j`; a new layout goes to
//! `monitors.sh layout` (which validates every value and writes the Lua rules).
//! After applying, the old layout comes back unless it is confirmed within
//! 15 seconds, so a wrong mode can never leave you without a picture.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use gtk::glib;
use serde_json::{json, Value};

use crate::conf::Conf;
use crate::{sys, widgets};

const SCALES: &[f64] = &[1.0, 1.25, 1.5, 1.75, 2.0];
const ROTATIONS: &[&str] = &["Normal", "90°", "180°", "270°"];
const CONFIRM_SECONDS: u32 = 15;

#[derive(Clone, Debug)]
struct Monitor {
    name: String,
    description: String,
    mode: String,
    modes: Vec<String>,
    width: i32,
    height: i32,
    x: i32,
    y: i32,
    scale: f64,
    transform: i32,
    enabled: bool,
    mirror: Option<String>,
}

impl Monitor {
    /// Size on the desktop: rotated and divided by the scale.
    fn logical(&self) -> (i32, i32) {
        let (w, h) = if self.transform % 2 == 1 {
            (self.height, self.width)
        } else {
            (self.width, self.height)
        };
        (
            (f64::from(w) / self.scale).round() as i32,
            (f64::from(h) / self.scale).round() as i32,
        )
    }

    fn placed(&self) -> bool {
        self.enabled && self.mirror.is_none()
    }

    fn to_json(&self) -> Value {
        json!({
            "x": self.x, "y": self.y, "mode": self.mode, "scale": self.scale,
            "transform": self.transform, "disabled": !self.enabled, "mirror": self.mirror,
        })
    }
}

/// "2560x1440@59.95Hz" -> "2560x1440@59.95"
fn mode_id(raw: &str) -> String {
    raw.trim_end_matches("Hz").to_owned()
}

fn read_monitors() -> Vec<Monitor> {
    let text = sys::run("hyprctl", &["monitors", "all", "-j"]).unwrap_or_default();
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|m| {
            let width = m["width"].as_i64()? as i32;
            let height = m["height"].as_i64()? as i32;
            let rate = m["refreshRate"].as_f64().unwrap_or(60.0);
            let mut modes: Vec<String> = m["availableModes"]
                .as_array()
                .map(|a| a.iter().filter_map(|v| v.as_str()).map(mode_id).collect())
                .unwrap_or_default();
            modes.dedup();
            let mode = format!("{width}x{height}@{:.2}", rate);
            if !modes.contains(&mode) {
                modes.insert(0, mode.clone());
            }
            let mirror = m["mirrorOf"]
                .as_str()
                .filter(|s| *s != "none" && !s.is_empty())
                .map(str::to_owned);
            Some(Monitor {
                name: m["name"].as_str()?.to_owned(),
                description: m["description"].as_str().unwrap_or_default().to_owned(),
                mode,
                modes,
                width,
                height,
                x: m["x"].as_i64().unwrap_or(0) as i32,
                y: m["y"].as_i64().unwrap_or(0) as i32,
                scale: m["scale"].as_f64().unwrap_or(1.0),
                transform: m["transform"].as_i64().unwrap_or(0) as i32,
                enabled: !m["disabled"].as_bool().unwrap_or(false),
                mirror,
            })
        })
        .collect()
}

fn layout_json(monitors: &[Monitor]) -> String {
    let map: serde_json::Map<String, Value> = monitors
        .iter()
        .map(|m| (m.name.clone(), m.to_json()))
        .collect();
    Value::Object(map).to_string()
}

/// Move `index` so that it touches the nearest edge of another monitor, then
/// shift everything so the layout starts at 0,0 (as Hyprland expects).
fn snap(monitors: &mut [Monitor], index: usize) {
    const ALIGN: i32 = 64;
    let (w, h) = monitors[index].logical();
    let (x, y) = (monitors[index].x, monitors[index].y);
    let mut best: Option<(i64, i32, i32)> = None;
    for (i, other) in monitors.iter().enumerate() {
        if i == index || !other.placed() {
            continue;
        }
        let (ow, oh) = other.logical();
        let align = |v: i32, start: i32| if (v - start).abs() < ALIGN { start } else { v };
        let ny = align(y.clamp(other.y - h + 1, other.y + oh - 1), other.y);
        let nx = align(x.clamp(other.x - w + 1, other.x + ow - 1), other.x);
        for (cx, cy) in [
            (other.x + ow, ny),
            (other.x - w, ny),
            (nx, other.y + oh),
            (nx, other.y - h),
        ] {
            let d = i64::from(cx - x).pow(2) + i64::from(cy - y).pow(2);
            if best.is_none_or(|(bd, _, _)| d < bd) {
                best = Some((d, cx, cy));
            }
        }
    }
    let (nx, ny) = best.map_or((0, 0), |(_, cx, cy)| (cx, cy));
    monitors[index].x = nx;
    monitors[index].y = ny;
    let min_x = monitors
        .iter()
        .filter(|m| m.placed())
        .map(|m| m.x)
        .min()
        .unwrap_or(0);
    let min_y = monitors
        .iter()
        .filter(|m| m.placed())
        .map(|m| m.y)
        .min()
        .unwrap_or(0);
    for m in monitors.iter_mut().filter(|m| m.placed()) {
        m.x -= min_x;
        m.y -= min_y;
    }
}

struct State {
    monitors: RefCell<Vec<Monitor>>,
    selected: Cell<usize>,
    /// Canvas transform: desktop pixel -> widget pixel.
    view: Cell<(f64, f64, f64)>,
    drag_start: Cell<(i32, i32)>,
    dragging: Cell<Option<usize>>,
}

pub fn build() -> gtk::Widget {
    let state = Rc::new(State {
        monitors: RefCell::new(read_monitors()),
        selected: Cell::new(0),
        view: Cell::new((1.0, 0.0, 0.0)),
        drag_start: Cell::new((0, 0)),
        dragging: Cell::new(None),
    });

    // --- Arrangement ---------------------------------------------------------------
    let arrange = widgets::group(
        "Anordnung",
        Some("Bildschirme mit der Maus an ihren Platz ziehen; sie rasten an den Kanten ein."),
    );
    let canvas = gtk::DrawingArea::builder()
        .content_height(240)
        .hexpand(true)
        .build();
    canvas.add_css_class("card");
    arrange.add(&canvas);

    let monitor_group = widgets::group("", None);
    let resolution = widgets::combo("Auflösung", None, &[], 0);
    let scale = widgets::combo(
        "Skalierung",
        None,
        &["100 %", "125 %", "150 %", "175 %", "200 %"],
        0,
    );
    let rotation = widgets::combo("Drehung", None, ROTATIONS, 0);
    let enabled = widgets::switch("Eingeschaltet", None, true);
    let mirror = widgets::combo(
        "Spiegeln",
        Some("Zeigt dasselbe Bild wie ein anderer Bildschirm"),
        &["Nein"],
        0,
    );
    for row in [
        resolution.upcast_ref::<gtk::Widget>(),
        scale.upcast_ref(),
        rotation.upcast_ref(),
        enabled.upcast_ref(),
        mirror.upcast_ref(),
    ] {
        monitor_group.add(row);
    }

    let actions = gtk::Box::builder()
        .spacing(12)
        .halign(gtk::Align::End)
        .margin_top(12)
        .build();
    let reset = gtk::Button::with_label("Zurücksetzen");
    let apply = gtk::Button::with_label("Anwenden");
    apply.add_css_class("suggested-action");
    actions.append(&reset);
    actions.append(&apply);
    monitor_group.add(&actions);

    // Fill the rows from the selected monitor; `syncing` keeps the handlers quiet meanwhile.
    let syncing = Rc::new(Cell::new(false));
    let sync_rows = {
        let (state, syncing) = (state.clone(), syncing.clone());
        let (monitor_group, resolution, scale, rotation, enabled, mirror) = (
            monitor_group.clone(),
            resolution.clone(),
            scale.clone(),
            rotation.clone(),
            enabled.clone(),
            mirror.clone(),
        );
        Rc::new(move || {
            let monitors = state.monitors.borrow();
            let Some(m) = monitors.get(state.selected.get()) else {
                return;
            };
            syncing.set(true);
            monitor_group.set_title(&m.name);
            monitor_group.set_description(Some(&m.description));
            let labels: Vec<&str> = m.modes.iter().map(String::as_str).collect();
            resolution.set_model(Some(&gtk::StringList::new(&labels)));
            resolution.set_selected(m.modes.iter().position(|x| *x == m.mode).unwrap_or(0) as u32);
            let nearest = SCALES
                .iter()
                .enumerate()
                .min_by(|a, b| (a.1 - m.scale).abs().total_cmp(&(b.1 - m.scale).abs()))
                .map_or(0, |(i, _)| i);
            scale.set_selected(nearest as u32);
            rotation.set_selected((m.transform % 4) as u32);
            enabled.set_active(m.enabled);
            let others: Vec<String> = monitors
                .iter()
                .filter(|o| o.name != m.name)
                .map(|o| o.name.clone())
                .collect();
            let mut choices = vec!["Nein"];
            choices.extend(others.iter().map(String::as_str));
            mirror.set_model(Some(&gtk::StringList::new(&choices)));
            mirror.set_selected(
                m.mirror
                    .as_ref()
                    .and_then(|s| others.iter().position(|o| o == s))
                    .map_or(0, |i| i as u32 + 1),
            );
            syncing.set(false);
        })
    };
    sync_rows();

    // --- Canvas: draw ------------------------------------------------------------------
    canvas.set_draw_func({
        let state = state.clone();
        move |area, cr, width, height| {
            let monitors = state.monitors.borrow();
            let placed: Vec<(usize, &Monitor)> = monitors
                .iter()
                .enumerate()
                .filter(|(_, m)| m.placed())
                .collect();
            if placed.is_empty() {
                return;
            }
            let max_x = placed
                .iter()
                .map(|(_, m)| m.x + m.logical().0)
                .max()
                .unwrap_or(1);
            let max_y = placed
                .iter()
                .map(|(_, m)| m.y + m.logical().1)
                .max()
                .unwrap_or(1);
            let (w, h) = (f64::from(width), f64::from(height));
            let s = ((w - 48.0) / f64::from(max_x)).min((h - 48.0) / f64::from(max_y));
            let (ox, oy) = (
                (w - f64::from(max_x) * s) / 2.0,
                (h - f64::from(max_y) * s) / 2.0,
            );
            state.view.set((s, ox, oy));

            let fg = area.color();
            let accent = adw::StyleManager::default().accent_color_rgba();
            for (i, m) in &placed {
                let (lw, lh) = m.logical();
                let (rx, ry, rw, rh) = (
                    ox + f64::from(m.x) * s + 2.0,
                    oy + f64::from(m.y) * s + 2.0,
                    f64::from(lw) * s - 4.0,
                    f64::from(lh) * s - 4.0,
                );
                rounded(cr, rx, ry, rw, rh, 8.0);
                cr.set_source_rgba(fg.red().into(), fg.green().into(), fg.blue().into(), 0.10);
                let _ = cr.fill_preserve();
                if *i == state.selected.get() {
                    cr.set_source_rgba(
                        accent.red().into(),
                        accent.green().into(),
                        accent.blue().into(),
                        1.0,
                    );
                    cr.set_line_width(2.5);
                } else {
                    cr.set_source_rgba(fg.red().into(), fg.green().into(), fg.blue().into(), 0.35);
                    cr.set_line_width(1.0);
                }
                let _ = cr.stroke();
                cr.set_source_rgba(fg.red().into(), fg.green().into(), fg.blue().into(), 0.9);
                cr.select_font_face(
                    "Sans",
                    gtk::cairo::FontSlant::Normal,
                    gtk::cairo::FontWeight::Bold,
                );
                cr.set_font_size(13.0);
                centered(cr, &m.name, rx + rw / 2.0, ry + rh / 2.0 - 6.0);
                cr.select_font_face(
                    "Sans",
                    gtk::cairo::FontSlant::Normal,
                    gtk::cairo::FontWeight::Normal,
                );
                cr.set_font_size(11.0);
                centered(
                    cr,
                    &format!("{}×{}", m.width, m.height),
                    rx + rw / 2.0,
                    ry + rh / 2.0 + 12.0,
                );
            }
        }
    });

    // --- Canvas: select and drag ----------------------------------------------------------
    let hit = {
        let state = state.clone();
        move |x: f64, y: f64| -> Option<usize> {
            let (s, ox, oy) = state.view.get();
            state.monitors.borrow().iter().position(|m| {
                let (lw, lh) = m.logical();
                let (rx, ry) = (ox + f64::from(m.x) * s, oy + f64::from(m.y) * s);
                m.placed()
                    && x >= rx
                    && y >= ry
                    && x <= rx + f64::from(lw) * s
                    && y <= ry + f64::from(lh) * s
            })
        }
    };
    let drag = gtk::GestureDrag::new();
    drag.connect_drag_begin({
        let (state, canvas, sync_rows) = (state.clone(), canvas.clone(), sync_rows.clone());
        move |_, x, y| {
            if let Some(i) = hit(x, y) {
                state.selected.set(i);
                let m = &state.monitors.borrow()[i];
                state.drag_start.set((m.x, m.y));
                state.dragging.set(Some(i));
                sync_rows();
                canvas.queue_draw();
            }
        }
    });
    drag.connect_drag_update({
        let (state, canvas) = (state.clone(), canvas.clone());
        move |_, dx, dy| {
            let Some(i) = state.dragging.get() else {
                return;
            };
            let (s, _, _) = state.view.get();
            let (sx, sy) = state.drag_start.get();
            let mut monitors = state.monitors.borrow_mut();
            monitors[i].x = sx + (dx / s).round() as i32;
            monitors[i].y = sy + (dy / s).round() as i32;
            drop(monitors);
            canvas.queue_draw();
        }
    });
    drag.connect_drag_end({
        let (state, canvas) = (state.clone(), canvas.clone());
        move |_, _, _| {
            if let Some(i) = state.dragging.take() {
                snap(&mut state.monitors.borrow_mut(), i);
                canvas.queue_draw();
            }
        }
    });
    canvas.add_controller(drag);

    // --- Row changes update the selected monitor -------------------------------------------
    let edit = {
        let (state, syncing, canvas) = (state.clone(), syncing.clone(), canvas.clone());
        move |change: &dyn Fn(&mut Monitor, &[String])| {
            if syncing.get() {
                return;
            }
            let i = state.selected.get();
            let names: Vec<String> = state
                .monitors
                .borrow()
                .iter()
                .map(|m| m.name.clone())
                .collect();
            if let Some(m) = state.monitors.borrow_mut().get_mut(i) {
                change(m, &names);
            }
            snap(&mut state.monitors.borrow_mut(), i);
            canvas.queue_draw();
        }
    };
    let edit = Rc::new(edit);
    resolution.connect_selected_notify({
        let edit = edit.clone();
        move |row| {
            let index = row.selected() as usize;
            edit(&|m, _| {
                if let Some(mode) = m.modes.get(index).cloned() {
                    if let Some((size, _)) = mode.split_once('@') {
                        if let Some((w, h)) = size.split_once('x') {
                            m.width = w.parse().unwrap_or(m.width);
                            m.height = h.parse().unwrap_or(m.height);
                        }
                    }
                    m.mode = mode;
                }
            });
        }
    });
    scale.connect_selected_notify({
        let edit = edit.clone();
        move |row| {
            let value = SCALES[row.selected() as usize];
            edit(&|m, _| m.scale = value);
        }
    });
    rotation.connect_selected_notify({
        let edit = edit.clone();
        move |row| {
            let value = row.selected() as i32;
            edit(&|m, _| m.transform = value);
        }
    });
    enabled.connect_active_notify({
        let edit = edit.clone();
        move |row| {
            let value = row.is_active();
            edit(&|m, _| m.enabled = value);
        }
    });
    mirror.connect_selected_notify({
        let edit = edit.clone();
        move |row| {
            let index = row.selected() as usize;
            let label = row
                .model()
                .and_downcast::<gtk::StringList>()
                .and_then(|l| l.string(index as u32))
                .map(|s| s.to_string());
            edit(&|m, _| m.mirror = if index == 0 { None } else { label.clone() });
        }
    });

    reset.connect_clicked({
        let (state, canvas, sync_rows) = (state.clone(), canvas.clone(), sync_rows.clone());
        move |_| {
            *state.monitors.borrow_mut() = read_monitors();
            sync_rows();
            canvas.queue_draw();
        }
    });

    apply.connect_clicked({
        let (state, canvas, sync_rows) = (state.clone(), canvas.clone(), sync_rows.clone());
        move |button| {
            let previous = layout_json(&read_monitors());
            let wanted = layout_json(&state.monitors.borrow());
            if let Err(e) =
                sys::run_with_input(&sys::script("hypr/monitors.sh"), &["layout"], &wanted)
            {
                widgets::toast(button, &format!("Nicht angewendet: {e}"));
                return;
            }
            confirm(button, previous, {
                let (state, canvas, sync_rows) = (state.clone(), canvas.clone(), sync_rows.clone());
                move || {
                    *state.monitors.borrow_mut() = read_monitors();
                    sync_rows();
                    canvas.queue_draw();
                }
            });
        }
    });

    // --- Workspaces ----------------------------------------------------------------------
    let workspaces = widgets::group(
        "Workspaces",
        Some("Jeder Bildschirm hat seine eigene Reihe von Workspaces (die Kreise in der Leiste)."),
    );
    let conf = Conf::load(
        "workspaces.conf",
        "Written by ACO Einstellungen (Bildschirme).",
    );
    let together = widgets::switch(
        "Alle Bildschirme gemeinsam wechseln",
        Some("Super + 1 … 9 schaltet jeden Bildschirm auf seinen Workspace"),
        conf.get("mode", "monitor") == "all",
    );
    let circles = adw::SpinRow::with_range(0.0, 10.0, 1.0);
    circles.set_title("Feste Kreise pro Bildschirm");
    circles.set_value(conf.get("persistent", "5").parse().unwrap_or(5.0));
    workspaces.add(&together);
    workspaces.add(&circles);
    let conf = Rc::new(RefCell::new(conf));
    together.connect_active_notify({
        let conf = conf.clone();
        move |row| {
            let _ = conf
                .borrow_mut()
                .set("mode", if row.is_active() { "all" } else { "monitor" });
            let _ = sys::run("hyprctl", &["reload"]);
        }
    });
    circles.connect_value_notify({
        let conf = conf.clone();
        move |row| {
            let _ = conf
                .borrow_mut()
                .set("persistent", &(row.value() as i32).to_string());
            let _ = sys::run("hyprctl", &["reload"]);
        }
    });

    let more = widgets::group("", None);
    more.add(&widgets::link(
        "Profile und Standard für neue Bildschirme …",
        Some("Layouts speichern, die beim Anstecken automatisch geladen werden"),
        || {
            sys::spawn(&sys::script("hypr/monitors.sh"), &["menu"]);
        },
    ));

    super::page(&[&arrange, &monitor_group, &workspaces, &more]).upcast()
}

/// Ask whether to keep the new layout; without an answer the old one returns.
fn confirm(widget: &impl IsA<gtk::Widget>, previous: String, done: impl Fn() + 'static) {
    let dialog = adw::AlertDialog::new(Some("Anordnung behalten?"), None);
    dialog.add_response("revert", "Zurücknehmen");
    dialog.add_response("keep", "Behalten");
    dialog.set_response_appearance("keep", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("keep"));
    dialog.set_close_response("revert");

    let left = Rc::new(Cell::new(CONFIRM_SECONDS));
    let answered = Rc::new(Cell::new(false));
    let done = Rc::new(done);
    let revert = {
        let (previous, done) = (previous.clone(), done.clone());
        move || {
            let _ = sys::run_with_input(&sys::script("hypr/monitors.sh"), &["layout"], &previous);
            done();
        }
    };
    let revert = Rc::new(revert);
    dialog.set_body(&format!(
        "Ohne Antwort wird die alte Anordnung in {CONFIRM_SECONDS} Sekunden wiederhergestellt."
    ));

    dialog.connect_response(None, {
        let (answered, revert, done) = (answered.clone(), revert.clone(), done.clone());
        move |_, response| {
            answered.set(true);
            if response == "keep" {
                done();
            } else {
                revert();
            }
        }
    });
    glib::timeout_add_seconds_local(1, {
        let dialog = dialog.clone();
        move || {
            if answered.get() {
                return glib::ControlFlow::Break;
            }
            let n = left.get().saturating_sub(1);
            left.set(n);
            if n == 0 {
                answered.set(true);
                dialog.close();
                revert();
                return glib::ControlFlow::Break;
            }
            dialog.set_body(&format!(
                "Ohne Antwort wird die alte Anordnung in {n} Sekunden wiederhergestellt."
            ));
            glib::ControlFlow::Continue
        }
    });
    dialog.present(Some(widget));
}

fn rounded(cr: &gtk::cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    use std::f64::consts::{FRAC_PI_2, PI};
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -FRAC_PI_2, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, FRAC_PI_2);
    cr.arc(x + r, y + h - r, r, FRAC_PI_2, PI);
    cr.arc(x + r, y + r, r, PI, 3.0 * FRAC_PI_2);
    cr.close_path();
}

fn centered(cr: &gtk::cairo::Context, text: &str, cx: f64, cy: f64) {
    if let Ok(extents) = cr.text_extents(text) {
        cr.move_to(cx - extents.width() / 2.0 - extents.x_bearing(), cy);
        let _ = cr.show_text(text);
    }
}
