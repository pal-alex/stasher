use super::Display;
use gtk::{
    gdk::{Key, ModifierType},
    gio, glib,
    prelude::SettingsExt,
};
use std::time::Duration;
use x11rb::{
    connection::Connection,
    protocol::{xproto::*, xtest},
};

/// Never send keys to a different window if the user has switched away.
#[derive(Clone, Copy)]
pub struct PasteTarget {
    window: u32,
    shortcut: Shortcut,
}

#[derive(Clone, Copy)]
enum Shortcut {
    CtrlV,
    CtrlShiftV,
}

impl PasteTarget {
    pub fn current() -> Option<Self> {
        if std::env::var("XDG_SESSION_TYPE").is_ok_and(|session| session == "wayland") {
            return None;
        }
        let display = Display::open()?;
        let window = active(&display)?;
        let class = display
            .conn
            .get_property(false, window, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 256)
            .ok()?
            .reply()
            .ok()?
            .value;
        let name = String::from_utf8_lossy(&class).to_lowercase();
        let shortcut = if name.split('\0').any(is_gnome_terminal) {
            gnome_terminal_shortcut()?
        } else if name.split('\0').any(is_other_terminal) {
            Shortcut::CtrlShiftV
        } else {
            Shortcut::CtrlV
        };
        Some(Self { window, shortcut })
    }

    pub fn paste_after_hide(self) {
        let Some(display) = Display::open() else {
            return;
        };
        let mut attempts = 0;
        let mut focused = false;
        glib::timeout_add_local(Duration::from_millis(25), move || {
            attempts += 1;
            if active(&display) != Some(self.window) {
                return glib::ControlFlow::from(!focused && attempts < 16);
            }
            focused = true;
            // Quick paste can close the menu while Alt or AltGr is still held.
            if !modifiers_released(&display) {
                return glib::ControlFlow::from(attempts < 40);
            }
            if send_keys(&display, self.shortcut).is_none() {
                eprintln!("Automatic paste unavailable. The item is on the clipboard.");
            }
            glib::ControlFlow::Break
        });
    }
}

fn active(display: &Display) -> Option<u32> {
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

fn modifiers_released(display: &Display) -> bool {
    let Ok(request) = display.conn.query_pointer(display.root) else {
        return false;
    };
    request.reply().is_ok_and(|pointer| {
        !pointer.mask.intersects(
            KeyButMask::CONTROL
                | KeyButMask::SHIFT
                | KeyButMask::MOD1
                | KeyButMask::MOD4
                | KeyButMask::MOD5,
        )
    })
}

fn send_keys(display: &Display, shortcut: Shortcut) -> Option<()> {
    let conn = &display.conn;
    let setup = conn.setup();
    let mapping = conn
        .get_keyboard_mapping(setup.min_keycode, setup.max_keycode - setup.min_keycode + 1)
        .ok()?
        .reply()
        .ok()?;
    let code = |keysym| {
        mapping
            .keysyms
            .chunks(mapping.keysyms_per_keycode as usize)
            .position(|group| group.contains(&keysym))
            .map(|i| setup.min_keycode + i as u8)
    };
    let mut keys = vec![code(0xffe3)?]; // Control_L
    if matches!(shortcut, Shortcut::CtrlShiftV) {
        keys.push(code(0xffe1)?); // Shift_L
    }
    keys.push(code(b'v' as u32)?);
    for &key in &keys {
        xtest::fake_input(conn, KEY_PRESS_EVENT, key, 0, 0, 0, 0, 0).ok()?;
    }
    for &key in keys.iter().rev() {
        xtest::fake_input(conn, KEY_RELEASE_EVENT, key, 0, 0, 0, 0, 0).ok()?;
    }
    // Wait for X11 to process the synthetic input before closing this connection.
    conn.get_input_focus().ok()?.reply().ok().map(|_| ())
}

fn is_gnome_terminal(class: &str) -> bool {
    class.starts_with("gnome-terminal") || class == "org.gnome.terminal"
}

// An unbound Ctrl+Shift+V can send ^V (quoted insert) to the shell.
// Only use the default when the terminal's settings are unavailable.
fn gnome_terminal_shortcut() -> Option<Shortcut> {
    let schema = gio::SettingsSchemaSource::default()
        .and_then(|source| source.lookup("org.gnome.Terminal.Legacy.Keybindings", true))
        .filter(|schema| schema.has_key("paste"));
    let Some(schema) = schema else {
        return Some(Shortcut::CtrlShiftV);
    };
    let settings = gio::Settings::new_full(
        &schema,
        gio::SettingsBackend::NONE,
        Some("/org/gnome/terminal/legacy/keybindings/"),
    );
    let (key, modifiers) = gtk::accelerator_parse(settings.string("paste"))?;
    if key != Key::v {
        return None;
    }
    match modifiers {
        ModifierType::CONTROL_MASK => Some(Shortcut::CtrlV),
        m if m == ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK => {
            Some(Shortcut::CtrlShiftV)
        }
        _ => None,
    }
}

fn is_other_terminal(class: &str) -> bool {
    const TERMINALS: &[&str] = &[
        "terminal",
        "termius",
        "konsole",
        "xterm",
        "alacritty",
        "kitty",
        "terminator",
        "tilix",
        "urxvt",
        "rxvt",
        "wezterm",
        "org.wezfurlong.wezterm",
        "foot",
        "hyper",
        "guake",
        "yakuake",
        "ptyxis",
        "blackbox",
        "contour",
        "rio",
    ];
    class.ends_with("-terminal") || TERMINALS.contains(&class)
}

#[cfg(test)]
mod tests {
    use super::{is_gnome_terminal, is_other_terminal};

    #[test]
    fn terminal_shortcuts_do_not_match_unrelated_window_names() {
        assert!(is_gnome_terminal("gnome-terminal-server"));
        assert!(is_gnome_terminal("gnome-terminal"));
        assert!(!is_gnome_terminal("xfce4-terminal"));
        assert!(is_other_terminal("xfce4-terminal"));
        assert!(is_other_terminal("kitty"));
        assert!(!is_other_terminal("chromium-browser"));
        assert!(!is_other_terminal("terminal-settings"));
    }
}
