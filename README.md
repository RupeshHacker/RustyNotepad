# RustyNotepad++

A fast, native Windows Notepad++ rebuild in Rust using Win32 APIs (`windows-rs`).

## Features
- **Modern Native Win32 UI**: Windows Visual Styles (Common Controls v6) and Per-Monitor DPI awareness (`PerMonitorV2`), main menu bar (`File`, `Edit`, `Search`, `Help`), and 4-part status bar (`Ln/Col`, `Length`, `Brackets`, `Encoding`).
- **Modern Multi-Tab Editing**: Owner-drawn flat tabs with an active `#0078D4` accent bar, clickable `×` close button, middle-click tab closing, and independent undo/redo, scroll, and caret state per tab (`RICHEDIT50W`).
- **Line-Number Gutter**: Scroll-synced line-number margin with active line highlighting.
- **Bracket Matching & Unclosed-Bracket Detection**: Highlights matching `()`, `[]`, `{}` pairs at the cursor in blue, highlights any unclosed or unmatched brackets in red, and reports `Brackets: OK` or `Unclosed: N (Ln L)` in the status bar.
- **Find & Replace**: Modeless native Find (`Ctrl+F`), Find Next (`F3`), and Replace (`Ctrl+H`) dialogs with Match Case, Match Whole Word, Up/Down search with wrap-around, Replace, and Replace All.
- **File I/O & Dirty-State Tracking**: New, Open, Save, Save As (with 12 language/config file-type filters), Close Tab, `*` unsaved-changes indicator, and save prompts before closing modified tabs or exiting.

## Keyboard Shortcuts
- `Ctrl+N` — New tab
- `Ctrl+O` — Open file
- `Ctrl+S` — Save
- `Ctrl+Shift+S` — Save As
- `Ctrl+W` — Close active tab
- `Ctrl+F` — Find
- `F3` — Find Next
- `Ctrl+H` — Replace
- `Ctrl+Z` / `Ctrl+X` / `Ctrl+C` / `Ctrl+V` / `Ctrl+A` — Standard edit actions

## Prerequisites
1. [Rust toolchain (`rustup` / `cargo`)](https://rustup.rs/)
2. Visual Studio Build Tools (Desktop development with C++) for the Windows MSVC linker

## Build, Test & Run
```powershell
cargo test
cargo build --release
cargo run
```
