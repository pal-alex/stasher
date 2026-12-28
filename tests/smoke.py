"""Desktop integration tests. Run inside tests/smoke.sh only."""
import ctypes
import os
import sqlite3
import subprocess
import time
from pathlib import Path

import gi
from Xlib import X, XK, display
from Xlib.ext import xfixes, xtest

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GdkPixbuf, Gio, Gtk

assert os.environ.get("STASHER_ISOLATED") == "1"
db = sqlite3.connect(Path(os.environ["XDG_DATA_HOME"]) / "stasher/history.db")
cli = os.environ["STASHER_BIN"]
connection = display.Display()
root = connection.screen().root


def pump(seconds=0.15):
    end = time.monotonic() + seconds
    while time.monotonic() < end:
        while Gtk.events_pending():
            Gtk.main_iteration_do(False)
        time.sleep(0.005)


def command(name):
    subprocess.run([cli, name], check=True, timeout=5)
    pump(0.22)


def press(*keys):
    codes = [connection.keysym_to_keycode(XK.string_to_keysym(k)) for k in keys]
    press_codes(*codes)


def press_codes(*codes):
    assert all(codes)
    for code in codes:
        xtest.fake_input(connection, X.KeyPress, code)
    for code in reversed(codes):
        xtest.fake_input(connection, X.KeyRelease, code)
    connection.sync()
    pump()


def select_layout(group):
    # Switch groups on the Xvfb core keyboard without adding an XKB shortcut.
    x11 = ctypes.CDLL("libX11.so.6")
    x11.XOpenDisplay.restype = ctypes.c_void_p
    server = ctypes.c_void_p(x11.XOpenDisplay(None))
    assert server
    try:
        assert x11.XkbLockGroup(server, 0x100, group)  # XkbUseCoreKbd
        x11.XSync(server, False)
    finally:
        x11.XCloseDisplay(server)
    pump()


def click(x, y):
    xtest.fake_input(connection, X.MotionNotify, x=x, y=y)
    for event in [X.ButtonPress, X.ButtonRelease]:
        xtest.fake_input(connection, event, 1)
    connection.sync()
    pump(0.3)


def cursor_at(x, y):
    xtest.fake_input(connection, X.MotionNotify, x=x, y=y)
    connection.sync()
    pump()
    return tuple(xfixes.get_cursor_image(connection, root).cursor_image)


def drag(x, y, dx, dy):
    xtest.fake_input(connection, X.MotionNotify, x=x, y=y)
    xtest.fake_input(connection, X.ButtonPress, 1)
    for step in range(1, 7):
        connection.sync()
        pump(0.045)
        xtest.fake_input(connection, X.MotionNotify, x=x + dx * step // 6, y=y + dy * step // 6)
    xtest.fake_input(connection, X.ButtonRelease, 1)
    connection.sync()
    pump(0.3)


def popup():
    windows = root.get_full_property(connection.intern_atom("_NET_CLIENT_LIST"), X.AnyPropertyType)
    for xid in windows.value:
        window = connection.create_resource_object("window", xid)
        if "Stasher" in str(window.get_wm_class()) and window.get_attributes().map_state == X.IsViewable:
            return window
    return None


def assert_preview_text():
    for window in root.query_tree().children:
        attrs = window.get_attributes()
        if attrs.map_state != X.IsViewable or not attrs.override_redirect:
            continue
        if window.get_wm_name() == "Stasher":
            # Sample only the middle of the two text lines, away from borders and shadows.
            bounds = window.get_geometry()
            x = bounds.x + bounds.width // 2 - 60
            y = bounds.y + bounds.height // 2 - 16
            sample = Gdk.pixbuf_get_from_window(Gdk.get_default_root_window(), x, y, 120, 32)
            pixels = sample.get_pixels()
            step = sample.get_n_channels()
            brightness = [sum(pixels[i:i + 3]) // 3 for i in range(0, len(pixels), step)]
            assert max(brightness) - min(brightness) > 80, "Preview text blends into the background"
            return
    raise AssertionError("Preview did not open")


def count(where="1"):
    return db.execute("SELECT COUNT(*) FROM history WHERE " + where).fetchone()[0]


# The window manager must track our destination before the first paste.
wm_check = connection.intern_atom("_NET_SUPPORTING_WM_CHECK")
for _ in range(100):
    if root.get_full_property(wm_check, X.AnyPropertyType):
        break
    pump(0.05)
else:
    raise AssertionError("Window manager did not start")

win = Gtk.Window(title="Paste destination")
entry = Gtk.Entry()
hits = []
entry.connect("button-press-event", lambda *_: hits.append(1))
win.add(entry)
win.show_all()
win.present()
pump(0.4)
board = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
for value in ["match1 — Привет", "match2", "First line of preview text\nSecond line of preview text"]:
    board.set_text(value, -1)
    pump(0.25)
assert count() == 3
command("toggle")
assert popup()
start = root.translate_coords(popup(), 0, 0)
press("space")
assert_preview_text()
press("Escape")
xtest.fake_input(connection, X.MotionNotify, x=start.x + 60, y=start.y + 70)
connection.sync()
pump(0.7)
assert_preview_text()
press("Escape")
print("Visible preview text on Space and hover OK")
drag(start.x + 130, start.y + 22, -140, -80)
moved = root.translate_coords(popup(), 0, 0)
assert moved.x < start.x - 60 and moved.y < start.y - 30, (start, moved)
for letter in "match":
    press(letter)
# A nonempty query must still support dragging to select its text.
drag(moved.x + 45, moved.y + 23, 80, 0)
after_selection = root.translate_coords(popup(), 0, 0)
assert (after_selection.x, after_selection.y) == (moved.x, moved.y)
drag(moved.x + 165, moved.y + popup().get_geometry().height - 15, 120, 70)
end = root.translate_coords(popup(), 0, 0)
assert end.x > moved.x + 60 and end.y > moved.y + 30, (moved, end)
print("Dragging by the search bar and footer OK")
press("Down")
press("Alt_L", "9")
assert popup() and not entry.get_text(), "Missing shortcut must not paste the selection"
press("Control_L", "Alt_L", "1")
assert popup() and not entry.get_text(), "Ctrl+Alt+1 is not a quick paste command"
press("Return")
pump(0.5)
assert entry.get_text() == "match1 — Привет", entry.get_text()
assert count() == 3
print("Search, empty shortcut, Unicode paste and deduplication OK")
command("show")
press("Control_L", "p")
assert count("pinned") == 1
press("space")
press("Escape")
assert popup(), "First Esc closes only the preview"
press("Escape")
assert not popup()
command("toggle")
command("toggle")
assert not popup()
command("show")
assert popup() and not win.is_active()
# Let another application take focus without a click.
connection.set_input_focus(win.get_window().get_xid(), X.RevertToParent, X.CurrentTime)
connection.sync()
pump(0.6)
assert win.is_active(), "The paste destination should have gained focus"
assert popup(), "Losing focus without a click must leave Stasher open"
click(10, 10)
assert not popup(), "Root click should dismiss even without focus transfer"
xtest.fake_input(connection, X.MotionNotify, x=1170, y=790)
connection.sync()
pump()
position = root.translate_coords(connection.create_resource_object("window", win.get_window().get_xid()), 0, 0)
command("show")
click(position.x + 20, position.y + 12)
assert not popup() and hits, "The outside click must reach its destination"
print("Pin, preview, Escape, toggle and outside click OK")
image = GdkPixbuf.Pixbuf.new(GdkPixbuf.Colorspace.RGB, False, 8, 24, 24)
image.fill(0x12876FFF)
board.set_image(image)
pump(0.45)
assert count("typeof(value)='blob'") == 1
command("show")
press("Down")
press("Control_L", "Return")
assert not popup()
assert board.wait_for_image().get_width() == 24
command("clear")
assert count() == count("pinned") == 1
command("show")
entry.set_text("")
pos = root.translate_coords(popup(), 0, 0)
xfixes.query_version(connection)
handle_cursor = cursor_at(pos.x + 60, pos.y + 20)
row_cursor = cursor_at(pos.x + 60, pos.y + 70)
assert handle_cursor != row_cursor, "Rows must have a different cursor from drag handles"
click(pos.x + 60, pos.y + 70)
assert not popup() and entry.get_text() == "match1 — Привет", entry.get_text()
command("show")
press("Delete")
assert count() == 0
board.set_text("shortcut", -1)
pump(0.3)
command("show")
press("Alt_L", "1")
pump(0.4)
assert entry.get_text().endswith("shortcut")
print("Image round trip, clear and delete OK")

# Fill a form without returning focus to the pinned menu between fields.
form = Gtk.Window(title="Three fields")
column = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
fields = [Gtk.Entry() for _ in range(3)]
for field in fields:
    column.add(field)
form.add(column)
form.move(40, 100)
form.show_all()
form.present()
pump(0.35)
for value in ["part1", "part2", "part3"]:
    board.set_text(value, -1)
    pump()
xtest.fake_input(connection, X.MotionNotify, x=600, y=300)
connection.sync()
command("show")
menu = popup()
pos = root.translate_coords(menu, 0, 0)
pin = (pos.x + menu.get_geometry().width - 26, pos.y + 23)
click(*pin)
press("Alt_L", "3")
assert popup() == menu and fields[0].has_focus() and fields[0].get_text() == "part1"
above = connection.intern_atom("_NET_WM_STATE_ABOVE")
state = connection.intern_atom("_NET_WM_STATE")
assert above in menu.get_full_property(state, X.AnyPropertyType).value
press("Tab")
assert fields[1].has_focus()
press("Alt_L", "2")
assert fields[1].has_focus() and fields[1].get_text() == "part2"
_, x, y = form.get_window().get_origin()
click(x + 25, y + fields[2].get_allocation().y + 12)
assert popup() == menu and fields[2].has_focus()
press("Alt_L", "1")
assert [field.get_text() for field in fields] == ["part1", "part2", "part3"]
assert fields[2].has_focus() and count("pinned") == 0

# Only the original form should give its Alt shortcuts to Stasher.
unrelated_keys = []
listener = win.connect("key-press-event", lambda _, event: unrelated_keys.append(event.keyval))
connection.set_input_focus(win.get_window().get_xid(), X.RevertToParent, X.CurrentTime)
connection.sync()
pump()
press("Alt_L", "2")
assert Gdk.KEY_2 in unrelated_keys and board.wait_for_text() == "part3"
win.disconnect(listener)
click(x + 25, y + fields[2].get_allocation().y + 12)
fields[2].set_position(-1)
click(*pin)
assert popup() == menu and above not in menu.get_full_property(state, X.AnyPropertyType).value
press("Escape")
assert not popup()
delivered = []
form.connect("key-press-event", lambda _, event: delivered.append(event.keyval))
press("Alt_L", "1")
assert Gdk.KEY_1 in delivered, "Unpin must release shortcuts"
board.set_text("unrelated", -1)
pump()
command("show")
press("Control_L", "Shift_L", "p")
press("p")
pos = root.translate_coords(popup(), 0, 0)
click(pos.x + 60, pos.y + 104)
assert popup() and fields[2].get_text() == "part3part2", fields[2].get_text()
press("Alt_L", "3")
assert fields[2].get_text() == "part3part2part1", "Keep filtered numbering"
command("toggle")
assert not popup()
press("Alt_L", "2")
assert Gdk.KEY_2 in delivered, "Closing while pinned must release shortcuts"
command("show")
press("Return")
assert not popup(), "The window pin must reset on close"
form.destroy()
win.present()
pump()
print("Pinned form paste with Tab, field clicks, numbered shortcuts and row clicks OK")

# Capture physical keys before changing the Xvfb keymap. With lv3:alt_switch
# neither Alt emits Alt_L/Alt_R and the Russian layout turns Alt+9 into '['.
left_alt, right_alt = [connection.keysym_to_keycode(k) for k in (XK.XK_Alt_L, XK.XK_Alt_R)]
digits = [connection.keysym_to_keycode(ord(str(n))) for n in range(1, 10)]
bracket = connection.keysym_to_keycode(XK.XK_bracketright)
subprocess.run(["setxkbmap", "-layout", "ru,us", "-variant", "ruu,", "-option", ""], check=True)
board.set_text("[search]", -1)
pump()
board.set_text("shortcut", -1)
pump()
entry.set_text("")
command("show")
press_codes(right_alt, digits[8])
assert popup(), "A dedicated AltGr must still type into search"
press("Return")
assert entry.get_text() == "[search]"

subprocess.run([
    "setxkbmap", "-rules", "evdev", "-model", "pc105",
    "-layout", "hr,ru,us", "-variant", "us,ruu,", "-option", "",
    "-option", "terminate:ctrl_alt_bksp,lv3:alt_switch,shift:both_capslock,caps:ctrl_modifier",
], check=True)
command("clear")
items = [f"item {n}" for n in range(4, 10)] + ["đ", "ї", "]"]
for text in reversed(items):
    board.set_text(text, -1)
    pump()

for group, (layout, symbol) in enumerate([("hr(us)", "đ"), ("ru(ruu)", "ї"), ("us", "]")]):
    select_layout(group)
    # The same physical Alt+] must still type a layout-specific search term.
    entry.set_text("")
    command("show")
    press_codes(left_alt, bracket)
    press("Return")
    assert entry.get_text() == symbol, (layout, symbol, entry.get_text())
    items.remove(symbol)
    items.insert(0, symbol)

    for index, digit in enumerate(digits):
        entry.set_text("")
        command("show")
        alt = left_alt if (group + index) % 2 == 0 else right_alt
        if index == 0:
            xtest.fake_input(connection, X.KeyPress, alt)
            press_codes(digit)
            pump(1.1)  # Longer than the old post-dismissal timeout.
            assert popup() and not entry.get_text(), "Keep the menu until AltGr is released"
            xtest.fake_input(connection, X.KeyRelease, alt)
            connection.sync()
        else:
            press_codes(alt, digit)
        pump(0.2)
        items.insert(0, items.pop(index))
        assert not popup(), f"{layout} Alt+{index + 1} did not close the menu"
        assert entry.get_text() == items[0], (layout, index + 1, items[0], entry.get_text())
    print(f"{layout} search and Alt+1 through Alt+9 with lv3:alt_switch OK")

entry.set_text("")
command("show")
press_codes(digits[5])
press_codes(left_alt, digits[1])
assert popup(), "Typing 6 should filter to a single row after reopening"
press_codes(right_alt, digits[0])
assert entry.get_text() == "item 6", entry.get_text()

# The form should also receive repeated pastes with both Alt keys remapped.
entry.set_text("")
command("show")
press("Control_L", "Shift_L", "p")
press_codes(left_alt, digits[0])
assert popup() and entry.has_focus() and entry.get_text() == "item 6"
press_codes(right_alt, digits[1])
assert entry.get_text() == "item 6" + items[0], entry.get_text()
command("hide")

# A pending selection must not follow the user into a different window or
# survive Escape, even when Alt is released after the destination regains focus.
entry.set_text("")
command("show")
press("space")
xtest.fake_input(connection, X.KeyPress, left_alt)
press_codes(digits[0])
press("Escape")
xtest.fake_input(connection, X.KeyRelease, left_alt)
connection.sync()
pump(0.3)
assert not popup() and not entry.get_text()

command("show")
xtest.fake_input(connection, X.KeyPress, right_alt)
press_codes(digits[0])
other = Gtk.Window(title="Unrelated destination")
other_entry = Gtk.Entry()
other.add(other_entry)
other.show_all()
pump()
connection.set_input_focus(other.get_window().get_xid(), X.RevertToParent, X.CurrentTime)
connection.sync()
pump(0.3)
assert other.is_active()
xtest.fake_input(connection, X.KeyRelease, right_alt)
connection.sync()
pump(0.3)
assert popup() and other.is_active() and not other_entry.get_text()
other.destroy()
command("hide")
win.present()
pump()
assert not entry.get_text()

command("show")
xtest.fake_input(connection, X.KeyPress, left_alt)
press_codes(digits[0])
board.set_text("unrelated clipboard change", -1)
pump()
xtest.fake_input(connection, X.KeyRelease, left_alt)
connection.sync()
pump(0.3)
assert popup() and not entry.get_text()
press("Escape")
assert board.wait_for_text() == "unrelated clipboard change"
print("Pending paste cancelled by Escape, focus change and clipboard replacement OK")
subprocess.run(["setxkbmap", "-layout", "us", "-option", ""], check=True)

# Observe exactly what reaches a terminal, including any extra Ctrl+V.
command("clear")
board.set_text("shortcut", -1)
pump()
terminal = connection.create_resource_object("window", win.get_window().get_xid())
terminal.set_wm_class("gnome-terminal-server", "Gnome-terminal")
connection.sync()
settings = Gio.Settings.new_with_path(
    "org.gnome.Terminal.Legacy.Keybindings", "/org/gnome/terminal/legacy/keybindings/"
)
keys = []


def record_key(_, event):
    keys.append(event.keyval)
    return True


win.connect("key-press-event", record_key)
for binding, expected in [
    ("<Control><Shift>v", [Gdk.KEY_Control_L, Gdk.KEY_Shift_L, Gdk.KEY_V]),
    ("<Primary>v", [Gdk.KEY_Control_L, Gdk.KEY_v]),
    ("disabled", []),
    ("<Alt>v", []),
]:
    settings.set_string("paste", binding)
    Gio.Settings.sync()
    board.set_text("other item", -1)
    pump(0.25)
    keys.clear()
    command("show")
    press("Down")
    press("Return")
    pump(0.4)
    assert keys == expected, (binding, keys)
    if not expected:
        assert popup(), "An unavailable shortcut must not look like a successful paste"
        press("Escape")
    assert not popup()
    assert board.wait_for_text() == "shortcut"
command("quit")
print("Default, remapped and disabled GNOME Terminal paste shortcuts OK")
