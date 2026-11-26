//! Ton: output and input device, volume and mute (PipeWire through pactl/wpctl).

use adw::prelude::*;
use serde_json::Value;

use crate::{sys, widgets};

struct Device {
    name: String,
    description: String,
}

fn devices(kind: &str) -> Vec<Device> {
    let text = sys::run("pactl", &["-f", "json", "list", kind]).unwrap_or_default();
    let Ok(Value::Array(list)) = serde_json::from_str::<Value>(&text) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|d| {
            let name = d["name"].as_str()?.to_owned();
            // Monitors of outputs are not microphones.
            if kind == "sources" && name.ends_with(".monitor") {
                return None;
            }
            Some(Device {
                description: d["description"].as_str().unwrap_or(&name).to_owned(),
                name,
            })
        })
        .collect()
}

/// (volume 0..1, muted) of a wpctl target such as @DEFAULT_AUDIO_SINK@.
fn volume(target: &str) -> (f64, bool) {
    let text = sys::run("wpctl", &["get-volume", target]).unwrap_or_default();
    let value = text
        .split_whitespace()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .unwrap_or(0.0);
    (value, text.contains("MUTED"))
}

pub fn build() -> gtk::Widget {
    if !sys::have("wpctl") || !sys::have("pactl") {
        return adw::StatusPage::builder()
            .icon_name("audio-volume-muted-symbolic")
            .title("Kein Ton")
            .description("PipeWire mit WirePlumber (wpctl, pactl) wird benötigt.")
            .build()
            .upcast();
    }
    let output = section(
        "Ausgabe",
        "sinks",
        "set-default-sink",
        "@DEFAULT_AUDIO_SINK@",
        "get-default-sink",
    );
    let input = section(
        "Eingabe",
        "sources",
        "set-default-source",
        "@DEFAULT_AUDIO_SOURCE@",
        "get-default-source",
    );
    let more = widgets::group("", None);
    if sys::have("pavucontrol") {
        more.add(&widgets::link(
            "Lautstärke pro Programm …",
            Some("Mixer (pavucontrol)"),
            || sys::spawn("pavucontrol", &[]),
        ));
    }
    super::page(&[&output, &input, &more]).upcast()
}

fn section(
    title: &str,
    kind: &'static str,
    set_default: &'static str,
    target: &'static str,
    get_default: &str,
) -> adw::PreferencesGroup {
    let group = widgets::group(title, None);
    let list = devices(kind);
    let current = sys::run("pactl", &[get_default])
        .map(|s| s.trim().to_owned())
        .unwrap_or_default();
    let labels: Vec<&str> = list.iter().map(|d| d.description.as_str()).collect();
    let device = widgets::combo(
        "Gerät",
        None,
        &labels,
        list.iter().position(|d| d.name == current).unwrap_or(0),
    );
    let names: Vec<String> = list.iter().map(|d| d.name.clone()).collect();
    device.connect_selected_notify(move |row| {
        if let Some(name) = names.get(row.selected() as usize) {
            if let Err(e) = sys::run("pactl", &[set_default, name]) {
                widgets::toast(row, &format!("Fehler: {e}"));
            }
        }
    });

    let (level, muted) = volume(target);
    let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    scale.set_value((level * 100.0).round());
    scale.set_hexpand(true);
    scale.set_valign(gtk::Align::Center);
    scale.connect_value_changed(move |scale| {
        let value = format!("{:.2}", scale.value() / 100.0);
        let _ = sys::run("wpctl", &["set-volume", "-l", "1.0", target, &value]);
    });
    let level_row = adw::ActionRow::builder().title("Lautstärke").build();
    level_row.add_suffix(&scale);
    let mute = widgets::switch("Stumm", None, muted);
    mute.connect_active_notify(move |row| {
        let _ = sys::run(
            "wpctl",
            &["set-mute", target, if row.is_active() { "1" } else { "0" }],
        );
    });

    group.add(&device);
    group.add(&level_row);
    group.add(&mute);
    group
}
