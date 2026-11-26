//! Hintergrundbild: every wallpaper of the library as a preview tile; a click
//! sets it for all monitors (`wallpaper.sh set NAME --all`).

use adw::prelude::*;

use crate::{sys, widgets};

struct Entry {
    name: String,
    path: String,
    current: bool,
}

fn library() -> Vec<Entry> {
    sys::run(&sys::script("wallpaper/wallpaper.sh"), &["list", "--tsv"])
        .unwrap_or_default()
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            Some(Entry {
                name: fields.next()?.to_owned(),
                path: fields.next()?.to_owned(),
                current: fields.next() == Some("1"),
            })
        })
        .collect()
}

pub fn build() -> gtk::Widget {
    let group = widgets::group(
        "Hintergrundbild",
        Some("Eigene Bilder in ~/Pictures/Wallpapers ablegen; das ACO-Bild folgt hell/dunkel und der Akzentfarbe."),
    );
    let flow = gtk::FlowBox::builder()
        .selection_mode(gtk::SelectionMode::None)
        .max_children_per_line(4)
        .min_children_per_line(2)
        .column_spacing(12)
        .row_spacing(12)
        .homogeneous(true)
        .build();
    group.add(&flow);

    // Reading the library may render the ACO image first: do it off the UI thread.
    let target = flow.clone();
    sys::background(library, move |entries| {
        for entry in entries {
            target.append(&tile(&entry));
        }
    });

    let more = widgets::group("", None);
    more.add(&widgets::link(
        "Pro Bildschirm wählen …",
        Some("Menü mit Vorschau für einzelne Monitore"),
        || {
            sys::spawn(&sys::script("wallpaper/wallpaper.sh"), &["tui"]);
        },
    ));
    super::page(&[&group, &more]).upcast()
}

fn tile(entry: &Entry) -> gtk::Button {
    let picture = gtk::Picture::for_filename(&entry.path);
    picture.set_content_fit(gtk::ContentFit::Cover);
    picture.set_size_request(180, 110);
    let frame = gtk::Frame::builder().child(&picture).build();
    let label = gtk::Label::builder()
        .label(if entry.current {
            format!("✓  {}", entry.name)
        } else {
            entry.name.clone()
        })
        .ellipsize(gtk::pango::EllipsizeMode::Middle)
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(6)
        .build();
    content.append(&frame);
    content.append(&label);
    let button = gtk::Button::builder()
        .child(&content)
        .tooltip_text(&entry.name)
        .build();
    button.add_css_class("flat");
    let name = entry.name.clone();
    button.connect_clicked(move |button| {
        let name = name.clone();
        let widget = button.clone();
        widgets::toast(button, "Wird gesetzt …");
        sys::background(
            move || {
                sys::run(
                    &sys::script("wallpaper/wallpaper.sh"),
                    &["set", &name, "--all"],
                )
            },
            move |result| {
                if let Err(e) = result {
                    widgets::toast(&widget, &format!("Fehler: {e}"));
                }
            },
        );
    });
    button
}
