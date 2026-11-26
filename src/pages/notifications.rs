//! Mitteilungen: "Nicht stören" and the notification centre (swaync).

use adw::prelude::*;

use crate::{sys, widgets};

pub fn build() -> gtk::Widget {
    if !sys::have("swaync-client") {
        return adw::StatusPage::builder()
            .icon_name("preferences-system-notifications-symbolic")
            .title("Keine Mitteilungszentrale")
            .description("Mitteilungen kommen von swaync (aco-swaync).")
            .build()
            .upcast();
    }
    let group = widgets::group("Mitteilungen", None);
    let dnd = widgets::switch(
        "Nicht stören",
        Some("Keine Banner; Mitteilungen landen nur in der Seitenleiste"),
        sys::run("swaync-client", &["-D", "-sw"])
            .map(|s| s.trim() == "true")
            .unwrap_or(false),
    );
    dnd.connect_active_notify(|row| {
        let _ = sys::run(
            "swaync-client",
            &[if row.is_active() { "-dn" } else { "-df" }, "-sw"],
        );
    });
    group.add(&dnd);
    group.add(&widgets::link(
        "Mitteilungszentrale öffnen",
        Some("Uhr in der Leiste · Super + U"),
        || {
            sys::spawn(&sys::script("swaync/panel.sh"), &["notifications"]);
        },
    ));
    group.add(&widgets::link("Alle Mitteilungen löschen", None, || {
        let _ = sys::run("swaync-client", &["-C", "-sw"]);
    }));
    super::page(&[&group]).upcast()
}
