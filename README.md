# RustyNotepad++

<div align="center">

**A fast, native Windows text editor built with Rust and the Win32 API.**

[![Windows CI](https://github.com/RupeshHacker/RustyNotepad/actions/workflows/ci.yml/badge.svg)](https://github.com/RupeshHacker/RustyNotepad/actions/workflows/ci.yml)
[![License: GPL v3](https://img.shields.io/badge/License-GPLv3-blue.svg)](LICENSE)
![Platform](https://img.shields.io/badge/platform-Windows-0078D4)
![Rust](https://img.shields.io/badge/Rust-1.70+-orange)

</div>

---

## Overview

RustyNotepad++ is a lightweight Notepad++-inspired editor for Windows. It uses native Win32 controls through [`windows-rs`](https://github.com/microsoft/windows-rs), while keeping the implementation in Rust and without an external UI framework.

## Features

| | |
| --- | --- |
| **Tabbed editing** | Open multiple documents with independent edit history, scroll position, and caret state |
| **Native RichEdit** | Uses `RICHEDIT50W` for responsive, native text editing |
| **Modern Win32 UI** | Visual Styles, owner-drawn tabs, and Per-Monitor DPI awareness |
| **Line gutter** | Scroll-synchronized line numbers with active-line highlighting |
| **Bracket tools** | Matching bracket highlighting and unmatched or unclosed bracket detection |
| **Find & replace** | Native modeless dialogs with case, whole-word, direction, wrap, replace, and replace-all options |
| **File workflows** | New, Open, Save, Save As, Close Tab, and unsaved-change prompts |
| **Status information** | Line/column, character length, bracket status, and encoding position |

### Tab behavior

- Click a tab to switch documents
- Click **×** or middle-click a tab to close it
- Active tabs display a blue accent bar
- Modified tabs show a `*` indicator
- Closing an unsaved tab opens a save confirmation prompt

## Keyboard shortcuts

| Action | Shortcut |
| --- | --- |
| New tab | `Ctrl+N` |
| Open file | `Ctrl+O` |
| Save | `Ctrl+S` |
| Save As | `Ctrl+Shift+S` |
| Close tab | `Ctrl+W` |
| Find | `Ctrl+F` |
| Find next | `F3` |
| Replace | `Ctrl+H` |
| Undo | `Ctrl+Z` |
| Redo | `Ctrl+Y` |
| Cut | `Ctrl+X` |
| Copy | `Ctrl+C` |
| Paste | `Ctrl+V` |
| Select all | `Ctrl+A` |

Command-line file arguments are supported:

```powershell
.\target\release\rusty_notepad.exe "C:\Users\Name\Documents\example.txt"
```

## Requirements

- Windows 10 or later
- [Rust toolchain](https://rustup.rs/) with the MSVC target
- Visual Studio Build Tools with **Desktop development with C++**

## Build

Clone the repository and run:

```powershell
git clone https://github.com/RupeshHacker/RustyNotepad.git
cd RustyNotepad
cargo test --locked
cargo build --release --locked
```

The release executable is created at:

```text
target\release\rusty_notepad.exe
```

## Run

### Development build

```powershell
cargo run
```

### Release build

```powershell
.\target\release\rusty_notepad.exe
```

## Project structure

```text
src/
├── app.rs        # Application state and document/tab management
├── brackets.rs   # Bracket matching and validation
├── document.rs   # Document and file operations
├── main.rs       # Win32 entry point and window message handling
├── search.rs     # Find and replace behavior
└── ui.rs         # Controls, menus, accelerators, and rendering
```

## Contributing

Contributions are welcome!

1. Fork the repository
2. Create a feature branch
3. Make and test your changes
4. Open a pull request

Please run `cargo test --locked` before submitting.

## License

Distributed under the [GNU General Public License v3.0](LICENSE).
