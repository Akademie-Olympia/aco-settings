//! Bildschirmfotos: where captures go and what happens afterwards
//! (~/.config/aco/screenshot.conf, read by screenshot.sh).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use gtk::gio;

use crate::conf::Conf;
use crate::{sys, widgets};

const TARGETS: &[(&str, &str)] = &[
    ("both", "Kopieren und im Ordner speichern"),
    ("clipboard", "Nur in die Zwischenablage"),
    ("folder", "Nur im Ordner speichern"),
];

fn default_folder() -> String {
    let pictures = sys::run("xdg-user-dir", &["PICTURES"])
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let base = if pictures.is_empty() || pictures == sys::home().to_string_lossy() {
        sys::home().join("Pictures").to_string_lossy().into_owned()
    } else {
        pictures
    };
    format!("{base}/Bildschirmfotos")
}

pub fn build() -> gtk::Widget {
    let conf = Rc::new(RefCell::new(Conf::load(
        "screenshot.conf",
        "Written by ACO Einstellungen (Bildschirmfotos).",
    )));
    let group = widgets::group("Nach der Aufnahme", None);

    let current = conf.borrow().get("target", "both");
    let labels: Vec<&str> = TARGETS.iter().map(|(_, l)| *l).collect();
    let target = widgets::combo(
        "Ziel",
        None,
        &labels,
        TARGETS
            .iter()
            .position(|(id, _)| *id == current)
            .unwrap_or(0),
    );
    target.connect_selected_notify({
        let conf = conf.clone();
        move |row| {
            let _ = conf
                .borrow_mut()
                .set("target", TARGETS[row.selected() as usize].0);
        }
    });

    let folder_value = conf.borrow().get("folder", &default_folder());
    let folder = adw::ActionRow::builder()
        .title("Ordner")
        .subtitle(&folder_value)
        .build();
    let choose = widgets::row_button("Ändern …");
    folder.add_suffix(&choose);
    choose.connect_clicked({
        let (conf, folder) = (conf.clone(), folder.clone());
        move |button| {
            let dialog = gtk::FileDialog::builder()
                .title("Ordner für Bildschirmfotos")
                .build();
            let window = button.root().and_downcast::<gtk::Window>();
            let (conf, folder) = (conf.clone(), folder.clone());
            dialog.select_folder(window.as_ref(), gio::Cancellable::NONE, move |result| {
                if let Some(path) = result.ok().and_then(|f| f.path()) {
                    let path = path.to_string_lossy().into_owned();
                    let _ = conf.borrow_mut().set("folder", &path);
                    folder.set_subtitle(&path);
                }
            });
        }
    });

    let editor = widgets::switch(
        "Zum Bearbeiten öffnen",
        Some("Pfeile, Text und Markierungen mit Satty"),
        conf.borrow().get("editor", "yes") == "yes",
    );
    editor.connect_active_notify({
        let conf = conf.clone();
        move |row| {
            let _ = conf
                .borrow_mut()
                .set("editor", if row.is_active() { "yes" } else { "no" });
        }
    });
    let notify = widgets::switch(
        "Mitteilung mit Vorschau",
        None,
        conf.borrow().get("notify", "yes") == "yes",
    );
    notify.connect_active_notify({
        let conf = conf.clone();
        move |row| {
            let _ = conf
                .borrow_mut()
                .set("notify", if row.is_active() { "yes" } else { "no" });
        }
    });
    group.add(&target);
    group.add(&folder);
    group.add(&editor);
    group.add(&notify);

    let keys = widgets::group("Tasten", None);
    keys.add(&widgets::info(
        "Bereich auswählen",
        "Druck · Super + Shift + P",
    ));
    keys.add(&widgets::info("Aktives Fenster", "Alt + Druck"));
    keys.add(&widgets::info("Aktiver Bildschirm", "Shift + Druck"));
    keys.add(&widgets::info("Alle Bildschirme", "Super + Druck"));
    keys.add(&widgets::link(
        "Auswahlmenü öffnen",
        Some("Strg + Druck · Super + Shift + X"),
        || {
            sys::spawn(&sys::script("hypr/screenshot.sh"), &["menu"]);
        },
    ));
    super::page(&[&group, &keys]).upcast()
}
