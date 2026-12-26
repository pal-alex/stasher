"""Desktop integration tests. Run inside tests/smoke.sh only."""
import os
import sqlite3
import subprocess
import time
from pathlib import Path

import gi
from Xlib import X, XK, display
from Xlib.ext import xtest

gi.require_version("Gtk", "3.0")
gi.require_version("Gdk", "3.0")
from gi.repository import Gdk, GdkPixbuf, Gtk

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
    assert all(codes)
    for code in codes:
        xtest.fake_input(connection, X.KeyPress, code)
    for code in reversed(codes):
        xtest.fake_input(connection, X.KeyRelease, code)
    connection.sync()
    pump()


def click(x, y):
    xtest.fake_input(connection, X.MotionNotify, x=x, y=y)
    for event in [X.ButtonPress, X.ButtonRelease]:
        xtest.fake_input(connection, event, 1)
    connection.sync()
    pump(0.3)


def popup():
    windows = root.get_full_property(connection.intern_atom("_NET_CLIENT_LIST"), X.AnyPropertyType)
    for xid in windows.value:
        window = connection.create_resource_object("window", xid)
        if "Stasher" in str(window.get_wm_class()) and window.get_attributes().map_state == X.IsViewable:
            return window
    return None


def count(where="1"):
    return db.execute("SELECT COUNT(*) FROM history WHERE " + where).fetchone()[0]


win = Gtk.Window(title="Paste destination")
entry = Gtk.Entry()
hits = []
entry.connect("button-press-event", lambda *_: hits.append(1))
win.add(entry)
win.show_all()
win.present()
pump(0.4)
board = Gtk.Clipboard.get(Gdk.SELECTION_CLIPBOARD)
for value in ["match1 — Привет", "match2", "unrelated"]:
    board.set_text(value, -1)
    pump(0.25)
assert count() == 3
command("toggle")
assert popup()
for letter in "match":
    press(letter)
press("Down")
press("Alt_L", "9")
assert popup() and not entry.get_text(), "Missing shortcut must not paste the selection"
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
command("quit")
print("Image round trip, clear and delete OK")
