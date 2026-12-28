//! Desktop integration. No clipboard payloads or application state enter X11.
mod input;
mod pointer;
mod window;
pub use input::{has_alt, PasteTarget};
pub use pointer::watch_clicks;
pub use window::{present, set_above};

use x11rb::{
    connection::Connection, protocol::xproto::ConnectionExt, rust_connection::RustConnection,
};

struct Display {
    conn: RustConnection,
    root: u32,
}

impl Display {
    fn open() -> Option<Self> {
        let (conn, screen) = x11rb::connect(None).ok()?;
        let root = conn.setup().roots[screen].root;
        Some(Self { conn, root })
    }

    fn atom(&self, name: &[u8]) -> Option<u32> {
        Some(self.conn.intern_atom(false, name).ok()?.reply().ok()?.atom)
    }
}
