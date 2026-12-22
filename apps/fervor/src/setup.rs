//! One-time PC setup the README asks for, done from buttons:
//! the dedicated GPU for `fervor-engine.exe`, the NVIDIA shader heap, the optional
//! Defender exclusion for the pipeline cache, and a desktop shortcut.

use crate::health::Remedy;
use crate::launch::hidden;
use std::path::Path;
use std::process::Command;

const GPU_PREFERENCES: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";

/// Single quotes for a PowerShell string literal.
fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

pub fn powershell(script: &str) -> Result<String, String> {
    let out = hidden(Command::new("powershell.exe").args([
        "-NoProfile",
        "-ExecutionPolicy",
        "Bypass",
        "-Command",
        script,
    ]))
    .output()
    .map_err(|e| format!("could not start PowerShell: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr);
        Err(err
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("PowerShell failed")
            .trim()
            .to_owned())
    }
}

/// Runs a program as administrator (Windows asks the user), waits for it,
/// and gives its exit code. An error ends the script at once: a prompt the
/// user cancelled is not taken for a program that ended well.
fn elevated_code(program: &Path, args: &[&str]) -> Result<i32, String> {
    let list = args
        .iter()
        .map(|a| ps_quote(a))
        .collect::<Vec<_>>()
        .join(",");
    let script = format!(
        "$ErrorActionPreference = 'Stop'; $p = Start-Process -FilePath {} -ArgumentList {} -Verb RunAs -WindowStyle Hidden -Wait -PassThru; $p.ExitCode",
        ps_quote(&program.to_string_lossy()),
        if list.is_empty() {
            "@()".to_owned()
        } else {
            list
        }
    );
    let said = powershell(&script).map_err(|e| {
        if e.contains("canceled") || e.contains("cancelled") {
            "Cancelled at the administrator prompt.".to_owned()
        } else {
            e
        }
    })?;
    said.parse()
        .map_err(|_| format!("Windows did not say how it ended: {said}"))
}

/// Runs a program as administrator; an exit code other than 0 is an error.
fn elevated(program: &Path, args: &[&str]) -> Result<(), String> {
    match elevated_code(program, args)? {
        0 => Ok(()),
        code => Err(format!("it ended with code {code}")),
    }
}

/// Whether Windows is told to run the engine on the high-performance GPU.
pub fn gpu_preference_set(engine: &Path) -> bool {
    hidden(
        Command::new("reg.exe")
            .args(["query", GPU_PREFERENCES, "/v"])
            .arg(engine),
    )
    .output()
    .is_ok_and(|o| {
        o.status.success() && String::from_utf8_lossy(&o.stdout).contains("GpuPreference=2")
    })
}

/// Windows Settings > Display > Graphics > High performance, for the engine
/// (needed on laptops so the game runs on the NVIDIA card).
pub fn set_gpu_preference(engine: &Path) -> Result<(), String> {
    let out = hidden(
        Command::new("reg.exe")
            .args(["add", GPU_PREFERENCES, "/v"])
            .arg(engine)
            .args(["/t", "REG_SZ", "/d", "GpuPreference=2;", "/f"]),
    )
    .output()
    .map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// `<engine> nv-profile --mb <mb>` as administrator: the NVIDIA driver's
/// shader heap for the engine (1024 for 8 to 10 GB cards, 2048 above). The
/// driver profile is matched by file name, so it is set again after the
/// engine's name changes.
pub fn set_shader_heap(engine: &Path, mb: u32) -> Result<(), String> {
    elevated(engine, &["nv-profile", "--mb", &mb.to_string()])
}

/// The script that makes `remedies` for the whole PC. Each failed one leaves
/// its place in `remedies` as a bit of the exit code.
fn remedies_script(engine: &Path, remedies: &[Remedy]) -> String {
    let mut script = "$ErrorActionPreference = 'Stop'; $failed = 0; ".to_owned();
    for (i, remedy) in remedies.iter().enumerate() {
        let step = match remedy {
            Remedy::ShaderHeap(mb) => format!(
                "& {} nv-profile --mb {mb}; if ($LASTEXITCODE -ne 0) {{ throw 'nv-profile' }}",
                ps_quote(&engine.to_string_lossy())
            ),
            Remedy::GpuScheduling => "Set-ItemProperty -Path 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers' -Name HwSchMode -Value 2 -Type DWord".to_owned(),
            Remedy::PageFile => "Get-CimInstance Win32_ComputerSystem | Set-CimInstance -Property @{ AutomaticManagedPagefile = $true }".to_owned(),
            Remedy::HighPerformanceGpu => continue,
        };
        script.push_str(&format!(
            "try {{ {step} }} catch {{ $failed += {} }}; ",
            1 << i
        ));
    }
    script.push_str("exit $failed");
    script
}

/// Makes `remedies`; the ones for the whole PC with one administrator
/// prompt. Says what was done, and what still needs a restart.
pub fn make_remedies(engine: &Path, remedies: &[Remedy]) -> Result<String, String> {
    if remedies.contains(&Remedy::HighPerformanceGpu) {
        set_gpu_preference(engine)?;
    }
    let mut failed = 0;
    if remedies.iter().any(|r| r.for_all_users()) {
        let script = remedies_script(engine, remedies);
        failed = elevated_code(
            Path::new("powershell.exe"),
            &[
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                &script,
            ],
        )?;
    }
    said_of(remedies, failed)
}

/// What to say after the remedies' exit code.
fn said_of(remedies: &[Remedy], failed: i32) -> Result<String, String> {
    let names = |bad: bool| {
        let picked: Vec<&str> = remedies
            .iter()
            .enumerate()
            .filter(|(i, _)| (failed >> i & 1 == 1) == bad)
            .map(|(_, r)| r.name())
            .collect();
        picked.join(", ")
    };
    // Bits past the remedies are PowerShell's own failure.
    if failed < 0 || failed >> remedies.len() != 0 {
        return Err(format!("PowerShell ended with code {failed}"));
    }
    if failed != 0 {
        return Err(format!("could not set {}", names(true)));
    }
    let restart = remedies.iter().any(|r| r.restart());
    Ok(format!(
        "Set: {}.{}",
        names(false),
        if restart {
            " Restart the PC to finish."
        } else {
            ""
        }
    ))
}

/// Windows Defender exclusion for the compiled pipeline cache (about 75,000
/// small files written at the first start).
pub fn add_defender_exclusion(root: &Path) -> Result<(), String> {
    let folder = root.join("cache").join("pipelines");
    let script = format!(
        "Add-MpPreference -ExclusionPath {}",
        ps_quote(&folder.to_string_lossy())
    );
    let ps = Path::new("powershell.exe");
    elevated(ps, &["-NoProfile", "-Command", &script])
}

/// A "Fervor" shortcut on the desktop that opens this launcher.
pub fn desktop_shortcut(exe: &Path, root: &Path) -> Result<(), String> {
    let script = format!(
        "$s = (New-Object -ComObject WScript.Shell).CreateShortcut([IO.Path]::Combine([Environment]::GetFolderPath('Desktop'), 'Fervor.lnk')); \
         $s.TargetPath = {}; $s.WorkingDirectory = {}; $s.Description = 'Fervor launcher'; $s.Save()",
        ps_quote(&exe.to_string_lossy()),
        ps_quote(&root.to_string_lossy())
    );
    powershell(&script).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_are_doubled_inside_powershell_literals() {
        assert_eq!(
            ps_quote(r"C:\Player's Games\Fervor"),
            r"'C:\Player''s Games\Fervor'"
        );
    }
    #[test]
    fn the_remedies_script_sets_a_bit_for_each_failure() {
        let all = [
            Remedy::HighPerformanceGpu,
            Remedy::ShaderHeap(1024),
            Remedy::PageFile,
        ];
        let script = remedies_script(Path::new(r"C:\A 'b'\bin\fervor-engine.exe"), &all);
        assert!(script.contains(r"& 'C:\A ''b''\bin\fervor-engine.exe' nv-profile --mb 1024"));
        assert!(script.contains("$failed += 2"));
        assert!(script.contains("$failed += 4"));
        assert!(!script.contains("$failed += 1 "));
        // The list given to Start-Process is joined by spaces, unquoted.
        assert!(!script.contains('"'));
        let ok = said_of(&all, 0).unwrap();
        assert!(ok.contains("shader heap") && ok.contains("Restart"), "{ok}");
        assert_eq!(said_of(&all, 4).unwrap_err(), "could not set the page file");
        assert!(said_of(&all, 64).is_err());
        assert!(said_of(&all, -1).is_err());
        assert!(!said_of(&all[..2], 0).unwrap().contains("Restart"));
    }
    /// PowerShell reads the script as one without mistakes; nothing runs.
    #[cfg(windows)]
    #[test]
    fn powershell_can_read_the_remedies_script() {
        let all = [
            Remedy::ShaderHeap(1024),
            Remedy::GpuScheduling,
            Remedy::PageFile,
        ];
        let script = remedies_script(Path::new(r"C:\A 'b'\fervor-engine.exe"), &all);
        let read = format!(
            "$ErrorActionPreference = 'Stop'; [void][scriptblock]::Create({}); 'read'",
            ps_quote(&script)
        );
        assert_eq!(powershell(&read).as_deref(), Ok("read"));
    }
}
