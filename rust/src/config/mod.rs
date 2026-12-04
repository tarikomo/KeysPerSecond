pub mod groups;

use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use windows::core::{PCWSTR, PWSTR};
use windows::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
    RegSetValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE,
    REG_SZ,
};

pub use groups::*;

pub const APP_VERSION: Version = Version { major: 8, minor: 9 };

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Version {
    pub major: i32,
    pub minor: i32,
}

impl Version {
    pub const UNKNOWN: Version = Version { major: -1, minor: -1 };

    pub fn parse(s: &str) -> Self {
        let mut s = s.trim();
        if s.starts_with('v') || s.starts_with('V') {
            s = &s[1..];
        }
        let parts: Vec<&str> = s.split('.').collect();
        if parts.len() == 2 {
            if let (Ok(maj), Ok(min)) = (parts[0].parse::<i32>(), parts[1].parse::<i32>()) {
                return Version { major: maj, minor: min };
            }
        }
        Self::UNKNOWN
    }

    pub fn is_unknown(&self) -> bool {
        self.major == -1 && self.minor == -1
    }

    pub fn is_before(&self, major: i32, minor: i32) -> bool {
        if self.major == major {
            self.minor < minor
        } else {
            self.major < major
        }
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_unknown() {
            write!(f, "unknown")
        } else {
            write!(f, "v{}.{}", self.major, self.minor)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateRate {
    Ms1000 = 1000,
    Ms500 = 500,
    Ms250 = 250,
    Ms200 = 200,
    Ms125 = 125,
    Ms100 = 100,
    Ms50 = 50,
    Ms25 = 25,
    Ms20 = 20,
    Ms10 = 10,
    Ms5 = 5,
    Ms1 = 1,
}

impl UpdateRate {
    pub const ALL: [UpdateRate; 12] = [
        UpdateRate::Ms1000,
        UpdateRate::Ms500,
        UpdateRate::Ms250,
        UpdateRate::Ms200,
        UpdateRate::Ms125,
        UpdateRate::Ms100,
        UpdateRate::Ms50,
        UpdateRate::Ms25,
        UpdateRate::Ms20,
        UpdateRate::Ms10,
        UpdateRate::Ms5,
        UpdateRate::Ms1,
    ];

    pub fn ms(self) -> i32 {
        self as i32
    }

    pub fn from_ms(ms: i32) -> Option<Self> {
        Self::ALL.iter().copied().find(|r| r.ms() == ms)
    }

    pub fn is_high(self) -> bool {
        self.ms() < 100
    }

    pub fn is_very_high(self) -> bool {
        self.ms() < 10
    }

    pub fn display_name(self) -> String {
        format!("{}ms", self.ms())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThemeColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub alpha: f32,
}

impl ThemeColor {
    pub fn new(r: u8, g: u8, b: u8, alpha: f32) -> Self {
        Self { r, g, b, alpha: alpha.clamp(0.0, 1.0) }
    }

    pub fn from_rgb_int(rgb: u32, alpha: f32) -> Self {
        Self::new(
            ((rgb >> 16) & 0xFF) as u8,
            ((rgb >> 8) & 0xFF) as u8,
            (rgb & 0xFF) as u8,
            alpha,
        )
    }

    pub fn to_rgb_int(self) -> u32 {
        ((self.r as u32) << 16) | ((self.g as u32) << 8) | (self.b as u32)
    }

    pub fn to_colorref(self) -> u32 {
        ((self.b as u32) << 16) | ((self.g as u32) << 8) | (self.r as u32)
    }

    pub fn from_colorref(cr: u32, alpha: f32) -> Self {
        Self::new(
            (cr & 0xFF) as u8,
            ((cr >> 8) & 0xFF) as u8,
            ((cr >> 16) & 0xFF) as u8,
            alpha,
        )
    }

    pub fn alpha_byte(self) -> u8 {
        (self.alpha * 255.0).round().clamp(0.0, 255.0) as u8
    }

    pub fn darker(self) -> Self {
        // Matches java.awt.Color.darker() (factor 0.7)
        Self::new(
            ((self.r as f32) * 0.7) as u8,
            ((self.g as f32) * 0.7) as u8,
            ((self.b as f32) * 0.7) as u8,
            self.alpha,
        )
    }

    pub fn to_hex(self) -> String {
        let a = self.alpha_byte();
        if a == 0xFF {
            format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            format!("#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, a)
        }
    }

    pub fn parse_into(&mut self, data: &str) -> bool {
        // Legacy [r=...,g=...,b=...]
        let trimmed = data.trim();
        if trimmed.starts_with("[r=") && trimmed.ends_with(']') {
            let inner = &trimmed[1..trimmed.len() - 1];
            let mut r = None;
            let mut g = None;
            let mut b = None;
            for part in inner.split(',') {
                if let Some((k, v)) = part.split_once('=') {
                    if let Ok(val) = v.trim().parse::<u16>() {
                        if val <= 255 {
                            match k.trim() {
                                "r" => r = Some(val as u8),
                                "g" => g = Some(val as u8),
                                "b" => b = Some(val as u8),
                                _ => {}
                            }
                        }
                    }
                }
            }
            if let (Some(rv), Some(gv), Some(bv)) = (r, g, b) {
                self.r = rv;
                self.g = gv;
                self.b = bv;
                return false;
            }
            return true;
        }

        let upper = trimmed.to_ascii_uppercase();
        if upper.starts_with('#') && (upper.len() == 7 || upper.len() == 9) {
            if let (Ok(rv), Ok(gv), Ok(bv)) = (
                u8::from_str_radix(&upper[1..3], 16),
                u8::from_str_radix(&upper[3..5], 16),
                u8::from_str_radix(&upper[5..7], 16),
            ) {
                let av = if upper.len() == 9 {
                    match u8::from_str_radix(&upper[7..9], 16) {
                        Ok(a) => a,
                        Err(_) => return true,
                    }
                } else {
                    0xFF
                };
                self.r = rv;
                self.g = gv;
                self.b = bv;
                self.alpha = (av as f32) / 255.0;
                return false;
            }
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenderingMode {
    HorizontalTn,
    HorizontalNt,
    Diagonal1,
    Diagonal2,
    Diagonal3,
    Diagonal4,
    Vertical,
    TextOnly,
    ValueOnly,
}

impl RenderingMode {
    pub const ALL: [RenderingMode; 9] = [
        RenderingMode::HorizontalTn,
        RenderingMode::HorizontalNt,
        RenderingMode::Diagonal1,
        RenderingMode::Diagonal2,
        RenderingMode::Diagonal3,
        RenderingMode::Diagonal4,
        RenderingMode::Vertical,
        RenderingMode::TextOnly,
        RenderingMode::ValueOnly,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::HorizontalTn => "Text - value",
            Self::HorizontalNt => "Value - text",
            Self::Diagonal1 => "Text diagonally right above value",
            Self::Diagonal2 => "Text diagonally left under value",
            Self::Diagonal3 => "Text diagonally left above value",
            Self::Diagonal4 => "Text diagonally right under value",
            Self::Vertical => "Text above value",
            Self::TextOnly => "Text only",
            Self::ValueOnly => "Value only",
        }
    }

    pub fn config_name(self) -> &'static str {
        match self {
            Self::HorizontalTn => "HORIZONTAL_TN",
            Self::HorizontalNt => "HORIZONTAL_NT",
            Self::Diagonal1 => "DIAGONAL1",
            Self::Diagonal2 => "DIAGONAL2",
            Self::Diagonal3 => "DIAGONAL3",
            Self::Diagonal4 => "DIAGONAL4",
            Self::Vertical => "VERTICAL",
            Self::TextOnly => "TEXT_ONLY",
            Self::ValueOnly => "VALUE_ONLY",
        }
    }

    pub fn shows_text(self) -> bool {
        !matches!(self, Self::ValueOnly)
    }

    pub fn shows_value(self) -> bool {
        !matches!(self, Self::TextOnly)
    }

    pub fn parse(data: &str) -> Option<Self> {
        match data.trim().to_ascii_uppercase().as_str() {
            "HORIZONTAL" | "HORIZONTAL_TN" => Some(Self::HorizontalTn),
            "HORIZONTAL_NT" => Some(Self::HorizontalNt),
            "VERTICALS" | "HORIZONTAL_TAN" | "VERTICAL" => Some(Self::Vertical),
            "HORIZONTAL_TDAN" | "HORIZONTAL_TDANS" | "DIAGONAL1" => Some(Self::Diagonal1),
            "DIAGONAL2" => Some(Self::Diagonal2),
            "HORIZONTAL_TDAN2" | "HORIZONTAL_TDAN2S" | "DIAGONAL3" => Some(Self::Diagonal3),
            "DIAGONAL4" => Some(Self::Diagonal4),
            "TEXT_ONLY" => Some(Self::TextOnly),
            "VALUE_ONLY" => Some(Self::ValueOnly),
            _ => None,
        }
    }
}

pub struct IndentWriter {
    buf: String,
    indent: usize,
    next_is_list_item: bool,
}

impl IndentWriter {
    pub fn new() -> Self {
        Self {
            buf: String::new(),
            indent: 0,
            next_is_list_item: false,
        }
    }

    pub fn increase_indent(&mut self) {
        self.indent += 2;
    }

    pub fn decrease_indent(&mut self) {
        self.indent = self.indent.saturating_sub(2);
    }

    pub fn start_list_item(&mut self) {
        self.indent += 4;
        self.next_is_list_item = true;
    }

    pub fn end_list_item(&mut self) {
        self.indent = self.indent.saturating_sub(4);
        self.next_is_list_item = false;
    }

    pub fn println_empty(&mut self) {
        self.buf.push('\n');
    }

    pub fn println(&mut self, val: &str) {
        if self.next_is_list_item {
            for _ in 0..self.indent.saturating_sub(2) {
                self.buf.push(' ');
            }
            self.buf.push_str("- ");
            self.next_is_list_item = false;
        } else {
            for _ in 0..self.indent {
                self.buf.push(' ');
            }
        }
        self.buf.push_str(val);
        self.buf.push('\n');
    }

    pub fn into_string(self) -> String {
        self.buf
    }
}

#[derive(Debug, Clone)]
pub struct Configuration {
    pub path: Option<PathBuf>,
    pub overlay: bool,
    pub update_rate: UpdateRate,
    pub enable_modifiers: bool,
    pub track_all_keys: bool,
    pub track_all_buttons: bool,
    pub windowed: bool,
    pub position: PositionSettings,
    pub theme: ThemeSettings,
    pub commands: CommandSettings,
    pub layout: LayoutSettings,
    pub stats_saving: StatsSavingSettings,
    pub graphs: Vec<GraphPanelSettings>,
    pub panels: Vec<SpecialPanelSettings>,
    pub keys: Vec<KeyPanelSettings>,
}

impl Default for Configuration {
    fn default() -> Self {
        Self {
            path: None,
            overlay: false,
            update_rate: UpdateRate::Ms100,
            enable_modifiers: false,
            track_all_keys: false,
            track_all_buttons: false,
            windowed: false,
            position: PositionSettings::default(),
            theme: ThemeSettings::default(),
            commands: CommandSettings::default(),
            layout: LayoutSettings::default(),
            stats_saving: StatsSavingSettings::default(),
            graphs: Vec::new(),
            panels: vec![
                SpecialPanelSettings::Max(MaxPanelSettings::default()),
                SpecialPanelSettings::Avg(AveragePanelSettings::default()),
                SpecialPanelSettings::Current(CurrentPanelSettings::default()),
            ],
            keys: Vec::new(),
        }
    }
}

impl Configuration {
    pub fn empty_for_parse(path: Option<PathBuf>) -> Self {
        Self {
            path,
            panels: Vec::new(),
            ..Self::default()
        }
    }

    pub fn is_valid(&self) -> bool {
        !self.graphs.is_empty() || !self.panels.is_empty() || !self.keys.is_empty()
    }

    pub fn get_layout_components(&self) -> Vec<(i32, i32, i32, i32)> {
        let mut res = Vec::new();
        for p in &self.panels {
            res.push(p.loc());
        }
        for k in &self.keys {
            res.push(k.loc());
        }
        for g in &self.graphs {
            res.push(g.loc());
        }
        res
    }

    pub fn write_to_string(&self, save_pos: bool, frame_pos: Option<(i32, i32)>) -> String {
        let mut out = IndentWriter::new();
        out.println(&format!("version: {}", APP_VERSION));
        out.println_empty();
        out.println("# General");
        out.println(&format!("overlay: {}", self.overlay));
        out.println(&format!("trackAllKeys: {}", self.track_all_keys));
        out.println(&format!("trackAllButtons: {}", self.track_all_buttons));
        out.println(&format!("updateRate: {}", self.update_rate.ms()));
        out.println(&format!("enableKeyModifierCombinations: {}", self.enable_modifiers));
        out.println(&format!("windowed: {}", self.windowed));

        if save_pos {
            if let Some((px, py)) = frame_pos {
                let mut pos = self.position.clone();
                pos.x = px.max(0);
                pos.y = py.max(0);
                pos.parsed = true;
                out.println_empty();
                out.println("frame:");
                out.increase_indent();
                pos.write_items(&mut out);
                out.decrease_indent();
            }
        }

        out.println_empty();
        out.println("theme:");
        out.increase_indent();
        self.theme.write_items(&mut out);
        out.decrease_indent();

        out.println_empty();
        out.println("commands:");
        out.increase_indent();
        self.commands.write_items(&mut out);
        out.decrease_indent();

        out.println_empty();
        out.println("layout:");
        out.increase_indent();
        self.layout.write_items(&mut out);
        out.decrease_indent();

        out.println_empty();
        out.println("statsSaving:");
        out.increase_indent();
        self.stats_saving.write_items(&mut out);
        out.decrease_indent();

        out.println_empty();
        out.println("graphs:");
        for g in &self.graphs {
            out.start_list_item();
            g.write_items(&mut out);
            out.end_list_item();
        }

        out.println_empty();
        out.println("panels:");
        for p in &self.panels {
            out.start_list_item();
            p.write_items(&mut out);
            out.end_list_item();
        }

        out.println_empty();
        out.println("keys:");
        for k in &self.keys {
            out.start_list_item();
            k.write_items(&mut out);
            out.end_list_item();
        }

        out.into_string()
    }

    pub fn save_to_file(&self, dest: &Path, save_pos: bool, frame_pos: Option<(i32, i32)>) -> std::io::Result<()> {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        let content = self.write_to_string(save_pos, frame_pos);
        let mut f = fs::File::create(dest)?;
        f.write_all(content.as_bytes())?;
        Ok(())
    }
}

pub struct ParseResult {
    pub config: Configuration,
    pub default_used: bool,
}

pub fn parse_config_file(path: &Path) -> Result<ParseResult, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Failed to read file: {}", e))?;
    parse_config_str(&text, Some(path.to_path_buf()))
}

pub fn parse_config_str(text: &str, path: Option<PathBuf>) -> Result<ParseResult, String> {
    let lines: Vec<&str> = text.lines().collect();
    if lines.is_empty() {
        return Err("Empty config file".to_string());
    }

    let mut idx = 0;
    let version = if lines[0].starts_with("version:") {
        idx = 1;
        Version::parse(&lines[0][8..])
    } else {
        Version::UNKNOWN
    };

    let mut config = Configuration::empty_for_parse(path);
    let mut default_used = false;
    let is_legacy = version.is_before(8, 8);

    // Legacy pre-populated panels/graph if version < 8.8
    let mut legacy_max = if is_legacy { Some(MaxPanelSettings::default()) } else { None };
    let mut legacy_avg = if is_legacy { Some(AveragePanelSettings::default()) } else { None };
    let mut legacy_cur = if is_legacy { Some(CurrentPanelSettings::default()) } else { None };
    let mut legacy_tot = if is_legacy { Some(TotalPanelSettings::default()) } else { None };
    let mut legacy_graph = if is_legacy { Some(LineGraphSettings::default()) } else { None };
    let mut show_max = true;
    let mut show_avg = true;
    let mut show_cur = true;
    let mut show_tot = true;
    let mut graph_enabled = true;

    while idx < lines.len() {
        let raw_line = lines[idx];
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            idx += 1;
            continue;
        }

        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim();
            match key {
                "overlay" => {
                    if let Some(b) = parse_bool(val) { config.overlay = b; } else { default_used = true; }
                }
                "trackAllKeys" => {
                    if let Some(b) = parse_bool(val) {
                        config.track_all_keys = b;
                        if version.is_before(8, 2) {
                            config.track_all_buttons = b;
                        }
                    } else {
                        default_used = true;
                    }
                }
                "trackAllButtons" => {
                    if let Some(b) = parse_bool(val) { config.track_all_buttons = b; } else { default_used = true; }
                }
                "updateRate" => {
                    if let Ok(ms) = val.parse::<i32>() {
                        if let Some(r) = UpdateRate::from_ms(ms) {
                            config.update_rate = r;
                        } else {
                            default_used = true;
                        }
                    } else {
                        default_used = true;
                    }
                }
                "enableKeyModifierCombinations" => {
                    if let Some(b) = parse_bool(val) { config.enable_modifiers = b; } else { default_used = true; }
                }
                "windowed" => {
                    if let Some(b) = parse_bool(val) { config.windowed = b; } else { default_used = true; }
                }
                "frame" => {
                    idx += 1;
                    let map = read_group_lines(&lines, &mut idx);
                    default_used |= config.position.parse_map(&map);
                    continue;
                }
                "theme" => {
                    idx += 1;
                    let map = read_group_lines(&lines, &mut idx);
                    default_used |= config.theme.parse_map(&map);
                    continue;
                }
                "commands" => {
                    idx += 1;
                    let map = read_group_lines(&lines, &mut idx);
                    default_used |= config.commands.parse_map(&map);
                    continue;
                }
                "layout" => {
                    idx += 1;
                    let map = read_group_lines(&lines, &mut idx);
                    default_used |= config.layout.parse_map(&map);
                    continue;
                }
                "statsSaving" => {
                    idx += 1;
                    let map = read_group_lines(&lines, &mut idx);
                    default_used |= config.stats_saving.parse_map(&map);
                    continue;
                }
                "graphs" => {
                    idx += 1;
                    let items = read_list_items(&lines, &mut idx);
                    for item in items {
                        let map = build_list_map(&item);
                        let (g, du) = GraphPanelSettings::construct(&map);
                        default_used |= du;
                        config.graphs.push(g);
                    }
                    continue;
                }
                "panels" => {
                    idx += 1;
                    let items = read_list_items(&lines, &mut idx);
                    for item in items {
                        let map = build_list_map(&item);
                        let (p_opt, du) = SpecialPanelSettings::construct(&map);
                        default_used |= du;
                        if let Some(p) = p_opt {
                            config.panels.push(p);
                        }
                    }
                    continue;
                }
                "keys" => {
                    idx += 1;
                    let items = read_list_items(&lines, &mut idx);
                    for item in items {
                        let (k_opt, du) = KeyPanelSettings::construct_legacy_compatible(&item);
                        default_used |= du;
                        if let Some(k) = k_opt {
                            config.keys.push(k);
                        }
                    }
                    continue;
                }
                // Legacy < 8.8 top-level keys
                _ if is_legacy => {
                    default_used |= parse_legacy_key(
                        key,
                        val,
                        &mut config,
                        &mut legacy_max,
                        &mut legacy_avg,
                        &mut legacy_cur,
                        &mut legacy_tot,
                        &mut legacy_graph,
                        &mut show_max,
                        &mut show_avg,
                        &mut show_cur,
                        &mut show_tot,
                        &mut graph_enabled,
                    );
                }
                _ => {
                    default_used = true;
                }
            }
        } else {
            default_used = true;
        }
        idx += 1;
    }

    if is_legacy {
        if show_max {
            if let Some(p) = legacy_max { config.panels.push(SpecialPanelSettings::Max(p)); }
        }
        if show_avg {
            if let Some(p) = legacy_avg { config.panels.push(SpecialPanelSettings::Avg(p)); }
        }
        if show_cur {
            if let Some(p) = legacy_cur { config.panels.push(SpecialPanelSettings::Current(p)); }
        }
        if show_tot {
            if let Some(p) = legacy_tot { config.panels.push(SpecialPanelSettings::Total(p)); }
        }
        if graph_enabled {
            if let Some(g) = legacy_graph { config.graphs.push(GraphPanelSettings::Line(g)); }
        }
    }

    // Legacy conversions (< 8.9): graph backlog was in frames
    if version.is_before(8, 9) {
        let rate_ms = config.update_rate.ms();
        for g in &mut config.graphs {
            if let GraphPanelSettings::Line(ref mut lg) = g {
                lg.backlog = lg.backlog.saturating_mul(rate_ms).max(2);
            }
        }
    }

    Ok(ParseResult { config, default_used })
}

fn read_group_lines(lines: &[&str], idx: &mut usize) -> HashMap<String, String> {
    let mut map = HashMap::new();
    while *idx < lines.len() {
        let line = lines[*idx];
        if line.starts_with("  ") && line.contains(':') && !line.starts_with("  - ") {
            if let Some((k, v)) = line.trim().split_once(':') {
                map.insert(k.trim().to_string(), v.trim().to_string());
            }
            *idx += 1;
        } else {
            break;
        }
    }
    map
}

fn read_list_items(lines: &[&str], idx: &mut usize) -> Vec<Vec<String>> {
    let mut items: Vec<Vec<String>> = Vec::new();
    let mut current: Option<Vec<String>> = None;
    while *idx < lines.len() {
        let line = lines[*idx];
        if line.starts_with("  - ") {
            if let Some(prev) = current.take() {
                items.push(prev);
            }
            current = Some(vec![line[4..].trim().to_string()]);
            *idx += 1;
        } else if line.starts_with("    ") {
            if let Some(ref mut cur) = current {
                cur.push(line.trim().to_string());
            }
            *idx += 1;
        } else {
            break;
        }
    }
    if let Some(prev) = current {
        items.push(prev);
    }
    items
}

pub fn build_list_map(item: &[String]) -> HashMap<String, String> {
    let mut map = HashMap::new();
    for line in item {
        if let Some((k, v)) = line.split_once(':') {
            map.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    map
}

pub fn parse_bool(s: &str) -> Option<bool> {
    if s.eq_ignore_ascii_case("true") {
        Some(true)
    } else if s.eq_ignore_ascii_case("false") {
        Some(false)
    } else {
        None
    }
}

pub fn get_default_config_path() -> Option<PathBuf> {
    if let Some(p) = read_reg_sz(HKEY_CURRENT_USER, "Software\\KeysPerSecond", "defaultConfig") {
        if !p.is_empty() {
            return Some(PathBuf::from(p));
        }
    }
    // Fallback to Java Preferences location
    if let Some(p) = read_reg_sz(HKEY_CURRENT_USER, "Software\\JavaSoft\\Prefs\\dev\\roanh\\kps", "default/Config")
        .or_else(|| read_reg_sz(HKEY_CURRENT_USER, "Software\\JavaSoft\\Prefs\\dev\\roanh\\kps", "defaultConfig"))
    {
        let decoded = decode_java_prefs(&p);
        if !decoded.is_empty() {
            return Some(PathBuf::from(decoded));
        }
    }
    None
}

fn decode_java_prefs(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '/' {
            if let Some(next) = chars.next() {
                if next == '/' {
                    out.push('/');
                } else {
                    out.push(next.to_ascii_uppercase());
                }
            }
        } else {
            out.push(c);
        }
    }
    out
}

pub fn set_default_config_path(path: Option<&Path>) -> Result<(), String> {
    match path {
        Some(p) => {
            let s = p.to_string_lossy();
            write_reg_sz(HKEY_CURRENT_USER, "Software\\KeysPerSecond", "defaultConfig", &s)
        }
        None => delete_reg_val(HKEY_CURRENT_USER, "Software\\KeysPerSecond", "defaultConfig"),
    }
}

pub fn quick_load_configuration(cli_config: Option<&str>) -> Result<Option<Configuration>, String> {
    if let Some(arg) = cli_config {
        let path = Path::new(arg);
        if path.exists() {
            let res = parse_config_file(path)?;
            return Ok(Some(res.config));
        } else {
            return Err("Failed to load the requested configuration file.".to_string());
        }
    }
    if let Some(def_path) = get_default_config_path() {
        if def_path.exists() {
            let res = parse_config_file(&def_path)?;
            return Ok(Some(res.config));
        }
    }
    Ok(None)
}

fn to_wide_null(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn read_reg_sz(root: HKEY, subkey: &str, value: &str) -> Option<String> {
    unsafe {
        let subkey_w = to_wide_null(subkey);
        let value_w = to_wide_null(value);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_READ, &mut hkey).is_err() {
            return None;
        }
        let mut size: u32 = 0;
        let mut reg_type = REG_SZ;
        let ok = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut reg_type),
            None,
            Some(&mut size),
        );
        if ok.is_err() || size == 0 {
            let _ = RegCloseKey(hkey);
            return None;
        }
        let mut buf = vec![0u16; (size as usize) / 2 + 1];
        let ok2 = RegQueryValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            None,
            Some(&mut reg_type),
            Some(buf.as_mut_ptr() as *mut u8),
            Some(&mut size),
        );
        let _ = RegCloseKey(hkey);
        if ok2.is_err() {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

fn write_reg_sz(root: HKEY, subkey: &str, value: &str, data: &str) -> Result<(), String> {
    unsafe {
        let subkey_w = to_wide_null(subkey);
        let value_w = to_wide_null(value);
        let data_w = to_wide_null(data);
        let mut hkey = HKEY::default();
        RegCreateKeyExW(
            root,
            PCWSTR(subkey_w.as_ptr()),
            0,
            PWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()
        .map_err(|e| format!("RegCreateKeyExW failed: {}", e))?;

        let byte_len = (data_w.len() * 2) as u32;
        let res = RegSetValueExW(
            hkey,
            PCWSTR(value_w.as_ptr()),
            0,
            REG_SZ,
            Some(std::slice::from_raw_parts(data_w.as_ptr() as *const u8, byte_len as usize)),
        );
        let _ = RegCloseKey(hkey);
        res.ok().map_err(|e| format!("RegSetValueExW failed: {}", e))
    }
}

fn delete_reg_val(root: HKEY, subkey: &str, value: &str) -> Result<(), String> {
    unsafe {
        let subkey_w = to_wide_null(subkey);
        let value_w = to_wide_null(value);
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(root, PCWSTR(subkey_w.as_ptr()), 0, KEY_WRITE, &mut hkey).is_ok() {
            let _ = RegDeleteValueW(hkey, PCWSTR(value_w.as_ptr()));
            let _ = RegCloseKey(hkey);
        }
        Ok(())
    }
}
