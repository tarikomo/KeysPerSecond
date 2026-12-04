use std::path::PathBuf;
use std::sync::Once;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateSolidBrush, DeleteObject, FillRect, HFONT, HGDIOBJ,
};
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, ODS_SELECTED};
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, GetWindowLongPtrW, PostQuitMessage, SetWindowLongPtrW,
    BN_CLICKED, BS_OWNERDRAW, CREATESTRUCTW, EN_CHANGE, GWLP_USERDATA, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_DESTROY, WM_DRAWITEM, WS_BORDER, WS_CHILD, WS_TABSTOP, WS_VISIBLE,
};

use crate::command_keys::{
    format_extended_code, get_extended_key_code, IS_ALT_DOWN, IS_CTRL_DOWN,
};
use crate::config::{
    get_default_config_path, parse_config_file, set_default_config_path, CommandSettings,
    Configuration, ThemeColor, ThemeSettings, UpdateRate, APP_VERSION,
};
use crate::hook::{set_dialog_hwnd, WM_APP_DIALOG_KEY};
use crate::ui::editors::LiveAction;
use crate::ui::{
    combo_sel, create_ctrl, create_modal_window, ctrl_button, ctrl_checkbox, ctrl_combo,
    ctrl_edit, ctrl_groupbox, ctrl_label, ctrl_spinner, filter_kps, filter_kps_save,
    filter_stats, get_ui_font, get_window_text, is_checked, open_url, register_dialog_class,
    run_modal_loop, set_checked, set_window_text, show_color_chooser, show_error_dialog,
    show_file_open_dialog, show_file_save_dialog, show_folder_open_dialog, show_info_dialog,
};

pub mod layout_keys;
pub use layout_keys::{show_keys_dialog, show_layout_dialog};

// ============================================================================
// 1. MainDialog (startup configuration)
// ============================================================================

struct MainDlgState {
    config: Configuration,
    accepted: bool,
    font: HFONT,
    chk_overlay: HWND,
    chk_all_keys: HWND,
    chk_all_btns: HWND,
    chk_mods: HWND,
    chk_windowed: HWND,
}

static REG_MAIN_DLG: Once = Once::new();

pub fn show_main_dialog(initial: Configuration) -> Option<Configuration> {
    REG_MAIN_DLG.call_once(|| {
        register_dialog_class("KPS_MainDialog", main_dlg_proc);
    });
    let font = get_ui_font();
    let mut state = MainDlgState {
        config: initial,
        accepted: false,
        font,
        chk_overlay: HWND::default(),
        chk_all_keys: HWND::default(),
        chk_all_btns: HWND::default(),
        chk_mods: HWND::default(),
        chk_windowed: HWND::default(),
    };
    let ptr = &mut state as *mut MainDlgState as isize;
    let dlg = create_modal_window(HWND::default(), "KPS_MainDialog", "KeysPerSecond", 520, 415, ptr);

    let f = font;
    // Left side
    ctrl_groupbox(dlg, f, "Information", 10, 10, 260, 75);
    ctrl_label(
        dlg,
        f,
        "You can also configure everything\nusing the right click menu while the\nprogram is running.",
        20,
        28,
        240,
        50,
    );

    ctrl_groupbox(dlg, f, "Main Configuration", 10, 92, 260, 82);
    ctrl_button(dlg, f, "Configure keys & buttons", 20, 112, 240, 25, 201);
    ctrl_button(dlg, f, "Configure layout, graphs & panels", 20, 142, 240, 25, 202);

    ctrl_groupbox(dlg, f, "Options", 10, 182, 260, 150);
    state.chk_overlay = ctrl_checkbox(dlg, f, "Overlay mode", 20, 202, 240, 22, 211, state.config.overlay);
    state.chk_all_keys = ctrl_checkbox(dlg, f, "Track all keys", 20, 226, 240, 22, 212, state.config.track_all_keys);
    state.chk_all_btns = ctrl_checkbox(dlg, f, "Track all buttons", 20, 250, 240, 22, 213, state.config.track_all_buttons);
    state.chk_mods = ctrl_checkbox(dlg, f, "Key-modifier tracking", 20, 274, 240, 22, 214, state.config.enable_modifiers);
    state.chk_windowed = ctrl_checkbox(dlg, f, "Windowed mode", 20, 298, 240, 22, 215, state.config.windowed);

    // Right side
    ctrl_groupbox(dlg, f, "Configuration", 280, 10, 230, 112);
    ctrl_button(dlg, f, "Load config", 290, 30, 210, 25, 221);
    ctrl_button(dlg, f, "Save config", 290, 60, 210, 25, 222);
    ctrl_button(dlg, f, "Default config", 290, 90, 210, 25, 223);

    ctrl_groupbox(dlg, f, "Settings", 280, 128, 230, 142);
    ctrl_button(dlg, f, "Update rate", 290, 148, 210, 25, 231);
    ctrl_button(dlg, f, "Colours", 290, 178, 210, 25, 232);
    ctrl_button(dlg, f, "Stats saving", 290, 208, 210, 25, 233);
    ctrl_button(dlg, f, "Commands", 290, 238, 210, 25, 234);

    ctrl_groupbox(dlg, f, "Help", 280, 276, 230, 56);
    ctrl_button(dlg, f, "About", 290, 296, 210, 25, 241);

    // Bottom info & OK/Exit
    ctrl_label(dlg, f, &format!("KeysPerSecond {}", APP_VERSION), 12, 342, 180, 20);
    ctrl_button(dlg, f, "Forums", 340, 338, 80, 24, 251);
    ctrl_button(dlg, f, "GitHub", 428, 338, 80, 24, 252);

    ctrl_button(dlg, f, "OK", 170, 374, 85, 28, 1);
    ctrl_button(dlg, f, "Exit", 265, 374, 85, 28, 2);

    run_modal_loop(HWND::default(), dlg);
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
    if state.accepted { Some(state.config) } else { None }
}

unsafe extern "system" fn main_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut MainDlgState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    match id {
                        1 => {
                            if st.config.is_valid() {
                                st.accepted = true;
                                let _ = DestroyWindow(hwnd);
                            } else {
                                show_info_dialog(hwnd, "Please make sure your layout has at least one panel to display.");
                            }
                        }
                        2 => {
                            st.accepted = false;
                            let _ = DestroyWindow(hwnd);
                        }
                        201 => { show_keys_dialog(hwnd, &mut st.config, false, |_| {}); }
                        202 => { show_layout_dialog(hwnd, &mut st.config, false, |_| {}); }
                        211 => st.config.overlay = is_checked(st.chk_overlay),
                        212 => st.config.track_all_keys = is_checked(st.chk_all_keys),
                        213 => st.config.track_all_buttons = is_checked(st.chk_all_btns),
                        214 => st.config.enable_modifiers = is_checked(st.chk_mods),
                        215 => st.config.windowed = is_checked(st.chk_windowed),
                        221 => {
                            if let Some(p) = show_file_open_dialog(hwnd, &filter_kps()) {
                                let name_low = p.to_string_lossy().to_ascii_lowercase();
                                if name_low.ends_with(".kpsconf") || name_low.ends_with(".kpsconf2") {
                                    show_info_dialog(hwnd, "You are trying to load a legacy configuration file.\nPlease convert it using version 8.4 first.");
                                } else {
                                    match parse_config_file(&p) {
                                        Ok(res) => {
                                            st.config = res.config;
                                            set_checked(st.chk_overlay, st.config.overlay);
                                            set_checked(st.chk_all_keys, st.config.track_all_keys);
                                            set_checked(st.chk_all_btns, st.config.track_all_buttons);
                                            set_checked(st.chk_mods, st.config.enable_modifiers);
                                            set_checked(st.chk_windowed, st.config.windowed);
                                            if res.default_used {
                                                show_info_dialog(hwnd, "Configuration succesfully loaded but some default values were used.");
                                            } else {
                                                show_info_dialog(hwnd, "Configuration succesfully loaded.");
                                            }
                                        }
                                        Err(e) => show_error_dialog(hwnd, &format!("Failed to load the config!\nCause: {}", e)),
                                    }
                                }
                            }
                        }
                        222 => {
                            if let Some(p) = show_file_save_dialog(hwnd, &filter_kps_save(), "kps", "config") {
                                match st.config.save_to_file(&p, false, None) {
                                    Ok(_) => show_info_dialog(hwnd, "Configuration succesfully saved"),
                                    Err(e) => show_error_dialog(hwnd, &format!("Failed to save the config!\nCause: {}", e)),
                                }
                            }
                        }
                        223 => show_default_config_dialog(hwnd),
                        231 => show_update_rate_dialog(hwnd, &mut st.config),
                        232 => { show_color_dialog(hwnd, &mut st.config.theme, false, |_| {}); }
                        233 => { let _ = show_stats_saving_dialog(hwnd, &mut st.config.stats_saving); }
                        234 => show_command_keys_dialog(hwnd, &mut st.config.commands),
                        241 => show_about_dialog(hwnd),
                        251 => open_url("https://osu.ppy.sh/community/forums/topics/552405"),
                        252 => open_url("https://github.com/RoanH/KeysPerSecond"),
                        _ => {}
                    }
                }
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

// ============================================================================
// 2. ColorDialog
// ============================================================================

struct ColorDlgState<'a, F: FnMut(LiveAction)> {
    theme: &'a mut ThemeSettings,
    live: bool,
    on_live: F,
    orig_custom: bool,
    orig_fg: ThemeColor,
    orig_bg: ThemeColor,
    saved: bool,
    chk_custom: HWND,
    btn_fg: HWND,
    btn_bg: HWND,
    edit_fg_op: HWND,
    edit_bg_op: HWND,
}

static REG_COLOR_DLG: Once = Once::new();

pub fn show_color_dialog<'a, F>(parent: HWND, theme: &'a mut ThemeSettings, live: bool, on_live: F)
where
    F: FnMut(LiveAction),
{
    REG_COLOR_DLG.call_once(|| {
        register_dialog_class("KPS_ColorDialog", color_dlg_proc::<F>);
    });
    let font = get_ui_font();
    let orig_custom = theme.custom_colors;
    let orig_fg = theme.foreground;
    let orig_bg = theme.background;
    let mut state = ColorDlgState {
        theme,
        live,
        on_live,
        orig_custom,
        orig_fg,
        orig_bg,
        saved: false,
        chk_custom: HWND::default(),
        btn_fg: HWND::default(),
        btn_bg: HWND::default(),
        edit_fg_op: HWND::default(),
        edit_bg_op: HWND::default(),
    };
    let ptr = &mut state as *mut ColorDlgState<'a, F> as isize;
    let dlg = create_modal_window(parent, "KPS_ColorDialog", "KeysPerSecond", 340, 210, ptr);

    state.chk_custom = ctrl_checkbox(dlg, font, "Enable custom colours", 14, 14, 220, 22, 301, state.theme.custom_colors);

    ctrl_label(dlg, font, "Foreground colour:", 14, 50, 120, 20);
    state.btn_fg = create_ctrl(dlg, font, "BUTTON", "", WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | WS_BORDER.0 | BS_OWNERDRAW as u32, 0, 140, 47, 50, 24, 302);
    ctrl_label(dlg, font, "Opacity (%):", 200, 50, 68, 20);
    let (efg, _) = ctrl_spinner(dlg, font, (state.theme.foreground.alpha * 100.0).round() as i32, 0, 100, 272, 47, 52, 24, 304);
    state.edit_fg_op = efg;

    ctrl_label(dlg, font, "Background colour:", 14, 88, 120, 20);
    state.btn_bg = create_ctrl(dlg, font, "BUTTON", "", WS_CHILD.0 | WS_VISIBLE.0 | WS_TABSTOP.0 | WS_BORDER.0 | BS_OWNERDRAW as u32, 0, 140, 85, 50, 24, 303);
    ctrl_label(dlg, font, "Opacity (%):", 200, 88, 68, 20);
    let (ebg, _) = ctrl_spinner(dlg, font, (state.theme.background.alpha * 100.0).round() as i32, 0, 100, 272, 85, 52, 24, 305);
    state.edit_bg_op = ebg;

    ctrl_button(dlg, font, "Save", 75, 145, 85, 26, 1);
    ctrl_button(dlg, font, "Cancel", 175, 145, 85, 26, 2);

    run_modal_loop(parent, dlg);
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
    if !state.saved {
        state.theme.custom_colors = orig_custom;
        state.theme.foreground = orig_fg;
        state.theme.background = orig_bg;
        if live {
            (state.on_live)(LiveAction::Reconfigure);
        }
    }
}

unsafe extern "system" fn color_dlg_proc<F: FnMut(LiveAction)>(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_DRAWITEM => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ColorDlgState<'_, F>;
            if !ptr.is_null() {
                let st = &*ptr;
                let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
                let cr = if dis.CtlID == 302 {
                    st.theme.foreground.to_colorref()
                } else {
                    st.theme.background.to_colorref()
                };
                let brush = CreateSolidBrush(COLORREF(cr));
                FillRect(dis.hDC, &dis.rcItem, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
                if (dis.itemState.0 & ODS_SELECTED.0) != 0 {
                    let rc = RECT { left: dis.rcItem.left, top: dis.rcItem.top, right: dis.rcItem.right, bottom: dis.rcItem.bottom };
                    let _ = windows::Win32::Graphics::Gdi::DrawFocusRect(dis.hDC, &rc);
                }
            }
            LRESULT(1)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut ColorDlgState<'_, F>;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                match id {
                    1 if code == BN_CLICKED => { st.saved = true; let _ = DestroyWindow(hwnd); }
                    2 if code == BN_CLICKED => { let _ = DestroyWindow(hwnd); }
                    301 if code == BN_CLICKED => {
                        st.theme.custom_colors = is_checked(st.chk_custom);
                        if st.live { (st.on_live)(LiveAction::Reconfigure); }
                    }
                    302 if code == BN_CLICKED => {
                        if let Some(cr) = show_color_chooser(hwnd, st.theme.foreground.to_colorref()) {
                            st.theme.foreground = ThemeColor::from_colorref(cr, st.theme.foreground.alpha);
                            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(st.btn_fg, None, true);
                            if st.live { (st.on_live)(LiveAction::Reconfigure); }
                        }
                    }
                    303 if code == BN_CLICKED => {
                        if let Some(cr) = show_color_chooser(hwnd, st.theme.background.to_colorref()) {
                            st.theme.background = ThemeColor::from_colorref(cr, st.theme.background.alpha);
                            let _ = windows::Win32::Graphics::Gdi::InvalidateRect(st.btn_bg, None, true);
                            if st.live { (st.on_live)(LiveAction::Reconfigure); }
                        }
                    }
                    304 if code == EN_CHANGE => {
                        if let Ok(v) = get_window_text(st.edit_fg_op).parse::<f32>() {
                            st.theme.foreground.alpha = (v / 100.0).clamp(0.0, 1.0);
                            if st.live { (st.on_live)(LiveAction::Reconfigure); }
                        }
                    }
                    305 if code == EN_CHANGE => {
                        if let Ok(v) = get_window_text(st.edit_bg_op).parse::<f32>() {
                            st.theme.background.alpha = (v / 100.0).clamp(0.0, 1.0);
                            if st.live { (st.on_live)(LiveAction::Reconfigure); }
                        }
                    }
                    _ => {}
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
// 3. UpdateRateDialog
// ============================================================================

struct RateDlgState<'a> {
    config: &'a mut Configuration,
    cb: HWND,
}

static REG_RATE_DLG: Once = Once::new();

pub fn show_update_rate_dialog(parent: HWND, config: &mut Configuration) {
    REG_RATE_DLG.call_once(|| {
        register_dialog_class("KPS_RateDialog", rate_dlg_proc);
    });
    let font = get_ui_font();
    let mut state = RateDlgState { config, cb: HWND::default() };
    let ptr = &mut state as *mut RateDlgState<'_> as isize;
    let dlg = create_modal_window(parent, "KPS_RateDialog", "KeysPerSecond", 280, 120, ptr);

    ctrl_label(dlg, font, "Update rate:", 14, 20, 85, 20);
    let names: Vec<String> = UpdateRate::ALL.iter().map(|r| r.display_name()).collect();
    let refs: Vec<&str> = names.iter().map(|s| s.as_str()).collect();
    let sel = UpdateRate::ALL.iter().position(|&r| r == state.config.update_rate).unwrap_or(5);
    state.cb = ctrl_combo(dlg, font, &refs, sel, 105, 17, 155, 24, 401);

    ctrl_button(dlg, font, "Save", 45, 70, 85, 26, 1);
    ctrl_button(dlg, font, "Cancel", 145, 70, 85, 26, 2);

    run_modal_loop(parent, dlg);
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
}

unsafe extern "system" fn rate_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut RateDlgState<'_>;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    if id == 1 {
                        let sel = combo_sel(st.cb);
                        if let Some(&r) = UpdateRate::ALL.get(sel) {
                            st.config.update_rate = r;
                        }
                        let _ = DestroyWindow(hwnd);
                    } else if id == 2 {
                        let _ = DestroyWindow(hwnd);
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
// 4. DefaultConfigDialog
// ============================================================================

struct DefCfgDlgState {
    edit: HWND,
}

static REG_DEFCFG_DLG: Once = Once::new();

pub fn show_default_config_dialog(parent: HWND) {
    REG_DEFCFG_DLG.call_once(|| {
        register_dialog_class("KPS_DefCfgDialog", defcfg_dlg_proc);
    });
    let font = get_ui_font();
    let cur = get_default_config_path()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut state = DefCfgDlgState { edit: HWND::default() };
    let ptr = &mut state as *mut DefCfgDlgState as isize;
    let dlg = create_modal_window(parent, "KPS_DefCfgDialog", "KeysPerSecond", 450, 125, ptr);

    ctrl_label(dlg, font, "Config:", 14, 22, 50, 20);
    state.edit = ctrl_edit(dlg, font, &cur, 70, 19, 285, 22, 501, false, false);
    ctrl_button(dlg, font, "Select", 365, 18, 70, 24, 502);

    ctrl_button(dlg, font, "Save", 35, 72, 95, 26, 1);
    ctrl_button(dlg, font, "Remove Default Config", 145, 72, 160, 26, 3);
    ctrl_button(dlg, font, "Cancel", 320, 72, 95, 26, 2);

    run_modal_loop(parent, dlg);
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
}

unsafe extern "system" fn defcfg_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DefCfgDlgState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    match id {
                        502 => {
                            if let Some(p) = show_file_open_dialog(hwnd, &filter_kps_save()) {
                                set_window_text(st.edit, &p.to_string_lossy());
                            }
                        }
                        1 => {
                            let txt = get_window_text(st.edit);
                            if let Err(e) = set_default_config_path(Some(PathBuf::from(txt).as_path())) {
                                show_error_dialog(hwnd, &format!("Failed to save default config, cause: {}", e));
                            }
                            let _ = DestroyWindow(hwnd);
                        }
                        3 => {
                            if let Err(e) = set_default_config_path(None) {
                                show_error_dialog(hwnd, &format!("Failed to save default config, cause: {}", e));
                            }
                            let _ = DestroyWindow(hwnd);
                        }
                        2 => { let _ = DestroyWindow(hwnd); }
                        _ => {}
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
// 5. AboutDialog
// ============================================================================

static REG_ABOUT_DLG: Once = Once::new();

pub fn show_about_dialog(parent: HWND) {
    REG_ABOUT_DLG.call_once(|| {
        register_dialog_class("KPS_AboutDialog", about_dlg_proc);
    });
    let font = get_ui_font();
    let dlg = create_modal_window(parent, "KPS_AboutDialog", "KeysPerSecond", 380, 210, 0);

    ctrl_label(dlg, font, &format!("KeysPerSecond {} (Rust port)", APP_VERSION), 16, 14, 340, 20);
    ctrl_label(
        dlg,
        font,
        "KeysPerSecond is an open source input statistics displayer\noriginally created by Roan Hofland, licensed under GNU GPLv3.",
        16,
        40,
        348,
        38,
    );
    ctrl_button(dlg, font, "GitHub (Original)", 16, 90, 110, 25, 601);
    ctrl_button(dlg, font, "Issues", 134, 90, 100, 25, 602);
    ctrl_button(dlg, font, "Releases", 242, 90, 110, 25, 603);
    ctrl_label(dlg, font, "Contact: roan@roanh.dev", 16, 128, 250, 20);
    ctrl_button(dlg, font, "OK", 145, 162, 90, 26, 1);

    run_modal_loop(parent, dlg);
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
}

unsafe extern "system" fn about_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = (wparam.0 & 0xFFFF) as i32;
            let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
            if code == BN_CLICKED {
                match id {
                    1 => { let _ = DestroyWindow(hwnd); }
                    601 => open_url("https://github.com/RoanH/KeysPerSecond"),
                    602 => open_url("https://github.com/RoanH/KeysPerSecond/issues"),
                    603 => open_url("https://github.com/RoanH/KeysPerSecond/releases"),
                    _ => {}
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
// 6. StatsSavingDialog
// ============================================================================

struct StatsDlgState<'a> {
    cfg: &'a mut crate::config::StatsSavingSettings,
    saved: bool,
    chk_exit: HWND,
    chk_launch: HWND,
    edit_file: HWND,
    btn_file: HWND,
    chk_auto: HWND,
    edit_dest: HWND,
    btn_dest: HWND,
    edit_interval: HWND,
    cb_unit: HWND,
    edit_fmt: HWND,
    btn_help: HWND,
}

static REG_STATS_DLG: Once = Once::new();

pub fn show_stats_saving_dialog(parent: HWND, cfg: &mut crate::config::StatsSavingSettings) -> bool {
    REG_STATS_DLG.call_once(|| {
        register_dialog_class("KPS_StatsSavingDialog", stats_dlg_proc);
    });
    let font = get_ui_font();
    let mut state = StatsDlgState {
        cfg,
        saved: false,
        chk_exit: HWND::default(),
        chk_launch: HWND::default(),
        edit_file: HWND::default(),
        btn_file: HWND::default(),
        chk_auto: HWND::default(),
        edit_dest: HWND::default(),
        btn_dest: HWND::default(),
        edit_interval: HWND::default(),
        cb_unit: HWND::default(),
        edit_fmt: HWND::default(),
        btn_help: HWND::default(),
    };
    let ptr = &mut state as *mut StatsDlgState<'_> as isize;
    let dlg = create_modal_window(parent, "KPS_StatsSavingDialog", "KeysPerSecond", 460, 325, ptr);

    ctrl_groupbox(dlg, font, "Save on exit", 10, 10, 440, 105);
    state.chk_exit = ctrl_checkbox(dlg, font, "Save statistics to a file on exit", 22, 30, 300, 22, 701, state.cfg.save_on_exit);
    state.chk_launch = ctrl_checkbox(dlg, font, "Load saved statistics from a file on launch", 22, 54, 300, 22, 702, state.cfg.load_on_launch);
    ctrl_label(dlg, font, "Save location:", 22, 82, 85, 20);
    state.edit_file = ctrl_edit(dlg, font, &state.cfg.save_file, 112, 79, 250, 22, 703, false, false);
    state.btn_file = ctrl_button(dlg, font, "Select", 370, 78, 68, 24, 704);

    ctrl_groupbox(dlg, font, "Periodic saving", 10, 122, 440, 145);
    state.chk_auto = ctrl_checkbox(dlg, font, "Periodically save the statistics so far to a file", 22, 142, 340, 22, 705, state.cfg.auto_save);
    ctrl_label(dlg, font, "Save location:", 22, 170, 85, 20);
    state.edit_dest = ctrl_edit(dlg, font, &state.cfg.auto_destination, 112, 167, 250, 22, 706, false, false);
    state.btn_dest = ctrl_button(dlg, font, "Select", 370, 166, 68, 24, 707);

    let (unit_idx, init_val) = best_unit(state.cfg.auto_interval);
    ctrl_label(dlg, font, "Save interval:", 22, 200, 85, 20);
    let (ei, _) = ctrl_spinner(dlg, font, init_val as i32, 1, i32::MAX, 112, 197, 130, 22, 708);
    state.edit_interval = ei;
    state.cb_unit = ctrl_combo(dlg, font, &["Hours", "Minutes", "Seconds", "Milliseconds"], unit_idx, 250, 197, 112, 22, 709);

    ctrl_label(dlg, font, "Save format:", 22, 230, 85, 20);
    state.edit_fmt = ctrl_edit(dlg, font, &state.cfg.auto_format, 112, 227, 250, 22, 710, false, false);
    state.btn_help = ctrl_button(dlg, font, "Help", 370, 226, 68, 24, 711);

    ctrl_button(dlg, font, "Save", 130, 282, 90, 26, 1);
    ctrl_button(dlg, font, "Cancel", 240, 282, 90, 26, 2);

    sync_stats_enable(&state);
    run_modal_loop(parent, dlg);
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
    state.saved
}

fn best_unit(ms: i64) -> (usize, i64) {
    let units = [3_600_000i64, 60_000, 1_000, 1];
    for (idx, &u) in units.iter().enumerate() {
        if ms % u == 0 {
            return (idx, ms / u);
        }
    }
    (3, ms)
}

fn sync_stats_enable(st: &StatsDlgState<'_>) {
    unsafe {
        let exit_en = is_checked(st.chk_exit) || is_checked(st.chk_launch);
        let _ = EnableWindow(st.edit_file, exit_en);
        let _ = EnableWindow(st.btn_file, exit_en);
        let auto_en = is_checked(st.chk_auto);
        let _ = EnableWindow(st.edit_dest, auto_en);
        let _ = EnableWindow(st.btn_dest, auto_en);
        let _ = EnableWindow(st.edit_interval, auto_en);
        let _ = EnableWindow(st.cb_unit, auto_en);
        let _ = EnableWindow(st.edit_fmt, auto_en);
        let _ = EnableWindow(st.btn_help, auto_en);
    }
}

unsafe extern "system" fn stats_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut StatsDlgState<'_>;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    match id {
                        701 | 702 | 705 => sync_stats_enable(st),
                        704 => {
                            if let Some(p) = show_file_save_dialog(hwnd, &filter_stats(), "kpsstats", "stats") {
                                set_window_text(st.edit_file, &p.to_string_lossy());
                            }
                        }
                        707 => {
                            if let Some(p) = show_folder_open_dialog(hwnd) {
                                set_window_text(st.edit_dest, &p.to_string_lossy());
                            }
                        }
                        711 => {
                            show_info_dialog(
                                hwnd,
                                "The format uses Java DateTimeFormatter syntax:\n\
                                yyyy: year, MM: month, dd: day\n\
                                HH: hour (00-23), mm: minute, ss: second\n\
                                Text inside single quotes '...' is treated literally.",
                            );
                        }
                        1 => {
                            st.cfg.save_on_exit = is_checked(st.chk_exit);
                            st.cfg.load_on_launch = is_checked(st.chk_launch);
                            st.cfg.save_file = get_window_text(st.edit_file);
                            st.cfg.auto_save = is_checked(st.chk_auto);
                            st.cfg.auto_destination = get_window_text(st.edit_dest);
                            st.cfg.auto_format = get_window_text(st.edit_fmt);
                            let val = get_window_text(st.edit_interval).parse::<i64>().unwrap_or(1).max(1);
                            let mult = [3_600_000i64, 60_000, 1_000, 1][combo_sel(st.cb_unit).min(3)];
                            st.cfg.auto_interval = val.saturating_mul(mult);
                            st.saved = true;
                            let _ = DestroyWindow(hwnd);
                        }
                        2 => { let _ = DestroyWindow(hwnd); }
                        _ => {}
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
// 7. CommandKeysDialog
// ============================================================================

struct CmdDlgState<'a> {
    cmds: &'a mut CommandSettings,
    btns: [HWND; 6],
}

static REG_CMD_DLG: Once = Once::new();
static REG_CMD_KEY_DLG: Once = Once::new();

pub fn show_command_keys_dialog(parent: HWND, cmds: &mut CommandSettings) {
    REG_CMD_DLG.call_once(|| {
        register_dialog_class("KPS_CmdDialog", cmd_dlg_proc);
    });
    let font = get_ui_font();
    let mut state = CmdDlgState { cmds, btns: [HWND::default(); 6] };
    let ptr = &mut state as *mut CmdDlgState<'_> as isize;
    let dlg = create_modal_window(parent, "KPS_CmdDialog", "KeysPerSecond", 340, 235, ptr);

    let labels = [
        "Reset stats:",
        "Exit the program:",
        "Reset totals:",
        "Show/hide GUI:",
        "Pause/Resume:",
        "Reload config:",
    ];
    let vals = [
        state.cmds.reset_stats,
        state.cmds.exit,
        state.cmds.reset_totals,
        state.cmds.hide,
        state.cmds.pause,
        state.cmds.reload,
    ];
    for i in 0..6 {
        let y = 14 + i as i32 * 30;
        ctrl_label(dlg, font, labels[i], 14, y + 3, 120, 20);
        let txt = vals[i].map(format_extended_code).unwrap_or_else(|| "Unbound".to_string());
        state.btns[i] = ctrl_button(dlg, font, &txt, 140, y, 185, 24, 800 + i as i32);
    }
    ctrl_button(dlg, font, "OK", 125, 198, 90, 26, 1);

    run_modal_loop(parent, dlg);
    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
}

unsafe extern "system" fn cmd_dlg_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut CmdDlgState<'_>;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    if id == 1 {
                        let _ = DestroyWindow(hwnd);
                    } else if (800..806).contains(&id) {
                        let idx = (id - 800) as usize;
                        let target = match idx {
                            0 => &mut st.cmds.reset_stats,
                            1 => &mut st.cmds.exit,
                            2 => &mut st.cmds.reset_totals,
                            3 => &mut st.cmds.hide,
                            4 => &mut st.cmds.pause,
                            _ => &mut st.cmds.reload,
                        };
                        ask_for_new_key(hwnd, target);
                        let txt = target.map(format_extended_code).unwrap_or_else(|| "Unbound".to_string());
                        set_window_text(st.btns[idx], &txt);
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

struct AskKeyState {
    edit: HWND,
    last_key: i32,
    result: Option<Option<i32>>, // Some(Some(k)) = Save, Some(None) = Unbind, None = Cancel
}

fn ask_for_new_key(parent: HWND, target: &mut Option<i32>) {
    REG_CMD_KEY_DLG.call_once(|| {
        register_dialog_class("KPS_AskKeyDialog", ask_key_proc);
    });
    let font = get_ui_font();
    let init_txt = target.map(format_extended_code).unwrap_or_else(|| "Unbound".to_string());
    let mut state = AskKeyState {
        edit: HWND::default(),
        last_key: -1,
        result: None,
    };
    let ptr = &mut state as *mut AskKeyState as isize;
    let dlg = create_modal_window(parent, "KPS_AskKeyDialog", "KeysPerSecond", 300, 115, ptr);
    state.edit = ctrl_edit(dlg, font, &init_txt, 14, 16, 272, 24, 901, true, false);
    ctrl_button(dlg, font, "Save", 14, 60, 80, 26, 1);
    ctrl_button(dlg, font, "Unbind", 110, 60, 80, 26, 3);
    ctrl_button(dlg, font, "Cancel", 206, 60, 80, 26, 2);

    set_dialog_hwnd(dlg.0 as isize);
    run_modal_loop(parent, dlg);
    set_dialog_hwnd(0);

    unsafe { let _ = DeleteObject(HGDIOBJ(font.0)); }
    if let Some(res) = state.result {
        *target = res;
    }
}

unsafe extern "system" fn ask_key_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_CREATE => {
            let cs = &*(lparam.0 as *const CREATESTRUCTW);
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            LRESULT(0)
        }
        WM_APP_DIALOG_KEY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AskKeyState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let raw = wparam.0 as i32;
                let ctrl = IS_CTRL_DOWN.load(std::sync::atomic::Ordering::SeqCst);
                let alt = IS_ALT_DOWN.load(std::sync::atomic::Ordering::SeqCst);
                let ext = get_extended_key_code(raw, false, ctrl, alt);
                st.last_key = ext;
                set_window_text(st.edit, &format_extended_code(ext));
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AskKeyState;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                if code == BN_CLICKED {
                    match id {
                        1 => {
                            if st.last_key != -1 {
                                st.result = Some(Some(st.last_key));
                            }
                            let _ = DestroyWindow(hwnd);
                        }
                        3 => {
                            st.result = Some(None);
                            let _ = DestroyWindow(hwnd);
                        }
                        2 => { let _ = DestroyWindow(hwnd); }
                        _ => {}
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
