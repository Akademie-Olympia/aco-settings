//! Energie: battery state from /sys and the energy mode of power-profiles-daemon
//! (over D-Bus with busctl, so no Python tool is needed).

use std::path::{Path, PathBuf};

use adw::prelude::*;
use serde_json::Value;

use crate::{sys, widgets};

const PPD: [&str; 3] = [
    "net.hadess.PowerProfiles",
    "/net/hadess/PowerProfiles",
    "net.hadess.PowerProfiles",
];

fn battery() -> Option<PathBuf> {
    std::fs::read_dir("/sys/class/power_supply")
        .ok()?
        .flatten()
        .map(|e| e.path())
        .find(|p| {
            std::fs::read_to_string(p.join("type"))
                .map(|t| t.trim() == "Battery")
                .unwrap_or(false)
        })
}

fn read(dir: &Path, name: &str) -> Option<i64> {
    std::fs::read_to_string(dir.join(name))
        .ok()?
        .trim()
        .parse()
        .ok()
}

fn profiles() -> Option<(Vec<String>, String)> {
    let mut args = vec!["--system", "--json=short", "get-property"];
    args.extend(PPD);
    args.push("Profiles");
    let text = sys::run("busctl", &args).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    let list = value["data"]
        .as_array()?
        .iter()
        .filter_map(|p| p["Profile"]["data"].as_str().map(str::to_owned))
        .collect();
    let mut args = vec!["--system", "get-property"];
    args.extend(PPD);
    args.push("ActiveProfile");
    let active = sys::run("busctl", &args)
        .ok()?
        .split('"')
        .nth(1)?
        .to_owned();
    Some((list, active))
}

fn label(profile: &str) -> &str {
    match profile {
        "power-saver" => "Energiesparen",
        "balanced" => "Ausgewogen",
        "performance" => "Leistung",
        other => other,
    }
}

pub fn build() -> gtk::Widget {
    let state = widgets::group("Akku", None);
    match battery() {
        Some(dir) => {
            let capacity = read(&dir, "capacity").unwrap_or(0);
            let status = std::fs::read_to_string(dir.join("status")).unwrap_or_default();
            let status = match status.trim() {
                "Discharging" => "Entlädt",
                "Charging" => "Lädt",
                "Full" => "Voll",
                _ => "Am Netz",
            };
            state.add(&widgets::info(
                "Ladung",
                &format!("{capacity} % · {status}"),
            ));
            if let (Some(now), Some(power)) = (read(&dir, "energy_now"), read(&dir, "power_now")) {
                if power > 0 {
                    let hours = now as f64 / power as f64;
                    if status == "Entlädt" {
                        state.add(&widgets::info(
                            "Restzeit",
                            &format!("{}:{:02} h", hours as i64, (hours.fract() * 60.0) as i64),
                        ));
                    }
                    state.add(&widgets::info(
                        "Verbrauch",
                        &format!("{:.1} W", power as f64 / 1_000_000.0),
                    ));
                }
            }
            if let (Some(full), Some(design)) =
                (read(&dir, "energy_full"), read(&dir, "energy_full_design"))
            {
                if design > 0 {
                    state.add(&widgets::info(
                        "Zustand",
                        &format!("{} % der ursprünglichen Kapazität", full * 100 / design),
                    ));
                }
            }
        }
        None => state.add(&widgets::info("Stromversorgung", "Kein Akku · Netzbetrieb")),
    }

    let mode = widgets::group("Energiemodus", None);
    if let Some((list, active)) = profiles() {
        let labels: Vec<&str> = list.iter().map(|p| label(p)).collect();
        let row = widgets::combo(
            "Modus",
            Some("Wie viel Leistung das System nutzen darf"),
            &labels,
            list.iter().position(|p| *p == active).unwrap_or(0),
        );
        row.connect_selected_notify(move |row| {
            if let Some(profile) = list.get(row.selected() as usize) {
                let mut args = vec!["--system", "set-property"];
                args.extend(PPD);
                args.extend(["ActiveProfile", "s", profile.as_str()]);
                if let Err(e) = sys::run("busctl", &args) {
                    widgets::toast(row, &format!("Fehler: {e}"));
                }
            }
        });
        mode.add(&row);
    } else {
        mode.add(&widgets::info(
            "Energiemodi",
            "power-profiles-daemon läuft nicht",
        ));
    }
    super::page(&[&state, &mode]).upcast()
}
