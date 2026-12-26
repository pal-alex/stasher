use crate::{clip::Clip, history::Entry};
use gtk::{gdk, glib, prelude::*, ListBoxRow, Popover};
use std::{cell::RefCell, rc::Rc, time::Duration};

#[derive(Default)]
pub(super) struct Preview {
    open: RefCell<Option<Popover>>,
    timer: RefCell<Option<glib::SourceId>>,
}

impl Preview {
    pub fn surface(&self) -> Option<gdk::Surface> {
        self.open.borrow().as_ref()?.surface()
    }

    pub fn close(&self) -> bool {
        self.cancel_timer();
        let Some(popover) = self.open.take() else {
            return false;
        };
        popover.popdown();
        popover.unparent();
        true
    }

    pub fn attach(self: &Rc<Self>, row: &ListBoxRow, entry: Rc<Entry>) {
        let motion = gtk::EventControllerMotion::new();
        let preview = self.clone();
        let weak = row.downgrade();
        motion.connect_enter(move |_, _, _| {
            preview.close();
            if let Clip::Text(text) = &entry.clip {
                if text.chars().nth(35).is_none() && !text.contains('\n') {
                    return;
                }
            }
            let (item, row, owner) = (entry.clone(), weak.clone(), preview.clone());
            let timer = glib::timeout_add_local_once(Duration::from_millis(480), move || {
                owner.timer.take();
                if let Some(row) = row.upgrade() {
                    owner.open(&row, &item);
                }
            });
            preview.timer.replace(Some(timer));
        });
        let preview = self.clone();
        motion.connect_leave(move |_| preview.schedule_close());
        row.add_controller(motion);
    }

    fn cancel_timer(&self) {
        if let Some(timer) = self.timer.take() {
            timer.remove();
        }
    }

    fn schedule_close(self: &Rc<Self>) {
        self.cancel_timer();
        let owner = Rc::downgrade(self);
        let timer = glib::timeout_add_local_once(Duration::from_millis(180), move || {
            if let Some(owner) = owner.upgrade() {
                owner.timer.take();
                owner.close();
            }
        });
        self.timer.replace(Some(timer));
    }

    pub fn open(self: &Rc<Self>, row: &ListBoxRow, entry: &Entry) {
        self.close();
        let popover = Popover::builder()
            .autohide(false)
            .position(gtk::PositionType::Right)
            .build();
        match &entry.clip {
            Clip::Text(text) => {
                let label = gtk::Label::builder()
                    .label(text)
                    .xalign(0.)
                    .yalign(0.)
                    .wrap(true)
                    .wrap_mode(gtk::pango::WrapMode::WordChar)
                    .max_width_chars(55)
                    .build();
                let scroll = gtk::ScrolledWindow::builder()
                    .child(&label)
                    .propagate_natural_width(true)
                    .propagate_natural_height(true)
                    .min_content_width(240)
                    .max_content_width(440)
                    .max_content_height(300)
                    .hscrollbar_policy(gtk::PolicyType::Never)
                    .build();
                popover.set_child(Some(&scroll));
            }
            Clip::Png(bytes) => {
                let Ok(texture) = gdk::Texture::from_bytes(&glib::Bytes::from(bytes.as_slice()))
                else {
                    return;
                };
                let picture = gtk::Picture::for_paintable(&texture);
                let frame = gtk::ScrolledWindow::builder()
                    .child(&picture)
                    .propagate_natural_width(true)
                    .propagate_natural_height(true)
                    .max_content_width(420)
                    .max_content_height(320)
                    .hscrollbar_policy(gtk::PolicyType::External)
                    .vscrollbar_policy(gtk::PolicyType::External)
                    .build();
                popover.set_child(Some(&frame));
            }
        }
        let motion = gtk::EventControllerMotion::new();
        let preview = Rc::downgrade(self);
        motion.connect_enter(move |_, _, _| {
            if let Some(owner) = preview.upgrade() {
                owner.cancel_timer();
            }
        });
        let preview = Rc::downgrade(self);
        motion.connect_leave(move |_| {
            if let Some(owner) = preview.upgrade() {
                owner.schedule_close();
            }
        });
        popover.add_controller(motion);
        popover.set_parent(row);
        popover.popup();
        self.open.replace(Some(popover));
    }
}
