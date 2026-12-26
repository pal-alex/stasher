use super::Display;
use gtk::{gdk, glib, prelude::*};
use std::os::fd::AsRawFd;
use x11rb::{
    connection::Connection,
    protocol::{xinput, xproto::ConnectionExt, Event},
};

/// Observe button presses only while open. Raw events don't grab the pointer,
/// so the same click still reaches the underlying application.
pub fn watch_clicks(
    surfaces: impl Fn() -> Vec<gdk::Surface> + 'static,
    outside: impl Fn() + 'static,
) -> Option<glib::SourceId> {
    let display = Display::open()?;
    let conn = &display.conn;
    xinput::xi_query_version(conn, 2, 1).ok()?.reply().ok()?;
    let mask = xinput::EventMask {
        deviceid: 1,
        mask: vec![xinput::XIEventMask::RAW_BUTTON_PRESS],
    };
    xinput::xi_select_events(conn, display.root, &[mask])
        .ok()?
        .check()
        .ok()?;
    let fd = conn.stream().as_raw_fd();
    Some(glib::source::unix_fd_add_local(
        fd,
        glib::IOCondition::IN,
        move |_, _| {
            while let Ok(Some(event)) = display.conn.poll_for_event() {
                if let Event::XinputRawButtonPress(press) = event {
                    if matches!(press.detail, 1..=3)
                        && is_outside(&display, surfaces()) == Some(true)
                    {
                        outside();
                    }
                }
            }
            glib::ControlFlow::Continue
        },
    ))
}

fn is_outside(display: &Display, surfaces: Vec<gdk::Surface>) -> Option<bool> {
    let pointer = display
        .conn
        .query_pointer(display.root)
        .ok()?
        .reply()
        .ok()?;
    for surface in surfaces {
        let x11 = surface.downcast::<gdk4_x11::X11Surface>().ok()?;
        let pos = display
            .conn
            .translate_coordinates(
                display.root,
                x11.xid() as u32,
                pointer.root_x,
                pointer.root_y,
            )
            .ok()?
            .reply()
            .ok()?;
        let scale = x11.scale_factor();
        if (0..x11.width() * scale).contains(&i32::from(pos.dst_x))
            && (0..x11.height() * scale).contains(&i32::from(pos.dst_y))
        {
            return Some(false);
        }
    }
    Some(true)
}
