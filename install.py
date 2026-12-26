#!/usr/bin/python3
"""Per-user installation for Linux Mint. No root privileges required."""
import argparse
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parent
APP = "io.github.pal_alex.Stasher"
HOME = Path.home()
DATA = Path(os.getenv("XDG_DATA_HOME", HOME / ".local/share"))
BIN = HOME / ".local/bin/stasher"
ICON = DATA / f"icons/hicolor/scalable/apps/{APP}.svg"
MENU = DATA / f"applications/{APP}.desktop"
START = Path(os.getenv("XDG_CONFIG_HOME", HOME / ".config")) / "autostart/stasher.desktop"


def shortcut(remove=False):
    from gi.repository import Gio

    base = "org.cinnamon.desktop.keybindings"
    parent = Gio.Settings.new(base)
    names = parent.get_strv("custom-list")
    command = shlex.quote(str(BIN)) + " toggle"
    binding = "<Super>v"

    def custom(name):
        return Gio.Settings.new_with_path(
            base + ".custom-keybinding",
            f"/org/cinnamon/desktop/keybindings/custom-keybindings/{name}/",
        )

    current = [name for name in names if name.startswith("custom")]
    for name in current:
        entry = custom(name)
        if entry.get_string("command") == command and entry.get_string("name") == "Stasher":
            if remove:
                names.remove(name)
                parent.set_strv("custom-list", names)
                for key in ["name", "command", "binding"]:
                    entry.reset(key)
                Gio.Settings.sync()
            return
    if remove:
        return

    bindings = [key for name in current for key in custom(name).get_strv("binding")]
    for schema in [base, base + ".wm", base + ".media-keys"]:
        settings = Gio.Settings.new(schema)
        for key in settings.props.settings_schema.list_keys():
            value = settings.get_value(key)
            if value.get_type_string() == "as":
                bindings.extend(value.unpack())
    if any(key.lower() in ("<super>v", "<mod4>v") for key in bindings):
        print("Super+V is already assigned. Existing bindings kept.", file=sys.stderr)
        return
    index = 0
    while f"custom{index}" in names or custom(f"custom{index}").get_string("command"):
        index += 1
    name = f"custom{index}"
    entry = custom(name)
    entry.set_string("name", "Stasher")
    entry.set_string("command", command)
    entry.set_strv("binding", [binding])
    parent.set_strv("custom-list", names + [name])
    Gio.Settings.sync()
    print("Cinnamon shortcut installed: Super+V")


def desktop(path, action):
    path.parent.mkdir(parents=True, exist_ok=True)
    executable = str(BIN).replace("%", "%%")
    path.write_text(f"""[Desktop Entry]
Type=Application
Name=Stasher
Comment=Search clipboard history
Comment[ru]=Поиск по истории буфера обмена
Exec="{executable}" {action}
Icon={APP}
StartupWMClass={APP}
Terminal=false
Categories=Utility;
Keywords=clipboard;paste;history;
""")


def install(args):
    binary = ROOT / "stasher"
    if not binary.exists():
        binary = ROOT / "target/release/stasher"
    if not binary.exists():
        sys.exit("Run cargo build --release --locked first.")
    if BIN.exists() and not MENU.exists():
        sys.exit(f"Refusing to overwrite an unrelated executable at {BIN}.")
    for source, target in [(binary, BIN), (ROOT / f"assets/{APP}.svg", ICON)]:
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(source, target.with_suffix(".new"))
        target.with_suffix(".new").replace(target)
    desktop(MENU, "toggle")
    if args.autostart:
        desktop(START, "daemon")
    if args.shortcut:
        shortcut()
    print(f"Installed {BIN}. Open Stasher from the applications menu.")


def uninstall():
    if not MENU.exists() or f'Exec="{BIN}" toggle' not in MENU.read_text():
        sys.exit("No matching Stasher installation found.")
    if "Cinnamon" in os.getenv("XDG_CURRENT_DESKTOP", ""):
        shortcut(remove=True)
    for path in [BIN, ICON, MENU, START]:
        path.unlink(missing_ok=True)
    print("Uninstalled. Your history is still in", DATA / "stasher")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--autostart", action="store_true", help="start at login")
    parser.add_argument("--shortcut", action="store_true", help="bind Super+V in Cinnamon")
    parser.add_argument("--uninstall", action="store_true", help="remove files and shortcut")
    args = parser.parse_args()
    if args.uninstall:
        uninstall()
    else:
        install(args)
    if shutil.which("update-desktop-database"):
        subprocess.run(["update-desktop-database", "-q", DATA / "applications"], check=True)
