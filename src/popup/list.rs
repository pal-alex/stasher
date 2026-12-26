use super::{preview::Preview, row, Action, Entry, EntryId, Handler};
use gtk::{prelude::*, ListBox, ListBoxRow, ScrolledWindow};
use std::{cell::RefCell, rc::Rc};

struct Item {
    row: ListBoxRow,
    number: gtk::Label,
    query: String,
    content: Rc<Entry>,
}

pub(super) struct Results {
    pub viewport: ScrolledWindow,
    pub preview: Rc<Preview>,
    pub handle: Handler,
    list: ListBox,
    items: RefCell<Vec<Item>>,
    count: gtk::Label,
    empty: gtk::Label,
}

impl Results {
    pub fn new(count: gtk::Label, handle: Handler) -> Rc<Self> {
        let list = ListBox::new();
        list.add_css_class("results");
        list.set_header_func(|row, previous| {
            let divider = previous.is_some_and(|item| item.has_css_class("pinned"))
                && !row.has_css_class("pinned");
            row.set_header(
                divider
                    .then(|| gtk::Separator::new(gtk::Orientation::Horizontal))
                    .as_ref(),
            );
        });
        let empty = gtk::Label::new(None);
        empty.add_css_class("empty");
        list.set_placeholder(Some(&empty));
        let viewport = ScrolledWindow::builder()
            .child(&list)
            .vexpand(true)
            .hscrollbar_policy(gtk::PolicyType::Never)
            .build();
        let results = Rc::new(Self {
            list,
            viewport,
            count,
            empty,
            handle,
            items: RefCell::default(),
            preview: Rc::default(),
        });
        let weak = Rc::downgrade(&results);
        results.list.connect_row_activated(move |_, row| {
            if let Some(list) = weak.upgrade() {
                if let Some(item) = list.items.borrow().get(row.index() as usize) {
                    (list.handle)(Action::Paste(item.content.id));
                }
            }
        });
        results
    }

    pub fn clear(&self) {
        self.preview.close();
        for item in self.items.take() {
            self.list.remove(&item.row);
        }
    }

    pub fn replace(&self, entries: Vec<Entry>, query: &str) {
        let previous = self.selected();
        self.clear();
        let mut items = self.items.borrow_mut();
        for entry in entries {
            let entry = Rc::new(entry);
            let (row, number, text) = row::build(&entry, &self.handle);
            self.preview.attach(&row, entry.clone());
            self.list.append(&row);
            items.push(Item {
                row,
                number,
                query: text.to_lowercase(),
                content: entry,
            });
        }
        drop(items);
        self.filter(query);
        if let Some(id) = previous {
            if let Some(item) = self
                .items
                .borrow()
                .iter()
                .find(|item| item.content.id == id && item.row.get_visible())
            {
                self.list.select_row(Some(&item.row));
            }
        }
    }

    /// Keep the snapshot and decoded thumbnails while the user types.
    pub fn filter(&self, query: &str) {
        self.preview.close();
        let query = query.to_lowercase();
        let mut count = 0;

        for item in self.items.borrow().iter() {
            let visible = query.is_empty() || item.query.contains(&query);
            item.row.set_visible(visible);
            if !visible {
                continue;
            }
            count += 1;
            item.number.set_text(&if count <= 9 {
                format!("Alt {count}")
            } else {
                String::new()
            });
            if count == 1 {
                self.list.select_row(Some(&item.row));
            }
        }
        self.list.invalidate_headers();
        self.count.set_text(&count.to_string());
        self.empty.set_text(if query.is_empty() {
            "Copy text or an image to get started"
        } else {
            "No matches"
        });
        self.viewport.vadjustment().set_value(0.);
    }

    fn visible(&self) -> Vec<(EntryId, ListBoxRow)> {
        self.items
            .borrow()
            .iter()
            .filter(|item| item.row.get_visible())
            .map(|item| (item.content.id, item.row.clone()))
            .collect()
    }

    pub fn selected(&self) -> Option<EntryId> {
        let row = self.list.selected_row()?;
        self.items
            .borrow()
            .get(row.index() as usize)
            .filter(|item| item.row.get_visible())
            .map(|item| item.content.id)
    }

    pub fn pick(&self, index: usize) {
        if let Some((id, _)) = self.visible().get(index) {
            (self.handle)(Action::Paste(*id));
        }
    }

    pub fn navigate(&self, offset: isize) {
        self.preview.close();
        let visible = self.visible();
        let selected = self.selected();
        if let Some(index) = visible.iter().position(|(id, _)| Some(*id) == selected) {
            let next = index.saturating_add_signed(offset).min(visible.len() - 1);
            let row = &visible[next].1;
            self.list.select_row(Some(row));
            let bounds = row.allocation();
            self.viewport
                .vadjustment()
                .clamp_page(bounds.y() as f64, (bounds.y() + bounds.height()) as f64);
        }
    }

    pub fn toggle_preview(&self) {
        if self.preview.close() {
            return;
        }
        if let Some(id) = self.selected() {
            if let Some(item) = self
                .items
                .borrow()
                .iter()
                .find(|item| item.content.id == id)
            {
                self.preview.open(&item.row, &item.content);
            }
        }
    }
}
