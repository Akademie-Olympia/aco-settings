//! The window: a sidebar of pages on the left, the selected page on the right.
//! Pages are built the first time they are shown, so the app opens at once.

mod about;
mod appearance;
mod bluetooth;
mod displays;
mod network;
mod notifications;
mod power;
mod screenshots;
mod sound;
mod wallpaper;
mod windows;

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;

struct Page {
    id: &'static str,
    title: &'static str,
    icon: &'static str,
    build: fn() -> gtk::Widget,
}

const PAGES: &[Page] = &[
    Page {
        id: "network",
        title: "WLAN & Netzwerk",
        icon: "network-wireless-symbolic",
        build: network::build,
    },
    Page {
        id: "bluetooth",
        title: "Bluetooth",
        icon: "bluetooth-symbolic",
        build: bluetooth::build,
    },
    Page {
        id: "sound",
        title: "Ton",
        icon: "audio-volume-high-symbolic",
        build: sound::build,
    },
    Page {
        id: "displays",
        title: "Bildschirme",
        icon: "video-display-symbolic",
        build: displays::build,
    },
    Page {
        id: "appearance",
        title: "Darstellung",
        icon: "applications-graphics-symbolic",
        build: appearance::build,
    },
    Page {
        id: "wallpaper",
        title: "Hintergrundbild",
        icon: "image-x-generic-symbolic",
        build: wallpaper::build,
    },
    Page {
        id: "windows",
        title: "Fenster",
        icon: "view-grid-symbolic",
        build: windows::build,
    },
    Page {
        id: "notifications",
        title: "Mitteilungen",
        icon: "preferences-system-notifications-symbolic",
        build: notifications::build,
    },
    Page {
        id: "screenshots",
        title: "Bildschirmfotos",
        icon: "camera-photo-symbolic",
        build: screenshots::build,
    },
    Page {
        id: "power",
        title: "Energie",
        icon: "battery-good-symbolic",
        build: power::build,
    },
    Page {
        id: "about",
        title: "System",
        icon: "computer-symbolic",
        build: about::build,
    },
];

/// The handles `select` needs to switch pages from outside (command line).
struct Shell {
    list: gtk::ListBox,
}

thread_local! {
    static SHELL: RefCell<Option<Rc<Shell>>> = const { RefCell::new(None) };
}

pub fn build_window(app: &adw::Application) -> adw::ApplicationWindow {
    let stack = gtk::Stack::builder()
        .transition_type(gtk::StackTransitionType::Crossfade)
        .build();
    let content_page = adw::NavigationPage::builder()
        .title("Einstellungen")
        .build();
    let content_view = adw::ToolbarView::new();
    content_view.add_top_bar(&adw::HeaderBar::new());
    let toasts = adw::ToastOverlay::new();
    toasts.set_child(Some(&stack));
    content_view.set_content(Some(&toasts));
    content_page.set_child(Some(&content_view));

    let list = gtk::ListBox::builder()
        .selection_mode(gtk::SelectionMode::Single)
        .build();
    list.add_css_class("navigation-sidebar");
    for page in PAGES {
        let row_box = gtk::Box::builder()
            .spacing(12)
            .margin_top(6)
            .margin_bottom(6)
            .margin_start(6)
            .build();
        row_box.append(&gtk::Image::from_icon_name(page.icon));
        row_box.append(&gtk::Label::builder().label(page.title).xalign(0.0).build());
        let row = gtk::ListBoxRow::builder()
            .child(&row_box)
            .name(page.id)
            .build();
        list.append(&row);
    }
    let sidebar_view = adw::ToolbarView::new();
    sidebar_view.add_top_bar(&adw::HeaderBar::new());
    sidebar_view.set_content(Some(
        &gtk::ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .build(),
    ));
    let sidebar_page = adw::NavigationPage::builder()
        .title("Einstellungen")
        .child(&sidebar_view)
        .build();

    let split = adw::NavigationSplitView::builder()
        .sidebar(&sidebar_page)
        .content(&content_page)
        .min_sidebar_width(220.0)
        .build();

    let built: Rc<RefCell<Vec<&'static str>>> = Rc::default();
    list.connect_row_selected({
        let split = split.clone();
        move |_, row| {
            let Some(row) = row else { return };
            let id = row.widget_name();
            let Some(page) = PAGES.iter().find(|p| p.id == id.as_str()) else {
                return;
            };
            if !built.borrow().contains(&page.id) {
                stack.add_named(&(page.build)(), Some(page.id));
                built.borrow_mut().push(page.id);
            }
            stack.set_visible_child_name(page.id);
            content_page.set_title(page.title);
            split.set_show_content(true);
        }
    });

    let window = adw::ApplicationWindow::builder()
        .application(app)
        .title("Einstellungen")
        .default_width(980)
        .default_height(700)
        .content(&split)
        .build();

    // Narrow windows show one pane at a time, like the phone layout.
    let breakpoint = adw::Breakpoint::new(adw::BreakpointCondition::new_length(
        adw::BreakpointConditionLengthType::MaxWidth,
        640.0,
        adw::LengthUnit::Sp,
    ));
    breakpoint.add_setter(&split, "collapsed", Some(&true.to_value()));
    window.add_breakpoint(breakpoint);

    if let Some(first) = list.row_at_index(0) {
        list.select_row(Some(&first));
    }
    SHELL.with(|shell| *shell.borrow_mut() = Some(Rc::new(Shell { list })));
    window
}

/// Switch to the page with this id (unknown ids are ignored).
pub fn select(_window: &gtk::Window, id: &str) {
    SHELL.with(|shell| {
        let Some(shell) = shell.borrow().clone() else {
            return;
        };
        if let Some(index) = PAGES.iter().position(|p| p.id == id) {
            if let Some(row) = shell.list.row_at_index(index as i32) {
                shell.list.select_row(Some(&row));
            }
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
