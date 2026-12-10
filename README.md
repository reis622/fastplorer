# Fastplorer

**Fastplorer is a fast, keyboard-first file explorer and file search tool for Windows.** Press a global hotkey (default **F9**) and a small window opens at your mouse cursor. Results appear as you type. From there you can open files, browse folders, copy/move, rename, or restore from the Recycle Bin. Everything works from the keyboard, and mouse-only use works too.

The interface is available in **English and Turkish**.

## Why it's fast

- **Ready-made index:** fixed drives are scanned in parallel in the background into a compact in-memory index. The index is cached on disk and loads instantly on the next start. You can search while scanning is still running. System folders (Windows, `$Recycle.Bin`, …) are skipped.
- **Search as you type:** every keystroke runs a multi-threaded ranked search: prefix, word start, contains, then fuzzy. Turkish letters are folded (ı/i/İ, ş/s …).
- **Instant open:** the app waits in the tray; the global hotkey shows and hides it from anywhere. It hides itself when you click elsewhere or open a file (unless locked).
- **Keyboard-driven:** selection, navigation, actions and menus all work with single keys.
- **Lightweight:** a single `.exe`, no installer.

## Features

### Search modes (F1)
The chip at the left of the search box shows the mode. Press **F1** or click the chip to cycle **Name → Extension → Content**. **Shift+F1** or a **right-click** on the chip goes back one mode.
- **Name:** searches file and folder names (several words allowed).
- **Extension:** type an extension and press Enter (e.g. `pdf`); results are limited to that type. The ✕ on the chip removes the filter.
- **Content:** searches inside text files. Results stream in, newest files first, with the matching line and its number.
- With an empty search box, **recent items** are listed: things you opened, Windows recent files and recently changed files.

### Sorting: `:na` `:si` `:da` (Ctrl+1/2/3)
Results are ranked by relevance by default. Add a token at the end of the search:
- **`:na`** name (A→Z), **`:si`** size (largest first), **`:da`** date (newest first). Add **`-`** to reverse (`:na-`, `:si-`, `:da-`).
- Example: `report :si`. Tokens also work inside folders.
- **Ctrl+1 / Ctrl+2 / Ctrl+3** insert the token; pressing the same shortcut again reverses it. Sorting is not sticky.
- With `:si`, folder sizes are calculated in the background; the list re-sorts as sizes arrive.

### Terminal commands with `>`
- Type something starting with **`>`** and press **Enter** to run it in the terminal chosen in Settings (Windows Terminal, PowerShell, CMD …), in a separate window that stays open. It runs in the folder you are browsing, otherwise in your user folder. Example: `>ipconfig /all`. Text starting with `/` is a normal search.
- **Chains:** each `>` starts the next command in the same window; commands run in order and stop if one fails. `>git pull >cargo build --release`
- **New window with `>>`:** `>git pull >cargo build --release >>explorer .` runs the first two in window 1 and `explorer .` in window 2.
- **Redirects with `\>`:** `>dir \>list.txt` runs `dir >list.txt`; `\>>` appends.
- **Hyper and custom terminals:** Hyper can't receive a command from outside, so Fastplorer opens it in the folder and **copies the command to the clipboard**; paste and press Enter.

### Browsing and file operations
- **Folder browsing:** newest-modified first, clickable breadcrumb path; Ctrl+← or the mouse back button goes up.
- **Tab action card and right-click menu** with one-letter keys: Open, Preview, Show in Explorer, Refresh (F5), and more.
- **Copy / cut / paste** through the Windows clipboard, with conflict handling (overwrite / new name / cancel).
- **Delete** always goes to the Recycle Bin after confirmation.
- **Multi-select:** Ctrl+M, Space, Shift+↑/↓, Ctrl+A.
- **Recent destinations** (Tab → g).
- **Bin manager:** a folder of small `.cmd` launchers that open files from a terminal by alias; "Add to PATH" makes them work in new terminals.
- **Quick notes** (Ctrl+N) never overwrite existing files.
- **Open a terminal here** (Ctrl+T).
- **Preview** (Shift+Space): text/code, images, zip contents, folders.
- **Recycle Bin view:** search "recycle"/"bin" or browse the Desktop. Deleted items are listed with original folder and deletion date. **Restore** never overwrites (`name (2).ext`) and recreates missing folders. There is no permanent delete.

### Window behaviour
- **Opens at the mouse cursor:** when the hidden window is shown (F9, tray, second launch), it is placed so that the cursor sits on the magnifier at the left of the search bar, so you can start typing right away. The window is kept fully inside the work area of the monitor the cursor is on (not under the taskbar), with correct handling of mixed-DPI multi-monitor setups. A window that is already visible is only brought to the front.
- **Lock (Ctrl+L or the lock icon in the bottom bar):** while locked, Fastplorer behaves like a normal window and does not hide on focus loss, after opening something, or on a click elsewhere. **Esc**, **F9** and the tray icon still hide it. A locked, visible window hides on the **first** F9 press even when it doesn't have focus. The lock is not saved: **Fastplorer always starts unlocked**.
- **Move while locked:** the magnifier turns into a grip handle (⋮⋮) drawn in the app's theme colours, and the cursor becomes a move cursor. Drag the handle to move the window anywhere, including another monitor. The position is remembered across hide/show until you restart the app. Unlocked, the icon is the magnifier again and cannot be dragged.

### Mouse
- Every hint in the bottom bar is clickable; the mode chip, breadcrumb, gear and menus all work with the mouse; the wheel scrolls lists and menus. Right-click opens the context menu.
- **Click the selected row again to open it:** the first click selects a row; a later single click on that same, already selected row (no time limit) enters the folder or opens the file, like Enter or a double-click. Double-click still works and never opens twice. Ctrl/Shift-clicks, right-clicks and clicks in multi-select mode don't open.

### Settings (Ctrl+S or the gear)
- **Global hotkey:** default F9; can be changed to another key combination.
- **Start with Windows.**
- **Terminal choice.**
- **Language:** English or Turkish; applied immediately. On first run Fastplorer uses Turkish if the Windows display language is Turkish, otherwise English.
- **Explorer right-click menu:** adds **"Open in Fastplorer"** to folders, folder backgrounds, drives and files. It opens Fastplorer in that folder (or brings the running one to the front); for a file it opens its folder with the file selected. Written for your user only (no admin needed) and removed cleanly when turned off. Off by default; on Windows 11 it is under "Show more options".
  - **Self-healing:** while the setting is on, Fastplorer checks the registered command and icon on every start, in the background. If they point to a different or missing exe, or the keys were removed (e.g. by a registry cleaner), all entries are rewritten. If nothing changed, nothing is written.

## Keyboard shortcuts

| Key | Action |
|---|---|
| F9 (configurable) | Show/hide the window from anywhere |
| Typing | Search |
| F1 | Search mode: Name → Extension → Content |
| Shift+F1 / right-click on the mode chip | Previous search mode |
| Ctrl+1 / Ctrl+2 / Ctrl+3 | Sort by name / size / date (again to reverse) |
| `>command` + Enter | Run the command in the terminal (`>` next command, `>>` new window, `\>` redirect) |
| ↑ / ↓, PageUp / PageDown, Home / End | Move in the list |
| Enter | Open / enter folder (in multi-select: open all selected) |
| Alt+Enter | Show in Explorer |
| Shift+Space | Preview |
| Tab | Action menu (letter keys) |
| Right-click / Shift+F10 | Context menu |
| Ctrl+← / mouse back button | Parent folder |
| Esc | Back / hide |
| Ctrl+C / Ctrl+X / Ctrl+V | Copy / Cut / Paste |
| Ctrl+Shift+C | Copy path |
| F2 | Rename |
| Del | Send to the Recycle Bin (with confirmation) |
| Ctrl+M | Toggle multi-select |
| Space (multi-select) | Mark |
| Shift+↑ / ↓ | Select a range |
| Ctrl+A (multi-select) | Select all |
| Ctrl+N | Take a note |
| Ctrl+T | Open a terminal |
| Ctrl+S | Settings |
| Ctrl+L | Lock / unlock (locked: no auto-hide, window can be dragged) |
| F5 | Refresh the index |

## Install

1. Download `Fastplorer.exe` from [Releases](../../releases).
2. Run it. No installer is needed; it targets Windows 10 and 11.
3. On first start, Fastplorer **installs itself to `%USERPROFILE%\bin\Fastplorer.exe`** (the folder is created if missing), starts from there and exits the downloaded copy. From then on it always runs from that path, and the Explorer right-click menu and start-with-Windows entry point to it. You can delete or move the downloaded file afterwards.
   - Running a newer download replaces an older bin copy (a running older instance is asked to close first). A newer bin copy is never downgraded.
   - If copying fails (e.g. permissions), Fastplorer keeps running from where it was started.
   - Settings and the index live in `%LOCALAPPDATA%\Fastplorer`.
4. The first indexing runs in the background; you can search while it runs.

## Build from source

Requires Rust (2024 edition).

```
cargo build --release                                      # on Windows
cargo zigbuild --release --target x86_64-pc-windows-gnu    # cross-compile from Linux (cargo-zigbuild + zig)
cargo test
```

## Credits

- The lock icons (`lock`, `lock-open`) and the move handle (`grip-vertical`) come from [Lucide](https://lucide.dev), ISC License, © Lucide Contributors.
