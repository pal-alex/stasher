use super::{Action, Handler, Results};
use gtk::{
    gdk::{Key, ModifierType},
    glib::Propagation,
    prelude::*,
};
use std::rc::Rc;

pub(super) fn install(window: &gtk::ApplicationWindow, list: Rc<Results>, handle: Handler) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, state| {
        let ctrl = state.contains(ModifierType::CONTROL_MASK);
        let alt = state.contains(ModifierType::ALT_MASK);
        let selected = |action: fn(_) -> Action| {
            if let Some(id) = list.selected() {
                handle(action(id))
            }
        };
        match key {
            Key::Escape => {
                if !list.preview.close() {
                    handle(Action::Dismiss)
                }
            }
            Key::Down => list.navigate(1),
            Key::Up => list.navigate(-1),
            Key::Return | Key::KP_Enter if ctrl => selected(Action::Copy),
            Key::Return | Key::KP_Enter => selected(Action::Paste),
            Key::p | Key::P if ctrl => selected(Action::Pin),
            Key::Delete => selected(Action::Remove),
            Key::space if !ctrl && !alt && !state.contains(ModifierType::SHIFT_MASK) => {
                list.toggle_preview()
            }
            _ if alt => match key.to_unicode().and_then(|c| c.to_digit(10)) {
                Some(n @ 1..=9) => list.pick(n as usize - 1),
                _ => return Propagation::Proceed,
            },
            _ => return Propagation::Proceed,
        }
        Propagation::Stop
    });
    window.add_controller(keys);
}
