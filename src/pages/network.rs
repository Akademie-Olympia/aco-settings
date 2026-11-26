//! WLAN & Netzwerk: switch Wi-Fi, see the connection, join networks (nmcli).

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

use crate::{sys, widgets};

struct Network {
    ssid: String,
    signal: u32,
    secured: bool,
    in_use: bool,
}

/// Split a line of `nmcli -t` output: fields are separated by ':' and a
/// literal ':' or '\' inside a value is escaped with '\'.
fn terse_fields(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    fields.last_mut().unwrap().push(next);
                }
            }
            ':' => fields.push(String::new()),
            _ => fields.last_mut().unwrap().push(c),
        }
    }
    fields
}

fn scan() -> Vec<Network> {
    let text = sys::run(
        "nmcli",
        &[
            "-t",
            "-f",
            "IN-USE,SIGNAL,SECURITY,SSID",
            "device",
            "wifi",
            "list",
            "--rescan",
            "auto",
        ],
    )
    .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    text.lines()
        .map(terse_fields)
        .filter(|f| f.len() >= 4 && !f[3].is_empty())
        .filter(|f| seen.insert(f[3].clone()))
        .map(|f| Network {
            in_use: f[0] == "*",
            signal: f[1].parse().unwrap_or(0),
            secured: !f[2].is_empty() && f[2] != "--",
            ssid: f[3].clone(),
        })
        .collect()
}

fn known(ssid: &str) -> bool {
    sys::run("nmcli", &["-t", "-f", "NAME", "connection", "show"])
        .unwrap_or_default()
        .lines()
        .map(|l| terse_fields(l).remove(0))
        .any(|name| name == ssid)
}

fn signal_icon(signal: u32) -> &'static str {
    match signal {
        75.. => "network-wireless-signal-excellent-symbolic",
        50.. => "network-wireless-signal-good-symbolic",
        25.. => "network-wireless-signal-ok-symbolic",
        _ => "network-wireless-signal-weak-symbolic",
    }
}

/// Join `ssid`; a new secured network gets its password through a file only
/// the user can read, never on the command line.
fn connect(ssid: &str, password: Option<&str>) -> Result<(), String> {
    if known(ssid) {
        return sys::run("nmcli", &["connection", "up", "id", ssid]).map(drop);
    }
    let Some(password) = password else {
        return sys::run("nmcli", &["device", "wifi", "connect", ssid]).map(drop);
    };
    let secret = sys::SecretFile::new(&format!("802-11-wireless-security.psk:{password}\n"))
        .map_err(|e| e.to_string())?;
    sys::run(
        "nmcli",
        &[
            "connection",
            "add",
            "type",
            "wifi",
            "con-name",
            ssid,
            "ssid",
            ssid,
            "wifi-sec.key-mgmt",
            "wpa-psk",
        ],
    )?;
    let path = secret.path().to_string_lossy().into_owned();
    sys::run(
        "nmcli",
        &["connection", "up", "id", ssid, "passwd-file", &path],
    )
    .map(drop)
    .inspect_err(|_| {
        let _ = sys::run("nmcli", &["connection", "delete", "id", ssid]);
    })
}

pub fn build() -> gtk::Widget {
    if !sys::have("nmcli") {
        return adw::StatusPage::builder()
            .icon_name("network-wireless-disabled-symbolic")
            .title("NetworkManager fehlt")
            .description("WLAN wird mit NetworkManager (nmcli) eingerichtet.")
            .build()
            .upcast();
    }
    let status = widgets::group("Verbindung", None);
    let radio_on = sys::run("nmcli", &["radio", "wifi"])
        .map(|s| s.trim() == "enabled")
        .unwrap_or(false);
    let wifi = widgets::switch("WLAN", None, radio_on);
    status.add(&wifi);
    let connections =
        sys::run("nmcli", &["-t", "-f", "TYPE,STATE,CONNECTION", "device"]).unwrap_or_default();
    for f in connections.lines().map(terse_fields) {
        if f.len() >= 3 && f[1] == "connected" && f[0] != "loopback" {
            status.add(&widgets::info(
                if f[0] == "wifi" { "WLAN" } else { "Kabel" },
                &f[2],
            ));
        }
    }

    let networks = widgets::group("Netzwerke", None);
    let refresh = gtk::Button::from_icon_name("view-refresh-symbolic");
    refresh.add_css_class("flat");
    refresh.set_tooltip_text(Some("Neu suchen"));
    networks.set_header_suffix(Some(&refresh));
    let rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::default();

    let fill: Rc<dyn Fn()> = Rc::new({
        let (networks, rows) = (networks.clone(), rows.clone());
        move || {
            let (networks, rows) = (networks.clone(), rows.clone());
            sys::background(scan, move |list| {
                widgets::clear(&networks, &rows);
                for net in list {
                    let row = network_row(&net);
                    networks.add(&row);
                    rows.borrow_mut().push(row.upcast());
                }
            });
        }
    });
    fill();
    refresh.connect_clicked({
        let fill = fill.clone();
        move |_| fill()
    });
    wifi.connect_active_notify({
        let fill = fill.clone();
        move |row| {
            let _ = sys::run(
                "nmcli",
                &["radio", "wifi", if row.is_active() { "on" } else { "off" }],
            );
            fill();
        }
    });

    let more = widgets::group("", None);
    more.add(&widgets::link(
        "Erweitert …",
        Some("VPN, feste IP-Adressen und mehr (nmtui)"),
        || {
            sys::spawn("kitty", &["-e", "nmtui"]);
        },
    ));
    super::page(&[&status, &networks, &more]).upcast()
}

fn network_row(net: &Network) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(&net.ssid).build();
    row.add_prefix(&gtk::Image::from_icon_name(signal_icon(net.signal)));
    if net.secured {
        row.add_suffix(&gtk::Image::from_icon_name("system-lock-screen-symbolic"));
    }
    if net.in_use {
        row.set_subtitle("Verbunden");
        return row;
    }
    let button = widgets::row_button("Verbinden");
    let (ssid, secured) = (net.ssid.clone(), net.secured);
    button.connect_clicked(move |button| {
        if secured && !known(&ssid) {
            ask_password(button, ssid.clone());
        } else {
            join(button, ssid.clone(), None);
        }
    });
    row.add_suffix(&button);
    row
}

fn join(widget: &impl IsA<gtk::Widget>, ssid: String, password: Option<String>) {
    let widget = widget.clone().upcast::<gtk::Widget>();
    widgets::toast(&widget, &format!("Verbinde mit {ssid} …"));
    let name = ssid.clone();
    sys::background(
        move || connect(&name, password.as_deref()),
        move |result| match result {
            Ok(()) => widgets::toast(&widget, &format!("Verbunden mit {ssid}")),
            Err(e) => widgets::toast(&widget, &format!("Verbindung fehlgeschlagen: {e}")),
        },
    );
}

fn ask_password(widget: &gtk::Button, ssid: String) {
    let dialog = adw::AlertDialog::new(Some(&format!("Passwort für „{ssid}“")), None);
    let entry = gtk::PasswordEntry::builder()
        .show_peek_icon(true)
        .activates_default(true)
        .build();
    dialog.set_extra_child(Some(&entry));
    dialog.add_response("cancel", "Abbrechen");
    dialog.add_response("connect", "Verbinden");
    dialog.set_response_appearance("connect", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("connect"));
    let target = widget.clone();
    dialog.connect_response(None, move |_, response| {
        if response == "connect" {
            join(&target, ssid.clone(), Some(entry.text().to_string()));
        }
    });
    dialog.present(Some(widget));
}
