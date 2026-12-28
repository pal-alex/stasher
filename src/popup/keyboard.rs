use super::{Action, Results};
use gtk::{
    gdk::{Key, ModifierType},
    glib::Propagation,
    prelude::*,
};
use std::{cell::Cell, rc::Rc};

pub(super) fn install(window: &gtk::ApplicationWindow, list: Rc<Results>, pin: gtk::ToggleButton) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    install_quick_paste(window, &keys, list.clone());
    keys.connect_key_pressed(move |_, key, _, state| {
        let handle = &list.handle;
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
            Key::p | Key::P if ctrl && state.contains(ModifierType::SHIFT_MASK) => {
                pin.set_active(!pin.is_active())
            }
            Key::p | Key::P if ctrl => selected(Action::Pin),
            Key::Delete => selected(Action::Remove),
            Key::space if !ctrl && !alt && !state.contains(ModifierType::SHIFT_MASK) => {
                list.toggle_preview()
            }
            _ => return Propagation::Proceed,
        }
        Propagation::Stop
    });
    window.add_controller(keys);
}

fn install_quick_paste(
    window: &gtk::ApplicationWindow,
    keys: &gtk::EventControllerKey,
    list: Rc<Results>,
) {
    // With XKB lv3:alt_switch both Alt keys emit ISO_Level3_Shift, which
    // GTK doesn't expose as an Alt modifier. The release may go to another window.
    let display = WidgetExt::display(window);
    let remapped_alt = Rc::new(Cell::new(false));
    let held = remapped_alt.clone();
    window.connect_is_active_notify(move |_| held.set(false));
    let held = remapped_alt.clone();
    keys.connect_key_released(move |_, key, _, _| {
        if key == Key::ISO_Level3_Shift {
            held.set(false);
        }
    });
    keys.connect_key_pressed(move |keys, key, code, state| {
        if key == Key::ISO_Level3_Shift {
            // Preserve AltGr text input when there is a separate Alt key.
            let has_alt = [Key::Alt_L, Key::Alt_R].into_iter().any(|alt| {
                display
                    .map_keyval(alt)
                    .is_some_and(|keys| keys.iter().any(|k| k.level() == 0))
            });
            remapped_alt.set(!has_alt);
            return Propagation::Proceed;
        }
        if state.intersects(
            ModifierType::CONTROL_MASK | ModifierType::SHIFT_MASK | ModifierType::SUPER_MASK,
        ) {
            return Propagation::Proceed;
        }
        let digit = if state.contains(ModifierType::ALT_MASK) {
            key
        } else if remapped_alt.get() {
            // Use the unmodified digit even when AltGr+1 produces ÷.
            display
                .translate_key(code, ModifierType::empty(), keys.group() as i32)
                .map_or(key, |(base, ..)| base)
        } else {
            return Propagation::Proceed;
        };
        match digit.to_unicode().and_then(|c| c.to_digit(10)) {
            Some(n @ 1..=9) => list.pick(n as usize - 1),
            _ => return Propagation::Proceed,
        }
        Propagation::Stop
    });
}
