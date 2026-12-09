use std::fs;
use std::path::PathBuf;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, HFONT};
use windows::Win32::UI::Controls::{
    SB_SETPARTS, SB_SETTEXTW, STATUSCLASSNAMEW, TCIF_TEXT, TCITEMW, TCM_ADJUSTRECT,
    TCM_DELETEITEM, TCM_GETCURSEL, TCM_INSERTITEMW, TCM_SETCURSEL, TCM_SETITEMW,
    WC_TABCONTROLW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, GetClientRect, GetWindowRect, MessageBoxW, MoveWindow, SendMessageW,
    SetWindowTextW, ShowWindow, EM_SETSEL, HMENU, IDCANCEL, IDNO, IDYES, MB_ICONERROR,
    MB_ICONINFORMATION, MB_ICONWARNING, MB_OK, MB_YESNOCANCEL, SW_HIDE, SW_SHOW,
    TCS_FOCUSNEVER, WINDOW_EX_STYLE, WINDOW_STYLE, WM_COPY, WM_CUT, WM_PASTE, WM_SETFONT,
    WM_SIZE, WM_UNDO, WS_CHILD, WS_CLIPSIBLINGS, WS_VISIBLE,
};

use crate::document::Document;
use crate::ui::{
    create_editor_font, create_ui_font, get_cursor_line_col, get_edit_text, set_edit_text,
    show_open_dialog, show_save_dialog, to_wide, IDC_STATUS, IDC_TAB,
};

pub struct AppState {
    pub hwnd_main: HWND,
    pub hinstance: HINSTANCE,
    pub hwnd_tab: HWND,
    pub hwnd_status: HWND,
    pub font_editor: HFONT,
    pub font_ui: HFONT,
    pub documents: Vec<Document>,
    pub active_index: usize,
    pub untitled_counter: usize,
    pub next_edit_id: usize,
    pub suppress_change: bool,
}

impl AppState {
    pub unsafe fn new(hwnd_main: HWND, hinstance: HINSTANCE) -> windows::core::Result<Self> {
        let font_editor = create_editor_font();
        let font_ui = create_ui_font();

        // Create Tab Control
        let hwnd_tab = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            WC_TABCONTROLW,
            PCWSTR::null(),
            WS_CHILD | WS_CLIPSIBLINGS | WS_VISIBLE | WINDOW_STYLE(TCS_FOCUSNEVER),
            0,
            0,
            100,
            30,
            Some(hwnd_main),
            Some(HMENU(IDC_TAB as *mut _)),
            Some(hinstance),
            None,
        )?;
        SendMessageW(
            hwnd_tab,
            WM_SETFONT,
            Some(WPARAM(font_ui.0 as usize)),
            Some(LPARAM(1)),
        );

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
            Some(hwnd_main),
            Some(HMENU(IDC_STATUS as *mut _)),
            Some(hinstance),
            None,
        )?;

        let mut app = Self {
            hwnd_main,
            hinstance,
            hwnd_tab,
            hwnd_status,
            font_editor,
            font_ui,
            documents: Vec::new(),
            active_index: 0,
            untitled_counter: 0,
            next_edit_id: 0,
            suppress_change: false,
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
            Some(WPARAM(index)),
            Some(LPARAM(&item as *const _ as isize)),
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
        SendMessageW(self.hwnd_tab, TCM_SETCURSEL, Some(WPARAM(index)), None);
        let _ = SetFocus(Some(self.documents[index].hwnd_edit));
        self.layout_children();
        self.update_window_title();
        self.update_status_bar();
    }

    pub unsafe fn on_tab_sel_change(&mut self) {
        let sel = SendMessageW(self.hwnd_tab, TCM_GETCURSEL, None, None).0;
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
                    self.update_status_bar();
                } else {
                    let _ = self.add_document(title, Some(path), &content);
                }
            }
            Err(err) => {
                let msg = to_wide(&format!("Could not open file:\n{err}"));
                let cap = to_wide("Open Error");
                MessageBoxW(
                    Some(self.hwnd_main),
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
                self.update_status_bar();
                true
            }
            Err(err) => {
                let msg = to_wide(&format!("Could not save file:\n{err}"));
                let cap = to_wide("Save Error");
                MessageBoxW(
                    Some(self.hwnd_main),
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
            Some(self.hwnd_main),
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
        if !self.prompt_save_if_dirty(index) {
            return;
        }

        let doc = self.documents.remove(index);
        doc.destroy();
        SendMessageW(self.hwnd_tab, TCM_DELETEITEM, Some(WPARAM(index)), None);

        if self.documents.is_empty() {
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
            self.update_status_bar();
        }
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
                Some(WPARAM(index)),
                Some(LPARAM(&item as *const _ as isize)),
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

    pub unsafe fn update_status_bar(&self) {
        if let Some(doc) = self.documents.get(self.active_index) {
            let (line, col) = get_cursor_line_col(doc.hwnd_edit);
            let char_count = get_edit_text(doc.hwnd_edit).chars().count();

            let part0 = to_wide(&format!(" Ln {line}, Col {col}"));
            let part1 = to_wide(&format!(" Length: {char_count}"));
            let part2 = to_wide(&format!(" {}", doc.encoding));

            SendMessageW(
                self.hwnd_status,
                SB_SETTEXTW,
                Some(WPARAM(0)),
                Some(LPARAM(part0.as_ptr() as isize)),
            );
            SendMessageW(
                self.hwnd_status,
                SB_SETTEXTW,
                Some(WPARAM(1)),
                Some(LPARAM(part1.as_ptr() as isize)),
            );
            SendMessageW(
                self.hwnd_status,
                SB_SETTEXTW,
                Some(WPARAM(2)),
                Some(LPARAM(part2.as_ptr() as isize)),
            );
        }
    }

    pub unsafe fn layout_children(&self) {
        let mut rc = RECT::default();
        let _ = GetClientRect(self.hwnd_main, &mut rc);
        let width = rc.right - rc.left;
        let height = rc.bottom - rc.top;

        // Resize status bar first.
        SendMessageW(self.hwnd_status, WM_SIZE, None, None);
        let mut sb_rc = RECT::default();
        let _ = GetWindowRect(self.hwnd_status, &mut sb_rc);
        let sb_height = sb_rc.bottom - sb_rc.top;

        let parts = [width - 240, width - 100, -1];
        SendMessageW(
            self.hwnd_status,
            SB_SETPARTS,
            Some(WPARAM(parts.len())),
            Some(LPARAM(parts.as_ptr() as isize)),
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
            Some(WPARAM(0)),
            Some(LPARAM(&mut display_rc as *mut _ as isize)),
        );

        let edit_x = display_rc.left.max(0);
        let edit_y = display_rc.top.max(0);
        let edit_w = (display_rc.right - edit_x).max(0);
        let edit_h = (display_rc.bottom - edit_y).max(0);

        if let Some(doc) = self.documents.get(self.active_index) {
            let _ = MoveWindow(doc.hwnd_edit, edit_x, edit_y, edit_w, edit_h, true);
        }
    }

    pub unsafe fn send_edit_command(&self, msg: u32, wparam: WPARAM, lparam: LPARAM) {
        if let Some(doc) = self.documents.get(self.active_index) {
            SendMessageW(doc.hwnd_edit, msg, Some(wparam), Some(lparam));
        }
    }

    pub unsafe fn undo(&self) {
        self.send_edit_command(WM_UNDO, WPARAM(0), LPARAM(0));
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
            Some(self.hwnd_main),
            PCWSTR(msg.as_ptr()),
            PCWSTR(cap.as_ptr()),
            MB_OK | MB_ICONINFORMATION,
        );
    }
}

impl Drop for AppState {
    fn drop(&mut self) {
        unsafe {
            let _ = DeleteObject(self.font_editor.into());
            let _ = DeleteObject(self.font_ui.into());
        }
    }
}
