use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::HFONT;
use windows::Win32::UI::Controls::RichEdit::{
    EM_EXLIMITTEXT, EM_REDO, EM_SETUNDOLIMIT, EM_SETEVENTMASK, ENM_CHANGE, ENM_SCROLL, ENM_SELCHANGE,
};
use windows::Win32::UI::Controls::{EM_SETMARGINS, EM_UNDO};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_MENU, VK_RETURN, VK_Y, VK_Z,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DestroyWindow, SendMessageW, SetWindowLongPtrW,
    EC_LEFTMARGIN, EC_RIGHTMARGIN, ES_AUTOHSCROLL, ES_AUTOVSCROLL, ES_MULTILINE, ES_NOHIDESEL,
    ES_WANTRETURN, GWLP_WNDPROC, HMENU, WINDOW_EX_STYLE, WM_CHAR, WM_KEYDOWN, WM_SETFONT,
    WNDPROC, WS_CHILD, WS_HSCROLL, WS_VSCROLL,
};

use crate::brackets::to_richedit_units;
use crate::ui::{
    get_edit_wide, get_selection_range, leading_whitespace_at_line, replace_selection, to_wide,
    IDC_EDIT_BASE,
};

static ORIG_EDIT_PROC: AtomicIsize = AtomicIsize::new(0);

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
        SendMessageW(
            hwnd_edit,
            EM_SETUNDOLIMIT,
            WPARAM(1000),
            LPARAM(0),
        );

        let orig = SetWindowLongPtrW(
            hwnd_edit,
            GWLP_WNDPROC,
            edit_wnd_proc as *const () as isize,
        );
        let _ = ORIG_EDIT_PROC.compare_exchange(0, orig, Ordering::Relaxed, Ordering::Relaxed);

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

unsafe extern "system" fn edit_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let orig = ORIG_EDIT_PROC.load(Ordering::Relaxed);
    let orig_proc: WNDPROC = std::mem::transmute(orig);

    if msg == WM_KEYDOWN {
        let ctrl_down = GetKeyState(VK_CONTROL.0 as i32) < 0;
        if ctrl_down {
            match wparam.0 {
                key if key == VK_Z.0 as usize => {
                    let _ = SendMessageW(hwnd, EM_UNDO, WPARAM(0), LPARAM(0));
                    return LRESULT(0);
                }
                key if key == VK_Y.0 as usize => {
                    let _ = SendMessageW(hwnd, EM_REDO, WPARAM(0), LPARAM(0));
                    return LRESULT(0);
                }
                _ => {}
            }
        }
    }

    if msg == WM_KEYDOWN && wparam.0 == VK_RETURN.0 as usize {
        let ctrl_down = GetKeyState(VK_CONTROL.0 as i32) < 0;
        let alt_down = GetKeyState(VK_MENU.0 as i32) < 0;
        if !ctrl_down && !alt_down {
            let units = to_richedit_units(&get_edit_wide(hwnd));
            let (sel_start, _) = get_selection_range(hwnd);
            let indent = leading_whitespace_at_line(&units, sel_start);
            let to_insert = format!("\r{indent}");
            replace_selection(hwnd, &to_insert);
            return LRESULT(0);
        }
    }

    if msg == WM_CHAR && wparam.0 == '\r' as usize {
        return LRESULT(0);
    }

    CallWindowProcW(orig_proc, hwnd, msg, wparam, lparam)
}
