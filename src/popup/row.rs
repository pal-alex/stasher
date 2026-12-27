use super::{Action, Entry, Handler};
use crate::clip::Clip;
use gtk::{gdk, prelude::*, Align, Image, Label, ListBoxRow, Orientation};

pub(super) fn build(entry: &Entry, handle: &Handler) -> (ListBoxRow, Label, String) {
    let row = ListBoxRow::builder().focusable(false).build();
    row.set_cursor_from_name(Some("pointer"));
    let line = gtk::Box::new(Orientation::Horizontal, 10);
    let (icon, text) = match &entry.clip {
        Clip::Text(text) => (text_icon(text.trim()), text.clone()),
        Clip::Png(bytes) => {
            let icon = thumbnail(bytes)
                .unwrap_or_else(|| Image::from_icon_name("image-x-generic-symbolic"));
            (icon, "Image · PNG".to_owned())
        }
    };
    icon.set_pixel_size(16);
    if icon.icon_name().is_some() {
        icon.add_css_class("kind");
    }
    line.append(&icon);
    let (title, lines) = summarize(&text);
    let label = Label::builder()
        .label(title.trim())
        .xalign(0.)
        .hexpand(true)
        .single_line_mode(true)
        .ellipsize(gtk::pango::EllipsizeMode::End)
        .build();
    line.append(&label);
    if lines > 1 {
        let count = Label::new(Some(&format!("{lines} lines")));
        count.set_valign(Align::Center);
        count.add_css_class("line-count");
        line.append(&count);
    }
    let number = Label::new(None);
    number.add_css_class("subtle");
    let right = gtk::Stack::new();
    let info = gtk::Box::new(Orientation::Horizontal, 12);
    info.set_halign(Align::End);
    if entry.pinned {
        row.add_css_class("pinned");
        info.append(&Image::from_icon_name("view-pin-symbolic"));
    } else {
        let age = Label::new(Some(&age(entry.copied_at)));
        age.add_css_class("subtle");
        info.append(&age);
    }
    info.append(&number);
    let buttons = gtk::Box::new(Orientation::Horizontal, 4);
    buttons.set_halign(Align::End);
    let pin = if entry.pinned {
        "Unpin (Ctrl+P)"
    } else {
        "Pin (Ctrl+P)"
    };
    for (name, tip, action) in [
        ("view-pin-symbolic", pin, Action::Pin(entry.id)),
        ("edit-delete-symbolic", "Delete", Action::Remove(entry.id)),
    ] {
        let button = gtk::Button::builder()
            .icon_name(name)
            .focusable(false)
            .tooltip_text(tip)
            .build();
        let send = handle.clone();
        button.connect_clicked(move |_| send(action));
        buttons.append(&button);
    }
    right.add_named(&info, Some("info"));
    right.add_named(&buttons, Some("actions"));
    line.append(&right);
    let motion = gtk::EventControllerMotion::new();
    let hover = right.clone();
    motion.connect_enter(move |_, _, _| hover.set_visible_child_name("actions"));
    motion.connect_leave(move |_| right.set_visible_child_name("info"));
    row.add_controller(motion);
    row.set_child(Some(&line));
    (row, number, text)
}

fn summarize(text: &str) -> (String, usize) {
    let mut title = String::new();
    let mut chars = text.chars().take(180).peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' if chars.peek() == Some(&'\n') => continue,
            '\n' => title.push_str(" ↵ "),
            c if c.is_control() => title.push(' '),
            c => title.push(c),
        }
    }
    (title, text.split('\n').count())
}

fn text_icon(text: &str) -> Image {
    if text.len() <= 30 && (text.starts_with('#') || text.starts_with("rgb")) {
        if let Ok(color) = gdk::RGBA::parse(text) {
            let pixbuf =
                gtk::gdk_pixbuf::Pixbuf::new(gtk::gdk_pixbuf::Colorspace::Rgb, true, 8, 14, 14)
                    .unwrap();
            let rgba = [color.red(), color.green(), color.blue(), color.alpha()]
                .map(|v| (v * 255.).round() as u8);
            pixbuf.fill(u32::from_be_bytes(rgba));
            return Image::from_pixbuf(Some(&pixbuf));
        }
    }
    let icon = if text.starts_with("https://")
        || text.starts_with("http://")
        || text.starts_with("www.")
    {
        "web-browser-symbolic"
    } else if [
        "$ ", "sudo ", "git ", "cargo ", "npm ", "apt ", "cd ", "ls ", "./", "curl ", "docker ",
        "ssh ", "cp ", "mv ", "rm ", "mkdir ", "echo ",
    ]
    .iter()
    .any(|prefix| text.starts_with(prefix))
    {
        "utilities-terminal-symbolic"
    } else {
        "format-justify-left-symbolic"
    };
    Image::from_icon_name(icon)
}

fn thumbnail(bytes: &[u8]) -> Option<Image> {
    use gtk::{gdk_pixbuf::prelude::*, gdk_pixbuf::PixbufLoader};
    let loader = PixbufLoader::with_type("png").ok()?;
    loader.set_size(32, 32);
    loader.write(bytes).ok()?;
    loader.close().ok()?;
    Some(Image::from_pixbuf(Some(&loader.pixbuf()?)))
}

fn age(timestamp: i64) -> String {
    let seconds = gtk::glib::real_time() / 1_000_000 - timestamp;
    match seconds {
        ..=59 => "now".into(),
        60..=3599 => format!("{}m", seconds / 60),
        3600..=86399 => format!("{}h", seconds / 3600),
        _ => format!("{}d", seconds / 86400),
    }
}

#[cfg(test)]
mod tests {
    use super::summarize;

    #[test]
    fn marks_line_breaks_and_counts_blank_lines() {
        assert_eq!(summarize("one\ttwo"), ("one two".into(), 1));
        assert_eq!(summarize("один\r\nдва\n"), ("один ↵ два ↵ ".into(), 3));
    }

    #[test]
    fn counts_lines_beyond_the_visible_title() {
        let first = "я".repeat(180);
        assert_eq!(summarize(&format!("{first}\nsecond")), (first, 2));
    }
}
