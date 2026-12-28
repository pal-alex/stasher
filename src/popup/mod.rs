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
    WindowPin,
    Dismiss,
}

type Handler = Rc<dyn Fn(Action)>;

pub struct Popup {
    window: ApplicationWindow,
    search: gtk::Text,
    pin: gtk::ToggleButton,
    results: Rc<Results>,
    footer: gtk::Stack,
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
        let pin = gtk::ToggleButton::builder()
            .icon_name("view-pin-symbolic")
            .focusable(false)
            .tooltip_text("Keep window above the form for repeated pastes (Ctrl+Shift+P)")
            .build();
        let toggle = handle.clone();
        pin.connect_clicked(move |_| toggle(Action::WindowPin));
        pin.set_cursor_from_name(Some("pointer"));
        let bar = gtk::Box::new(Orientation::Horizontal, 10);
        bar.add_css_class("search");
        bar.append(&top);
        bar.append(&pin);
        body.append(&bar);
        let results = Results::new(count, handle.clone());
        body.append(&results.viewport);
        let footer = footer();
        body.append(&drag_handle(&footer));
        window.set_child(Some(&body));

        let list = results.clone();
        search.connect_changed(move |field| {
            let query = field.text();
            empty_handle.set_visible(query.is_empty());
            list.filter(&query);
        });
        keyboard::install(&window, results.clone(), pin.clone());
        window.connect_close_request(move |_| {
            handle(Action::Dismiss);
            glib::Propagation::Stop
        });
        Self {
            window,
            search,
            pin,
            results,
            footer,
            watcher: RefCell::new(None),
        }
    }

    pub fn visible(&self) -> bool {
        self.window.is_visible()
    }

    pub fn prepare_paste(&self) -> Option<gtk::gdk::Surface> {
        // Escape must cancel a pending paste even if a preview was open.
        self.results.preview.close();
        self.footer.set_visible_child_name("shortcuts");
        self.window.surface()
    }

    pub fn paste_unavailable(&self) {
        self.footer.set_visible_child_name("manual");
    }

    pub fn pinned(&self) -> bool {
        self.pin.is_active()
    }

    pub fn window_pin_changed(&self, target: Option<platform::PasteTarget>) {
        self.stop_watching();
        platform::set_above(&self.window, self.pinned());
        if self.pinned() {
            let results = self.results.clone();
            let shortcuts =
                target.and_then(|t| t.watch_shortcuts(move |index| results.pick(index)));
            self.watcher.replace(shortcuts);
        } else {
            self.watch_outside();
        }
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
        if !self.pinned() {
            self.stop_watching();
            self.watch_outside();
        }
    }

    fn watch_outside(&self) {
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
        self.watcher.replace(watcher);
    }

    fn stop_watching(&self) {
        if let Some(source) = self.watcher.take() {
            source.remove();
        }
    }

    pub fn hide(&self) {
        self.stop_watching();
        if self.pinned() {
            platform::set_above(&self.window, false);
            self.pin.set_active(false);
        }
        self.window.set_visible(false);
        self.results.clear();
    }

    pub fn refresh(&self, entries: Vec<Entry>) {
        self.footer.set_visible_child_name("shortcuts");
        self.results.replace(entries, &self.search.text());
    }
}

fn drag_handle(bar: &impl IsA<gtk::Widget>) -> gtk::WindowHandle {
    let handle = gtk::WindowHandle::builder().child(bar).build();
    handle.set_cursor_from_name(Some("grab"));
    handle
}

fn footer() -> gtk::Stack {
    let stack = gtk::Stack::new();
    stack.add_css_class("footer");
    let bar = gtk::Box::new(Orientation::Horizontal, 18);
    for hint in ["↵  Paste", "Space  Preview", "Ctrl+P  Pin", "Esc  Close"] {
        let label = gtk::Label::new(Some(hint));
        if hint.starts_with("Esc") {
            label.set_hexpand(true);
            label.set_halign(gtk::Align::End);
        }
        bar.append(&label);
    }
    stack.add_named(&bar, Some("shortcuts"));
    let manual = gtk::Label::new(Some("Copied. Press Esc to close and paste manually."));
    stack.add_named(&manual, Some("manual"));
    stack
}
