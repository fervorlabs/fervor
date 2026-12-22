//! The keyboard's keys and the mouse's buttons: the names `controls.ini` has
//! for them (the engine's, `gameinput/mouse.rs`), how they are shown, and
//! reading the one the player presses. A key here is its Windows code.

/// The keys with a name, letters and digits aside.
const NAMES: [(u8, &str); 68] = [
    (0x04, "Mouse3"),
    (0x05, "Mouse4"),
    (0x06, "Mouse5"),
    (0x08, "Backspace"),
    (0x09, "Tab"),
    (0x0D, "Enter"),
    (0x10, "Shift"),
    (0x11, "Ctrl"),
    (0x12, "Alt"),
    (0x14, "CapsLock"),
    (ESC, "Esc"),
    (0x20, "Space"),
    (0x21, "PageUp"),
    (0x22, "PageDown"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "Left"),
    (0x26, "Up"),
    (0x27, "Right"),
    (0x28, "Down"),
    (0x2D, "Insert"),
    (0x2E, "Delete"),
    (0x60, "Num0"),
    (0x61, "Num1"),
    (0x62, "Num2"),
    (0x63, "Num3"),
    (0x64, "Num4"),
    (0x65, "Num5"),
    (0x66, "Num6"),
    (0x67, "Num7"),
    (0x68, "Num8"),
    (0x69, "Num9"),
    (0x6A, "NumMultiply"),
    (0x6B, "NumAdd"),
    (0x6D, "NumSubtract"),
    (0x6E, "NumDecimal"),
    (0x6F, "NumDivide"),
    (0x70, "F1"),
    (0x71, "F2"),
    (0x72, "F3"),
    (0x73, "F4"),
    (0x74, "F5"),
    (0x75, "F6"),
    (0x76, "F7"),
    (0x77, "F8"),
    (0x78, "F9"),
    (0x79, "F10"),
    (0x7A, "F11"),
    (0x7B, "F12"),
    (0xBA, "Semicolon"),
    (0xBB, "Equals"),
    (0xBC, "Comma"),
    (0xBD, "Minus"),
    (0xBE, "Period"),
    (0xBF, "Slash"),
    (0xC0, "Grave"),
    (0xDB, "LBracket"),
    (0xDC, "Backslash"),
    (0xDD, "RBracket"),
    (0xDE, "Quote"),
    // From here on only read from a file. A press gives Shift for either
    // side, and the left and right buttons stay shoot and aim.
    (0x01, "Mouse1"),
    (0x02, "Mouse2"),
    (0xA0, "LShift"),
    (0xA1, "RShift"),
    (0xA2, "LCtrl"),
    (0xA3, "RCtrl"),
    (0xA4, "LAlt"),
    (0xA5, "RAlt"),
];

/// How many of [`NAMES`] a press can give.
const PRESSED: usize = 60;

pub const ESC: u8 = 0x1B;

/// Other names the engine reads, and the one each stands for.
const ALIASES: [(&str, &str); 52] = [
    ("LMB", "Mouse1"),
    ("LEFTMOUSE", "Mouse1"),
    ("RMB", "Mouse2"),
    ("RIGHTMOUSE", "Mouse2"),
    ("MMB", "Mouse3"),
    ("XBUTTON1", "Mouse4"),
    ("XBUTTON2", "Mouse5"),
    ("SPACEBAR", "Space"),
    ("CNTRL", "Ctrl"),
    ("CONTROL", "Ctrl"),
    ("MENU", "Alt"),
    ("RETURN", "Enter"),
    ("ESCAPE", "Esc"),
    ("BACK", "Backspace"),
    ("CAPS", "CapsLock"),
    ("INS", "Insert"),
    ("DEL", "Delete"),
    ("PGUP", "PageUp"),
    ("PGDN", "PageDown"),
    ("LEFT_SHIFT", "LShift"),
    ("LEFTSHIFT", "LShift"),
    ("RIGHT_SHIFT", "RShift"),
    ("RIGHTSHIFT", "RShift"),
    ("LCONTROL", "LCtrl"),
    ("LEFT_CTRL", "LCtrl"),
    ("LEFTCTRL", "LCtrl"),
    ("RCONTROL", "RCtrl"),
    ("RIGHT_CTRL", "RCtrl"),
    ("RIGHTCTRL", "RCtrl"),
    ("LMENU", "LAlt"),
    ("LEFT_ALT", "LAlt"),
    ("LEFTALT", "LAlt"),
    ("RMENU", "RAlt"),
    ("RIGHT_ALT", "RAlt"),
    ("RIGHTALT", "RAlt"),
    ("NUM*", "NumMultiply"),
    ("NUMPLUS", "NumAdd"),
    ("NUM+", "NumAdd"),
    ("NUMMINUS", "NumSubtract"),
    ("NUM-", "NumSubtract"),
    ("NUM.", "NumDecimal"),
    ("NUM/", "NumDivide"),
    ("PLUS", "Equals"),
    ("DOT", "Period"),
    ("TILDE", "Grave"),
    ("-", "Minus"),
    ("=", "Equals"),
    (".", "Period"),
    ("/", "Slash"),
    ("[", "LBracket"),
    ("]", "RBracket"),
    ("\\", "Backslash"),
];

/// The key a name in `controls.ini` stands for.
fn parse(text: &str) -> Option<u8> {
    let text = text.trim().to_ascii_uppercase();
    match text.as_bytes() {
        [c] if c.is_ascii_alphanumeric() => return Some(*c),
        [b'`'] => return Some(0xC0),
        [b'\''] => return Some(0xDE),
        _ => {}
    }
    if let Some(hex) = text.strip_prefix("0X") {
        return u8::from_str_radix(hex, 16).ok().filter(|&vk| vk != 0);
    }
    let text = match text.strip_prefix("NUMPAD") {
        Some(rest) => format!("NUM{rest}"),
        None => text.trim_start_matches("ARROW_").to_owned(),
    };
    let name = ALIASES
        .iter()
        .find(|(alias, _)| *alias == text)
        .map_or(&*text, |(_, name)| name);
    NAMES
        .iter()
        .find(|(_, n)| n.eq_ignore_ascii_case(name))
        .map(|(vk, _)| *vk)
}

/// The keys in a value of `controls.ini` (`F, E`), each once.
pub fn list(text: &str) -> Vec<u8> {
    let mut keys = Vec::new();
    for vk in text.split(',').filter_map(parse) {
        if !keys.contains(&vk) {
            keys.push(vk);
        }
    }
    keys
}

/// A key's name in `controls.ini`.
pub fn name(vk: u8) -> String {
    if vk.is_ascii_uppercase() || vk.is_ascii_digit() {
        return char::from(vk).to_string();
    }
    NAMES
        .iter()
        .find(|(k, _)| *k == vk)
        .map_or_else(|| format!("0x{vk:02X}"), |(_, name)| (*name).to_owned())
}

/// A key as the page shows it: what is printed on it.
pub fn shown(vk: u8) -> String {
    let text = match vk {
        0x01 => "Left click",
        0x02 => "Right click",
        0x04 => "Middle click",
        0x05 => "Mouse back",
        0x06 => "Mouse forward",
        0x14 => "Caps Lock",
        0x21 => "Page Up",
        0x22 => "Page Down",
        0x25 => "Arrow left",
        0x26 => "Arrow up",
        0x27 => "Arrow right",
        0x28 => "Arrow down",
        0x60..=0x69 => return format!("Num {}", vk - 0x60),
        0x6A => "Num *",
        0x6B => "Num +",
        0x6D => "Num -",
        0x6E => "Num .",
        0x6F => "Num /",
        // The punctuation keys carry another character on each layout.
        0xBA..=0xC0 | 0xDB..=0xDE | 0xE2 => {
            if let Some(c) = system::printed(vk) {
                return c.to_uppercase().collect();
            }
            match vk {
                0xBA => ";",
                0xBB => "=",
                0xBC => ",",
                0xBD => "-",
                0xBE => ".",
                0xBF => "/",
                0xC0 => "`",
                0xDB => "[",
                0xDC => "\\",
                0xDD => "]",
                0xDE => "'",
                _ => "<",
            }
        }
        _ => return name(vk),
    };
    text.to_owned()
}

/// Every key a press can give.
fn pressable() -> impl Iterator<Item = u8> {
    NAMES[..PRESSED]
        .iter()
        .map(|(vk, _)| *vk)
        .chain(b'A'..=b'Z')
        .chain(b'0'..=b'9')
        // The key next to the left Shift on European keyboards.
        .chain([0xE2])
}

/// Reads presses while the player picks a key.
#[derive(Default)]
pub struct Reader {
    /// The keys down at the last look; `None` before the first.
    down: Option<Vec<u8>>,
}

impl Reader {
    /// The key that went down since the last call. One already held at the
    /// first call is not a press.
    pub fn poll(&mut self, ctx: &eframe::egui::Context) -> Option<u8> {
        self.next(system::down(ctx))
    }

    fn next(&mut self, down: Vec<u8>) -> Option<u8> {
        let before = self.down.replace(down)?;
        let now = self.down.as_deref().unwrap_or_default();
        now.iter().copied().find(|vk| !before.contains(vk))
    }
}

#[cfg(windows)]
mod system {
    use eframe::egui;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetAsyncKeyState(key: i32) -> i16;
        fn MapVirtualKeyW(code: u32, map: u32) -> u32;
    }

    /// The keys held down now. The window's own key events do not tell the
    /// number pad from the digits, nor give Shift and Caps Lock.
    pub fn down(_ctx: &egui::Context) -> Vec<u8> {
        super::pressable()
            // SAFETY: takes a key code by value and returns its state; it
            // has no precondition. The sign bit is "down now".
            .filter(|&vk| unsafe { GetAsyncKeyState(i32::from(vk)) } < 0)
            .collect()
    }

    /// The character the keyboard layout prints on a key.
    pub fn printed(vk: u8) -> Option<char> {
        const MAPVK_VK_TO_CHAR: u32 = 2;
        // SAFETY: takes two numbers and returns one; it has no
        // precondition. The top bit marks an accent key, and the character
        // is in the low word.
        let c = unsafe { MapVirtualKeyW(u32::from(vk), MAPVK_VK_TO_CHAR) } & 0xFFFF;
        char::from_u32(c).filter(|c| !c.is_control() && !c.is_whitespace())
    }
}

/// Elsewhere the launcher is only tried out: the window's key events do for
/// the keys they have.
#[cfg(not(windows))]
mod system {
    use eframe::egui::{self, Key};

    pub fn down(ctx: &egui::Context) -> Vec<u8> {
        ctx.input(|i| {
            super::pressable()
                .filter(|&vk| match vk {
                    0x10 => i.modifiers.shift,
                    0x11 => i.modifiers.ctrl,
                    0x12 => i.modifiers.alt,
                    super::ESC => i.key_down(Key::Escape),
                    _ => Key::from_name(&super::name(vk)).is_some_and(|k| i.key_down(k)),
                })
                .collect()
        })
    }

    pub fn printed(_vk: u8) -> Option<char> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The engine's source: it reads the file these names go in.
    const ENGINE: &str = include_str!("../../../crates/fervor-hle/src/modules/gameinput/mouse.rs");

    /// The body of a function of the engine's.
    fn body(start: &str) -> &'static str {
        let from = ENGINE.find(start).expect(start);
        let len = ENGINE[from..].find("\n}").expect("its end");
        &ENGINE[from..from + len]
    }

    fn hex(text: &str) -> Option<u8> {
        u8::from_str_radix(text.trim().strip_prefix("0x")?, 16).ok()
    }

    #[test]
    fn every_name_the_engine_reads_is_the_same_key_here() {
        let mut seen = 0;
        for line in body("fn parse_vk(name: &str)").lines() {
            let Some((names, vk)) = line.split_once(" => Some(") else {
                continue;
            };
            let vk = hex(vk.split(')').next().unwrap_or_default()).expect(line);
            // `","` separates the keys of a value, `";"` starts a comment:
            // neither reaches the engine as a key.
            for name in names.trim().trim_matches('"').split("\" | \"") {
                let name = name.replace("\\\\", "\\");
                if name != "," && name != ";" {
                    assert_eq!(parse(&name), Some(vk), "{name}");
                    seen += 1;
                }
            }
        }
        assert!(seen > 130, "{seen}");
    }

    #[test]
    fn a_key_is_written_as_the_engine_names_it() {
        let mut seen = 0;
        for line in body("fn vk_name(vk: u8)").lines() {
            let Some((vk, text)) = line.split_once(" => \"") else {
                continue;
            };
            let vk = hex(vk).expect(line);
            assert_eq!(name(vk), text.split('"').next().unwrap_or_default());
            seen += 1;
        }
        // The F keys and the number pad's digits are ranges there.
        assert_eq!(seen + 12 + 10, NAMES.len());
        // What is written is read back as the same key.
        for vk in pressable().chain(NAMES.iter().map(|(vk, _)| *vk)) {
            assert_eq!(parse(&name(vk)), Some(vk));
        }
    }

    #[test]
    fn a_value_is_a_list_of_keys() {
        assert_eq!(list(" f, e "), [b'F', b'E']);
        assert_eq!(list("Q, MOUSE3, q"), [b'Q', 0x04]);
        assert!(list("none").is_empty());
        assert_eq!(list("W, wrong, NUMADD"), [b'W', 0x6B]);
        assert_eq!(shown(0x67), "Num 7");
        assert_eq!(shown(b'G'), "G");
        assert_eq!(shown(0x20), "Space");
    }

    #[test]
    fn a_key_held_since_before_is_not_a_press() {
        let mut reader = Reader::default();
        assert_eq!(reader.next(vec![0x10]), None);
        assert_eq!(reader.next(vec![0x10]), None);
        assert_eq!(reader.next(vec![0x10, b'G']), Some(b'G'));
        // Let go and pressed again.
        assert_eq!(reader.next(vec![]), None);
        assert_eq!(reader.next(vec![0x10]), Some(0x10));
    }
}
