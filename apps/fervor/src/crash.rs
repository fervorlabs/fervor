//! After a game that did not close normally: what happened in plain words,
//! what to try, and a report to share.
//!
//! The engine writes what it knows to `logs\play.log`: the exception and
//! where it was, a device removal, or the error it stopped on. The addresses
//! and codes here are the ones `docs/troubleshooting-and-crashes.md` explains,
//! with the launcher's own pages as the place of each fix.

use crate::Tab;
use crate::console::{Level, parse_line, plain};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// How a run of the game ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct End {
    pub code: i32,
    /// How long it ran.
    pub ran: Duration,
}

/// Something to try, and the page to do it on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fix {
    pub text: String,
    pub page: Option<Tab>,
}

/// An end explained.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Crash {
    pub end: End,
    pub title: String,
    pub why: String,
    pub fixes: Vec<Fix>,
}

impl Crash {
    /// The exit code and the time, for a grey line under the explanation.
    pub fn details(&self) -> String {
        format!(
            "Exit code {}  ·  {}",
            code_text(self.end.code),
            ran(self.end.ran)
        )
    }
}

/// `after 12 minutes`.
fn ran(time: Duration) -> String {
    match time.as_secs() {
        s @ 0..120 => format!("after {s} seconds"),
        s => format!("after {} minutes", s / 60),
    }
}

/// Windows' codes in hexadecimal, small ones as they are.
fn code_text(code: i32) -> String {
    if (0..1000).contains(&code) {
        code.to_string()
    } else {
        format!("{:#010X}", code.cast_unsigned()).replace("0X", "0x")
    }
}

/// The exception that ended the run, from the engine's line `unhandled
/// exception 0x80000003 at module.dll+0x2279daa`.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Exception {
    module: String,
    at: u64,
}

/// The title's own code: the one build whose addresses are known.
const TITLE_IMAGE: &str = "fervor-image-b99f876b74d4a77f";

/// What the engine's log says of the end.
#[derive(Debug, Default)]
struct Evidence {
    exception: Option<Exception>,
    device_removed: bool,
    out_of_memory: bool,
    /// The NVIDIA shader heap of the run, in MB.
    shader_heap: Option<u32>,
    /// `Error: ...`, the error the engine itself stopped on.
    error: Option<String>,
}

fn evidence(log: &str) -> Evidence {
    let mut found = Evidence::default();
    for raw in log.lines() {
        let line = plain(raw);
        if found.exception.is_none()
            && let Some((_, rest)) = line.split_once("unhandled exception ")
        {
            found.exception = exception(rest);
        }
        found.device_removed |=
            line.contains("GPU device removed") || line.contains("; device removed: ");
        found.out_of_memory |= line.contains("os error 1455") || line.contains("0x8007000E");
        if line.starts_with("nvidia ")
            && let Some((_, rest)) = line.split_once(" shader heap: ")
        {
            found.shader_heap = rest.split(' ').next().and_then(|mb| mb.parse().ok());
        }
        if found.error.is_none()
            && let Some(error) = line.strip_prefix("Error: ")
        {
            found.error = Some(error.trim().to_owned());
        }
    }
    found
}

/// `0x80000003 at module.dll+0x2279daa (...)`.
fn exception(text: &str) -> Option<Exception> {
    let (_, place) = text.split_once(" at ")?;
    let (module, rest) = place.rsplit_once("+0x")?;
    let digits = rest
        .split(|c: char| !c.is_ascii_hexdigit())
        .next()
        .unwrap_or("");
    Some(Exception {
        module: module.trim().to_owned(),
        at: u64::from_str_radix(digits, 16).ok()?,
    })
}

fn fix(page: Option<Tab>, text: &str) -> Fix {
    Fix {
        text: text.to_owned(),
        page,
    }
}

/// Libraries other programs put into a game, and the program's name.
const OVERLAYS: [(&str, &str); 7] = [
    ("rtsshooks", "RivaTuner Statistics Server"),
    ("discordhook", "Discord's overlay"),
    ("gameoverlayrenderer", "Steam's overlay"),
    ("nvspcap", "NVIDIA's overlay"),
    ("graphics-hook", "OBS game capture"),
    ("medal-hook", "Medal"),
    ("owclient", "Overwolf"),
];

/// Explains how the run ended. `None` when it closed normally or was closed
/// from outside (Task Manager, Windows shutting down). `mods` are the names
/// of the mods in the mods folder.
pub fn explain(end: End, log: &str, mods: &[String]) -> Option<Crash> {
    if end.code == 0 {
        return None;
    }
    let seen = evidence(log);
    let (title, why, fixes) = by_place(&seen, mods)
        .or_else(|| by_log(&seen))
        .or_else(|| by_code(end.code))
        .or_else(|| by_error(end.code, &seen))?;
    Some(Crash {
        end,
        title,
        why,
        fixes,
    })
}

type Said = (String, String, Vec<Fix>);

fn said(title: &str, why: &str, fixes: Vec<Fix>) -> Said {
    (title.to_owned(), why.to_owned(), fixes)
}

/// By where the exception was: a known place in the title, a mod, another
/// program's library, or the graphics driver.
fn by_place(seen: &Evidence, mods: &[String]) -> Option<Said> {
    let exception = seen.exception.as_ref()?;
    let module = exception.module.to_ascii_lowercase();
    if module.starts_with(TITLE_IMAGE) {
        return in_title(exception.at);
    }
    if let Some(name) = mods.iter().find(|m| m.eq_ignore_ascii_case(&module)) {
        return Some((
            format!("The mod {name} crashed the game"),
            "The crash was in the mod's own code.".to_owned(),
            vec![
                fix(Some(Tab::Mods), "Turn that mod off and start again."),
                fix(
                    None,
                    "Look for a newer version of it, made for this version of the game.",
                ),
            ],
        ));
    }
    if let Some((_, name)) = OVERLAYS.iter().find(|(file, _)| module.starts_with(file)) {
        return Some((
            format!("{name} crashed the game"),
            "The crash was in a library that program puts into games.".to_owned(),
            vec![fix(
                None,
                "Close that program, or turn its in-game overlay off, and start again.",
            )],
        ));
    }
    if module.starts_with("nv") || module.starts_with("_nv") {
        return Some(said(
            "The NVIDIA driver crashed",
            "The crash was in the graphics driver, not in the game.",
            driver_fixes(seen),
        ));
    }
    None
}

/// The places in the title whose cause is known.
fn in_title(at: u64) -> Option<Said> {
    Some(match at {
        0x3e4_2541 => said(
            "A game file is missing",
            "The game folder has no data\\ttdb\\graphics\\ttdb_graphics.ttpf, which the game needs to enter the world.",
            vec![fix(
                Some(Tab::Setup),
                "Copy that file again from a complete copy of your game, and check that the game folder on the Setup tab is the complete one.",
            )],
        ),
        0x223_7178 | 0x223_7320 => said(
            "The game's files could not be opened",
            "An .rpf file is missing, damaged or renamed, or the game's .exe is not in the same folder as the .rpf files.",
            vec![fix(
                Some(Tab::Setup),
                "Check that game_scarlett_master.exe is beside appdata0.rpf and the other .rpf files, then pick that folder again on the Setup tab.",
            )],
        ),
        0x1ce_6e13 | 0x29d_efb1 => said(
            "A game file is damaged",
            "An .rpf file is shorter than it should be or partly empty. That happens when a copy or an extraction was interrupted.",
            vec![fix(
                None,
                "Compare the sizes of the .rpf files with your original copy of the game, and copy again the ones that differ.",
            )],
        ),
        0x247_af2d => said(
            "This output resolution does not work",
            "The game has no menu made for the output size that was set.",
            vec![fix(
                Some(Tab::Settings),
                "Pick another Output resolution on the Settings tab, or the game's own.",
            )],
        ),
        0x247_3e88 => said(
            "The picture is rendered at too high a size",
            "The game ran out of room for its picture buffers at this render size.",
            vec![fix(
                Some(Tab::Graphics),
                "Set Upscaler mode to Quality or Balanced on the Graphics tab, and the options above High back to their default.",
            )],
        ),
        0x221_9650 => said(
            "The game stopped while it was starting",
            "On Xbox Series S this happens with Upscaler mode at Native: that version has no room for it.",
            vec![fix(
                Some(Tab::Graphics),
                "Set Upscaler mode to Ultra quality or Quality on the Graphics tab.",
            )],
        ),
        0x4dc_bc9d => said(
            "The game could not use your sound device",
            "It started without a sound output and stopped a few seconds later.",
            vec![fix(
                None,
                "Pick a playback device in Windows Settings > System > Sound, open it, set its Spatial sound once (Off is fine), and start again.",
            )],
        ),
        0x227_9daa => said(
            "The game's texture memory was too small",
            "The streaming budget is far below what this version of the game is made for, so it waited for textures that never fitted.",
            vec![
                fix(
                    Some(Tab::Settings),
                    "Set Streaming budget to Auto or higher on the Settings tab (about 4000 MB for Series S).",
                ),
                fix(
                    Some(Tab::Graphics),
                    "To use less card memory, lower Texture detail on the Graphics tab instead.",
                ),
            ],
        ),
        0x221_5c35 | 0x23c_f683 => said(
            "The game stood still for 30 seconds",
            "It then closes itself. Usually its shaders were still being built, or the disk was too slow to follow.",
            vec![
                fix(
                    Some(Tab::Play),
                    "Use Prepare shaders before you play. What was built so far is kept.",
                ),
                fix(
                    Some(Tab::PcCheck),
                    "Keep the game and Fervor on an SSD, with free space on it.",
                ),
            ],
        ),
        _ => return None,
    })
}

/// What to do about the graphics card or its driver.
fn driver_fixes(seen: &Evidence) -> Vec<Fix> {
    let mut fixes = Vec::new();
    // Below 1024 MB the heap fills soon after the loading screen.
    if seen.shader_heap.is_none_or(|mb| mb < 1024) {
        fixes.push(fix(
            Some(Tab::Setup),
            "Set the NVIDIA shader heap on the Setup tab: this is the usual cause when it is not set.",
        ));
    }
    fixes.push(fix(
        None,
        "Install the newest NVIDIA driver, then restart the PC.",
    ));
    fixes.push(fix(
        None,
        "If the card is overclocked or undervolted, put it back to its normal speed.",
    ));
    fixes
}

/// By what the log says besides an exception.
fn by_log(seen: &Evidence) -> Option<Said> {
    if seen.device_removed {
        return Some(card_stopped(seen));
    }
    if seen.out_of_memory {
        return Some(said(
            "Windows ran out of memory",
            "The memory and the page file together were full.",
            vec![
                fix(
                    Some(Tab::PcCheck),
                    "Let Windows manage the page file: the PC check tab says if it does, and can set it.",
                ),
                fix(
                    None,
                    "Close browsers and other big programs while you play.",
                ),
            ],
        ));
    }
    None
}

fn card_stopped(seen: &Evidence) -> Said {
    let mut fixes = driver_fixes(seen);
    fixes.push(fix(
        Some(Tab::Graphics),
        "Lower Texture detail one level on the Graphics tab, in case the card's memory was full.",
    ));
    said(
        "The graphics card stopped answering",
        "Windows reset the card's driver, and the game cannot go on after that.",
        fixes,
    )
}

/// By the exit code alone.
fn by_code(code: i32) -> Option<Said> {
    Some(match code.cast_unsigned() {
        // DXGI_ERROR_DEVICE_REMOVED, DEVICE_HUNG, DEVICE_RESET.
        0x887A_0005..=0x887A_0007 => card_stopped(&Evidence::default()),
        0xC000_0135 => said(
            "Windows could not find a file the engine needs",
            "One of the .dll files in Fervor's bin folder is missing. Some antivirus programs remove them.",
            vec![fix(
                Some(Tab::Builds),
                "Install the build again on the Builds tab, and check your antivirus' quarantine if it happens again.",
            )],
        ),
        78 => said(
            "This graphics card cannot run the game",
            "It has no ray tracing or no mesh shaders, which the game needs. Fervor is made for NVIDIA GeForce RTX cards.",
            vec![fix(
                Some(Tab::Setup),
                "On a laptop with an RTX card, press Set high performance on the Setup tab: the game was on the other graphics chip.",
            )],
        ),
        0xC000_001D => said(
            "This processor cannot run the game",
            "It has no support for an instruction the game uses.",
            Vec::new(),
        ),
        0xCFFF_FFFF => said(
            "The game stopped responding and was closed",
            "Windows closed it, or you did when Windows asked.",
            vec![
                fix(
                    Some(Tab::Play),
                    "If shaders were being built, use Prepare shaders first: a long build looks like a freeze.",
                ),
                fix(
                    None,
                    "Wait about 30 seconds the next time. The game then closes itself, and the report says where it stood still.",
                ),
            ],
        ),
        _ => return None,
    })
}

/// The engine's own error, or an end nothing here explains.
fn by_error(code: i32, seen: &Evidence) -> Option<Said> {
    if let Some(error) = &seen.error {
        return Some((
            "The engine stopped with an error".to_owned(),
            error.clone(),
            vec![fix(
                Some(Tab::Setup),
                "Check the game folder and the installed build on the Setup and Builds tabs.",
            )],
        ));
    }
    // A program ended from outside gets a small code (Task Manager gives 1),
    // or Windows' code for a program ended with the session.
    if seen.exception.is_none()
        && ((0..1000).contains(&code) || code.cast_unsigned() == 0x4001_0004)
    {
        return None;
    }
    Some(said(
        "The game crashed",
        "The cause is not one Fervor knows.",
        vec![
            fix(
                Some(Tab::Play),
                "Start it in Safe Mode once (no mods, no frame generation, a window). If it runs like that, a mod or frame generation is the cause.",
            ),
            fix(
                None,
                "If it happens again, make a report and add it to an issue on Fervor's GitHub page.",
            ),
        ],
    ))
}

/// The last run's end, kept until the next start so that the explanation is
/// still there when the launcher is opened again.
fn end_file(root: &Path) -> PathBuf {
    root.join("logs").join("last-crash.txt")
}

pub fn remember(root: &Path, end: End) -> std::io::Result<()> {
    fs::write(
        end_file(root),
        format!("code={}\nseconds={}\n", end.code, end.ran.as_secs()),
    )
}

pub fn forget(root: &Path) {
    // Nothing to remove is the usual case.
    let _ = fs::remove_file(end_file(root));
}

pub fn remembered(root: &Path) -> Option<End> {
    let text = fs::read_to_string(end_file(root)).ok()?;
    let value = |name: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
            .map(str::trim)
    };
    Some(End {
        code: value("code")?.parse().ok()?,
        ran: Duration::from_secs(value("seconds")?.parse().ok()?),
    })
}

/// The log's lines that describe the PC and the run.
const HEADER: [&str; 9] = [
    "fervor ", "os ", "cpu ", "memory ", "launch ", "nvidia ", "console ", "gpu ", "mods ",
];
/// The most of a log line a report has.
const LINE_CHARS: usize = 300;
/// The newest warnings and errors a report has.
const PROBLEMS: usize = 15;

/// A report short enough to paste into a chat or an issue: the PC, how the
/// run ended, the engine's crash lines and its last warnings, without the
/// player's Windows name.
pub fn report(crash: &Crash, log: &str) -> String {
    let lines: Vec<String> = log.lines().map(plain).collect();
    let mut out = format!(
        "Fervor {} crash report\n{}: {}\n{}\n",
        crate::VERSION,
        crash.title,
        crash.why,
        crash.details()
    );
    let mut part = |name: &str, picked: Vec<&str>| {
        if !picked.is_empty() {
            out.push_str(&format!("\n{name}\n"));
            for line in picked {
                out.extend(line.chars().take(LINE_CHARS));
                out.push('\n');
            }
        }
    };
    let untimed = |line: &&String| !line.starts_with("20");
    part(
        "PC",
        lines
            .iter()
            .take(80)
            .filter(untimed)
            .filter(|l| HEADER.iter().any(|h| l.starts_with(h)))
            .map(String::as_str)
            .collect(),
    );
    // The first report of the exception: its line, what is known of it, the
    // registers and the calls that led there.
    let first = lines
        .iter()
        .position(|l| l.contains("unhandled exception "));
    part(
        "Crash",
        first.map_or_else(Vec::new, |i| {
            let more = lines[i + 1..]
                .iter()
                .take_while(|l| l.starts_with("  "))
                .take(20);
            std::iter::once(&lines[i])
                .chain(more)
                .map(String::as_str)
                .collect()
        }),
    );
    let mut problems: Vec<&str> = Vec::new();
    for line in lines.iter().rev() {
        if problems.len() == PROBLEMS {
            break;
        }
        let parsed = parse_line(line);
        // One of each kind: the same warning often comes many times.
        let kind = |l: &str| parse_line(l).text.chars().take(60).collect::<String>();
        if matches!(parsed.level, Level::Warn | Level::Error)
            && !problems.iter().any(|p| kind(p) == kind(line))
        {
            problems.push(line);
        }
    }
    problems.reverse();
    part("Last warnings and errors", problems);
    without_user(&out)
}

/// `text` with the folder name after each `\Users\` replaced: it is often
/// the player's real name.
fn without_user(text: &str) -> String {
    const USERS: &str = "\\users\\";
    // ASCII only, so that every offset is the same in both.
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut from = 0;
    while let Some(i) = lower[from..].find(USERS) {
        let name = from + i + USERS.len();
        let len = text[name..]
            .find(['\\', '/', '"', '\n', ':', '<', '>', '|', '*', '?'])
            .unwrap_or(text.len() - name);
        out.push_str(&text[from..name]);
        out.push_str("<user>");
        from = name + len;
    }
    out.push_str(&text[from..]);
    out
}

/// Has the engine pack the logs and settings into a `.zip` in `logs\`
/// (`fervor-engine.exe zip-logs`, which leaves the Windows name out of
/// them); gives the file.
pub fn make_zip(engine: &Path, root: &Path) -> Result<PathBuf, String> {
    let mut cmd = Command::new(engine);
    cmd.arg("zip-logs").current_dir(root);
    let log = root.join("logs").join("play.log");
    if log.is_file() {
        cmd.arg("--play-log").arg(log);
    }
    let out = crate::launch::hidden(&mut cmd)
        .output()
        .map_err(|e| format!("could not start the engine: {e}"))?;
    let text = String::from_utf8_lossy(&out.stdout);
    zip_named(&text).ok_or_else(|| {
        let err = String::from_utf8_lossy(&out.stderr);
        let first = err.lines().find(|l| !l.trim().is_empty());
        format!(
            "the engine made no report: {}",
            first.unwrap_or("it did not say why")
        )
    })
}

/// The file in the engine's line `Logs zipped (12 KB): C:\...\x.zip`.
fn zip_named(text: &str) -> Option<PathBuf> {
    text.lines()
        .find_map(|l| l.strip_prefix("Logs zipped (")?.split_once("): "))
        .map(|(_, path)| PathBuf::from(path.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn end(code: u32) -> End {
        End {
            code: code.cast_signed(),
            ran: Duration::from_secs(754),
        }
    }

    fn explained(code: u32, log: &str) -> Crash {
        explain(end(code), log, &[]).expect("explained")
    }

    const DEADLOCK: &str = "fervor         build 0.2.0, commit abc\n\
        os             Windows 10.0 build 26300\n\
        nvidia         shader heap: 1024 MiB, from the driver profile\n\
        title          7952987A, storage C:\\Users\\Ana Ruiz\\AppData\\Local\\Fervor\\data\n\
        launch         FERVOR_DATA_DIR=C:\\Users\\Ana Ruiz\\AppData\\Local\\Fervor\\data\n\
        2026-12-13T17:32:40.000000Z \u{1b}[33m WARN\u{1b}[0m fervor_gpu::host: heaps: 12 MB left\n\
        2026-12-13T17:32:41.000000Z  WARN fervor_gpu::host: heaps: 12 MB left\n\
        fervor: unhandled exception 0x80000003 at fervor-image-b99f876b74d4a77f.dll+0x2279daa\n\
        \x20 known cause: the title's own streaming deadlock check\n\
        \x20 #0  fervor-image-b99f876b74d4a77f.dll+0x2279daa\n\
        fervor: memory dump written: C:\\Users\\Ana Ruiz\\x.dmp (241 MB)\n";

    #[test]
    fn a_known_place_in_the_title_is_explained_with_the_page_that_fixes_it() {
        let crash = explained(0x8000_0003, DEADLOCK);
        assert!(crash.title.contains("texture memory"), "{crash:?}");
        assert_eq!(crash.fixes[0].page, Some(Tab::Settings));
        assert_eq!(crash.details(), "Exit code 0x80000003  ·  after 12 minutes");
        // The same address in another build of the title says nothing.
        let other = DEADLOCK.replace("b99f876b74d4a77f", "0123456789abcdef");
        assert_eq!(
            explained(0x8000_0003, &other).title,
            "The game crashed",
            "an address of another build was looked up"
        );
    }

    #[test]
    fn a_removed_card_asks_for_the_shader_heap_only_when_it_is_small() {
        // The device removal line of a real log.
        let log = "2026-12-13T15:31:28Z ERROR fervor_gpu::host: host GPU device removed after 1 submissions sent ahead of 1 lists; device removed: The GPU will not respond to more commands (0x887A0006)\n";
        let heap_asked = |heap: &str| {
            explained(0x887A_0006, &format!("nvidia         {heap}\n{log}"))
                .fixes
                .iter()
                .any(|f| f.text.contains("shader heap"))
        };
        assert!(heap_asked("shader heap: 512 MiB, the driver's default"));
        assert!(!heap_asked(
            "shader heap: 1024 MiB, from the driver profile"
        ));
        assert_eq!(
            explained(0x887A_0005, "").title,
            "The graphics card stopped answering"
        );
    }

    #[test]
    fn the_module_names_a_mod_an_overlay_or_the_driver() {
        let title = |module: &str| {
            let log =
                format!("fervor: unhandled exception 0xc0000005 at {module}+0x12f (read 0x8)");
            explain(end(0xC000_0005), &log, &["Trainer.asi".to_owned()])
                .expect("explained")
                .title
        };
        assert!(title("trainer.asi").contains("Trainer.asi"));
        assert!(title("RTSSHooks64.dll").contains("RivaTuner"));
        assert!(title("nvspcap64.dll").contains("overlay"));
        assert!(title("nvwgf2umx.dll").contains("NVIDIA driver"));
        assert_eq!(title("fervor-engine.exe"), "The game crashed");
    }

    #[test]
    fn a_game_closed_from_outside_is_no_crash() {
        assert_eq!(explain(end(0), "", &[]), None);
        assert_eq!(explain(end(1), "", &[]), None);
        assert_eq!(explain(end(0x4001_0004), "", &[]), None);
        let crash = explained(1, "Error: game-dir.txt names a folder that is not there\n");
        assert!(crash.why.contains("game-dir.txt"));
        assert!(explained(78, "").title.contains("graphics card"));
    }

    #[test]
    fn the_report_has_the_crash_once_and_no_windows_name() {
        let report = report(&explained(0x8000_0003, DEADLOCK), DEADLOCK);
        assert!(report.contains("+0x2279daa"), "{report}");
        assert!(report.contains("os             Windows 10.0"), "{report}");
        assert_eq!(report.matches("heaps: 12 MB left").count(), 1, "{report}");
        assert!(!report.contains("Ana"), "{report}");
        assert!(!report.contains("Ruiz"), "{report}");
        assert!(report.contains("\\Users\\<user>\\AppData"), "{report}");
    }

    #[test]
    fn a_name_at_the_end_or_beside_other_letters_is_left_out_too() {
        assert_eq!(without_user("c:\\users\\Ñandú"), "c:\\users\\<user>");
        assert_eq!(
            without_user("É C:\\Users\\Ana\\a C:\\Users\\Ana\\b"),
            "É C:\\Users\\<user>\\a C:\\Users\\<user>\\b"
        );
        assert_eq!(without_user("no path"), "no path");
    }

    #[test]
    fn the_last_end_is_remembered_until_forgotten() {
        let root = std::env::temp_dir().join(format!("fervor-crash-{}", std::process::id()));
        fs::create_dir_all(root.join("logs")).unwrap();
        assert_eq!(remembered(&root), None);
        remember(&root, end(0x887A_0006)).unwrap();
        assert_eq!(remembered(&root), Some(end(0x887A_0006)));
        forget(&root);
        assert_eq!(remembered(&root), None);
        fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_engines_zip_line_names_the_file() {
        let text = "in the zip: play.log\nLogs zipped (12 KB): C:\\Fervor\\logs\\a (1).zip\n";
        assert_eq!(
            zip_named(text),
            Some(PathBuf::from("C:\\Fervor\\logs\\a (1).zip"))
        );
        assert_eq!(zip_named("Error: no"), None);
    }
}
