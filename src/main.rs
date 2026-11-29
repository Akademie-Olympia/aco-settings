//! ACO Einstellungen: the settings app of the ACO desktop.
//!
//! A native GTK 4 / libadwaita app. Every page talks to the desktop through the
//! same small tools the terminal uses (aco-theme, monitors.sh, wpctl, nmcli,
//! bluetoothctl, …), always without a shell (see `sys`). Nothing runs in the
//! background: the app starts on demand and keeps no daemon.
//!
//! `aco-settings [page]` opens a page directly, e.g. `aco-settings displays`.

mod conf;
mod pages;
mod sys;
mod widgets;

use adw::prelude::*;
use gtk::{gio, glib};

const APP_ID: &str = "org.aco.Settings";

fn main() -> glib::ExitCode {
    aco_common::i18n::init("aco-settings", &[("de", include_str!("../po/de.po"))]);
    let app = adw::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    app.connect_command_line(|app, cmdline| {
        let page = cmdline
            .arguments()
            .get(1)
            .and_then(|a| a.to_str().map(str::to_owned));
        present(app, page.as_deref());
        glib::ExitCode::SUCCESS
    });

    app.run()
}

/// Show the window (creating it on first use) and switch to `page` if given.
fn present(app: &adw::Application, page: Option<&str>) {
    let window = match app.active_window() {
        Some(window) => window,
        None => pages::build_window(app).upcast(),
    };
    if let Some(page) = page {
        pages::select(page);
    }
    window.present();
}
