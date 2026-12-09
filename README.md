# RustyNotepad++

A native Windows Notepad++ rebuild in Rust using Win32 APIs (`windows-rs`).

## Features (MVP)
- **Native Win32 UI**: Main window, menu bar (`File`, `Edit`, `Help`), tab bar (`WC_TABCONTROLW`), status bar (`Ln`, `Col`, `Length`, `UTF-8`), and `RICHEDIT50W` editor controls.
- **Multi-tab editing**: Open multiple files simultaneously, each with independent undo/redo history, scroll position, and caret state.
- **File I/O & Dirty-State Tracking**: New, Open, Save, Save As, Close Tab, `*` dirty indicator on tab labels and window title, and save-changes prompts before closing modified tabs or exiting.
- **Keyboard Shortcuts**:
  - `Ctrl+N` — New tab
  - `Ctrl+O` — Open file
  - `Ctrl+S` — Save
  - `Ctrl+Shift+S` — Save As
  - `Ctrl+W` — Close active tab

## Prerequisites
1. [Rust toolchain (`rustup` / `cargo`)](https://rustup.rs/)
2. Visual Studio Build Tools (Desktop development with C++) for the Windows MSVC linker

## Build & Run
```powershell
cargo build --release
cargo run
```
