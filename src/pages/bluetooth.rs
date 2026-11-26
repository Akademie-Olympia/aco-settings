//! Bluetooth: switch it on and off, connect and remove paired devices, find
//! and pair new ones (bluetoothctl).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::{sys, widgets};

struct Device {
    mac: String,
    name: String,
    connected: bool,
}

/// MAC addresses are the only device argument passed on, so check their shape.
fn valid_mac(mac: &str) -> bool {
    mac.len() == 17
        && mac
            .split(':')
            .all(|p| p.len() == 2 && p.chars().all(|c| c.is_ascii_hexdigit()))
}

fn devices(filter: Option<&str>) -> Vec<Device> {
    let mut args = vec!["devices"];
    args.extend(filter);
    sys::run("bluetoothctl", &args)
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut parts = line.splitn(3, ' ');
            (parts.next()? == "Device").then_some(())?;
            let mac = parts.next()?.to_owned();
            let name = parts.next().unwrap_or(&mac).to_owned();
            valid_mac(&mac).then_some(Device {
                connected: false,
                mac,
                name,
            })
        })
        .collect()
}

fn paired() -> Vec<Device> {
    let mut list = devices(Some("Paired"));
    for device in &mut list {
        device.connected = sys::run("bluetoothctl", &["info", &device.mac])
            .unwrap_or_default()
            .contains("Connected: yes");
    }
    list
}

fn powered() -> bool {
    sys::run("bluetoothctl", &["show"])
        .unwrap_or_default()
        .contains("Powered: yes")
}

pub fn build() -> gtk::Widget {
    if !sys::have("bluetoothctl")
        || sys::run("bluetoothctl", &["list"])
            .unwrap_or_default()
            .trim()
            .is_empty()
    {
        return adw::StatusPage::builder()
            .icon_name("bluetooth-disabled-symbolic")
            .title("Kein Bluetooth")
            .description("Kein Bluetooth-Adapter gefunden oder bluez-utils fehlt.")
            .build()
            .upcast();
    }
    let state = widgets::group("", None);
    let power = widgets::switch("Bluetooth", None, powered());
    state.add(&power);

    let mine = widgets::group("Meine Geräte", None);
    let found = widgets::group(
        "Neue Geräte",
        Some("Gerät in den Kopplungsmodus versetzen, dann suchen."),
    );
    let search = widgets::row_button("Suchen");
    found.set_header_suffix(Some(&search));
    let mine_rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::default();
    let found_rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::default();

    let refresh: Rc<dyn Fn()> = Rc::new({
        let (mine, mine_rows) = (mine.clone(), mine_rows.clone());
        move || {
            let (mine, mine_rows) = (mine.clone(), mine_rows.clone());
            sys::background(paired, move |list| {
                widgets::clear(&mine, &mine_rows);
                for device in list {
                    let row = paired_row(&device);
                    mine.add(&row);
                    mine_rows.borrow_mut().push(row.upcast());
                }
            });
        }
    });
    refresh();

    power.connect_active_notify({
        let refresh = refresh.clone();
        move |row| {
            let _ = sys::run(
                "bluetoothctl",
                &["power", if row.is_active() { "on" } else { "off" }],
            );
            refresh();
        }
    });

    search.connect_clicked({
        let (found, found_rows, refresh) = (found.clone(), found_rows.clone(), refresh.clone());
        move |button| {
            button.set_sensitive(false);
            button.set_label("Suche …");
            let (found, found_rows, refresh, button) = (
                found.clone(),
                found_rows.clone(),
                refresh.clone(),
                button.clone(),
            );
            sys::background(
                || {
                    let _ = sys::run("bluetoothctl", &["--timeout", "8", "scan", "on"]);
                    let known: Vec<String> =
                        devices(Some("Paired")).into_iter().map(|d| d.mac).collect();
                    // Devices without a name are mostly beacons; leave them out.
                    devices(None)
                        .into_iter()
                        .filter(|d| !known.contains(&d.mac) && d.name != d.mac.replace(':', "-"))
                        .collect::<Vec<_>>()
                },
                move |list| {
                    button.set_sensitive(true);
                    button.set_label("Suchen");
                    widgets::clear(&found, &found_rows);
                    for device in list {
                        let row = new_row(&device, refresh.clone());
                        found.add(&row);
                        found_rows.borrow_mut().push(row.upcast());
                    }
                },
            );
        }
    });

    super::page(&[&state, &mine, &found]).upcast()
}

fn paired_row(device: &Device) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(&device.name)
        .subtitle(if device.connected {
            "Verbunden"
        } else {
            "Nicht verbunden"
        })
        .build();
    row.add_prefix(&gtk::Image::from_icon_name("bluetooth-symbolic"));
    let toggle = widgets::row_button(if device.connected {
        "Trennen"
    } else {
        "Verbinden"
    });
    let (mac, connected) = (device.mac.clone(), device.connected);
    toggle.connect_clicked({
        let row = row.clone();
        move |button| {
            let (mac, row, button) = (mac.clone(), row.clone(), button.clone());
            button.set_sensitive(false);
            sys::background(
                move || {
                    sys::run(
                        "bluetoothctl",
                        &[if connected { "disconnect" } else { "connect" }, &mac],
                    )
                },
                move |result| {
                    button.set_sensitive(true);
                    match result {
                        Ok(_) => {
                            row.set_subtitle(if connected {
                                "Nicht verbunden"
                            } else {
                                "Verbunden"
                            });
                            button.set_label(if connected { "Verbinden" } else { "Trennen" });
                        }
                        Err(e) => widgets::toast(&row, &format!("Fehlgeschlagen: {e}")),
                    }
                },
            );
        }
    });
    let remove = gtk::Button::from_icon_name("user-trash-symbolic");
    remove.add_css_class("flat");
    remove.set_valign(gtk::Align::Center);
    remove.set_tooltip_text(Some("Gerät entfernen"));
    let mac = device.mac.clone();
    remove.connect_clicked({
        let row = row.clone();
        move |_| {
            if sys::run("bluetoothctl", &["remove", &mac]).is_ok() {
                row.set_visible(false);
            }
        }
    });
    row.add_suffix(&toggle);
    row.add_suffix(&remove);
    row
}

fn new_row(device: &Device, refresh: Rc<dyn Fn()>) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(&device.name).build();
    let pair = widgets::row_button("Koppeln");
    let mac = device.mac.clone();
    pair.connect_clicked({
        let row = row.clone();
        move |button| {
            button.set_sensitive(false);
            let (mac, row, refresh) = (mac.clone(), row.clone(), refresh.clone());
            sys::background(
                move || {
                    sys::run("bluetoothctl", &["pair", &mac])?;
                    sys::run("bluetoothctl", &["trust", &mac])?;
                    sys::run("bluetoothctl", &["connect", &mac])
                },
                move |result| match result {
                    Ok(_) => {
                        row.set_visible(false);
                        refresh();
                    }
                    Err(_) => widgets::toast(&row, "Koppeln fehlgeschlagen; braucht das Gerät eine PIN, im Terminal mit bluetoothctl koppeln"),
                },
            );
        }
    });
    row.add_suffix(&pair);
    row
}
