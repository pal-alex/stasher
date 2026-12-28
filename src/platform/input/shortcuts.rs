use super::{Display, PasteTarget};
use gtk::{gdk, glib, prelude::*};
use std::os::fd::AsRawFd;
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, Event},
};

fn base_code(display: &gdk::Display, key: gdk::Key) -> Option<u8> {
    display
        .map_keyval(key)?
        .iter()
        .find(|key| key.level() == 0)
        .and_then(|key| key.keycode().try_into().ok())
}

pub fn has_alt(display: &gdk::Display) -> bool {
    [gdk::Key::Alt_L, gdk::Key::Alt_R]
        .into_iter()
        .any(|key| base_code(display, key).is_some())
}

impl PasteTarget {
    /// Passive grabs apply only to the original window and its focused children.
    /// Removing the source closes this connection and releases all its grabs.
    pub fn watch_shortcuts(self, pick: impl Fn(usize) + 'static) -> Option<glib::SourceId> {
        let display = Display::open()?;
        let digits = grab_digits(&display, self.window)?;
        let fd = display.conn.stream().as_raw_fd();
        let mut held = None;
        Some(glib::source::unix_fd_add_local(
            fd,
            glib::IOCondition::IN,
            move |_, _| {
                while let Ok(Some(event)) = display.conn.poll_for_event() {
                    match (event, held) {
                        (Event::KeyPress(key), None) => {
                            held = digits.iter().copied().find(|(code, _)| *code == key.detail);
                        }
                        // Wait until the grab ends so the paste keys reach the form.
                        (Event::KeyRelease(key), Some((code, index))) if key.detail == code => {
                            held = None;
                            if super::focus::active(&display) == Some(self.window) {
                                pick(index);
                            }
                        }
                        _ => (),
                    }
                }
                glib::ControlFlow::Continue
            },
        ))
    }
}

fn grab_digits(display: &Display, window: u32) -> Option<Vec<(u8, usize)>> {
    let keyboard = gdk::Display::default()?;
    let alt = if has_alt(&keyboard) {
        ModMask::M1
    } else {
        ModMask::M5
    };
    let conn = &display.conn;
    let mut digits = Vec::new();
    for index in 0..9 {
        let key = gdk::Key::from_name((index + 1).to_string())?;
        let Some(code) = base_code(&keyboard, key) else {
            continue;
        };
        digits.push((code, index));
        // Caps Lock and Num Lock must not disable quick paste.
        for modifiers in [
            alt,
            alt | ModMask::LOCK,
            alt | ModMask::M2,
            alt | ModMask::LOCK | ModMask::M2,
        ] {
            conn.grab_key(
                false,
                window,
                modifiers,
                code,
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )
            .ok()?
            .ignore_error();
        }
    }
    conn.flush().ok()?;
    Some(digits)
}
