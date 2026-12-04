use crate::command_keys::{has_alt, has_ctrl, has_shift};

/// Tracks press state and hit count for a single key or mouse button.
#[derive(Debug, Clone)]
pub struct Key {
    pub down: bool,
    pub count: i32,
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
}

impl Key {
    pub fn new(count: i32, alt: bool, ctrl: bool, shift: bool) -> Self {
        Self {
            down: false,
            count,
            alt,
            ctrl,
            shift,
        }
    }

    pub fn default_unbound() -> Self {
        Self::new(0, false, false, false)
    }

    pub fn from_extended_code(extended_code: i32) -> Self {
        Self::new(
            0,
            has_alt(extended_code),
            has_ctrl(extended_code),
            has_shift(extended_code),
        )
    }

    /// Returns true if state changed (need repaint).
    pub fn key_pressed(&mut self, tmp: &std::sync::atomic::AtomicI32, last_hit_time_ns: &mut i64, now_ns: i64) -> bool {
        if !self.down {
            self.count += 1;
            self.down = true;
            tmp.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            *last_hit_time_ns = now_ns;
            true
        } else {
            false
        }
    }

    /// Returns true if state changed (need repaint).
    pub fn key_released(&mut self) -> bool {
        if self.down {
            self.down = false;
            true
        } else {
            false
        }
    }
}
