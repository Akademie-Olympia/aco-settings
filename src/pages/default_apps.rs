//! Default apps: which app opens links, folders, music, videos, pictures, PDFs,
//! text and archives.
//!
//! Choices go through GIO into `~/.config/mimeapps.list` (the freedesktop
//! standard), so they apply at once everywhere: "Open" in the file manager,
//! links from other apps, `xdg-open`. The file manager's "Open with → Always
//! use" writes the same file. aco-hypr's `defaults.sh` only fills types that are
//! missing there, so a choice made here is never overwritten.

use std::cell::RefCell;
use std::rc::Rc;

use aco_common::tr;
use adw::prelude::*;
use gtk::gio;

use crate::widgets;

struct Category {
    title: String,
    subtitle: String,
    /// The type that decides the current app and the list of apps.
    primary: &'static str,
    /// All types the choice is written for (when the app supports them).
    types: &'static [&'static str],
    /// The ACO app for "Use the ACO apps", if there is one.
    aco: Option<&'static str>,
}

const AUDIO: &[&str] = &[
    "audio/mpeg", "audio/flac", "audio/x-flac", "audio/ogg", "audio/x-vorbis+ogg", "audio/opus", "audio/x-wav",
    "audio/mp4", "audio/x-m4a", "audio/aac", "audio/x-aiff",
];
const VIDEO: &[&str] = &[
    "video/mp4", "video/x-matroska", "video/webm", "video/quicktime", "video/x-msvideo", "video/vnd.avi",
    "video/mpeg", "video/ogg", "video/mp2t", "video/x-flv", "video/3gpp", "video/x-ms-wmv",
];
const IMAGE: &[&str] = &[
    "image/jpeg", "image/png", "image/gif", "image/webp", "image/tiff", "image/bmp", "image/avif", "image/heif",
    "image/svg+xml",
];
const ARCHIVE: &[&str] = &[
    "application/zip", "application/x-tar", "application/x-compressed-tar", "application/x-xz-compressed-tar",
    "application/x-zstd-compressed-tar", "application/x-bzip-compressed-tar", "application/x-7z-compressed",
    "application/vnd.rar", "application/x-rar",
];

fn categories() -> Vec<Category> {
    let category = |title: String, subtitle: String, primary, types, aco| Category { title, subtitle, primary, types, aco };
    vec![
        category(
            tr!("Web browser"),
            tr!("Links and web pages"),
            "x-scheme-handler/https",
            &["x-scheme-handler/http", "x-scheme-handler/https", "text/html", "application/xhtml+xml"],
            None,
        ),
        category(tr!("Email"), tr!("Email addresses (mailto links)"), "x-scheme-handler/mailto", &["x-scheme-handler/mailto"], None),
        category(tr!("Calendar"), tr!("Invitations and calendar files"), "text/calendar", &["text/calendar"], None),
        category(tr!("Folders"), tr!("The file manager"), "inode/directory", &["inode/directory"], Some("org.aco.Files.desktop")),
        category(tr!("Music"), tr!("Audio files"), "audio/mpeg", AUDIO, Some("org.aco.Music.desktop")),
        category(tr!("Videos"), tr!("Films and clips"), "video/mp4", VIDEO, Some("org.aco.Video.desktop")),
        category(tr!("Pictures"), tr!("Photos and images"), "image/jpeg", IMAGE, Some("org.aco.Images.desktop")),
        category(tr!("PDF documents"), tr!("PDF files"), "application/pdf", &["application/pdf"], Some("org.aco.Pdf.desktop")),
        category(tr!("Text"), tr!("Plain text and Markdown"), "text/plain", &["text/plain", "text/markdown"], Some("org.aco.Edit.desktop")),
        category(
            tr!("Archives"),
            tr!("ZIP, TAR, 7Z and RAR (the file manager also unpacks them itself)"),
            "application/zip",
            ARCHIVE,
            None,
        ),
    ]
}

/// Apps that can open `primary`, sorted by name; the current default first
/// when it would be missing otherwise.
fn candidates(primary: &str) -> (Vec<gio::AppInfo>, Option<usize>) {
    let mut apps: Vec<gio::AppInfo> = gio::AppInfo::all_for_type(primary)
        .into_iter()
        .filter(|app| app.should_show())
        .collect();
    let current = gio::AppInfo::default_for_type(primary, false);
    if let Some(current) = &current {
        if !apps.iter().any(|a| a.equal(current)) {
            apps.push(current.clone());
        }
    }
    apps.sort_by_key(|app| app.display_name().to_lowercase());
    apps.dedup_by(|a, b| a.equal(b));
    let selected = current.and_then(|c| apps.iter().position(|a| a.equal(&c)));
    (apps, selected)
}

/// Make `app` the default for the category's types it can open (the primary
/// type always).
fn choose(app: &gio::AppInfo, category: &Category) -> Result<(), String> {
    let supported: Vec<String> = app.supported_types().iter().map(|t| t.to_string()).collect();
    for mime in category.types {
        if *mime == category.primary || supported.iter().any(|t| t == mime) {
            app.set_as_default_for_type(mime).map_err(|e| e.to_string())?;
        }
    }
    if category.primary == "x-scheme-handler/https" && supported.iter().any(|t| t == "x-scheme-handler/about") {
        let _ = app.set_as_default_for_type("x-scheme-handler/about");
    }
    Ok(())
}

/// Show the app's icon, or a neutral one when the icon theme lacks it.
fn set_icon(image: &gtk::Image, app: Option<&gio::AppInfo>) {
    let theme = gtk::gdk::Display::default().map(|d| gtk::IconTheme::for_display(&d));
    match (app.and_then(|a| a.icon()), theme) {
        (Some(icon), Some(theme)) if theme.has_gicon(&icon) => image.set_from_gicon(&icon),
        _ => image.set_icon_name(Some("application-x-executable-symbolic")),
    }
}

fn app_icon(app: Option<&gio::AppInfo>) -> gtk::Image {
    let image = gtk::Image::new();
    set_icon(&image, app);
    image.set_pixel_size(24);
    image
}

/// A row with the apps for one category; changes apply at once.
fn row(category: Category) -> adw::ActionRow {
    let (apps, selected) = candidates(category.primary);
    if apps.is_empty() {
        let row = adw::ActionRow::builder()
            .title(&category.title)
            .subtitle(tr!("No suitable app is installed"))
            .build();
        row.add_prefix(&app_icon(None));
        return row;
    }
    let names: Vec<String> = apps.iter().map(|a| a.display_name().to_string()).collect();
    let mut labels: Vec<&str> = names.iter().map(String::as_str).collect();
    let unset = tr!("Not chosen");
    if selected.is_none() {
        labels.insert(0, &unset);
    }
    let combo = adw::ComboRow::builder()
        .title(&category.title)
        .subtitle(&category.subtitle)
        .model(&gtk::StringList::new(&labels))
        .selected(selected.unwrap_or(0) as u32)
        .build();
    let icon = app_icon(selected.map(|i| &apps[i]));
    combo.add_prefix(&icon);
    let offset = usize::from(selected.is_none());
    let category = Rc::new(category);
    combo.connect_selected_notify(move |combo| {
        let Some(index) = (combo.selected() as usize).checked_sub(offset) else { return };
        let Some(app) = apps.get(index) else { return };
        match choose(app, &category) {
            Ok(()) => {
                set_icon(&icon, Some(app));
                widgets::toast(combo, &tr!("{} is now the default for {}", app.display_name(), category.title));
            }
            Err(e) => widgets::toast(combo, &tr!("Not changed: {}", e)),
        }
    });
    combo.upcast()
}

pub fn build() -> gtk::Widget {
    let group = widgets::group(
        &tr!("Open with"),
        Some(&tr!("Which app opens a file or link when you double-click it or open it from another app.")),
    );
    let rows: Rc<RefCell<Vec<gtk::Widget>>> = Rc::default();
    let fill = {
        let (group, rows) = (group.downgrade(), rows.clone());
        move || {
            let Some(group) = group.upgrade() else { return };
            widgets::clear(&group, &rows);
            for category in categories() {
                let row = row(category);
                group.add(&row);
                rows.borrow_mut().push(row.upcast());
            }
        }
    };
    fill();

    let reset = widgets::group(&tr!("ACO apps"), None);
    let aco = adw::ActionRow::builder()
        .title(tr!("Use the ACO apps"))
        .subtitle(tr!("Files, Music, Video, Images, PDF and Editor where they are installed"))
        .activatable(true)
        .build();
    aco.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    aco.connect_activated(move |row| {
        let mut changed = 0;
        for category in categories() {
            let Some(id) = category.aco else { continue };
            let Some(app) = gio::AppInfo::all().into_iter().find(|a| a.id().as_deref() == Some(id)) else {
                continue;
            };
            if choose(&app, &category).is_ok() {
                changed += 1;
            }
        }
        widgets::toast(row, &tr!("The ACO apps are the default for {} kinds of files now", changed));
        fill();
    });
    reset.add(&aco);
    super::page(&[&group, &reset]).upcast()
}
