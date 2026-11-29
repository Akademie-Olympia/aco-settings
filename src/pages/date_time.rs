//! Date & time: the clock format of the whole desktop (24 or 12 hours, through
//! `aco-theme clock`), the system time zone and automatic time.
//!
//! Time zone and automatic time are system settings: they go over D-Bus to
//! systemd-timedated with `interactive = true`, so polkit asks for the
//! administrator password through the session's agent (polkit-gnome, started
//! by aco-hypr). Nothing is changed through a shell.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use aco_common::tr;
use adw::prelude::*;
use gtk::{gio, glib};

use crate::{sys, widgets};

/// The state timedated reports (`timedatectl show`).
#[derive(Default, Clone)]
struct State {
    zone: String,
    ntp: bool,
    can_ntp: bool,
    synchronized: bool,
}

fn read_state() -> State {
    let text = sys::run("timedatectl", &["show"]).unwrap_or_default();
    let value = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key).and_then(|r| r.strip_prefix('=')))
            .unwrap_or_default()
            .to_owned()
    };
    State {
        zone: value("Timezone"),
        ntp: value("NTP") == "yes",
        can_ntp: value("CanNTP") == "yes",
        synchronized: value("NTPSynchronized") == "yes",
    }
}

/// The desktop's clock format from the ACO theme tokens ("24" or "12").
fn twelve_hours() -> bool {
    let tokens = glib::user_config_dir().join("aco/theme/gtk-4.0/tokens.conf");
    std::fs::read_to_string(tokens).unwrap_or_default().lines().any(|line| {
        line.split_once('=').is_some_and(|(k, v)| k.trim() == "clock" && v.trim() == "12")
    })
}

/// "Europe/Berlin · CET, UTC+01:00".
fn zone_text(zone: &str) -> String {
    if zone.is_empty() {
        return tr!("Unknown");
    }
    if zone == "UTC" || zone == "Etc/UTC" {
        return "UTC".into();
    }
    #[allow(deprecated)]
    let tz = glib::TimeZone::new(Some(zone));
    let detail = glib::DateTime::now(&tz)
        .ok()
        .and_then(|now| now.format("%Z, UTC%:z").ok())
        .map(|s| s.to_string())
        .unwrap_or_default();
    format!("{} · {detail}", zone.replace('_', " "))
}

/// Call a timedated method; polkit asks for the password when needed.
fn timedated(method: &str, params: glib::Variant, done: impl FnOnce(Result<(), String>) + 'static) {
    let connection = match gio::bus_get_sync(gio::BusType::System, gio::Cancellable::NONE) {
        Ok(connection) => connection,
        Err(e) => return done(Err(e.message().to_owned())),
    };
    connection.call(
        Some("org.freedesktop.timedate1"),
        "/org/freedesktop/timedate1",
        "org.freedesktop.timedate1",
        method,
        Some(&params),
        None,
        gio::DBusCallFlags::ALLOW_INTERACTIVE_AUTHORIZATION,
        // Long enough to type a password.
        180_000,
        gio::Cancellable::NONE,
        move |result| {
            done(result.map(drop).map_err(|e| {
                if e.matches(gio::DBusError::AccessDenied) || e.message().contains("not authorized") {
                    tr!("Not allowed: the administrator password is needed (or the request was cancelled).")
                } else if e.matches(gio::IOErrorEnum::TimedOut) || e.matches(gio::DBusError::NoReply) {
                    tr!("No answer from the password prompt; nothing was changed.")
                } else {
                    // "GDBus.Error:org.freedesktop….: text" -> "text"
                    let message = e.message();
                    match message.strip_prefix("GDBus.Error:").and_then(|m| m.split_once(": ")) {
                        Some((_, text)) => text.to_owned(),
                        None => message.to_owned(),
                    }
                }
            }))
        },
    );
}

/// Time zones with cities from tzdata (zone1970.tab), sorted by city, plus UTC.
fn zones() -> Vec<String> {
    let text = std::fs::read_to_string("/usr/share/zoneinfo/zone1970.tab").unwrap_or_default();
    let mut zones: Vec<String> = text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split('\t').nth(2))
        .map(str::to_owned)
        .collect();
    zones.push("UTC".into());
    zones.sort_by_key(|z| z.rsplit('/').next().unwrap_or(z).to_lowercase());
    zones.dedup();
    zones
}

/// A searchable list of time zones; `chosen` gets the zone id.
fn choose_zone(parent: &impl IsA<gtk::Widget>, current: &str, chosen: impl Fn(String) + 'static) {
    let search = gtk::SearchEntry::builder()
        .placeholder_text(tr!("City or region"))
        .hexpand(true)
        .build();
    let list = gtk::ListBox::builder().css_classes(["boxed-list"]).build();
    for zone in zones() {
        let (region, city) = match zone.rsplit_once('/') {
            Some((region, city)) => (region.replace('_', " "), city.replace('_', " ")),
            None => (String::new(), zone.clone()),
        };
        let row = adw::ActionRow::builder()
            .title(city)
            .subtitle(region)
            .activatable(true)
            .name(zone.as_str())
            .build();
        if zone == current {
            row.add_suffix(&gtk::Image::from_icon_name("object-select-symbolic"));
        }
        list.append(&row);
    }
    let query = Rc::new(RefCell::new(String::new()));
    list.set_filter_func({
        let query = query.clone();
        move |row| {
            let query = query.borrow();
            query.is_empty() || row.widget_name().to_lowercase().replace('_', " ").contains(query.as_str())
        }
    });
    search.connect_search_changed({
        let list = list.clone();
        move |entry| {
            *query.borrow_mut() = entry.text().to_lowercase();
            list.invalidate_filter();
        }
    });
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    content.append(&search);
    content.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build(),
    );
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&adw::HeaderBar::new());
    toolbar.set_content(Some(&content));
    let dialog = adw::Dialog::builder()
        .title(tr!("Time zone"))
        .content_width(420)
        .content_height(560)
        .child(&toolbar)
        .build();
    list.connect_row_activated({
        let dialog = dialog.clone();
        move |_, row| {
            chosen(row.widget_name().to_string());
            dialog.close();
        }
    });
    search.connect_activate({
        let list = list.clone();
        move |_| {
            let mut child = list.first_child();
            while let Some(widget) = child {
                if let Some(row) = widget.downcast_ref::<gtk::ListBoxRow>() {
                    if row.is_child_visible() {
                        row.activate();
                        break;
                    }
                }
                child = widget.next_sibling();
            }
        }
    });
    dialog.present(Some(parent));
    search.grab_focus();
}

pub fn build() -> gtk::Widget {
    let state = Rc::new(RefCell::new(read_state()));

    // ---- clock ---------------------------------------------------------------------------
    let clock = widgets::group(&tr!("Clock"), None);
    let now = adw::ActionRow::builder().title(tr!("Now")).css_classes(["property"]).build();
    clock.add(&now);
    let twelve = Rc::new(Cell::new(twelve_hours()));
    let format = widgets::switch(
        &tr!("24-hour time"),
        Some(&tr!("The bar, lock screen, login screen and apps; off shows AM and PM")),
        !twelve.get(),
    );
    clock.add(&format);

    let update_now = {
        let (now, twelve) = (now.downgrade(), twelve.clone());
        move || {
            let (Some(now), Ok(time)) = (now.upgrade(), glib::DateTime::now_local()) else { return };
            let pattern = if twelve.get() { "%A, %e %B %Y · %-I:%M:%S %p" } else { "%A, %e %B %Y · %H:%M:%S" };
            let text = time.format(pattern).map(|s| s.replace("  ", " ")).unwrap_or_default();
            now.set_subtitle(&text);
        }
    };
    update_now();
    let update_now = Rc::new(update_now);
    // Tick only while the page is on screen.
    let tick: Rc<RefCell<Option<glib::SourceId>>> = Rc::default();
    now.connect_map({
        let (tick, update_now) = (tick.clone(), update_now.clone());
        move |_| {
            update_now();
            let update_now = update_now.clone();
            let id = glib::timeout_add_local(Duration::from_secs(1), move || {
                update_now();
                glib::ControlFlow::Continue
            });
            if let Some(old) = tick.replace(Some(id)) {
                old.remove();
            }
        }
    });
    now.connect_unmap(move |_| {
        if let Some(id) = tick.take() {
            id.remove();
        }
    });

    format.connect_active_notify({
        let (twelve, update_now) = (twelve.clone(), update_now.clone());
        move |row| {
            let value = if row.is_active() { "24" } else { "12" };
            twelve.set(value == "12");
            update_now();
            let row = row.clone();
            sys::background(
                move || sys::run("aco-theme", &["--quiet", "clock", value]),
                move |result| match result {
                    Ok(_) => widgets::toast(&row, &tr!("Clocks show {}-hour time now", value)),
                    Err(e) => widgets::toast(&row, &tr!("Not changed: {}", e)),
                },
            );
        }
    });

    // ---- time zone and automatic time ------------------------------------------------------
    let zone_group = widgets::group(
        &tr!("Time zone and time"),
        Some(&tr!("These are settings of the whole computer; changing them asks for the administrator password.")),
    );
    let zone = adw::ActionRow::builder()
        .title(tr!("Time zone"))
        .subtitle(zone_text(&state.borrow().zone))
        .activatable(true)
        .build();
    zone.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    zone_group.add(&zone);
    let ntp_subtitle = |s: &State| {
        if !s.can_ntp {
            tr!("No time service is installed (systemd-timesyncd)")
        } else if s.ntp && s.synchronized {
            tr!("From the internet; synchronised")
        } else if s.ntp {
            tr!("From the internet; not synchronised yet")
        } else {
            tr!("Off: the computer keeps its own time")
        }
    };
    let ntp = widgets::switch(&tr!("Set the time automatically"), Some(&ntp_subtitle(&state.borrow())), state.borrow().ntp);
    ntp.set_sensitive(state.borrow().can_ntp);
    zone_group.add(&ntp);

    zone.connect_activated({
        let state = state.clone();
        let update_now = update_now.clone();
        move |row| {
            let current = state.borrow().zone.clone();
            let (row, state, update_now) = (row.clone(), state.clone(), update_now.clone());
            let parent = row.clone();
            choose_zone(&parent, &current, move |chosen| {
                let (row, state, update_now) = (row.clone(), state.clone(), update_now.clone());
                let params = (chosen.as_str(), true).to_variant();
                timedated("SetTimezone", params, move |result| match result {
                    Ok(()) => {
                        // GLib caches the local zone; this process shows the new one after a restart,
                        // the row shows it at once.
                        state.borrow_mut().zone = chosen.clone();
                        row.set_subtitle(&zone_text(&chosen));
                        update_now();
                        widgets::toast(&row, &tr!("Time zone: {}", chosen.replace('_', " ")));
                    }
                    Err(e) => widgets::toast(&row, &e),
                });
            });
        }
    });

    // Reverting the switch after a refusal must not call timedated again.
    let reverting = Rc::new(Cell::new(false));
    ntp.connect_active_notify(move |row| {
        if reverting.get() {
            return;
        }
        let on = row.is_active();
        let (row, state, reverting) = (row.clone(), state.clone(), reverting.clone());
        timedated("SetNTP", (on, true).to_variant(), move |result| {
            match result {
                Ok(()) => {
                    // timesyncd needs a moment to report "synchronised".
                    let (row, state) = (row.clone(), state.clone());
                    glib::timeout_add_local_once(Duration::from_secs(2), move || {
                        *state.borrow_mut() = read_state();
                        row.set_subtitle(&ntp_subtitle(&state.borrow()));
                    });
                }
                Err(e) => {
                    reverting.set(true);
                    row.set_active(!on);
                    reverting.set(false);
                    widgets::toast(&row, &e);
                }
            }
        });
    });

    super::page(&[&clock, &zone_group]).upcast()
}
