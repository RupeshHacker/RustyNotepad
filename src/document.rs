use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::UI::Controls::RichEdit::{
    EM_EXLIMITTEXT, EM_SETEVENTMASK, ENM_CHANGE, ENM_SCROLL, ENM_SELCHANGE,
};
use windows::Win32::UI::Controls::EM_SETMARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, SendMessageW, EC_LEFTMARGIN, EC_RIGHTMARGIN, ES_AUTOHSCROLL,
    ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL, ES_WANTRETURN, HMENU, WINDOW_EX_STYLE, WM_SETFONT,
    WS_CHILD, WS_HSCROLL, WS_VSCROLL,
};

use crate::ui::{to_wide, IDC_EDIT_BASE};

/// Represents a single open editor tab and its underlying RichEdit control.
pub struct Document {
    pub hwnd_edit: HWND,
    pub path: Option<PathBuf>,
    pub title: String,
    pub dirty: bool,
    pub encoding: &'static str,
}

impl Document {
    /// Creates a new hidden RichEdit (`RICHEDIT50W`) child window for this document.
    pub unsafe fn new(
        hwnd_parent: HWND,
        hinstance: HINSTANCE,
        font: HFONT,
        title: String,
        path: Option<PathBuf>,
        id_offset: usize,
    ) -> windows::core::Result<Self> {
        let class_name = to_wide("RICHEDIT50W");
        let style = WS_CHILD
            | WS_VSCROLL
            | WS_HSCROLL
            | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                (ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL | ES_WANTRETURN | ES_NOHIDESEL)
                    as u32,
            );

        let hwnd_edit = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR::null(),
            style,
            0,
            0,
            100,
            100,
            hwnd_parent,
            HMENU((IDC_EDIT_BASE + id_offset as isize) as *mut _),
            hinstance,
            None,
        )?;

        // Apply monospace font.
        SendMessageW(
            hwnd_edit,
            WM_SETFONT,
            WPARAM(font.0 as usize),
            LPARAM(1),
        );

        // Allow large files (up to 64 MB), set comfortable horizontal margins,
        // and enable EN_CHANGE, EN_SELCHANGE, and EN_VSCROLL notifications.
        SendMessageW(hwnd_edit, EM_EXLIMITTEXT, WPARAM(0), LPARAM(64 * 1024 * 1024));
        SendMessageW(
            hwnd_edit,
            EM_SETMARGINS,
            WPARAM((EC_LEFTMARGIN | EC_RIGHTMARGIN) as usize),
            LPARAM(((10isize) << 16) | 10),
        );
        SendMessageW(
            hwnd_edit,
            EM_SETEVENTMASK,
            WPARAM(0),
            LPARAM((ENM_CHANGE | ENM_SELCHANGE | ENM_SCROLL) as isize),
        );

        Ok(Self {
            hwnd_edit,
            path,
            title,
            dirty: false,
            encoding: "UTF-8",
        })
    }

    /// Returns the tab label, prefixing `* ` when the document has unsaved changes.
    pub fn tab_label(&self) -> String {
        if self.dirty {
            format!("* {}", self.title)
        } else {
            self.title.clone()
        }
    }

    /// Destroys the underlying Win32 edit control.
    pub unsafe fn destroy(&self) {
        let _ = DestroyWindow(self.hwnd_edit);
    }
}
