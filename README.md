# Stasher

A small clipboard history for Linux Mint Cinnamon. Open it near the pointer, type a few letters and press **Enter** to paste back into the previous window.

![Stasher in Mint-Y light with the window unpinned](docs/light.png) ![Stasher in Mint-Y dark with the window pinned](docs/dark.png)

Stasher remembers plain text and PNG images. It keeps the latest 100 distinct unpinned items. Pins stay at the top until you unpin or delete them. The menu follows the GTK theme. Hover over a long entry for a preview or use the keyboard.

## Run on Linux Mint 22.x

Download the [Linux x86-64 release](https://github.com/pal-alex/stasher/releases/latest), unpack it and run `./stasher` inside the extracted folder. This opens the menu and starts recording the clipboard. Closing the menu leaves Stasher running in the system tray. Choose **Quit** there to stop it.

For a per-user installation, run `./install.py`. This adds the application to your menu and installs the executable in `~/.local/bin`. To start it at login and register **Super+V** in Cinnamon, use:

```sh
./install.py --autostart --shortcut
```

The installer checks Cinnamon's configured bindings and leaves an existing Super+V assignment in place. To choose another combination, open **System Settings → Keyboard → Shortcuts → Custom Shortcuts** and set the command to the absolute path of `~/.local/bin/stasher` followed by ` toggle`. Stasher uses its own history, separate from Cliccy.

**X11 is the target for 1.0.** Automatic paste uses XTest and checks that the original window regained focus. In GNOME Terminal, Stasher follows the configured paste shortcut for Ctrl+V or Ctrl+Shift+V. If paste is disabled or assigned to another shortcut, Stasher leaves the item on the clipboard for manual paste. It uses Ctrl+Shift+V for other recognized terminals and Ctrl+V elsewhere. Use Ctrl+Enter to copy without pasting. Native Wayland sessions can restrict background capture and placement. Automatic paste is disabled there.

## Keyboard and mouse

To fill a form, copy the values in order. Click the first field, open Stasher with **Super+V** and click the pin beside the result count or press **Ctrl+Shift+P**. For three values, press **Alt+3**, **Tab**, **Alt+2**, **Tab**, **Alt+1**. Release Alt after each number. You can also click a field or a result.

The pinned menu stays above the form and keeps its search and row numbers between pastes. Focus stays in the form after each paste. The **Alt+1 … Alt+9** shortcuts work in Stasher and the original form window. Other windows keep their own shortcuts. Click the pin again and press **Esc** to close, or use **Super+V** from the form if it's configured to toggle Stasher. Closing resets the window pin.

If Stasher covers the input field, drag the empty search bar or the bottom shortcut strip to move it. When a search is in progress, drag the magnifying glass, the item count or the bottom strip. The next time you open Stasher it appears near the pointer again.

| Input | Action |
| --- | --- |
| Type | Search visible history, including pins |
| ↑ / ↓ | Move through results |
| Enter or click | Paste the selected item |
| Ctrl+Enter | Copy without sending a keystroke |
| Alt+1 … Alt+9 | Paste the corresponding visible result |
| Space | Toggle preview |
| Shift+Space | Type a space in a search |
| Ctrl+P | Pin or unpin the selected item |
| Ctrl+Shift+P | Pin or unpin the window |
| Delete | Remove the selected item |
| Esc | Close the preview, then the menu |
| Click outside | Pass the click through and dismiss the menu unless pinned |

If your keyboard layout assigns both Alt keys to AltGr, use either one with the number keys 1–9 for quick paste. When a separate Alt key is available, AltGr keeps typing special characters in the search field.

Release Alt to finish pasting. Stasher keeps the menu open until it can send the paste shortcut to the original window. If automatic paste is unavailable, the bottom strip shows a manual paste hint. Press Esc to close the menu and paste from the clipboard yourself.

The list marks line breaks with **↵** and shows the total line count for multiline entries. The preview and pasted text keep the original line breaks.

Hover over a row to see a pointing hand and reveal pin and delete buttons. After about half a second, Stasher previews images, multiline text and single lines of 36 characters or more. Press **Space** to preview any selected entry.

The menu stays open even if you leave it idle or another window takes focus.

The tray also offers **Pause capture**, **Clear recent history** and **Quit**.

## Privacy and data

Stasher reads the current clipboard on startup and watches changes to the regular clipboard. It leaves primary selection (middle-click paste) alone. History lives in `$XDG_DATA_HOME/stasher/history.db`, normally `~/.local/share/stasher/history.db`. It is an unencrypted SQLite database. Stasher has no network or sync feature.

Some applications provide a sensitive-content marker. Stasher skips recognized markers when GTK exposes them. **Unmarked passwords and tokens can be saved.** Pause capture before copying secrets. Clearing recent history preserves pinned items and leaves the system clipboard unchanged.

## Commands

| Command | Effect |
| --- | --- |
| `stasher daemon` | Start in the background without opening the menu |
| `stasher show`, `stasher hide`, `stasher toggle` | Control the menu |
| `stasher clear` | Clear unpinned history |
| `stasher quit` | Stop the session |
| `stasher version` | Print the installed version |

Quit Stasher before upgrading or running `./install.py --uninstall`. Uninstall keeps your history.

## Build and test

Use current stable Rust with Cargo, rustfmt and Clippy. On Linux Mint 22 or Ubuntu 24.04:

```sh
sudo apt install build-essential pkg-config libgtk-4-dev
cargo build --release --locked
./target/release/stasher
```

The [architecture guide](docs/architecture.md) describes the module interfaces. To run the desktop checks, install the additional test packages and run:

```sh
sudo apt install xvfb xauth metacity dbus-daemon python3-gi python3-xlib gir1.2-gtk-3.0
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
tests/smoke.sh
```

The desktop test runs under Xvfb with a private D-Bus session and a temporary database. It uses synthetic clipboard entries and an independent GTK 3 paste target. It switches between `hr(us)`, `ru(ruu)` and `us` inside Xvfb to check search and Alt+1 through Alt+9 with both Alt keys mapped to AltGr.

## Midva

Development, Full verification and merges use `verification.json`. Run the same checks locally with `bash .midva/scripts/check`. The `--release` option also builds and smoke-tests the optimized binary.

In the task chat, choose **Run process → Install locally**. If the task is already in local `main`, Midva installs the current base. Otherwise it runs **Merge tree to base** with AI repair for conflicts. This step pushes the integrated changes to `origin/main`. A failed merge stops the installation.

The installer checks that exact commit and stops if the checks fail or `main` moves. It updates Stasher on the runner’s Cinnamon desktop, restarts it and verifies the running executable. History, shortcuts, autostart settings and version numbers stay intact. If startup fails, fix the problem and run the process again.

To publish, merge the intended task into `main` first. In the task chat, open **Run process** and confirm **Publish patch**, **Publish minor** or **Publish major**. The release includes all commits on the runner’s local `main`. Unmerged task changes stay out of the release.

Each action runs `.midva/scripts/publish` from `main` with `RELEASE_BUMP` set to `patch`, `minor` or `major`. The runner needs a clean checkout at `STASHER_REPO`, a Rust installation under `STASHER_DEV_HOME` and Git access to `origin`. The script checks the new version in a temporary worktree, then pushes the commit and annotated `vX.Y.Z` tag together. GitHub release pages and binaries are managed separately.

## Credits

Stasher started from [Cliccy v0.4.8](https://github.com/tranhuuhuy297/cliccy/tree/v0.4.8) by tranhuuhuy297. The compact keyboard-driven menu takes inspiration from [Maccy](https://maccy.app/). Stasher is independently maintained under the [MIT license](LICENSE).
