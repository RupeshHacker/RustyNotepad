use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, InvalidateRect, CLEARTYPE_QUALITY, DEFAULT_CHARSET, DEFAULT_PITCH, FF_DONTCARE,
    FF_MODERN, FIXED_PITCH, HFONT,
};
use windows::Win32::UI::Controls::Dialogs::{
    GetOpenFileNameW, GetSaveFileNameW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY,
    OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW,
};
use windows::Win32::UI::Controls::RichEdit::{
    CFE_AUTOBACKCOLOR, CFE_AUTOCOLOR, CFE_BOLD, CFM_BACKCOLOR, CFM_BOLD, CFM_COLOR,
    CHARFORMAT2W, CHARFORMATW, CHARRANGE, EM_EXGETSEL, EM_EXSETSEL, EM_SETCHARFORMAT,
    SCF_SELECTION,
};
use windows::Win32::UI::Controls::{
    EM_GETFIRSTVISIBLELINE, EM_GETLINECOUNT, EM_LINEFROMCHAR, EM_LINEINDEX, EM_REPLACESEL,
    EM_SCROLLCARET,
};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_F3;
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreateAcceleratorTableW, CreateMenu, CreatePopupMenu, GetWindowTextLengthW,
    GetWindowTextW, SendMessageW, SetWindowTextW, ACCEL, FCONTROL, FSHIFT, FVIRTKEY, HACCEL,
    HMENU, MF_POPUP, MF_SEPARATOR, MF_STRING, WM_APP, WM_SETREDRAW,
};

use crate::brackets::CaretBracket;

pub const IDM_FILE_NEW: u16 = 101;
pub const IDM_FILE_OPEN: u16 = 102;
pub const IDM_FILE_SAVE: u16 = 103;
pub const IDM_FILE_SAVE_AS: u16 = 104;
pub const IDM_FILE_CLOSE: u16 = 105;
pub const IDM_FILE_EXIT: u16 = 106;

pub const IDM_EDIT_UNDO: u16 = 201;
pub const IDM_EDIT_CUT: u16 = 202;
pub const IDM_EDIT_COPY: u16 = 203;
pub const IDM_EDIT_PASTE: u16 = 204;
pub const IDM_EDIT_SELECT_ALL: u16 = 205;
pub const IDM_EDIT_REDO: u16 = 206;

pub const IDM_SEARCH_FIND: u16 = 251;
pub const IDM_SEARCH_FIND_NEXT: u16 = 252;
pub const IDM_SEARCH_REPLACE: u16 = 253;

pub const IDM_HELP_ABOUT: u16 = 301;

pub const IDC_TAB: isize = 1001;
pub const IDC_STATUS: isize = 1002;
pub const IDC_GUTTER: isize = 1003;
pub const IDC_EDIT_BASE: isize = 2000;

pub const WM_APP_CLOSE_TAB: u32 = WM_APP + 1;

/// Encodes a Rust `&str` as a null-terminated UTF-16 `Vec<u16>`.
pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Decodes a null-terminated UTF-16 slice into a `String`.
pub fn from_wide(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end])
}

/// Creates the main Win32 menu bar (File, Edit, Help).
pub unsafe fn create_main_menu() -> windows::core::Result<HMENU> {
    let menubar = CreateMenu()?;

    let file_menu = CreatePopupMenu()?;
    AppendMenuW(file_menu, MF_STRING, IDM_FILE_NEW as usize, PCWSTR(to_wide("&New\tCtrl+N").as_ptr()))?;
    AppendMenuW(file_menu, MF_STRING, IDM_FILE_OPEN as usize, PCWSTR(to_wide("&Open...\tCtrl+O").as_ptr()))?;
    AppendMenuW(file_menu, MF_STRING, IDM_FILE_SAVE as usize, PCWSTR(to_wide("&Save\tCtrl+S").as_ptr()))?;
    AppendMenuW(file_menu, MF_STRING, IDM_FILE_SAVE_AS as usize, PCWSTR(to_wide("Save &As...\tCtrl+Shift+S").as_ptr()))?;
    AppendMenuW(file_menu, MF_SEPARATOR, 0, PCWSTR::null())?;
    AppendMenuW(file_menu, MF_STRING, IDM_FILE_CLOSE as usize, PCWSTR(to_wide("&Close Tab\tCtrl+W").as_ptr()))?;
    AppendMenuW(file_menu, MF_SEPARATOR, 0, PCWSTR::null())?;
    AppendMenuW(file_menu, MF_STRING, IDM_FILE_EXIT as usize, PCWSTR(to_wide("E&xit\tAlt+F4").as_ptr()))?;
    AppendMenuW(menubar, MF_POPUP, file_menu.0 as usize, PCWSTR(to_wide("&File").as_ptr()))?;

    let edit_menu = CreatePopupMenu()?;
    AppendMenuW(edit_menu, MF_STRING, IDM_EDIT_UNDO as usize, PCWSTR(to_wide("&Undo\tCtrl+Z").as_ptr()))?;
    AppendMenuW(edit_menu, MF_STRING, IDM_EDIT_REDO as usize, PCWSTR(to_wide("&Redo\tCtrl+Y").as_ptr()))?;
    AppendMenuW(edit_menu, MF_SEPARATOR, 0, PCWSTR::null())?;
    AppendMenuW(edit_menu, MF_STRING, IDM_EDIT_CUT as usize, PCWSTR(to_wide("Cu&t\tCtrl+X").as_ptr()))?;
    AppendMenuW(edit_menu, MF_STRING, IDM_EDIT_COPY as usize, PCWSTR(to_wide("&Copy\tCtrl+C").as_ptr()))?;
    AppendMenuW(edit_menu, MF_STRING, IDM_EDIT_PASTE as usize, PCWSTR(to_wide("&Paste\tCtrl+V").as_ptr()))?;
    AppendMenuW(edit_menu, MF_SEPARATOR, 0, PCWSTR::null())?;
    AppendMenuW(edit_menu, MF_STRING, IDM_EDIT_SELECT_ALL as usize, PCWSTR(to_wide("Select &All\tCtrl+A").as_ptr()))?;
    AppendMenuW(menubar, MF_POPUP, edit_menu.0 as usize, PCWSTR(to_wide("&Edit").as_ptr()))?;

    let search_menu = CreatePopupMenu()?;
    AppendMenuW(search_menu, MF_STRING, IDM_SEARCH_FIND as usize, PCWSTR(to_wide("&Find...\tCtrl+F").as_ptr()))?;
    AppendMenuW(search_menu, MF_STRING, IDM_SEARCH_FIND_NEXT as usize, PCWSTR(to_wide("Find &Next\tF3").as_ptr()))?;
    AppendMenuW(search_menu, MF_STRING, IDM_SEARCH_REPLACE as usize, PCWSTR(to_wide("&Replace...\tCtrl+H").as_ptr()))?;
    AppendMenuW(menubar, MF_POPUP, search_menu.0 as usize, PCWSTR(to_wide("&Search").as_ptr()))?;

    let help_menu = CreatePopupMenu()?;
    AppendMenuW(help_menu, MF_STRING, IDM_HELP_ABOUT as usize, PCWSTR(to_wide("&About RustyNotepad++").as_ptr()))?;
    AppendMenuW(menubar, MF_POPUP, help_menu.0 as usize, PCWSTR(to_wide("&Help").as_ptr()))?;

    Ok(menubar)
}

/// Creates keyboard accelerators for common file operations.
pub unsafe fn create_accelerators() -> windows::core::Result<HACCEL> {
    let accels = [
        ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: b'N' as u16,
            cmd: IDM_FILE_NEW,
        },
        ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: b'O' as u16,
            cmd: IDM_FILE_OPEN,
        },
        ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: b'S' as u16,
            cmd: IDM_FILE_SAVE,
        },
        ACCEL {
            fVirt: FCONTROL | FSHIFT | FVIRTKEY,
            key: b'S' as u16,
            cmd: IDM_FILE_SAVE_AS,
        },
        ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: b'W' as u16,
            cmd: IDM_FILE_CLOSE,
        },
        ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: b'F' as u16,
            cmd: IDM_SEARCH_FIND,
        },
        ACCEL {
            fVirt: FVIRTKEY,
            key: VK_F3.0,
            cmd: IDM_SEARCH_FIND_NEXT,
        },
        ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: b'H' as u16,
            cmd: IDM_SEARCH_REPLACE,
        },
        ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: b'Z' as u16,
            cmd: IDM_EDIT_UNDO,
        },
        ACCEL {
            fVirt: FCONTROL | FVIRTKEY,
            key: b'Y' as u16,
            cmd: IDM_EDIT_REDO,
        },
    ];
    CreateAcceleratorTableW(&accels)
}

/// Creates the monospace editor font (Consolas 11pt).
pub unsafe fn create_editor_font() -> HFONT {
    let face = to_wide("Consolas");
    CreateFontW(
        -16,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        0,
        0,
        CLEARTYPE_QUALITY.0 as u32,
        (FIXED_PITCH.0 | FF_MODERN.0) as u32,
        PCWSTR(face.as_ptr()),
    )
}

/// Creates the bold monospace font for active line numbers in the gutter.
pub unsafe fn create_editor_bold_font() -> HFONT {
    let face = to_wide("Consolas");
    CreateFontW(
        -16,
        0,
        0,
        0,
        700,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        0,
        0,
        CLEARTYPE_QUALITY.0 as u32,
        (FIXED_PITCH.0 | FF_MODERN.0) as u32,
        PCWSTR(face.as_ptr()),
    )
}

/// Creates the UI font (Segoe UI 9pt) for tabs and status bar.
pub unsafe fn create_ui_font() -> HFONT {
    let face = to_wide("Segoe UI");
    CreateFontW(
        -13,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        0,
        0,
        CLEARTYPE_QUALITY.0 as u32,
        (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
        PCWSTR(face.as_ptr()),
    )
}

/// Creates the bold UI font (Segoe UI 9pt Bold) for active tabs.
pub unsafe fn create_ui_bold_font() -> HFONT {
    let face = to_wide("Segoe UI");
    CreateFontW(
        -13,
        0,
        0,
        0,
        600,
        0,
        0,
        0,
        DEFAULT_CHARSET.0 as u32,
        0,
        0,
        CLEARTYPE_QUALITY.0 as u32,
        (DEFAULT_PITCH.0 | FF_DONTCARE.0) as u32,
        PCWSTR(face.as_ptr()),
    )
}

/// Shared Win32 Open/Save file-type filter list.
fn file_dialog_filter() -> Vec<u16> {
    concat!(
        "All Files (*.*)\0*.*\0",
        "Text Files (*.txt; *.log)\0*.txt;*.log\0",
        "Markdown (*.md; *.markdown)\0*.md;*.markdown\0",
        "Rust (*.rs; *.toml)\0*.rs;*.toml\0",
        "C / C++ (*.c; *.cpp; *.cc; *.h; *.hpp)\0*.c;*.cpp;*.cc;*.h;*.hpp\0",
        "C# / Java (*.cs; *.java)\0*.cs;*.java\0",
        "Python (*.py; *.pyw)\0*.py;*.pyw\0",
        "JavaScript / TypeScript (*.js; *.jsx; *.ts; *.tsx)\0*.js;*.jsx;*.ts;*.tsx\0",
        "HTML / CSS (*.html; *.htm; *.css; *.scss; *.svg)\0*.html;*.htm;*.css;*.scss;*.svg\0",
        "JSON / YAML / XML (*.json; *.yaml; *.yml; *.xml)\0*.json;*.yaml;*.yml;*.xml\0",
        "Config / INI (*.ini; *.toml; *.conf; *.env)\0*.ini;*.toml;*.conf;*.env\0",
        "SQL / Scripts (*.sql; *.ps1; *.bat; *.cmd; *.sh)\0*.sql;*.ps1;*.bat;*.cmd;*.sh\0",
        "\0"
    )
    .encode_utf16()
    .collect()
}

/// Opens the native Windows "Open File" dialog.
pub unsafe fn show_open_dialog(owner: HWND) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    let filter = file_dialog_filter();

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        Flags: OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_HIDEREADONLY | OFN_PATHMUSTEXIST,
        ..Default::default()
    };

    if GetOpenFileNameW(&mut ofn).as_bool() {
        Some(PathBuf::from(from_wide(&file_buf)))
    } else {
        None
    }
}

/// Opens the native Windows "Save As" dialog.
pub unsafe fn show_save_dialog(owner: HWND, default_name: &str) -> Option<PathBuf> {
    let mut file_buf = vec![0u16; 1024];
    let wide_default: Vec<u16> = default_name.encode_utf16().collect();
    let copy_len = wide_default.len().min(file_buf.len() - 1);
    file_buf[..copy_len].copy_from_slice(&wide_default[..copy_len]);

    let filter = file_dialog_filter();
    let def_ext = to_wide("txt");

    let mut ofn = OPENFILENAMEW {
        lStructSize: std::mem::size_of::<OPENFILENAMEW>() as u32,
        hwndOwner: owner,
        lpstrFilter: PCWSTR(filter.as_ptr()),
        nFilterIndex: 1,
        lpstrFile: PWSTR(file_buf.as_mut_ptr()),
        nMaxFile: file_buf.len() as u32,
        lpstrDefExt: PCWSTR(def_ext.as_ptr()),
        Flags: OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST,
        ..Default::default()
    };

    if GetSaveFileNameW(&mut ofn).as_bool() {
        Some(PathBuf::from(from_wide(&file_buf)))
    } else {
        None
    }
}

/// Reads the raw UTF-16 code units from an editor HWND (without trailing null).
pub unsafe fn get_edit_wide(hwnd_edit: HWND) -> Vec<u16> {
    let len = GetWindowTextLengthW(hwnd_edit);
    if len <= 0 {
        return Vec::new();
    }
    let mut buf = vec![0u16; (len as usize) + 1];
    let copied = GetWindowTextW(hwnd_edit, &mut buf);
    buf.truncate(copied as usize);
    buf
}

/// Reads the full text content from an editor HWND.
pub unsafe fn get_edit_text(hwnd_edit: HWND) -> String {
    let wide = get_edit_wide(hwnd_edit);
    String::from_utf16_lossy(&wide)
}

/// Returns the current caret offset (RichEdit UTF-16 code unit index).
pub unsafe fn get_caret_pos(hwnd_edit: HWND) -> usize {
    let (_, end) = get_selection_range(hwnd_edit);
    end
}

/// Returns `(cpMin, cpMax)` as `(start, end)` in RichEdit UTF-16 code units.
pub unsafe fn get_selection_range(hwnd_edit: HWND) -> (usize, usize) {
    let mut range = CHARRANGE::default();
    SendMessageW(
        hwnd_edit,
        EM_EXGETSEL,
        WPARAM(0),
        LPARAM(&mut range as *mut _ as isize),
    );
    (range.cpMin.max(0) as usize, range.cpMax.max(0) as usize)
}

/// Selects `[start, end)` in the RichEdit control and scrolls the caret into view.
pub unsafe fn set_selection_range(hwnd_edit: HWND, start: usize, end: usize) {
    let range = CHARRANGE {
        cpMin: start as i32,
        cpMax: end as i32,
    };
    SendMessageW(
        hwnd_edit,
        EM_EXSETSEL,
        WPARAM(0),
        LPARAM(&range as *const _ as isize),
    );
    SendMessageW(hwnd_edit, EM_SCROLLCARET, WPARAM(0), LPARAM(0));
}

/// Replaces the current selection in the RichEdit control (undoable).
pub unsafe fn replace_selection(hwnd_edit: HWND, replacement: &str) {
    let wide = to_wide(replacement);
    SendMessageW(
        hwnd_edit,
        EM_REPLACESEL,
        WPARAM(1),
        LPARAM(wide.as_ptr() as isize),
    );
}

pub const fn rgb(r: u8, g: u8, b: u8) -> COLORREF {
    COLORREF(((b as u32) << 16) | ((g as u32) << 8) | (r as u32))
}

pub unsafe fn get_first_visible_line(hwnd_edit: HWND) -> usize {
    SendMessageW(hwnd_edit, EM_GETFIRSTVISIBLELINE, WPARAM(0), LPARAM(0))
        .0
        .max(0) as usize
}

pub unsafe fn get_line_count(hwnd_edit: HWND) -> usize {
    SendMessageW(hwnd_edit, EM_GETLINECOUNT, WPARAM(0), LPARAM(0))
        .0
        .max(1) as usize
}

/// Returns the leading spaces/tabs on the line containing `caret` (up to `caret`).
pub fn leading_whitespace_at_line(units: &[u16], caret: usize) -> String {
    let pos = caret.min(units.len());
    let mut line_start = pos;
    while line_start > 0 {
        let ch = units[line_start - 1];
        if ch == b'\r' as u16 || ch == b'\n' as u16 {
            break;
        }
        line_start -= 1;
    }

    let mut indent_end = line_start;
    while indent_end < pos {
        let ch = units[indent_end];
        if ch == b' ' as u16 || ch == b'\t' as u16 {
            indent_end += 1;
        } else {
            break;
        }
    }

    String::from_utf16_lossy(&units[line_start..indent_end])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preserves_spaces_and_tabs_on_current_line() {
        let units: Vec<u16> = "fn main() {\r    \tlet x = 1;".encode_utf16().collect();
        assert_eq!(leading_whitespace_at_line(&units, units.len()), "    \t");
    }

    #[test]
    fn empty_indent_when_line_starts_at_col_1() {
        let units: Vec<u16> = "    first\rsecond".encode_utf16().collect();
        assert_eq!(leading_whitespace_at_line(&units, units.len()), "");
    }
}

unsafe fn set_range_format(
    hwnd_edit: HWND,
    start: i32,
    end: i32,
    cf: &CHARFORMAT2W,
) {
    let range = CHARRANGE {
        cpMin: start,
        cpMax: end,
    };
    SendMessageW(
        hwnd_edit,
        EM_EXSETSEL,
        WPARAM(0),
        LPARAM(&range as *const _ as isize),
    );
    SendMessageW(
        hwnd_edit,
        EM_SETCHARFORMAT,
        WPARAM(SCF_SELECTION as usize),
        LPARAM(cf as *const _ as isize),
    );
}

/// Highlights matched brackets around the caret in blue and any unclosed/unmatched
/// brackets across the document in red.
pub unsafe fn apply_bracket_highlights(
    hwnd_edit: HWND,
    caret_bracket: &CaretBracket,
    unmatched: &[usize],
) {
    let mut saved_sel = CHARRANGE::default();
    SendMessageW(
        hwnd_edit,
        EM_EXGETSEL,
        WPARAM(0),
        LPARAM(&mut saved_sel as *mut _ as isize),
    );

    SendMessageW(hwnd_edit, WM_SETREDRAW, WPARAM(0), LPARAM(0));

    // Reset all character formatting to default colors / non-bold.
    let reset_cf = CHARFORMAT2W {
        Base: CHARFORMATW {
            cbSize: std::mem::size_of::<CHARFORMAT2W>() as u32,
            dwMask: CFM_BACKCOLOR | CFM_COLOR | CFM_BOLD,
            dwEffects: CFE_AUTOBACKCOLOR | CFE_AUTOCOLOR,
            ..Default::default()
        },
        ..Default::default()
    };
    set_range_format(hwnd_edit, 0, -1, &reset_cf);

    // Highlight all unclosed/unmatched brackets in red.
    if !unmatched.is_empty() {
        let err_cf = CHARFORMAT2W {
            Base: CHARFORMATW {
                cbSize: std::mem::size_of::<CHARFORMAT2W>() as u32,
                dwMask: CFM_BACKCOLOR | CFM_COLOR | CFM_BOLD,
                dwEffects: CFE_BOLD,
                crTextColor: rgb(180, 0, 0),
                ..Default::default()
            },
            crBackColor: rgb(255, 200, 200),
            ..Default::default()
        };
        for &pos in unmatched {
            let p = pos as i32;
            set_range_format(hwnd_edit, p, p + 1, &err_cf);
        }
    }

    // Highlight the matched pair around the caret in blue/cyan.
    if let CaretBracket::Matched { open, close } = *caret_bracket {
        let match_cf = CHARFORMAT2W {
            Base: CHARFORMATW {
                cbSize: std::mem::size_of::<CHARFORMAT2W>() as u32,
                dwMask: CFM_BACKCOLOR | CFM_COLOR | CFM_BOLD,
                dwEffects: CFE_BOLD,
                crTextColor: rgb(0, 60, 160),
                ..Default::default()
            },
            crBackColor: rgb(185, 225, 255),
            ..Default::default()
        };
        set_range_format(hwnd_edit, open as i32, open as i32 + 1, &match_cf);
        set_range_format(hwnd_edit, close as i32, close as i32 + 1, &match_cf);
    }

    // Restore user selection and re-enable redraw.
    SendMessageW(
        hwnd_edit,
        EM_EXSETSEL,
        WPARAM(0),
        LPARAM(&saved_sel as *const _ as isize),
    );
    SendMessageW(hwnd_edit, WM_SETREDRAW, WPARAM(1), LPARAM(0));
    let _ = InvalidateRect(hwnd_edit, None, false);
}

/// Replaces the full text content of an editor HWND.
pub unsafe fn set_edit_text(hwnd_edit: HWND, text: &str) {
    let wide = to_wide(text);
    let _ = SetWindowTextW(hwnd_edit, PCWSTR(wide.as_ptr()));
}

/// Returns the 1-based (line, column) of the caret in a RichEdit control.
pub unsafe fn get_cursor_line_col(hwnd_edit: HWND) -> (usize, usize) {
    let mut range = CHARRANGE::default();
    SendMessageW(
        hwnd_edit,
        EM_EXGETSEL,
        windows::Win32::Foundation::WPARAM(0),
        windows::Win32::Foundation::LPARAM(&mut range as *mut _ as isize),
    );
    let char_pos = range.cpMax.max(0) as usize;
    let line = SendMessageW(
        hwnd_edit,
        EM_LINEFROMCHAR,
        windows::Win32::Foundation::WPARAM(char_pos),
        windows::Win32::Foundation::LPARAM(0),
    )
    .0 as isize;
    let line_start = SendMessageW(
        hwnd_edit,
        EM_LINEINDEX,
        windows::Win32::Foundation::WPARAM(line as usize),
        windows::Win32::Foundation::LPARAM(0),
    )
    .0 as isize;

    let line_num = (line.max(0) as usize) + 1;
    let col_num = ((char_pos as isize - line_start).max(0) as usize) + 1;
    (line_num, col_num)
}
