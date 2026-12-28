use super::Display;
use gtk::{prelude::*, ApplicationWindow};
use x11rb::protocol::{randr::ConnectionExt as _, xproto::*};

/// Place the menu near the pointer, keeping it inside the current monitor.
pub fn present(window: &ApplicationWindow) {
    gtk::prelude::WidgetExt::realize(window);
    let surface = x11_surface(window);
    if let Some(s) = &surface {
        s.set_skip_taskbar_hint(true);
        s.set_skip_pager_hint(true);
    }
    window.present();
    if let Some(s) = surface {
        let width = window.default_width().max(window.width()) * s.scale_factor();
        let height = window.default_height().max(window.height()) * s.scale_factor();
        place(s.xid() as u32, width, height);
    }
}

fn x11_surface(window: &ApplicationWindow) -> Option<gdk4_x11::X11Surface> {
    window.surface()?.downcast().ok()
}

pub fn set_above(window: &ApplicationWindow, pinned: bool) -> Option<()> {
    let surface = x11_surface(window)?;
    let display = Display::open()?;
    let above = display.atom(b"_NET_WM_STATE_ABOVE")?;
    message(
        &display,
        surface.xid() as u32,
        b"_NET_WM_STATE",
        [u32::from(pinned), above, 0, 1, 0],
    )
}

fn place(id: u32, w: i32, h: i32) -> Option<()> {
    let display = Display::open()?;
    let root = display.root;
    let conn = &display.conn;
    let pointer = conn.query_pointer(root).ok()?.reply().ok()?;
    let (px, py) = (i32::from(pointer.root_x), i32::from(pointer.root_y));
    let screen = conn.get_geometry(root).ok()?.reply().ok()?;
    let bounds = conn
        .randr_get_monitors(root, true)
        .ok()
        .and_then(|req| req.reply().ok())
        .and_then(|reply| {
            reply.monitors.into_iter().find(|m| {
                let (x, y) = (i32::from(m.x), i32::from(m.y));
                (x..x + i32::from(m.width)).contains(&px)
                    && (y..y + i32::from(m.height)).contains(&py)
            })
        });
    let (left, top, width, height) = bounds.map(|m| (m.x, m.y, m.width, m.height)).unwrap_or((
        0,
        0,
        screen.width,
        screen.height,
    ));
    let x = fit(px, left, width, w);
    let y = fit(py, top, height, h);
    conn.configure_window(id, &ConfigureWindowAux::new().x(x).y(y))
        .ok()?;
    message(
        &display,
        id,
        b"_NET_MOVERESIZE_WINDOW",
        [0x2300, x as u32, y as u32, 0, 0],
    )?;
    activate(&display, id)
}

pub(super) fn activate(display: &Display, id: u32) -> Option<()> {
    message(display, id, b"_NET_ACTIVE_WINDOW", [2, 0, 0, 0, 0])
}

fn message(display: &Display, id: u32, name: &[u8], data: [u32; 5]) -> Option<()> {
    let event = ClientMessageEvent::new(32, id, display.atom(name)?, data);
    display
        .conn
        .send_event(
            false,
            display.root,
            EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT,
            event,
        )
        .ok()?
        .check()
        .ok()
}

fn fit(pointer: i32, start: i16, span: u16, size: i32) -> i32 {
    let min = i32::from(start) + 12;
    let max = (i32::from(start) + i32::from(span) - size - 12).max(min);
    if pointer + 12 <= max {
        (pointer + 12).max(min)
    } else {
        (pointer - size - 12).clamp(min, max)
    }
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn stays_on_the_pointer_monitor() {
        assert_eq!(fit(20, 0, 1920, 448), 32);
        assert!(fit(1918, 0, 1920, 448) + 448 < 1920);
        assert!(fit(-5, -1280, 1280, 448) + 448 < 0);
    }
}
