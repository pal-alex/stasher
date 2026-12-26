//! Owns only the popup and its visible results. Emits user intent by entry ID.
mod keyboard;
mod list;
mod preview;
mod row;

use crate::{
    history::{Entry, EntryId},
    platform,
};
use gtk::{glib, prelude::*, ApplicationWindow, Orientation};
use list::Results;
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Copy)]
pub enum Action {
    Paste(EntryId),
    Copy(EntryId),
    Pin(EntryId),
    Remove(EntryId),
    Dismiss,
}

type Handler = Rc<dyn Fn(Action)>;

pub struct Popup {
    window: ApplicationWindow,
    search: gtk::Text,
    results: Rc<Results>,
    watcher: RefCell<Option<glib::SourceId>>,
}

impl Popup {
    pub fn new(app: &gtk::Application, on_action: impl Fn(Action) + 'static) -> Self {
        let handle: Handler = Rc::new(on_action);
        let window = ApplicationWindow::builder()
            .application(app)
            .title("Stasher")
            .default_width(448)
            .default_height(408)
            .resizable(false)
            .decorated(false)
            .build();
        window.add_css_class("stasher");
        let provider = gtk::CssProvider::new();
        provider.load_from_data(include_str!("style.css"));
        gtk::style_context_add_provider_for_display(
            &WidgetExt::display(&window),
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );

        let body = gtk::Box::new(Orientation::Vertical, 0);
        let header = gtk::Box::new(Orientation::Horizontal, 10);
        header.add_css_class("search");
        header.append(&drag_handle(&gtk::Image::from_icon_name(
            "edit-find-symbolic",
        )));
        let search = gtk::Text::builder()
            .hexpand(true)
            .placeholder_text("Search clipboard")
            .build();
        header.append(&search);
        let count = gtk::Label::new(None);
        count.add_css_class("subtle");
        header.append(&drag_handle(&count));
        // Keep the drag gesture out of text selection once a query is present.
        let top = gtk::Overlay::new();
        top.set_child(Some(&header));
        let empty_handle = gtk::WindowHandle::new();
        empty_handle.set_cursor_from_name(Some("grab"));
        top.add_overlay(&empty_handle);
        body.append(&top);
        let results = Results::new(count, handle.clone());
        body.append(&results.viewport);
        body.append(&drag_handle(&footer()));
        window.set_child(Some(&body));

        let list = results.clone();
        search.connect_changed(move |field| {
            let query = field.text();
            empty_handle.set_visible(query.is_empty());
            list.filter(&query);
        });
        keyboard::install(&window, results.clone(), handle.clone());
        let dismiss = handle.clone();
        window.connect_close_request(move |_| {
            dismiss(Action::Dismiss);
            glib::Propagation::Stop
        });
        window.connect_is_active_notify(move |window| {
            if !window.is_visible() || window.is_active() {
                return;
            }
            // Cinnamon briefly takes focus while handling Super+V. Give the
            // shortcut time to toggle the menu. Outside clicks use XInput
            // directly and do not wait for this fallback.
            let window = window.downgrade();
            let dismiss = handle.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(180), move || {
                if window
                    .upgrade()
                    .is_some_and(|w| w.is_visible() && !w.is_active())
                {
                    dismiss(Action::Dismiss);
                }
            });
        });
        Self {
            window,
            search,
            results,
            watcher: RefCell::new(None),
        }
    }

    pub fn visible(&self) -> bool {
        self.window.is_visible()
    }

    pub fn show(&self, entries: Vec<Entry>) {
        let lines = entries.len().clamp(3, 9) as i32;
        let divider =
            entries.first().is_some_and(|e| e.pinned) && entries.iter().take(9).any(|e| !e.pinned);
        self.window
            .set_default_size(448, 95 + lines * 34 + if divider { 9 } else { 0 });
        self.search.set_text("");
        self.refresh(entries);
        platform::present(&self.window);
        self.search.grab_focus();
        let window = self.window.clone();
        let preview = self.results.preview.clone();
        let handle = self.results.handle.clone();
        let watcher = platform::watch_clicks(
            move || {
                window
                    .surface()
                    .into_iter()
                    .chain(preview.surface())
                    .collect()
            },
            move || handle(Action::Dismiss),
        );
        self.stop_watching();
        self.watcher.replace(watcher);
    }

    fn stop_watching(&self) {
        if let Some(source) = self.watcher.take() {
            source.remove();
        }
    }

    pub fn hide(&self) {
        self.stop_watching();
        self.window.set_visible(false);
        self.results.clear();
    }

    pub fn refresh(&self, entries: Vec<Entry>) {
        self.results.replace(entries, &self.search.text());
    }
}

fn drag_handle(bar: &impl IsA<gtk::Widget>) -> gtk::WindowHandle {
    let handle = gtk::WindowHandle::builder().child(bar).build();
    handle.set_cursor_from_name(Some("grab"));
    handle
}

fn footer() -> gtk::Box {
    let bar = gtk::Box::new(Orientation::Horizontal, 18);
    bar.add_css_class("footer");
    for hint in ["↵  Paste", "Space  Preview", "Ctrl+P  Pin", "Esc  Close"] {
        let label = gtk::Label::new(Some(hint));
        if hint.starts_with("Esc") {
            label.set_hexpand(true);
            label.set_halign(gtk::Align::End);
        }
        bar.append(&label);
    }
    bar
}
