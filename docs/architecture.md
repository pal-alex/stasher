# Reading Stasher

Start with [the session](../src/app.rs). Its `handle` function is the table of user actions. Pick an event there and follow it into the module that owns the decision.

## Contracts

[Clip](../src/clip.rs) represents the payload independently of how someone uses it.

```rust
pub enum Clip {
    Text(String),
    Png(Vec<u8>),
}
```

[History](../src/history/mod.rs) owns ordering, deduplication, pins and retention. Its main operations are:

```rust
pub fn record(&mut self, clip: &Clip) -> Result<()>
pub fn entries(&self) -> Result<Vec<Entry>>
pub fn content(&self, id: EntryId) -> Result<Clip>
pub fn toggle_pin(&mut self, id: EntryId) -> Result<()>
pub fn remove(&self, id: EntryId) -> Result<()>
pub fn clear_recent(&self) -> Result<()>
```

In these signatures, `&self` borrows the owner and `&mut self` borrows it exclusively. `Result<()>` means the operation can fail and has no return value on success. A history ID stays stable when an item moves. A visible row number changes as soon as the search changes.

| Owner | Owns | Entry point |
| --- | --- | --- |
| Application | Session lifetime and order of actions | [app.rs](../src/app.rs) |
| Clipboard | External reads, private format hints, pause and writes | [clipboard.rs](../src/clipboard.rs) |
| History | Item identity and persistence | [history/mod.rs](../src/history/mod.rs) |
| Popup | Display, filter, selection and dismissal | [popup/mod.rs](../src/popup/mod.rs) |
| Platform | Window placement, pointer observation, paste target | [platform/mod.rs](../src/platform/mod.rs) |
| Tray | Status icon and controls | [tray.rs](../src/tray.rs) |

## Three paths through the code

**Capture.** GDK announces a change. The clipboard adapter ignores its own writes and drops stale reads. The session passes a typed clip to history. SQLite compares the actual bytes or text and uses a separate position counter for stable order even if two copies happen in the same second.

**Search.** The popup takes a snapshot on open. Filtering updates the existing rows in memory. An invalid quick-paste number does nothing. Mouse and keyboard dispatch the same actions by entry ID. Both the list and the preview release their payloads on dismissal. Opening a large image-heavy history still costs memory because the snapshot contains full PNGs.

**Paste.** The session remembers the target before the popup opens. A valid selection writes the clipboard and records the explicit user action once. Copy closes the menu immediately. For paste, the platform adapter waits for modifiers to be released while the initiating window keeps focus. If the menu has focus, it requests activation of the original window. It checks both the active window and keyboard focus before sending the shortcut. X11 cannot confirm that the receiving application used the clipboard. Dismissing or replacing a pending selection cancels it. If automatic paste is unavailable, the menu stays open with a manual paste hint.

Once X11 accepts the key events, the popup closes unless its window pin is active. A pinned popup stays above the form and leaves keyboard focus there. Its snapshot keeps row numbers stable across pastes. Pinning replaces the outside-click watcher with passive X11 grabs for Alt+1 through Alt+9 on the original window. Those shortcuts use the same visible rows as the popup and skip activation when the target already has focus. Unpinning or closing drops the X11 connection and releases the grabs. Closing resets the window pin. Item pins belong to history and survive dismissal.

## Extension points

These are design notes for future work. Version 1.0 ships neither feature.

- **Pinboards.** A board should own its memberships, labels and ordering. An expiring history ID is unsuitable as the only reference to saved content. Keep a durable copy of the clip or introduce shared storage with explicit retention rules when a real second owner exists. Clearing recent history must leave saved boards intact.
- **Paste Stack.** A temporary session can own an ordered queue of clips. Advance it on an explicit paste action. Ignore clipboard writes made while preparing the next item. Decide separately whether consuming an item changes recency. XTest can signal a shortcut but cannot confirm the receiving application accepted the content.

Keep GTK out of history and SQL out of the popup. Wire new behavior in the session. Put display-only changes in [style.css](../src/popup/style.css) and the associated popup module.
