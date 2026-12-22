//! The keys of the game in `controls.ini`: what each one does, changing one,
//! and going back to the Classic PC layout. The engine reads the file when
//! the game starts, and F10 > Controls edits the same one.
//!
//! The file names pad buttons (`sprint` is A, `jump` is X). What a button
//! does depends on the game's own controller layout, which the engine sets to
//! match the file: the names here are the ones under Classic PC, and hold for
//! a file made from it. Under Modern PC they would be wrong ([`Layout`]).

use crate::keys;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// When a key counts: the same one can do a thing on foot and another at the
/// wheel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum When {
    OnFoot,
    Wheel,
    Menus,
    Puzzles,
    Aircraft,
}

use When::{Aircraft, Menus, OnFoot, Puzzles, Wheel};

impl When {
    pub const ALL: [When; 5] = [OnFoot, Wheel, Menus, Puzzles, Aircraft];

    pub fn title(self) -> &'static str {
        match self {
            OnFoot => "On foot",
            Wheel => "At the wheel",
            Menus => "Menus and phone",
            Puzzles => "Locks and puzzles",
            Aircraft => "Flying",
        }
    }

    pub fn about(self) -> &'static str {
        match self {
            Wheel => "At the wheel these win over what the same key does on foot.",
            Aircraft => "In the pilot's seat these win over what the same key does elsewhere.",
            Menus => "The keys 1 to 4 are always the D-pad too.",
            OnFoot | Puzzles => "",
        }
    }
}

/// Something a key does.
#[derive(Debug, PartialEq, Eq)]
pub struct Action {
    /// Its name in `controls.ini`, and the older ones.
    key: &'static str,
    aliases: &'static [&'static str],
    pub when: When,
    pub name: &'static str,
    pub about: &'static str,
    /// Its keys in the Classic PC layout.
    classic: &'static str,
    /// Its keys where a file of the player's own does not name it.
    unnamed: &'static str,
}

const fn action(
    when: When,
    key: &'static str,
    aliases: &'static [&'static str],
    name: &'static str,
    about: &'static str,
    classic: &'static str,
    unnamed: &'static str,
) -> Action {
    Action {
        key,
        aliases,
        when,
        name,
        about,
        classic,
        unnamed,
    }
}

#[rustfmt::skip]
pub const ACTIONS: [Action; 47] = [
    action(OnFoot, "move_up", &["moveup"], "Move forward", "The gas at the wheel.", "W", "W"),
    action(OnFoot, "move_down", &["movedown"], "Move back", "The brake and reverse at the wheel.", "S", "S"),
    action(OnFoot, "move_left", &["moveleft"], "Move left", "Steers left at the wheel.", "A", "A"),
    action(OnFoot, "move_right", &["moveright"], "Move right", "Steers right at the wheel.", "D", "D"),
    action(OnFoot, "crouch", &["ls"], "Run", "", "SHIFT", "Ctrl"),
    action(OnFoot, "walk", &[], "Walk slowly", "While held.", "G", "none"),
    action(OnFoot, "sprint", &["a"], "Jump", "Also yes in menus.", "SPACE", "Shift"),
    action(OnFoot, "reload", &["b"], "Crouch", "Also back in menus.", "CTRL", "R"),
    action(OnFoot, "enter_vehicle", &["y"], "Interact, get in or out", "", "F, E", "F"),
    action(OnFoot, "jump", &["x"], "Reload and hit", "The game has both on one button.", "R", "Space"),
    action(OnFoot, "cover", &["rb"], "Take cover", "With the weapon wheel open: its next panel.", "Q, MOUSE3", "Q"),
    action(OnFoot, "weapon_wheel", &["lb"], "Weapon wheel", "While held.", "TAB", "Tab"),
    action(OnFoot, "focus", &[], "Special ability", "", "CAPSLOCK", "CapsLock"),
    action(OnFoot, "look_behind", &["rs"], "Look behind", "", "C", "C"),
    action(OnFoot, "aim_key", &["lt"], "Aim with a key", "The right mouse button always aims.", "Z", "Z"),
    action(OnFoot, "shoot_key", &["rt"], "Shoot with a key", "The left mouse button always shoots.", "X", "X"),
    action(Wheel, "handbrake", &[], "Handbrake", "", "SPACE", "Space"),
    action(Wheel, "horn", &[], "Horn and nitro", "Nitro where the vehicle has it.", "G, SHIFT", "none"),
    action(Wheel, "radio_wheel", &[], "Radio and vehicle menu", "", "Q", "none"),
    action(Wheel, "headlights", &[], "Headlights", "", "H", "none"),
    action(Menus, "menu", &["start"], "Pause menu", "", "ESC", "Esc"),
    action(Menus, "pause", &[], "Pause menu, second key", "", "P", "P"),
    action(Menus, "view", &["back", "select"], "Map and camera view", "", "V, M", "V"),
    action(Menus, "dpad_up", &["dpadup"], "Phone", "Up on the D-pad.", "UP, T", "Up"),
    action(Menus, "dpad_down", &["dpaddown"], "D-pad down", "Changes character while held.", "DOWN", "Down"),
    action(Menus, "dpad_left", &["dpadleft"], "D-pad left", "", "LEFT", "Left"),
    action(Menus, "dpad_right", &["dpadright"], "D-pad right", "", "RIGHT", "Right"),
    action(Menus, "confirm", &[], "Yes in menus", "", "ENTER", "Enter"),
    action(Menus, "cancel", &[], "Back in menus", "", "BACKSPACE", "Backspace"),
    action(Puzzles, "right_stick_drag", &[], "Move the right stick with the mouse", "While held. The locks Fervor knows need no key: the mouse alone moves them.", "MOUSE5", "none"),
    action(Puzzles, "left_stick_drag", &[], "Move the left stick with the mouse", "While held.", "MOUSE4", "none"),
    action(Puzzles, "right_stick_mouse", &["rightstickmouse"], "Turn the right stick with the mouse", "While held, for the ones that go round.", "ALT", "Alt"),
    action(Puzzles, "right_stick_up", &["rightstickup"], "Right stick up", "", "I", "I"),
    action(Puzzles, "right_stick_down", &["rightstickdown"], "Right stick down", "", "K", "K"),
    action(Puzzles, "right_stick_left", &["rightstickleft"], "Right stick left", "", "J", "J"),
    action(Puzzles, "right_stick_right", &["rightstickright"], "Right stick right", "", "L", "L"),
    action(Puzzles, "soft_trigger", &["softtrigger"], "Press the triggers halfway", "While held, for the ones that ask for a light touch.", "none", "none"),
    action(Aircraft, "flight_throttle_up", &["flightthrottleup"], "Throttle up, climb", "", "W, NUMADD", "none"),
    action(Aircraft, "flight_throttle_down", &["flightthrottledown"], "Throttle down, descend", "", "S, NUMSUBTRACT", "none"),
    action(Aircraft, "flight_yaw_left", &["flightyawleft"], "Turn left", "", "A, NUM7", "none"),
    action(Aircraft, "flight_yaw_right", &["flightyawright"], "Turn right", "", "D, NUM9", "none"),
    action(Aircraft, "flight_pitch_down", &["flightpitchdown"], "Nose down", "", "NUM8, I", "none"),
    action(Aircraft, "flight_pitch_up", &["flightpitchup"], "Nose up", "", "NUM5, K", "none"),
    action(Aircraft, "flight_roll_left", &["flightrollleft"], "Lean left", "", "NUM4, J", "none"),
    action(Aircraft, "flight_roll_right", &["flightrollright"], "Lean right", "", "NUM6, L", "none"),
    action(Aircraft, "flight_fire", &["flightfire"], "Fire", "", "SPACE, NUM0", "none"),
    action(Aircraft, "flight_gear", &["flightgear"], "Landing gear", "", "G", "none"),
];

/// What Classic PC sets besides [`ACTIONS`]: two names it leaves without a
/// key, since the buttons they press are on the D-pad and `view` already.
const NO_KEY: [&str; 2] = ["interact", "map"];

/// More names for a button that a file can have.
const MELEE: &str = "melee";

impl Action {
    /// Its keys in the Classic PC layout.
    pub fn classic(&self) -> Vec<u8> {
        keys::list(self.classic)
    }

    /// The most keys it can have: for some the engine reads only the first.
    pub fn most(&self) -> usize {
        match self.key {
            "aim_key" | "shoot_key" | "handbrake" | "right_stick_mouse" => 1,
            _ => 3,
        }
    }

    /// Whether Esc is a key to pick for it, not the way out of picking.
    pub fn takes_esc(&self) -> bool {
        self.key == "menu"
    }

    /// Whether the text a player types finds it.
    pub fn matches(&self, text: &str) -> bool {
        let text = text.trim().to_lowercase();
        [self.name, self.about, self.when.title()]
            .iter()
            .any(|t| t.to_lowercase().contains(&text))
    }

    fn names(&self) -> impl Iterator<Item = &'static str> {
        std::iter::once(self.key).chain(self.aliases.iter().copied())
    }

    /// Whether one key for both would do two things at once, or only one of
    /// the two.
    fn meets(&self, other: &Action) -> bool {
        let first = |a: &Action| matches!(a.when, Wheel | Aircraft);
        let drives = |a: &Action| a.drives() || a.when == Wheel;
        if first(self) || first(other) {
            self.when == other.when || drives(self) && drives(other)
        } else {
            true
        }
    }

    /// Whether it also drives: the gas, the brake and the steering.
    fn drives(&self) -> bool {
        self.key.starts_with("move_")
    }

    /// Whether the engine completes a Classic PC file that lacks it
    /// (`PRESET_ADDITIONS`): it came after the first of those files.
    fn came_later(&self) -> bool {
        self.key.starts_with("flight_")
            || matches!(
                self.key,
                "radio_wheel" | "headlights" | "left_stick_drag" | "right_stick_drag"
            )
    }
}

/// Whose layout the file has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    /// Fervor's own, as it comes.
    #[default]
    Classic,
    /// Classic PC with keys of the player's.
    Own,
    /// For the game's other controller layout, where the buttons do other
    /// things: Modern PC, or a file made from it.
    Other,
}

/// How the camera returns behind a vehicle.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Center {
    Always,
    Later,
    Never,
}

/// `controls.ini` as it is on the disk.
#[derive(Debug, Default)]
pub struct Controls {
    path: PathBuf,
    text: String,
    entries: HashMap<String, String>,
    layout: Layout,
    /// The text before each change made here, the last one last.
    before: Vec<String>,
}

impl Controls {
    /// Reads the file the engine would; without one, the layout that the
    /// launcher writes before the first start.
    pub fn read(root: &Path) -> io::Result<Self> {
        let places = crate::controls::places(root);
        let path = places.iter().find(|p| p.exists()).unwrap_or(&places[0]);
        let text = match fs::read(path) {
            Ok(bytes) => decode(&bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                crate::controls::LAYOUT.replace('\n', "\r\n")
            }
            Err(e) => return Err(e),
        };
        let mut controls = Controls {
            path: path.clone(),
            ..Controls::default()
        };
        controls.take(text);
        Ok(controls)
    }

    fn take(&mut self, text: String) {
        self.entries = entries(&text);
        self.text = text;
        // As the engine tells them apart (`infer_profile`).
        self.layout = self.read_layout();
    }

    /// Whether both are the same file with the same text.
    pub fn is_same(&self, other: &Controls) -> bool {
        self.path == other.path && self.text == other.text
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn layout(&self) -> Layout {
        self.layout
    }

    fn read_layout(&self) -> Layout {
        let named = |k: &str| self.entries.contains_key(k);
        let bound = ACTIONS.iter().flat_map(Action::names).any(named)
            || NO_KEY.iter().any(|k| named(k))
            || named(MELEE);
        let profile = self
            .entries
            .get("profile")
            .map(|v| v.to_ascii_lowercase())
            .filter(|v| matches!(&**v, "classic" | "modern" | "default" | "custom"));
        match profile.as_deref() {
            Some("modern" | "default") => return Layout::Other,
            Some("classic") | None if !bound => return Layout::Classic,
            _ => {}
        }
        let default_pad = match self
            .entries
            .get("pad_layout")
            .map(|v| v.to_ascii_lowercase())
        {
            Some(v) if v == "default" => true,
            Some(v) if v == "classic" => false,
            _ => profile.as_deref() == Some("classic") || self.sends_the_default_pad(),
        };
        if !default_pad {
            Layout::Other
        } else if profile.as_deref() != Some("custom") && self.is_classic() {
            Layout::Classic
        } else {
            Layout::Own
        }
    }

    /// Whether the keys are the Classic PC ones, but for those it came
    /// without.
    fn is_classic(&self) -> bool {
        ACTIONS.iter().all(|a| {
            let named = a.names().any(|n| self.entries.contains_key(n));
            a.came_later() && !named || same(self.named_keys(a), a.classic())
        })
    }

    /// Which of the game's controller layouts the keys are for, where the file
    /// does not say: the engine's own guess (`resolve_pad_layout`).
    fn sends_the_default_pad(&self) -> bool {
        const SPACE: [u8; 1] = [0x20];
        const SHIFT: [u8; 3] = [0x10, 0xA0, 0xA1];
        const CTRL: [u8; 3] = [0x11, 0xA2, 0xA3];
        let on = |vks: &[u8], names: &[&str]| {
            names.iter().any(|name| {
                let keys = match ACTIONS.iter().find(|a| a.key == *name) {
                    Some(a) => self.named_keys(a),
                    None => match self.entries.get(*name) {
                        Some(v) => keys::list(v),
                        None if *name == "interact" => vec![b'E'],
                        None => Vec::new(),
                    },
                };
                keys.iter().any(|vk| vks.contains(vk))
            })
        };
        let (a, b, x, y) = (
            ["sprint", "confirm"],
            ["reload", "cancel"],
            ["jump", MELEE],
            ["enter_vehicle"],
        );
        for (vks, default, other) in [
            (&SPACE[..], &a[..], &x[..]),
            (&SHIFT, &["crouch"], &a),
            (&CTRL, &b, &["crouch"]),
        ] {
            let (default, other) = (on(vks, default), on(vks, other));
            if default != other {
                return default;
            }
        }
        if on(b"R", &b) || on(b"E", &["interact", "dpad_right"]) {
            false
        } else {
            on(b"B", &x) || on(b"E", &y)
        }
    }

    /// The keys of an action.
    pub fn keys(&self, action: &Action) -> Vec<u8> {
        let named = action.names().any(|n| self.entries.contains_key(n));
        if self.layout == Layout::Classic && !named {
            action.classic()
        } else {
            self.named_keys(action)
        }
    }

    /// The keys the file gives an action, or the engine where it gives none.
    fn named_keys(&self, action: &Action) -> Vec<u8> {
        action
            .names()
            .filter_map(|n| self.entries.get(n))
            .map(|value| (keys::list(value), value))
            .find(|(keys, value)| !keys.is_empty() || no_key(value))
            .map_or_else(|| keys::list(action.unnamed), |(keys, _)| keys)
    }

    /// Whether an action has other keys than in Classic PC.
    pub fn is_changed(&self, action: &Action) -> bool {
        !same(self.keys(action), action.classic())
    }

    /// Gives `action` the key `new`, in place of `old` or beside its others.
    /// Another action that had it loses it; the answer says which.
    pub fn put(
        &mut self,
        action: &'static Action,
        old: Option<u8>,
        new: u8,
    ) -> Result<String, String> {
        let shown = keys::shown(new);
        if let Some(why) = taken_by_fervor(new) {
            return Err(format!("{shown} {why}. Pick another key."));
        }
        if action.when == Wheel
            && let Some(drive) = ACTIONS
                .iter()
                .find(|a| a.drives() && self.keys(a).contains(&new))
        {
            return Err(format!(
                "{shown} is \"{}\", which also drives. Pick another key.",
                drive.name
            ));
        }
        let mut list = self.keys(action);
        list.retain(|&vk| vk != new || Some(vk) == old);
        match list.iter().position(|&vk| Some(vk) == old) {
            Some(at) => list[at] = new,
            None => {
                list.truncate(action.most() - 1);
                list.push(new);
            }
        }
        self.write(action, &list)
    }

    /// Takes one key off an action.
    pub fn remove(&mut self, action: &'static Action, key: u8) -> Result<String, String> {
        let mut list = self.keys(action);
        list.retain(|&vk| vk != key);
        self.write(action, &list)
    }

    /// Gives an action its Classic PC keys again.
    pub fn reset(&mut self, action: &'static Action) -> Result<String, String> {
        self.write(action, &action.classic())
    }

    fn write(&mut self, action: &'static Action, list: &[u8]) -> Result<String, String> {
        let mut lost = Vec::new();
        let mut changes = vec![(action, list.to_vec())];
        for other in ACTIONS
            .iter()
            .filter(|o| o.key != action.key && o.meets(action))
        {
            let had = self.keys(other);
            let kept: Vec<u8> = had.iter().copied().filter(|k| !list.contains(k)).collect();
            if kept.len() != had.len() {
                lost.push((other.name, kept.is_empty()));
                changes.push((other, kept));
            }
        }
        let mut text = self.text.clone();
        // A file that only says Classic PC names no key; one of the player's
        // own must name them all, or the engine gives the rest others.
        if self.layout == Layout::Classic {
            for a in &ACTIONS {
                text = with(&text, a.key, a.aliases, &value(&self.keys(a)));
            }
            for name in NO_KEY {
                text = with(&text, name, &[], "none");
            }
        }
        for (a, keys) in &changes {
            text = with(&text, a.key, a.aliases, &value(keys));
        }
        text = with(&text, "profile", &[], "custom");
        text = with(&text, "pad_layout", &[], "default");
        self.save(text)?;

        let mut said = match list {
            [] => format!("{}: no key.", action.name),
            _ => format!("{}: {}.", action.name, shown(list)),
        };
        for (name, none) in lost {
            said.push_str(&format!(
                " Taken from \"{name}\"{}.",
                if none { ", which has no key now" } else { "" }
            ));
        }
        Ok(said)
    }

    /// Goes back to Classic PC as it comes. The mouse's options stay.
    pub fn reset_all(&mut self) -> Result<String, String> {
        let names: Vec<&str> = ACTIONS
            .iter()
            .flat_map(Action::names)
            .chain(NO_KEY)
            .chain([MELEE, "pad_layout"])
            .collect();
        let text = without(&self.text, &names);
        self.save(with(&text, "profile", &[], "classic"))?;
        Ok("Every key is back to the Classic PC layout.".to_owned())
    }

    pub fn can_undo(&self) -> bool {
        !self.before.is_empty()
    }

    /// Takes back the last change made here.
    pub fn undo(&mut self) -> Result<String, String> {
        if let Some(text) = self.before.last().cloned() {
            self.save(text)?;
            // The change taken back, and the text just put back.
            self.before.truncate(self.before.len() - 2);
        }
        Ok("The last change is undone.".to_owned())
    }

    pub fn number(&self, name: &str, aliases: &[&str]) -> Option<f32> {
        std::iter::once(&name)
            .chain(aliases)
            .find_map(|n| self.entries.get(*n))
            .and_then(|v| v.parse().ok())
            .filter(|v: &f32| v.is_finite())
    }

    /// A switch of the file, read as the engine reads it.
    pub fn switch(&self, name: &str) -> Option<bool> {
        let value = self.entries.get(name)?.to_ascii_lowercase();
        Some(!matches!(&*value, "0" | "off" | "false" | "no"))
    }

    /// Whether W and S are gas and brake: Classic PC has it on by itself.
    pub fn keyboard_driving(&self) -> bool {
        self.switch("keyboard_driving")
            .unwrap_or(self.layout == Layout::Classic)
    }

    pub fn center(&self) -> Center {
        match self
            .entries
            .get("vehicle_auto_center")
            .map(|v| v.to_ascii_lowercase())
            .as_deref()
        {
            Some("auto" | "delay" | "pc") => Center::Later,
            Some("0" | "off" | "false" | "no") => Center::Never,
            _ => Center::Always,
        }
    }

    pub fn set_center(&mut self, center: Center) -> Result<(), String> {
        let value = match center {
            Center::Always => "1",
            Center::Later => "auto",
            Center::Never => "0",
        };
        self.set("vehicle_auto_center", &[], value)
    }

    /// Sets an option that is not a key.
    pub fn set(&mut self, name: &str, aliases: &[&str], value: &str) -> Result<(), String> {
        self.save(with(&self.text, name, aliases, value))
    }

    fn save(&mut self, text: String) -> Result<(), String> {
        let new = self.path.with_extension("ini.new");
        fs::write(&new, &text)
            .and_then(|()| fs::rename(&new, &self.path))
            .map_err(|e| {
                let _ = fs::remove_file(&new);
                format!("Could not save {}: {e}", self.path.display())
            })?;
        let old = std::mem::take(&mut self.text);
        self.before.push(old);
        self.take(text);
        Ok(())
    }
}

/// The keys as the page says them: `W or Arrow up`.
pub fn shown(list: &[u8]) -> String {
    let names: Vec<String> = list.iter().map(|&vk| keys::shown(vk)).collect();
    names.join(" or ")
}

/// Why a key cannot be given to the game.
fn taken_by_fervor(vk: u8) -> Option<&'static str> {
    Some(match vk {
        0x74 => "keeps the mouse and keys as on foot",
        0x75 => "frees the mouse from the game",
        0x76 => "switches the first-person view",
        0x77 => "changes how the camera returns behind a vehicle",
        0x78 => "shows Fervor's performance card",
        0x79 => "opens Fervor's settings in the game",
        0x7A => "changes how the triggers are pressed",
        0xDB | 0xDD => "changes the mouse speed",
        b'1'..=b'4' => "is always the D-pad too",
        _ => return None,
    })
}

/// Whether two lists have the same keys.
fn same(mut a: Vec<u8>, mut b: Vec<u8>) -> bool {
    a.sort_unstable();
    b.sort_unstable();
    a == b
}

fn no_key(value: &str) -> bool {
    ["none", "unbound"]
        .iter()
        .any(|w| value.eq_ignore_ascii_case(w))
}

fn value(list: &[u8]) -> String {
    if list.is_empty() {
        return "none".to_owned();
    }
    let names: Vec<String> = list.iter().map(|&vk| keys::name(vk)).collect();
    names.join(", ")
}

/// The file as text: UTF-16 by its byte order mark, else UTF-8. It is saved
/// back as UTF-8, which the engine reads too.
fn decode(bytes: &[u8]) -> String {
    let wide = |rest: &[u8], word: fn([u8; 2]) -> u16| {
        let words: Vec<u16> = rest.chunks_exact(2).map(|c| word([c[0], c[1]])).collect();
        String::from_utf16_lossy(&words)
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// The name and value of a line that has them.
fn entry(line: &str) -> Option<(&str, &str)> {
    let code = line.split([';', '#']).next()?.trim();
    if code.starts_with('[') {
        return None;
    }
    let (name, value) = code.split_once('=')?;
    Some((name.trim(), value.trim()))
}

fn entries(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(entry)
        .filter(|(name, value)| !name.is_empty() && !value.is_empty())
        .map(|(name, value)| (name.to_ascii_lowercase(), value.to_owned()))
        .collect()
}

fn line_end(text: &str) -> &'static str {
    if text.contains("\r\n") || !text.contains('\n') {
        "\r\n"
    } else {
        "\n"
    }
}

/// `text` with `name = value`: in the place of its line, or at the end. Lines
/// of its aliases go, since the engine might read those instead.
fn with(text: &str, name: &str, aliases: &[&str], value: &str) -> String {
    let end = line_end(text);
    let new = format!("{name} = {value}{end}");
    let mut out = String::with_capacity(text.len() + new.len());
    let mut done = false;
    for line in text.lines() {
        let ours = entry(line).is_some_and(|(n, _)| {
            n.eq_ignore_ascii_case(name) || aliases.iter().any(|a| n.eq_ignore_ascii_case(a))
        });
        if !ours {
            out.push_str(line);
            out.push_str(end);
        } else if !done {
            out.push_str(&new);
            done = true;
        }
    }
    if !done {
        out.push_str(&new);
    }
    out
}

/// `text` without the lines that set any of `names`.
fn without(text: &str, names: &[&str]) -> String {
    let end = line_end(text);
    text.lines()
        .filter(|line| {
            entry(line).is_none_or(|(n, _)| !names.iter().any(|x| n.eq_ignore_ascii_case(x)))
        })
        .flat_map(|line| [line, end])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    /// The engine's source: it reads the file written here.
    const ENGINE: &str = include_str!("../../../crates/fervor-hle/src/modules/gameinput/mouse.rs");

    /// The text between two marks of the engine's source.
    fn between(from: &str, to: &str) -> &'static str {
        let start = ENGINE.find(from).expect(from) + from.len();
        &ENGINE[start..start + ENGINE[start..].find(to).expect(to)]
    }

    fn quoted(text: &str) -> Vec<&str> {
        text.split('"').skip(1).step_by(2).collect()
    }

    fn find(name: &str) -> &'static Action {
        ACTIONS.iter().find(|a| a.name == name).expect(name)
    }

    struct Folder(PathBuf);

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// A Fervor folder with this `controls.ini`.
    fn folder(name: &str, text: Option<&str>) -> Folder {
        let dir =
            std::env::temp_dir().join(format!("fervor-bindings-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        if let Some(text) = text {
            fs::write(dir.join("controls.ini"), text).unwrap();
        }
        Folder(dir)
    }

    fn saved(folder: &Folder) -> HashMap<String, String> {
        entries(&fs::read_to_string(folder.0.join("controls.ini")).unwrap())
    }

    #[test]
    fn classic_pc_is_the_engines() {
        let body = between("const CLASSIC_PRESET: &[(&str, &str)] = &[", "\n];");
        let preset: Vec<(&str, &str)> = body
            .lines()
            .filter(|l| l.trim_start().starts_with('('))
            .map(|l| {
                let q = quoted(l);
                (q[0], q[1])
            })
            .collect();
        for (name, value) in &preset {
            match ACTIONS.iter().find(|a| a.key == *name) {
                Some(a) => assert_eq!(a.classic, *value, "{name}"),
                None => {
                    assert!(NO_KEY.contains(name), "{name}");
                    assert_eq!(*value, "none");
                }
            }
        }
        // One it does not name has the engine's own.
        for a in &ACTIONS {
            assert!(
                preset.iter().any(|(n, _)| *n == a.key)
                    || keys::list(a.classic) == keys::list(a.unnamed),
                "{}",
                a.key
            );
        }
    }

    #[test]
    fn a_key_the_file_does_not_name_is_the_engines_own() {
        let body = between("pub(crate) const CONTROLS: &[ControlMeta] = &[", "\n];");
        let mut seen = HashSet::new();
        for control in body.split("ControlMeta {").skip(1) {
            let field = |name: &str| {
                let at = control.find(name).expect(name) + name.len();
                quoted(control[at..].lines().next().unwrap_or_default())
            };
            let key = field("key:")[0];
            seen.insert(key);
            let Some(a) = ACTIONS.iter().find(|a| a.key == key) else {
                assert!(NO_KEY.contains(&key), "{key}");
                continue;
            };
            assert_eq!(a.aliases, field("aliases:"), "{key}");
            assert_eq!(
                keys::list(a.unnamed),
                keys::list(field("default_text:")[0]),
                "{key}"
            );
        }
        // The rest have no row there: `INI_ONLY_BINDINGS`.
        for a in ACTIONS.iter().filter(|a| !seen.contains(a.key)) {
            let read = format!("push_bind(\"{}\", ", a.key);
            assert!(ENGINE.contains(&read), "{}", a.key);
        }
        let later = quoted(between("const PRESET_ADDITIONS: &[&str] = &[", "\n];"));
        for a in &ACTIONS {
            assert_eq!(a.came_later(), later.contains(&a.key), "{}", a.key);
        }
    }

    #[test]
    fn classic_pc_has_no_key_that_does_two_things() {
        for (i, a) in ACTIONS.iter().enumerate() {
            for b in ACTIONS[i + 1..].iter().filter(|b| a.meets(b)) {
                for key in a.classic() {
                    assert!(!b.classic().contains(&key), "{} and {}", a.name, b.name);
                }
            }
            assert!(a.classic().len() <= a.most(), "{}", a.name);
        }
    }

    #[test]
    fn a_new_folder_is_classic_pc() {
        let dir = folder("new", None);
        let c = Controls::read(&dir.0).unwrap();
        assert_eq!(c.layout(), Layout::Classic);
        assert_eq!(c.keys(find("Jump")), [0x20]);
        assert_eq!(c.keys(find("Headlights")), [b'H']);
        assert!(c.keyboard_driving());
        assert!(!ACTIONS.iter().any(|a| c.is_changed(a)));
        assert!(!c.path().exists());
    }

    #[test]
    fn one_new_key_writes_the_whole_layout() {
        let dir = folder(
            "one",
            Some("; mine\r\nprofile = classic\r\nsensitivity = 1.5\r\n"),
        );
        let mut c = Controls::read(&dir.0).unwrap();
        let said = c.put(find("Jump"), Some(0x20), b'B').unwrap();
        assert_eq!(said, "Jump: B.");
        let now = saved(&dir);
        let get = |k: &str| now.get(k).map(String::as_str);
        assert_eq!(get("profile"), Some("custom"));
        assert_eq!(get("pad_layout"), Some("default"));
        assert_eq!(get("sensitivity"), Some("1.5"));
        assert_eq!(get("sprint"), Some("B"));
        assert_eq!(get("crouch"), Some("Shift"));
        assert_eq!(get("interact"), Some("none"));
        assert!(ACTIONS.iter().all(|a| now.contains_key(a.key)));
        let text = fs::read_to_string(dir.0.join("controls.ini")).unwrap();
        assert!(text.starts_with("; mine\r\nprofile = custom\r\n"));
        // Read again, it is the same.
        let mut c = Controls::read(&dir.0).unwrap();
        assert_eq!(c.layout(), Layout::Own);
        let changed: Vec<_> = ACTIONS.iter().filter(|a| c.is_changed(a)).collect();
        assert_eq!(changed, [find("Jump")]);

        c.reset_all().unwrap();
        let now = saved(&dir);
        assert_eq!(now.len(), 2, "{now:?}");
        assert_eq!(now["profile"], "classic");
        assert_eq!(c.layout(), Layout::Classic);
        c.undo().unwrap();
        assert_eq!(c.keys(find("Jump")), [b'B']);
        assert!(!c.can_undo());
    }

    #[test]
    fn a_key_in_use_moves_and_the_page_says_so() {
        let dir = folder("moves", None);
        let mut c = Controls::read(&dir.0).unwrap();
        // On foot the run is on Shift; at the wheel Shift is the nitro.
        let said = c.put(find("Jump"), None, 0x10).unwrap();
        assert_eq!(
            said,
            "Jump: Space or Shift. Taken from \"Run\", which has no key now."
        );
        assert!(c.keys(find("Run")).is_empty());
        assert_eq!(c.keys(find("Horn and nitro")), [b'G', 0x10]);
        let said = c.put(find("Take cover"), Some(b'Q'), b'E').unwrap();
        assert_eq!(
            said,
            "Take cover: E or Middle click. Taken from \"Interact, get in or out\"."
        );
        // The radio keeps its Q, and headlights lose H to the gas.
        assert_eq!(c.keys(find("Radio and vehicle menu")), [b'Q']);
        c.put(find("Move forward"), Some(b'W'), b'H').unwrap();
        assert!(c.keys(find("Headlights")).is_empty());

        c.undo().unwrap();
        assert_eq!(c.keys(find("Headlights")), [b'H']);
        assert_eq!(c.keys(find("Move forward")), [b'W']);
        c.reset(find("Run")).unwrap();
        assert_eq!(c.keys(find("Run")), [0x10]);
        assert_eq!(c.keys(find("Jump")), [0x20]);
        c.remove(find("Take cover"), 0x04).unwrap();
        assert_eq!(c.keys(find("Take cover")), [b'E']);
    }

    #[test]
    fn some_keys_are_not_to_give() {
        let dir = folder("taken", None);
        let mut c = Controls::read(&dir.0).unwrap();
        assert!(c.put(find("Jump"), None, 0x78).is_err());
        assert!(c.put(find("Jump"), None, b'1').is_err());
        let why = c.put(find("Headlights"), None, b'W').unwrap_err();
        assert!(why.contains("Move forward"), "{why}");
        assert!(!dir.0.join("controls.ini").exists());
        // One key only: the new one takes the place of the old.
        c.put(find("Handbrake"), None, b'N').unwrap();
        assert_eq!(c.keys(find("Handbrake")), [b'N']);
    }

    #[test]
    fn files_for_the_other_controller_layout_are_told_apart() {
        let layout = |name: &str, text: &str| {
            let dir = folder(name, Some(text));
            Controls::read(&dir.0).unwrap().layout()
        };
        assert_eq!(layout("l1", "profile = modern\n"), Layout::Other);
        assert_eq!(
            layout(
                "l2",
                "profile = custom\npad_layout = classic\nsprint = SPACE\n"
            ),
            Layout::Other
        );
        // Without the line, by the keys: Space on X, then on A.
        assert_eq!(
            layout("l3", "sprint = SHIFT\njump = SPACE\n"),
            Layout::Other
        );
        assert_eq!(
            layout("l4", "profile = custom\nA = SPACE\nX = R\n"),
            Layout::Own
        );
        assert_eq!(layout("l5", "sensitivity = 2\n"), Layout::Classic);
        // Named in full and as it comes, bar what came later.
        let full: String = ACTIONS
            .iter()
            .filter(|a| !a.came_later())
            .map(|a| format!("{} = {}\n", a.key, a.classic))
            .chain(["interact = none\n".to_owned()])
            .collect();
        let dir = folder("l6", Some(&format!("profile = classic\n{full}")));
        let c = Controls::read(&dir.0).unwrap();
        assert_eq!(c.layout(), Layout::Classic);
        assert_eq!(c.keys(find("Fire")), [0x20, 0x60]);
    }

    #[test]
    fn old_names_and_other_encodings_are_read() {
        let text = "A = LMB, Space\r\nX = R\r\nLB = none ; no wheel\r\nrb = wrong\r\n";
        let mut wide = vec![0xFF, 0xFE];
        wide.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
        let dir = folder("old", None);
        fs::write(dir.0.join("controls.ini"), wide).unwrap();
        let mut c = Controls::read(&dir.0).unwrap();
        assert_eq!(c.keys(find("Jump")), [0x01, 0x20]);
        assert!(c.keys(find("Weapon wheel")).is_empty());
        // Not a key: the engine's own then.
        assert_eq!(c.keys(find("Take cover")), [b'Q']);
        c.put(find("Weapon wheel"), None, 0x09).unwrap();
        let now = saved(&dir);
        assert!(!now.contains_key("lb"));
        assert_eq!(now["weapon_wheel"], "Tab");
        assert_eq!(now["a"], "LMB, Space");
    }

    #[test]
    fn the_mouse_options_keep_the_layout() {
        let dir = folder("mouse", Some("profile = classic\nmouse_sensitivity = 2\n"));
        let mut c = Controls::read(&dir.0).unwrap();
        assert_eq!(c.number("sensitivity", &["mouse_sensitivity"]), Some(2.0));
        c.set("sensitivity", &["mouse_sensitivity"], "0.80")
            .unwrap();
        c.set_center(Center::Never).unwrap();
        assert_eq!(c.center(), Center::Never);
        assert_eq!(
            fs::read_to_string(c.path()).unwrap(),
            "profile = classic\nsensitivity = 0.80\nvehicle_auto_center = 0\n"
        );
        assert_eq!(c.layout(), Layout::Classic);
        assert_eq!(c.switch("invert_y"), None);
    }

    #[test]
    fn typing_finds_an_action() {
        assert!(find("Horn and nitro").matches(" NITRO "));
        assert!(find("Phone").matches("menus"));
        assert!(!find("Jump").matches("nitro"));
    }
}
