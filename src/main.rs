mod app;
mod clip;
mod clipboard;
mod history;
mod platform;
mod popup;
mod tray;

use gtk::{gio, glib, prelude::*};

const ID: &str = "io.github.pal_alex.Stasher";

enum Control {
    Toggle,
    Show,
    Hide,
    Clear,
    Quit,
    Pause(bool),
}

fn main() -> glib::ExitCode {
    let args: Vec<_> = std::env::args().collect();
    let command = args.get(1).map(String::as_str).unwrap_or("show");
    match command {
        "--version" | "version" | "-V" => {
            println!("stasher {}", env!("CARGO_PKG_VERSION"));
            return glib::ExitCode::SUCCESS;
        }
        "--help" | "help" | "-h" => {
            println!(
                "stasher [show|toggle|hide|daemon|clear|quit|version]\nclear keeps pinned items."
            );
            return glib::ExitCode::SUCCESS;
        }
        "daemon" | "show" | "toggle" | "hide" | "clear" | "quit" if args.len() <= 2 => (),
        _ => {
            eprintln!("Unknown arguments. Try stasher --help");
            return glib::ExitCode::FAILURE;
        }
    }
    glib::set_prgname(Some(ID));
    glib::set_application_name("Stasher");
    let app = gtk::Application::builder()
        .application_id(ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();
    let (send, receive) = async_channel::unbounded();
    let startup = send.clone();
    app.connect_startup(move |app| {
        if let Err(error) = app::start(app, startup.clone(), receive.clone()) {
            eprintln!("Cannot start Stasher: {error}");
            app.quit();
        }
    });
    app.connect_command_line(move |_, line| {
        let args = line.arguments();
        let control = match args.get(1).and_then(|v| v.to_str()).unwrap_or("show") {
            "toggle" => Control::Toggle,
            "hide" => Control::Hide,
            "show" => Control::Show,
            "clear" => Control::Clear,
            "quit" => Control::Quit,
            "daemon" => return 0,
            _ => return 1,
        };
        i32::from(send.try_send(app::Event::Control(control)).is_err())
    });
    app.run()
}
