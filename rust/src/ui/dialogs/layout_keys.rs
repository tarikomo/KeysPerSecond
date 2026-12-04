use std::sync::Once;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, HFONT, HGDIOBJ};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{SetScrollInfo, NMHDR, NMUPDOWN, UDN_DELTAPOS};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetScrollInfo, GetWindowLongPtrW,
    PostQuitMessage, ScrollWindowEx, SetWindowLongPtrW, BN_CLICKED, CREATESTRUCTW, EN_CHANGE,
    GWLP_USERDATA, SB_LINEDOWN, SB_LINEUP, SB_PAGEDOWN, SB_PAGEUP, SB_THUMBPOSITION,
    SB_THUMBTRACK, SB_VERT, SCROLLINFO, SIF_ALL, SW_INVALIDATE, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_CLOSE, WM_COMMAND, WM_CREATE, WM_DESTROY, WM_MOUSEWHEEL, WM_NOTIFY, WM_VSCROLL,
    WS_BORDER, WS_CHILD, WS_CLIPCHILDREN, WS_VISIBLE, WS_VSCROLL,
};

use crate::command_keys::{format_extended_code, get_extended_key_code_current};
use crate::config::{
    AveragePanelSettings, Configuration, CurrentPanelSettings, CursorGraphSettings,
    GraphPanelSettings, KeyPanelSettings, LastPanelSettings, LineGraphSettings, MaxPanelSettings,
    SpecialPanelSettings, TotalPanelSettings,
};
use crate::hook::{set_dialog_hwnd, WM_APP_DIALOG_KEY};
use crate::layout::place_panel;
use crate::ui::editors::{show_panel_editor, EditorTarget, LiveAction};
use crate::ui::{
    create_modal_window, ctrl_button, ctrl_edit, ctrl_groupbox, ctrl_label, ctrl_spinner,
    get_ui_font, get_window_text, register_dialog_class, run_modal_loop, set_window_text,
    show_info_dialog, to_w,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DialogLiveEvent {
    Reconfigure,
    RemoveKey(i32),
    Editor(LiveAction),
    ShowGrid(bool),
}

// ============================================================================
// Scrollable child container helper
// ============================================================================

struct ScrollState {
    content_height: i32,
    scroll_y: i32,
}

static REG_SCROLL: Once = Once::new();

fn create_scroll_pane(parent: HWND, x: i32, y: i32, w: i32, h: i32) -> HWND {
    REG_SCROLL.call_once(|| {
        register_dialog_class("KPS_ScrollPane", scroll_pane_proc);
    });
    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cname = to_w("KPS_ScrollPane");
        let st = Box::new(ScrollState {
            content_height: 0,
            scroll_y: 0,
        });
        CreateWindowExW(
            WINDOW_EX_STYLE(0),
            PCWSTR(cname.as_ptr()),
            PCWSTR::null(),
            WINDOW_STYLE(WS_CHILD.0 | WS_VISIBLE.0 | WS_BORDER.0 | WS_VSCROLL.0 | WS_CLIPCHILDREN.0),
            x,
            y,
            w,
            h,
            parent,
            None,
            hinst,
            Some(Box::into_raw(st) as *const std::ffi::c_void),
        )
        .unwrap_or_default()
    }
}

fn update_scroll_range(pane: HWND, view_h: i32, content_h: i32) {
    unsafe {
        let ptr = GetWindowLongPtrW(pane, GWLP_USERDATA) as *mut ScrollState;
        if ptr.is_null() {
            return;
        }
        let st = &mut *ptr;
        st.content_height = content_h;
        let max_scroll = (content_h - view_h).max(0);
        if st.scroll_y > max_scroll {
            let dy = st.scroll_y - max_scroll;
            st.scroll_y = max_scroll;
            let _ = ScrollWindowEx(pane, 0, dy, None, None, None, None, SW_INVALIDATE);
        }
        let si = SCROLLINFO {
            cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
            fMask: SIF_ALL,
            nMin: 0,
            nMax: content_h.max(view_h),
            nPage: view_h as u32,
            nPos: st.scroll_y,
            nTrackPos: 0,
        };
        SetScrollInfo(pane, SB_VERT, &si, true);
    }
}

fn clear_children(pane: HWND) {
    unsafe extern "system" fn enum_child(child: HWND, _lp: LPARAM) -> windows::Win32::Foundation::BOOL {
        let _ = DestroyWindow(child);
        windows::Win32::Foundation::BOOL(1)
    }
    unsafe {
        let _ = windows::Win32::UI::WindowsAndMessaging::EnumChildWindows(pane, Some(enum_child), LPARAM(0));
        let ptr = GetWindowLongPtrW(pane, GWLP_USERDATA) as *mut ScrollState;
        if !ptr.is_null() {
            (*ptr).scroll_y = 0;
        }
    }
}

unsafe extern "system" fn scroll_pane_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_VSCROLL => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ScrollState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let mut si = SCROLLINFO {
                    cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
                    fMask: SIF_ALL,
                    ..Default::default()
                };
                if GetScrollInfo(hwnd, SB_VERT, &mut si).is_ok() {
                    let old_y = st.scroll_y;
                    let code = (wparam.0 & 0xFFFF) as u32;
                    let new_y = match code {
                        x if x == SB_LINEUP.0 as u32 => old_y - 26,
                        x if x == SB_LINEDOWN.0 as u32 => old_y + 26,
                        x if x == SB_PAGEUP.0 as u32 => old_y - si.nPage as i32,
                        x if x == SB_PAGEDOWN.0 as u32 => old_y + si.nPage as i32,
                        x if x == SB_THUMBTRACK.0 as u32 || x == SB_THUMBPOSITION.0 as u32 => si.nTrackPos,
                        _ => old_y,
                    };
                    let max_scroll = (si.nMax - si.nPage as i32).max(0);
                    let clamped = new_y.clamp(0, max_scroll);
                    if clamped != old_y {
                        st.scroll_y = clamped;
                        let _ = ScrollWindowEx(hwnd, 0, old_y - clamped, None, None, None, None, SW_INVALIDATE);
                        si.nPos = clamped;
                        SetScrollInfo(hwnd, SB_VERT, &si, true);
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam.0 >> 16) & 0xFFFF) as i16;
            let code = if delta > 0 { SB_LINEUP.0 } else { SB_LINEDOWN.0 };
            let _ = windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                hwnd,
                WM_VSCROLL,
                WPARAM(code as usize),
                LPARAM(0),
            );
            LRESULT(0)
        }
        WM_COMMAND | WM_NOTIFY => {
            // Forward child notifications to parent dialog
            let parent = windows::Win32::UI::WindowsAndMessaging::GetParent(hwnd).unwrap_or_default();
            windows::Win32::UI::WindowsAndMessaging::SendMessageW(parent, msg, wparam, lparam)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ScrollState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ============================================================================
// KeysDialog
// ============================================================================

struct KeysDlgState<'a, F: FnMut(DialogLiveEvent)> {
    config: &'a mut Configuration,
    live: bool,
    on_live: F,
    font: HFONT,
    pane: HWND,
    edit_key: HWND,
    last_key: i32,
}

static REG_KEYS_DLG: Once = Once::new();

pub fn show_keys_dialog<'a, F>(parent: HWND, config: &'a mut Configuration, live: bool, on_live: F)
where
    F: FnMut(DialogLiveEvent),
{
    REG_KEYS_DLG.call_once(|| {
        register_dialog_class("KPS_KeysDialog", keys_dlg_proc::<F>);
    });
    let font = get_ui_font();
    let mut state = KeysDlgState {
        config,
        live,
        on_live,
        font,
        pane: HWND::default(),
        edit_key: HWND::default(),
        last_key: -1,
    };
    let ptr = &mut state as *mut KeysDlgState<'a, F> as isize;
    let dlg = create_modal_window(parent, "KPS_KeysDialog", "KeysPerSecond", 545, 295, ptr);

    ctrl_groupbox(dlg, font, "Currently added keys", 10, 10, 315, 235);
    state.pane = create_scroll_pane(dlg, 20, 30, 295, 205);

    ctrl_groupbox(dlg, font, "Keys", 335, 10, 200, 82);
    state.edit_key = ctrl_edit(dlg, font, "<press a key>", 345, 30, 180, 22, 1001, true, false);
    ctrl_button(dlg, font, "Add key", 345, 58, 180, 25, 1002);

    ctrl_groupbox(dlg, font, "Mouse Buttons", 335, 98, 200, 147);
    ctrl_button(dlg, font, "M1 (left click)", 345, 118, 180, 22, 1011);
    ctrl_button(dlg, font, "M2 (right click)", 345, 143, 180, 22, 1012);
    ctrl_button(dlg, font, "M3 (mouse wheel)", 345, 168, 180, 22, 1013);
    ctrl_button(dlg, font, "M4", 345, 193, 180, 22, 1014);
    ctrl_button(dlg, font, "M5", 345, 218, 180, 22, 1015);

    ctrl_button(dlg, font, "OK", 228, 256, 90, 26, 1);

    rebuild_keys_table(&state);
    set_dialog_hwnd(dlg.0 as isize);
    run_modal_loop(parent, dlg);
    set_dialog_hwnd(0);
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
}

fn rebuild_keys_table<F: FnMut(DialogLiveEvent)>(st: &KeysDlgState<'_, F>) {
    clear_children(st.pane);
    let f = st.font;
    for (idx, kp) in st.config.keys.iter().enumerate() {
        let y = 6 + idx as i32 * 28;
        ctrl_label(st.pane, f, &kp.base.name, 8, y + 3, 125, 20);
        ctrl_button(st.pane, f, "Settings", 140, y, 65, 24, 2000 + idx as i32);
        ctrl_button(st.pane, f, "Remove", 210, y, 62, 24, 3000 + idx as i32);
    }
    let ch = 12 + st.config.keys.len() as i32 * 28;
    update_scroll_range(st.pane, 205, ch);
}

unsafe extern "system" fn keys_dlg_proc<F: FnMut(DialogLiveEvent)>(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_APP_DIALOG_KEY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut KeysDlgState<'_, F>;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let raw = wparam.0 as i32;
                let ext = if st.config.enable_modifiers {
                    get_extended_key_code_current(raw)
                } else {
                    crate::command_keys::get_extended_key_code(raw, false, false, false)
                };
                st.last_key = ext;
                set_window_text(st.edit_key, &format!("<{}>", format_extended_code(ext)));
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut KeysDlgState<'_, F>;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    if id == 1 {
                        let _ = DestroyWindow(hwnd);
                    } else if id == 1002 {
                        if st.last_key == -1 {
                            show_info_dialog(hwnd, "Please press a key first.");
                        } else if st.config.keys.iter().any(|k| k.keycode == st.last_key) {
                            show_info_dialog(hwnd, "That key was already added before.\nIt was not added again.");
                        } else {
                            let comps = st.config.get_layout_components();
                            let (px, py) = place_panel(&comps);
                            st.config.keys.push(KeyPanelSettings::new(px, py, st.last_key));
                            rebuild_keys_table(st);
                            if st.live {
                                (st.on_live)(DialogLiveEvent::Reconfigure);
                            }
                        }
                    } else if (1011..=1015).contains(&id) {
                        let btn_num = id - 1010;
                        let ext = -btn_num;
                        if st.config.keys.iter().any(|k| k.keycode == ext) {
                            show_info_dialog(hwnd, &format!("The M{} button was already added before.\nIt was not added again.", btn_num));
                        } else {
                            let comps = st.config.get_layout_components();
                            let (px, py) = place_panel(&comps);
                            st.config.keys.push(KeyPanelSettings::new(px, py, ext));
                            rebuild_keys_table(st);
                            if st.live {
                                (st.on_live)(DialogLiveEvent::Reconfigure);
                            }
                        }
                    } else if (2000..3000).contains(&id) {
                        let idx = (id - 2000) as usize;
                        if let Some(kp) = st.config.keys.get_mut(idx) {
                            let live = st.live;
                            let on_live = &mut st.on_live;
                            show_panel_editor(hwnd, EditorTarget::Key(kp), live, |act| {
                                on_live(DialogLiveEvent::Editor(act));
                            });
                            rebuild_keys_table(st);
                        }
                    } else if (3000..4000).contains(&id) {
                        let idx = (id - 3000) as usize;
                        if idx < st.config.keys.len() {
                            let removed = st.config.keys.remove(idx);
                            rebuild_keys_table(st);
                            if st.live {
                                (st.on_live)(DialogLiveEvent::RemoveKey(removed.keycode));
                                (st.on_live)(DialogLiveEvent::Reconfigure);
                            }
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => { let _ = DestroyWindow(hwnd); LRESULT(0) }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ============================================================================
// LayoutDialog
// ============================================================================

struct LayoutDlgState<'a, F: FnMut(DialogLiveEvent)> {
    config: &'a mut Configuration,
    live: bool,
    on_live: F,
    font: HFONT,
    edit_cell: HWND,
    edit_border: HWND,
    ud_border: HWND,
    panel_pane: HWND,
    graph_pane: HWND,
    suppress_changes: bool,
}

static REG_LAYOUT_DLG: Once = Once::new();

pub fn show_layout_dialog<'a, F>(parent: HWND, config: &'a mut Configuration, live: bool, mut on_live: F)
where
    F: FnMut(DialogLiveEvent),
{
    REG_LAYOUT_DLG.call_once(|| {
        register_dialog_class("KPS_LayoutDialog", layout_dlg_proc::<F>);
    });
    if live {
        on_live(DialogLiveEvent::ShowGrid(true));
    }

    let font = get_ui_font();
    let mut state = LayoutDlgState {
        config,
        live,
        on_live,
        font,
        edit_cell: HWND::default(),
        edit_border: HWND::default(),
        ud_border: HWND::default(),
        panel_pane: HWND::default(),
        graph_pane: HWND::default(),
        suppress_changes: true,
    };
    let ptr = &mut state as *mut LayoutDlgState<'a, F> as isize;
    let dlg = create_modal_window(parent, "KPS_LayoutDialog", "KeysPerSecond", 640, 485, ptr);

    // Size group
    ctrl_groupbox(dlg, font, "Size", 10, 10, 620, 56);
    ctrl_label(dlg, font, "Cell size:", 22, 33, 70, 20);
    let (ec, _) = ctrl_spinner(dlg, font, state.config.layout.cell_size, 4, i32::MAX, 95, 30, 80, 22, 4001);
    state.edit_cell = ec;
    ctrl_label(dlg, font, "Panel border offset:", 220, 33, 120, 20);
    let max_bo = (state.config.layout.cell_size - 4).max(0);
    let (eb, udb) = ctrl_spinner(dlg, font, state.config.layout.border_offset, 0, max_bo, 345, 30, 80, 22, 4002);
    state.edit_border = eb;
    state.ud_border = udb;

    // Panels group
    ctrl_groupbox(dlg, font, "Panels", 10, 72, 620, 225);
    ctrl_label(dlg, font, "Name", 26, 90, 90, 18);
    ctrl_label(dlg, font, "X", 132, 90, 50, 18);
    ctrl_label(dlg, font, "Y", 198, 90, 50, 18);
    ctrl_label(dlg, font, "Width", 264, 90, 50, 18);
    ctrl_label(dlg, font, "Height", 330, 90, 50, 18);
    state.panel_pane = create_scroll_pane(dlg, 20, 110, 600, 145);

    ctrl_button(dlg, font, "Add Maximum", 20, 262, 112, 24, 4101);
    ctrl_button(dlg, font, "Add Average", 138, 262, 112, 24, 4102);
    ctrl_button(dlg, font, "Add KPS", 256, 262, 112, 24, 4103);
    ctrl_button(dlg, font, "Add Total", 374, 262, 112, 24, 4104);
    ctrl_button(dlg, font, "Add Last", 492, 262, 112, 24, 4105);

    // Graphs group
    ctrl_groupbox(dlg, font, "Graphs", 10, 304, 620, 138);
    state.graph_pane = create_scroll_pane(dlg, 20, 324, 600, 80);
    ctrl_button(dlg, font, "Add Line Graph", 195, 410, 120, 24, 4201);
    ctrl_button(dlg, font, "Add Cursor Graph", 325, 410, 120, 24, 4202);

    ctrl_button(dlg, font, "OK", 275, 450, 90, 26, 1);

    rebuild_layout_tables(&mut state);
    state.suppress_changes = false;

    run_modal_loop(parent, dlg);
    if live {
        (state.on_live)(DialogLiveEvent::ShowGrid(false));
    }
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
}

fn format_special_val(v: i32, special: &str) -> String {
    if v == -1 { special.to_string() } else { v.to_string() }
}

fn parse_special_val(s: &str, special: &str, min_val: i32) -> Option<i32> {
    let t = s.trim();
    if t.eq_ignore_ascii_case(special) {
        Some(-1)
    } else if let Ok(n) = t.parse::<i32>() {
        if n >= min_val { Some(n) } else { None }
    } else {
        None
    }
}

fn rebuild_layout_tables<F: FnMut(DialogLiveEvent)>(st: &mut LayoutDlgState<'_, F>) {
    st.suppress_changes = true;
    clear_children(st.panel_pane);
    clear_children(st.graph_pane);
    let f = st.font;

    // Panels = keys + special panels (matching LayoutDialog.java)
    let mut row = 0i32;
    let key_count = st.config.keys.len();
    for (idx, kp) in st.config.keys.iter().enumerate() {
        add_layout_row(st.panel_pane, f, row, &kp.base.name, kp.base.x, kp.base.y, kp.base.width, kp.base.height, 10000 + idx as i32 * 10);
        row += 1;
    }
    for (idx, sp) in st.config.panels.iter().enumerate() {
        let b = sp.base();
        add_layout_row(st.panel_pane, f, row, &b.name, b.x, b.y, b.width, b.height, 10000 + (key_count + idx) as i32 * 10);
        row += 1;
    }
    update_scroll_range(st.panel_pane, 145, 12 + row * 28);

    // Graphs
    for (idx, gp) in st.config.graphs.iter().enumerate() {
        let b = gp.base();
        add_layout_row(st.graph_pane, f, idx as i32, &b.name, b.x, b.y, b.width, b.height, 20000 + idx as i32 * 10);
    }
    update_scroll_range(st.graph_pane, 80, 12 + st.config.graphs.len() as i32 * 28);
    st.suppress_changes = false;
}

fn add_layout_row(
    pane: HWND,
    f: HFONT,
    row: i32,
    name: &str,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    base_id: i32,
) {
    let py = 6 + row * 28;
    ctrl_label(pane, f, name, 6, py + 3, 98, 20);
    let ex = ctrl_edit(pane, f, &format_special_val(x, "end"), 110, py, 58, 22, base_id + 1, false, false);
    let _ = ex;
    let ey = ctrl_edit(pane, f, &format_special_val(y, "end"), 176, py, 58, 22, base_id + 2, false, false);
    let _ = ey;
    let ew = ctrl_edit(pane, f, &format_special_val(w, "max"), 242, py, 58, 22, base_id + 3, false, false);
    let _ = ew;
    let eh = ctrl_edit(pane, f, &format_special_val(h, "max"), 308, py, 58, 22, base_id + 4, false, false);
    let _ = eh;
    ctrl_button(pane, f, "Settings", 374, py, 95, 24, base_id + 5);
    ctrl_button(pane, f, "Remove", 476, py, 95, 24, base_id + 6);
}

unsafe extern "system" fn layout_dlg_proc<F: FnMut(DialogLiveEvent)>(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_NOTIFY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LayoutDlgState<'_, F>;
            if !ptr.is_null() {
                let nm = &*(lparam.0 as *const NMHDR);
                if nm.code == UDN_DELTAPOS {
                    let _ = &*(lparam.0 as *const NMUPDOWN);
                }
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut LayoutDlgState<'_, F>;
            if !ptr.is_null() {
                let st = &mut *ptr;
                if st.suppress_changes {
                    return LRESULT(0);
                }
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                let ctrl_hwnd = HWND(lparam.0 as *mut _);

                if id == 1 && code == BN_CLICKED {
                    let _ = DestroyWindow(hwnd);
                } else if id == 4001 && code == EN_CHANGE {
                    if let Ok(cs) = get_window_text(st.edit_cell).parse::<i32>() {
                        if cs >= 4 {
                            st.config.layout.cell_size = cs;
                            let max_bo = (cs - 4).max(0);
                            windows::Win32::UI::WindowsAndMessaging::SendMessageW(
                                st.ud_border,
                                windows::Win32::UI::Controls::UDM_SETRANGE32,
                                WPARAM(0),
                                LPARAM(max_bo as isize),
                            );
                            if st.config.layout.border_offset > max_bo {
                                st.config.layout.border_offset = max_bo;
                                st.suppress_changes = true;
                                set_window_text(st.edit_border, &max_bo.to_string());
                                st.suppress_changes = false;
                            }
                            if st.live { (st.on_live)(DialogLiveEvent::Reconfigure); }
                        }
                    }
                } else if id == 4002 && code == EN_CHANGE {
                    if let Ok(bo) = get_window_text(st.edit_border).parse::<i32>() {
                        let max_bo = (st.config.layout.cell_size - 4).max(0);
                        if bo >= 0 && bo <= max_bo {
                            st.config.layout.border_offset = bo;
                            if st.live { (st.on_live)(DialogLiveEvent::Reconfigure); }
                        }
                    }
                } else if (4101..=4105).contains(&id) && code == BN_CLICKED {
                    let p = match id {
                        4101 => SpecialPanelSettings::Max(MaxPanelSettings::default()),
                        4102 => SpecialPanelSettings::Avg(AveragePanelSettings::default()),
                        4103 => SpecialPanelSettings::Current(CurrentPanelSettings::default()),
                        4104 => SpecialPanelSettings::Total(TotalPanelSettings::default()),
                        _ => SpecialPanelSettings::Last(LastPanelSettings::default()),
                    };
                    st.config.panels.push(p);
                    rebuild_layout_tables(st);
                    if st.live { (st.on_live)(DialogLiveEvent::Reconfigure); }
                } else if (4201..=4202).contains(&id) && code == BN_CLICKED {
                    let g = if id == 4201 {
                        GraphPanelSettings::Line(LineGraphSettings::default())
                    } else {
                        GraphPanelSettings::Cursor(CursorGraphSettings::default())
                    };
                    st.config.graphs.push(g);
                    rebuild_layout_tables(st);
                    if st.live { (st.on_live)(DialogLiveEvent::Reconfigure); }
                } else if (10000..20000).contains(&id) {
                    let row_idx = ((id - 10000) / 10) as usize;
                    let field = (id - 10000) % 10;
                    let key_len = st.config.keys.len();
                    if code == EN_CHANGE && (1..=4).contains(&field) {
                        let txt = get_window_text(ctrl_hwnd);
                        let base = if row_idx < key_len {
                            Some(&mut st.config.keys[row_idx].base)
                        } else {
                            st.config.panels.get_mut(row_idx - key_len).map(|p| p.base_mut())
                        };
                        if let Some(b) = base {
                            let mut changed = false;
                            match field {
                                1 => if let Some(v) = parse_special_val(&txt, "end", 0) { if !(v == -1 && b.width == -1) { b.x = v; changed = true; } }
                                2 => if let Some(v) = parse_special_val(&txt, "end", 0) { if !(v == -1 && b.height == -1) { b.y = v; changed = true; } }
                                3 => if let Some(v) = parse_special_val(&txt, "max", 1) { if !(v == -1 && b.x == -1) { b.width = v; changed = true; } }
                                4 => if let Some(v) = parse_special_val(&txt, "max", 1) { if !(v == -1 && b.y == -1) { b.height = v; changed = true; } }
                                _ => {}
                            }
                            if changed && st.live { (st.on_live)(DialogLiveEvent::Reconfigure); }
                        }
                    } else if code == BN_CLICKED && field == 5 {
                        let live = st.live;
                        let on_live = &mut st.on_live;
                        if row_idx < key_len {
                            if let Some(kp) = st.config.keys.get_mut(row_idx) {
                                show_panel_editor(hwnd, EditorTarget::Key(kp), live, |act| on_live(DialogLiveEvent::Editor(act)));
                            }
                        } else if let Some(sp) = st.config.panels.get_mut(row_idx - key_len) {
                            show_panel_editor(hwnd, EditorTarget::Special(sp), live, |act| on_live(DialogLiveEvent::Editor(act)));
                        }
                        rebuild_layout_tables(st);
                    } else if code == BN_CLICKED && field == 6 {
                        if row_idx < key_len {
                            let rem = st.config.keys.remove(row_idx);
                            if st.live { (st.on_live)(DialogLiveEvent::RemoveKey(rem.keycode)); }
                        } else if row_idx - key_len < st.config.panels.len() {
                            st.config.panels.remove(row_idx - key_len);
                        }
                        rebuild_layout_tables(st);
                        if st.live { (st.on_live)(DialogLiveEvent::Reconfigure); }
                    }
                } else if (20000..30000).contains(&id) {
                    let row_idx = ((id - 20000) / 10) as usize;
                    let field = (id - 20000) % 10;
                    if code == EN_CHANGE && (1..=4).contains(&field) {
                        let txt = get_window_text(ctrl_hwnd);
                        if let Some(gp) = st.config.graphs.get_mut(row_idx) {
                            let b = gp.base_mut();
                            let mut changed = false;
                            match field {
                                1 => if let Some(v) = parse_special_val(&txt, "end", 0) { if !(v == -1 && b.width == -1) { b.x = v; changed = true; } }
                                2 => if let Some(v) = parse_special_val(&txt, "end", 0) { if !(v == -1 && b.height == -1) { b.y = v; changed = true; } }
                                3 => if let Some(v) = parse_special_val(&txt, "max", 1) { if !(v == -1 && b.x == -1) { b.width = v; changed = true; } }
                                4 => if let Some(v) = parse_special_val(&txt, "max", 1) { if !(v == -1 && b.y == -1) { b.height = v; changed = true; } }
                                _ => {}
                            }
                            if changed && st.live { (st.on_live)(DialogLiveEvent::Reconfigure); }
                        }
                    } else if code == BN_CLICKED && field == 5 {
                        let live = st.live;
                        let on_live = &mut st.on_live;
                        if let Some(gp) = st.config.graphs.get_mut(row_idx) {
                            show_panel_editor(hwnd, EditorTarget::Graph(gp), live, |act| on_live(DialogLiveEvent::Editor(act)));
                            rebuild_layout_tables(st);
                        }
                    } else if code == BN_CLICKED && field == 6 {
                        if row_idx < st.config.graphs.len() {
                            st.config.graphs.remove(row_idx);
                            rebuild_layout_tables(st);
                            if st.live { (st.on_live)(DialogLiveEvent::Reconfigure); }
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => { let _ = DestroyWindow(hwnd); LRESULT(0) }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}
