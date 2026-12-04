pub mod dialogs;
pub mod editors;

use std::path::PathBuf;
use std::sync::Once;

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateFontW, GetStockObject, CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET,
    DEFAULT_GUI_FONT, FF_DONTCARE, HFONT, OUT_DEFAULT_PRECIS,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::Dialogs::{
    ChooseColorW, GetOpenFileNameW, GetSaveFileNameW, CC_ANYCOLOR, CC_FULLOPEN, CC_RGBINIT,
    CHOOSECOLORW, OFN_EXPLORER, OFN_FILEMUSTEXIST, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST,
    OPENFILENAMEW,
};
use windows::Win32::UI::Controls::{
    InitCommonControlsEx, ICC_STANDARD_CLASSES, ICC_UPDOWN_CLASS, UDM_SETRANGE32,
    UDS_ALIGNRIGHT, UDS_ARROWKEYS, UDS_SETBUDDYINT, UPDOWN_CLASSW,
};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::{
    SHBrowseForFolderW, SHGetPathFromIDListW, BIF_NEWDIALOGSTYLE, BIF_RETURNONLYFSDIRS,
    BROWSEINFOW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, GetClientRect, GetMessageW, GetSystemMetrics,
    IsDialogMessageW, MessageBoxW, RegisterClassExW, SendMessageW, SetForegroundWindow,
    SetWindowTextW, ShowWindow, TranslateMessage, BM_GETCHECK, BM_SETCHECK, BS_AUTOCHECKBOX,
    BS_GROUPBOX, BS_PUSHBUTTON, CBS_DROPDOWNLIST, CS_HREDRAW, CS_VREDRAW, ES_AUTOHSCROLL, ES_LEFT,
    ES_NUMBER, ES_READONLY, HMENU, IDYES, MB_ICONERROR, MB_ICONINFORMATION, MB_ICONQUESTION, MB_OK,
    MB_YESNO, MSG, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW, WINDOW_EX_STYLE, WINDOW_STYLE, WM_SETFONT,
    WNDCLASSEXW, WS_BORDER, WS_CAPTION, WS_CHILD, WS_CLIPCHILDREN, WS_EX_DLGMODALFRAME, WS_POPUP,
    WS_SYSMENU, WS_TABSTOP, WS_VISIBLE, WS_VSCROLL,
};

use crate::menu::load_app_icon;

static INIT_CC: Once = Once::new();

pub fn init_common_controls() {
    INIT_CC.call_once(|| unsafe {
        let icc = windows::Win32::UI::Controls::INITCOMMONCONTROLSEX {
            dwSize: std::mem::size_of::<windows::Win32::UI::Controls::INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES | ICC_UPDOWN_CLASS,
        };
        let _ = InitCommonControlsEx(&icc);
    });
}

pub fn to_w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_w(buf: &[u16]) -> String {
    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..len])
}

pub fn get_ui_font() -> HFONT {
    unsafe {
        let face = to_w("Segoe UI");
        let f = CreateFontW(
            -12,
            0,
            0,
            0,
            400,
            0,
            0,
            0,
            DEFAULT_CHARSET.0 as u32,
            OUT_DEFAULT_PRECIS.0 as u32,
            CLIP_DEFAULT_PRECIS.0 as u32,
            CLEARTYPE_QUALITY.0 as u32,
            FF_DONTCARE.0 as u32,
            PCWSTR(face.as_ptr()),
        );
        if f.0.is_null() {
            HFONT(GetStockObject(DEFAULT_GUI_FONT).0)
        } else {
            f
        }
    }
}

pub fn set_font(hwnd: HWND, font: HFONT) {
    unsafe {
        SendMessageW(hwnd, WM_SETFONT, WPARAM(font.0 as usize), LPARAM(1));
    }
}

pub fn get_window_text(hwnd: HWND) -> String {
    unsafe {
        let len = windows::Win32::UI::WindowsAndMessaging::GetWindowTextLengthW(hwnd);
        if len <= 0 {
            return String::new();
        }
        let mut buf = vec![0u16; (len + 1) as usize];
        windows::Win32::UI::WindowsAndMessaging::GetWindowTextW(hwnd, &mut buf);
        from_w(&buf)
    }
}

pub fn set_window_text(hwnd: HWND, text: &str) {
    unsafe {
        let w = to_w(text);
        let _ = SetWindowTextW(hwnd, PCWSTR(w.as_ptr()));
    }
}

pub fn show_info_dialog(parent: HWND, msg: &str) {
    unsafe {
        let m = to_w(msg);
        let t = to_w("KeysPerSecond");
        MessageBoxW(parent, PCWSTR(m.as_ptr()), PCWSTR(t.as_ptr()), MB_OK | MB_ICONINFORMATION);
    }
}

pub fn show_error_dialog(parent: HWND, msg: &str) {
    unsafe {
        let m = to_w(msg);
        let t = to_w("KeysPerSecond");
        MessageBoxW(parent, PCWSTR(m.as_ptr()), PCWSTR(t.as_ptr()), MB_OK | MB_ICONERROR);
    }
}

pub fn show_confirm_dialog(parent: HWND, msg: &str) -> bool {
    unsafe {
        let m = to_w(msg);
        let t = to_w("KeysPerSecond");
        MessageBoxW(parent, PCWSTR(m.as_ptr()), PCWSTR(t.as_ptr()), MB_YESNO | MB_ICONQUESTION) == IDYES
    }
}

pub fn show_file_open_dialog(parent: HWND, filter: &[u16]) -> Option<PathBuf> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let mut ofn = OPENFILENAMEW::default();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = parent;
        ofn.lpstrFilter = PCWSTR(filter.as_ptr());
        ofn.lpstrFile = PWSTR(buf.as_mut_ptr());
        ofn.nMaxFile = buf.len() as u32;
        ofn.Flags = OFN_EXPLORER | OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST;
        if GetOpenFileNameW(&mut ofn).as_bool() {
            Some(PathBuf::from(from_w(&buf)))
        } else {
            None
        }
    }
}

pub fn show_file_save_dialog(parent: HWND, filter: &[u16], default_ext: &str, default_name: &str) -> Option<PathBuf> {
    unsafe {
        let mut buf = vec![0u16; 1024];
        let def_w = to_w(default_name);
        let copy_len = (def_w.len() - 1).min(buf.len() - 1);
        buf[..copy_len].copy_from_slice(&def_w[..copy_len]);
        let ext_w = to_w(default_ext);

        let mut ofn = OPENFILENAMEW::default();
        ofn.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
        ofn.hwndOwner = parent;
        ofn.lpstrFilter = PCWSTR(filter.as_ptr());
        ofn.lpstrFile = PWSTR(buf.as_mut_ptr());
        ofn.nMaxFile = buf.len() as u32;
        ofn.lpstrDefExt = PCWSTR(ext_w.as_ptr());
        ofn.Flags = OFN_EXPLORER | OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST;
        if GetSaveFileNameW(&mut ofn).as_bool() {
            Some(PathBuf::from(from_w(&buf)))
        } else {
            None
        }
    }
}

pub fn show_folder_open_dialog(parent: HWND) -> Option<PathBuf> {
    unsafe {
        let title = to_w("Select directory");
        let mut bi = BROWSEINFOW::default();
        bi.hwndOwner = parent;
        bi.lpszTitle = PCWSTR(title.as_ptr());
        bi.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
        let pidl = SHBrowseForFolderW(&bi);
        if pidl.is_null() {
            return None;
        }
        let mut buf = [0u16; 260];
        let ok = SHGetPathFromIDListW(pidl, &mut buf).as_bool();
        if ok {
            Some(PathBuf::from(from_w(&buf)))
        } else {
            None
        }
    }
}

pub fn show_color_chooser(parent: HWND, initial_colorref: u32) -> Option<u32> {
    unsafe {
        let mut custom = [0u32; 16];
        let mut cc = CHOOSECOLORW::default();
        cc.lStructSize = std::mem::size_of::<CHOOSECOLORW>() as u32;
        cc.hwndOwner = parent;
        cc.rgbResult = COLORREF(initial_colorref);
        cc.lpCustColors = custom.as_mut_ptr() as *mut COLORREF;
        cc.Flags = CC_FULLOPEN | CC_RGBINIT | CC_ANYCOLOR;
        if ChooseColorW(&mut cc).as_bool() {
            Some(cc.rgbResult.0)
        } else {
            None
        }
    }
}

pub fn register_dialog_class(class_name: &str, wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT) {
    unsafe {
        init_common_controls();
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cname = to_w(class_name);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinst.into(),
            hIcon: load_app_icon(),
            hCursor: windows::Win32::UI::WindowsAndMessaging::LoadCursorW(
                None,
                windows::Win32::UI::WindowsAndMessaging::IDC_ARROW,
            ).unwrap_or_default(),
            hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(
                (windows::Win32::Graphics::Gdi::COLOR_BTNFACE.0 + 1) as *mut _,
            ),
            lpszClassName: PCWSTR(cname.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);
    }
}

pub fn create_modal_window(
    parent: HWND,
    class_name: &str,
    title: &str,
    width: i32,
    height: i32,
    user_data: isize,
) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cname = to_w(class_name);
        let tname = to_w(title);
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        let x = (sw - width) / 2;
        let y = (sh - height) / 2;

        let style = WINDOW_STYLE(WS_POPUP.0 | WS_CAPTION.0 | WS_SYSMENU.0 | WS_CLIPCHILDREN.0);
        let ex_style = WINDOW_EX_STYLE(WS_EX_DLGMODALFRAME.0);
        let hwnd = CreateWindowExW(
            ex_style,
            PCWSTR(cname.as_ptr()),
            PCWSTR(tname.as_ptr()),
            style,
            x,
            y,
            width,
            height,
            parent,
            None,
            hinst,
            Some(user_data as *const std::ffi::c_void),
        )
        .expect("CreateWindowExW modal");

        // Adjust size for client area
        let mut rc = RECT::default();
        let _ = GetClientRect(hwnd, &mut rc);
        let dw = width - rc.right;
        let dh = height - rc.bottom;
        let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowPos(
            hwnd,
            None,
            x - dw / 2,
            y - dh / 2,
            width + dw,
            height + dh,
            windows::Win32::UI::WindowsAndMessaging::SWP_NOZORDER,
        );
        hwnd
    }
}

pub fn run_modal_loop(parent: HWND, dlg: HWND) {
    unsafe {
        if !parent.0.is_null() {
            let _ = EnableWindow(parent, false);
        }
        let _ = ShowWindow(dlg, SW_SHOW);

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !IsDialogMessageW(dlg, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }

        if !parent.0.is_null() {
            let _ = EnableWindow(parent, true);
            let _ = SetForegroundWindow(parent);
        }
    }
}

pub fn ctrl_label(parent: HWND, font: HFONT, text: &str, x: i32, y: i32, w: i32, h: i32) -> HWND {
    create_ctrl(parent, font, "STATIC", text, WS_CHILD.0 | WS_VISIBLE.0, 0, x, y, w, h, 0)
}

pub fn ctrl_groupbox(parent: HWND, font: HFONT, text: &str, x: i32, y: i32, w: i32, h: i32) -> HWND {
    create_ctrl(parent, font, "BUTTON", text, WS_CHILD.0 | WS_VISIBLE.0 | BS_GROUPBOX as u32, 0, x, y, w, h, 0)
}

pub fn ctrl_button(parent: HWND, font: HFONT, text: &str, x: i32, y: i32, w: i32, h: i32, id: i32) -> HWND {
    create_ctrl(parent, font, "BUTTON", text, WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | BS_PUSHBUTTON as u32, 0, x, y, w, h, id)
}

pub fn ctrl_checkbox(parent: HWND, font: HFONT, text: &str, x: i32, y: i32, w: i32, h: i32, id: i32, checked: bool) -> HWND {
    let h = create_ctrl(parent, font, "BUTTON", text, WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | BS_AUTOCHECKBOX as u32, 0, x, y, w, h, id);
    unsafe {
        SendMessageW(h, BM_SETCHECK, WPARAM(if checked { 1 } else { 0 }), LPARAM(0));
    }
    h
}

pub fn is_checked(hwnd: HWND) -> bool {
    unsafe {
        SendMessageW(hwnd, BM_GETCHECK, WPARAM(0), LPARAM(0)).0 == 1
    }
}

pub fn set_checked(hwnd: HWND, checked: bool) {
    unsafe {
        SendMessageW(hwnd, BM_SETCHECK, WPARAM(if checked { 1 } else { 0 }), LPARAM(0));
    }
}

pub fn ctrl_edit(parent: HWND, font: HFONT, text: &str, x: i32, y: i32, w: i32, h: i32, id: i32, readonly: bool, number: bool) -> HWND {
    let mut style = WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | WS_BORDER.0 | ES_AUTOHSCROLL as u32 | ES_LEFT as u32;
    if readonly {
        style |= ES_READONLY as u32;
    }
    if number {
        style |= ES_NUMBER as u32;
    }
    create_ctrl(parent, font, "EDIT", text, style, 0, x, y, w, h, id)
}

pub fn ctrl_spinner(parent: HWND, font: HFONT, val: i32, min: i32, max: i32, x: i32, y: i32, w: i32, h: i32, edit_id: i32) -> (HWND, HWND) {
    let edit = ctrl_edit(parent, font, &val.to_string(), x, y, w, h, edit_id, false, false);
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let updown = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            UPDOWN_CLASSW,
            PCWSTR::null(),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | UDS_SETBUDDYINT | UDS_ALIGNRIGHT | UDS_ARROWKEYS),
            0,
            0,
            0,
            0,
            parent,
            None,
            hinst,
            None,
        )
        .unwrap_or_default();
        SendMessageW(updown, windows::Win32::UI::Controls::UDM_SETBUDDY, WPARAM(edit.0 as usize), LPARAM(0));
        SendMessageW(updown, UDM_SETRANGE32, WPARAM(min as usize), LPARAM(max as isize));
        (edit, updown)
    }
}

pub fn ctrl_combo(parent: HWND, font: HFONT, items: &[&str], selected: usize, x: i32, y: i32, w: i32, h: i32, id: i32) -> HWND {
    let cb = create_ctrl(
        parent,
        font,
        "COMBOBOX",
        "",
        WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | WS_VSCROLL.0 | CBS_DROPDOWNLIST as u32,
        0,
        x,
        y,
        w,
        h + 200,
        id,
    );
    unsafe {
        for item in items {
            let iw = to_w(item);
            SendMessageW(cb, windows::Win32::UI::WindowsAndMessaging::CB_ADDSTRING, WPARAM(0), LPARAM(iw.as_ptr() as isize));
        }
        SendMessageW(cb, windows::Win32::UI::WindowsAndMessaging::CB_SETCURSEL, WPARAM(selected), LPARAM(0));
    }
    cb
}

pub fn combo_sel(cb: HWND) -> usize {
    unsafe {
        let r = SendMessageW(cb, windows::Win32::UI::WindowsAndMessaging::CB_GETCURSEL, WPARAM(0), LPARAM(0)).0;
        if r < 0 { 0 } else { r as usize }
    }
}

pub fn create_ctrl(
    parent: HWND,
    font: HFONT,
    class: &str,
    text: &str,
    style: u32,
    ex_style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: i32,
) -> HWND {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cw = to_w(class);
        let tw = to_w(text);
        let hwnd = CreateWindowExW(
            WINDOW_EX_STYLE(ex_style),
            PCWSTR(cw.as_ptr()),
            PCWSTR(tw.as_ptr()),
            WINDOW_STYLE(style),
            x,
            y,
            w,
            h,
            parent,
            HMENU(id as isize as *mut _),
            hinst,
            None,
        )
        .unwrap_or_default();
        set_font(hwnd, font);
        hwnd
    }
}

pub fn filter_kps() -> Vec<u16> {
    // "KeysPerSecond config (*.kps)\0*.kps\0All Files (*.*)\0*.*\0\0"
    let s = "KeysPerSecond config (*.kps)\0*.kps\0Legacy config (*.kpsconf;*.kpsconf2;*.kpsconf3)\0*.kpsconf;*.kpsconf2;*.kpsconf3\0All Files (*.*)\0*.*\0\0";
    s.encode_utf16().collect()
}

pub fn filter_kps_save() -> Vec<u16> {
    let s = "KeysPerSecond config (*.kps)\0*.kps\0\0";
    s.encode_utf16().collect()
}

pub fn filter_stats() -> Vec<u16> {
    let s = "KeysPerSecond statistics (*.kpsstats)\0*.kpsstats\0\0";
    s.encode_utf16().collect()
}

pub fn open_url(url: &str) {
    let w = to_w(url);
    let op = to_w("open");
    unsafe {
        windows::Win32::UI::Shell::ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(w.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            SW_SHOW,
        );
    }
}
