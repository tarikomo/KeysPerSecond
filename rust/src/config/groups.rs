use std::collections::HashMap;
use std::path::PathBuf;

use crate::command_keys::{get_extended_key_code, get_panel_name, VC_T, VC_U, VC_Y};
use crate::config::{build_list_map, parse_bool, IndentWriter, RenderingMode, ThemeColor};

#[derive(Debug, Clone)]
pub struct PositionSettings {
    pub x: i32,
    pub y: i32,
    pub parsed: bool,
}

impl Default for PositionSettings {
    fn default() -> Self {
        Self { x: 0, y: 0, parsed: false }
    }
}

impl PositionSettings {
    pub fn parse_map(&mut self, map: &HashMap<String, String>) -> bool {
        let mut du = false;
        let mut x_ok = false;
        let mut y_ok = false;
        if let Some(v) = map.get("x") {
            if let Ok(n) = v.parse::<i32>() {
                if n >= 0 { self.x = n; x_ok = true; } else { self.x = 0; du = true; }
            } else { self.x = 0; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("y") {
            if let Ok(n) = v.parse::<i32>() {
                if n >= 0 { self.y = n; y_ok = true; } else { self.y = 0; du = true; }
            } else { self.y = 0; du = true; }
        } else { du = true; }
        self.parsed = x_ok && y_ok;
        du
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("x: {}", self.x));
        out.println(&format!("y: {}", self.y));
    }
}

#[derive(Debug, Clone)]
pub struct ThemeSettings {
    pub custom_colors: bool,
    pub foreground: ThemeColor,
    pub background: ThemeColor,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            custom_colors: false,
            foreground: ThemeColor::new(0, 255, 255, 1.0),
            background: ThemeColor::new(0, 0, 0, 1.0),
        }
    }
}

impl ThemeSettings {
    pub fn get_foreground(&self) -> ThemeColor {
        if self.custom_colors { self.foreground } else { ThemeColor::new(0, 255, 255, 1.0) }
    }

    pub fn get_background(&self) -> ThemeColor {
        if self.custom_colors { self.background } else { ThemeColor::new(0, 0, 0, 1.0) }
    }

    pub fn is_transparency_required(&self) -> bool {
        self.custom_colors && (self.foreground.alpha != 1.0 || self.background.alpha != 1.0)
    }

    pub fn parse_map(&mut self, map: &HashMap<String, String>) -> bool {
        let mut du = false;
        if let Some(v) = map.get("customColors") {
            if let Some(b) = parse_bool(v) { self.custom_colors = b; } else { self.custom_colors = false; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("foreground") {
            if self.foreground.parse_into(v) { self.foreground = ThemeColor::new(0, 255, 255, 1.0); du = true; }
        } else { du = true; }
        if let Some(v) = map.get("background") {
            if self.background.parse_into(v) { self.background = ThemeColor::new(0, 0, 0, 1.0); du = true; }
        } else { du = true; }
        du
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("customColors: {}", self.custom_colors));
        out.println(&format!("foreground: {}", self.foreground.to_hex()));
        out.println(&format!("background: {}", self.background.to_hex()));
    }
}

#[derive(Debug, Clone)]
pub struct CommandSettings {
    pub reset_stats: Option<i32>,
    pub exit: Option<i32>,
    pub reset_totals: Option<i32>,
    pub hide: Option<i32>,
    pub pause: Option<i32>,
    pub reload: Option<i32>,
}

impl Default for CommandSettings {
    fn default() -> Self {
        Self {
            reset_stats: None,
            exit: Some(get_extended_key_code(VC_U, false, true, false)),
            reset_totals: None,
            hide: Some(get_extended_key_code(VC_Y, false, true, false)),
            pause: Some(get_extended_key_code(VC_T, false, true, false)),
            reload: None,
        }
    }
}

impl CommandSettings {
    pub fn parse_command_key(val: &str) -> Result<Option<i32>, ()> {
        let trimmed = val.trim();
        if trimmed.eq_ignore_ascii_case("unbound") {
            return Ok(None);
        }
        // Legacy: [keycode=...,ctrl=...,alt=...]
        if trimmed.starts_with("[keycode=") && trimmed.ends_with(']') {
            let inner = &trimmed[1..trimmed.len() - 1];
            let mut keycode = None;
            let mut ctrl = None;
            let mut alt = None;
            for part in inner.split(',') {
                if let Some((k, v)) = part.split_once('=') {
                    match k.trim() {
                        "keycode" => keycode = v.trim().parse::<i32>().ok(),
                        "ctrl" => ctrl = parse_bool(v.trim()),
                        "alt" => alt = parse_bool(v.trim()),
                        _ => {}
                    }
                }
            }
            if let (Some(kc), Some(c), Some(a)) = (keycode, ctrl, alt) {
                return Ok(Some(get_extended_key_code(kc, false, c, a)));
            }
            return Err(());
        }
        trimmed.parse::<i32>().map(Some).map_err(|_| ())
    }

    pub fn format_command_key(val: Option<i32>) -> String {
        match val {
            None => "unbound".to_string(),
            Some(c) => c.to_string(),
        }
    }

    pub fn parse_map(&mut self, map: &HashMap<String, String>) -> bool {
        let mut du = false;
        let def = Self::default();
        if let Some(v) = map.get("resetStats") {
            match Self::parse_command_key(v) { Ok(k) => self.reset_stats = k, Err(_) => { self.reset_stats = def.reset_stats; du = true; } }
        } else { du = true; }
        if let Some(v) = map.get("exit") {
            match Self::parse_command_key(v) { Ok(k) => self.exit = k, Err(_) => { self.exit = def.exit; du = true; } }
        } else { du = true; }
        if let Some(v) = map.get("resetTotals") {
            match Self::parse_command_key(v) { Ok(k) => self.reset_totals = k, Err(_) => { self.reset_totals = def.reset_totals; du = true; } }
        } else { du = true; }
        if let Some(v) = map.get("hide") {
            match Self::parse_command_key(v) { Ok(k) => self.hide = k, Err(_) => { self.hide = def.hide; du = true; } }
        } else { du = true; }
        if let Some(v) = map.get("pause") {
            match Self::parse_command_key(v) { Ok(k) => self.pause = k, Err(_) => { self.pause = def.pause; du = true; } }
        } else { du = true; }
        if let Some(v) = map.get("reload") {
            match Self::parse_command_key(v) { Ok(k) => self.reload = k, Err(_) => { self.reload = def.reload; du = true; } }
        } else { du = true; }
        du
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("resetStats: {}", Self::format_command_key(self.reset_stats)));
        out.println(&format!("exit: {}", Self::format_command_key(self.exit)));
        out.println(&format!("resetTotals: {}", Self::format_command_key(self.reset_totals)));
        out.println(&format!("hide: {}", Self::format_command_key(self.hide)));
        out.println(&format!("pause: {}", Self::format_command_key(self.pause)));
        out.println(&format!("reload: {}", Self::format_command_key(self.reload)));
    }
}

#[derive(Debug, Clone)]
pub struct LayoutSettings {
    pub cell_size: i32,
    pub border_offset: i32,
}

impl Default for LayoutSettings {
    fn default() -> Self {
        Self { cell_size: 22, border_offset: 2 }
    }
}

impl LayoutSettings {
    pub fn validate(&mut self) -> bool {
        if self.border_offset > self.cell_size - 4 {
            self.border_offset = (self.cell_size - 4).max(0);
            true
        } else {
            false
        }
    }

    pub fn parse_map(&mut self, map: &HashMap<String, String>) -> bool {
        let mut du = false;
        if let Some(v) = map.get("cellSize") {
            if let Ok(n) = v.parse::<i32>() {
                if n >= 4 { self.cell_size = n; } else { self.cell_size = 22; du = true; }
            } else { self.cell_size = 22; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("borderOffset") {
            if let Ok(n) = v.parse::<i32>() {
                if n >= 0 { self.border_offset = n; } else { self.border_offset = 2; du = true; }
            } else { self.border_offset = 2; du = true; }
        } else { du = true; }
        du |= self.validate();
        du
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("cellSize: {}", self.cell_size));
        out.println(&format!("borderOffset: {}", self.border_offset));
    }
}

#[derive(Debug, Clone)]
pub struct StatsSavingSettings {
    pub auto_save: bool,
    pub auto_destination: String,
    pub auto_format: String,
    pub auto_interval: i64,
    pub save_on_exit: bool,
    pub load_on_launch: bool,
    pub save_file: String,
}

fn user_home_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

impl Default for StatsSavingSettings {
    fn default() -> Self {
        let home = user_home_dir();
        Self {
            auto_save: false,
            auto_destination: home.join("kpsstats").to_string_lossy().to_string(),
            auto_format: "'kps stats' yyyy-MM-dd HH.mm.ss'.kpsstats'".to_string(),
            auto_interval: 600_000,
            save_on_exit: false,
            load_on_launch: false,
            save_file: home.join("stats.kpsstats").to_string_lossy().to_string(),
        }
    }
}

pub fn is_valid_path(s: &str) -> bool {
    // Reject invalid Windows filename chars outside drive prefix
    let check = if s.len() >= 2 && s.as_bytes()[1] == b':' { &s[2..] } else { s };
    !check.chars().any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*') || (c as u32) < 32)
}

impl StatsSavingSettings {
    pub fn parse_map(&mut self, map: &HashMap<String, String>) -> bool {
        let mut du = false;
        let def = Self::default();
        if let Some(v) = map.get("autoSave") {
            if let Some(b) = parse_bool(v) { self.auto_save = b; } else { self.auto_save = def.auto_save; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("autoDestination") {
            if is_valid_path(v) { self.auto_destination = v.clone(); } else { self.auto_destination = def.auto_destination.clone(); du = true; }
        } else { du = true; }
        if let Some(v) = map.get("autoFormat") {
            if is_valid_path(v) { self.auto_format = v.clone(); } else { self.auto_format = def.auto_format.clone(); du = true; }
        } else { du = true; }
        if let Some(v) = map.get("autoInterval") {
            if let Ok(n) = v.parse::<i64>() {
                if n >= 1 { self.auto_interval = n; } else { self.auto_interval = def.auto_interval; du = true; }
            } else { self.auto_interval = def.auto_interval; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("saveOnExit") {
            if let Some(b) = parse_bool(v) { self.save_on_exit = b; } else { self.save_on_exit = def.save_on_exit; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("loadOnLaunch") {
            if let Some(b) = parse_bool(v) { self.load_on_launch = b; } else { self.load_on_launch = def.load_on_launch; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("saveFile") {
            if is_valid_path(v) { self.save_file = v.clone(); } else { self.save_file = def.save_file.clone(); du = true; }
        } else { du = true; }
        du
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("autoSave: {}", self.auto_save));
        out.println(&format!("autoDestination: {}", self.auto_destination));
        out.println(&format!("autoFormat: {}", self.auto_format));
        out.println(&format!("autoInterval: {}", self.auto_interval));
        out.println(&format!("saveOnExit: {}", self.save_on_exit));
        out.println(&format!("loadOnLaunch: {}", self.load_on_launch));
        out.println(&format!("saveFile: {}", self.save_file));
    }
}

#[derive(Debug, Clone)]
pub struct BasePanelConfig {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub name: String,
    pub def_x: i32,
    pub def_y: i32,
    pub def_w: i32,
    pub def_h: i32,
    pub def_name: &'static str,
}

impl BasePanelConfig {
    pub fn new(x: i32, y: i32, w: i32, h: i32, def_name: &'static str) -> Self {
        Self {
            x, y, width: w, height: h, name: def_name.to_string(),
            def_x: x, def_y: y, def_w: w, def_h: h, def_name,
        }
    }

    pub fn validate(&mut self) -> bool {
        let mut du = false;
        if self.x == -1 && self.width == -1 {
            self.x = self.def_x;
            self.width = self.def_w;
            du = true;
        }
        if self.y == -1 && self.height == -1 {
            self.y = self.def_y;
            self.height = self.def_h;
            du = true;
        }
        du
    }

    pub fn parse_map(&mut self, map: &HashMap<String, String>) -> bool {
        let mut du = false;
        if let Some(v) = map.get("name") { self.name = v.clone(); } else { self.name = self.def_name.to_string(); du = true; }
        if let Some(v) = map.get("x") {
            if let Ok(n) = v.parse::<i32>() { if n >= -1 { self.x = n; } else { self.x = self.def_x; du = true; } } else { self.x = self.def_x; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("y") {
            if let Ok(n) = v.parse::<i32>() { if n >= -1 { self.y = n; } else { self.y = self.def_y; du = true; } } else { self.y = self.def_y; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("width") {
            if let Ok(n) = v.parse::<i32>() { if n >= -1 { self.width = n; } else { self.width = self.def_w; du = true; } } else { self.width = self.def_w; du = true; }
        } else { du = true; }
        if let Some(v) = map.get("height") {
            if let Ok(n) = v.parse::<i32>() { if n >= -1 { self.height = n; } else { self.height = self.def_h; du = true; } } else { self.height = self.def_h; du = true; }
        } else { du = true; }
        du |= self.validate();
        du
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("name: {}", self.name));
        out.println(&format!("x: {}", self.x));
        out.println(&format!("y: {}", self.y));
        out.println(&format!("width: {}", self.width));
        out.println(&format!("height: {}", self.height));
    }
}

#[derive(Debug, Clone)]
pub struct MaxPanelSettings {
    pub base: BasePanelConfig,
    pub mode: RenderingMode,
}

impl Default for MaxPanelSettings {
    fn default() -> Self {
        Self { base: BasePanelConfig::new(-1, 0, 2, 3, "MAX"), mode: RenderingMode::Vertical }
    }
}

#[derive(Debug, Clone)]
pub struct AveragePanelSettings {
    pub base: BasePanelConfig,
    pub mode: RenderingMode,
    pub precision: i32,
}

impl Default for AveragePanelSettings {
    fn default() -> Self {
        Self { base: BasePanelConfig::new(-1, 0, 2, 3, "AVG"), mode: RenderingMode::Vertical, precision: 0 }
    }
}

impl AveragePanelSettings {
    pub fn format_avg(&self, avg: f64) -> String {
        format!("{:.*}", self.precision as usize, avg)
    }
}

#[derive(Debug, Clone)]
pub struct CurrentPanelSettings {
    pub base: BasePanelConfig,
    pub mode: RenderingMode,
}

impl Default for CurrentPanelSettings {
    fn default() -> Self {
        Self { base: BasePanelConfig::new(-1, 0, 2, 3, "KPS"), mode: RenderingMode::Vertical }
    }
}

#[derive(Debug, Clone)]
pub struct TotalPanelSettings {
    pub base: BasePanelConfig,
    pub mode: RenderingMode,
}

impl Default for TotalPanelSettings {
    fn default() -> Self {
        Self { base: BasePanelConfig::new(-1, 0, 2, 3, "TOT"), mode: RenderingMode::Vertical }
    }
}

#[derive(Debug, Clone)]
pub struct LastPanelSettings {
    pub base: BasePanelConfig,
    pub mode: RenderingMode,
    pub units: i32,
    pub show_millis: bool,
}

impl Default for LastPanelSettings {
    fn default() -> Self {
        Self {
            base: BasePanelConfig::new(-1, 0, 2, 3, "LST"),
            mode: RenderingMode::Vertical,
            units: 1,
            show_millis: false,
        }
    }
}

#[derive(Debug, Clone)]
pub enum SpecialPanelSettings {
    Max(MaxPanelSettings),
    Avg(AveragePanelSettings),
    Current(CurrentPanelSettings),
    Total(TotalPanelSettings),
    Last(LastPanelSettings),
}

impl SpecialPanelSettings {
    pub fn type_key(&self) -> &'static str {
        match self {
            Self::Max(_) => "max",
            Self::Avg(_) => "avg",
            Self::Current(_) => "current",
            Self::Total(_) => "total",
            Self::Last(_) => "last",
        }
    }

    pub fn base(&self) -> &BasePanelConfig {
        match self {
            Self::Max(s) => &s.base,
            Self::Avg(s) => &s.base,
            Self::Current(s) => &s.base,
            Self::Total(s) => &s.base,
            Self::Last(s) => &s.base,
        }
    }

    pub fn base_mut(&mut self) -> &mut BasePanelConfig {
        match self {
            Self::Max(s) => &mut s.base,
            Self::Avg(s) => &mut s.base,
            Self::Current(s) => &mut s.base,
            Self::Total(s) => &mut s.base,
            Self::Last(s) => &mut s.base,
        }
    }

    pub fn mode(&self) -> RenderingMode {
        match self {
            Self::Max(s) => s.mode,
            Self::Avg(s) => s.mode,
            Self::Current(s) => s.mode,
            Self::Total(s) => s.mode,
            Self::Last(s) => s.mode,
        }
    }

    pub fn set_mode(&mut self, mode: RenderingMode) {
        match self {
            Self::Max(s) => s.mode = mode,
            Self::Avg(s) => s.mode = mode,
            Self::Current(s) => s.mode = mode,
            Self::Total(s) => s.mode = mode,
            Self::Last(s) => s.mode = mode,
        }
    }

    pub fn loc(&self) -> (i32, i32, i32, i32) {
        let b = self.base();
        (b.x, b.y, b.width, b.height)
    }

    pub fn construct(map: &HashMap<String, String>) -> (Option<Self>, bool) {
        let mut du = false;
        let t = match map.get("type").map(|s| s.as_str()) {
            Some("max") => Self::Max(MaxPanelSettings::default()),
            Some("avg") => Self::Avg(AveragePanelSettings::default()),
            Some("current") => Self::Current(CurrentPanelSettings::default()),
            Some("total") => Self::Total(TotalPanelSettings::default()),
            Some("last") => Self::Last(LastPanelSettings::default()),
            _ => return (None, true),
        };
        let mut panel = t;
        du |= panel.base_mut().parse_map(map);
        if let Some(v) = map.get("mode") {
            if let Some(m) = RenderingMode::parse(v) { panel.set_mode(m); } else { du = true; }
        } else { du = true; }

        match &mut panel {
            Self::Avg(ref mut s) => {
                if let Some(v) = map.get("precision") {
                    if let Ok(p) = v.parse::<i32>() {
                        if (0..=3).contains(&p) { s.precision = p; } else { s.precision = 0; du = true; }
                    } else { s.precision = 0; du = true; }
                } else { du = true; }
            }
            Self::Last(ref mut s) => {
                if let Some(v) = map.get("units") {
                    if let Ok(u) = v.parse::<i32>() {
                        if (1..=4).contains(&u) { s.units = u; } else { s.units = 1; du = true; }
                    } else { s.units = 1; du = true; }
                } else { du = true; }
                if let Some(v) = map.get("showMillis") {
                    if let Some(b) = parse_bool(v) { s.show_millis = b; } else { s.show_millis = false; du = true; }
                } else { du = true; }
            }
            _ => {}
        }

        (Some(panel), du)
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("type: {}", self.type_key()));
        self.base().write_items(out);
        out.println(&format!("mode: {}", self.mode().config_name()));
        match self {
            Self::Avg(s) => out.println(&format!("precision: {}", s.precision)),
            Self::Last(s) => {
                out.println(&format!("units: {}", s.units));
                out.println(&format!("showMillis: {}", s.show_millis));
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone)]
pub struct KeyPanelSettings {
    pub base: BasePanelConfig,
    pub mode: RenderingMode,
    pub keycode: i32,
    pub visible: bool,
}

impl Default for KeyPanelSettings {
    fn default() -> Self {
        Self {
            base: BasePanelConfig::new(-1, 0, 2, 3, ""),
            mode: RenderingMode::Vertical,
            keycode: 0,
            visible: true,
        }
    }
}

impl KeyPanelSettings {
    pub fn new(x: i32, y: i32, keycode: i32) -> Self {
        let name = get_panel_name(keycode);
        let mut base = BasePanelConfig::new(x, y, 2, 3, "");
        base.name = name;
        Self {
            base,
            mode: RenderingMode::Vertical,
            keycode,
            visible: true,
        }
    }

    pub fn loc(&self) -> (i32, i32, i32, i32) {
        (self.base.x, self.base.y, self.base.width, self.base.height)
    }

    pub fn parse_map(&mut self, map: &HashMap<String, String>) -> bool {
        let mut du = false;
        if let Some(v) = map.get("keycode") {
            if let Ok(kc) = v.parse::<i32>() { self.keycode = kc; } else { self.keycode = 0; du = true; }
        } else { du = true; }
        du |= self.base.parse_map(map);
        if let Some(v) = map.get("mode") {
            if let Some(m) = RenderingMode::parse(v) { self.mode = m; } else { du = true; }
        } else { du = true; }
        if let Some(v) = map.get("visible") {
            if let Some(b) = parse_bool(v) { self.visible = b; } else { self.visible = true; du = true; }
        } else { du = true; }
        du
    }

    pub fn construct_legacy_compatible(item: &[String]) -> (Option<Self>, bool) {
        if item.len() == 1 {
            let line = item[0].trim();
            if line.starts_with('[') && line.ends_with(']') {
                if let Some(k) = Self::parse_legacy_key_line(&line[1..line.len() - 1]) {
                    return (Some(k), false);
                }
            }
        }
        let map = build_list_map(item);
        let mut k = Self::default();
        let du = k.parse_map(&map);
        (Some(k), du)
    }

    fn parse_legacy_key_line(inner: &str) -> Option<Self> {
        let mut map = HashMap::new();
        // Parse key=val pairs; note name="..."
        if let Some(name_pos) = inner.find(",name=\"") {
            let before = &inner[..name_pos];
            let rest = &inner[name_pos + 7..];
            if !rest.ends_with('"') {
                return None;
            }
            let name_val = &rest[..rest.len() - 1];
            map.insert("name".to_string(), name_val.to_string());
            for part in before.split(',') {
                if let Some((k, v)) = part.split_once('=') {
                    map.insert(k.trim().to_string(), v.trim().to_string());
                }
            }
            let mut ks = Self::default();
            ks.parse_map(&map);
            return Some(ks);
        }
        None
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("keycode: {}", self.keycode));
        self.base.write_items(out);
        out.println(&format!("mode: {}", self.mode.config_name()));
        out.println(&format!("visible: {}", self.visible));
    }
}

#[derive(Debug, Clone)]
pub struct LineGraphSettings {
    pub base: BasePanelConfig,
    pub show_avg: bool,
    pub backlog: i32,
    pub max_value: i32,
}

impl Default for LineGraphSettings {
    fn default() -> Self {
        Self {
            base: BasePanelConfig::new(0, -1, -1, 3, "Line"),
            show_avg: true,
            backlog: 3000,
            max_value: i32::MAX,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScreenInfo {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

static SCREEN_CACHE: std::sync::Mutex<Vec<ScreenInfo>> = std::sync::Mutex::new(Vec::new());

/// Returns the cached monitor list (enumerated once, refreshed via `refresh_screens`).
pub fn get_screens() -> Vec<ScreenInfo> {
    let mut guard = SCREEN_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_empty() {
        *guard = enumerate_screens();
    }
    guard.clone()
}

/// Re-enumerates monitors (call on display configuration changes).
pub fn refresh_screens() {
    let fresh = enumerate_screens();
    let mut guard = SCREEN_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    *guard = fresh;
}

fn enumerate_screens() -> Vec<ScreenInfo> {
    use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
    use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW};

    unsafe extern "system" fn enum_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _lprect: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<ScreenInfo>);
        let mut mi = MONITORINFOEXW::default();
        mi.monitorInfo.cbSize = std::mem::size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(hmon, &mut mi.monitorInfo as *mut _ as *mut _).as_bool() {
            let r = mi.monitorInfo.rcMonitor;
            let len = mi.szDevice.iter().position(|&c| c == 0).unwrap_or(mi.szDevice.len());
            let id = String::from_utf16_lossy(&mi.szDevice[..len]);
            list.push(ScreenInfo {
                id,
                x: r.left,
                y: r.top,
                width: r.right - r.left,
                height: r.bottom - r.top,
            });
        }
        BOOL(1)
    }

    let mut screens = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(HDC::default(), None, Some(enum_proc), LPARAM(&mut screens as *mut _ as isize));
    }
    screens
}

#[derive(Debug, Clone)]
pub struct CursorGraphSettings {
    pub base: BasePanelConfig,
    pub display: String,
    pub backlog: i32,
}

impl Default for CursorGraphSettings {
    fn default() -> Self {
        let screens = get_screens();
        let display = screens.into_iter().next().map(|s| s.id).unwrap_or_default();
        Self {
            base: BasePanelConfig::new(0, -1, -1, 6, "Cursor"),
            display,
            backlog: 1000,
        }
    }
}

#[derive(Debug, Clone)]
pub enum GraphPanelSettings {
    Line(LineGraphSettings),
    Cursor(CursorGraphSettings),
}

impl GraphPanelSettings {
    pub fn type_key(&self) -> &'static str {
        match self {
            Self::Line(_) => "line",
            Self::Cursor(_) => "cursor",
        }
    }

    pub fn base(&self) -> &BasePanelConfig {
        match self {
            Self::Line(s) => &s.base,
            Self::Cursor(s) => &s.base,
        }
    }

    pub fn base_mut(&mut self) -> &mut BasePanelConfig {
        match self {
            Self::Line(s) => &mut s.base,
            Self::Cursor(s) => &mut s.base,
        }
    }

    pub fn loc(&self) -> (i32, i32, i32, i32) {
        let b = self.base();
        (b.x, b.y, b.width, b.height)
    }

    pub fn construct(map: &HashMap<String, String>) -> (Self, bool) {
        let mut du = false;
        let is_cursor = map.get("type").map(|s| s.as_str()) == Some("cursor");
        if is_cursor {
            let mut s = CursorGraphSettings::default();
            du |= s.base.parse_map(map);
            if let Some(v) = map.get("display") { s.display = v.clone(); } else { du = true; }
            if let Some(v) = map.get("backlog") {
                if let Ok(b) = v.parse::<i32>() {
                    if b >= 0 { s.backlog = b; } else { s.backlog = 1000; du = true; }
                } else { s.backlog = 1000; du = true; }
            } else { du = true; }
            (Self::Cursor(s), du)
        } else {
            let mut s = LineGraphSettings::default();
            du |= s.base.parse_map(map);
            if let Some(v) = map.get("showAvg") {
                if let Some(b) = parse_bool(v) { s.show_avg = b; } else { s.show_avg = true; du = true; }
            } else { du = true; }
            if let Some(v) = map.get("backlog") {
                if let Ok(b) = v.parse::<i32>() {
                    if b >= 2 { s.backlog = b; } else { s.backlog = 3000; du = true; }
                } else { s.backlog = 3000; du = true; }
            } else { du = true; }
            if let Some(v) = map.get("max") {
                if let Ok(m) = v.parse::<i32>() {
                    if m >= 1 { s.max_value = m; } else { s.max_value = i32::MAX; du = true; }
                } else { s.max_value = i32::MAX; du = true; }
            } else { du = true; }
            (Self::Line(s), du)
        }
    }

    pub fn write_items(&self, out: &mut IndentWriter) {
        out.println(&format!("type: {}", self.type_key()));
        self.base().write_items(out);
        match self {
            Self::Line(s) => {
                out.println(&format!("showAvg: {}", s.show_avg));
                out.println(&format!("backlog: {}", s.backlog));
                out.println(&format!("max: {}", s.max_value));
            }
            Self::Cursor(s) => {
                out.println(&format!("display: {}", s.display));
                out.println(&format!("backlog: {}", s.backlog));
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn parse_legacy_key(
    key: &str,
    val: &str,
    config: &mut crate::config::Configuration,
    legacy_max: &mut Option<MaxPanelSettings>,
    legacy_avg: &mut Option<AveragePanelSettings>,
    legacy_cur: &mut Option<CurrentPanelSettings>,
    legacy_tot: &mut Option<TotalPanelSettings>,
    legacy_graph: &mut Option<LineGraphSettings>,
    show_max: &mut bool,
    show_avg: &mut bool,
    show_cur: &mut bool,
    show_tot: &mut bool,
    graph_enabled: &mut bool,
) -> bool {
    match key {
        "showKeys" => parse_bool(val).is_none(),
        "showMax" => { if let Some(b) = parse_bool(val) { *show_max = b; false } else { true } }
        "showAvg" => { if let Some(b) = parse_bool(val) { *show_avg = b; false } else { true } }
        "showCur" => { if let Some(b) = parse_bool(val) { *show_cur = b; false } else { true } }
        "showTotal" => { if let Some(b) = parse_bool(val) { *show_tot = b; false } else { true } }
        "graphEnabled" => { if let Some(b) = parse_bool(val) { *graph_enabled = b; false } else { true } }
        "graphMode" => !val.eq_ignore_ascii_case("INLINE"),
        "graphPosition" => false,
        "customColors" => { if let Some(b) = parse_bool(val) { config.theme.custom_colors = b; false } else { true } }
        "foregroundColor" => config.theme.foreground.parse_into(val),
        "foregroundOpacity" => {
            if let Ok(a) = val.parse::<f32>() {
                if (0.0..=1.0).contains(&a) { config.theme.foreground.alpha = a; false } else { true }
            } else { true }
        }
        "backgroundColor" => config.theme.background.parse_into(val),
        "backgroundOpacity" => {
            if let Ok(a) = val.parse::<f32>() {
                if (0.0..=1.0).contains(&a) { config.theme.background.alpha = a; false } else { true }
            } else { true }
        }
        "cellSize" => {
            if let Ok(n) = val.parse::<i32>() { if n >= 4 { config.layout.cell_size = n; false } else { true } } else { true }
        }
        "borderOffset" => {
            if let Ok(n) = val.parse::<i32>() { if n >= 0 { config.layout.border_offset = n; false } else { true } } else { true }
        }
        "position" => {
            let trimmed = val.trim();
            if trimmed.starts_with("[x=") && trimmed.ends_with(']') {
                if let Some((xs, ys)) = trimmed[3..trimmed.len() - 1].split_once(",y=") {
                    if let (Ok(x), Ok(y)) = (xs.parse::<i32>(), ys.parse::<i32>()) {
                        config.position.x = x;
                        config.position.y = y;
                        config.position.parsed = true;
                        return false;
                    }
                }
            }
            true
        }
        "keyResetStats" => match CommandSettings::parse_command_key(val) { Ok(k) => { config.commands.reset_stats = k; false } Err(_) => true },
        "keyExit" => match CommandSettings::parse_command_key(val) { Ok(k) => { config.commands.exit = k; false } Err(_) => true },
        "keyResetTotals" => match CommandSettings::parse_command_key(val) { Ok(k) => { config.commands.reset_totals = k; false } Err(_) => true },
        "keyHide" => match CommandSettings::parse_command_key(val) { Ok(k) => { config.commands.hide = k; false } Err(_) => true },
        "keyPause" => match CommandSettings::parse_command_key(val) { Ok(k) => { config.commands.pause = k; false } Err(_) => true },
        "keyReload" => match CommandSettings::parse_command_key(val) { Ok(k) => { config.commands.reload = k; false } Err(_) => true },
        "autoSaveStats" => { if let Some(b) = parse_bool(val) { config.stats_saving.auto_save = b; false } else { true } }
        "statsDest" => { if is_valid_path(val) { config.stats_saving.auto_destination = val.to_string(); false } else { true } }
        "statsFormat" => { if is_valid_path(val) { config.stats_saving.auto_format = val.to_string(); false } else { true } }
        "statsSaveInterval" => { if let Ok(n) = val.parse::<i64>() { if n >= 1 { config.stats_saving.auto_interval = n; false } else { true } } else { true } }
        "saveStatsOnExit" => { if let Some(b) = parse_bool(val) { config.stats_saving.save_on_exit = b; false } else { true } }
        "loadStatsOnLaunch" => { if let Some(b) = parse_bool(val) { config.stats_saving.load_on_launch = b; false } else { true } }
        "statsSaveFile" => { if is_valid_path(val) { config.stats_saving.save_file = val.to_string(); false } else { true } }
        "maxX" => { if let (Some(p), Ok(n)) = (legacy_max.as_mut(), val.parse::<i32>()) { p.base.x = n; false } else { true } }
        "maxY" => { if let (Some(p), Ok(n)) = (legacy_max.as_mut(), val.parse::<i32>()) { p.base.y = n; false } else { true } }
        "maxWidth" => { if let (Some(p), Ok(n)) = (legacy_max.as_mut(), val.parse::<i32>()) { p.base.width = n; false } else { true } }
        "maxHeight" => { if let (Some(p), Ok(n)) = (legacy_max.as_mut(), val.parse::<i32>()) { p.base.height = n; false } else { true } }
        "maxMode" => { if let (Some(p), Some(m)) = (legacy_max.as_mut(), RenderingMode::parse(val)) { p.mode = m; false } else { true } }
        "avgX" => { if let (Some(p), Ok(n)) = (legacy_avg.as_mut(), val.parse::<i32>()) { p.base.x = n; false } else { true } }
        "avgY" => { if let (Some(p), Ok(n)) = (legacy_avg.as_mut(), val.parse::<i32>()) { p.base.y = n; false } else { true } }
        "avgWidth" => { if let (Some(p), Ok(n)) = (legacy_avg.as_mut(), val.parse::<i32>()) { p.base.width = n; false } else { true } }
        "avgHeight" => { if let (Some(p), Ok(n)) = (legacy_avg.as_mut(), val.parse::<i32>()) { p.base.height = n; false } else { true } }
        "avgMode" => { if let (Some(p), Some(m)) = (legacy_avg.as_mut(), RenderingMode::parse(val)) { p.mode = m; false } else { true } }
        "precision" => { if let (Some(p), Ok(n)) = (legacy_avg.as_mut(), val.parse::<i32>()) { if (0..=3).contains(&n) { p.precision = n; false } else { true } } else { true } }
        "curX" => { if let (Some(p), Ok(n)) = (legacy_cur.as_mut(), val.parse::<i32>()) { p.base.x = n; false } else { true } }
        "curY" => { if let (Some(p), Ok(n)) = (legacy_cur.as_mut(), val.parse::<i32>()) { p.base.y = n; false } else { true } }
        "curWidth" => { if let (Some(p), Ok(n)) = (legacy_cur.as_mut(), val.parse::<i32>()) { p.base.width = n; false } else { true } }
        "curHeight" => { if let (Some(p), Ok(n)) = (legacy_cur.as_mut(), val.parse::<i32>()) { p.base.height = n; false } else { true } }
        "curMode" => { if let (Some(p), Some(m)) = (legacy_cur.as_mut(), RenderingMode::parse(val)) { p.mode = m; false } else { true } }
        "totX" => { if let (Some(p), Ok(n)) = (legacy_tot.as_mut(), val.parse::<i32>()) { p.base.x = n; false } else { true } }
        "totY" => { if let (Some(p), Ok(n)) = (legacy_tot.as_mut(), val.parse::<i32>()) { p.base.y = n; false } else { true } }
        "totWidth" => { if let (Some(p), Ok(n)) = (legacy_tot.as_mut(), val.parse::<i32>()) { p.base.width = n; false } else { true } }
        "totHeight" => { if let (Some(p), Ok(n)) = (legacy_tot.as_mut(), val.parse::<i32>()) { p.base.height = n; false } else { true } }
        "totMode" => { if let (Some(p), Some(m)) = (legacy_tot.as_mut(), RenderingMode::parse(val)) { p.mode = m; false } else { true } }
        "graphAverage" => { if let (Some(g), Some(b)) = (legacy_graph.as_mut(), parse_bool(val)) { g.show_avg = b; false } else { true } }
        "graphBacklog" => { if let (Some(g), Ok(n)) = (legacy_graph.as_mut(), val.parse::<i32>()) { if n >= 2 { g.backlog = n; false } else { true } } else { true } }
        "graphX" => { if let (Some(g), Ok(n)) = (legacy_graph.as_mut(), val.parse::<i32>()) { g.base.x = n; false } else { true } }
        "graphY" => { if let (Some(g), Ok(n)) = (legacy_graph.as_mut(), val.parse::<i32>()) { g.base.y = n; false } else { true } }
        "graphWidth" => { if let (Some(g), Ok(n)) = (legacy_graph.as_mut(), val.parse::<i32>()) { g.base.width = n; false } else { true } }
        "graphHeight" => { if let (Some(g), Ok(n)) = (legacy_graph.as_mut(), val.parse::<i32>()) { g.base.height = n; false } else { true } }
        _ => true,
    }
}
