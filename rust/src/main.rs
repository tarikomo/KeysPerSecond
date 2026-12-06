#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod color_manager;
mod command_keys;
mod config;
mod hook;
mod key;
mod layout;
mod menu;
mod renderer;
mod statistics;
mod ui;
#[cfg(test)]
mod tests;

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::mem::size_of;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tiny_skia::Pixmap;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EndPaint, GetDC,
    GetMonitorInfoW, MonitorFromWindow, ReleaseDC, SelectObject, StretchDIBits, AC_SRC_ALPHA,
    AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP,
    HDC, HGDIOBJ, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, VK_CONTROL, VK_DOWN, VK_LEFT, VK_RIGHT, VK_SHIFT, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW,
    GetSystemMetrics, GetWindowRect, LoadCursorW, PostMessageW, PostQuitMessage, RegisterClassExW,
    SetWindowLongW, SetWindowPos, ShowWindow, TranslateMessage, UpdateLayeredWindow,
    CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW, GWL_EXSTYLE, GWL_STYLE, HWND_NOTOPMOST, HWND_TOPMOST,
    IDC_ARROW, MSG, SM_CXSCREEN, SM_CYSCREEN, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_NOZORDER, SW_HIDE, SW_SHOW, ULW_ALPHA, WINDOW_EX_STYLE, WINDOW_STYLE,
    WM_CLOSE, WM_CREATE, WM_DESTROY, WM_DRAWITEM, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP,
    WM_MEASUREITEM, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONUP, WNDCLASSEXW, WS_CAPTION, WS_EX_LAYERED,
    WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU, WS_VISIBLE,
};

use color_manager::ColorResources;
use command_keys::{
    format_extended_code, get_base_key_code, get_extended_key_code,
    get_extended_key_code_current, is_mouse_button, is_shift, on_key_press_modifier,
    on_key_release_modifier, ALT, CTRL, LSHIFT, RSHIFT,
};
use config::{
    parse_config_file, quick_load_configuration, refresh_screens, Configuration,
    GraphPanelSettings, SpecialPanelSettings, UpdateRate, APP_VERSION,
};
use hook::{
    set_target_hwnd, start_hooks, MOUSE_X, MOUSE_Y, WM_APP_BTN_PRESS, WM_APP_BTN_RELEASE,
    WM_APP_KEY_PRESS, WM_APP_KEY_RELEASE, WM_APP_MOUSE_MOVE, WM_APP_TIMER_TICK,
};
use key::Key;
use layout::{LayoutCalculator, PanelBounds};
use menu::{
    add_tray_icon, handle_draw_item, handle_measure_item, handle_tray_message, load_app_icon,
    remove_tray_icon, show_context_menu, MenuCmd, OwnerMenuItem, WM_APP_TRAY,
};
use renderer::{
    render_all, BorderCache, CursorGraphRuntime, FontPack, GraphRuntime, LineGraphRuntime,
    RenderCache, RenderContext,
};
use statistics::{
    load_stats_from_file, save_stats_to_file, start_auto_save_task, with_auto_save_slot,
    AutoSaveHandle, StatsData,
};
use ui::dialogs::{
    layout_keys::DialogLiveEvent, show_about_dialog, show_color_dialog, show_command_keys_dialog,
    show_default_config_dialog, show_keys_dialog, show_layout_dialog, show_main_dialog,
    show_stats_saving_dialog,
};
use ui::editors::{show_panel_editor, EditorTarget, LiveAction};
use ui::{
    filter_kps, filter_kps_save, filter_stats, show_confirm_dialog, show_error_dialog,
    show_file_open_dialog, show_file_save_dialog, show_info_dialog, to_w,
};

// Keep helper in main for clarity
#[inline]
fn get_extended_button_code(button: i32) -> i32 {
    -button
}

#[inline]
fn needs_layered(cfg: &Configuration) -> bool {
    !cfg.windowed && cfg.theme.get_background().alpha_byte() < 255
}

#[derive(Clone, Copy)]
enum PanelHitTarget {
    Special(usize),
    Key(usize),
    Graph(usize),
}

struct AppState {
    hwnd: HWND,
    config: Configuration,
    colors: ColorResources,
    fonts: FontPack,
    layout: LayoutCalculator,
    bounds: Vec<PanelBounds>,
    hit_targets: Vec<PanelHitTarget>,

    start_instant: Instant,
    n: i64,
    tmp: Arc<AtomicI32>,
    avg: f64,
    max: i32,
    hits: i32,
    prev: i32,
    last_hit_time_ms: Option<i64>,
    mouse_loc: (i32, i32),
    keys: HashMap<i32, Key>,
    timepoints: VecDeque<i32>,
    suspended: bool,
    show_grid: bool,

    panel_caches: Vec<RenderCache>,
    key_caches: Vec<RenderCache>,
    graph_runtimes: Vec<GraphRuntime>,
    last_resolutions: Vec<i32>,
    border_cache: BorderCache,
    last_sig: (i32, i32, i32, u64),
    has_dynamic_panels: bool,

    auto_save_slot: Arc<Mutex<Option<AutoSaveHandle>>>,
    timer_cancel: Option<Arc<AtomicBool>>,
    tick_pending: Arc<AtomicBool>,
    pending_ticks: Arc<AtomicU32>,
    last_present: Instant,
    pixmap: Pixmap,
    bgra_buf: Vec<u8>,
    layered_dc: HDC,
    layered_bmp: HBITMAP,
    layered_bits: *mut std::ffi::c_void,
    layered_size: (i32, i32),
    menu_items: Vec<Box<OwnerMenuItem>>,
    dragging: bool,
    drag_from: (i32, i32),
    win_pos: (i32, i32),
    is_visible: bool,
    in_tray: bool,
    windowed_current: bool,
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

impl AppState {
    fn now_ms(&self) -> i64 {
        self.start_instant.elapsed().as_millis() as i64
    }

    fn apply_config(&mut self, cfg: Configuration, live: bool) {
        self.config = cfg;
        self.reset_data();

        if self.config.position.parsed && !self.hwnd.0.is_null() {
            self.win_pos = (self.config.position.x, self.config.position.y);
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    self.win_pos.0,
                    self.win_pos.1,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
        }

        if self.config.stats_saving.load_on_launch {
            let p = Path::new(&self.config.stats_saving.save_file).to_path_buf();
            match load_stats_from_file(&p) {
                Ok(data) => self.apply_loaded_stats(data),
                Err(e) => show_info_dialog(
                    self.hwnd,
                    &format!("Failed to load statistics on launch.\nCause: {}", e),
                ),
            }
        }

        if let Some(ref path) = self.config.path {
            println!("Loaded config file: {}", path.display());
        }

        if live {
            self.reconfigure();
            self.restart_timer();
        }
    }

    fn apply_loaded_stats(&mut self, data: StatsData) {
        self.hits = data.hits;
        self.avg = data.avg;
        self.max = data.max;
        self.n = data.n;
        self.prev = data.prev;
        self.tmp.store(data.current, Ordering::SeqCst);
        for (code, loaded_key) in data.keys {
            if let Some(existing) = self.keys.get_mut(&code) {
                existing.count = loaded_key.count;
            } else {
                self.keys.insert(code, loaded_key);
            }
        }
        self.render_and_present();
    }

    fn snapshot_stats(&self) -> StatsData {
        StatsData {
            hits: self.hits,
            avg: self.avg,
            max: self.max,
            n: self.n,
            prev: self.prev,
            current: self.tmp.load(Ordering::SeqCst),
            keys: self.keys.clone(),
        }
    }

    fn reset_data(&mut self) {
        self.keys.clear();
        self.reset_stats();
    }

    fn reset_stats(&mut self) {
        println!("Reset stats | max: {} avg: {} tot: {}", self.max, self.avg, self.hits);
        self.n = 0;
        self.avg = 0.0;
        self.max = 0;
        self.hits = 0;
        self.tmp.store(0, Ordering::SeqCst);
        self.last_hit_time_ms = None;
        self.reset_graphs();
        self.render_and_present();
    }

    fn reset_totals(&mut self) {
        print!("Reset key counts |");
        for (&code, key) in &mut self.keys {
            print!(" {}:{}", format_extended_code(code), key.count);
            key.count = 0;
        }
        println!();
        self.render_and_present();
    }

    fn reset_graphs(&mut self) {
        for rt in &mut self.graph_runtimes {
            match rt {
                GraphRuntime::Line(l) => l.reset(),
                GraphRuntime::Cursor(c) => c.reset(),
            }
        }
        self.render_and_present();
    }

    fn reset_panels(&mut self) {
        for c in &mut self.panel_caches {
            if let Some(m) = c.mode {
                c.init(m);
            }
        }
        for c in &mut self.key_caches {
            if let Some(m) = c.mode {
                c.init(m);
            }
        }
        self.render_and_present();
    }

    fn change_update_rate(&mut self, new_rate: UpdateRate) {
        let old_ms = self.config.update_rate.ms() as f64;
        let new_ms = new_rate.ms() as f64;
        self.n = ((self.n as f64) * (old_ms / new_ms)) as i64;
        self.tmp.store(0, Ordering::SeqCst);
        self.timepoints.clear();
        self.reset_graphs();
        self.config.update_rate = new_rate;
        self.restart_timer();
    }

    fn restart_timer(&mut self) {
        if let Some(old) = self.timer_cancel.take() {
            old.store(true, Ordering::SeqCst);
        }
        self.tick_pending.store(false, Ordering::SeqCst);
        self.pending_ticks.store(0, Ordering::SeqCst);
        if !self.hwnd.0.is_null() {
            let cancel = Arc::new(AtomicBool::new(false));
            let cancel_clone = Arc::clone(&cancel);
            let pending_clone = Arc::clone(&self.tick_pending);
            let ticks_clone = Arc::clone(&self.pending_ticks);
            self.timer_cancel = Some(cancel);
            let hwnd_raw = self.hwnd.0 as isize;
            let rate_ms = self.config.update_rate.ms().max(1) as u64;

            std::thread::spawn(move || {
                unsafe { windows::Win32::Media::timeBeginPeriod(1); }
                let interval = Duration::from_millis(rate_ms);
                let mut next_tick = Instant::now() + interval;
                while !cancel_clone.load(Ordering::Relaxed) {
                    let now = Instant::now();
                    if now >= next_tick {
                        let mut count = 0u32;
                        while now >= next_tick && count < 1000 {
                            count += 1;
                            next_tick += interval;
                        }
                        if now >= next_tick {
                            next_tick = now + interval;
                        }
                        ticks_clone.fetch_add(count, Ordering::AcqRel);
                        if !pending_clone.swap(true, Ordering::AcqRel) {
                            let hwnd = HWND(hwnd_raw as *mut _);
                            unsafe {
                                let _ = PostMessageW(hwnd, WM_APP_TIMER_TICK, WPARAM(0), LPARAM(0));
                            }
                        }
                    } else {
                        let rem = next_tick.saturating_duration_since(now);
                        if rem > Duration::from_millis(2) {
                            std::thread::sleep(rem - Duration::from_millis(1));
                        } else {
                            std::thread::sleep(Duration::from_millis(1));
                        }
                    }
                }
                unsafe { windows::Win32::Media::timeEndPeriod(1); }
            });
        }
    }

    fn restart_auto_save(&self) {
        with_auto_save_slot(&self.auto_save_slot, |slot| {
            if let Some(old) = slot.take() {
                old.cancel();
            }
            if self.config.stats_saving.auto_save {
                let interval = self.config.stats_saving.auto_interval;
                let dest = self.config.stats_saving.auto_destination.clone();
                let fmt = self.config.stats_saving.auto_format.clone();
                let handle = start_auto_save_task(interval, dest, fmt, || {
                    APP.with(|cell| {
                        cell.borrow()
                            .as_ref()
                            .map(|st| st.snapshot_stats())
                            .unwrap_or(StatsData {
                                hits: 0,
                                avg: 0.0,
                                max: 0,
                                n: 0,
                                prev: 0,
                                current: 0,
                                keys: HashMap::new(),
                            })
                    })
                });
                *slot = Some(handle);
            }
        });
    }

    fn reconfigure(&mut self) {
        self.colors = ColorResources::prepare(&self.config.theme);
        self.border_cache.clear();
        refresh_screens();
        self.has_dynamic_panels = !self.config.graphs.is_empty()
            || self.config.panels.iter().any(|p| matches!(p, SpecialPanelSettings::Last(_)));

        // Ensure all configured keys exist in map
        for kp in &self.config.keys {
            self.keys
                .entry(kp.keycode)
                .or_insert_with(|| Key::from_extended_code(kp.keycode));
        }

        // Rebuild layout items in order: panels, visible keys, graphs
        let mut locs = Vec::new();
        let mut targets = Vec::new();
        for (i, p) in self.config.panels.iter().enumerate() {
            locs.push(p.loc());
            targets.push(PanelHitTarget::Special(i));
        }
        for (i, k) in self.config.keys.iter().enumerate() {
            if k.visible {
                locs.push(k.loc());
                targets.push(PanelHitTarget::Key(i));
            }
        }
        for (i, g) in self.config.graphs.iter().enumerate() {
            locs.push(g.loc());
            targets.push(PanelHitTarget::Graph(i));
        }

        self.layout.compute(locs.iter().copied());
        let pw = self.layout.pixel_width(self.config.layout.cell_size).max(1);
        let ph = self.layout.pixel_height(self.config.layout.cell_size).max(1);
        self.bounds = self.layout.layout_items(pw, ph, &locs);
        self.hit_targets = targets;

        // Rebuild graph runtimes if count/types changed
        self.graph_runtimes = self
            .config
            .graphs
            .iter()
            .map(|g| match g {
                GraphPanelSettings::Line(_) => GraphRuntime::Line(LineGraphRuntime::default()),
                GraphPanelSettings::Cursor(_) => GraphRuntime::Cursor(CursorGraphRuntime::default()),
            })
            .collect();

        self.panel_caches.clear();
        self.key_caches.clear();
        self.last_resolutions.clear();

        if self.pixmap.width() != pw as u32 || self.pixmap.height() != ph as u32 {
            self.pixmap = Pixmap::new(pw as u32, ph as u32).expect("pixmap resize");
        }

        if !self.hwnd.0.is_null() {
            unsafe {
                let mut rect = RECT { left: 0, top: 0, right: pw, bottom: ph };
                let style = if self.config.windowed {
                    WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_VISIBLE.0)
                } else {
                    WINDOW_STYLE(WS_POPUP.0 | WS_VISIBLE.0)
                };
                let ex_style = WINDOW_EX_STYLE(
                    (if needs_layered(&self.config) { WS_EX_LAYERED.0 } else { 0 })
                        | (if self.config.overlay { WS_EX_TOPMOST.0 } else { 0 }),
                );

                if self.windowed_current != self.config.windowed {
                    self.windowed_current = self.config.windowed;
                    SetWindowLongW(self.hwnd, GWL_STYLE, style.0 as i32);
                }
                SetWindowLongW(self.hwnd, GWL_EXSTYLE, ex_style.0 as i32);

                if self.config.windowed {
                    let _ = AdjustWindowRectEx(&mut rect, style, false, ex_style);
                }
                let win_w = rect.right - rect.left;
                let win_h = rect.bottom - rect.top;

                let insert_after = if self.config.overlay { HWND_TOPMOST } else { HWND_NOTOPMOST };
                let _ = SetWindowPos(
                    self.hwnd,
                    insert_after,
                    0,
                    0,
                    win_w,
                    win_h,
                    SWP_NOMOVE | SWP_FRAMECHANGED | SWP_NOACTIVATE,
                );
            }
        }

        self.restart_auto_save();
        self.render_and_present();
    }

    fn render_and_present(&mut self) {
        let now_ms = self.now_ms();
        let mut pm_mut = self.pixmap.as_mut();
        let mut ctx = RenderContext {
            config: &self.config,
            colors: &self.colors,
            fonts: &self.fonts,
            show_grid: self.show_grid,
            avg: self.avg,
            max: self.max,
            hits: self.hits,
            prev: self.prev,
            last_hit_time_ms: self.last_hit_time_ms,
            now_ms,
            keys: &self.keys,
            panel_caches: &mut self.panel_caches,
            key_caches: &mut self.key_caches,
            graph_runtimes: &self.graph_runtimes,
            last_resolutions: &mut self.last_resolutions,
            border_cache: &mut self.border_cache,
        };
        render_all(&mut pm_mut, &self.bounds, &mut ctx);
        self.last_sig = (self.prev, self.max, self.hits, self.avg.to_bits());

        if self.hwnd.0.is_null() || !self.is_visible {
            return;
        }

        let w = self.pixmap.width() as i32;
        let h = self.pixmap.height() as i32;

        // Convert tiny-skia RGBA premul -> BGRA premul for Win32 (reusing buffer, swap R/B per u32)
        let src = self.pixmap.data();
        if self.bgra_buf.len() != src.len() {
            self.bgra_buf.resize(src.len(), 0);
        }
        for (dst_px, src_px) in self.bgra_buf.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
            let v = u32::from_le_bytes([src_px[0], src_px[1], src_px[2], src_px[3]]);
            let o = (v & 0xFF00_FF00) | ((v >> 16) & 0xFF) | ((v & 0xFF) << 16);
            dst_px.copy_from_slice(&o.to_le_bytes());
        }

        unsafe {
            if needs_layered(&self.config) {
                if self.layered_size != (w, h) || self.layered_bmp.0.is_null() {
                    if !self.layered_bmp.0.is_null() {
                        let _ = DeleteObject(HGDIOBJ(self.layered_bmp.0));
                        self.layered_bmp = HBITMAP::default();
                    }
                    if !self.layered_dc.0.is_null() {
                        let _ = DeleteDC(self.layered_dc);
                        self.layered_dc = HDC::default();
                    }
                    let hdc_screen = GetDC(None);
                    let hdc_mem = CreateCompatibleDC(hdc_screen);
                    let bmi = BITMAPINFO {
                        bmiHeader: BITMAPINFOHEADER {
                            biSize: size_of::<BITMAPINFOHEADER>() as u32,
                            biWidth: w,
                            biHeight: -h,
                            biPlanes: 1,
                            biBitCount: 32,
                            biCompression: BI_RGB.0,
                            ..Default::default()
                        },
                        ..Default::default()
                    };
                    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
                    let hbmp = CreateDIBSection(hdc_mem, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
                        .unwrap_or_default();
                    let _ = ReleaseDC(None, hdc_screen);
                    if !hbmp.0.is_null() && !bits.is_null() {
                        SelectObject(hdc_mem, HGDIOBJ(hbmp.0));
                        self.layered_dc = hdc_mem;
                        self.layered_bmp = hbmp;
                        self.layered_bits = bits;
                        self.layered_size = (w, h);
                    } else {
                        let _ = DeleteDC(hdc_mem);
                    }
                }
                if !self.layered_bits.is_null() {
                    std::ptr::copy_nonoverlapping(
                        self.bgra_buf.as_ptr(),
                        self.layered_bits as *mut u8,
                        self.bgra_buf.len(),
                    );
                    let hdc_screen = GetDC(None);
                    let pt_src = POINT { x: 0, y: 0 };
                    let sz = SIZE { cx: w, cy: h };
                    let pt_dst = POINT { x: self.win_pos.0, y: self.win_pos.1 };
                    let bf = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    let _ = UpdateLayeredWindow(
                        self.hwnd,
                        hdc_screen,
                        Some(&pt_dst),
                        Some(&sz),
                        self.layered_dc,
                        Some(&pt_src),
                        windows::Win32::Foundation::COLORREF(0),
                        Some(&bf),
                        ULW_ALPHA,
                    );
                    let _ = ReleaseDC(None, hdc_screen);
                }
            } else {
                let hdc = GetDC(self.hwnd);
                let bmi = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB.0,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                StretchDIBits(
                    hdc,
                    0,
                    0,
                    w,
                    h,
                    0,
                    0,
                    w,
                    h,
                    Some(self.bgra_buf.as_ptr() as *const _),
                    &bmi,
                    DIB_RGB_COLORS,
                    SRCCOPY,
                );
                let _ = ReleaseDC(self.hwnd, hdc);
            }
        }
        self.last_present = Instant::now();
    }

    fn on_timer_ticks(&mut self, ticks: u32) {
        if !self.suspended {
            self.mouse_loc = (MOUSE_X.load(Ordering::Relaxed), MOUSE_Y.load(Ordering::Relaxed));
            let now_ms = self.now_ms();
            let rate_ms = self.config.update_rate.ms();
            let limit = (1000 / rate_ms.max(1)) as usize;

            for step in 0..ticks {
                let current_tmp = if step == 0 {
                    self.tmp.swap(0, Ordering::SeqCst)
                } else {
                    0
                };
                let mut total_tmp = current_tmp;
                for &v in &self.timepoints {
                    total_tmp += v;
                }
                if total_tmp > self.max {
                    self.max = total_tmp;
                }
                self.prev = total_tmp;
                if total_tmp != 0 {
                    self.avg = (self.avg * (self.n as f64) + (total_tmp as f64)) / ((self.n as f64) + 1.0);
                    self.n += 1;
                    self.hits += current_tmp;
                }

                for (i, gcfg) in self.config.graphs.iter().enumerate() {
                    if let Some(rt) = self.graph_runtimes.get_mut(i) {
                        match (gcfg, rt) {
                            (GraphPanelSettings::Line(lcfg), GraphRuntime::Line(lrt)) => {
                                lrt.add_point(self.prev, lcfg, rate_ms);
                            }
                            (GraphPanelSettings::Cursor(ccfg), GraphRuntime::Cursor(crt)) => {
                                crt.update(self.mouse_loc.0, self.mouse_loc.1, now_ms, ccfg);
                            }
                            _ => {}
                        }
                    }
                }

                self.timepoints.push_front(current_tmp);
                if self.timepoints.len() >= limit {
                    self.timepoints.pop_back();
                }
            }

            // Only redraw if something visible can have changed, throttled to ~60fps
            // for very high update rates.
            let sig = (self.prev, self.max, self.hits, self.avg.to_bits());
            let changed = self.has_dynamic_panels || sig != self.last_sig;
            if changed && (rate_ms >= 16 || self.last_present.elapsed() >= Duration::from_millis(16)) {
                self.render_and_present();
            }
        }
    }

    fn get_ext_key(&self, raw: i32) -> i32 {
        if self.config.enable_modifiers {
            get_extended_key_code_current(raw)
        } else {
            get_extended_key_code(raw, false, false, false)
        }
    }

    fn on_key_press(&mut self, raw: i32) {
        on_key_press_modifier(raw);
        let code = self.get_ext_key(raw);

        if self.config.track_all_keys && !self.keys.contains_key(&code) {
            self.keys.insert(code, Key::from_extended_code(code));
        }

        let mut need_repaint = false;
        let now_ms = self.now_ms();
        if !self.suspended {
            if let Some(key) = self.keys.get_mut(&code) {
                if key.key_pressed(&self.tmp, &mut self.last_hit_time_ms.unwrap_or(-1), now_ms) {
                    self.last_hit_time_ms = Some(now_ms);
                    need_repaint = true;
                }
                let ka = key.alt;
                let kc = key.ctrl;
                let ks = key.shift;
                if self.config.enable_modifiers {
                    if ka {
                        if let Some(ak) = self.keys.get_mut(&ALT) { need_repaint |= ak.key_released(); }
                    }
                    if kc {
                        if let Some(ck) = self.keys.get_mut(&CTRL) { need_repaint |= ck.key_released(); }
                    }
                    if ks {
                        if let Some(sk) = self.keys.get_mut(&RSHIFT) { need_repaint |= sk.key_released(); }
                        if let Some(sk) = self.keys.get_mut(&LSHIFT) { need_repaint |= sk.key_released(); }
                    }
                }
            }
        }
        if need_repaint {
            self.render_and_present();
        }

        self.trigger_command_keys(code);
    }

    fn on_key_release(&mut self, raw: i32) {
        on_key_release_modifier(raw);
        let code = self.get_ext_key(raw);
        let mut need_repaint = false;

        if self.config.enable_modifiers {
            if code == ALT {
                for k in self.keys.values_mut() {
                    if k.alt { need_repaint |= k.key_released(); }
                }
            } else if code == CTRL {
                for k in self.keys.values_mut() {
                    if k.ctrl { need_repaint |= k.key_released(); }
                }
            } else if is_shift(code) {
                for k in self.keys.values_mut() {
                    if k.shift { need_repaint |= k.key_released(); }
                }
            }
            let base = get_base_key_code(code);
            for (&kcode, k) in &mut self.keys {
                if base == get_base_key_code(kcode) {
                    need_repaint |= k.key_released();
                }
            }
        } else if let Some(k) = self.keys.get_mut(&code) {
            need_repaint |= k.key_released();
        }

        if need_repaint {
            self.render_and_present();
        }
    }

    fn on_btn_press(&mut self, btn: i32) {
        let code = get_extended_button_code(btn);
        if self.config.track_all_buttons && !self.keys.contains_key(&code) {
            self.keys.insert(code, Key::default_unbound());
        }
        let now_ms = self.now_ms();
        if !self.suspended {
            if let Some(key) = self.keys.get_mut(&code) {
                let mut dummy = self.last_hit_time_ms.unwrap_or(-1);
                if key.key_pressed(&self.tmp, &mut dummy, now_ms) {
                    self.last_hit_time_ms = Some(now_ms);
                    self.render_and_present();
                }
            }
        }
    }

    fn on_btn_release(&mut self, btn: i32) {
        let code = get_extended_button_code(btn);
        if let Some(key) = self.keys.get_mut(&code) {
            if key.key_released() {
                self.render_and_present();
            }
        }
    }

    fn trigger_command_keys(&mut self, code: i32) {
        if self.config.commands.reset_stats == Some(code) {
            self.reset_stats();
        }
        if self.config.commands.exit == Some(code) {
            self.exit_app();
        }
        if self.config.commands.reset_totals == Some(code) {
            self.reset_totals();
        }
        if self.config.commands.hide == Some(code) {
            if self.is_visible {
                self.minimize_to_tray();
            } else {
                self.restore_from_tray();
            }
        }
        if self.config.commands.pause == Some(code) {
            self.suspended = !self.suspended;
        }
        if self.config.commands.reload == Some(code) {
            if let Some(ref p) = self.config.path.clone() {
                match parse_config_file(p) {
                    Ok(res) => self.apply_config(res.config, true),
                    Err(e) => show_error_dialog(self.hwnd, &format!("Failed to reload the config!\nCause: {}", e)),
                }
            } else {
                show_error_dialog(self.hwnd, "Cannot reload a configuration that was not loaded from a file.");
            }
        }
    }

    fn minimize_to_tray(&mut self) {
        self.is_visible = false;
        unsafe { let _ = ShowWindow(self.hwnd, SW_HIDE); }
        if !self.in_tray {
            add_tray_icon(self.hwnd);
            self.in_tray = true;
        }
    }

    fn restore_from_tray(&mut self) {
        self.is_visible = true;
        unsafe { let _ = ShowWindow(self.hwnd, SW_SHOW); }
        if self.in_tray {
            remove_tray_icon(self.hwnd);
            self.in_tray = false;
        }
        self.render_and_present();
    }

    fn snap_to_edges(&mut self) {
        unsafe {
            let mut wr = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut wr);
            let w = wr.right - wr.left;
            let h = wr.bottom - wr.top;
            let hmon: HMONITOR = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mi = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                let b = mi.rcMonitor;
                let nx = if (wr.left - b.left).abs() < 100 {
                    b.left
                } else if (wr.right - b.right).abs() < 100 {
                    b.right - w
                } else {
                    wr.left
                };
                let ny = if (wr.top - b.top).abs() < 100 {
                    b.top
                } else if (wr.bottom - b.bottom).abs() < 100 {
                    b.bottom - h
                } else {
                    wr.top
                };
                self.win_pos = (nx, ny);
                let _ = SetWindowPos(self.hwnd, None, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
            }
        }
    }

    fn exit_app(&mut self) {
        while self.config.stats_saving.save_on_exit {
            let data = self.snapshot_stats();
            let p = Path::new(&self.config.stats_saving.save_file);
            match save_stats_to_file(p, &data) {
                Ok(_) => break,
                Err(e) => {
                    if !show_confirm_dialog(
                        self.hwnd,
                        &format!("Failed to save statistics on exit.\nCause: {}\nAttempt to save again?", e),
                    ) {
                        break;
                    }
                }
            }
        }
        if self.in_tray {
            remove_tray_icon(self.hwnd);
        }
        unsafe { PostQuitMessage(0); }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    println!("KeysPerSecond {}", APP_VERSION);

    let cli_cfg = if args.len() >= 2 && !args[1].eq_ignore_ascii_case("-relaunch") {
        println!("Attempting to load config: {}", args[1]);
        Some(args[1].as_str())
    } else {
        None
    };

    start_hooks();

    let initial_config = match quick_load_configuration(cli_cfg) {
        Ok(Some(cfg)) => cfg,
        Ok(None) => match show_main_dialog(Configuration::default()) {
            Some(cfg) => cfg,
            None => return,
        },
        Err(e) => {
            show_error_dialog(HWND::default(), &e);
            match show_main_dialog(Configuration::default()) {
                Some(cfg) => cfg,
                None => return,
            }
        }
    };

    let colors = ColorResources::prepare(&initial_config.theme);
    let fonts = FontPack::load();
    let mut state = AppState {
        hwnd: HWND::default(),
        config: initial_config,
        colors,
        fonts,
        layout: LayoutCalculator::default(),
        bounds: Vec::new(),
        hit_targets: Vec::new(),
        start_instant: Instant::now(),
        n: 0,
        tmp: Arc::new(AtomicI32::new(0)),
        avg: 0.0,
        max: 0,
        hits: 0,
        prev: 0,
        last_hit_time_ms: None,
        mouse_loc: (0, 0),
        keys: HashMap::new(),
        timepoints: VecDeque::new(),
        suspended: false,
        show_grid: false,
        panel_caches: Vec::new(),
        key_caches: Vec::new(),
        graph_runtimes: Vec::new(),
        last_resolutions: Vec::new(),
        border_cache: BorderCache::new(),
        last_sig: (0, 0, 0, 0),
        has_dynamic_panels: true,
        auto_save_slot: Arc::new(Mutex::new(None)),
        timer_cancel: None,
        tick_pending: Arc::new(AtomicBool::new(false)),
        pending_ticks: Arc::new(AtomicU32::new(0)),
        last_present: Instant::now(),
        pixmap: Pixmap::new(100, 100).unwrap(),
        bgra_buf: Vec::new(),
        layered_dc: HDC::default(),
        layered_bmp: HBITMAP::default(),
        layered_bits: std::ptr::null_mut(),
        layered_size: (0, 0),
        menu_items: Vec::new(),
        dragging: false,
        drag_from: (0, 0),
        win_pos: (0, 0),
        is_visible: true,
        in_tray: false,
        windowed_current: false,
    };

    // Position
    let mut calc = LayoutCalculator::default();
    calc.compute(state.config.get_layout_components());
    let init_w = calc.pixel_width(state.config.layout.cell_size).max(100);
    let init_h = calc.pixel_height(state.config.layout.cell_size).max(100);

    let (wx, wy) = if state.config.position.parsed {
        (state.config.position.x, state.config.position.y)
    } else {
        unsafe {
            let sw = GetSystemMetrics(SM_CXSCREEN);
            let sh = GetSystemMetrics(SM_CYSCREEN);
            ((sw - init_w) / 2, (sh - init_h) / 2)
        }
    };
    state.win_pos = (wx, wy);
    state.windowed_current = state.config.windowed;

    APP.with(|cell| {
        *cell.borrow_mut() = Some(state);
    });

    unsafe {
        let hinst = GetModuleHandleW(None).unwrap_or_default();
        let cname = to_w("KeysPerSecondMain");
        let wc = WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(main_wnd_proc),
            hInstance: hinst.into(),
            hIcon: load_app_icon(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(cname.as_ptr()),
            ..Default::default()
        };
        RegisterClassExW(&wc);

        let title = to_w("KeysPerSecond");
        let (style, ex_style) = APP.with(|cell| {
            let st = cell.borrow();
            let cfg = &st.as_ref().unwrap().config;
            let s = if cfg.windowed {
                WINDOW_STYLE(WS_CAPTION.0 | WS_SYSMENU.0 | WS_MINIMIZEBOX.0 | WS_VISIBLE.0)
            } else {
                WINDOW_STYLE(WS_POPUP.0 | WS_VISIBLE.0)
            };
            let es = WINDOW_EX_STYLE(
                (if needs_layered(cfg) { WS_EX_LAYERED.0 } else { 0 })
                    | (if cfg.overlay { WS_EX_TOPMOST.0 } else { 0 }),
            );
            (s, es)
        });

        let hwnd = CreateWindowExW(
            ex_style,
            PCWSTR(cname.as_ptr()),
            PCWSTR(title.as_ptr()),
            style,
            wx,
            wy,
            init_w,
            init_h,
            None,
            None,
            hinst,
            None,
        )
        .expect("CreateWindowExW main");

        set_target_hwnd(hwnd.0 as isize);

        APP.with(|cell| {
            let mut opt = cell.borrow_mut();
            let st = opt.as_mut().unwrap();
            st.hwnd = hwnd;
            let cfg_clone = st.config.clone();
            st.apply_config(cfg_clone, true);
        });

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_CREATE => {
            let _ = &*(lparam.0 as *const CREATESTRUCTW);
            LRESULT(0)
        }
        WM_APP_TIMER_TICK => {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.tick_pending.store(false, Ordering::Release);
                    let ticks = st.pending_ticks.swap(0, Ordering::AcqRel).max(1);
                    st.on_timer_ticks(ticks);
                }
            });
            LRESULT(0)
        }
        WM_APP_KEY_PRESS => {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.on_key_press(wparam.0 as i32);
                }
            });
            LRESULT(0)
        }
        WM_APP_KEY_RELEASE => {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.on_key_release(wparam.0 as i32);
                }
            });
            LRESULT(0)
        }
        WM_APP_BTN_PRESS => {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.on_btn_press(wparam.0 as i32);
                }
            });
            LRESULT(0)
        }
        WM_APP_BTN_RELEASE => {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.on_btn_release(wparam.0 as i32);
                }
            });
            LRESULT(0)
        }
        WM_APP_MOUSE_MOVE => {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.mouse_loc = (wparam.0 as isize as i32, lparam.0 as i32);
                }
            });
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let _ = BeginPaint(hwnd, &mut ps);
            let _ = EndPaint(hwnd, &ps);
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.render_and_present();
                }
            });
            LRESULT(0)
        }
        windows::Win32::UI::WindowsAndMessaging::WM_DISPLAYCHANGE => {
            refresh_screens();
            LRESULT(0)
        }
        WM_LBUTTONDOWN => {
            let lx = (lparam.0 & 0xFFFF) as i16 as i32;
            let ly = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.dragging = true;
                    st.drag_from = (lx, ly);
                }
            });
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetCapture(hwnd);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let lx = (lparam.0 & 0xFFFF) as i16 as i32;
            let ly = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    if st.dragging {
                        let mut wr = RECT::default();
                        let _ = GetWindowRect(hwnd, &mut wr);
                        let nx = wr.left + (lx - st.drag_from.0);
                        let ny = wr.top + (ly - st.drag_from.1);
                        st.win_pos = (nx, ny);
                        let _ = SetWindowPos(hwnd, None, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                }
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.dragging = false;
                }
            });
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture();
            LRESULT(0)
        }
        WM_KEYDOWN => {
            let vk = wparam.0 as u16;
            let shift_down = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
            let ctrl_down = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
            let d = if shift_down { 3 } else if ctrl_down { 2 } else { 1 };
            let (dx, dy) = match vk {
                x if x == VK_LEFT.0 => (-d, 0),
                x if x == VK_RIGHT.0 => (d, 0),
                x if x == VK_UP.0 => (0, -d),
                x if x == VK_DOWN.0 => (0, d),
                _ => (0, 0),
            };
            if dx != 0 || dy != 0 {
                APP.with(|cell| {
                    if let Some(ref mut st) = *cell.borrow_mut() {
                        let mut wr = RECT::default();
                        let _ = GetWindowRect(hwnd, &mut wr);
                        let nx = wr.left + dx;
                        let ny = wr.top + dy;
                        st.win_pos = (nx, ny);
                        let _ = SetWindowPos(hwnd, None, nx, ny, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
                    }
                });
            }
            LRESULT(0)
        }
        WM_MEASUREITEM => {
            let mis = &mut *(lparam.0 as *mut MEASUREITEMSTRUCT);
            handle_measure_item(mis);
            LRESULT(1)
        }
        WM_DRAWITEM => {
            let dis = &*(lparam.0 as *const DRAWITEMSTRUCT);
            APP.with(|cell| {
                if let Some(ref st) = *cell.borrow() {
                    handle_draw_item(dis, &st.config);
                }
            });
            LRESULT(1)
        }
        WM_RBUTTONUP => {
            let lx = (lparam.0 & 0xFFFF) as i16 as i32;
            let ly = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x: lx, y: ly };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(hwnd, &mut pt);

            let (cfg_copy, suspended, hit_target) = APP.with(|cell| {
                let b = cell.borrow();
                let st = b.as_ref().unwrap();
                let mut found = None;
                for (i, bnd) in st.bounds.iter().enumerate() {
                    if lx >= bnd.x && lx < bnd.x + bnd.width && ly >= bnd.y && ly < bnd.y + bnd.height {
                        found = st.hit_targets.get(i).copied();
                        break;
                    }
                }
                (st.config.clone(), st.suspended, found)
            });

            let mut menu_items = Vec::new();
            let cmd = show_context_menu(
                hwnd,
                pt.x,
                pt.y,
                &cfg_copy,
                suspended,
                hit_target.is_some(),
                &mut menu_items,
            );

            if cmd != 0 {
                handle_menu_command(hwnd, cmd, hit_target);
            }
            LRESULT(0)
        }
        WM_APP_TRAY => {
            if let Some(act) = handle_tray_message(hwnd, lparam) {
                APP.with(|cell| {
                    if let Some(ref mut st) = *cell.borrow_mut() {
                        if act == 1 {
                            st.restore_from_tray();
                        } else if act == 2 {
                            st.exit_app();
                        }
                    }
                });
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.exit_app();
                }
            });
            LRESULT(0)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn handle_menu_command(hwnd: HWND, cmd_id: u32, hit_target: Option<PanelHitTarget>) {
    if cmd_id >= MenuCmd::RateBase as u32 && cmd_id < MenuCmd::RateBase as u32 + UpdateRate::ALL.len() as u32 {
        let idx = (cmd_id - MenuCmd::RateBase as u32) as usize;
        if let Some(&rate) = UpdateRate::ALL.get(idx) {
            APP.with(|cell| {
                if let Some(ref mut st) = *cell.borrow_mut() {
                    st.change_update_rate(rate);
                }
            });
        }
        return;
    }

    match MenuCmd::from_id(cmd_id) {
        Some(MenuCmd::EditPanel) => {
            if let Some(target) = hit_target {
                let mut cfg_copy = APP.with(|c| c.borrow().as_ref().unwrap().config.clone());
                let on_live = |act: LiveAction| {
                    APP.with(|c| {
                        if let Some(ref mut st) = *c.borrow_mut() {
                            match act {
                                LiveAction::Repaint => st.render_and_present(),
                                LiveAction::ResetPanels => st.reset_panels(),
                                LiveAction::ResetGraphs => st.reset_graphs(),
                                LiveAction::Reconfigure => st.reconfigure(),
                            }
                        }
                    });
                };
                match target {
                    PanelHitTarget::Special(i) => {
                        if let Some(sp) = cfg_copy.panels.get_mut(i) {
                            show_panel_editor(hwnd, EditorTarget::Special(sp), true, on_live);
                        }
                    }
                    PanelHitTarget::Key(i) => {
                        if let Some(kp) = cfg_copy.keys.get_mut(i) {
                            show_panel_editor(hwnd, EditorTarget::Key(kp), true, on_live);
                        }
                    }
                    PanelHitTarget::Graph(i) => {
                        if let Some(gp) = cfg_copy.graphs.get_mut(i) {
                            show_panel_editor(hwnd, EditorTarget::Graph(gp), true, on_live);
                        }
                    }
                }
                APP.with(|c| {
                    if let Some(ref mut st) = *c.borrow_mut() {
                        st.config = cfg_copy;
                        st.reconfigure();
                    }
                });
            }
        }
        Some(MenuCmd::OverlayMode) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.config.overlay = !st.config.overlay;
            st.reconfigure();
        }),
        Some(MenuCmd::TrackAllKeys) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.config.track_all_keys = !st.config.track_all_keys;
            let configured: Vec<i32> = st.config.keys.iter().map(|k| k.keycode).collect();
            st.keys.retain(|&code, _| is_mouse_button(code) || configured.contains(&code));
        }),
        Some(MenuCmd::TrackAllButtons) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.config.track_all_buttons = !st.config.track_all_buttons;
            let configured: Vec<i32> = st.config.keys.iter().map(|k| k.keycode).collect();
            st.keys.retain(|&code, _| !is_mouse_button(code) || configured.contains(&code));
        }),
        Some(MenuCmd::Modifiers) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.config.enable_modifiers = !st.config.enable_modifiers;
        }),
        Some(MenuCmd::WindowedMode) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.config.windowed = !st.config.windowed;
            st.reconfigure();
        }),
        Some(MenuCmd::ConfigKeys) => {
            let mut cfg_copy = APP.with(|c| c.borrow().as_ref().unwrap().config.clone());
            show_keys_dialog(hwnd, &mut cfg_copy, true, |ev| {
                APP.with(|c| {
                    if let Some(ref mut st) = *c.borrow_mut() {
                        match ev {
                            DialogLiveEvent::Reconfigure => st.reconfigure(),
                            DialogLiveEvent::RemoveKey(kc) => { st.keys.remove(&kc); }
                            DialogLiveEvent::Editor(LiveAction::Repaint) => st.render_and_present(),
                            DialogLiveEvent::Editor(LiveAction::ResetPanels) => st.reset_panels(),
                            DialogLiveEvent::Editor(LiveAction::ResetGraphs) => st.reset_graphs(),
                            DialogLiveEvent::Editor(LiveAction::Reconfigure) => st.reconfigure(),
                            DialogLiveEvent::ShowGrid(g) => { st.show_grid = g; st.render_and_present(); }
                        }
                    }
                });
            });
            APP.with(|c| {
                if let Some(ref mut st) = *c.borrow_mut() {
                    st.config = cfg_copy;
                    st.reconfigure();
                }
            });
        }
        Some(MenuCmd::Layout) => {
            let mut cfg_copy = APP.with(|c| c.borrow().as_ref().unwrap().config.clone());
            show_layout_dialog(hwnd, &mut cfg_copy, true, |ev| {
                APP.with(|c| {
                    if let Some(ref mut st) = *c.borrow_mut() {
                        match ev {
                            DialogLiveEvent::Reconfigure => st.reconfigure(),
                            DialogLiveEvent::RemoveKey(kc) => { st.keys.remove(&kc); }
                            DialogLiveEvent::Editor(LiveAction::Repaint) => st.render_and_present(),
                            DialogLiveEvent::Editor(LiveAction::ResetPanels) => st.reset_panels(),
                            DialogLiveEvent::Editor(LiveAction::ResetGraphs) => st.reset_graphs(),
                            DialogLiveEvent::Editor(LiveAction::Reconfigure) => st.reconfigure(),
                            DialogLiveEvent::ShowGrid(g) => { st.show_grid = g; st.render_and_present(); }
                        }
                    }
                });
            });
            APP.with(|c| {
                if let Some(ref mut st) = *c.borrow_mut() {
                    st.config = cfg_copy;
                    st.show_grid = false;
                    st.reconfigure();
                }
            });
        }
        Some(MenuCmd::Colors) => {
            let mut theme_copy = APP.with(|c| c.borrow().as_ref().unwrap().config.theme.clone());
            show_color_dialog(hwnd, &mut theme_copy, true, |act| {
                APP.with(|c| {
                    if let Some(ref mut st) = *c.borrow_mut() {
                        if act == LiveAction::Reconfigure {
                            st.reconfigure();
                        }
                    }
                });
            });
            APP.with(|c| {
                if let Some(ref mut st) = *c.borrow_mut() {
                    st.config.theme = theme_copy;
                    st.reconfigure();
                }
            });
        }
        Some(MenuCmd::StatsSaving) => {
            let mut ss_copy = APP.with(|c| c.borrow().as_ref().unwrap().config.stats_saving.clone());
            if show_stats_saving_dialog(hwnd, &mut ss_copy) {
                APP.with(|c| {
                    if let Some(ref mut st) = *c.borrow_mut() {
                        st.config.stats_saving = ss_copy;
                        st.restart_auto_save();
                    }
                });
            }
        }
        Some(MenuCmd::CommandKeys) => {
            let mut cmd_copy = APP.with(|c| c.borrow().as_ref().unwrap().config.commands.clone());
            show_command_keys_dialog(hwnd, &mut cmd_copy);
            APP.with(|c| {
                if let Some(ref mut st) = *c.borrow_mut() {
                    st.config.commands = cmd_copy;
                }
            });
        }
        Some(MenuCmd::LoadConfig) => {
            if let Some(p) = show_file_open_dialog(hwnd, &filter_kps()) {
                let name_low = p.to_string_lossy().to_ascii_lowercase();
                if name_low.ends_with(".kpsconf") || name_low.ends_with(".kpsconf2") {
                    show_info_dialog(hwnd, "You are trying to load a legacy configuration file.\nPlease convert it using version 8.4 first.");
                } else {
                    match parse_config_file(&p) {
                        Ok(res) => {
                            if res.default_used {
                                show_info_dialog(hwnd, "Configuration succesfully loaded but some default values were used.");
                            } else {
                                show_info_dialog(hwnd, "Configuration succesfully loaded.");
                            }
                            APP.with(|c| c.borrow_mut().as_mut().unwrap().apply_config(res.config, true));
                        }
                        Err(e) => show_error_dialog(hwnd, &format!("Failed to load the config!\nCause: {}", e)),
                    }
                }
            }
        }
        Some(MenuCmd::SaveConfig) => {
            let save_pos = show_confirm_dialog(hwnd, "Save the current window position as well?");
            if let Some(p) = show_file_save_dialog(hwnd, &filter_kps_save(), "kps", "config") {
                let (cfg, pos) = APP.with(|c| {
                    let b = c.borrow();
                    let st = b.as_ref().unwrap();
                    (st.config.clone(), if st.is_visible { Some(st.win_pos) } else { None })
                });
                match cfg.save_to_file(&p, save_pos, pos) {
                    Ok(_) => show_info_dialog(hwnd, "Configuration succesfully saved"),
                    Err(e) => show_error_dialog(hwnd, &format!("Failed to save the config!\nCause: {}", e)),
                }
            }
        }
        Some(MenuCmd::DefaultConfig) => show_default_config_dialog(hwnd),
        Some(MenuCmd::LoadStats) => {
            if let Some(p) = show_file_open_dialog(hwnd, &filter_stats()) {
                match load_stats_from_file(&p) {
                    Ok(data) => {
                        APP.with(|c| c.borrow_mut().as_mut().unwrap().apply_loaded_stats(data));
                        show_info_dialog(hwnd, "Statistics succesfully loaded");
                    }
                    Err(e) => show_error_dialog(hwnd, &format!("Failed to load the statistics!\nCause: {}", e)),
                }
            }
        }
        Some(MenuCmd::SaveStats) => {
            if let Some(p) = show_file_save_dialog(hwnd, &filter_stats(), "kpsstats", "stats") {
                let data = APP.with(|c| c.borrow().as_ref().unwrap().snapshot_stats());
                match save_stats_to_file(&p, &data) {
                    Ok(_) => show_info_dialog(hwnd, "Statistics succesfully saved"),
                    Err(e) => show_error_dialog(hwnd, &format!("Failed to save the statistics!\nCause: {}", e)),
                }
            }
        }
        Some(MenuCmd::Pause) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.suspended = !st.suspended;
        }),
        Some(MenuCmd::Snap) => APP.with(|c| c.borrow_mut().as_mut().unwrap().snap_to_edges()),
        Some(MenuCmd::ResetTotals) => APP.with(|c| c.borrow_mut().as_mut().unwrap().reset_totals()),
        Some(MenuCmd::ResetStats) => APP.with(|c| c.borrow_mut().as_mut().unwrap().reset_stats()),
        Some(MenuCmd::ResetMax) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.max = 0;
            st.render_and_present();
        }),
        Some(MenuCmd::ResetAvg) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.n = 0;
            st.avg = 0.0;
            st.tmp.store(0, Ordering::SeqCst);
            st.render_and_present();
        }),
        Some(MenuCmd::ResetTot) => APP.with(|c| {
            let mut b = c.borrow_mut();
            let st = b.as_mut().unwrap();
            st.hits = 0;
            st.render_and_present();
        }),
        Some(MenuCmd::ResetGraphs) => APP.with(|c| c.borrow_mut().as_mut().unwrap().reset_graphs()),
        Some(MenuCmd::About) => show_about_dialog(hwnd),
        Some(MenuCmd::HideWindow) => APP.with(|c| c.borrow_mut().as_mut().unwrap().minimize_to_tray()),
        Some(MenuCmd::Exit) => APP.with(|c| c.borrow_mut().as_mut().unwrap().exit_app()),
        _ => {}
    }
}
