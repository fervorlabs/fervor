//! The PC check's Health card: what in Windows makes the game crash or run
//! slow (the page file, the disk, the driver, power, programs that get in
//! the way), and buttons for what the launcher can put right.
//!
//! Windows is read by one PowerShell script that changes nothing. A fix is
//! only made when its button is pressed, and the ones for the whole PC ask
//! for administrator once.

use crate::pc::{Heap, Pc, Vendor};
use std::path::Path;

/// What the script read. `None`: not known.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Facts {
    /// Windows sizes the page file itself.
    pub page_file_managed: Option<bool>,
    pub page_file_mb: Option<u64>,
    /// The NVIDIA driver as NVIDIA numbers it (`572.70`).
    pub driver: Option<String>,
    pub driver_days: Option<u32>,
    /// A laptop running from its battery.
    pub on_battery: Option<bool>,
    pub power_saver: Option<bool>,
    /// Free space where the Fervor folder is, in GB.
    pub free_gb: Option<u64>,
    /// The drives of the game and of Fervor that are hard disks (`D`).
    pub hard_disks: Vec<char>,
    /// The programs running, by file name without `.exe`.
    pub programs: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Good,
    /// Worth knowing, nothing wrong.
    Note,
    Warn,
}

/// What a button puts right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remedy {
    HighPerformanceGpu,
    /// The NVIDIA shader heap, in MB.
    ShaderHeap(u32),
    GpuScheduling,
    PageFile,
}

impl Remedy {
    /// Whether Windows asks for administrator.
    pub fn for_all_users(self) -> bool {
        self != Remedy::HighPerformanceGpu
    }

    /// Whether it needs a restart to take effect.
    pub fn restart(self) -> bool {
        matches!(self, Remedy::GpuScheduling | Remedy::PageFile)
    }

    pub fn name(self) -> &'static str {
        match self {
            Remedy::HighPerformanceGpu => "the high-performance GPU",
            Remedy::ShaderHeap(_) => "the NVIDIA shader heap",
            Remedy::GpuScheduling => "GPU scheduling",
            Remedy::PageFile => "the page file",
        }
    }
}

/// One line of the Health card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub state: State,
    /// The state in a word or two.
    pub now: String,
    pub about: String,
    pub remedy: Option<Remedy>,
    /// A page to open instead of a remedy: its button and address.
    pub link: Option<(&'static str, &'static str)>,
}

/// The drive letter of a Windows path.
fn drive(path: &Path) -> Option<char> {
    let text = path.to_str()?;
    let mut chars = text.chars();
    let letter = chars.next().filter(char::is_ascii_alphabetic)?;
    (chars.next() == Some(':')).then(|| letter.to_ascii_uppercase())
}

/// The script for a Fervor folder and a game folder: `name<TAB>value` lines,
/// and nothing for what cannot be read. Only single quotes, which reach
/// PowerShell unchanged.
fn script(root: &Path, game: Option<&Path>) -> String {
    let mut text = String::from(
        "$ErrorActionPreference = 'SilentlyContinue'; \
         function say($n, $v) { if ($v -ne $null) { $n + [char]9 + $v } }; \
         $c = Get-CimInstance Win32_ComputerSystem; \
         if ($c) { say 'page_file_managed' ([int]$c.AutomaticManagedPagefile) }; \
         $p = 0; Get-CimInstance Win32_PageFileUsage | ForEach-Object { $p += $_.AllocatedBaseSize }; \
         say 'page_file_mb' ([int]$p); \
         $g = Get-CimInstance Win32_VideoController | Where-Object { $_.Name -match 'NVIDIA' } | Select-Object -First 1; \
         if ($g) { say 'driver' $g.DriverVersion; \
         if ($g.DriverDate) { say 'driver_days' ([int]((Get-Date) - $g.DriverDate).TotalDays) } }; \
         $b = Get-CimInstance Win32_Battery | Select-Object -First 1; \
         if ($b) { say 'on_battery' ([int]($b.BatteryStatus -eq 1)) }; \
         say 'power_plan' ((powercfg.exe /getactivescheme) -join ' '); \
         Get-Process | Select-Object -ExpandProperty ProcessName -Unique | ForEach-Object { say 'program' $_ }; ",
    );
    let here = drive(root);
    if let Some(d) = here {
        text.push_str(&format!(
            "say 'free_gb' ([int][math]::Floor(([IO.DriveInfo]'{d}').AvailableFreeSpace / 1GB)); "
        ));
    }
    let mut drives: Vec<char> = [here, game.and_then(drive)].into_iter().flatten().collect();
    drives.dedup();
    for d in drives {
        text.push_str(&format!(
            "if ((Get-Partition -DriveLetter {d} | Get-Disk | Get-PhysicalDisk).MediaType -eq 'HDD') {{ say 'hard_disk' '{d}' }}; "
        ));
    }
    // The last answer's failure is not the script's.
    text.push_str("exit 0");
    text
}

/// Reads Windows. It takes a second or two: not for the window's thread.
pub fn read(root: &Path, game: Option<&Path>) -> Result<Facts, String> {
    crate::setup::powershell(&script(root, game)).map(|text| parse(&text))
}

/// Windows' power saver plan.
const POWER_SAVER: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";

fn parse(text: &str) -> Facts {
    let mut facts = Facts::default();
    for line in text.lines() {
        let Some((name, value)) = line.split_once('\t') else {
            continue;
        };
        let value = value.trim();
        match name.trim() {
            "page_file_managed" => facts.page_file_managed = Some(value == "1"),
            "page_file_mb" => facts.page_file_mb = value.parse().ok(),
            "driver" => facts.driver = nvidia_version(value),
            "driver_days" => facts.driver_days = value.parse().ok(),
            "on_battery" => facts.on_battery = Some(value == "1"),
            "power_plan" if !value.is_empty() => {
                facts.power_saver = Some(value.to_ascii_lowercase().contains(POWER_SAVER));
            }
            "free_gb" => facts.free_gb = value.parse().ok(),
            "hard_disk" => facts.hard_disks.extend(value.chars().next()),
            "program" => facts.programs.push(value.to_owned()),
            _ => {}
        }
    }
    facts
}

/// NVIDIA's own number of a driver from Windows' (`32.0.15.7270` is 572.70:
/// the last five digits).
fn nvidia_version(windows: &str) -> Option<String> {
    let digits: String = windows.chars().filter(char::is_ascii_digit).collect();
    let last = digits.get(digits.len().checked_sub(5)?..)?;
    Some(format!(
        "{}.{}",
        last[..3].trim_start_matches('0'),
        &last[3..]
    ))
}

/// Programs that turn a controller into another one: the game then gets each
/// button twice, or another button.
const REMAPPERS: [(&str, &str); 7] = [
    ("ds4windows", "DS4Windows"),
    ("rewasd", "reWASD"),
    ("betterjoy", "BetterJoy"),
    ("joytokey", "JoyToKey"),
    ("antimicrox", "AntiMicroX"),
    ("inputmapper", "InputMapper"),
    ("x360ce", "x360ce"),
];

/// Programs that draw into other programs' windows.
const DRAWN_OVER: [(&str, &str); 4] = [
    ("rtss", "RivaTuner Statistics Server"),
    ("msiafterburner", "MSI Afterburner"),
    ("medal", "Medal"),
    ("overwolf", "Overwolf"),
];

fn running(programs: &[String], known: &[(&str, &'static str)]) -> Vec<&'static str> {
    known
        .iter()
        .filter(|(file, _)| {
            programs
                .iter()
                .any(|p| p.to_ascii_lowercase().starts_with(file))
        })
        .map(|(_, name)| *name)
        .collect()
}

/// Memory and page file together that the game fits in with room to spare
/// (`docs/troubleshooting-and-crashes.md`: 16 GB of page file on a PC with
/// 16 GB of memory).
const COMMIT_MB: u64 = 32_000;
/// Memory with which the game does without a page file.
const NO_PAGE_FILE_GB: u64 = 60;
/// Free space the shader cache can still grow into.
const FREE_GB: u64 = 15;
/// The age past which a driver is worth updating.
const DRIVER_DAYS: u32 = 365;

/// The Health card's lines for this PC, the ones that need something first.
pub fn checks(pc: &Pc, facts: &Facts, gpu_preference_set: bool) -> Vec<Check> {
    let mut out = Vec::new();
    let mut add = |name, state, now: &str, about: String, remedy| {
        out.push(Check {
            name,
            state,
            now: now.to_owned(),
            about,
            remedy,
            link: None,
        });
    };
    if gpu_preference_set {
        add(
            "Graphics card for Fervor",
            State::Good,
            "High performance",
            "Windows runs Fervor on the NVIDIA card.".to_owned(),
            None,
        );
    } else if pc.laptop() {
        add(
            "Graphics card for Fervor",
            State::Warn,
            "Not set",
            "A laptop has two graphics chips: tell Windows to run Fervor on the NVIDIA card."
                .to_owned(),
            Some(Remedy::HighPerformanceGpu),
        );
    }
    if pc.vendor == Vendor::Nvidia {
        let wanted = if pc.vram_mb < 11_000 { 1024 } else { 2048 };
        let about =
            "The driver's default fills up soon after the loading screen, which is a common crash.";
        match pc.heap {
            Heap::Mb(mb) if mb >= 1024 => add(
                "NVIDIA shader heap",
                State::Good,
                &format!("{mb} MB"),
                "Large enough for the game's shaders.".to_owned(),
                None,
            ),
            Heap::Mb(mb) => add(
                "NVIDIA shader heap",
                State::Warn,
                &format!("{mb} MB"),
                about.to_owned(),
                Some(Remedy::ShaderHeap(wanted)),
            ),
            Heap::Default => add(
                "NVIDIA shader heap",
                State::Warn,
                "Driver's default",
                about.to_owned(),
                Some(Remedy::ShaderHeap(wanted)),
            ),
            Heap::Unknown => {}
        }
        match pc.gpu_scheduling {
            Some(true) => add(
                "GPU scheduling",
                State::Good,
                "On",
                "DLSS frame generation needs it.".to_owned(),
                None,
            ),
            Some(false) if pc.rtx_40_or_50() => add(
                "GPU scheduling",
                State::Warn,
                "Off",
                "DLSS frame generation needs Windows' Hardware-accelerated GPU scheduling. The PC has to restart after turning it on.".to_owned(),
                Some(Remedy::GpuScheduling),
            ),
            _ => {}
        }
    }
    if let Some(managed) = facts.page_file_managed {
        let mb = facts.page_file_mb.unwrap_or(0);
        let size = format!("{:.0} GB", mb as f64 / 1024.0);
        if managed {
            add(
                "Page file",
                State::Good,
                "Managed by Windows",
                format!("{size} now; Windows makes it larger when the game needs it."),
                None,
            );
        } else if (mb > 0 && pc.ram_gb * 1024 + mb >= COMMIT_MB) || pc.ram_gb >= NO_PAGE_FILE_GB {
            add(
                "Page file",
                State::Good,
                if mb == 0 { "Off" } else { &size },
                "Set by hand, and large enough with this much memory.".to_owned(),
                None,
            );
        } else {
            add(
                "Page file",
                State::Warn,
                if mb == 0 { "Off" } else { &size },
                "The game needs more than this PC's memory at times, and closes when the page file is full too. Let Windows manage its size; the PC has to restart after it.".to_owned(),
                Some(Remedy::PageFile),
            );
        }
    }
    if let Some(gb) = facts.free_gb {
        let (state, about) = if gb < FREE_GB {
            (
                State::Warn,
                "Little is left where Fervor is. Its shader cache takes several GB, and Windows' page file needs room too.",
            )
        } else {
            (State::Good, "Room for the shader cache.")
        };
        add(
            "Disk space",
            state,
            &format!("{gb} GB free"),
            about.to_owned(),
            None,
        );
    }
    if !facts.hard_disks.is_empty() {
        let drives: Vec<String> = facts.hard_disks.iter().map(|d| format!("{d}:")).collect();
        add(
            "Disk speed",
            State::Warn,
            &format!("{} is a hard disk", drives.join(" and ")),
            "The game loads its world while you move, and a hard disk is too slow for it: textures come late and it can freeze. Keep the game and Fervor on an SSD."
                .to_owned(),
            None,
        );
    }
    if facts.on_battery == Some(true) || facts.power_saver == Some(true) {
        let battery = facts.on_battery == Some(true);
        add(
            "Power",
            State::Warn,
            if battery { "On battery" } else { "Power saver" },
            if battery {
                "Plug the laptop in: on battery the graphics card runs much slower."
            } else {
                "Windows' power saver plan slows the processor down. Pick Balanced or Best performance in Windows Settings > System > Power."
            }
            .to_owned(),
            None,
        );
    }
    let remappers = running(&facts.programs, &REMAPPERS);
    if !remappers.is_empty() {
        add(
            "Controller programs",
            State::Warn,
            &remappers.join(", "),
            "Fervor reads Xbox and PlayStation controllers by itself. With this open the game can get each button twice: close it before you play."
                .to_owned(),
            None,
        );
    }
    let overlays = running(&facts.programs, &DRAWN_OVER);
    if !overlays.is_empty() {
        add(
            "Overlays",
            State::Note,
            &overlays.join(", "),
            "Open now, and it draws into games. Fine while the game runs well; close it first if the game crashes or flickers."
                .to_owned(),
            None,
        );
    }
    if let Some(driver) = &facts.driver {
        let old = facts.driver_days.is_some_and(|d| d > DRIVER_DAYS);
        out.push(Check {
            name: "NVIDIA driver",
            state: if old { State::Warn } else { State::Good },
            now: driver.clone(),
            about: match facts.driver_days {
                Some(days) if old => format!(
                    "{} months old. Newer drivers fix crashes and shader problems.",
                    days / 30
                ),
                Some(days) if days >= 60 => format!("{} months old.", days / 30),
                Some(_) => "Recent.".to_owned(),
                None => String::new(),
            },
            remedy: None,
            link: old.then_some(("Get the newest", "https://www.nvidia.com/drivers/")),
        });
    }
    out.sort_by_key(|c| match c.state {
        State::Warn => 0,
        State::Note => 1,
        State::Good => 2,
    });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The script's lines for the test laptop, with problems.
    const READ: &str = "page_file_managed\t0\r\n\
        page_file_mb\t2048\r\n\
        driver\t32.0.15.7270\r\n\
        driver_days\t400\r\n\
        on_battery\t1\r\n\
        power_plan\tPower Scheme GUID: 381b4222-f694-41f0-9685-ff5bb260df2e  (Balanced)\r\n\
        program\tDS4Windows\r\n\
        program\tRTSSHooksLoader64\r\n\
        program\texplorer\r\n\
        free_gb\t6\r\n\
        hard_disk\tD\r\n";

    fn laptop(more: &str) -> Pc {
        crate::pc::parse(&format!(
            "gpu\tNVIDIA GeForce RTX 5070 Laptop GPU\nvendor\tnvidia\nvram_mb\t8151\nram_gb\t16\n{more}"
        ))
    }

    fn find<'a>(checks: &'a [Check], name: &str) -> &'a Check {
        checks.iter().find(|c| c.name == name).expect(name)
    }

    #[test]
    fn every_problem_has_a_line_and_the_fixable_ones_a_remedy() {
        let facts = parse(READ);
        assert_eq!(facts.power_saver, Some(false));
        let all = checks(&laptop("heap\tdefault\ngpu_scheduling\t0\n"), &facts, false);
        let remedies: Vec<Remedy> = all.iter().filter_map(|c| c.remedy).collect();
        assert_eq!(
            remedies,
            [
                Remedy::HighPerformanceGpu,
                Remedy::ShaderHeap(1024),
                Remedy::GpuScheduling,
                Remedy::PageFile
            ]
        );
        for name in [
            "Disk space",
            "Disk speed",
            "Power",
            "Controller programs",
            "NVIDIA driver",
        ] {
            assert_eq!(find(&all, name).state, State::Warn, "{name}");
        }
        assert_eq!(find(&all, "NVIDIA driver").now, "572.70");
        assert_eq!(find(&all, "Overlays").now, "RivaTuner Statistics Server");
        assert_eq!(find(&all, "Overlays").state, State::Note);
        assert!(find(&all, "Disk speed").now.contains("D:"));
    }

    #[test]
    fn a_healthy_pc_has_nothing_to_fix() {
        let facts = parse(
            "page_file_managed\t1\npage_file_mb\t7168\ndriver\t32.0.16.2147\ndriver_days\t20\non_battery\t0\nfree_gb\t300\nprogram\texplorer\n",
        );
        let all = checks(&laptop("heap\t1024\ngpu_scheduling\t1\n"), &facts, true);
        assert!(all.iter().all(|c| c.state == State::Good), "{all:?}");
        assert!(
            all.iter().all(|c| c.remedy.is_none() && c.link.is_none()),
            "{all:?}"
        );
        assert_eq!(find(&all, "NVIDIA driver").now, "621.47");
    }

    #[test]
    fn a_page_file_set_by_hand_is_fine_when_memory_makes_up_for_it() {
        let state = |ram_gb: u64, page_file_mb: u64| {
            let facts = parse(&format!(
                "page_file_managed\t0\npage_file_mb\t{page_file_mb}\n"
            ));
            let pc = Pc {
                ram_gb,
                ..laptop("")
            };
            find(&checks(&pc, &facts, true), "Page file").state
        };
        assert_eq!(state(32, 6912), State::Good);
        assert_eq!(state(16, 6912), State::Warn);
        assert_eq!(state(16, 16_384), State::Good);
        assert_eq!(state(32, 0), State::Warn);
        assert_eq!(state(64, 0), State::Good);
    }

    #[test]
    fn what_could_not_be_read_has_no_line() {
        let all = checks(&laptop(""), &parse("noise\n"), true);
        assert_eq!(all.len(), 1, "{all:?}");
    }

    /// Windows itself runs the script and answers it.
    #[cfg(windows)]
    #[test]
    fn windows_answers_the_script() {
        let facts = read(&std::env::temp_dir(), None).expect("the script runs");
        assert!(facts.page_file_managed.is_some(), "{facts:?}");
        assert!(facts.free_gb.is_some(), "{facts:?}");
        assert!(facts.power_saver.is_some(), "{facts:?}");
        assert!(!facts.programs.is_empty(), "{facts:?}");
    }

    #[test]
    fn the_script_asks_about_each_drive_once() {
        assert_eq!(drive(Path::new("d:\\Games")), Some('D'));
        assert_eq!(drive(Path::new("\\\\server\\share")), None);
        let one = script(Path::new("C:\\Fervor"), Some(Path::new("c:\\Game")));
        assert_eq!(one.matches("Get-Partition").count(), 1);
        let two = script(Path::new("C:\\Fervor"), Some(Path::new("D:\\Game")));
        assert_eq!(two.matches("Get-Partition").count(), 2);
        // A double quote would end the argument PowerShell gets.
        assert!(!two.contains('"'));
    }
}
