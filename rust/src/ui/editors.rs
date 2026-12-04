use std::sync::Once;

use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{DeleteObject, HFONT, HGDIOBJ};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DestroyWindow, GetWindowLongPtrW, PostQuitMessage, SetWindowLongPtrW,
    BN_CLICKED, CBN_SELCHANGE, CREATESTRUCTW, EN_CHANGE, GWLP_USERDATA, WM_CLOSE, WM_COMMAND,
    WM_CREATE, WM_DESTROY,
};

use crate::config::{
    get_screens, GraphPanelSettings, KeyPanelSettings, RenderingMode, ScreenInfo,
    SpecialPanelSettings,
};
use crate::ui::{
    combo_sel, create_modal_window, ctrl_button, ctrl_checkbox, ctrl_combo, ctrl_edit,
    ctrl_groupbox, ctrl_label, ctrl_spinner, get_ui_font, get_window_text, is_checked,
    register_dialog_class, run_modal_loop,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveAction {
    Repaint,
    ResetPanels,
    ResetGraphs,
    Reconfigure,
}

pub enum EditorTarget<'a> {
    Special(&'a mut SpecialPanelSettings),
    Key(&'a mut KeyPanelSettings),
    Graph(&'a mut GraphPanelSettings),
}

struct EditorState<'a, F: FnMut(LiveAction)> {
    target: EditorTarget<'a>,
    live: bool,
    on_live: F,
    font: HFONT,
    screens: Vec<ScreenInfo>,
    edit_name: HWND,
    cb_mode: HWND,
    chk_visible: HWND,
    cb_precision: HWND,
    edit_units: HWND,
    chk_millis: HWND,
    edit_backlog: HWND,
    edit_max: HWND,
    chk_avg: HWND,
    cb_display: HWND,
}

const ID_OK: i32 = 100;
const ID_NAME: i32 = 101;
const ID_MODE: i32 = 102;
const ID_VISIBLE: i32 = 103;
const ID_PRECISION: i32 = 104;
const ID_UNITS: i32 = 105;
const ID_MILLIS: i32 = 106;
const ID_BACKLOG: i32 = 107;
const ID_MAX: i32 = 108;
const ID_SHOW_AVG: i32 = 109;
const ID_DISPLAY: i32 = 110;

static REG_EDITOR: Once = Once::new();

pub fn show_panel_editor<'a, F>(parent: HWND, target: EditorTarget<'a>, live: bool, on_live: F)
where
    F: FnMut(LiveAction),
{
    REG_EDITOR.call_once(|| {
        register_dialog_class("KPS_PanelEditor", editor_wnd_proc::<F>);
    });

    let font = get_ui_font();
    let screens = get_screens();
    let height = match &target {
        EditorTarget::Special(SpecialPanelSettings::Max(_))
        | EditorTarget::Special(SpecialPanelSettings::Current(_))
        | EditorTarget::Special(SpecialPanelSettings::Total(_)) => 165,
        EditorTarget::Special(SpecialPanelSettings::Avg(_)) => 195,
        EditorTarget::Special(SpecialPanelSettings::Last(_)) => 225,
        EditorTarget::Key(_) => 195,
        EditorTarget::Graph(GraphPanelSettings::Line(_)) => 195,
        EditorTarget::Graph(GraphPanelSettings::Cursor(_)) => 165,
    };

    let mut state = EditorState {
        target,
        live,
        on_live,
        font,
        screens,
        edit_name: HWND::default(),
        cb_mode: HWND::default(),
        chk_visible: HWND::default(),
        cb_precision: HWND::default(),
        edit_units: HWND::default(),
        chk_millis: HWND::default(),
        edit_backlog: HWND::default(),
        edit_max: HWND::default(),
        chk_avg: HWND::default(),
        cb_display: HWND::default(),
    };

    let ptr = &mut state as *mut EditorState<'a, F> as isize;
    let dlg = create_modal_window(parent, "KPS_PanelEditor", "KeysPerSecond", 360, height, ptr);
    build_editor_controls(dlg, &mut state);
    run_modal_loop(parent, dlg);
    unsafe {
        let _ = DeleteObject(HGDIOBJ(font.0));
    }
}

fn build_editor_controls<F: FnMut(LiveAction)>(hwnd: HWND, st: &mut EditorState<'_, F>) {
    let f = st.font;
    let is_graph = matches!(st.target, EditorTarget::Graph(_));
    let gb_title = if is_graph { "Graph Settings" } else { "Panel Specific Settings" };

    let gb_h = match &st.target {
        EditorTarget::Special(SpecialPanelSettings::Max(_))
        | EditorTarget::Special(SpecialPanelSettings::Current(_))
        | EditorTarget::Special(SpecialPanelSettings::Total(_)) => 105,
        EditorTarget::Special(SpecialPanelSettings::Avg(_)) => 135,
        EditorTarget::Special(SpecialPanelSettings::Last(_)) => 165,
        EditorTarget::Key(_) => 135,
        EditorTarget::Graph(GraphPanelSettings::Line(_)) => 135,
        EditorTarget::Graph(GraphPanelSettings::Cursor(_)) => 105,
    };
    ctrl_groupbox(hwnd, f, gb_title, 10, 10, 340, gb_h);

    let mode_names: Vec<&str> = RenderingMode::ALL.iter().map(|m| m.display_name()).collect();
    let mode_idx = |m: RenderingMode| RenderingMode::ALL.iter().position(|&x| x == m).unwrap_or(6);

    match &st.target {
        EditorTarget::Special(sp) => {
            let base = sp.base();
            ctrl_label(hwnd, f, "Name:", 22, 34, 110, 20);
            st.edit_name = ctrl_edit(hwnd, f, &base.name, 140, 31, 195, 22, ID_NAME, false, false);
            ctrl_label(hwnd, f, "Mode:", 22, 64, 110, 20);
            st.cb_mode = ctrl_combo(hwnd, f, &mode_names, mode_idx(sp.mode()), 140, 61, 195, 22, ID_MODE);

            match sp {
                SpecialPanelSettings::Avg(avg) => {
                    ctrl_label(hwnd, f, "Precision:", 22, 94, 110, 20);
                    let opts = ["0 (0)", "1 (0.0)", "2 (0.00)", "3 (0.000)"];
                    st.cb_precision = ctrl_combo(hwnd, f, &opts, avg.precision.clamp(0, 3) as usize, 140, 91, 195, 22, ID_PRECISION);
                }
                SpecialPanelSettings::Last(last) => {
                    ctrl_label(hwnd, f, "Time units:", 22, 94, 110, 20);
                    let (eu, _) = ctrl_spinner(hwnd, f, last.units, 1, 4, 140, 91, 195, 22, ID_UNITS);
                    st.edit_units = eu;
                    ctrl_label(hwnd, f, "Show milliseconds:", 22, 124, 110, 20);
                    st.chk_millis = ctrl_checkbox(hwnd, f, "", 140, 122, 195, 22, ID_MILLIS, last.show_millis);
                }
                _ => {}
            }
        }
        EditorTarget::Key(kp) => {
            ctrl_label(hwnd, f, "Name:", 22, 34, 110, 20);
            st.edit_name = ctrl_edit(hwnd, f, &kp.base.name, 140, 31, 195, 22, ID_NAME, false, false);
            ctrl_label(hwnd, f, "Mode:", 22, 64, 110, 20);
            st.cb_mode = ctrl_combo(hwnd, f, &mode_names, mode_idx(kp.mode), 140, 61, 195, 22, ID_MODE);
            ctrl_label(hwnd, f, "Visible:", 22, 94, 110, 20);
            st.chk_visible = ctrl_checkbox(hwnd, f, "(invisible keys only track input)", 140, 92, 195, 22, ID_VISIBLE, kp.visible);
        }
        EditorTarget::Graph(GraphPanelSettings::Line(lg)) => {
            ctrl_label(hwnd, f, "Backlog (milliseconds):", 22, 34, 130, 20);
            let (eb, _) = ctrl_spinner(hwnd, f, lg.backlog, 2, i32::MAX, 160, 31, 175, 22, ID_BACKLOG);
            st.edit_backlog = eb;
            ctrl_label(hwnd, f, "Maximum (Y cap):", 22, 64, 130, 20);
            let (em, _) = ctrl_spinner(hwnd, f, lg.max_value, 1, i32::MAX, 160, 61, 175, 22, ID_MAX);
            st.edit_max = em;
            ctrl_label(hwnd, f, "Show average:", 22, 94, 130, 20);
            st.chk_avg = ctrl_checkbox(hwnd, f, "", 160, 92, 175, 22, ID_SHOW_AVG, lg.show_avg);
        }
        EditorTarget::Graph(GraphPanelSettings::Cursor(cg)) => {
            ctrl_label(hwnd, f, "Display:", 22, 34, 110, 20);
            let labels: Vec<String> = st
                .screens
                .iter()
                .map(|s| format!("{} ({}x{})", s.id, s.width, s.height))
                .collect();
            let label_refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
            let sel = st.screens.iter().position(|s| s.id == cg.display).unwrap_or(0);
            st.cb_display = ctrl_combo(hwnd, f, &label_refs, sel, 140, 31, 195, 22, ID_DISPLAY);

            ctrl_label(hwnd, f, "Backlog (milliseconds):", 22, 64, 130, 20);
            let (eb, _) = ctrl_spinner(hwnd, f, cg.backlog, 0, i32::MAX, 160, 61, 175, 22, ID_BACKLOG);
            st.edit_backlog = eb;
        }
    }

    ctrl_button(hwnd, f, "OK", 140, gb_h + 20, 80, 26, ID_OK);
}

unsafe extern "system" fn editor_wnd_proc<F: FnMut(LiveAction)>(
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
        WM_COMMAND => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut EditorState<'_, F>;
            if !ptr.is_null() {
                let st = &mut *ptr;
                let id = (wparam.0 & 0xFFFF) as i32;
                let code = ((wparam.0 >> 16) & 0xFFFF) as u32;
                match id {
                    ID_OK if code == BN_CLICKED => {
                        let _ = DestroyWindow(hwnd);
                    }
                    ID_NAME if code == EN_CHANGE => {
                        let txt = get_window_text(st.edit_name);
                        match &mut st.target {
                            EditorTarget::Special(sp) => sp.base_mut().name = txt,
                            EditorTarget::Key(kp) => kp.base.name = txt,
                            EditorTarget::Graph(gp) => gp.base_mut().name = txt,
                        }
                        if st.live { (st.on_live)(LiveAction::ResetPanels); }
                    }
                    ID_MODE if code == CBN_SELCHANGE => {
                        let sel = combo_sel(st.cb_mode);
                        if let Some(&m) = RenderingMode::ALL.get(sel) {
                            match &mut st.target {
                                EditorTarget::Special(sp) => sp.set_mode(m),
                                EditorTarget::Key(kp) => kp.mode = m,
                                EditorTarget::Graph(_) => {}
                            }
                            if st.live { (st.on_live)(LiveAction::ResetPanels); }
                        }
                    }
                    ID_VISIBLE if code == BN_CLICKED => {
                        let vis = is_checked(st.chk_visible);
                        if let EditorTarget::Key(kp) = &mut st.target {
                            kp.visible = vis;
                        }
                        (st.on_live)(LiveAction::Reconfigure);
                    }
                    ID_PRECISION if code == CBN_SELCHANGE => {
                        let sel = combo_sel(st.cb_precision) as i32;
                        if let EditorTarget::Special(SpecialPanelSettings::Avg(avg)) = &mut st.target {
                            avg.precision = sel;
                        }
                        if st.live { (st.on_live)(LiveAction::Repaint); }
                    }
                    ID_UNITS if code == EN_CHANGE => {
                        if let Ok(u) = get_window_text(st.edit_units).parse::<i32>() {
                            if (1..=4).contains(&u) {
                                if let EditorTarget::Special(SpecialPanelSettings::Last(last)) = &mut st.target {
                                    last.units = u;
                                }
                                if st.live { (st.on_live)(LiveAction::ResetPanels); }
                            }
                        }
                    }
                    ID_MILLIS if code == BN_CLICKED => {
                        let m = is_checked(st.chk_millis);
                        if let EditorTarget::Special(SpecialPanelSettings::Last(last)) = &mut st.target {
                            last.show_millis = m;
                        }
                        if st.live { (st.on_live)(LiveAction::ResetPanels); }
                    }
                    ID_BACKLOG if code == EN_CHANGE => {
                        if let Ok(b) = get_window_text(st.edit_backlog).parse::<i32>() {
                            match &mut st.target {
                                EditorTarget::Graph(GraphPanelSettings::Line(lg)) if b >= 2 => {
                                    lg.backlog = b;
                                }
                                EditorTarget::Graph(GraphPanelSettings::Cursor(cg)) if b >= 0 => {
                                    cg.backlog = b;
                                }
                                _ => {}
                            }
                        }
                    }
                    ID_MAX if code == EN_CHANGE => {
                        if let Ok(m) = get_window_text(st.edit_max).parse::<i32>() {
                            if m >= 1 {
                                if let EditorTarget::Graph(GraphPanelSettings::Line(lg)) = &mut st.target {
                                    lg.max_value = m;
                                }
                                (st.on_live)(LiveAction::ResetGraphs);
                            }
                        }
                    }
                    ID_SHOW_AVG if code == BN_CLICKED => {
                        let s = is_checked(st.chk_avg);
                        if let EditorTarget::Graph(GraphPanelSettings::Line(lg)) = &mut st.target {
                            lg.show_avg = s;
                        }
                        (st.on_live)(LiveAction::Repaint);
                    }
                    ID_DISPLAY if code == CBN_SELCHANGE => {
                        let sel = combo_sel(st.cb_display);
                        if let Some(scr) = st.screens.get(sel) {
                            if let EditorTarget::Graph(GraphPanelSettings::Cursor(cg)) = &mut st.target {
                                cg.display = scr.id.clone();
                            }
                            if st.live { (st.on_live)(LiveAction::Reconfigure); }
                        }
                    }
                    _ => {}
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
