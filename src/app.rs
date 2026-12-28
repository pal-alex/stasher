//! Coordinate user actions. No widget, SQL or X11 details here.
use crate::{
    clipboard::Clipboard,
    history::History,
    platform::PasteTarget,
    popup::{Action, Popup},
    tray, Control,
};
use gtk::{gdk, glib, prelude::*};
use std::{fs, os::unix::fs::DirBuilderExt, rc::Rc};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn start(
    app: &gtk::Application,
    events: async_channel::Sender<Event>,
    inbox: async_channel::Receiver<Event>,
) -> Result<()> {
    let dir = dirs::data_local_dir()
        .ok_or("no local data directory")?
        .join("stasher");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let history = History::open(&dir.join("history.db"))?;
    let display = gdk::Display::default().ok_or("no display")?;
    let tx = events.clone();
    let clipboard = Clipboard::watch(&display, move |clip| {
        let _ = tx.try_send(Event::Captured(clip));
    });
    let tx = events.clone();
    let popup = Popup::new(app, move |action| {
        let _ = tx.try_send(Event::Select(action));
    });
    tray::install(move |control| {
        let _ = events.try_send(Event::Control(control));
    });
    let mut session = Session {
        history,
        clipboard,
        popup: Rc::new(popup),
        target: None,
        pending: None,
    };
    let hold = app.hold();
    let weak = app.downgrade();
    glib::spawn_future_local(async move {
        let _hold = hold;
        while let Ok(event) = inbox.recv().await {
            if let Event::Control(Control::Quit) = event {
                session.popup.hide();
                if let Some(app) = weak.upgrade() {
                    app.quit()
                }
                break;
            }
            if let Err(error) = session.handle(event) {
                eprintln!("Stasher: {error}");
            }
        }
    });
    Ok(())
}

pub enum Event {
    Control(Control),
    Captured(crate::clip::Clip),
    Select(Action),
}

struct Session {
    history: History,
    clipboard: Clipboard,
    popup: Rc<Popup>,
    target: Option<PasteTarget>,
    pending: Option<glib::JoinHandle<()>>,
}

impl Session {
    fn handle(&mut self, event: Event) -> Result<()> {
        use Control::*;
        // A dismissed or replaced selection must never paste on a later key release.
        if !matches!(event, Event::Control(Pause(_))) {
            if let Some(pending) = self.pending.take() {
                pending.abort();
            }
        }
        match event {
            Event::Control(Toggle) if self.popup.visible() => self.popup.hide(),
            Event::Control(Show | Toggle) => {
                if !self.popup.visible() {
                    self.target = PasteTarget::current();
                }
                self.popup.show(self.history.entries()?);
            }
            Event::Control(Hide) | Event::Select(Action::Dismiss) => self.popup.hide(),
            Event::Control(Pause(paused)) => self.clipboard.pause(paused),
            Event::Select(_) if !self.popup.visible() => (),
            Event::Select(Action::WindowPin) => self.popup.window_pin_changed(self.target),
            Event::Select(Action::Paste(id)) => self.use_entry(id, true)?,
            Event::Select(Action::Copy(id)) => self.use_entry(id, false)?,
            Event::Control(Quit) => unreachable!(),
            Event::Captured(clip) => self.update(|history| history.record(&clip))?,
            Event::Control(Clear) => self.update(|history| history.clear_recent())?,
            Event::Select(Action::Remove(id)) => self.update(|history| history.remove(id))?,
            Event::Select(Action::Pin(id)) => self.update(|history| history.toggle_pin(id))?,
        }
        Ok(())
    }

    fn use_entry(&mut self, id: crate::history::EntryId, paste: bool) -> Result<()> {
        let clip = self.history.content(id)?;
        let current = self.clipboard.write(&clip)?;
        if paste {
            let popup = self.popup.clone();
            let target = self.target;
            self.pending = Some(glib::spawn_future_local(async move {
                if let (Some(target), Some(surface)) = (target, popup.prepare_paste()) {
                    let pinned = popup.pinned();
                    if target.paste(surface, pinned, &current).await.is_some() {
                        if !pinned {
                            popup.hide();
                        }
                        return;
                    }
                }
                if current() {
                    popup.paste_unavailable();
                }
            }));
        } else {
            self.popup.hide();
        }
        self.history.record(&clip)?;
        Ok(())
    }

    fn update(
        &mut self,
        change: impl FnOnce(&mut History) -> crate::history::Result<()>,
    ) -> Result<()> {
        change(&mut self.history)?;
        if self.popup.visible() {
            self.popup.refresh(self.history.entries()?);
        }
        Ok(())
    }
}
