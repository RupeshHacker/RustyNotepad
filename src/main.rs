#![windows_subsystem = "windows"]

mod app;
mod brackets;
mod document;
mod search;
mod ui;

use std::path::PathBuf;
use std::sync::atomic::{AtomicIsize, Ordering};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, COLOR_WINDOW, HBRUSH, HDC,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, LoadLibraryW};
use windows::Win32::UI::Controls::RichEdit::EN_SELCHANGE;
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, DRAWITEMSTRUCT, ICC_BAR_CLASSES, ICC_TAB_CLASSES, INITCOMMONCONTROLSEX,
    NMHDR, ODT_TAB, TCHITTESTINFO, TCM_GETITEMRECT, TCM_HITTEST, TCN_SELCHANGE,
};
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    GetClientRect, GetMessageW, GetParent, GetWindowLongPtrW, IsDialogMessageW, LoadCursorW,
    PostMessageW, PostQuitMessage, RegisterClassExW, SetWindowLongPtrW, ShowWindow,
    TranslateAcceleratorW, TranslateMessage, CW_USEDEFAULT, EN_CHANGE, EN_VSCROLL, GWLP_USERDATA,
    GWLP_WNDPROC, IDC_ARROW, MSG, SW_SHOW, WINDOW_EX_STYLE, WM_CLOSE, WM_COMMAND, WM_CREATE,
    WM_DESTROY, WM_DRAWITEM, WM_ERASEBKGND, WM_LBUTTONDOWN, WM_MBUTTONUP, WM_NCDESTROY,
    WM_NOTIFY, WM_PAINT, WM_SETFOCUS, WM_SIZE, WNDCLASSEXW, WNDPROC, WS_OVERLAPPEDWINDOW,
};

use app::{AppState, TAB_CLOSE_MARGIN};
use ui::{
    create_accelerators, create_main_menu, rgb, to_wide, IDC_TAB, IDM_EDIT_COPY, IDM_EDIT_CUT,
    IDM_EDIT_PASTE, IDM_EDIT_REDO, IDM_EDIT_SELECT_ALL, IDM_EDIT_UNDO, IDM_FILE_CLOSE, IDM_FILE_EXIT,
    IDM_FILE_NEW, IDM_FILE_OPEN, IDM_FILE_SAVE, IDM_FILE_SAVE_AS, IDM_HELP_ABOUT,
    IDM_SEARCH_FIND, IDM_SEARCH_FIND_NEXT, IDM_SEARCH_REPLACE, WM_APP_CLOSE_TAB,
};

static ORIG_TAB_PROC: AtomicIsize = AtomicIsize::new(0);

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
        let gutter_class = to_wide("RustyNotepadGutter");
        let gutter_wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(gutter_wnd_proc),
            hInstance: hinstance,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: PCWSTR(gutter_class.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&gutter_wc);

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

        // Open any file paths passed on the command line, and subclass the tab control.
        if let Some(app) = get_app_state(hwnd) {
            let orig = SetWindowLongPtrW(
                app.hwnd_tab,
                GWLP_WNDPROC,
                tab_wnd_proc as *const () as isize,
            );
            ORIG_TAB_PROC.store(orig, Ordering::Relaxed);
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
                if code == EN_VSCROLL {
                    app.invalidate_gutter();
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
                    IDM_EDIT_REDO => app.redo(),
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
        WM_DRAWITEM => {
            let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
            if dis.CtlType == ODT_TAB && dis.CtlID == IDC_TAB as u32 {
                if let Some(app) = get_app_state(hwnd) {
                    app.draw_tab_item(dis);
                    return LRESULT(1);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_APP_CLOSE_TAB => {
            if let Some(app) = get_app_state(hwnd) {
                app.close_tab(wparam.0);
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

unsafe extern "system" fn gutter_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_PAINT {
        if let Ok(parent) = GetParent(hwnd) {
            if let Some(app) = get_app_state(parent) {
                app.paint_gutter(hwnd);
                return LRESULT(0);
            }
        }
    }
    DefWindowProcW(hwnd, msg, wparam, lparam)
}

unsafe extern "system" fn tab_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            let hdc = HDC(wparam.0 as *mut _);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let brush = CreateSolidBrush(rgb(234, 234, 234));
            FillRect(hdc, &rc, brush);
            let _ = DeleteObject(brush);
            return LRESULT(1);
        }
        WM_LBUTTONDOWN => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut hti = TCHITTESTINFO {
                pt: POINT { x, y },
                ..Default::default()
            };
            let idx = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                hwnd,
                TCM_HITTEST,
                WPARAM(0),
                LPARAM(&mut hti as *mut _ as isize),
            )
            .0;
            if idx >= 0 {
                let mut item_rc = RECT::default();
                windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                    hwnd,
                    TCM_GETITEMRECT,
                    WPARAM(idx as usize),
                    LPARAM(&mut item_rc as *mut _ as isize),
                );
                if x >= item_rc.right - TAB_CLOSE_MARGIN && x <= item_rc.right {
                    if let Ok(parent) = GetParent(hwnd) {
                        let _ = PostMessageW(parent, WM_APP_CLOSE_TAB, WPARAM(idx as usize), LPARAM(0));
                    }
                    return LRESULT(0);
                }
            }
        }
        WM_MBUTTONUP => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut hti = TCHITTESTINFO {
                pt: POINT { x, y },
                ..Default::default()
            };
            let idx = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                hwnd,
                TCM_HITTEST,
                WPARAM(0),
                LPARAM(&mut hti as *mut _ as isize),
            )
            .0;
            if idx >= 0 {
                if let Ok(parent) = GetParent(hwnd) {
                    let _ = PostMessageW(parent, WM_APP_CLOSE_TAB, WPARAM(idx as usize), LPARAM(0));
                }
                return LRESULT(0);
            }
        }
        _ => {}
    }

    let orig = ORIG_TAB_PROC.load(Ordering::Relaxed);
    let orig_proc: WNDPROC = std::mem::transmute(orig);
    CallWindowProcW(orig_proc, hwnd, msg, wparam, lparam)
}
