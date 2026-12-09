use std::fs;
use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, GetTextMetricsW,
    InvalidateRect, SelectObject, SetBkMode, SetTextColor, DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX,
    DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HFONT, PAINTSTRUCT, TEXTMETRICW, TRANSPARENT,
};
use windows::Win32::UI::Controls::Dialogs::{
    FindTextW, ReplaceTextW, FINDMSGSTRINGW, FINDREPLACEW, FINDREPLACE_FLAGS, FR_DIALOGTERM,
    FR_DOWN, FR_FINDNEXT, FR_MATCHCASE, FR_REPLACE, FR_REPLACEALL, FR_WHOLEWORD,
};
use windows::Win32::UI::Controls::RichEdit::EM_REDO;
use windows::Win32::UI::Controls::{
    DRAWITEMSTRUCT, EM_SETSEL, EM_UNDO, ODS_SELECTED, SB_SETPARTS, SB_SETTEXTW, STATUSCLASSNAMEW,
    TCIF_TEXT, TCITEMW, TCM_ADJUSTRECT, TCM_DELETEITEM, TCM_GETCURSEL, TCM_INSERTITEMW,
    TCM_SETCURSEL, TCM_SETITEMSIZE, TCM_SETITEMW, TCS_FIXEDWIDTH, TCS_FOCUSNEVER,
    TCS_OWNERDRAWFIXED, WC_TABCONTROLW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetClientRect, GetWindowRect, MessageBoxW, MoveWindow,
    RegisterWindowMessageW, SendMessageW, SetForegroundWindow, SetWindowTextW,
    ShowWindow, HMENU, IDNO, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONWARNING, MB_OK,
    MB_YESNOCANCEL, SW_HIDE, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COPY, WM_CUT, WM_PASTE,
    WM_SETFONT, WM_SIZE, WS_CHILD, WS_CLIPSIBLINGS, WS_VISIBLE,
};

use crate::brackets::{find_caret_bracket, scan_unmatched_brackets, to_richedit_units};
use crate::document::Document;
use crate::search::{find_next_match, replace_all_text, selection_matches};
use crate::ui::{
    apply_bracket_highlights, create_editor_bold_font, create_editor_font, create_ui_bold_font,
    create_ui_font, from_wide, get_caret_pos, get_cursor_line_col, get_edit_text, get_edit_wide,
    get_first_visible_line, get_line_count, get_selection_range, replace_selection, rgb,
    set_edit_text, set_selection_range, show_open_dialog, show_save_dialog, to_wide, IDC_GUTTER,
    IDC_STATUS, IDC_TAB,
};

pub const GUTTER_WIDTH: i32 = 52;
pub const TAB_WIDTH: isize = 175;
pub const TAB_HEIGHT: isize = 32;
pub const TAB_CLOSE_MARGIN: i32 = 24;

pub struct AppState {
    pub hwnd_main: HWND,
    pub hinstance: HINSTANCE,
    pub hwnd_tab: HWND,
    pub hwnd_gutter: HWND,
    pub hwnd_status: HWND,
    pub font_editor: HFONT,
    pub font_editor_bold: HFONT,
    pub font_ui: HFONT,
    pub font_ui_bold: HFONT,
    pub documents: Vec<Document>,
    pub active_index: usize,
    pub untitled_counter: usize,
    pub next_edit_id: usize,
    pub suppress_change: bool,
    pub suppress_sel_change: bool,
    pub find_msg_id: u32,
    pub hwnd_find_replace: HWND,
    pub find_buf: Vec<u16>,
    pub replace_buf: Vec<u16>,
    pub fr: Box<FINDREPLACEW>,
}

impl AppState {
    pub unsafe fn new(hwnd_main: HWND, hinstance: HINSTANCE) -> windows::core::Result<Self> {
        let font_editor = create_editor_font();
        let font_editor_bold = create_editor_bold_font();
        let font_ui = create_ui_font();
        let font_ui_bold = create_ui_bold_font();

        // Create Owner-Drawn Flat Tab Control
        let hwnd_tab = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            WC_TABCONTROLW,
            PCWSTR::null(),
            WS_CHILD
                | WS_CLIPSIBLINGS
                | WS_VISIBLE
                | WINDOW_STYLE(TCS_FOCUSNEVER | TCS_OWNERDRAWFIXED | TCS_FIXEDWIDTH),
            0,
            0,
            100,
            34,
            hwnd_main,
            HMENU(IDC_TAB as *mut _),
            hinstance,
            None,
        )?;
        SendMessageW(
            hwnd_tab,
            WM_SETFONT,
            WPARAM(font_ui.0 as usize),
            LPARAM(1),
        );
        SendMessageW(
            hwnd_tab,
            TCM_SETITEMSIZE,
            WPARAM(0),
            LPARAM((TAB_HEIGHT << 16) | TAB_WIDTH),
        );

        // Create Line-Number Gutter
        let gutter_class = to_wide("RustyNotepadGutter");
        let hwnd_gutter = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(gutter_class.as_ptr()),
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            GUTTER_WIDTH,
            100,
            hwnd_main,
            HMENU(IDC_GUTTER as *mut _),
            hinstance,
            None,
        )?;

        // Create Status Bar
        let hwnd_status = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            STATUSCLASSNAMEW,
            PCWSTR::null(),
            WS_CHILD | WS_VISIBLE,
            0,
            0,
            0,
            0,
            hwnd_main,
            HMENU(IDC_STATUS as *mut _),
            hinstance,
            None,
        )?;

        let mut app = Self {
            hwnd_main,
            hinstance,
            hwnd_tab,
            hwnd_gutter,
            hwnd_status,
            font_editor,
            font_editor_bold,
            font_ui,
            font_ui_bold,
            documents: Vec::new(),
            active_index: 0,
            untitled_counter: 0,
            next_edit_id: 0,
            suppress_change: false,
            suppress_sel_change: false,
            find_msg_id: RegisterWindowMessageW(FINDMSGSTRINGW),
            hwnd_find_replace: HWND::default(),
            find_buf: vec![0u16; 256],
            replace_buf: vec![0u16; 256],
            fr: Box::new(FINDREPLACEW::default()),
        };

        // Start with one blank document.
        app.new_document()?;
        Ok(app)
    }

    pub unsafe fn new_document(&mut self) -> windows::core::Result<()> {
        self.untitled_counter += 1;
        let title = format!("new {}", self.untitled_counter);
        self.add_document(title, None, "")
    }

    unsafe fn add_document(
        &mut self,
        title: String,
        path: Option<PathBuf>,
        content: &str,
    ) -> windows::core::Result<()> {
        let id_offset = self.next_edit_id;
        self.next_edit_id += 1;

        let doc = Document::new(
            self.hwnd_main,
            self.hinstance,
            self.font_editor,
            title,
            path,
            id_offset,
        )?;

        self.suppress_change = true;
        set_edit_text(doc.hwnd_edit, content);
        self.suppress_change = false;

        let index = self.documents.len();
        let mut label_wide = to_wide(&doc.tab_label());
        let item = TCITEMW {
            mask: TCIF_TEXT,
            pszText: PWSTR(label_wide.as_mut_ptr()),
            ..Default::default()
        };
        SendMessageW(
            self.hwnd_tab,
            TCM_INSERTITEMW,
            WPARAM(index),
            LPARAM(&item as *const _ as isize),
        );

        self.documents.push(doc);
        self.switch_to_tab(index);
        self.layout_children();
        Ok(())
    }

    pub unsafe fn switch_to_tab(&mut self, index: usize) {
        if index >= self.documents.len() {
            return;
        }
        for (i, doc) in self.documents.iter().enumerate() {
            let _ = ShowWindow(doc.hwnd_edit, if i == index { SW_SHOW } else { SW_HIDE });
        }
        self.active_index = index;
        SendMessageW(self.hwnd_tab, TCM_SETCURSEL, WPARAM(index), LPARAM(0));
        let _ = SetFocus(self.documents[index].hwnd_edit);
        self.layout_children();
        self.update_window_title();
        self.update_brackets_and_status();
    }

    pub unsafe fn on_tab_sel_change(&mut self) {
        let sel = SendMessageW(self.hwnd_tab, TCM_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        if sel >= 0 {
            self.switch_to_tab(sel as usize);
        }
    }

    pub unsafe fn open_file_dialog(&mut self) {
        if let Some(path) = show_open_dialog(self.hwnd_main) {
            self.open_path(path);
        }
    }

    pub unsafe fn open_path(&mut self, path: PathBuf) {
        // If already open, switch to that tab.
        if let Some(existing) = self
            .documents
            .iter()
            .position(|d| d.path.as_ref() == Some(&path))
        {
            self.switch_to_tab(existing);
            return;
        }

        match fs::read_to_string(&path) {
            Ok(content) => {
                let title = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "untitled".to_string());

                // Reuse the single initial untitled empty tab if untouched.
                if self.documents.len() == 1
                    && self.documents[0].path.is_none()
                    && !self.documents[0].dirty
                    && get_edit_text(self.documents[0].hwnd_edit).is_empty()
                {
                    let doc = &mut self.documents[0];
                    doc.path = Some(path);
                    doc.title = title;
                    doc.dirty = false;
                    self.suppress_change = true;
                    set_edit_text(doc.hwnd_edit, &content);
                    self.suppress_change = false;
                    self.update_tab_title(0);
                    self.update_window_title();
                    self.update_brackets_and_status();
                } else {
                    let _ = self.add_document(title, Some(path), &content);
                }
            }
            Err(err) => {
                let msg = to_wide(&format!("Could not open file:\n{err}"));
                let cap = to_wide("Open Error");
                MessageBoxW(
                    self.hwnd_main,
                    PCWSTR(msg.as_ptr()),
                    PCWSTR(cap.as_ptr()),
                    MB_OK | MB_ICONERROR,
                );
            }
        }
    }

    pub unsafe fn save_active(&mut self) -> bool {
        self.save_document(self.active_index)
    }

    pub unsafe fn save_active_as(&mut self) -> bool {
        self.save_document_as(self.active_index)
    }

    unsafe fn save_document(&mut self, index: usize) -> bool {
        if index >= self.documents.len() {
            return false;
        }
        if let Some(path) = self.documents[index].path.clone() {
            self.write_document_to_path(index, path)
        } else {
            self.save_document_as(index)
        }
    }

    unsafe fn save_document_as(&mut self, index: usize) -> bool {
        if index >= self.documents.len() {
            return false;
        }
        let default_name = self.documents[index].title.clone();
        if let Some(path) = show_save_dialog(self.hwnd_main, &default_name) {
            self.write_document_to_path(index, path)
        } else {
            false
        }
    }

    unsafe fn write_document_to_path(&mut self, index: usize, path: PathBuf) -> bool {
        let text = get_edit_text(self.documents[index].hwnd_edit);
        match fs::write(&path, text.as_bytes()) {
            Ok(()) => {
                let title = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "untitled".to_string());
                let doc = &mut self.documents[index];
                doc.path = Some(path);
                doc.title = title;
                doc.dirty = false;
                self.update_tab_title(index);
                self.update_window_title();
                self.update_brackets_and_status();
                true
            }
            Err(err) => {
                let msg = to_wide(&format!("Could not save file:\n{err}"));
                let cap = to_wide("Save Error");
                MessageBoxW(
                    self.hwnd_main,
                    PCWSTR(msg.as_ptr()),
                    PCWSTR(cap.as_ptr()),
                    MB_OK | MB_ICONERROR,
                );
                false
            }
        }
    }

    /// Prompts to save if `index` is dirty. Returns `true` if safe to proceed (saved or discarded),
    /// or `false` if the user cancelled.
    pub unsafe fn prompt_save_if_dirty(&mut self, index: usize) -> bool {
        if index >= self.documents.len() || !self.documents[index].dirty {
            return true;
        }
        let title = self.documents[index].title.clone();
        let msg = to_wide(&format!("Save changes to \"{title}\"?"));
        let cap = to_wide("RustyNotepad++");
        let res = MessageBoxW(
            self.hwnd_main,
            PCWSTR(msg.as_ptr()),
            PCWSTR(cap.as_ptr()),
            MB_YESNOCANCEL | MB_ICONWARNING,
        );
        if res == IDYES {
            self.save_document(index)
        } else {
            res == IDNO
        }
    }

    pub unsafe fn close_active_tab(&mut self) {
        self.close_tab(self.active_index);
    }

    pub unsafe fn close_tab(&mut self, index: usize) {
        if index >= self.documents.len() {
            return;
        }
        if self.documents.len() == 1 {
            let doc = &self.documents[0];
            if doc.path.is_none() && !doc.dirty && get_edit_text(doc.hwnd_edit).is_empty() {
                return;
            }
        }
        if !self.prompt_save_if_dirty(index) {
            return;
        }

        let doc = self.documents.remove(index);
        doc.destroy();
        SendMessageW(self.hwnd_tab, TCM_DELETEITEM, WPARAM(index), LPARAM(0));

        if self.documents.is_empty() {
            self.untitled_counter = 0;
            let _ = self.new_document();
        } else {
            let next = index.min(self.documents.len() - 1);
            self.switch_to_tab(next);
        }
    }

    pub unsafe fn can_close_all(&mut self) -> bool {
        for i in 0..self.documents.len() {
            if self.documents[i].dirty {
                self.switch_to_tab(i);
                if !self.prompt_save_if_dirty(i) {
                    return false;
                }
            }
        }
        true
    }

    pub unsafe fn on_text_changed(&mut self) {
        if self.suppress_change {
            return;
        }
        if let Some(doc) = self.documents.get_mut(self.active_index) {
            if !doc.dirty {
                doc.dirty = true;
                self.update_tab_title(self.active_index);
                self.update_window_title();
            }
        }
        self.update_brackets_and_status();
    }

    pub unsafe fn on_sel_changed(&mut self) {
        if self.suppress_sel_change {
            return;
        }
        self.update_brackets_and_status();
    }

    pub unsafe fn update_brackets_and_status(&mut self) {
        let Some(doc) = self.documents.get(self.active_index) else {
            return;
        };
        let hwnd_edit = doc.hwnd_edit;
        let encoding = doc.encoding;

        let wide = get_edit_wide(hwnd_edit);
        let units = to_richedit_units(&wide);
        let caret = get_caret_pos(hwnd_edit);
        let caret_bracket = find_caret_bracket(&units, caret);
        let scan = scan_unmatched_brackets(&units);

        let prev_change = self.suppress_change;
        let prev_sel = self.suppress_sel_change;
        self.suppress_change = true;
        self.suppress_sel_change = true;
        apply_bracket_highlights(hwnd_edit, &caret_bracket, &scan.unmatched_positions);
        self.suppress_change = prev_change;
        self.suppress_sel_change = prev_sel;

        let (line, col) = get_cursor_line_col(hwnd_edit);
        let char_count = String::from_utf16_lossy(&units).chars().count();

        let bracket_status = if scan.unmatched_positions.is_empty() {
            " Brackets: OK".to_string()
        } else {
            let count = scan.unmatched_positions.len();
            let ln = scan.first_unmatched_line.unwrap_or(1);
            format!(" Unclosed: {count} (Ln {ln})")
        };

        let part0 = to_wide(&format!(" Ln {line}, Col {col}"));
        let part1 = to_wide(&format!(" Length: {char_count}"));
        let part2 = to_wide(&bracket_status);
        let part3 = to_wide(&format!(" {encoding}"));

        SendMessageW(
            self.hwnd_status,
            SB_SETTEXTW,
            WPARAM(0),
            LPARAM(part0.as_ptr() as isize),
        );
        SendMessageW(
            self.hwnd_status,
            SB_SETTEXTW,
            WPARAM(1),
            LPARAM(part1.as_ptr() as isize),
        );
        SendMessageW(
            self.hwnd_status,
            SB_SETTEXTW,
            WPARAM(2),
            LPARAM(part2.as_ptr() as isize),
        );
        SendMessageW(
            self.hwnd_status,
            SB_SETTEXTW,
            WPARAM(3),
            LPARAM(part3.as_ptr() as isize),
        );
        self.invalidate_gutter();
    }

    pub unsafe fn invalidate_gutter(&self) {
        let _ = InvalidateRect(self.hwnd_gutter, None, false);
    }

    pub unsafe fn draw_tab_item(&self, dis: &DRAWITEMSTRUCT) {
        let index = dis.itemID as usize;
        let Some(doc) = self.documents.get(index) else {
            return;
        };
        let hdc = dis.hDC;
        let rc = dis.rcItem;
        let selected = (dis.itemState.0 & ODS_SELECTED.0) != 0;

        let bg_color = if selected {
            rgb(255, 255, 255)
        } else {
            rgb(242, 242, 242)
        };
        let bg_brush = CreateSolidBrush(bg_color);
        FillRect(hdc, &rc, bg_brush);
        let _ = DeleteObject(bg_brush);

        if selected {
            let accent_rc = RECT {
                left: rc.left,
                top: rc.top,
                right: rc.right,
                bottom: (rc.top + 3).min(rc.bottom),
            };
            let accent_brush = CreateSolidBrush(rgb(0, 120, 212));
            FillRect(hdc, &accent_rc, accent_brush);
            let _ = DeleteObject(accent_brush);
        } else {
            let border_brush = CreateSolidBrush(rgb(220, 220, 220));
            let bottom_rc = RECT {
                left: rc.left,
                top: (rc.bottom - 1).max(rc.top),
                right: rc.right,
                bottom: rc.bottom,
            };
            FillRect(hdc, &bottom_rc, border_brush);
            let _ = DeleteObject(border_brush);
        }

        // Subtle right divider between tabs
        let div_brush = CreateSolidBrush(rgb(220, 220, 220));
        let div_rc = RECT {
            left: (rc.right - 1).max(rc.left),
            top: rc.top + 4,
            right: rc.right,
            bottom: (rc.bottom - 4).max(rc.top + 4),
        };
        FillRect(hdc, &div_rc, div_brush);
        let _ = DeleteObject(div_brush);

        let _ = SetBkMode(hdc, TRANSPARENT);
        let font = if selected { self.font_ui_bold } else { self.font_ui };
        let old_font = SelectObject(hdc, font);

        let _ = SetTextColor(
            hdc,
            if selected {
                rgb(30, 30, 30)
            } else {
                rgb(90, 90, 90)
            },
        );

        let mut text_rc = RECT {
            left: rc.left + 12,
            top: rc.top + 2,
            right: (rc.right - TAB_CLOSE_MARGIN).max(rc.left + 12),
            bottom: rc.bottom,
        };
        let mut label = to_wide(&doc.tab_label());
        let len = label.len().saturating_sub(1);
        DrawTextW(
            hdc,
            &mut label[..len],
            &mut text_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );

        // Draw '×' close button on the right of the tab
        let _ = SelectObject(hdc, self.font_ui);
        let _ = SetTextColor(hdc, rgb(120, 120, 120));
        let mut close_rc = RECT {
            left: (rc.right - TAB_CLOSE_MARGIN).max(rc.left),
            top: rc.top + 1,
            right: rc.right - 4,
            bottom: rc.bottom,
        };
        let mut close_txt = to_wide("×");
        DrawTextW(
            hdc,
            &mut close_txt[..1],
            &mut close_rc,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
        );

        let _ = SelectObject(hdc, old_font);
    }

    pub unsafe fn paint_gutter(&self, hwnd_gutter: HWND) {
        let mut ps = PAINTSTRUCT::default();
        let hdc = BeginPaint(hwnd_gutter, &mut ps);

        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd_gutter, &mut rc);

        let bg_brush = CreateSolidBrush(rgb(247, 247, 247));
        FillRect(hdc, &rc, bg_brush);
        let _ = DeleteObject(bg_brush);

        let border_brush = CreateSolidBrush(rgb(226, 226, 226));
        let border_rc = RECT {
            left: (rc.right - 1).max(0),
            top: rc.top,
            right: rc.right,
            bottom: rc.bottom,
        };
        FillRect(hdc, &border_rc, border_brush);
        let _ = DeleteObject(border_brush);

        if let Some(doc) = self.documents.get(self.active_index) {
            let hwnd_edit = doc.hwnd_edit;
            let first_line = get_first_visible_line(hwnd_edit);
            let total_lines = get_line_count(hwnd_edit);
            let (active_line, _) = get_cursor_line_col(hwnd_edit);

            let _ = SetBkMode(hdc, TRANSPARENT);
            let old_font = SelectObject(hdc, self.font_editor);

            let mut tm = TEXTMETRICW::default();
            let _ = GetTextMetricsW(hdc, &mut tm);
            let line_h = tm.tmHeight.max(1);

            let mut y = 2i32;
            let mut line_idx = first_line;
            while y < rc.bottom && line_idx < total_lines {
                let line_num = line_idx + 1;
                let is_active = line_num == active_line;

                let _ = SelectObject(
                    hdc,
                    if is_active {
                        self.font_editor_bold
                    } else {
                        self.font_editor
                    },
                );
                let _ = SetTextColor(
                    hdc,
                    if is_active {
                        rgb(0, 120, 212)
                    } else {
                        rgb(140, 140, 140)
                    },
                );

                let mut num_rc = RECT {
                    left: 4,
                    top: y,
                    right: (rc.right - 10).max(4),
                    bottom: y + line_h,
                };
                let mut num_wide = to_wide(&line_num.to_string());
                let len = num_wide.len().saturating_sub(1);
                DrawTextW(
                    hdc,
                    &mut num_wide[..len],
                    &mut num_rc,
                    DT_RIGHT | DT_SINGLELINE | DT_NOPREFIX,
                );

                y += line_h;
                line_idx += 1;
            }

            let _ = SelectObject(hdc, old_font);
        }

        let _ = EndPaint(hwnd_gutter, &ps);
    }

    pub unsafe fn update_tab_title(&self, index: usize) {
        if let Some(doc) = self.documents.get(index) {
            let mut label = to_wide(&doc.tab_label());
            let item = TCITEMW {
                mask: TCIF_TEXT,
                pszText: PWSTR(label.as_mut_ptr()),
                ..Default::default()
            };
            SendMessageW(
                self.hwnd_tab,
                TCM_SETITEMW,
                WPARAM(index),
                LPARAM(&item as *const _ as isize),
            );
        }
    }

    pub unsafe fn update_window_title(&self) {
        if let Some(doc) = self.documents.get(self.active_index) {
            let prefix = if doc.dirty { "*" } else { "" };
            let name = doc
                .path
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_else(|| doc.title.clone());
            let title = to_wide(&format!("{prefix}{name} - RustyNotepad++"));
            let _ = SetWindowTextW(self.hwnd_main, PCWSTR(title.as_ptr()));
        }
    }

    pub unsafe fn layout_children(&self) {
        let mut rc = RECT::default();
        let _ = GetClientRect(self.hwnd_main, &mut rc);
        let width = rc.right - rc.left;
        let height = rc.bottom - rc.top;

        // Resize status bar first.
        SendMessageW(self.hwnd_status, WM_SIZE, WPARAM(0), LPARAM(0));
        let mut sb_rc = RECT::default();
        let _ = GetWindowRect(self.hwnd_status, &mut sb_rc);
        let sb_height = sb_rc.bottom - sb_rc.top;

        let parts = [width - 420, width - 280, width - 90, -1];
        SendMessageW(
            self.hwnd_status,
            SB_SETPARTS,
            WPARAM(parts.len()),
            LPARAM(parts.as_ptr() as isize),
        );

        let body_height = (height - sb_height).max(0);

        // Resize tab control to cover the client area above the status bar.
        let _ = MoveWindow(self.hwnd_tab, 0, 0, width, body_height, true);

        // Compute display area inside the tab control.
        let mut display_rc = RECT {
            left: 0,
            top: 0,
            right: width,
            bottom: body_height,
        };
        SendMessageW(
            self.hwnd_tab,
            TCM_ADJUSTRECT,
            WPARAM(0),
            LPARAM(&mut display_rc as *mut _ as isize),
        );

        let edit_x = display_rc.left.max(0);
        let edit_y = display_rc.top.max(0);
        let edit_w = (display_rc.right - edit_x).max(0);
        let edit_h = (display_rc.bottom - edit_y).max(0);

        let gutter_w = GUTTER_WIDTH.min(edit_w);
        let _ = MoveWindow(self.hwnd_gutter, edit_x, edit_y, gutter_w, edit_h, true);
        let _ = InvalidateRect(self.hwnd_gutter, None, false);

        if let Some(doc) = self.documents.get(self.active_index) {
            let _ = MoveWindow(
                doc.hwnd_edit,
                edit_x + gutter_w,
                edit_y,
                (edit_w - gutter_w).max(0),
                edit_h,
                true,
            );
        }
    }

    pub unsafe fn send_edit_command(&self, msg: u32, wparam: WPARAM, lparam: LPARAM) {
        if let Some(doc) = self.documents.get(self.active_index) {
            SendMessageW(doc.hwnd_edit, msg, wparam, lparam);
        }
    }

    pub unsafe fn undo(&self) {
        self.send_edit_command(EM_UNDO, WPARAM(0), LPARAM(0));
    }

    pub unsafe fn redo(&self) {
        self.send_edit_command(EM_REDO, WPARAM(0), LPARAM(0));
    }

    pub unsafe fn cut(&self) {
        self.send_edit_command(WM_CUT, WPARAM(0), LPARAM(0));
    }

    pub unsafe fn copy(&self) {
        self.send_edit_command(WM_COPY, WPARAM(0), LPARAM(0));
    }

    pub unsafe fn paste(&self) {
        self.send_edit_command(WM_PASTE, WPARAM(0), LPARAM(0));
    }

    pub unsafe fn select_all(&self) {
        self.send_edit_command(EM_SETSEL, WPARAM(0), LPARAM(-1isize as usize as isize));
    }

    pub unsafe fn show_about(&self) {
        let msg = to_wide("RustyNotepad++ v0.1.0\n\nA native Win32 multi-tab text editor built in Rust with windows-rs.");
        let cap = to_wide("About RustyNotepad++");
        MessageBoxW(
            self.hwnd_main,
            PCWSTR(msg.as_ptr()),
            PCWSTR(cap.as_ptr()),
            MB_OK | MB_ICONINFORMATION,
        );
    }

    unsafe fn prepare_find_replace_struct(&mut self) {
        // Pre-fill find box with current single-line selection if any.
        if let Some(doc) = self.documents.get(self.active_index) {
            let (s, e) = get_selection_range(doc.hwnd_edit);
            if e > s && e - s < 128 {
                let units = to_richedit_units(&get_edit_wide(doc.hwnd_edit));
                if e <= units.len() && !units[s..e].contains(&(b'\r' as u16)) {
                    let sel_str = String::from_utf16_lossy(&units[s..e]);
                    let wide = sel_str.encode_utf16().collect::<Vec<u16>>();
                    self.find_buf.fill(0);
                    let n = wide.len().min(self.find_buf.len() - 1);
                    self.find_buf[..n].copy_from_slice(&wide[..n]);
                }
            }
        }

        if self.fr.Flags.0 == 0 {
            self.fr.Flags = FR_DOWN;
        } else {
            self.fr.Flags &= !(FR_FINDNEXT | FR_REPLACE | FR_REPLACEALL | FR_DIALOGTERM);
        }

        self.fr.lStructSize = std::mem::size_of::<FINDREPLACEW>() as u32;
        self.fr.hwndOwner = self.hwnd_main;
        self.fr.lpstrFindWhat = PWSTR(self.find_buf.as_mut_ptr());
        self.fr.wFindWhatLen = self.find_buf.len() as u16;
        self.fr.lpstrReplaceWith = PWSTR(self.replace_buf.as_mut_ptr());
        self.fr.wReplaceWithLen = self.replace_buf.len() as u16;
    }

    pub unsafe fn open_find_dialog(&mut self) {
        if !self.hwnd_find_replace.0.is_null() {
            let _ = DestroyWindow(self.hwnd_find_replace);
            self.hwnd_find_replace = HWND::default();
        }
        self.prepare_find_replace_struct();
        let hwnd = FindTextW(self.fr.as_mut());
        if !hwnd.0.is_null() {
            self.hwnd_find_replace = hwnd;
            let _ = SetForegroundWindow(hwnd);
        }
    }

    pub unsafe fn open_replace_dialog(&mut self) {
        if !self.hwnd_find_replace.0.is_null() {
            let _ = DestroyWindow(self.hwnd_find_replace);
            self.hwnd_find_replace = HWND::default();
        }
        self.prepare_find_replace_struct();
        let hwnd = ReplaceTextW(self.fr.as_mut());
        if !hwnd.0.is_null() {
            self.hwnd_find_replace = hwnd;
            let _ = SetForegroundWindow(hwnd);
        }
    }

    pub unsafe fn find_next_shortcut(&mut self) {
        if from_wide(&self.find_buf).is_empty() {
            self.open_find_dialog();
            return;
        }
        let down = self.fr.Flags.contains(FR_DOWN);
        let match_case = self.fr.Flags.contains(FR_MATCHCASE);
        let whole_word = self.fr.Flags.contains(FR_WHOLEWORD);
        self.find_next_with_options(down, match_case, whole_word);
    }

    unsafe fn find_next_with_options(&mut self, down: bool, match_case: bool, whole_word: bool) {
        let query_str = from_wide(&self.find_buf);
        if query_str.is_empty() {
            return;
        }
        let query_units: Vec<u16> = query_str.encode_utf16().collect();
        let Some(doc) = self.documents.get(self.active_index) else {
            return;
        };
        let hwnd_edit = doc.hwnd_edit;
        let units = to_richedit_units(&get_edit_wide(hwnd_edit));
        let (sel_start, sel_end) = get_selection_range(hwnd_edit);
        let start = if down { sel_end } else { sel_start };

        if let Some((m_start, m_end)) =
            find_next_match(&units, &query_units, start, down, match_case, whole_word)
        {
            set_selection_range(hwnd_edit, m_start, m_end);
            let _ = SetFocus(hwnd_edit);
        } else {
            let msg = to_wide(&format!("Cannot find \"{query_str}\""));
            let cap = to_wide("Find");
            let owner = if !self.hwnd_find_replace.0.is_null() {
                self.hwnd_find_replace
            } else {
                self.hwnd_main
            };
            MessageBoxW(owner, PCWSTR(msg.as_ptr()), PCWSTR(cap.as_ptr()), MB_OK | MB_ICONINFORMATION);
        }
    }

    pub unsafe fn handle_find_replace_msg(&mut self, lparam: LPARAM) {
        let fr = &*(lparam.0 as *const FINDREPLACEW);
        let flags: FINDREPLACE_FLAGS = fr.Flags;
        self.fr.Flags = flags;

        if flags.contains(FR_DIALOGTERM) {
            self.hwnd_find_replace = HWND::default();
            return;
        }

        let down = flags.contains(FR_DOWN);
        let match_case = flags.contains(FR_MATCHCASE);
        let whole_word = flags.contains(FR_WHOLEWORD);

        if flags.contains(FR_FINDNEXT) {
            self.find_next_with_options(down, match_case, whole_word);
        } else if flags.contains(FR_REPLACE) {
            let query_str = from_wide(&self.find_buf);
            let replace_str = from_wide(&self.replace_buf);
            if query_str.is_empty() {
                return;
            }
            let query_units: Vec<u16> = query_str.encode_utf16().collect();
            if let Some(doc) = self.documents.get(self.active_index) {
                let hwnd_edit = doc.hwnd_edit;
                let units = to_richedit_units(&get_edit_wide(hwnd_edit));
                let (s, e) = get_selection_range(hwnd_edit);
                if selection_matches(&units, s, e, &query_units, match_case, whole_word) {
                    replace_selection(hwnd_edit, &replace_str);
                }
            }
            self.find_next_with_options(true, match_case, whole_word);
        } else if flags.contains(FR_REPLACEALL) {
            let query_str = from_wide(&self.find_buf);
            let replace_str = from_wide(&self.replace_buf);
            if query_str.is_empty() {
                return;
            }
            if let Some(doc) = self.documents.get_mut(self.active_index) {
                let hwnd_edit = doc.hwnd_edit;
                let text = get_edit_text(hwnd_edit);
                let (new_text, count) =
                    replace_all_text(&text, &query_str, &replace_str, match_case, whole_word);
                if count > 0 {
                    self.suppress_change = true;
                    set_edit_text(hwnd_edit, &new_text);
                    self.suppress_change = false;
                    if !doc.dirty {
                        doc.dirty = true;
                        self.update_tab_title(self.active_index);
                        self.update_window_title();
                    }
                    self.update_brackets_and_status();
                }
                let msg = to_wide(&format!("Replaced {count} occurrence(s)."));
                let cap = to_wide("Replace All");
                let owner = if !self.hwnd_find_replace.0.is_null() {
                    self.hwnd_find_replace
                } else {
                    self.hwnd_main
                };
                MessageBoxW(
                    owner,
                    PCWSTR(msg.as_ptr()),
                    PCWSTR(cap.as_ptr()),
                    MB_OK | MB_ICONINFORMATION,
                );
            }
        }
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.font_editor);
            let _ = DeleteObject(self.font_editor_bold);
            let _ = DeleteObject(self.font_ui);
            let _ = DeleteObject(self.font_ui_bold);
        }
    }
}
