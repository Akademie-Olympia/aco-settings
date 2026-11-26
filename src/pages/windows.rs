//! Fenster: tile new windows or let them float (~/.config/aco/windows.conf,
//! read by hyprland.lua).

use std::cell::RefCell;

use adw::prelude::*;

use crate::conf::Conf;
use crate::{sys, widgets};

pub fn build() -> gtk::Widget {
    let conf = RefCell::new(Conf::load(
        "windows.conf",
        "Written by ACO Einstellungen (Fenster).",
    ));
    let group = widgets::group(
        "Neue Fenster",
        Some("Super + V schaltet ein einzelnes Fenster um."),
    );
    let floating = conf.borrow().get("mode", "tile") == "float";
    let mode = widgets::combo(
        "Anordnung",
        None,
        &["Kacheln (Tiling)", "Frei schwebend (Floating)"],
        usize::from(floating),
    );
    mode.connect_selected_notify(move |row| {
        let value = if row.selected() == 1 { "float" } else { "tile" };
        if conf.borrow_mut().set("mode", value).is_ok() {
            let _ = sys::run("hyprctl", &["reload"]);
        }
    });
    group.add(&mode);

    let keys = widgets::group("Tasten", None);
    keys.add(&widgets::info("Schwebend umschalten", "Super + V"));
    keys.add(&widgets::info("Vollbild", "Super + F"));
    keys.add(&widgets::info("Maximieren", "Super + Shift + F"));
    keys.add(&widgets::info(
        "Verschieben / Größe",
        "Super + Maus links / rechts",
    ));
    keys.add(&widgets::link("Alle Tastenkürzel …", None, || {
        sys::spawn("aco", &["keys", "--menu"])
    }));
    super::page(&[&group, &keys]).upcast()
}
