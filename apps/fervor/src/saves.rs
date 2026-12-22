//! The player's game saves: what there is, backups of them, and bringing
//! saves in from another folder.
//!
//! The engine keeps them in `data\<title id>\saves\<user>\<configuration>\`,
//! a folder per save (`<name>~<hash>`) with one or more versions (`v<N>`),
//! each with a `manifest` (its names) and its blobs
//! (`crates/fervor-hle/src/modules/xgamesave.rs`). A folder without `~` is
//! the layout of older builds, which the engine converts at its next start.
//!
//! Backups are whole copies of that `saves` folder, in `save-backups\` in
//! the Fervor folder, one folder each, named by when and why it was made.
//!
//! Nothing here is changed in place. A restore or an import makes the new
//! `saves` folder complete beside the old one (`saves.next`), backs the old
//! one up, and only then swaps the two by renaming; a failure before the
//! swap leaves the saves as they were.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const SAVES: &str = "saves";
const BACKUPS: &str = "save-backups";
/// The folder saves have under when the game's manifest could not be read:
/// a start with an incomplete game folder leaves them there.
const NO_TITLE: &str = "00000000";
/// Backups the launcher makes by itself are kept up to this many; the ones
/// the player made are never removed.
const AUTOMATIC_KEPT: usize = 10;
/// The launcher makes one by itself at most this often.
const AUTOMATIC_EVERY: Duration = Duration::from_secs(20 * 3600);

/// One save: a container of the title's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Save {
    /// The title's name for it.
    pub name: String,
    /// The name the title shows for it (often empty).
    pub display: String,
    /// When its newest version was written.
    pub written: SystemTime,
    pub bytes: u64,
    /// `<user>\<configuration>`, under the `saves` folder.
    owner: PathBuf,
    /// Its folder.
    dir: PathBuf,
}

impl Save {
    /// The name to show for it.
    pub fn title(&self) -> &str {
        if self.display.trim().is_empty() {
            &self.name
        } else {
            &self.display
        }
    }

    /// Whether `other` is the same save, maybe of another moment.
    fn same(&self, other: &Save) -> bool {
        self.owner == other.owner && self.name == other.name
    }
}

/// Why a backup was made; its folder's name ends in the word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Why {
    ByHand,
    Daily,
    Update,
    Import,
    Restore,
}

impl Why {
    const ALL: [Why; 5] = [
        Why::ByHand,
        Why::Daily,
        Why::Update,
        Why::Import,
        Why::Restore,
    ];

    fn word(self) -> &'static str {
        match self {
            Why::ByHand => "by-hand",
            Why::Daily => "daily",
            Why::Update => "before-update",
            Why::Import => "before-import",
            Why::Restore => "before-restore",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Why::ByHand => "Made by you",
            Why::Daily => "Daily",
            Why::Update => "Before an update",
            Why::Import => "Before bringing in saves",
            Why::Restore => "Before restoring a backup",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub dir: PathBuf,
    pub made: SystemTime,
    pub why: Why,
    pub saves: usize,
    pub bytes: u64,
}

/// Another folder with saves of this game.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// The `saves` folder.
    pub dir: PathBuf,
    pub saves: Vec<Save>,
}

/// What bringing in a folder's saves would do to the saves here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// Not here yet.
    pub new: usize,
    /// Here already: the one coming in takes its place.
    pub replaced: usize,
    /// Of those, the ones where the save here is the newer one.
    pub newer_here: usize,
}

/// The game's `saves` folder, beside its `settings.ini`.
pub fn folder(settings_ini: Option<&Path>) -> Option<PathBuf> {
    settings_ini.map(|p| p.with_file_name(SAVES))
}

pub fn backups_folder(root: &Path) -> PathBuf {
    root.join(BACKUPS)
}

/// The strings of a version's manifest: each a length (u32, little-endian)
/// and that many bytes of UTF-8. The first two are the save's name and the
/// name shown for it.
fn manifest_names(bytes: &[u8]) -> Option<(String, String)> {
    let mut rest = bytes;
    let mut next = || {
        let (len, tail) = rest.split_first_chunk::<4>()?;
        let len = usize::try_from(u32::from_le_bytes(*len)).ok()?;
        let text = std::str::from_utf8(tail.get(..len)?).ok()?.to_owned();
        rest = &tail[len..];
        Some(text)
    };
    Some((next()?, next()?))
}

/// The number of a version's folder, `v<N>`.
fn version(name: &str) -> Option<u64> {
    name.strip_prefix('v')?.parse().ok()
}

/// The name behind a folder of the older layout: `%XX` is one byte.
fn decoded(folder: &str) -> Option<String> {
    let mut out = Vec::new();
    let mut bytes = folder.bytes();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let hex = [bytes.next()?, bytes.next()?];
            out.push(u8::from_str_radix(std::str::from_utf8(&hex).ok()?, 16).ok()?);
        } else {
            out.push(b);
        }
    }
    String::from_utf8(out).ok()
}

/// The newest write and the size of the files directly in `dir`.
fn files(dir: &Path) -> Option<(SystemTime, u64)> {
    let mut newest: Option<SystemTime> = None;
    let mut bytes = 0;
    for entry in fs::read_dir(dir).ok()?.flatten() {
        let Ok(meta) = entry.metadata() else { continue };
        if meta.is_file() {
            bytes += meta.len();
            newest = newest.max(meta.modified().ok());
        }
    }
    newest.map(|n| (n, bytes))
}

/// The save in `dir`, a folder under `<user>\<configuration>`.
fn save_in(dir: PathBuf, owner: &Path) -> Option<Save> {
    let folder = dir.file_name()?.to_str()?.to_owned();
    if folder.ends_with(".gone") {
        // Deleted by the title; the engine removes the folder.
        return None;
    }
    if !folder.contains('~') {
        let name = decoded(&folder)?;
        let (written, bytes) = files(&dir)?;
        let display = fs::read_to_string(dir.join(".display")).unwrap_or_default();
        return Some(Save {
            name,
            display,
            written,
            bytes,
            owner: owner.to_owned(),
            dir,
        });
    }
    // The highest version whose manifest reads is the save, as the engine
    // takes it.
    let mut versions: Vec<(u64, PathBuf)> = fs::read_dir(&dir)
        .ok()?
        .flatten()
        .filter_map(|e| Some((version(e.file_name().to_str()?)?, e.path())))
        .collect();
    versions.sort_unstable();
    versions.iter().rev().find_map(|(_, path)| {
        let (name, display) = manifest_names(&fs::read(path.join("manifest")).ok()?)?;
        let (written, bytes) = files(path)?;
        Some(Save {
            name,
            display,
            written,
            bytes,
            owner: owner.to_owned(),
            dir: dir.clone(),
        })
    })
}

fn folders_in(dir: &Path) -> impl Iterator<Item = PathBuf> {
    fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
}

/// The saves in a `saves` folder, newest first.
pub fn list(saves: &Path) -> Vec<Save> {
    let mut out = Vec::new();
    for user in folders_in(saves) {
        for configuration in folders_in(&user) {
            let Ok(owner) = configuration.strip_prefix(saves) else {
                continue;
            };
            out.extend(folders_in(&configuration).filter_map(|dir| save_in(dir, owner)));
        }
    }
    out.sort_by(|a, b| b.written.cmp(&a.written).then(a.name.cmp(&b.name)));
    out
}

/// Copies a folder and what is in it, its files' write times included (a
/// save's age is its files').
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else if kind.is_file() {
            fs::copy(entry.path(), &target)?;
            let written = entry.metadata()?.modified()?;
            fs::File::options()
                .write(true)
                .open(&target)?
                .set_modified(written)?;
        }
    }
    Ok(())
}

/// Every file under `dir` by its path from there, with its size.
fn contents(dir: &Path) -> io::Result<BTreeMap<PathBuf, u64>> {
    fn walk(dir: &Path, base: &Path, out: &mut BTreeMap<PathBuf, u64>) -> io::Result<()> {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            if kind.is_dir() {
                walk(&entry.path(), base, out)?;
            } else if kind.is_file() {
                let path = entry.path();
                let name = path.strip_prefix(base).unwrap_or(&path).to_owned();
                out.insert(name, entry.metadata()?.len());
            }
        }
        Ok(())
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out)?;
    Ok(out)
}

/// [`copy_tree`], then a check that every file arrived whole.
fn copy_checked(from: &Path, to: &Path) -> Result<(), String> {
    let copy = || -> io::Result<bool> {
        copy_tree(from, to)?;
        Ok(contents(from)? == contents(to)?)
    };
    match copy() {
        Ok(true) => Ok(()),
        Ok(false) => Err(format!(
            "the copy in {} does not match {}; is the game writing a save? Close it and try again",
            to.display(),
            from.display()
        )),
        Err(e) => Err(format!(
            "copying {} to {}: {e}",
            from.display(),
            to.display()
        )),
    }
}

fn seconds(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A backup folder's name: `<seconds since 1970>-<why>`.
fn backup_named(name: &str) -> Option<(SystemTime, Why)> {
    let (at, word) = name.split_once('-')?;
    let why = Why::ALL.into_iter().find(|w| w.word() == word)?;
    let at = Duration::from_secs(at.parse().ok()?);
    Some((UNIX_EPOCH.checked_add(at)?, why))
}

/// The backups, newest first.
pub fn backups(root: &Path) -> Vec<Backup> {
    let mut out: Vec<Backup> = folders_in(&backups_folder(root))
        .filter_map(|dir| {
            let (made, why) = backup_named(dir.file_name()?.to_str()?)?;
            let saves = list(&dir);
            Some(Backup {
                made,
                why,
                saves: saves.len(),
                bytes: saves.iter().map(|s| s.bytes).sum(),
                dir,
            })
        })
        .collect();
    out.sort_by_key(|b| std::cmp::Reverse(b.made));
    out
}

/// Copies the saves into a new backup. `None` when there are none.
pub fn back_up(root: &Path, saves: &Path, why: Why) -> Result<Option<Backup>, String> {
    let there = list(saves);
    if there.is_empty() {
        return Ok(None);
    }
    let folder = backups_folder(root);
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    // Two in one second get two names.
    let mut at = seconds(SystemTime::now());
    let dir = loop {
        let dir = folder.join(format!("{at}-{}", why.word()));
        if !dir.exists() {
            break dir;
        }
        at += 1;
    };
    // Made under a name [`backups`] does not know, so that a copy cut short
    // never shows as a backup.
    let part = folder.join("unfinished");
    remove_tree(&part)?;
    copy_checked(saves, &part)?;
    fs::rename(&part, &dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    if why != Why::ByHand {
        trim(root);
    }
    Ok(Some(Backup {
        dir,
        made: UNIX_EPOCH + Duration::from_secs(at),
        why,
        saves: there.len(),
        bytes: there.iter().map(|s| s.bytes).sum(),
    }))
}

/// Removes the oldest backups the launcher made by itself, past
/// [`AUTOMATIC_KEPT`].
fn trim(root: &Path) {
    for old in backups(root)
        .into_iter()
        .filter(|b| b.why != Why::ByHand)
        .skip(AUTOMATIC_KEPT)
    {
        // One that cannot be removed now is tried again after the next.
        let _ = fs::remove_dir_all(&old.dir);
    }
}

/// The backup before an update, if a save was written since the last one.
pub fn back_up_for_update(root: &Path, saves: &Path) -> Result<Option<Backup>, String> {
    let newest = list(saves).first().map(|s| s.written);
    let last = backups(root).first().map(|b| b.made);
    // `None`, no backup yet, is before every save.
    if newest > last {
        back_up(root, saves, Why::Update)
    } else {
        Ok(None)
    }
}

/// Whether a daily backup is due: a save was written since the last backup,
/// and that is not from today.
fn daily_due(newest_save: SystemTime, last_backup: Option<SystemTime>, now: SystemTime) -> bool {
    last_backup.is_none_or(|last| {
        newest_save > last
            && now
                .duration_since(last)
                .is_ok_and(|age| age >= AUTOMATIC_EVERY)
    })
}

/// Makes the day's backup if one is due.
pub fn back_up_daily(root: &Path, saves: &Path) -> Result<Option<Backup>, String> {
    let Some(newest) = list(saves).first().map(|s| s.written) else {
        return Ok(None);
    };
    let last = backups(root).first().map(|b| b.made);
    if daily_due(newest, last, SystemTime::now()) {
        back_up(root, saves, Why::Daily)
    } else {
        Ok(None)
    }
}

fn remove_tree(dir: &Path) -> Result<(), String> {
    match fs::remove_dir_all(dir) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(format!("{}: {e}", dir.display())),
        _ => Ok(()),
    }
}

/// Puts `next`, a complete `saves` folder beside `saves`, in its place. The
/// saves replaced have been backed up.
fn swap(saves: &Path, next: &Path) -> Result<(), String> {
    let old = saves.with_file_name("saves.old");
    remove_tree(&old)?;
    let had = saves.is_dir();
    if had {
        fs::rename(saves, &old)
            .map_err(|e| format!("{}: {e} (is the game still running?)", saves.display()))?;
    }
    if let Err(e) = fs::rename(next, saves) {
        if had {
            fs::rename(&old, saves).map_err(|back| {
                format!(
                    "{}: {e}; your saves are in {} ({back})",
                    saves.display(),
                    old.display()
                )
            })?;
        }
        return Err(format!("{}: {e}", saves.display()));
    }
    // A leftover here is only disk space, and the next swap removes it.
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Replaces the saves with a backup's; the saves as they are now are backed
/// up first.
pub fn restore(root: &Path, saves: &Path, backup: &Backup) -> Result<(), String> {
    let next = saves.with_file_name("saves.next");
    remove_tree(&next)?;
    copy_checked(&backup.dir, &next)?;
    back_up(root, saves, Why::Restore)?;
    swap(saves, &next)
}

/// What bringing in `from` would do to the saves in `saves`.
pub fn plan(saves: &Path, from: &[Save]) -> Plan {
    let here = list(saves);
    let mut plan = Plan::default();
    for save in from {
        match here.iter().find(|h| h.same(save)) {
            None => plan.new += 1,
            Some(h) => {
                plan.replaced += 1;
                plan.newer_here += usize::from(h.written > save.written);
            }
        }
    }
    plan
}

/// Brings in the saves of another folder: each takes the place of the save
/// of the same name here, and every other save here stays. The saves as they
/// are now are backed up first, and the other folder is only read.
pub fn import(root: &Path, saves: &Path, from: &Found) -> Result<Plan, String> {
    if from.saves.is_empty() {
        return Err(format!("no saves in {}", from.dir.display()));
    }
    let plan = plan(saves, &from.saves);
    let next = saves.with_file_name("saves.next");
    remove_tree(&next)?;
    if saves.is_dir() {
        copy_checked(saves, &next)?;
    }
    for save in &from.saves {
        // By name, not by folder: the older layout names its folder another
        // way, and with both there the engine would keep the one here.
        for here in list(&next).iter().filter(|h| h.same(save)) {
            remove_tree(&here.dir)?;
        }
        let folder = save.dir.file_name().ok_or("a save has no folder name")?;
        copy_checked(&save.dir, &next.join(&save.owner).join(folder))?;
    }
    back_up(root, saves, Why::Import)?;
    swap(saves, &next)?;
    Ok(plan)
}

/// The `saves` folder in a folder the player picked: that folder itself, or
/// one of the places a `saves` folder is under it.
pub fn find_in(picked: &Path, title: &str) -> Option<Found> {
    places(picked, title).into_iter().find_map(found)
}

fn found(dir: PathBuf) -> Option<Found> {
    let saves = list(&dir);
    (!saves.is_empty()).then_some(Found { dir, saves })
}

/// Where a program's folder has its `saves` for the title `title` (its id's
/// folder name).
fn places(folder: &Path, title: &str) -> Vec<PathBuf> {
    let mut out = vec![folder.to_owned(), folder.join(SAVES)];
    for data in [folder.to_owned(), folder.join("data")] {
        for id in [title, NO_TITLE] {
            out.push(data.join(id).join(SAVES));
        }
    }
    out
}

/// Other folders on this PC with saves of this game: under each program's
/// folder in the user's `AppData` and beside this Fervor folder. Newest
/// first; the saves in use are left out.
pub fn search(root: &Path, saves: &Path, above: &[PathBuf]) -> Vec<Found> {
    let Some(title) = saves
        .parent()
        .and_then(Path::file_name)
        .and_then(|n| n.to_str())
    else {
        return Vec::new();
    };
    let mut dirs: Vec<PathBuf> = vec![root.to_owned()];
    dirs.extend(root.parent().into_iter().flat_map(folders_in));
    dirs.extend(above.iter().flat_map(|a| folders_in(a)));
    let real = |p: &Path| fs::canonicalize(p).ok();
    let mut seen = vec![real(saves)];
    let mut out = Vec::new();
    for dir in dirs {
        // Not `places`' first two: any program may have a `saves` folder.
        for place in places(&dir, title).split_off(2) {
            let id = real(&place);
            if id.is_none() || seen.contains(&id) {
                continue;
            }
            seen.push(id);
            out.extend(found(place));
        }
    }
    out.sort_by(|a, b| b.saves[0].written.cmp(&a.saves[0].written));
    out
}

/// Where the user's programs keep their data, and where a program that was
/// only unpacked usually is.
pub fn usual_places() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).map(PathBuf::from);
    let mut places: Vec<PathBuf> = ["LOCALAPPDATA", "APPDATA"]
        .into_iter()
        .filter_map(var)
        .collect();
    if let Some(user) = var("USERPROFILE") {
        places.extend(["Downloads", "Desktop", "Documents"].map(|d| user.join(d)));
    }
    places
}

/// How long ago `t` was, in words.
pub fn ago(t: SystemTime, now: SystemTime) -> String {
    let secs = now.duration_since(t).map_or(0, |d| d.as_secs());
    let (n, unit) = match secs {
        0..60 => return "just now".to_owned(),
        60..3600 => (secs / 60, "minute"),
        3600..86_400 => (secs / 3600, "hour"),
        _ => (secs / 86_400, "day"),
    };
    format!("{n} {unit}{} ago", if n == 1 { "" } else { "s" })
}

/// A size in MB, or KB below one.
pub fn size(bytes: u64) -> String {
    if bytes < 1 << 20 {
        format!("{} KB", bytes.div_ceil(1024))
    } else {
        format!("{:.1} MB", bytes as f64 / (1 << 20) as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TITLE: &str = "0000BEEF";
    const OWNER: &str = "0009000000000001/config";

    /// A Fervor folder of this test's own.
    struct Dir(PathBuf);

    impl Dir {
        fn new(test: &str) -> Dir {
            let dir =
                std::env::temp_dir().join(format!("fervor-saves-{}-{test}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Dir(dir)
        }

        fn saves(&self) -> PathBuf {
            self.0.join("data").join(TITLE).join(SAVES)
        }
    }

    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn at(secs: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn write(path: &Path, bytes: &[u8], secs: u64) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, bytes).unwrap();
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(at(secs))
            .unwrap();
    }

    /// The manifest as the format states it, not through the code under
    /// test: a length and the bytes, per string.
    fn manifest(strings: &[&str]) -> Vec<u8> {
        let mut out = Vec::new();
        for s in strings {
            out.extend_from_slice(&u32::try_from(s.len()).unwrap().to_le_bytes());
            out.extend_from_slice(s.as_bytes());
        }
        out
    }

    /// A save as the engine lays it out, with `body` as its one blob.
    fn put(saves: &Path, name: &str, version: u64, body: &str, secs: u64) {
        let dir = saves
            .join(OWNER)
            .join(format!("{name}~0123456789abcdef"))
            .join(format!("v{version}"));
        write(&dir.join("manifest"), &manifest(&[name, "", "blob"]), secs);
        write(&dir.join("0"), body.as_bytes(), secs);
    }

    fn body(save: &Save) -> String {
        let mut versions: Vec<PathBuf> = folders_in(&save.dir).collect();
        versions.sort();
        fs::read_to_string(versions.last().unwrap().join("0")).unwrap()
    }

    fn bodies(saves: &Path) -> Vec<(String, String)> {
        let mut out: Vec<_> = list(saves)
            .iter()
            .map(|s| (s.name.clone(), body(s)))
            .collect();
        out.sort();
        out
    }

    #[test]
    fn a_save_is_its_highest_version_that_reads() {
        let dir = Dir::new("versions");
        let saves = dir.saves();
        put(&saves, "one", 2, "old", 100);
        put(&saves, "one", 10, "new", 200);
        let broken = saves
            .join(OWNER)
            .join("one~0123456789abcdef")
            .join("v11")
            .join("manifest");
        write(&broken, &[9, 0, 0, 0, b'x'], 300);
        put(&saves, "two", 1, "other", 250);
        fs::create_dir_all(saves.join(OWNER).join("three~0123456789abcdef.gone")).unwrap();

        let found = list(&saves);
        assert_eq!(
            found.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
            ["two", "one"],
            "newest first"
        );
        assert_eq!(found[1].written, at(200));
        assert_eq!(
            found[1].title(),
            "one",
            "no name to show: the title's own name"
        );
    }

    #[test]
    fn a_save_of_the_older_layout_is_listed_by_its_decoded_name() {
        let dir = Dir::new("older");
        let saves = dir.saves();
        let old = saves.join(OWNER).join("slot%2Fa");
        write(&old.join("blob"), b"1234", 100);
        write(&old.join(".display"), "Chapter 1".as_bytes(), 90);
        let found = list(&saves);
        assert_eq!(found.len(), 1);
        assert_eq!(
            (found[0].name.as_str(), found[0].title()),
            ("slot/a", "Chapter 1")
        );
        assert_eq!(found[0].written, at(100));
    }

    #[test]
    fn a_backup_restores_the_saves_as_they_were_and_keeps_the_ones_replaced() {
        let dir = Dir::new("restore");
        let saves = dir.saves();
        put(&saves, "one", 1, "first", 100);
        let backup = back_up(&dir.0, &saves, Why::ByHand).unwrap().unwrap();
        put(&saves, "one", 2, "second", 200);
        put(&saves, "two", 1, "later", 210);

        restore(&dir.0, &saves, &backup).unwrap();
        assert_eq!(bodies(&saves), [("one".to_owned(), "first".to_owned())]);
        assert_eq!(
            list(&saves)[0].written,
            at(100),
            "a copy keeps the save's age"
        );

        let kept = backups(&dir.0);
        assert_eq!(kept.len(), 2);
        let before = kept.iter().find(|b| b.why == Why::Restore).unwrap();
        assert_eq!(
            bodies(&before.dir),
            [
                ("one".to_owned(), "second".to_owned()),
                ("two".to_owned(), "later".to_owned())
            ]
        );
    }

    #[test]
    fn importing_replaces_saves_of_the_same_name_and_keeps_the_others() {
        let dir = Dir::new("import");
        let saves = dir.saves();
        put(&saves, "one", 7, "mine", 300);
        put(&saves, "mine-only", 1, "kept", 100);
        let other = Dir::new("import-other");
        put(&other.saves(), "one", 1, "theirs", 200);
        put(&other.saves(), "theirs-only", 1, "added", 200);

        let from = find_in(&other.0, TITLE).expect("saves under data");
        assert_eq!(from.dir, other.saves());
        let plan = import(&dir.0, &saves, &from).unwrap();
        assert_eq!(
            plan,
            Plan {
                new: 1,
                replaced: 1,
                newer_here: 1
            }
        );
        assert_eq!(
            bodies(&saves),
            [
                ("mine-only".to_owned(), "kept".to_owned()),
                ("one".to_owned(), "theirs".to_owned()),
                ("theirs-only".to_owned(), "added".to_owned())
            ]
        );
        assert_eq!(
            bodies(&other.saves()).len(),
            2,
            "the other folder is only read"
        );
        let before = &backups(&dir.0)[0];
        assert_eq!((before.why, before.saves), (Why::Import, 2));
    }

    #[test]
    fn an_older_layout_save_here_does_not_outlive_the_one_brought_in() {
        let dir = Dir::new("mixed");
        let saves = dir.saves();
        write(
            &saves.join(OWNER).join("one").join("blob"),
            b"old layout",
            100,
        );
        let other = Dir::new("mixed-other");
        put(&other.saves(), "one", 1, "theirs", 200);
        import(&dir.0, &saves, &find_in(&other.0, TITLE).unwrap()).unwrap();
        assert_eq!(bodies(&saves), [("one".to_owned(), "theirs".to_owned())]);
    }

    #[test]
    fn importing_into_a_fresh_install_needs_no_backup() {
        let dir = Dir::new("fresh");
        let other = Dir::new("fresh-other");
        put(&other.saves(), "one", 1, "theirs", 200);
        fs::create_dir_all(dir.0.join("data").join(TITLE)).unwrap();
        import(
            &dir.0,
            &dir.saves(),
            &find_in(&other.saves(), TITLE).unwrap(),
        )
        .unwrap();
        assert_eq!(bodies(&dir.saves()).len(), 1);
        assert!(backups(&dir.0).is_empty());
    }

    #[test]
    fn the_search_finds_other_programs_and_untitled_saves_but_not_the_ones_in_use() {
        let above = Dir::new("search");
        let root = above.0.join("Fervor");
        let saves = root.join("data").join(TITLE).join(SAVES);
        put(&saves, "one", 1, "in use", 300);
        put(
            &root.join("data").join(NO_TITLE).join(SAVES),
            "one",
            1,
            "untitled",
            100,
        );
        let theirs = above.0.join("Other").join(TITLE).join(SAVES);
        put(&theirs, "one", 1, "theirs", 200);
        // A program's own `saves` folder, of another game.
        put(
            &above.0.join("Third").join(SAVES),
            "one",
            1,
            "another game",
            400,
        );
        let found = search(&root, &saves, std::slice::from_ref(&above.0));
        assert_eq!(
            found.iter().map(|f| body(&f.saves[0])).collect::<Vec<_>>(),
            ["theirs", "untitled"]
        );
    }

    #[test]
    fn the_launchers_own_backups_are_trimmed_and_the_players_are_not() {
        let dir = Dir::new("trim");
        let saves = dir.saves();
        put(&saves, "one", 1, "body", 100);
        let folder = backups_folder(&dir.0);
        copy_tree(&saves, &folder.join("50-by-hand")).unwrap();
        for i in 0..12 {
            copy_tree(&saves, &folder.join(format!("{}-daily", 100 + i))).unwrap();
        }
        fs::create_dir_all(folder.join("notes")).unwrap();
        back_up(&dir.0, &saves, Why::Update).unwrap().unwrap();
        let left = backups(&dir.0);
        assert_eq!(
            left.iter().filter(|b| b.why != Why::ByHand).count(),
            AUTOMATIC_KEPT
        );
        assert_eq!(left.last().unwrap().why, Why::ByHand);
        assert_eq!(
            left[AUTOMATIC_KEPT - 1].made,
            at(103),
            "the oldest three went"
        );
        assert!(folder.join("notes").is_dir());
    }

    #[test]
    fn a_daily_backup_waits_for_a_new_save_and_for_the_day() {
        let day = 86_400;
        assert!(daily_due(at(100), None, at(200)));
        assert!(daily_due(at(day), Some(at(100)), at(day + 100)));
        assert!(
            !daily_due(at(50), Some(at(100)), at(day + 100)),
            "nothing new"
        );
        assert!(
            !daily_due(at(200), Some(at(100)), at(4000)),
            "backed up today"
        );
    }

    #[test]
    fn ages_and_sizes_read_as_words() {
        let now = at(1_000_000);
        for (back, words) in [
            (5, "just now"),
            (60, "1 minute ago"),
            (7200, "2 hours ago"),
            (3 * 86_400, "3 days ago"),
        ] {
            assert_eq!(ago(at(1_000_000 - back), now), words);
        }
        assert_eq!(ago(at(1_000_100), now), "just now", "a clock set back");
        assert_eq!(size(1), "1 KB");
        assert_eq!(size(3 << 19), "1.5 MB");
    }
}
