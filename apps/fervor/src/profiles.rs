//! Profiles: everything on the Settings and Graphics tabs under a name, in
//! `profiles\\<name>.ini`, to change between setups (one for the best picture,
//! one for the most frames) without setting each option again.
//!
//! ```text
//! [launcher]
//! frame_rate = 40
//! [game]
//! upscaler_mode = ultra quality
//! ```

use crate::config::{self, Settings};
use crate::game_settings::{self, Section};
use std::fs;
use std::path::{Path, PathBuf};

/// The longest name.
const LONGEST: usize = 40;

/// The part of the file with the game's options.
const GAME: &str = "[game]";

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: String,
    pub settings: Settings,
    /// The game's options: key and value.
    pub game: Vec<(String, String)>,
}

fn folder(root: &Path) -> PathBuf {
    root.join("profiles")
}

fn file(root: &Path, name: &str) -> PathBuf {
    folder(root).join(format!("{name}.ini"))
}

/// The name a profile can have, or what is wrong with the one typed. It is
/// the name of a file too.
pub fn check_name(typed: &str) -> Result<String, String> {
    let name = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return Err("Give the profile a name first.".to_owned());
    }
    if name.chars().count() > LONGEST {
        return Err(format!("The name is too long: {LONGEST} letters at most."));
    }
    if !name
        .chars()
        .all(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '+'))
    {
        return Err("Use letters, numbers, spaces and - _ + in the name.".to_owned());
    }
    // Names Windows keeps for devices, whatever comes after the dot.
    let upper = name.to_ascii_uppercase();
    let port = |p: &str| {
        upper
            .strip_prefix(p)
            .is_some_and(|n| n.len() == 1 && n.chars().all(|c| c.is_ascii_digit()))
    };
    if matches!(&*upper, "CON" | "PRN" | "AUX" | "NUL") || port("COM") || port("LPT") {
        return Err("Windows keeps that name for itself. Use another.".to_owned());
    }
    Ok(name)
}

/// The game's options as they are now.
pub fn values(sections: &[Section]) -> Vec<(String, String)> {
    sections
        .iter()
        .flat_map(|s| &s.options)
        .map(|o| (o.key.clone(), o.value.clone()))
        .collect()
}

/// The profiles there are, by name.
pub fn list(root: &Path) -> Vec<Profile> {
    let Ok(files) = fs::read_dir(folder(root)) else {
        return Vec::new();
    };
    let mut profiles: Vec<Profile> = files
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ini")))
        .filter_map(|p| {
            let name = p.file_stem()?.to_str()?.to_owned();
            Some(parse(name, &config::read_or_empty(&p).ok()?))
        })
        .collect();
    profiles.sort_by_key(|p| p.name.to_lowercase());
    profiles
}

fn parse(name: String, text: &str) -> Profile {
    let (launcher, game) = text.split_once(GAME).unwrap_or((text, ""));
    Profile {
        name,
        settings: config::parse(launcher),
        game: game
            .lines()
            .filter_map(game_settings::entry)
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect(),
    }
}

/// Saves these settings under a name, in place of a profile that has it.
pub fn save(
    root: &Path,
    name: &str,
    settings: &Settings,
    game: &[(String, String)],
) -> Result<(), String> {
    // The rendered text starts with a comment about fervor.ini.
    let rendered = config::render(settings);
    let launcher = rendered
        .lines()
        .filter(|l| !l.starts_with(';') && !l.starts_with("safe_mode"));
    let mut text = String::from("; A Fervor profile (Settings tab).\r\n[launcher]\r\n");
    for line in launcher {
        text.push_str(line);
        text.push_str("\r\n");
    }
    text.push_str(GAME);
    text.push_str("\r\n");
    for (key, value) in game {
        text.push_str(&format!("{key} = {value}\r\n"));
    }
    fs::create_dir_all(folder(root))
        .and_then(|()| fs::write(file(root, name), text))
        .map_err(|e| format!("Could not save the profile: {e}"))
}

pub fn delete(root: &Path, name: &str) -> Result<(), String> {
    fs::remove_file(file(root, name)).map_err(|e| format!("Could not delete the profile: {e}"))
}

impl Profile {
    /// The launcher's settings with this profile on. Safe Mode is about the
    /// next start, not about a setup, so it stays as it is.
    pub fn launcher(&self, now: &Settings) -> Settings {
        Settings {
            safe_mode: now.safe_mode,
            ..self.settings.clone()
        }
    }

    /// The game's options that this profile changes. One the game no longer
    /// has is left out.
    pub fn changes(&self, now: &[(String, String)]) -> Vec<(String, String)> {
        self.game
            .iter()
            .filter(|(key, value)| now.iter().any(|(k, v)| k == key && v != value))
            .cloned()
            .collect()
    }

    /// How many settings are not as they are now.
    pub fn differences(&self, settings: &Settings, game: &[(String, String)]) -> usize {
        let (mine, now) = (
            config::render(&self.launcher(settings)),
            config::render(settings),
        );
        mine.lines()
            .zip(now.lines())
            .filter(|(a, b)| a != b)
            .count()
            + self.changes(game).len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Console;

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect()
    }

    #[test]
    fn a_profile_comes_back_as_it_was_saved() {
        let root = std::env::temp_dir().join(format!("fervor-profiles-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        assert!(list(&root).is_empty());
        let settings = Settings {
            console: Console::SeriesX,
            frame_rate: 40,
            safe_mode: true,
            ..Settings::default()
        };
        let game = pairs(&[("upscaler_mode", "ultra quality"), ("fog", "default")]);
        save(&root, "best picture", &settings, &game).unwrap();
        save(&root, "Fast", &Settings::default(), &[]).unwrap();
        let all = list(&root);
        let names: Vec<_> = all.iter().map(|p| &*p.name).collect();
        assert_eq!(names, ["best picture", "Fast"]);
        assert_eq!(all[0].game, game);
        // Safe Mode is not part of it.
        let now = Settings::default();
        assert_eq!(
            all[0].launcher(&now),
            Settings {
                safe_mode: false,
                ..settings.clone()
            }
        );
        assert!(all[0].launcher(&settings).safe_mode);
        // Saved again under the same name.
        save(&root, "Fast", &settings, &game).unwrap();
        assert_eq!(list(&root)[1].settings.frame_rate, 40);
        delete(&root, "Fast").unwrap();
        assert_eq!(list(&root).len(), 1);
        assert!(delete(&root, "Fast").is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn only_what_differs_changes() {
        let profile = Profile {
            name: "p".to_owned(),
            settings: Settings {
                frame_rate: 30,
                hdr: true,
                ..Settings::default()
            },
            game: pairs(&[("fog", "low"), ("water", "high"), ("gone", "on")]),
        };
        let now = pairs(&[("fog", "high"), ("water", "high"), ("new", "on")]);
        assert_eq!(profile.changes(&now), pairs(&[("fog", "low")]));
        assert_eq!(profile.differences(&Settings::default(), &now), 3);
        let on = profile.launcher(&Settings::default());
        assert_eq!(profile.differences(&on, &pairs(&[("fog", "low")])), 0);
    }

    #[test]
    fn a_name_is_also_a_file_name() {
        assert_eq!(check_name("  Best   picture ").unwrap(), "Best picture");
        assert_eq!(check_name("Rápido 60+").unwrap(), "Rápido 60+");
        for bad in [
            "",
            "   ",
            "a/b",
            "..",
            "con",
            "Lpt1",
            "a:b",
            &"x".repeat(41),
        ] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }
}
