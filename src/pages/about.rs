//! System: what this computer is and runs, with a report to copy for support.

use adw::prelude::*;

use crate::{sys, widgets};

fn os_name() -> String {
    std::fs::read_to_string("/etc/os-release")
        .unwrap_or_default()
        .lines()
        .find_map(|l| l.strip_prefix("PRETTY_NAME="))
        .map(|v| v.trim_matches('"').to_owned())
        .unwrap_or_else(|| "Linux".into())
}

fn first_line(path: &str) -> String {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .next()
        .unwrap_or_default()
        .trim()
        .to_owned()
}

fn cpu() -> String {
    let info = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let model = info
        .lines()
        .find_map(|l| l.strip_prefix("model name"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, v)| v.trim().to_owned());
    let threads = info.lines().filter(|l| l.starts_with("processor")).count();
    format!(
        "{} · {threads} Threads",
        model.unwrap_or_else(|| "Unbekannt".into())
    )
}

fn memory() -> String {
    let info = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let kib: f64 = info
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap_or(0.0);
    format!("{:.1} GB", kib / 1024.0 / 1024.0)
}

fn graphics() -> String {
    sys::run("lspci", &[])
        .unwrap_or_default()
        .lines()
        .filter(|l| {
            l.contains("VGA") || l.contains("3D controller") || l.contains("Display controller")
        })
        .filter_map(|l| l.split_once(": ").map(|(_, name)| name))
        .collect::<Vec<_>>()
        .join("\n")
}

/// "Hyprland 0.57.2" from the first words of `Hyprland --version`.
fn desktop() -> String {
    sys::run("Hyprland", &["--version"])
        .ok()
        .and_then(|v| {
            v.lines()
                .next()
                .map(|l| l.split_whitespace().take(2).collect::<Vec<_>>().join(" "))
        })
        .unwrap_or_default()
}

pub fn build() -> gtk::Widget {
    let device = widgets::group("Dieses Gerät", None);
    let rows = [
        ("Name", first_line("/proc/sys/kernel/hostname")),
        ("System", os_name()),
        ("Kernel", first_line("/proc/sys/kernel/osrelease")),
        ("Prozessor", cpu()),
        ("Arbeitsspeicher", memory()),
        ("Grafik", graphics()),
        ("Oberfläche", desktop()),
    ];
    for (title, value) in &rows {
        if !value.is_empty() {
            device.add(&widgets::info(title, value));
        }
    }
    let report: String = rows.iter().map(|(t, v)| format!("{t}: {v}\n")).collect();
    let more = widgets::group("", None);
    more.add(&widgets::link(
        "Bericht kopieren",
        Some("Für Hilfe-Anfragen: Gerätedaten in die Zwischenablage"),
        move || {
            if let Some(display) = gtk::gdk::Display::default() {
                display.clipboard().set_text(&report);
            }
        },
    ));
    if sys::have("aco") {
        more.add(&widgets::link(
            "System aktualisieren …",
            Some("Pakete mit pacman auf den neuesten Stand bringen"),
            || {
                sys::spawn("kitty", &["-e", "aco", "update"]);
            },
        ));
    }
    super::page(&[&device, &more]).upcast()
}
