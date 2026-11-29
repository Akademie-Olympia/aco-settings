//! The window: a sidebar of pages on the left, the selected page on the right.
//! Pages are built the first time they are shown, so the app opens at once.

mod about;
mod appearance;
mod bluetooth;
mod date_time;
mod default_apps;
mod displays;
mod network;
mod notifications;
mod power;
mod screenshots;
mod sound;
mod wallpaper;
mod windows;

use std::cell::RefCell;

use aco_common::i18n::tr;
use adw::prelude::*;
use gtk::{gio, glib};

struct Page {
    id: &'static str,
    section: &'static str,
    title: &'static str,
    icon: &'static str,
    summary: &'static str,
    keywords: &'static str,
    build: fn() -> gtk::Widget,
}

const PAGES: &[Page] = &[
    Page {
        id: "network",
        section: "Verbindungen",
        title: "WLAN & Netzwerk",
        icon: "network-wireless-symbolic",
        summary: "Netzwerkverbindungen und verfügbare WLANs verwalten.",
        keywords: "wifi wlan internet verbindung ethernet lan",
        build: network::build,
    },
    Page {
        id: "bluetooth",
        section: "Verbindungen",
        title: "Bluetooth",
        icon: "bluetooth-symbolic",
        summary: "Geräte koppeln und Verbindungen verwalten.",
        keywords: "kopfhörer maus tastatur koppeln",
        build: bluetooth::build,
    },
    Page {
        id: "displays",
        section: "Arbeitsplatz",
        title: "Bildschirme",
        icon: "video-display-symbolic",
        summary: "Monitore anordnen und Arbeitsflächen einrichten.",
        keywords: "monitor auflösung skalierung rotation spiegeln",
        build: displays::build,
    },
    Page {
        id: "appearance",
        section: "Arbeitsplatz",
        title: "Darstellung",
        icon: "applications-graphics-symbolic",
        summary: "Farben, Transparenz und Menüleiste anpassen.",
        keywords: "theme design hell dunkel akzent stil farbe",
        build: appearance::build,
    },
    Page {
        id: "wallpaper",
        section: "Arbeitsplatz",
        title: "Hintergrundbild",
        icon: "image-x-generic-symbolic",
        summary: "Ein Bild für den Desktop auswählen.",
        keywords: "wallpaper desktop hintergrund",
        build: wallpaper::build,
    },
    Page {
        id: "windows",
        section: "Arbeitsplatz",
        title: "Fenster",
        icon: "view-grid-symbolic",
        summary: "Festlegen, wie neue Fenster angeordnet werden.",
        keywords: "kacheln tiling schwebend floating",
        build: windows::build,
    },
    Page {
        id: "default-apps",
        section: "Arbeitsplatz",
        title: "Default apps",
        icon: "application-x-executable-symbolic",
        summary: "Choose which apps open links, folders, music, videos, pictures and documents.",
        keywords: "standard apps programme öffnen mit browser mail default applications open with mime",
        build: default_apps::build,
    },
    Page {
        id: "sound",
        section: "Gerät",
        title: "Ton",
        icon: "audio-volume-high-symbolic",
        summary: "Lautstärke, Lautsprecher und Mikrofon einstellen.",
        keywords: "audio mikrofon lautsprecher eingabe ausgabe",
        build: sound::build,
    },
    Page {
        id: "notifications",
        section: "Gerät",
        title: "Mitteilungen",
        icon: "preferences-system-notifications-symbolic",
        summary: "Mitteilungen und Ruhemodus steuern.",
        keywords: "benachrichtigung nicht stören ruhe",
        build: notifications::build,
    },
    Page {
        id: "screenshots",
        section: "Gerät",
        title: "Bildschirmfotos",
        icon: "camera-photo-symbolic",
        summary: "Speicherort und Aktionen für Bildschirmfotos festlegen.",
        keywords: "screenshot clipboard zwischenablage aufnahmen ordner",
        build: screenshots::build,
    },
    Page {
        id: "power",
        section: "Gerät",
        title: "Energie",
        icon: "battery-good-symbolic",
        summary: "Akkustand prüfen und Energieprofil wählen.",
        keywords: "akku batterie strom leistung",
        build: power::build,
    },
    Page {
        id: "date-time",
        section: "Gerät",
        title: "Date & time",
        icon: "preferences-system-time-symbolic",
        summary: "Clock format, time zone and automatic time.",
        keywords: "datum uhrzeit zeit zeitzone stunden 24 12 ntp clock time zone format date",
        build: date_time::build,
    },
    Page {
        id: "about",
        section: "Gerät",
        title: "System",
        icon: "computer-symbolic",
        summary: "Gerätedaten ansehen und einen Systembericht kopieren.",
        keywords: "hardware version ram cpu gpu prozessor speicher",
        build: about::build,
    },
];

struct Shell {
    list: glib::WeakRef<gtk::ListBox>,
    search: glib::WeakRef<gtk::SearchEntry>,
}

thread_local! {
    static SHELL: RefCell<Option<Shell>> = const { RefCell::new(None) };
}

pub fn build_window(app: &adw::Application) -> adw::ApplicationWindow {
    let stack = gtk::Stack::builder().vexpand(true).build();
    let title = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["aco-page-title"])
        .build();
    let summary = gtk::Label::builder()
        .xalign(0.0)
        .wrap(true)
        .css_classes(["dim-label"])
        .build();
    let heading = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(4)
        .css_classes(["aco-page-heading"])
        .build();
    heading.append(&title);
    heading.append(&summary);
    let heading = adw::Clamp::builder()
        .maximum_size(624)
        .tightening_threshold(624)
        .css_classes(["aco-page-header"])
        .child(&heading)
        .build();
    let body = gtk::Box::new(gtk::Orientation::Vertical, 0);
    body.add_css_class("aco-settings-body");
    body.append(&heading);
    body.append(&stack);
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&body));

    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .css_classes(["aco-navigation"])
        .build();
    let search = gtk::SearchEntry::builder()
        .placeholder_text("Einstellung suchen")
        .css_classes(["aco-nav-search"])
        .build();
    let mut rows = Vec::new();
    for page in PAGES {
        let row_box = gtk::Box::builder().spacing(10).build();
        row_box.append(&gtk::Image::from_icon_name(page.icon));
        row_box.append(&gtk::Label::builder().label(tr(page.title)).xalign(0.0).build());
        let row = gtk::ListBoxRow::builder()
            .child(&row_box)
            .name(page.id)
            .build();
        list.append(&row);
        rows.push((row, page));
    }
    list.set_header_func(|row, previous| {
        let section = |row: &gtk::ListBoxRow| {
            PAGES
                .iter()
                .find(|page| page.id == row.widget_name().as_str())
                .map(|page| page.section)
        };
        let section_name = section(row);
        if section_name != previous.and_then(section) {
            row.set_header(Some(
                &gtk::Label::builder()
                    .label(section_name.unwrap_or_default())
                    .xalign(0.0)
                    .css_classes(["aco-nav-heading"])
                    .build(),
            ));
        } else {
            row.set_header(gtk::Widget::NONE);
        }
    });
    let sidebar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    sidebar.add_css_class("aco-rail");
    sidebar.append(&search);
    let empty = gtk::Label::builder()
        .label("Keine passenden Einstellungen")
        .wrap(true)
        .justify(gtk::Justification::Center)
        .css_classes(["dim-label"])
        .margin_top(14)
        .margin_start(12)
        .margin_end(12)
        .visible(false)
        .build();
    sidebar.append(&empty);
    sidebar.append(
        &gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .child(&list)
            .vexpand(true)
            .build(),
    );

    search.connect_search_changed({
        let list = list.downgrade();
        move |entry| {
            let query = entry.text().trim().to_lowercase();
            let mut any = false;
            for (row, page) in &rows {
                let words = format!(
                    "{} {} {} {}",
                    page.title.to_lowercase(),
                    tr(page.title).to_lowercase(),
                    page.keywords,
                    page.id
                );
                let visible = query.split_whitespace().all(|word| words.contains(word));
                row.set_visible(visible);
                any |= visible;
            }
            if let Some(list) = list.upgrade() {
                list.invalidate_headers();
            }
            empty.set_visible(!any);
        }
    });

    let split = adw::NavigationSplitView::builder()
        .sidebar(
            &adw::NavigationPage::builder()
                .title("Einstellungen")
                .child(&sidebar)
                .build(),
        )
        .content(
            &adw::NavigationPage::builder()
                .title("Einstellung")
                .child(&toasts)
                .build(),
        )
        .min_sidebar_width(208.0)
        .max_sidebar_width(240.0)
        .build();

    list.connect_row_selected({
        let split = split.downgrade();
        move |_, row| {
            let Some(row) = row else { return };
            let id = row.widget_name();
            let Some(page) = PAGES.iter().find(|p| p.id == id.as_str()) else {
                return;
            };
            if stack.child_by_name(page.id).is_none() {
                stack.add_named(&(page.build)(), Some(page.id));
            }
            stack.set_visible_child_name(page.id);
            title.set_label(&tr(page.title));
            summary.set_label(&tr(page.summary));
            if let Some(split) = split.upgrade() {
                split.set_show_content(true);
            }
        }
    });
    list.connect_row_activated({
        let split = split.downgrade();
        move |list, row| {
            list.select_row(Some(row));
            if let Some(split) = split.upgrade() {
                split.set_show_content(true);
            }
        }
    });
    search.connect_activate({
        let list = list.downgrade();
        move |_| {
            let Some(list) = list.upgrade() else { return };
            let mut index = 0;
            while let Some(row) = list.row_at_index(index) {
                if row.is_visible() {
                    row.activate();
                    break;
                }
                index += 1;
            }
        }
    });

    let header = adw::HeaderBar::builder()
        .title_widget(&adw::WindowTitle::new("Einstellungen", ""))
        .css_classes(["aco-titlebar"])
        .build();
    let back = gtk::Button::builder()
        .icon_name("go-previous-symbolic")
        .tooltip_text("Zurück zur Übersicht")
        .build();
    header.pack_start(&back);
    back.connect_clicked({
        let split = split.downgrade();
        move |_| {
            if let Some(split) = split.upgrade() {
                split.set_show_content(false);
            }
        }
    });
    let update_back = {
        let back = back.downgrade();
        move |split: &adw::NavigationSplitView| {
            if let Some(back) = back.upgrade() {
                back.set_visible(split.is_collapsed() && split.shows_content());
            }
        }
    };
    update_back(&split);
    split.connect_collapsed_notify(update_back.clone());
    split.connect_show_content_notify(update_back);

    let layout = adw::ToolbarView::new();
    layout.add_top_bar(&header);
    layout.set_content(Some(&split));
    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Einstellungen")
        .default_width(960)
        .default_height(700)
        .width_request(360)
        .height_request(360)
        .css_classes(["aco-workspace"])
        .content(&layout)
        .build();

    let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        640.0,
        adw::LengthUnit::Sp,
    ));
    breakpoint.add_setter(&split, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(breakpoint);

    let find = gio::SimpleAction::new("find", None);
    find.connect_activate({
        let search = search.downgrade();
        let split = split.downgrade();
        move |_, _| {
            if let (Some(split), Some(search)) = (split.upgrade(), search.upgrade()) {
                if split.is_collapsed() {
                    split.set_show_content(false);
                }
                search.grab_focus();
                search.select_region(0, -1);
            }
        }
    });
    window.add_action(&find);
    app.set_accels_for_action("win.find", &["<Primary>f"]);

    SHELL.replace(Some(Shell {
        list: list.downgrade(),
        search: search.downgrade(),
    }));
    select("appearance");
    split.set_show_content(false);
    window
}

/// Switch to the page with this id (unknown ids are ignored).
pub fn select(id: &str) {
    SHELL.with_borrow(|shell| {
        let Some(shell) = shell else { return };
        let (Some(list), Some(search)) = (shell.list.upgrade(), shell.search.upgrade()) else {
            return;
        };
        let mut index = 0;
        while let Some(row) = list.row_at_index(index) {
            if row.widget_name() == id {
                search.set_text("");
                row.set_visible(true);
                row.activate();
                break;
            }
            index += 1;
        }
    });
}

/// A scrolling preferences page holding `groups`.
pub fn page(groups: &[&adw::PreferencesGroup]) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::new();
    for group in groups {
        page.add(*group);
    }
    page
}
