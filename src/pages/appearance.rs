//! Darstellung: profile, light/dark, accent colour, transparency and the menu
//! bar. Everything goes through `aco-theme`, which re-themes the whole desktop.

use adw::prelude::*;

use crate::{sys, widgets};

const PROFILES: &[(&str, &str)] = &[
    ("aco", "ACO"),
    ("graphit", "Graphit"),
    ("kuehl", "Kühl"),
    ("warm", "Warm"),
];
const ACCENTS: &[(&str, &str)] = &[
    ("blue", "Blau"),
    ("purple", "Lila"),
    ("pink", "Rosa"),
    ("red", "Rot"),
    ("orange", "Orange"),
    ("yellow", "Gelb"),
    ("green", "Grün"),
    ("cyan", "Türkis"),
    ("graphite", "Graphit"),
];
const BAR_TEXT: &[(&str, &str)] = &[
    ("auto", "Passend zum Bild"),
    ("light", "Hell"),
    ("dark", "Dunkel"),
];
const BAR_TINT: &[(&str, &str)] = &[
    ("0", "Keine"),
    ("0.25", "Leicht"),
    ("0.5", "Getönt"),
    ("0.8", "Kräftig"),
];

fn get(token: &str) -> String {
    sys::run("aco-theme", &["get", token])
        .map(|s| s.trim().to_owned())
        .unwrap_or_default()
}

fn index_of(options: &[(&str, &str)], value: &str) -> usize {
    options.iter().position(|(id, _)| *id == value).unwrap_or(0)
}

fn labels(options: &[(&'static str, &'static str)]) -> Vec<&'static str> {
    options.iter().map(|(_, label)| *label).collect()
}

/// Run `aco-theme args…` in the background and report the result as a toast.
fn apply(widget: &impl IsA<gtk::Widget>, args: Vec<String>) {
    apply_then(widget, args, |_| {});
}

fn apply_then(
    widget: &impl IsA<gtk::Widget>,
    args: Vec<String>,
    updated: impl FnOnce(bool) + 'static,
) {
    let widget = widget.clone().upcast::<gtk::Widget>();
    widgets::toast(&widget, "Wird angewendet …");
    sys::background(
        move || {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            sys::run("aco-theme", &args)
        },
        move |result| {
            let ok = result.is_ok();
            if let Err(e) = result {
                widgets::toast(&widget, &format!("Fehler: {e}"));
            }
            updated(ok);
        },
    );
}

pub fn build() -> gtk::Widget {
    if !sys::have("aco-theme") {
        let status = adw::StatusPage::builder()
            .icon_name("dialog-warning-symbolic")
            .title("aco-theme fehlt")
            .description("Die Darstellung wird mit aco-theme eingestellt.")
            .build();
        return status.upcast();
    }

    // --- Style ---------------------------------------------------------------
    let style = widgets::group("Stil", None);
    let profile = widgets::combo(
        "Profil",
        Some("Farbwelt des ganzen Systems"),
        &labels(PROFILES),
        index_of(PROFILES, &get("theme")),
    );
    profile.connect_selected_notify(|row| {
        let id = PROFILES[row.selected() as usize].0;
        apply(row, vec!["--quiet".into(), "use".into(), id.into()]);
    });
    let dark = widgets::switch("Dunkel", None, get("mode") == "dark");
    dark.connect_active_notify(|row| {
        let mode = if row.is_active() { "dark" } else { "light" };
        apply(row, vec!["--quiet".into(), "mode".into(), mode.into()]);
    });
    let transparency = widgets::switch(
        "Transparenz für Leiste und Menüs",
        Some("Durchscheinende Leiste, Menüs und Terminals mit Unschärfe"),
        get("transparency") == "on",
    );
    transparency.connect_active_notify(|row| {
        let value = if row.is_active() { "on" } else { "off" };
        apply(
            row,
            vec!["--quiet".into(), "transparency".into(), value.into()],
        );
    });
    style.add(&profile);
    style.add(&dark);
    style.add(&transparency);

    // --- Accent colour ---------------------------------------------------------
    let accent_group = widgets::group("Akzentfarbe", None);
    let flow = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(9)
        .min_children_per_line(5)
        .column_spacing(8)
        .row_spacing(8)
        .margin_top(6)
        .margin_bottom(6)
        .build();
    let current = get("accent_name");
    for &(name, label) in ACCENTS {
        let button = accent_button(name, label, &get(name));
        if name == current {
            button.add_css_class("aco-swatch-selected");
        }
        button.connect_clicked({
            let flow = flow.downgrade();
            move |button| {
                let Some(flow) = flow.upgrade() else { return };
                flow.set_sensitive(false);
                apply_then(
                    button,
                    vec!["--quiet".into(), "accent".into(), name.into()],
                    move |ok| {
                        flow.set_sensitive(true);
                        if !ok {
                            return;
                        }
                        let mut next = flow.first_child();
                        while let Some(row) = next {
                            next = row.next_sibling();
                            if let Some(swatch) = row.first_child() {
                                let selected = swatch.widget_name() == name;
                                if selected {
                                    swatch.add_css_class("aco-swatch-selected");
                                } else {
                                    swatch.remove_css_class("aco-swatch-selected");
                                }
                            }
                        }
                    },
                );
            }
        });
        flow.append(&button);
    }
    accent_group.add(&flow);

    // --- Menu bar ----------------------------------------------------------------
    let bar = widgets::group(
        "Menüleiste",
        Some("Gilt bei eingeschalteter Transparenz; ohne sie ist die Leiste deckend."),
    );
    let text = widgets::combo(
        "Schrift",
        None,
        &labels(BAR_TEXT),
        index_of(BAR_TEXT, &get("bar_text")),
    );
    text.connect_selected_notify(|row| {
        let id = BAR_TEXT[row.selected() as usize].0;
        apply(
            row,
            vec!["--quiet".into(), "bar".into(), "text".into(), id.into()],
        );
    });
    let tint = widgets::combo(
        "Hintergrund",
        None,
        &labels(BAR_TINT),
        index_of(BAR_TINT, &get("bar_opacity")),
    );
    tint.connect_selected_notify(|row| {
        let id = BAR_TINT[row.selected() as usize].0;
        apply(
            row,
            vec!["--quiet".into(), "bar".into(), "opacity".into(), id.into()],
        );
    });
    bar.add(&text);
    bar.add(&tint);

    let more = widgets::group("", None);
    more.add(&widgets::link(
        "Eigene Anpassungen …",
        Some("theme.local.conf im Editor öffnen"),
        || {
            sys::spawn("aco-theme", &["edit"]);
        },
    ));

    super::page(&[&style, &accent_group, &bar, &more]).upcast()
}

fn accent_button(name: &str, label: &str, color: &str) -> gtk::Button {
    let rgba = gtk::gdk::RGBA::parse(color).unwrap_or(gtk::gdk::RGBA::BLACK);
    let area = gtk::DrawingArea::builder()
        .content_width(22)
        .content_height(22)
        .build();
    area.set_draw_func(move |_, cr, width, height| {
        cr.set_source_rgba(
            rgba.red().into(),
            rgba.green().into(),
            rgba.blue().into(),
            1.0,
        );
        cr.arc(
            f64::from(width) / 2.0,
            f64::from(height) / 2.0,
            f64::from(width.min(height)) / 2.0,
            0.0,
            std::f64::consts::TAU,
        );
        let _ = cr.fill();
    });
    gtk::Button::builder()
        .name(name)
        .child(&area)
        .tooltip_text(label)
        .css_classes(["aco-swatch"])
        .build()
}
