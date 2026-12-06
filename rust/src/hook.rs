use std::sync::atomic::{AtomicI32, AtomicIsize, Ordering};

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, MSG, MSLLHOOKSTRUCT,
    WH_KEYBOARD_LL, WH_MOUSE_LL, WM_APP, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MBUTTONDOWN, WM_MBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SYSKEYDOWN,
    WM_SYSKEYUP, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

use crate::command_keys::win_to_vc;

pub const WM_APP_KEY_PRESS: u32 = WM_APP + 1;
pub const WM_APP_KEY_RELEASE: u32 = WM_APP + 2;
pub const WM_APP_BTN_PRESS: u32 = WM_APP + 3;
pub const WM_APP_BTN_RELEASE: u32 = WM_APP + 4;
pub const WM_APP_MOUSE_MOVE: u32 = WM_APP + 5;
pub const WM_APP_TIMER_TICK: u32 = WM_APP + 6;
pub const WM_APP_DIALOG_KEY: u32 = WM_APP + 7;

static TARGET_HWND: AtomicIsize = AtomicIsize::new(0);
static DIALOG_HWND: AtomicIsize = AtomicIsize::new(0);

/// Latest cursor position, written by the mouse hook and read by the update loop.
/// Stored atomically instead of posting a window message per mouse move, which
/// would flood the UI thread's queue with high polling-rate mice.
pub static MOUSE_X: AtomicI32 = AtomicI32::new(0);
pub static MOUSE_Y: AtomicI32 = AtomicI32::new(0);

pub fn set_target_hwnd(hwnd: isize) {
    TARGET_HWND.store(hwnd, Ordering::SeqCst);
}

pub fn set_dialog_hwnd(hwnd: isize) {
    DIALOG_HWND.store(hwnd, Ordering::SeqCst);
}

pub fn start_hooks() {
    std::thread::spawn(|| unsafe {
        let hinst: HINSTANCE = GetModuleHandleW(None).unwrap_or_default().into();
        let kb_hook: HHOOK = SetWindowsHookExW(WH_KEYBOARD_LL, Some(keyboard_proc), hinst, 0)
            .expect("Failed to register keyboard hook");
        let mouse_hook: HHOOK = SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_proc), hinst, 0)
            .expect("Failed to register mouse hook");

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = UnhookWindowsHookEx(kb_hook);
        let _ = UnhookWindowsHookEx(mouse_hook);
    });
}

unsafe extern "system" fn keyboard_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let kb = &*(lparam.0 as *const KBDLLHOOKSTRUCT);
        let vc = win_to_vc(kb.vkCode, kb.scanCode, kb.flags.0);
        let msg_id = wparam.0 as u32;
        let hwnd_raw = TARGET_HWND.load(Ordering::Relaxed);
        let dlg_raw = DIALOG_HWND.load(Ordering::Relaxed);

        if msg_id == WM_KEYDOWN || msg_id == WM_SYSKEYDOWN {
            if hwnd_raw != 0 {
                let hwnd = windows::Win32::Foundation::HWND(hwnd_raw as *mut _);
                let _ = PostMessageW(hwnd, WM_APP_KEY_PRESS, WPARAM(vc as usize), LPARAM(0));
            }
            if dlg_raw != 0 {
                let dh = windows::Win32::Foundation::HWND(dlg_raw as *mut _);
                let _ = PostMessageW(dh, WM_APP_DIALOG_KEY, WPARAM(vc as usize), LPARAM(0));
            }
        } else if msg_id == WM_KEYUP || msg_id == WM_SYSKEYUP {
            if hwnd_raw != 0 {
                let hwnd = windows::Win32::Foundation::HWND(hwnd_raw as *mut _);
                let _ = PostMessageW(hwnd, WM_APP_KEY_RELEASE, WPARAM(vc as usize), LPARAM(0));
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}

unsafe extern "system" fn mouse_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        let ms = &*(lparam.0 as *const MSLLHOOKSTRUCT);
        let hwnd_raw = TARGET_HWND.load(Ordering::Relaxed);
        if hwnd_raw != 0 {
            let hwnd = windows::Win32::Foundation::HWND(hwnd_raw as *mut _);
            match wparam.0 as u32 {
                WM_LBUTTONDOWN => {
                    let _ = PostMessageW(hwnd, WM_APP_BTN_PRESS, WPARAM(1), LPARAM(0));
                }
                WM_LBUTTONUP => {
                    let _ = PostMessageW(hwnd, WM_APP_BTN_RELEASE, WPARAM(1), LPARAM(0));
                }
                WM_RBUTTONDOWN => {
                    let _ = PostMessageW(hwnd, WM_APP_BTN_PRESS, WPARAM(2), LPARAM(0));
                }
                WM_RBUTTONUP => {
                    let _ = PostMessageW(hwnd, WM_APP_BTN_RELEASE, WPARAM(2), LPARAM(0));
                }
                WM_MBUTTONDOWN => {
                    let _ = PostMessageW(hwnd, WM_APP_BTN_PRESS, WPARAM(3), LPARAM(0));
                }
                WM_MBUTTONUP => {
                    let _ = PostMessageW(hwnd, WM_APP_BTN_RELEASE, WPARAM(3), LPARAM(0));
                }
                WM_XBUTTONDOWN => {
                    let btn = if ((ms.mouseData >> 16) & 0xFFFF) == 1 { 4 } else { 5 };
                    let _ = PostMessageW(hwnd, WM_APP_BTN_PRESS, WPARAM(btn), LPARAM(0));
                }
                WM_XBUTTONUP => {
                    let btn = if ((ms.mouseData >> 16) & 0xFFFF) == 1 { 4 } else { 5 };
                    let _ = PostMessageW(hwnd, WM_APP_BTN_RELEASE, WPARAM(btn), LPARAM(0));
                }
                WM_MOUSEMOVE => {
                    MOUSE_X.store(ms.pt.x, Ordering::Relaxed);
                    MOUSE_Y.store(ms.pt.y, Ordering::Relaxed);
                }
                _ => {}
            }
        }
    }
    CallNextHookEx(None, code, wparam, lparam)
}
