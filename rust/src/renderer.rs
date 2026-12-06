use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::Path;

use fontdue::{Font, FontSettings, Metrics};
use tiny_skia::{
    BlendMode, Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap,
    PixmapMut, PixmapPaint, Rect, Stroke, Transform,
};

use crate::color_manager::ColorResources;
use crate::config::{
    get_screens, Configuration, CursorGraphSettings, LineGraphSettings, RenderingMode, ScreenInfo,
    SpecialPanelSettings, ThemeColor,
};
use crate::key::Key;
use crate::layout::PanelBounds;

pub const IMAGE_SIZE: i32 = 4;
pub const INSIDE_OFFSET: i32 = 3;

/// Font with a rasterized glyph cache so glyphs are only rasterized once per size.
pub struct CachedFont {
    font: Font,
    glyphs: RefCell<HashMap<(char, u32), (Metrics, Vec<u8>)>>,
}

impl CachedFont {
    fn new(font: Font) -> Self {
        Self {
            font,
            glyphs: RefCell::new(HashMap::new()),
        }
    }

    #[inline]
    fn metrics(&self, ch: char, px: f32) -> Metrics {
        self.font.metrics(ch, px)
    }

    #[inline]
    fn with_glyph<R>(&self, ch: char, px: f32, f: impl FnOnce(&Metrics, &[u8]) -> R) -> R {
        let mut cache = self.glyphs.borrow_mut();
        if cache.len() > 8192 {
            cache.clear();
        }
        let entry = cache
            .entry((ch, px.to_bits()))
            .or_insert_with(|| self.font.rasterize(ch, px));
        f(&entry.0, &entry.1)
    }
}

pub struct FontPack {
    pub regular: CachedFont,
    pub bold: CachedFont,
}

impl FontPack {
    pub fn load() -> Self {
        let regular_bytes = load_font_bytes(&[
            "C:\\Windows\\Fonts\\segoeui.ttf",
            "C:\\Windows\\Fonts\\arial.ttf",
            "C:\\Windows\\Fonts\\tahoma.ttf",
        ]);
        let bold_bytes = load_font_bytes(&[
            "C:\\Windows\\Fonts\\segoeuib.ttf",
            "C:\\Windows\\Fonts\\arialbd.ttf",
            "C:\\Windows\\Fonts\\tahomabd.ttf",
        ]);
        let regular = Font::from_bytes(regular_bytes, FontSettings::default())
            .expect("Failed to load regular font");
        let bold = Font::from_bytes(bold_bytes, FontSettings::default())
            .expect("Failed to load bold font");
        Self {
            regular: CachedFont::new(regular),
            bold: CachedFont::new(bold),
        }
    }
}

fn load_font_bytes(candidates: &[&str]) -> Vec<u8> {
    for p in candidates {
        if Path::new(p).exists() {
            if let Ok(bytes) = std::fs::read(p) {
                return bytes;
            }
        }
    }
    panic!("No suitable Windows system font found in C:\\Windows\\Fonts");
}

#[derive(Debug, Clone, Default)]
pub struct RenderCache {
    pub mode: Option<RenderingMode>,
    pub title_len: isize,
    pub title_font_px: f32,
    pub title_pos: (i32, i32),
    pub value_len: isize,
    pub value_font_px: f32,
    pub value_pos: (i32, i32),
}

impl RenderCache {
    pub fn init(&mut self, mode: RenderingMode) {
        self.mode = Some(mode);
        self.title_len = -1;
        self.title_font_px = 0.0;
        self.invalidate_value_cache();
    }

    pub fn invalidate_value_cache(&mut self) {
        self.value_len = -1;
        self.value_font_px = 0.0;
    }
}

#[inline]
fn measure_ref_height(font: &CachedFont, px: f32) -> i32 {
    font.metrics('R', px).height.max(1) as i32
}

#[inline]
fn measure_string_width_raw(font: &CachedFont, text: &str, px: f32) -> i32 {
    let mut w = 0.0f32;
    for ch in text.chars() {
        w += font.metrics(ch, px).advance_width;
    }
    w.ceil() as i32
}

#[inline]
fn measure_string_width_constrained(font: &CachedFont, text: &str, px: f32) -> i32 {
    let ref_w = (font.metrics('R', px).advance_width.ceil() as i32) * (text.chars().count() as i32);
    let actual = measure_string_width_raw(font, text, px);
    ref_w.max(actual)
}

fn resolve_font_px(font: &CachedFont, text: &str, max_width: i32, max_height: i32, current_px: f32) -> f32 {
    let fits = |px: f32| {
        measure_ref_height(font, px) <= max_height
            && measure_string_width_constrained(font, text, px) <= max_width
    };
    if current_px > 0.0 && fits(current_px) {
        return current_px;
    }
    // Same search as Java (largest size downward), done with a binary search on the
    // monotonic fit predicate instead of a linear scan.
    let start = (max_height as f32 * (96.0 / 72.0)) as i32;
    if start < 1 {
        return 1.0;
    }
    if fits(start as f32) {
        return start as f32;
    }
    let (mut lo, mut hi) = (1i32, start); // fits(lo) assumed, !fits(hi)
    if !fits(1.0) {
        return 1.0;
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if fits(mid as f32) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo as f32
}

fn mode_constraints(mode: RenderingMode, panel_w: i32, panel_h: i32, border_offset: i32) -> ((i32, i32), (i32, i32)) {
    let iw = panel_w - (border_offset + INSIDE_OFFSET) * 2;
    let ih = panel_h - (border_offset + INSIDE_OFFSET) * 2;
    match mode {
        RenderingMode::HorizontalTn | RenderingMode::HorizontalNt => ((iw / 2, (ih * 5) / 8), (iw / 2, ih / 2)),
        RenderingMode::Diagonal1 | RenderingMode::Diagonal2 | RenderingMode::Diagonal3 | RenderingMode::Diagonal4 => {
            ((iw - 2, ih / 2 - 2), (iw - 2, ih / 2 - 2))
        }
        RenderingMode::Vertical => ((iw, (ih * 11) / 32), (iw, (ih * 9) / 32)),
        RenderingMode::TextOnly => ((iw - 4, ih - 4), (0, 0)),
        RenderingMode::ValueOnly => ((0, 0), (iw - 4, ih - 4)),
    }
}

fn title_draw_pos(mode: RenderingMode, font: &CachedFont, px: f32, title: &str, panel_w: i32, panel_h: i32, border_offset: i32) -> (i32, i32) {
    let iw = panel_w - (border_offset + INSIDE_OFFSET) * 2;
    let ih = panel_h - (border_offset + INSIDE_OFFSET) * 2;
    let sw = measure_string_width_raw(font, title, px);
    let sh = measure_ref_height(font, px);
    let base = border_offset + INSIDE_OFFSET;
    match mode {
        RenderingMode::HorizontalTn => (base + 1, base + (ih + sh) / 2),
        RenderingMode::HorizontalNt => (panel_w - base - 1 - sw, base + (ih + sh) / 2),
        RenderingMode::Diagonal1 => (base + iw - 1 - sw, base + 1 + sh),
        RenderingMode::Diagonal2 => (base + 1, base + ih - 1),
        RenderingMode::Diagonal3 => (base + 1, base + 1 + sh),
        RenderingMode::Diagonal4 => (base + iw - 1 - sw, base + ih - 1),
        RenderingMode::Vertical => (base + ((iw - sw) as f64 / 2.0).round() as i32, base + (ih * 3) / 8 + 1),
        RenderingMode::TextOnly => (base + ((iw - sw) as f64 / 2.0).round() as i32, base + (ih + sh) / 2),
        RenderingMode::ValueOnly => (0, 0),
    }
}

fn value_draw_pos(mode: RenderingMode, font: &CachedFont, px: f32, value: &str, panel_w: i32, panel_h: i32, border_offset: i32) -> (i32, i32) {
    let iw = panel_w - (border_offset + INSIDE_OFFSET) * 2;
    let ih = panel_h - (border_offset + INSIDE_OFFSET) * 2;
    let sw = measure_string_width_raw(font, value, px);
    let sh = measure_ref_height(font, px);
    let base = border_offset + INSIDE_OFFSET;
    match mode {
        RenderingMode::HorizontalTn => (panel_w - base - 1 - sw, base + (ih + sh) / 2),
        RenderingMode::HorizontalNt => (base + 1, base + (ih + sh) / 2),
        RenderingMode::Diagonal1 => (base + 1, base + ih - 1),
        RenderingMode::Diagonal2 => (base + iw - 1 - sw, base + 1 + sh),
        RenderingMode::Diagonal3 => (base + iw - 1 - sw, base + ih - 1),
        RenderingMode::Diagonal4 => (base + 1, base + 1 + sh),
        RenderingMode::Vertical => (base + ((iw - sw) as f64 / 2.0).round() as i32, base + (ih * 7) / 8 + 1),
        RenderingMode::TextOnly => (0, 0),
        RenderingMode::ValueOnly => (base + ((iw - sw) as f64 / 2.0).round() as i32, base + (ih + sh) / 2),
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_text(
    pm: &mut PixmapMut<'_>,
    font: &CachedFont,
    px: f32,
    text: &str,
    baseline_x: i32,
    baseline_y: i32,
    color: [u8; 4],
    clip_rect: (i32, i32, i32, i32),
) {
    let pm_w = pm.width() as i32;
    let pm_h = pm.height() as i32;
    let (cx0, cy0, cx1, cy1) = clip_rect;
    let cx0 = cx0.max(0);
    let cy0 = cy0.max(0);
    let cx1 = cx1.min(pm_w);
    let cy1 = cy1.min(pm_h);
    let pixels = pm.pixels_mut();
    let ca = color[3] as u32;
    let cr = color[0] as u32;
    let cg = color[1] as u32;
    let cb = color[2] as u32;

    let mut cursor_x = baseline_x as f32;
    for ch in text.chars() {
        let adv = font.with_glyph(ch, px, |metrics, bitmap| {
            let mw = metrics.width as i32;
            let mh = metrics.height as i32;
            if mw > 0 && mh > 0 {
                let gx = cursor_x.round() as i32 + metrics.xmin;
                let gy = baseline_y - mh - metrics.ymin;
                let row_start = (cy0 - gy).max(0);
                let row_end = (cy1 - gy).min(mh);
                let col_start = (cx0 - gx).max(0);
                let col_end = (cx1 - gx).min(mw);
                for row in row_start..row_end {
                    let dy = gy + row;
                    let src_row = (row as usize) * metrics.width;
                    let dst_row = (dy as usize) * (pm_w as usize);
                    for col in col_start..col_end {
                        let cov = bitmap[src_row + col as usize] as u32;
                        if cov == 0 {
                            continue;
                        }
                        // integer premultiplied SRC_OVER
                        let sa = (cov * ca + 127) / 255;
                        let inv = 255 - sa;
                        let idx = dst_row + (gx + col) as usize;
                        let dst = pixels[idx];
                        let r = ((cr * sa + dst.red() as u32 * inv + 127) / 255).min(255) as u8;
                        let g = ((cg * sa + dst.green() as u32 * inv + 127) / 255).min(255) as u8;
                        let b = ((cb * sa + dst.blue() as u32 * inv + 127) / 255).min(255) as u8;
                        let a = ((sa * 255 + dst.alpha() as u32 * inv + 127) / 255).min(255) as u8;
                        let a2 = a.max(r).max(g).max(b);
                        if let Some(p) = tiny_skia::PremultipliedColorU8::from_rgba(r, g, b, a2) {
                            pixels[idx] = p;
                        }
                    }
                }
            }
            metrics.advance_width
        });
        cursor_x += adv;
    }
}

fn fill_rect_blend(pm: &mut PixmapMut<'_>, x: i32, y: i32, w: i32, h: i32, color: [u8; 4], blend: BlendMode) {
    if w <= 0 || h <= 0 {
        return;
    }
    if let Some(rect) = Rect::from_xywh(x as f32, y as f32, w as f32, h as f32) {
        let mut paint = Paint::default();
        paint.set_color(Color::from_rgba8(color[0], color[1], color[2], color[3]));
        paint.blend_mode = blend;
        paint.anti_alias = false;
        pm.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

fn draw_scaled_image(pm: &mut PixmapMut<'_>, src: &Pixmap, dx: i32, dy: i32, dw: i32, dh: i32) {
    if dw <= 0 || dh <= 0 {
        return;
    }
    let sx = dw as f32 / src.width() as f32;
    let sy = dh as f32 / src.height() as f32;
    let paint = PixmapPaint {
        opacity: 1.0,
        blend_mode: BlendMode::SourceOver,
        quality: FilterQuality::Nearest,
    };
    let transform = Transform::from_scale(sx, sy).post_translate(dx as f32, dy as f32);
    pm.draw_pixmap(0, 0, src.as_ref(), &paint, transform, None);
}

/// Builds (once per panel size) an overlay pixmap containing the 8 border segments.
fn build_border_overlay(res: &ColorResources, bw: i32, bh: i32, border_offset: i32) -> Option<Pixmap> {
    let mut pm = Pixmap::new(bw.max(1) as u32, bh.max(1) as u32)?;
    {
        let mut m = pm.as_mut();
        let x0 = border_offset;
        let y0 = border_offset;
        let x1 = bw - border_offset;
        let y1 = bh - border_offset;
        let s = IMAGE_SIZE;
        draw_scaled_image(&mut m, &res.graph_upper_left, x0, y0, s, s);
        draw_scaled_image(&mut m, &res.graph_lower_left, x0, y1 - s, s, s);
        draw_scaled_image(&mut m, &res.graph_upper_right, x1 - s, y0, s, s);
        draw_scaled_image(&mut m, &res.graph_lower_right, x1 - s, y1 - s, s, s);
        draw_scaled_image(&mut m, &res.graph_side_left, x0, y0 + s, s, (y1 - y0) - 2 * s);
        draw_scaled_image(&mut m, &res.graph_upper_middle, x0 + s, y0, (x1 - x0) - 2 * s, s);
        draw_scaled_image(&mut m, &res.graph_lower_middle, x0 + s, y1 - s, (x1 - x0) - 2 * s, s);
        draw_scaled_image(&mut m, &res.graph_side_right, x1 - s, y0 + s, s, (y1 - y0) - 2 * s);
    }
    Some(pm)
}

pub type BorderCache = HashMap<(i32, i32, i32), Pixmap>;

#[allow(clippy::too_many_arguments)]
fn draw_panel_border(
    pm: &mut PixmapMut<'_>,
    res: &ColorResources,
    cache: &mut BorderCache,
    bx: i32,
    by: i32,
    bw: i32,
    bh: i32,
    border_offset: i32,
    fg_alpha: f32,
) {
    if bw <= 0 || bh <= 0 {
        return;
    }
    let key = (bw, bh, border_offset);
    if !cache.contains_key(&key) {
        if let Some(overlay) = build_border_overlay(res, bw, bh, border_offset) {
            cache.insert(key, overlay);
        } else {
            return;
        }
    }
    if let Some(overlay) = cache.get(&key) {
        let paint = PixmapPaint {
            opacity: fg_alpha,
            blend_mode: BlendMode::SourceOver,
            quality: FilterQuality::Nearest,
        };
        pm.draw_pixmap(bx, by, overlay.as_ref(), &paint, Transform::identity(), None);
    }
}

pub struct LineGraphRuntime {
    pub values: VecDeque<i32>,
    pub maxval: i32,
}

impl Default for LineGraphRuntime {
    fn default() -> Self {
        Self { values: VecDeque::new(), maxval: 1 }
    }
}

impl LineGraphRuntime {
    pub fn reset(&mut self) {
        self.values.clear();
        self.maxval = 1;
    }

    pub fn add_point(&mut self, value: i32, cfg: &LineGraphSettings, update_rate_ms: i32) {
        let v = value.min(cfg.max_value);
        if v > self.maxval {
            self.maxval = v;
        }
        self.values.push_front(v);
        let max_len = (cfg.backlog / update_rate_ms.max(1)).max(0) as usize;
        while self.values.len() > max_len {
            self.values.pop_back();
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CursorTimePoint {
    pub x: i32,
    pub y: i32,
    pub time_ms: i64,
}

#[derive(Default)]
pub struct CursorGraphRuntime {
    pub path: VecDeque<CursorTimePoint>,
}

impl CursorGraphRuntime {
    pub fn reset(&mut self) {
        self.path.clear();
    }

    pub fn update(&mut self, mouse_x: i32, mouse_y: i32, time_ms: i64, cfg: &CursorGraphSettings) {
        if let Some(screen) = find_screen(&cfg.display) {
            if mouse_x >= screen.x
                && mouse_x < screen.x + screen.width
                && mouse_y >= screen.y
                && mouse_y < screen.y + screen.height
            {
                self.path.push_front(CursorTimePoint { x: mouse_x, y: mouse_y, time_ms });
            }
        }
        while let Some(back) = self.path.back() {
            if time_ms - back.time_ms > cfg.backlog as i64 {
                self.path.pop_back();
            } else {
                break;
            }
        }
    }
}

fn find_screen(display_id: &str) -> Option<ScreenInfo> {
    let screens = get_screens();
    if let Some(s) = screens.iter().find(|s| s.id == display_id) {
        return Some(s.clone());
    }
    // Compatibility for Java IDs like "\Display0" or "\Display1"
    if let Some(num_str) = display_id.trim_start_matches('\\').strip_prefix("Display") {
        if let Ok(idx) = num_str.parse::<usize>() {
            if let Some(s) = screens.get(idx) {
                return Some(s.clone());
            }
        }
    }
    screens.into_iter().next()
}

pub enum GraphRuntime {
    Line(LineGraphRuntime),
    Cursor(CursorGraphRuntime),
}

pub struct RenderContext<'a> {
    pub config: &'a Configuration,
    pub colors: &'a ColorResources,
    pub fonts: &'a FontPack,
    pub show_grid: bool,
    pub avg: f64,
    pub max: i32,
    pub hits: i32,
    pub prev: i32,
    pub last_hit_time_ms: Option<i64>,
    pub now_ms: i64,
    pub keys: &'a HashMap<i32, Key>,
    pub panel_caches: &'a mut Vec<RenderCache>,
    pub key_caches: &'a mut Vec<RenderCache>,
    pub graph_runtimes: &'a [GraphRuntime],
    pub last_resolutions: &'a mut Vec<i32>,
    pub border_cache: &'a mut BorderCache,
}

pub fn render_all(pm: &mut PixmapMut<'_>, bounds: &[PanelBounds], ctx: &mut RenderContext<'_>) {
    let w = pm.width() as i32;
    let h = pm.height() as i32;
    let theme = &ctx.config.theme;
    let bg: ThemeColor = theme.get_background();
    let fg: ThemeColor = theme.get_foreground();
    let fg_alpha_byte = fg.alpha_byte();
    let border_offset = ctx.config.layout.border_offset;

    // 1. GridPanel background
    fill_rect_blend(pm, 0, 0, w, h, [bg.r, bg.g, bg.b, bg.alpha_byte()], BlendMode::Source);

    if ctx.show_grid {
        let cell = ctx.config.layout.cell_size.max(4);
        let c = ctx.colors.alpha_aqua;
        let mut x = cell;
        while x < w {
            fill_rect_blend(pm, x - 1, 0, 2, h, c, BlendMode::SourceOver);
            x += cell;
        }
        let mut y = cell;
        while y < h {
            fill_rect_blend(pm, 0, y - 1, w, 2, c, BlendMode::SourceOver);
            y += cell;
        }
    }

    let mut b_idx = 0;

    if ctx.panel_caches.len() != ctx.config.panels.len() {
        ctx.panel_caches.resize_with(ctx.config.panels.len(), RenderCache::default);
    }
    if ctx.last_resolutions.len() != ctx.config.panels.len() {
        ctx.last_resolutions.resize(ctx.config.panels.len(), 0);
    }
    let visible_count = ctx.config.keys.iter().filter(|k| k.visible).count();
    if ctx.key_caches.len() != visible_count {
        ctx.key_caches.resize_with(visible_count, RenderCache::default);
    }

    // 2. Special panels
    for (i, panel) in ctx.config.panels.iter().enumerate() {
        if b_idx >= bounds.len() {
            break;
        }
        let b = bounds[b_idx];
        b_idx += 1;

        let val_str = match panel {
            SpecialPanelSettings::Max(_) => ctx.max.to_string(),
            SpecialPanelSettings::Avg(s) => s.format_avg(ctx.avg),
            SpecialPanelSettings::Current(_) => ctx.prev.to_string(),
            SpecialPanelSettings::Total(_) => ctx.hits.to_string(),
            SpecialPanelSettings::Last(s) => {
                let (text, res_idx) = format_last_time(ctx.last_hit_time_ms, ctx.now_ms, s.units, s.show_millis);
                if ctx.last_resolutions[i] != res_idx {
                    ctx.last_resolutions[i] = res_idx;
                    ctx.panel_caches[i].invalidate_value_cache();
                }
                text
            }
        };

        render_data_panel(
            pm,
            b,
            border_offset,
            bg,
            fg,
            fg_alpha_byte,
            ctx.colors,
            ctx.border_cache,
            ctx.fonts,
            &panel.base().name,
            &val_str,
            panel.mode(),
            false,
            &mut ctx.panel_caches[i],
        );
    }

    // 3. Key panels
    let mut ki = 0usize;
    for kp in ctx.config.keys.iter().filter(|k| k.visible) {
        if b_idx >= bounds.len() {
            break;
        }
        let b = bounds[b_idx];
        b_idx += 1;

        let (count, down) = ctx.keys.get(&kp.keycode).map(|k| (k.count, k.down)).unwrap_or((0, false));
        let val_str = count.to_string();

        render_data_panel(
            pm,
            b,
            border_offset,
            bg,
            fg,
            fg_alpha_byte,
            ctx.colors,
            ctx.border_cache,
            ctx.fonts,
            &kp.base.name,
            &val_str,
            kp.mode,
            down,
            &mut ctx.key_caches[ki],
        );
        ki += 1;
    }

    // 4. Graph panels
    for (i, gcfg) in ctx.config.graphs.iter().enumerate() {
        if b_idx >= bounds.len() {
            break;
        }
        let b = bounds[b_idx];
        b_idx += 1;
        if b.width <= 0 || b.height <= 0 {
            continue;
        }

        fill_rect_blend(pm, b.x, b.y, b.width, b.height, [bg.r, bg.g, bg.b, bg.alpha_byte()], BlendMode::Source);

        if let Some(rt) = ctx.graph_runtimes.get(i) {
            match (gcfg, rt) {
                (crate::config::GraphPanelSettings::Line(lcfg), GraphRuntime::Line(lrt)) => {
                    render_line_graph(pm, b, border_offset, fg, ctx.colors, ctx.avg, ctx.config.update_rate.ms(), lcfg, lrt);
                }
                (crate::config::GraphPanelSettings::Cursor(ccfg), GraphRuntime::Cursor(crt)) => {
                    render_cursor_graph(pm, b, border_offset, fg, ccfg, crt);
                }
                _ => {}
            }
        }

        draw_panel_border(pm, ctx.colors, ctx.border_cache, b.x, b.y, b.width, b.height, border_offset, fg.alpha);
    }
}

#[allow(clippy::too_many_arguments)]
fn render_data_panel(
    pm: &mut PixmapMut<'_>,
    b: PanelBounds,
    border_offset: i32,
    bg: ThemeColor,
    fg: ThemeColor,
    fg_alpha_byte: u8,
    colors: &ColorResources,
    border_cache: &mut BorderCache,
    fonts: &FontPack,
    title: &str,
    value: &str,
    mode: RenderingMode,
    active: bool,
    cache: &mut RenderCache,
) {
    if b.width <= 0 || b.height <= 0 {
        return;
    }

    fill_rect_blend(pm, b.x, b.y, b.width, b.height, [bg.r, bg.g, bg.b, bg.alpha_byte()], BlendMode::Source);

    let text_color = if active {
        let ac = colors.active_color;
        fill_rect_blend(
            pm,
            b.x + border_offset + 3,
            b.y + border_offset + 2,
            b.width - 2 * border_offset - 6,
            b.height - 2 * border_offset - 4,
            [ac[0], ac[1], ac[2], fg_alpha_byte],
            BlendMode::SourceOver,
        );
        [bg.r, bg.g, bg.b, fg_alpha_byte]
    } else {
        [fg.r, fg.g, fg.b, fg_alpha_byte]
    };

    if cache.mode != Some(mode) {
        cache.init(mode);
    }

    let ((tw, th), (vw, vh)) = mode_constraints(mode, b.width, b.height, border_offset);
    let clip = (b.x, b.y, b.x + b.width, b.y + b.height);

    if mode.shows_text() {
        let tlen = title.chars().count() as isize;
        if cache.title_len != tlen {
            cache.title_len = tlen;
            cache.title_font_px = resolve_font_px(&fonts.bold, title, tw, th, cache.title_font_px);
            cache.title_pos = title_draw_pos(mode, &fonts.bold, cache.title_font_px, title, b.width, b.height, border_offset);
        }
        draw_text(pm, &fonts.bold, cache.title_font_px, title, b.x + cache.title_pos.0, b.y + cache.title_pos.1, text_color, clip);
    }

    if mode.shows_value() {
        let vlen = value.chars().count() as isize;
        if cache.value_len != vlen {
            cache.value_len = vlen;
            cache.value_font_px = resolve_font_px(&fonts.regular, value, vw, vh, cache.value_font_px);
            cache.value_pos = value_draw_pos(mode, &fonts.regular, cache.value_font_px, value, b.width, b.height, border_offset);
        }
        draw_text(pm, &fonts.regular, cache.value_font_px, value, b.x + cache.value_pos.0, b.y + cache.value_pos.1, text_color, clip);
    }

    draw_panel_border(pm, colors, border_cache, b.x, b.y, b.width, b.height, border_offset, fg.alpha);
}

#[allow(clippy::too_many_arguments)]
fn render_line_graph(
    pm: &mut PixmapMut<'_>,
    b: PanelBounds,
    border_offset: i32,
    fg: ThemeColor,
    colors: &ColorResources,
    avg: f64,
    update_rate_ms: i32,
    cfg: &LineGraphSettings,
    rt: &LineGraphRuntime,
) {
    let oy = b.y + b.height - border_offset - INSIDE_OFFSET;
    let ox = b.x + b.width - border_offset - INSIDE_OFFSET - 1;
    let inside_h = (b.height - (border_offset + INSIDE_OFFSET) * 2) as f64;
    let inside_w = (b.width - (border_offset + INSIDE_OFFSET) * 2 - 1) as f64;
    let frames = (cfg.backlog / update_rate_ms.max(1)) - 1;

    if cfg.show_avg && avg <= cfg.max_value as f64 && inside_h > 0.0 {
        let y = (oy as f64 - ((inside_h * avg) / rt.maxval as f64)) as f32;
        let darker = fg.darker();
        let mut pb = PathBuilder::new();
        pb.move_to((b.x + border_offset + INSIDE_OFFSET) as f32, y);
        pb.line_to(ox as f32, y);
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(darker.r, darker.g, darker.b, fg.alpha_byte()));
            paint.anti_alias = true;
            let stroke = Stroke { width: 1.0, ..Stroke::default() };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    if frames > 0 && inside_w > 0.0 && inside_h > 0.0 {
        let segment = inside_w / frames as f64;
        let mut px = ox as f64;
        let mut pb = PathBuilder::with_capacity(rt.values.len() + 3, rt.values.len() + 3);
        pb.move_to(ox as f32, oy as f32);
        for &val in &rt.values {
            let py = oy as f64 - ((inside_h * val as f64) / rt.maxval as f64);
            // Java's Polygon uses int coordinates
            pb.line_to((px as i32) as f32, (py as i32) as f32);
            px -= segment;
        }
        let end_x = (ox as f64).min(px + segment) as i32 as f32;
        pb.line_to(end_x, oy as f32);
        pb.close();

        if let Some(path) = pb.finish() {
            let mut fill_paint = Paint::default();
            let aq = colors.alpha_aqua;
            let aq_a = ((aq[3] as f32 / 255.0) * fg.alpha * 255.0).round().clamp(0.0, 255.0) as u8;
            fill_paint.set_color(Color::from_rgba8(aq[0], aq[1], aq[2], aq_a));
            fill_paint.anti_alias = true;
            pm.fill_path(&path, &fill_paint, FillRule::Winding, Transform::identity(), None);

            let mut stroke_paint = Paint::default();
            stroke_paint.set_color(Color::from_rgba8(fg.r, fg.g, fg.b, fg.alpha_byte()));
            stroke_paint.anti_alias = true;
            let stroke = Stroke { width: 2.0, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
            pm.stroke_path(&path, &stroke_paint, &stroke, Transform::identity(), None);
        }
    }
}

fn render_cursor_graph(
    pm: &mut PixmapMut<'_>,
    b: PanelBounds,
    border_offset: i32,
    fg: ThemeColor,
    cfg: &CursorGraphSettings,
    rt: &CursorGraphRuntime,
) {
    let screen = match find_screen(&cfg.display) {
        Some(s) if s.width > 0 && s.height > 0 => s,
        _ => return,
    };

    let left = b.x + INSIDE_OFFSET + border_offset;
    let right = b.x + b.width - INSIDE_OFFSET - border_offset - 1;
    let top = b.y + INSIDE_OFFSET + border_offset;
    let bottom = b.y + b.height - INSIDE_OFFSET - border_offset;
    if right <= left || bottom <= top || rt.path.is_empty() {
        return;
    }

    let fx = (right - left) as f64 / screen.width as f64;
    let fy = (bottom - top) as f64 / screen.height as f64;
    let (f, off_x, off_y) = if fx < fy {
        (fx, 0.0, ((bottom - top) as f64 - screen.height as f64 * fx) / 2.0)
    } else {
        (fy, ((right - left) as f64 - screen.width as f64 * fy) / 2.0, 0.0)
    };

    // Points are only recorded while inside the display, so after the aspect-fit
    // transform they always lie inside the canvas; no clip mask is needed.
    let tx = |x: i32| -> f32 { (left as f64 + off_x + (x - screen.x) as f64 * f) as f32 };
    let ty = |y: i32| -> f32 { (top as f64 + off_y + (y - screen.y) as f64 * f) as f32 };
    let mut iter = rt.path.iter();
    if let Some(first) = iter.next() {
        let mut pb = PathBuilder::with_capacity(rt.path.len(), rt.path.len());
        pb.move_to(tx(first.x), ty(first.y));
        for pt in iter {
            pb.line_to(tx(pt.x), ty(pt.y));
        }
        if let Some(path) = pb.finish() {
            let mut paint = Paint::default();
            paint.set_color(Color::from_rgba8(fg.r, fg.g, fg.b, fg.alpha_byte()));
            paint.anti_alias = true;
            let stroke = Stroke { width: 1.0, ..Stroke::default() };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
}

pub fn format_last_time(last_hit_ms: Option<i64>, now_ms: i64, units: i32, show_millis: bool) -> (String, i32) {
    let last = match last_hit_ms {
        Some(t) => t,
        None => return ("-".to_string(), -1),
    };
    let mut diff = (now_ms - last).max(0);
    let magnitudes: [(i64, i64, &str); 4] = [(24, 60 * 60 * 1000, "h"), (60, 60 * 1000, "m"), (60, 1000, "s"), (1000, 0, "ms")];

    for i in 0..magnitudes.len() {
        if diff >= magnitudes[i].1 || (i == 2 && !show_millis) {
            let mut value = String::new();
            for j in (i + 1..magnitudes.len()).rev() {
                let (factor, _, suffix) = magnitudes[j];
                if (j - i) < units as usize && (j != 3 || show_millis) {
                    value = format!(" {}{}{}", diff % factor, suffix, value);
                }
                diff /= factor;
            }
            return (format!("{}{}{}", diff, magnitudes[i].2, value), i as i32);
        }
    }
    ("?".to_string(), -1)
}
