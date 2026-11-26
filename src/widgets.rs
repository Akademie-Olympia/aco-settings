//! Small helpers for the libadwaita rows every page uses.

use adw::prelude::*;

/// A preferences group with a title and optional description.
pub fn group(title: &str, description: Option<&str>) -> adw::PreferencesGroup {
    let group = adw::PreferencesGroup::builder().title(title).build();
    if let Some(description) = description {
        group.set_description(Some(description));
    }
    group
}

/// A drop-down row with fixed choices; `selected` is the index shown first.
pub fn combo(
    title: &str,
    subtitle: Option<&str>,
    items: &[&str],
    selected: usize,
) -> adw::ComboRow {
    let row = adw::ComboRow::builder()
        .title(title)
        .model(&gtk::StringList::new(items))
        .selected(selected as u32)
        .build();
    if let Some(subtitle) = subtitle {
        row.set_subtitle(subtitle);
    }
    row
}

/// An on/off row.
pub fn switch(title: &str, subtitle: Option<&str>, active: bool) -> adw::SwitchRow {
    let row = adw::SwitchRow::builder()
        .title(title)
        .active(active)
        .build();
    if let Some(subtitle) = subtitle {
        row.set_subtitle(subtitle);
    }
    row
}

/// A plain information row: title on the left, value on the right. Long
/// values are shortened with "…" and shown in full as a tooltip.
pub fn info(title: &str, value: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(title).build();
    let label = gtk::Label::builder()
        .label(value)
        .selectable(true)
        .xalign(1.0)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .max_width_chars(42)
        .tooltip_text(value)
        .build();
    label.add_css_class("dim-label");
    row.add_suffix(&label);
    row
}

/// A row that runs `action` when clicked, with an arrow like a link.
pub fn link(title: &str, subtitle: Option<&str>, action: impl Fn() + 'static) -> adw::ActionRow {
    let row = adw::ActionRow::builder()
        .title(title)
        .activatable(true)
        .build();
    if let Some(subtitle) = subtitle {
        row.set_subtitle(subtitle);
    }
    row.add_suffix(&gtk::Image::from_icon_name("go-next-symbolic"));
    row.connect_activated(move |_| action());
    row
}

/// A small flat button for the end of a row.
pub fn row_button(label: &str) -> gtk::Button {
    let button = gtk::Button::builder()
        .label(label)
        .valign(gtk::Align::Center)
        .build();
    button.add_css_class("flat");
    button
}

/// Show a short message at the bottom of the window that contains `widget`.
pub fn toast(widget: &impl IsA<gtk::Widget>, message: &str) {
    if let Some(overlay) = widget
        .ancestor(adw::ToastOverlay::static_type())
        .and_then(|w| w.downcast::<adw::ToastOverlay>().ok())
    {
        overlay.add_toast(adw::Toast::new(message));
    }
}

/// Remove every row a group got from earlier refreshes.
pub fn clear(group: &adw::PreferencesGroup, rows: &std::cell::RefCell<Vec<gtk::Widget>>) {
    for row in rows.borrow_mut().drain(..) {
        group.remove(&row);
    }
}
