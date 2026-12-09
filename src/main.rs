#![windows_subsystem = "windows"]

mod app;
mod brackets;
mod document;
mod search;
mod ui;

use std::path::PathBuf;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, HBRUSH};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::UI::Controls::RichEdit::EN_SELCHANGE;
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_BAR_CLASSES, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX, NMHDR,
    TCN_SELCHANGE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW,
    GetWindowLongPtrW, IsDialogMessageW, LoadCursorW, PostQuitMessage, RegisterClassExW,
    SetWindowLongPtrW, ShowWindow, TranslateAcceleratorW, TranslateMessage, CW_USEDEFAULT,
    EN_CHANGE, GWLP_USERDATA, IDC_ARROW, MSG, SW_SHOW, WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_DESTROY, WM_NCDESTROY, WM_NOTIFY, WM_SETFOCUS, WM_SIZE, WNDCLASSEXW,
    WS_OVERLAPPEDWINDOW,
};

use app::AppState;
use ui::{
    create_accelerators, create_main_menu, to_wide, IDC_TAB, IDM_EDIT_COPY, IDM_EDIT_CUT,
    IDM_EDIT_PASTE, IDM_EDIT_SELECT_ALL, IDM_EDIT_UNDO, IDM_FILE_CLOSE, IDM_FILE_EXIT,
    IDM_FILE_NEW, IDM_FILE_OPEN, IDM_FILE_SAVE, IDM_FILE_SAVE_AS, IDM_HELP_ABOUT,
    IDM_SEARCH_FIND, IDM_SEARCH_FIND_NEXT, IDM_SEARCH_REPLACE,
};

fn main() -> windows::core::Result<()> {
    unsafe {
        // Initialize Common Controls (Tab control + Status bar).
        let icc = INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_TAB_CLASSES | ICC_BAR_CLASSES,
        };
        let _ = InitCommonControlsEx(&icc);

        // Load Msftedit.dll for RICHEDIT50W.
        let msftedit = to_wide("Msftedit.dll");
        let _ = LoadLibraryW(PCWSTR(msftedit.as_ptr()));

        let hinstance: HINSTANCE = GetModuleHandleW(None)?.into();
        let class_name = to_wide("RustyNotepadMainWindow");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hbrBackground: HBRUSH((COLOR_WINDOW.0 + 1) as *mut _),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let menu = create_main_menu()?;
        let accel = create_accelerators()?;
        let title = to_wide("RustyNotepad++");

        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            1100,
            720,
            None,
            menu,
            hinstance,
            None,
        )?;

        // Open any file paths passed on the command line.
        if let Some(app) = get_app_state(hwnd) {
            for arg in std::env::args_os().skip(1) {
                app.open_path(PathBuf::from(arg));
            }
        }

        let _ = ShowWindow(hwnd, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let handled_by_dialog = get_app_state(hwnd)
                .map(|app| {
                    !app.hwnd_find_replace.0.is_null()
                        && IsDialogMessageW(app.hwnd_find_replace, &msg).as_bool()
                })
                .unwrap_or(false);
            if handled_by_dialog {
                continue;
            }
            if TranslateAcceleratorW(hwnd, accel, &msg) == 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    Ok(())
}

unsafe fn get_app_state<'a>(hwnd: HWND) -> Option<&'a mut AppState> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
    if ptr.is_null() {
        None
    } else {
        Some(&mut *ptr)
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let hinstance: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
            match AppState::new(hwnd, hinstance) {
                Ok(app) => {
                    let boxed = Box::new(app);
                    SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(boxed) as isize);
                    LRESULT(0)
                }
                Err(_) => LRESULT(-1),
            }
        }
        WM_SIZE => {
            if let Some(app) = get_app_state(hwnd) {
                app.layout_children();
            }
            LRESULT(0)
        }
        WM_SETFOCUS => {
            if let Some(app) = get_app_state(hwnd) {
                if let Some(doc) = app.documents.get(app.active_index) {
                    let _ = SetFocus(doc.hwnd_edit);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as u16;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;

            if let Some(app) = get_app_state(hwnd) {
                if code == EN_CHANGE {
                    app.on_text_changed();
                    return LRESULT(0);
                }

                match id {
                    IDM_FILE_NEW => {
                        let _ = app.new_document();
                    }
                    IDM_FILE_OPEN => app.open_file_dialog(),
                    IDM_FILE_SAVE => {
                        app.save_active();
                    }
                    IDM_FILE_SAVE_AS => {
                        app.save_active_as();
                    }
                    IDM_FILE_CLOSE => app.close_active_tab(),
                    IDM_FILE_EXIT => {
                        let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                            hwnd,
                            WM_CLOSE,
                            WPARAM(0),
                            LPARAM(0),
                        );
                    }
                    IDM_EDIT_UNDO => app.undo(),
                    IDM_EDIT_CUT => app.cut(),
                    IDM_EDIT_COPY => app.copy(),
                    IDM_EDIT_PASTE => app.paste(),
                    IDM_EDIT_SELECT_ALL => app.select_all(),
                    IDM_SEARCH_FIND => app.open_find_dialog(),
                    IDM_SEARCH_FIND_NEXT => app.find_next_shortcut(),
                    IDM_SEARCH_REPLACE => app.open_replace_dialog(),
                    IDM_HELP_ABOUT => app.show_about(),
                    _ => return DefWindowProcW(hwnd, msg, wparam, lparam),
                }
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            if let Some(app) = get_app_state(hwnd) {
                let nmhdr = &*(lparam.0 as *const NMHDR);
                if nmhdr.idFrom == IDC_TAB as usize && nmhdr.code == TCN_SELCHANGE {
                    app.on_tab_sel_change();
                } else if nmhdr.code == EN_SELCHANGE {
                    app.on_sel_changed();
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            if let Some(app) = get_app_state(hwnd) {
                if !app.can_close_all() {
                    return LRESULT(0);
                }
            }
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppState;
            if !ptr.is_null() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                drop(Box::from_raw(ptr));
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => {
            if let Some(app) = get_app_state(hwnd) {
                if msg == app.find_msg_id && msg != 0 {
                    app.handle_find_replace_msg(lparam);
                    return LRESULT(0);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}
