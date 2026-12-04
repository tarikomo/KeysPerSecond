use std::sync::atomic::{AtomicBool, Ordering};

pub const KEYCODE_MASK: i32 = 0xFFFF;
pub const CTRL_MASK: i32 = 0b0001_0000_0000_0000_0000;
pub const ALT_MASK: i32 = 0b0010_0000_0000_0000_0000;
pub const SHIFT_MASK: i32 = 0b0100_0000_0000_0000_0000;
pub const RIGHT_MASK: i32 = 0b1000_0000_0000_0000_0000;
pub const MOUSE_MASK: i32 = i32::MIN; // 0x80000000
pub const FORMAT_MASK: i32 = 0b1_0000_0000_0000_0000_0000; // 0x100000

// JNativeHook NativeKeyEvent VC_* constants
pub const VC_ESCAPE: i32 = 0x0001;
pub const VC_1: i32 = 0x0002;
pub const VC_2: i32 = 0x0003;
pub const VC_3: i32 = 0x0004;
pub const VC_4: i32 = 0x0005;
pub const VC_5: i32 = 0x0006;
pub const VC_6: i32 = 0x0007;
pub const VC_7: i32 = 0x0008;
pub const VC_8: i32 = 0x0009;
pub const VC_9: i32 = 0x000A;
pub const VC_0: i32 = 0x000B;
pub const VC_MINUS: i32 = 0x000C;
pub const VC_EQUALS: i32 = 0x000D;
pub const VC_BACKSPACE: i32 = 0x000E;
pub const VC_TAB: i32 = 0x000F;
pub const VC_Q: i32 = 0x0010;
pub const VC_W: i32 = 0x0011;
pub const VC_E: i32 = 0x0012;
pub const VC_R: i32 = 0x0013;
pub const VC_T: i32 = 0x0014;
pub const VC_Y: i32 = 0x0015;
pub const VC_U: i32 = 0x0016;
pub const VC_I: i32 = 0x0017;
pub const VC_O: i32 = 0x0018;
pub const VC_P: i32 = 0x0019;
pub const VC_OPEN_BRACKET: i32 = 0x001A;
pub const VC_CLOSE_BRACKET: i32 = 0x001B;
pub const VC_ENTER: i32 = 0x001C;
pub const VC_CONTROL: i32 = 0x001D;
pub const VC_A: i32 = 0x001E;
pub const VC_S: i32 = 0x001F;
pub const VC_D: i32 = 0x0020;
pub const VC_F: i32 = 0x0021;
pub const VC_G: i32 = 0x0022;
pub const VC_H: i32 = 0x0023;
pub const VC_J: i32 = 0x0024;
pub const VC_K: i32 = 0x0025;
pub const VC_L: i32 = 0x0026;
pub const VC_SEMICOLON: i32 = 0x0027;
pub const VC_QUOTE: i32 = 0x0028;
pub const VC_BACKQUOTE: i32 = 0x0029;
pub const VC_SHIFT: i32 = 0x002A;
pub const VC_BACK_SLASH: i32 = 0x002B;
pub const VC_Z: i32 = 0x002C;
pub const VC_X: i32 = 0x002D;
pub const VC_C: i32 = 0x002E;
pub const VC_V: i32 = 0x002F;
pub const VC_B: i32 = 0x0030;
pub const VC_N: i32 = 0x0031;
pub const VC_M: i32 = 0x0032;
pub const VC_COMMA: i32 = 0x0033;
pub const VC_PERIOD: i32 = 0x0034;
pub const VC_SLASH: i32 = 0x0035;
pub const VC_RSHIFT: i32 = 0x0E36;
pub const VC_SPACE: i32 = 0x0039;
pub const VC_ALT: i32 = 0x0038;
pub const VC_CAPS_LOCK: i32 = 0x003A;
pub const VC_F1: i32 = 0x003B;
pub const VC_F2: i32 = 0x003C;
pub const VC_F3: i32 = 0x003D;
pub const VC_F4: i32 = 0x003E;
pub const VC_F5: i32 = 0x003F;
pub const VC_F6: i32 = 0x0040;
pub const VC_F7: i32 = 0x0041;
pub const VC_F8: i32 = 0x0042;
pub const VC_F9: i32 = 0x0043;
pub const VC_F10: i32 = 0x0044;
pub const VC_NUM_LOCK: i32 = 0x0045;
pub const VC_SCROLL_LOCK: i32 = 0x0046;
pub const VC_F11: i32 = 0x0057;
pub const VC_F12: i32 = 0x0058;
pub const VC_F13: i32 = 0x005B;
pub const VC_F14: i32 = 0x005C;
pub const VC_F15: i32 = 0x005D;
pub const VC_F16: i32 = 0x0063;
pub const VC_F17: i32 = 0x0064;
pub const VC_F18: i32 = 0x0065;
pub const VC_F19: i32 = 0x0066;
pub const VC_F20: i32 = 0x0067;
pub const VC_F21: i32 = 0x0068;
pub const VC_F22: i32 = 0x0069;
pub const VC_F23: i32 = 0x006A;
pub const VC_F24: i32 = 0x006B;

pub const VC_PRINTSCREEN: i32 = 0x0E37;
pub const VC_PAUSE: i32 = 0x0E45;
pub const VC_INSERT: i32 = 0x0E52;
pub const VC_DELETE: i32 = 0x0E53;
pub const VC_HOME: i32 = 0x0E47;
pub const VC_END: i32 = 0x0E4F;
pub const VC_PAGE_UP: i32 = 0x0E49;
pub const VC_PAGE_DOWN: i32 = 0x0E51;
pub const VC_UP: i32 = 0xE048;
pub const VC_LEFT: i32 = 0xE04B;
pub const VC_CLEAR: i32 = 0xE04C;
pub const VC_RIGHT: i32 = 0xE04D;
pub const VC_DOWN: i32 = 0xE050;
pub const VC_META: i32 = 0x0E5B;
pub const VC_CONTEXT_MENU: i32 = 0x0E5D;

pub const VC_KP_0: i32 = 0x0052;
pub const VC_KP_1: i32 = 0x004F;
pub const VC_KP_2: i32 = 0x0050;
pub const VC_KP_3: i32 = 0x0051;
pub const VC_KP_4: i32 = 0x004B;
pub const VC_KP_5: i32 = 0x004C;
pub const VC_KP_6: i32 = 0x004D;
pub const VC_KP_7: i32 = 0x0047;
pub const VC_KP_8: i32 = 0x0048;
pub const VC_KP_9: i32 = 0x0049;
pub const VC_KP_MULTIPLY: i32 = 0x0037;
pub const VC_KP_SUBTRACT: i32 = 0x004A;
pub const VC_KP_ADD: i32 = 0x004E;
pub const VC_KP_DECIMAL: i32 = 0x0053;
pub const VC_KP_DIVIDE: i32 = 0x0E35;
pub const VC_KP_ENTER: i32 = 0x0E1C;

pub const RSHIFT: i32 = VC_RSHIFT | FORMAT_MASK | RIGHT_MASK;
pub const LSHIFT: i32 = VC_SHIFT | FORMAT_MASK;
pub const CTRL: i32 = VC_CONTROL | FORMAT_MASK;
pub const ALT: i32 = VC_ALT | FORMAT_MASK;

pub static IS_CTRL_DOWN: AtomicBool = AtomicBool::new(false);
pub static IS_ALT_DOWN: AtomicBool = AtomicBool::new(false);
pub static IS_SHIFT_DOWN: AtomicBool = AtomicBool::new(false);

pub fn get_extended_key_code_current(code: i32) -> i32 {
    get_extended_key_code(
        code,
        IS_SHIFT_DOWN.load(Ordering::SeqCst),
        IS_CTRL_DOWN.load(Ordering::SeqCst),
        IS_ALT_DOWN.load(Ordering::SeqCst),
    )
}

pub fn get_extended_key_code(code: i32, shift: bool, ctrl: bool, alt: bool) -> i32 {
    if code == VC_SHIFT {
        LSHIFT
    } else if code == VC_RSHIFT {
        RSHIFT
    } else if code == VC_CONTROL {
        CTRL
    } else if code == VC_ALT {
        ALT
    } else {
        code | if shift { SHIFT_MASK } else { 0 }
            | if ctrl { CTRL_MASK } else { 0 }
            | if alt { ALT_MASK } else { 0 }
            | FORMAT_MASK
    }
}

pub fn is_shift(code: i32) -> bool {
    code == LSHIFT || code == RSHIFT
}

pub fn has_ctrl(code: i32) -> bool {
    (code & CTRL_MASK) != 0
}

pub fn has_alt(code: i32) -> bool {
    (code & ALT_MASK) != 0
}

pub fn has_shift(code: i32) -> bool {
    (code & SHIFT_MASK) != 0
}

pub fn is_mouse_button(code: i32) -> bool {
    (code & MOUSE_MASK) != 0
}

pub fn get_base_key_code(code: i32) -> i32 {
    code & KEYCODE_MASK
}

pub fn on_key_press_modifier(code: i32) {
    if code == VC_ALT {
        IS_ALT_DOWN.store(true, Ordering::SeqCst);
    } else if code == VC_CONTROL {
        IS_CTRL_DOWN.store(true, Ordering::SeqCst);
    } else if code == VC_SHIFT || code == VC_RSHIFT {
        IS_SHIFT_DOWN.store(true, Ordering::SeqCst);
    }
}

pub fn on_key_release_modifier(code: i32) {
    if code == VC_ALT {
        IS_ALT_DOWN.store(false, Ordering::SeqCst);
    } else if code == VC_CONTROL {
        IS_CTRL_DOWN.store(false, Ordering::SeqCst);
    } else if code == VC_SHIFT || code == VC_RSHIFT {
        IS_SHIFT_DOWN.store(false, Ordering::SeqCst);
    }
}

pub fn format_extended_code(code: i32) -> String {
    let mut name = get_key_text(get_base_key_code(code));
    if has_ctrl(code) {
        name = format!("Ctrl + {}", name);
    }
    if has_alt(code) {
        name = format!("Alt + {}", name);
    }
    if has_shift(code) {
        name = format!("Shift + {}", name);
    }
    name
}

/// Converts Windows KBDLLHOOKSTRUCT (vkCode, scanCode, flags) to JNativeHook VC_* code.
pub fn win_to_vc(vk_code: u32, scan_code: u32, flags: u32) -> i32 {
    let extended = (flags & 0x01) != 0; // LLKHF_EXTENDED
    match vk_code {
        0x1B => VC_ESCAPE,
        0x70 => VC_F1,
        0x71 => VC_F2,
        0x72 => VC_F3,
        0x73 => VC_F4,
        0x74 => VC_F5,
        0x75 => VC_F6,
        0x76 => VC_F7,
        0x77 => VC_F8,
        0x78 => VC_F9,
        0x79 => VC_F10,
        0x7A => VC_F11,
        0x7B => VC_F12,
        0x7C => VC_F13,
        0x7D => VC_F14,
        0x7E => VC_F15,
        0x7F => VC_F16,
        0x80 => VC_F17,
        0x81 => VC_F18,
        0x82 => VC_F19,
        0x83 => VC_F20,
        0x84 => VC_F21,
        0x85 => VC_F22,
        0x86 => VC_F23,
        0x87 => VC_F24,

        0xC0 => VC_BACKQUOTE,
        0x31 => VC_1,
        0x32 => VC_2,
        0x33 => VC_3,
        0x34 => VC_4,
        0x35 => VC_5,
        0x36 => VC_6,
        0x37 => VC_7,
        0x38 => VC_8,
        0x39 => VC_9,
        0x30 => VC_0,
        0xBD => VC_MINUS,
        0xBB => VC_EQUALS,
        0x08 => VC_BACKSPACE,
        0x09 => VC_TAB,
        0x14 => VC_CAPS_LOCK,

        0x51 => VC_Q,
        0x57 => VC_W,
        0x45 => VC_E,
        0x52 => VC_R,
        0x54 => VC_T,
        0x59 => VC_Y,
        0x55 => VC_U,
        0x49 => VC_I,
        0x4F => VC_O,
        0x50 => VC_P,
        0xDB => VC_OPEN_BRACKET,
        0xDD => VC_CLOSE_BRACKET,
        0xDC => VC_BACK_SLASH,

        0x41 => VC_A,
        0x53 => VC_S,
        0x44 => VC_D,
        0x46 => VC_F,
        0x47 => VC_G,
        0x48 => VC_H,
        0x4A => VC_J,
        0x4B => VC_K,
        0x4C => VC_L,
        0xBA => VC_SEMICOLON,
        0xDE => VC_QUOTE,
        0x0D => if extended { VC_KP_ENTER } else { VC_ENTER },

        0x5A => VC_Z,
        0x58 => VC_X,
        0x43 => VC_C,
        0x56 => VC_V,
        0x42 => VC_B,
        0x4E => VC_N,
        0x4D => VC_M,
        0xBC => VC_COMMA,
        0xBE => VC_PERIOD,
        0xBF => VC_SLASH,
        0x20 => VC_SPACE,

        0xA0 => VC_SHIFT,
        0xA1 => VC_RSHIFT,
        0x10 => if scan_code == 0x36 { VC_RSHIFT } else { VC_SHIFT },
        0xA2 | 0xA3 | 0x11 => VC_CONTROL,
        0xA4 | 0xA5 | 0x12 => VC_ALT,
        0x5B | 0x5C => VC_META,
        0x5D => VC_CONTEXT_MENU,

        0x2C => VC_PRINTSCREEN,
        0x91 => VC_SCROLL_LOCK,
        0x13 => VC_PAUSE,
        0x90 => VC_NUM_LOCK,

        0x2D => if extended { VC_INSERT } else { VC_KP_0 },
        0x2E => if extended { VC_DELETE } else { VC_KP_DECIMAL },
        0x24 => if extended { VC_HOME } else { VC_KP_7 },
        0x23 => if extended { VC_END } else { VC_KP_1 },
        0x21 => if extended { VC_PAGE_UP } else { VC_KP_9 },
        0x22 => if extended { VC_PAGE_DOWN } else { VC_KP_3 },
        0x26 => if extended { VC_UP } else { VC_KP_8 },
        0x25 => if extended { VC_LEFT } else { VC_KP_4 },
        0x0C => if extended { VC_CLEAR } else { VC_KP_5 },
        0x27 => if extended { VC_RIGHT } else { VC_KP_6 },
        0x28 => if extended { VC_DOWN } else { VC_KP_2 },

        0x60 => VC_KP_0,
        0x61 => VC_KP_1,
        0x62 => VC_KP_2,
        0x63 => VC_KP_3,
        0x64 => VC_KP_4,
        0x65 => VC_KP_5,
        0x66 => VC_KP_6,
        0x67 => VC_KP_7,
        0x68 => VC_KP_8,
        0x69 => VC_KP_9,
        0x6A => VC_KP_MULTIPLY,
        0x6B => VC_KP_ADD,
        0x6D => VC_KP_SUBTRACT,
        0x6E => VC_KP_DECIMAL,
        0x6F => VC_KP_DIVIDE,

        _ => {
            if extended {
                (0x0E00 | (scan_code & 0xFF)) as i32
            } else {
                (scan_code & 0xFF) as i32
            }
        }
    }
}

pub fn get_key_text(key_code: i32) -> String {
    match key_code {
        VC_ESCAPE => "Esc".to_string(),
        VC_F1 => "F1".to_string(),
        VC_F2 => "F2".to_string(),
        VC_F3 => "F3".to_string(),
        VC_F4 => "F4".to_string(),
        VC_F5 => "F5".to_string(),
        VC_F6 => "F6".to_string(),
        VC_F7 => "F7".to_string(),
        VC_F8 => "F8".to_string(),
        VC_F9 => "F9".to_string(),
        VC_F10 => "F10".to_string(),
        VC_F11 => "F11".to_string(),
        VC_F12 => "F12".to_string(),
        VC_F13 => "F13".to_string(),
        VC_F14 => "F14".to_string(),
        VC_F15 => "F15".to_string(),
        VC_F16 => "F16".to_string(),
        VC_F17 => "F17".to_string(),
        VC_F18 => "F18".to_string(),
        VC_F19 => "F19".to_string(),
        VC_F20 => "F20".to_string(),
        VC_F21 => "F21".to_string(),
        VC_F22 => "F22".to_string(),
        VC_F23 => "F23".to_string(),
        VC_F24 => "F24".to_string(),
        VC_BACKQUOTE => "'".to_string(),
        VC_1 => "1".to_string(),
        VC_2 => "2".to_string(),
        VC_3 => "3".to_string(),
        VC_4 => "4".to_string(),
        VC_5 => "5".to_string(),
        VC_6 => "6".to_string(),
        VC_7 => "7".to_string(),
        VC_8 => "8".to_string(),
        VC_9 => "9".to_string(),
        VC_0 => "0".to_string(),
        VC_MINUS => "-".to_string(),
        VC_EQUALS => "=".to_string(),
        VC_BACKSPACE => "\u{2190}".to_string(),
        VC_TAB => "Tab".to_string(),
        VC_CAPS_LOCK => "Cap".to_string(),
        VC_Q => "Q".to_string(),
        VC_W => "W".to_string(),
        VC_E => "E".to_string(),
        VC_R => "R".to_string(),
        VC_T => "T".to_string(),
        VC_Y => "Y".to_string(),
        VC_U => "U".to_string(),
        VC_I => "I".to_string(),
        VC_O => "O".to_string(),
        VC_P => "P".to_string(),
        VC_OPEN_BRACKET => "[".to_string(),
        VC_CLOSE_BRACKET => "]".to_string(),
        VC_BACK_SLASH => "\\".to_string(),
        VC_A => "A".to_string(),
        VC_S => "S".to_string(),
        VC_D => "D".to_string(),
        VC_F => "F".to_string(),
        VC_G => "G".to_string(),
        VC_H => "H".to_string(),
        VC_J => "J".to_string(),
        VC_K => "K".to_string(),
        VC_L => "L".to_string(),
        VC_SEMICOLON => ";".to_string(),
        VC_QUOTE => "\"".to_string(),
        VC_ENTER => "\u{21B5}".to_string(),
        VC_Z => "Z".to_string(),
        VC_X => "X".to_string(),
        VC_C => "C".to_string(),
        VC_V => "V".to_string(),
        VC_B => "B".to_string(),
        VC_N => "N".to_string(),
        VC_M => "M".to_string(),
        VC_COMMA => ",".to_string(),
        VC_PERIOD => ".".to_string(),
        VC_SLASH => "/".to_string(),
        VC_SPACE => " ".to_string(),
        VC_INSERT => "Ins".to_string(),
        VC_DELETE => "Del".to_string(),
        VC_HOME => "\u{2302}".to_string(),
        VC_END => "End".to_string(),
        VC_PAGE_UP => "\u{2191}".to_string(),
        VC_PAGE_DOWN => "\u{2193}".to_string(),
        VC_UP => "\u{25B4}".to_string(),
        VC_LEFT => "\u{25C2}".to_string(),
        VC_CLEAR => "Clr".to_string(),
        VC_RIGHT => "\u{25B8}".to_string(),
        VC_DOWN => "\u{25BE}".to_string(),
        VC_SHIFT | VC_RSHIFT => "\u{21D1}".to_string(),
        VC_CONTROL => "Ctl".to_string(),
        VC_ALT => "Alt".to_string(),
        VC_META => "\u{2318}".to_string(),
        VC_PRINTSCREEN => "Print Screen".to_string(),
        VC_SCROLL_LOCK => "Scroll Lock".to_string(),
        VC_PAUSE => "Pause".to_string(),
        VC_NUM_LOCK => "Num Lock".to_string(),
        VC_CONTEXT_MENU => "Context Menu".to_string(),
        VC_KP_0 => "NumPad 0".to_string(),
        VC_KP_1 => "NumPad 1".to_string(),
        VC_KP_2 => "NumPad 2".to_string(),
        VC_KP_3 => "NumPad 3".to_string(),
        VC_KP_4 => "NumPad 4".to_string(),
        VC_KP_5 => "NumPad 5".to_string(),
        VC_KP_6 => "NumPad 6".to_string(),
        VC_KP_7 => "NumPad 7".to_string(),
        VC_KP_8 => "NumPad 8".to_string(),
        VC_KP_9 => "NumPad 9".to_string(),
        VC_KP_MULTIPLY => "NumPad *".to_string(),
        VC_KP_ADD => "NumPad +".to_string(),
        VC_KP_SUBTRACT => "NumPad -".to_string(),
        VC_KP_DECIMAL => "NumPad .".to_string(),
        VC_KP_DIVIDE => "NumPad /".to_string(),
        VC_KP_ENTER => "NumPad Enter".to_string(),
        _ => format!("Unknown keyCode: 0x{:X}", key_code),
    }
}

pub fn get_panel_name(extended_code: i32) -> String {
    if is_mouse_button(extended_code) {
        format!("M{}", -extended_code)
    } else {
        get_key_text(get_base_key_code(extended_code))
    }
}
