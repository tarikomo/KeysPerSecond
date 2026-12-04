use std::collections::HashMap;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::Local;

use crate::config::APP_VERSION;
use crate::key::Key;

pub struct StatsData {
    pub hits: i32,
    pub avg: f64,
    pub max: i32,
    pub n: i64,
    pub prev: i32,
    pub current: i32,
    pub keys: HashMap<i32, Key>,
}

pub fn save_stats_to_file(dest: &Path, data: &StatsData) -> std::io::Result<()> {
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut out = String::new();
    out.push_str(&format!("version: {}\n\n", APP_VERSION));
    out.push_str("# General\n");
    out.push_str(&format!("total: {}\n", data.hits));
    out.push_str(&format!("average: {}\n", data.avg));
    out.push_str(&format!("maximum: {}\n", data.max));
    out.push_str(&format!("seconds: {}\n", data.n));
    out.push_str(&format!("previous: {}\n", data.prev));
    out.push_str(&format!("current: {}\n\n", data.current));
    out.push_str("# Keys\n");
    out.push_str("keys:\n");
    for (&code, key) in &data.keys {
        out.push_str(&format!(
            "  - [keycode={},count={},alt={},ctrl={},shift={},name=\"-\"]\n",
            code, key.count, key.alt, key.ctrl, key.shift
        ));
    }

    let mut f = fs::File::create(dest)?;
    f.write_all(out.as_bytes())?;
    Ok(())
}

pub fn load_stats_from_file(file: &Path) -> Result<StatsData, String> {
    let bytes = fs::read(file).map_err(|e| format!("IO error: {}", e))?;
    let text = String::from_utf8(bytes)
        .map_err(|_| "Loading legacy statistics files is unsupported in this version.".to_string())?;

    let mut data = StatsData {
        hits: 0,
        avg: 0.0,
        max: 0,
        n: 0,
        prev: 0,
        current: 0,
        keys: HashMap::new(),
    };

    let mut in_keys = false;
    for line in text.lines() {
        if in_keys {
            if let Some(parsed) = parse_stats_key_line(line) {
                data.keys.insert(parsed.0, parsed.1);
                continue;
            } else {
                in_keys = false;
            }
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = line.split_once(':') {
            let val = v.trim();
            match k.trim() {
                "version" => {}
                "total" => data.hits = val.parse::<i32>().map_err(|e| format!("Invalid total: {}", e))?,
                "average" => data.avg = val.parse::<f64>().map_err(|e| format!("Invalid average: {}", e))?,
                "maximum" => data.max = val.parse::<i32>().map_err(|e| format!("Invalid maximum: {}", e))?,
                "seconds" => data.n = val.parse::<i64>().map_err(|e| format!("Invalid seconds: {}", e))?,
                "previous" => data.prev = val.parse::<i32>().map_err(|e| format!("Invalid previous: {}", e))?,
                "current" => data.current = val.parse::<i32>().map_err(|e| format!("Invalid current: {}", e))?,
                "keys" => in_keys = true,
                _ => return Err(format!("Cannot parse line: {}", line)),
            }
        } else {
            return Err(format!("Cannot parse line: {}", line));
        }
    }

    Ok(data)
}

fn parse_stats_key_line(line: &str) -> Option<(i32, Key)> {
    if !line.starts_with("  - [") || !line.ends_with(']') {
        return None;
    }
    let inner = &line[5..line.len() - 1];
    let name_pos = inner.find(",name=\"")?;
    let before = &inner[..name_pos];
    let mut keycode = None;
    let mut count = None;
    let mut alt = None;
    let mut ctrl = None;
    let mut shift = None;
    for part in before.split(',') {
        if let Some((k, v)) = part.split_once('=') {
            match k {
                "keycode" => keycode = v.parse::<i32>().ok(),
                "count" => count = v.parse::<i32>().ok(),
                "alt" => alt = v.parse::<bool>().ok(),
                "ctrl" => ctrl = v.parse::<bool>().ok(),
                "shift" => shift = v.parse::<bool>().ok(),
                _ => {}
            }
        }
    }
    Some((keycode?, Key::new(count?, alt?, ctrl?, shift?)))
}

/// Converts a Java DateTimeFormatter pattern (e.g. `'kps stats' yyyy-MM-dd HH.mm.ss'.kpsstats'`)
/// into a formatted filename using current local time.
pub fn format_java_datetime_pattern(pattern: &str) -> String {
    let mut fmt = String::new();
    let chars: Vec<char> = pattern.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '\'' {
            i += 1;
            if i < chars.len() && chars[i] == '\'' {
                fmt.push('\'');
                i += 1;
                continue;
            }
            while i < chars.len() {
                if chars[i] == '\'' {
                    if i + 1 < chars.len() && chars[i + 1] == '\'' {
                        fmt.push('\'');
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                } else {
                    if chars[i] == '%' {
                        fmt.push_str("%%");
                    } else {
                        fmt.push(chars[i]);
                    }
                    i += 1;
                }
            }
        } else {
            let c = chars[i];
            let mut count = 1;
            while i + count < chars.len() && chars[i + count] == c {
                count += 1;
            }
            match c {
                'y' | 'u' => {
                    if count == 2 {
                        fmt.push_str("%y");
                    } else {
                        fmt.push_str("%Y");
                    }
                }
                'M' => match count {
                    1 | 2 => fmt.push_str("%m"),
                    3 => fmt.push_str("%b"),
                    _ => fmt.push_str("%B"),
                },
                'd' => fmt.push_str("%d"),
                'H' => fmt.push_str("%H"),
                'h' => fmt.push_str("%I"),
                'm' => fmt.push_str("%M"),
                's' => fmt.push_str("%S"),
                'S' => fmt.push_str("%3f"),
                'a' => fmt.push_str("%p"),
                'E' => {
                    if count >= 4 {
                        fmt.push_str("%A");
                    } else {
                        fmt.push_str("%a");
                    }
                }
                'D' => fmt.push_str("%j"),
                'w' => fmt.push_str("%W"),
                '%' => fmt.push_str("%%"),
                _ => {
                    for _ in 0..count {
                        fmt.push(c);
                    }
                }
            }
            i += count;
        }
    }
    Local::now().format(&fmt).to_string()
}

pub struct AutoSaveHandle {
    cancel: Arc<AtomicBool>,
}

impl AutoSaveHandle {
    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::SeqCst);
    }
}

pub fn start_auto_save_task<F>(
    interval_ms: i64,
    dest_dir: String,
    format_pattern: String,
    snapshot_fn: F,
) -> AutoSaveHandle
where
    F: Fn() -> StatsData + Send + 'static,
{
    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_clone = Arc::clone(&cancel);
    let interval = Duration::from_millis(interval_ms.max(1) as u64);

    std::thread::spawn(move || {
        let step = Duration::from_millis(200);
        let mut elapsed = Duration::ZERO;
        while !cancel_clone.load(Ordering::SeqCst) {
            std::thread::sleep(step);
            if cancel_clone.load(Ordering::SeqCst) {
                break;
            }
            elapsed += step;
            if elapsed >= interval {
                elapsed = Duration::ZERO;
                let data = snapshot_fn();
                let filename = format_java_datetime_pattern(&format_pattern);
                let target = Path::new(&dest_dir).join(filename);
                let _ = save_stats_to_file(&target, &data);
            }
        }
    });

    AutoSaveHandle { cancel }
}

pub fn with_auto_save_slot<F>(slot: &Mutex<Option<AutoSaveHandle>>, f: F)
where
    F: FnOnce(&mut Option<AutoSaveHandle>),
{
    if let Ok(mut guard) = slot.lock() {
        f(&mut guard);
    }
}
