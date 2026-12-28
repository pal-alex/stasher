use crate::platform::{window, Display};
use gtk::glib;
use std::time::Duration;
use x11rb::protocol::xproto::*;

const POLL: Duration = Duration::from_millis(25);

pub(super) async fn restore(
    display: &Display,
    popup: u32,
    target: u32,
    pinned: bool,
    current: impl Fn() -> bool,
) -> Option<()> {
    // A pinned shortcut can originate in the form itself. Never follow
    // a subsequent focus change, even between the form and the popup.
    let origin = active(display)?;
    if origin != popup && !(pinned && origin == target) {
        return None;
    }
    // Don't hand the remaining key releases to the destination or start
    // the focus timeout while the shortcut is still held.
    loop {
        if !current() || active(display)? != origin || !has_focus(display, origin)? {
            return None;
        }
        if modifiers_released(display)? {
            break;
        }
        glib::timeout_future(POLL).await;
    }
    if origin == target {
        return Some(());
    }
    let attrs = display
        .conn
        .get_window_attributes(target)
        .ok()?
        .reply()
        .ok()?;
    if attrs.map_state != MapState::VIEWABLE {
        return None;
    }
    window::activate(display, target)?;
    for _ in 0..40 {
        glib::timeout_future(POLL).await;
        match active(display) {
            Some(id) if id == target => {
                if has_focus(display, target)? && modifiers_released(display)? {
                    return Some(());
                }
            }
            Some(id) if id != popup => return None,
            _ => (),
        }
    }
    None
}

// The window manager may update _NET_ACTIVE_WINDOW before keyboard focus.
// Some applications focus a child of their top-level window.
fn has_focus(display: &Display, window: u32) -> Option<bool> {
    let mut focus = display.conn.get_input_focus().ok()?.reply().ok()?.focus;
    while focus != window {
        if focus <= 1 || focus == display.root {
            return Some(false);
        }
        focus = display.conn.query_tree(focus).ok()?.reply().ok()?.parent;
    }
    Some(true)
}

pub(super) fn active(display: &Display) -> Option<u32> {
    let reply = display
        .conn
        .get_property(
            false,
            display.root,
            display.atom(b"_NET_ACTIVE_WINDOW")?,
            AtomEnum::WINDOW,
            0,
            1,
        )
        .ok()?
        .reply()
        .ok()?;
    let id = reply.value32()?.next()?;
    (id != 0).then_some(id)
}

fn modifiers_released(display: &Display) -> Option<bool> {
    let pointer = display
        .conn
        .query_pointer(display.root)
        .ok()?
        .reply()
        .ok()?;
    Some(!pointer.mask.intersects(
        KeyButMask::CONTROL
            | KeyButMask::SHIFT
            | KeyButMask::MOD1
            | KeyButMask::MOD4
            | KeyButMask::MOD5,
    ))
}
