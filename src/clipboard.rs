//! GDK observes CLIPBOARD, leaving X11 primary selection alone.
use crate::clip::Clip;
use gtk::{gdk, glib, prelude::*};
use std::cell::Cell;
use std::rc::Rc;

pub struct Clipboard {
    board: gdk::Clipboard,
    paused: Rc<Cell<bool>>,
}

impl Clipboard {
    pub fn watch(display: &gdk::Display, captured: impl Fn(Clip) + 'static) -> Self {
        let board = display.clipboard();
        let paused = Rc::new(Cell::new(false));
        let capture = Rc::new(captured);
        let suspended = paused.clone();
        let generation = Rc::new(Cell::new(0_u64));
        let on_change = move |board: &gdk::Clipboard| {
            let ticket = generation.get().wrapping_add(1);
            generation.set(ticket);
            if suspended.get() || board.is_local() || is_private(board) {
                return;
            }
            let (board, capture) = (board.clone(), capture.clone());
            let (generation, suspended) = (generation.clone(), suspended.clone());
            glib::spawn_future_local(async move {
                if let Some(clip) = read(&board).await {
                    if generation.get() == ticket
                        && !suspended.get()
                        && !board.is_local()
                        && !is_private(&board)
                    {
                        capture(clip);
                    }
                }
            });
        };
        on_change(&board);
        board.connect_changed(on_change);
        Self { board, paused }
    }

    pub fn pause(&self, paused: bool) {
        self.paused.set(paused);
    }

    pub fn write(&self, clip: &Clip) -> Result<impl Fn() -> bool + 'static, glib::BoolError> {
        let provider = match clip {
            Clip::Text(text) => gdk::ContentProvider::for_value(&text.to_value()),
            Clip::Png(bytes) => {
                gdk::ContentProvider::for_bytes("image/png", &glib::Bytes::from(bytes.as_slice()))
            }
        };
        self.board.set_content(Some(&provider))?;
        let board = self.board.clone();
        Ok(move || board.content().as_ref() == Some(&provider))
    }
}

fn is_private(board: &gdk::Clipboard) -> bool {
    let formats = board.formats();
    [
        "x-kde-passwordManagerHint",
        "application/x-kde-passwordManagerHint",
        "application/x-keepassxc",
        "application/x-secret",
    ]
    .iter()
    .any(|mime| formats.contain_mime_type(mime))
}

async fn read(board: &gdk::Clipboard) -> Option<Clip> {
    if board.formats().contain_mime_type("image/png") {
        let (stream, _) = board
            .read_future(&["image/png"], glib::Priority::DEFAULT)
            .await
            .ok()?;
        let mut bytes = Vec::new();
        loop {
            let part = stream
                .read_bytes_future(65536, glib::Priority::DEFAULT)
                .await
                .ok()?;
            if part.is_empty() {
                break;
            }
            bytes.extend_from_slice(&part);
        }
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Some(Clip::Png(bytes));
        }
    }
    let text = board.read_text_future().await.ok()??;
    Some(Clip::Text(text.to_string()))
}
