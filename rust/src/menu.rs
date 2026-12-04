use std::mem::size_of;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{
    CreatePen, CreateSolidBrush, DeleteObject, DrawTextW, FillRect, LineTo, MoveToEx, SelectObject,
    SetBkMode, SetTextColor, DT_LEFT, DT_SINGLELINE, DT_VCENTER, HGDIOBJ, PS_SOLID, TRANSPARENT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, DrawMenuBar, GetCursorPos, LoadIconW,
    SetForegroundWindow, TrackPopupMenu, HICON, HMENU, IDI_APPLICATION, MF_CHECKED,
    MF_OWNERDRAW, MF_POPUP, MF_STRING, MF_UNCHECKED, TPM_BOTTOMALIGN, TPM_LEFTALIGN,
    TPM_RETURNCMD, WM_APP, WM_LBUTTONUP, WM_RBUTTONUP,
};

use crate::config::{Configuration, UpdateRate};

pub const WM_APP_TRAY: u32 = WM_APP + 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u16)]
pub enum MenuCmd {
    EditPanel = 1001,
    OverlayMode = 1002,
    TrackAllKeys = 1003,
    TrackAllButtons = 1004,
    Modifiers = 1005,
    WindowedMode = 1006,
    ConfigKeys = 1007,
    Layout = 1008,
    Colors = 1009,
    StatsSaving = 1010,
    CommandKeys = 1011,
    LoadConfig = 1012,
    SaveConfig = 1013,
    DefaultConfig = 1014,
    LoadStats = 1015,
    SaveStats = 1016,
    Pause = 1017,
    Snap = 1018,
    ResetTotals = 1019,
    ResetStats = 1020,
    ResetMax = 1021,
    ResetAvg = 1022,
    ResetTot = 1023,
    ResetGraphs = 1024,
    About = 1025,
    HideWindow = 1026,
    Exit = 1027,
    RateBase = 1100, // 1100..1111 for UpdateRate::ALL
}

impl MenuCmd {
    pub fn from_id(id: u32) -> Option<Self> {
        if id >= 1100 && id < 1100 + UpdateRate::ALL.len() as u32 {
            return None; // handled separately
        }
        match id {
            1001 => Some(Self::EditPanel),
            1002 => Some(Self::OverlayMode),
            1003 => Some(Self::TrackAllKeys),
            1004 => Some(Self::TrackAllButtons),
            1005 => Some(Self::Modifiers),
            1006 => Some(Self::WindowedMode),
            1007 => Some(Self::ConfigKeys),
            1008 => Some(Self::Layout),
            1009 => Some(Self::Colors),
            1010 => Some(Self::StatsSaving),
            1011 => Some(Self::CommandKeys),
            1012 => Some(Self::LoadConfig),
            1013 => Some(Self::SaveConfig),
            1014 => Some(Self::DefaultConfig),
            1015 => Some(Self::LoadStats),
            1016 => Some(Self::SaveStats),
            1017 => Some(Self::Pause),
            1018 => Some(Self::Snap),
            1019 => Some(Self::ResetTotals),
            1020 => Some(Self::ResetStats),
            1021 => Some(Self::ResetMax),
            1022 => Some(Self::ResetAvg),
            1023 => Some(Self::ResetTot),
            1024 => Some(Self::ResetGraphs),
            1025 => Some(Self::About),
            1026 => Some(Self::HideWindow),
            1027 => Some(Self::Exit),
            _ => None,
        }
    }
}

pub struct OwnerMenuItem {
    pub text: String,
    pub checked: bool,
    pub is_submenu: bool,
}

fn to_w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn show_context_menu(
    hwnd: HWND,
    x: i32,
    y: i32,
    config: &Configuration,
    suspended: bool,
    has_edit_panel: bool,
    items_store: &mut Vec<Box<OwnerMenuItem>>,
) -> u32 {
    items_store.clear();
    unsafe {
        let root = CreatePopupMenu().unwrap();
        let configure = CreatePopupMenu().unwrap();
        let general = CreatePopupMenu().unwrap();
        let rate = CreatePopupMenu().unwrap();
        let save_load = CreatePopupMenu().unwrap();
        let reset = CreatePopupMenu().unwrap();

        let add_item = |menu: HMENU, id: usize, text: &str, checked: bool, store: &mut Vec<Box<OwnerMenuItem>>| {
            let boxed = Box::new(OwnerMenuItem {
                text: text.to_string(),
                checked,
                is_submenu: false,
            });
            let ptr = &*boxed as *const OwnerMenuItem as usize;
            store.push(boxed);
            let flags = MF_OWNERDRAW | if checked { MF_CHECKED } else { MF_UNCHECKED };
            let _ = AppendMenuW(menu, flags, id, PCWSTR(ptr as *const u16));
        };

        let add_sub = |menu: HMENU, sub: HMENU, text: &str, store: &mut Vec<Box<OwnerMenuItem>>| {
            let boxed = Box::new(OwnerMenuItem {
                text: text.to_string(),
                checked: false,
                is_submenu: true,
            });
            let ptr = &*boxed as *const OwnerMenuItem as usize;
            store.push(boxed);
            let _ = AppendMenuW(menu, MF_POPUP | MF_OWNERDRAW, sub.0 as usize, PCWSTR(ptr as *const u16));
        };

        // General
        add_item(general, MenuCmd::OverlayMode as usize, "Overlay mode", config.overlay, items_store);
        add_item(general, MenuCmd::TrackAllKeys as usize, "Track all keys", config.track_all_keys, items_store);
        add_item(general, MenuCmd::TrackAllButtons as usize, "Track all buttons", config.track_all_buttons, items_store);
        add_item(general, MenuCmd::Modifiers as usize, "Key-modifier tracking", config.enable_modifiers, items_store);
        add_item(general, MenuCmd::WindowedMode as usize, "Windowed mode", config.windowed, items_store);

        // Update rate
        for (idx, r) in UpdateRate::ALL.iter().enumerate() {
            add_item(
                rate,
                MenuCmd::RateBase as usize + idx,
                &r.display_name(),
                config.update_rate == *r,
                items_store,
            );
        }

        // Configure
        add_sub(configure, general, "General", items_store);
        add_item(configure, MenuCmd::ConfigKeys as usize, "Keys & buttons", false, items_store);
        add_item(configure, MenuCmd::Layout as usize, "Layout panels & graphs", false, items_store);
        add_sub(configure, rate, "Update rate", items_store);
        add_item(configure, MenuCmd::Colors as usize, "Configure colours", false, items_store);
        add_item(configure, MenuCmd::StatsSaving as usize, "Stats saving", false, items_store);
        add_item(configure, MenuCmd::CommandKeys as usize, "Commands", false, items_store);

        // Save / Load
        add_item(save_load, MenuCmd::LoadConfig as usize, "Load config", false, items_store);
        add_item(save_load, MenuCmd::SaveConfig as usize, "Save config", false, items_store);
        add_item(save_load, MenuCmd::DefaultConfig as usize, "Default config", false, items_store);
        add_item(save_load, MenuCmd::LoadStats as usize, "Load stats", false, items_store);
        add_item(save_load, MenuCmd::SaveStats as usize, "Save stats", false, items_store);

        // Reset
        add_item(reset, MenuCmd::ResetTotals as usize, "Reset key totals", false, items_store);
        add_item(reset, MenuCmd::ResetStats as usize, "Reset statistics", false, items_store);
        add_item(reset, MenuCmd::ResetMax as usize, "Reset maximum", false, items_store);
        add_item(reset, MenuCmd::ResetAvg as usize, "Reset average", false, items_store);
        add_item(reset, MenuCmd::ResetTot as usize, "Reset total", false, items_store);
        add_item(reset, MenuCmd::ResetGraphs as usize, "Reset graphs", false, items_store);

        // Root
        if has_edit_panel {
            add_item(root, MenuCmd::EditPanel as usize, "Edit panel", false, items_store);
        }
        add_sub(root, configure, "Configure", items_store);
        add_sub(root, save_load, "Save / Load", items_store);
        add_item(root, MenuCmd::Pause as usize, "Pause", suspended, items_store);
        add_item(root, MenuCmd::Snap as usize, "Snap to edges", false, items_store);
        add_sub(root, reset, "Reset", items_store);
        add_item(root, MenuCmd::About as usize, "About", false, items_store);
        add_item(root, MenuCmd::HideWindow as usize, "Hide window", false, items_store);
        add_item(root, MenuCmd::Exit as usize, "Exit", false, items_store);

        let _ = SetForegroundWindow(hwnd);
        let _ = DrawMenuBar(hwnd);
        let cmd = TrackPopupMenu(root, TPM_LEFTALIGN | TPM_RETURNCMD, x, y, 0, hwnd, None);

        let _ = DestroyMenu(root);
        items_store.clear();
        cmd.0 as u32
    }
}

pub unsafe fn handle_measure_item(mis: &mut MEASUREITEMSTRUCT) {
    if mis.itemData != 0 {
        let item = &*(mis.itemData as *const OwnerMenuItem);
        mis.itemWidth = (item.text.len() as u32 * 8 + 46).max(120);
        mis.itemHeight = 22;
    }
}

pub unsafe fn handle_draw_item(dis: &DRAWITEMSTRUCT, config: &Configuration) {
    if dis.itemData == 0 {
        return;
    }
    let item = &*(dis.itemData as *const OwnerMenuItem);
    let hdc = dis.hDC;
    let rc = dis.rcItem;
    let bg = config.theme.get_background();
    let fg = config.theme.get_foreground();

    let bg_brush = CreateSolidBrush(COLORREF(bg.to_colorref()));
    FillRect(hdc, &rc, bg_brush);
    let _ = DeleteObject(HGDIOBJ(bg_brush.0));

    let selected = (dis.itemState.0 & ODS_SELECTED.0) != 0;
    if selected {
        // Draw 1px top/bottom border in fg + subtle tint
        let pen = CreatePen(PS_SOLID, 1, COLORREF(fg.to_colorref()));
        let old_pen = SelectObject(hdc, HGDIOBJ(pen.0));
        let _ = MoveToEx(hdc, rc.left, rc.top, None);
        let _ = LineTo(hdc, rc.right, rc.top);
        let _ = MoveToEx(hdc, rc.left, rc.bottom - 1, None);
        let _ = LineTo(hdc, rc.right, rc.bottom - 1);
        SelectObject(hdc, old_pen);
        let _ = DeleteObject(HGDIOBJ(pen.0));
    }

    SetBkMode(hdc, TRANSPARENT);
    SetTextColor(hdc, COLORREF(fg.to_colorref()));

    if item.checked {
        let mut chk_rc = RECT {
            left: rc.left + 4,
            top: rc.top,
            right: rc.left + 22,
            bottom: rc.bottom,
        };
        let mut chk_w = to_w("✓");
        DrawTextW(hdc, &mut chk_w, &mut chk_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    }

    let mut text_rc = RECT {
        left: rc.left + 24,
        top: rc.top,
        right: rc.right - 16,
        bottom: rc.bottom,
    };
    let mut text_w = to_w(&item.text);
    DrawTextW(hdc, &mut text_w, &mut text_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);

    if item.is_submenu {
        let mut arr_rc = RECT {
            left: rc.right - 14,
            top: rc.top,
            right: rc.right - 4,
            bottom: rc.bottom,
        };
        let mut arr_w = to_w("▸");
        DrawTextW(hdc, &mut arr_w, &mut arr_rc, DT_LEFT | DT_VCENTER | DT_SINGLELINE);
    }
}

pub fn add_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_APP_TRAY;
        nid.hIcon = load_app_icon();
        let tip = to_w("KeysPerSecond");
        let len = tip.len().min(nid.szTip.len());
        nid.szTip[..len].copy_from_slice(&tip[..len]);
        let _ = Shell_NotifyIconW(NIM_ADD, &nid);
    }
}

pub fn remove_tray_icon(hwnd: HWND) {
    unsafe {
        let mut nid = NOTIFYICONDATAW::default();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
    }
}

pub fn load_app_icon() -> HICON {
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        LoadIconW(hinst, PCWSTR(1usize as *const u16))
            .or_else(|_| LoadIconW(None, IDI_APPLICATION))
            .unwrap_or_default()
    }
}

pub fn handle_tray_message(hwnd: HWND, lparam: LPARAM) -> Option<u32> {
    let msg = (lparam.0 & 0xFFFF) as u32;
    if msg == WM_LBUTTONUP {
        return Some(1); // restore
    } else if msg == WM_RBUTTONUP {
        unsafe {
            let menu = CreatePopupMenu().unwrap();
            let exit_w = to_w("Exit");
            let _ = AppendMenuW(menu, MF_STRING, MenuCmd::Exit as usize, PCWSTR(exit_w.as_ptr()));
            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_RETURNCMD, pt.x, pt.y, 0, hwnd, None);
            let _ = DestroyMenu(menu);
            if cmd.0 as u32 == MenuCmd::Exit as u32 {
                return Some(2); // exit
            }
        }
    }
    None
}
