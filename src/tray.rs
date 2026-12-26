//! ksni serves D-Bus on a separate thread. GTK stays on the main loop.
use crate::{Control, ID};
use gtk::gdk_pixbuf::{prelude::*, PixbufLoader};
use ksni::{menu::StandardItem, Icon, MenuItem, Tray, TrayMethods};

struct Menu {
    send: Box<dyn Fn(Control) + Send + Sync>,
    icons: Vec<Icon>,
    paused: bool,
}

impl Menu {
    fn dispatch(&self, command: Control) {
        (self.send)(command);
    }
}

impl Tray for Menu {
    fn id(&self) -> String {
        ID.into()
    }
    fn title(&self) -> String {
        if self.paused {
            "Stasher (paused)"
        } else {
            "Stasher"
        }
        .into()
    }
    fn icon_pixmap(&self) -> Vec<Icon> {
        self.icons.clone()
    }
    fn activate(&mut self, _: i32, _: i32) {
        self.dispatch(Control::Toggle)
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |name: &str, action: fn(&mut Self)| {
            StandardItem {
                label: name.into(),
                activate: Box::new(action),
                ..Default::default()
            }
            .into()
        };
        vec![
            item("Open Stasher", |m| m.dispatch(Control::Show)),
            item(
                if self.paused {
                    "Resume capture"
                } else {
                    "Pause capture"
                },
                |m| {
                    m.paused = !m.paused;
                    m.dispatch(Control::Pause(m.paused));
                },
            ),
            item("Clear recent history", |m| m.dispatch(Control::Clear)),
            MenuItem::Separator,
            item("Quit", |m| m.dispatch(Control::Quit)),
        ]
    }
}

pub fn install(send: impl Fn(Control) + Send + Sync + 'static) {
    let tray = Menu {
        send: Box::new(send),
        icons: icon().into_iter().collect(),
        paused: false,
    };
    std::thread::spawn(move || {
        let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        else {
            return;
        };
        runtime.block_on(async move {
            if let Ok(_handle) = tray.spawn().await {
                std::future::pending::<()>().await;
            }
        });
    });
}

fn icon() -> Option<Icon> {
    let loader = PixbufLoader::with_type("svg").ok()?;
    loader.set_size(32, 32);
    loader
        .write(include_bytes!("../assets/io.github.pal_alex.Stasher.svg"))
        .ok()?;
    loader.close().ok()?;
    let pixels = loader.pixbuf()?;
    let data = pixels
        .read_pixel_bytes()
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[3], p[0], p[1], p[2]])
        .collect();
    Some(Icon {
        width: pixels.width(),
        height: pixels.height(),
        data,
    })
}
