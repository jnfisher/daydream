//! Finding the games on this machine: folders of MajorMUD's `WCC*` files and silvermere
//! databases.
//!
//! Daydream is assumed to run on the machine that hosts the game, so it looks where games
//! are installed: each drive's top folders on Windows (`C:\WGSERV`, `C:\MBBSEmu`,
//! `C:\Silvermere`), the user's home folder, the folder Daydream was started in, `/opt` and
//! `/srv`, and any folder given with `--search`. It goes a few levels down from each, never
//! into hidden or system folders (nor the `daydream-backup-*` folders publishing leaves beside a
//! game's files), and stops after [`MAX_DIRS`] folders, so a search takes a moment and never
//! wanders the whole disk.
//!
//! On macOS the home folder's Desktop, Documents, Downloads, Pictures, Movies and Music are
//! looked in only when given with `--search`: reading them makes macOS ask the person, once
//! for each, whether Daydream may ([`MACOS_GUARDED`]).
//!
//! A folder is a game when it holds MajorMUD's item file and one of its other world files:
//!
//! - **`WCC*.db`** (MBBSEmu's own store, or wbtrv32's beside a Worldgroup): [`Source::Db`].
//!   It is *live* when a game runs on it (Btrieve files or MBBSEmu beside it), and then
//!   edited in a working copy; a realm folder Daydream made (`daydream convert`) is not, and
//!   is edited where it is.
//! - **`WCC*.DAT` or `WCC*.VIR`** (Worldgroup, The Major BBS, MBBSEmu before it converts
//!   them): [`Source::Wcc`], edited in a working copy and written back with `write-dat`.
//!
//! silvermere is found by its settings file (`silvermere.toml`: `[database] url`, else
//! `<data_dir>/silvermere.db`), its database file (`silvermere.db`), its service's
//! environment file (`/etc/silvermere/env`) and `SILVERMERE_DATABASE_URL`. A database under
//! another name (a fork's `quicksilver.db`) is found by what is in it: any SQLite file whose
//! tables are silvermere's ([`is_silvermere_db`]).
//!
//! silvermere's backups are not games: `silvermere backup` (and its schedule) writes
//! `silvermere-YYYYMMDD-HHMMSS.db` into its backups folder, often, and every one has
//! silvermere's tables, so files named that way (under any name before the time, for a
//! fork's) are passed over ([`is_backup_name`]).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use daydream_store::realm::stem_of_db;
use daydream_wcc::tables::{Table, table_for_stem};
use serde::Serialize;

use super::Source;

/// The most folders one search looks in.
pub const MAX_DIRS: usize = 20_000;

/// Folder names never searched (compared without case): the system's own, package caches,
/// build output.
const SKIP: &[&str] = &[
    "windows",
    "$recycle.bin",
    "system volume information",
    "program files",
    "program files (x86)",
    "programdata",
    "appdata",
    "library",
    "applications",
    "node_modules",
    "target",
    "proc",
    "sys",
    "dev",
    "snap",
];

/// The most SQLite files of other names one folder has looked into for silvermere's tables.
const MAX_SQLITE_PER_DIR: usize = 16;

/// Tables every silvermere database has (its first migration's), which together no other
/// SQLite file is likely to: a world's, and the game's own state.
const SILVERMERE_TABLES: &[&str] = &[
    "rooms",
    "room_exits",
    "items",
    "monsters",
    "spells",
    "active_monsters",
    "characters",
];

/// The home folder's folders macOS asks the person about before a program reads them.
pub const MACOS_GUARDED: &[&str] = &[
    "Desktop",
    "Documents",
    "Downloads",
    "Pictures",
    "Movies",
    "Music",
];

/// A game found on this machine.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Found {
    pub source: Source,
    /// What it looks like: `Worldgroup`, `MBBSEmu`, `silvermere`, ...
    pub label: String,
    /// How it was found: the folder searched, or the setting that names it.
    pub found_by: String,
    /// The game runs on these very files, so editing them edits the game ([`Source::Db`]).
    pub live: bool,
}

/// Where to look, and how deep.
#[derive(Debug, Clone, Default)]
pub struct Roots {
    pub dirs: Vec<(PathBuf, usize)>,
    /// Folders not to look in (Daydream's own working copies).
    pub skip: Vec<PathBuf>,
    /// Folders looked in only when they are a root themselves (macOS's guarded folders).
    pub guarded: Vec<PathBuf>,
}

impl Roots {
    /// The usual places games are installed on this machine, and `extra` (searched deeper).
    pub fn usual(extra: &[PathBuf], with_defaults: bool) -> Self {
        let mut dirs: Vec<(PathBuf, usize)> = extra.iter().map(|d| (d.clone(), 4)).collect();
        if with_defaults {
            if let Ok(cwd) = std::env::current_dir() {
                dirs.push((cwd, 2));
            }
            if let Some(home) = home() {
                dirs.push((home, 3));
            }
            if cfg!(windows) {
                for letter in b'C'..=b'Z' {
                    let root = PathBuf::from(format!("{}:\\", letter as char));
                    if root.is_dir() {
                        dirs.push((root, 2));
                    }
                }
            } else {
                for d in ["/opt", "/srv", "/data"] {
                    dirs.push((PathBuf::from(d), 3));
                }
            }
        }
        // the home folder's real path, as the walk sees it (the guarded folders are not read)
        let guarded = match home().and_then(|h| canonical(&h)) {
            Some(home) if cfg!(target_os = "macos") => {
                MACOS_GUARDED.iter().map(|d| home.join(d)).collect()
            }
            _ => Vec::new(),
        };
        Self {
            dirs,
            skip: Vec::new(),
            guarded,
        }
    }
}

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
}

/// Every game under `roots`, and the silvermere databases the environment names.
pub fn discover(roots: &Roots) -> Vec<Found> {
    let mut out = Vec::new();
    let skip: Vec<PathBuf> = roots.skip.iter().filter_map(|d| canonical(d)).collect();
    // no canonical path for a guarded folder: that would read it
    let avoid = Avoid {
        skip,
        guarded: roots.guarded.clone(),
    };
    let mut seen = BTreeSet::new();
    let mut budget = MAX_DIRS;
    for (root, depth) in &roots.dirs {
        let Some(root) = canonical(root) else {
            continue;
        };
        walk(
            &root,
            *depth,
            &avoid,
            &mut seen,
            &mut budget,
            &mut out,
            &root,
        );
    }
    if let Ok(url) = std::env::var("SILVERMERE_DATABASE_URL")
        && !url.trim().is_empty()
    {
        push_silvermere(&mut out, url.trim(), "SILVERMERE_DATABASE_URL".into());
    }
    let env = Path::new("/etc/silvermere/env");
    if let Some(url) = std::fs::read_to_string(env)
        .ok()
        .and_then(|t| env_value(&t, "SILVERMERE_DATABASE_URL"))
    {
        push_silvermere(&mut out, &url, env.display().to_string());
    }
    // a database found by its settings file and again as a file: the first finding
    let mut seen = BTreeSet::new();
    out.retain(|f| seen.insert(f.source.clone()));
    out
}

/// The folder's real path, when it exists.
pub fn canonical(p: &Path) -> Option<PathBuf> {
    let c = std::fs::canonicalize(p).ok()?;
    Some(strip_verbatim(c))
}

/// `\\?\C:\x` as `C:\x`: what Windows' canonical paths look like to a person.
fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p,
    }
}

/// The folders a walk does not go into.
struct Avoid {
    skip: Vec<PathBuf>,
    guarded: Vec<PathBuf>,
}

fn walk(
    dir: &Path,
    depth: usize,
    avoid: &Avoid,
    seen: &mut BTreeSet<PathBuf>,
    budget: &mut usize,
    out: &mut Vec<Found>,
    root: &Path,
) {
    if *budget == 0
        || avoid.skip.iter().any(|s| dir.starts_with(s))
        || !seen.insert(dir.to_path_buf())
    {
        return;
    }
    *budget -= 1;
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut names = Vec::new();
    let mut subdirs = Vec::new();
    for e in entries.flatten() {
        let Ok(ft) = e.file_type() else { continue };
        let name = e.file_name().to_string_lossy().into_owned();
        if ft.is_dir() {
            // no symlinks: they can loop, and lead off the roots
            let lower = name.to_ascii_lowercase();
            let path = e.path();
            // nor the copies publishing keeps beside a game's files
            if !name.starts_with('.')
                && !SKIP.contains(&lower.as_str())
                && !lower.starts_with("daydream-backup-")
                && !avoid.guarded.contains(&path)
            {
                subdirs.push(path);
            }
        } else if ft.is_file() {
            names.push(name);
        }
    }
    let found_by = root.display().to_string();
    out.extend(classify(dir, &names, &found_by));
    if depth == 0 {
        return;
    }
    subdirs.sort();
    for d in subdirs {
        walk(&d, depth - 1, avoid, seen, budget, out, root);
    }
}

/// The MajorMUD file a name is (`WCCITEMS.DAT` -> its table and extension), when it is one.
fn wcc_file(name: &str) -> Option<(Table, String)> {
    let upper = name.to_ascii_uppercase();
    if upper.ends_with(".DB") {
        let stem = stem_of_db(name)?;
        return table_for_stem(&stem).map(|t| (t, "DB".into()));
    }
    let (stem, ext) = upper.rsplit_once('.')?;
    if ext != "DAT" && ext != "VIR" {
        return None;
    }
    table_for_stem(stem).map(|t| (t, ext.to_string()))
}

/// What the files of one folder make it, if anything.
pub fn classify(dir: &Path, names: &[String], found_by: &str) -> Vec<Found> {
    let mut out = Vec::new();
    let has = |n: &str| names.iter().any(|x| x.eq_ignore_ascii_case(n));
    let (mut db, mut btrieve): (Vec<Table>, Vec<Table>) = (Vec::new(), Vec::new());
    for n in names {
        if let Some((t, ext)) = wcc_file(n) {
            let set = if ext == "DB" { &mut db } else { &mut btrieve };
            if !set.contains(&t) {
                set.push(t);
            }
        }
    }
    // the item file and another of the world's: one stray file is not a game
    let world = |s: &Vec<Table>| s.contains(&Table::Items) && s.len() >= 2;
    // MBBSEmu's own files: beside the world, or (as MBBSEmu is set up, each module in a
    // folder of its own under the emulator's) in the folder above it
    let emu_file = |n: &str| {
        let l = n.to_ascii_lowercase();
        l.starts_with("mbbsemu") || l == "appsettings.json"
    };
    let worldgroup = has("WGSERVER.EXE");
    // above, only MBBSEmu's files count, not a folder of that name beside the game
    // (`C:\MBBSEmu` beside `C:\WGSERV`), and not for a folder that is a Worldgroup's own
    let mbbsemu = names.iter().any(|n| emu_file(n))
        || (!worldgroup
            && dir.parent().is_some_and(|up| {
                std::fs::read_dir(up).is_ok_and(|entries| {
                    entries.flatten().any(|e| {
                        e.file_type().is_ok_and(|t| t.is_file())
                            && emu_file(&e.file_name().to_string_lossy())
                    })
                })
            }));
    let worldgroup3 = names
        .iter()
        .any(|n| n.to_ascii_uppercase().starts_with("WCCITEM2."));
    let engine = if mbbsemu {
        "MBBSEmu"
    } else if worldgroup || worldgroup3 {
        "Worldgroup"
    } else {
        "MajorMUD"
    };
    let name = dir
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| dir.display().to_string());
    if world(&db) {
        let made_by_daydream = dir.join(".daydream").join("source.json").is_file();
        let live = !made_by_daydream && (!btrieve.is_empty() || mbbsemu);
        let label = if live {
            format!("{name} ({engine}, .db files)")
        } else {
            format!("{name} (realm folder)")
        };
        out.push(Found {
            source: Source::Db {
                dir: dir.to_path_buf(),
            },
            label,
            found_by: found_by.to_string(),
            live,
        });
    } else if world(&btrieve) {
        out.push(Found {
            source: Source::Wcc {
                dir: dir.to_path_buf(),
            },
            label: format!("{name} ({engine})"),
            found_by: found_by.to_string(),
            live: false,
        });
    }
    if let Some(toml) = names
        .iter()
        .find(|n| n.eq_ignore_ascii_case("silvermere.toml"))
    {
        let path = dir.join(toml);
        if let Some(url) = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| silvermere_url(&t, dir))
        {
            out.push(silvermere(&url, path.display().to_string()));
        }
    }
    if let Some(file) = names
        .iter()
        .find(|n| n.eq_ignore_ascii_case("silvermere.db"))
    {
        let url = daydream_silvermere::database_url(&dir.join(file).display().to_string());
        out.push(silvermere(&url, found_by.to_string()));
    }
    // silvermere's database under another name (a fork's): known by its tables
    let mut sorted: Vec<&String> = names.iter().filter(|n| sqlite_candidate(n)).collect();
    sorted.sort();
    for file in sorted.into_iter().take(MAX_SQLITE_PER_DIR) {
        let path = dir.join(file);
        if is_silvermere_db(&path) {
            let url = daydream_silvermere::database_url(&path.display().to_string());
            out.push(silvermere(&url, found_by.to_string()));
        }
    }
    out
}

/// A file that could be silvermere's SQLite database under a name of its own: `.db`,
/// `.sqlite`, `.sqlite3` or `.db3`, and not `silvermere.db` (found by name), a MajorMUD
/// file (`WCC*.db`, wbtrv32's) nor a backup ([`is_backup_name`]).
fn sqlite_candidate(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    let Some((stem, ext)) = lower.rsplit_once('.') else {
        return false;
    };
    !stem.is_empty()
        && matches!(ext, "db" | "sqlite" | "sqlite3" | "db3")
        && lower != "silvermere.db"
        && wcc_file(name).is_none()
        && !is_backup_name(stem)
}

/// Whether a file's name, without its extension, is a backup's: `<name>-YYYYMMDD-HHMMSS`,
/// as `silvermere backup` names them (`silvermere-20261207-031500.db`), or a fork does
/// under its own name.
fn is_backup_name(stem: &str) -> bool {
    let Some(time) = stem
        .len()
        .checked_sub(16)
        .and_then(|i| stem.split_at_checked(i))
        .and_then(|(_, rest)| rest.strip_prefix('-'))
    else {
        return false;
    };
    let b = time.as_bytes();
    b.len() == 15
        && b[8] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 8 || c.is_ascii_digit())
}

/// Whether `path` is a SQLite file with silvermere's tables ([`SILVERMERE_TABLES`]): only
/// its header is read of any other file, and the database is opened read-only, so a running
/// silvermere is not disturbed. A database whose `-shm` can't be read is read as it is on disk.
pub fn is_silvermere_db(path: &Path) -> bool {
    use std::io::Read;
    let mut head = [0u8; 16];
    let is_sqlite = std::fs::File::open(path)
        .and_then(|mut f| f.read_exact(&mut head))
        .is_ok()
        && &head == b"SQLite format 3\0";
    if !is_sqlite {
        return false;
    }
    let tables = |immutable: bool| -> Option<BTreeSet<String>> {
        use rusqlite::{Connection, OpenFlags};
        let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_NO_MUTEX
            | OpenFlags::SQLITE_OPEN_URI;
        let conn = if immutable {
            let mut url = String::from("file:");
            for c in path.to_string_lossy().chars() {
                match c {
                    '?' | '#' | '%' => url.push_str(&format!("%{:02X}", c as u8)),
                    '\\' => url.push('/'),
                    _ => url.push(c),
                }
            }
            url.push_str("?immutable=1");
            Connection::open_with_flags(url, flags).ok()?
        } else {
            Connection::open_with_flags(path, flags).ok()?
        };
        conn.busy_timeout(std::time::Duration::from_millis(200))
            .ok()?;
        let mut st = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table'")
            .ok()?;
        let names = st
            .query_map([], |r| r.get::<_, String>(0))
            .ok()?
            .flatten()
            .collect();
        Some(names)
    };
    tables(false)
        .or_else(|| tables(true))
        .is_some_and(|t| SILVERMERE_TABLES.iter().all(|n| t.contains(*n)))
}

fn silvermere(url: &str, found_by: String) -> Found {
    let url = daydream_silvermere::database_url(url);
    // a hosted database by its host (`silvermere on ep-x.neon.tech`)
    let host = url
        .strip_prefix("postgres://")
        .or_else(|| url.strip_prefix("postgresql://"))
        .map(|rest| {
            let rest = rest.split('/').next().unwrap_or(rest);
            let host = rest.rsplit('@').next().unwrap_or(rest);
            host.split(':').next().unwrap_or(host).to_string()
        });
    // a database of another name (a fork's `quicksilver.db`) by that name
    let stem = daydream_silvermere::sqlite_path(&url)
        .and_then(|p| Path::new(p).file_stem())
        .map(|s| s.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("silvermere"));
    Found {
        label: match (host, stem) {
            (Some(h), _) if !h.is_empty() => format!("silvermere on {h}"),
            (_, Some(s)) => format!("{s} (silvermere)"),
            _ => "silvermere".into(),
        },
        source: Source::Silvermere { url },
        found_by,
        live: false,
    }
}

fn push_silvermere(out: &mut Vec<Found>, url: &str, found_by: String) {
    out.push(silvermere(url, found_by));
}

/// The database a `silvermere.toml` in `dir` names: `[database] url`, else `silvermere.db`
/// in its data folder (`data_dir`, else `./data`, else the file's own folder), when that
/// file exists.
pub fn silvermere_url(toml: &str, dir: &Path) -> Option<String> {
    let mut section = String::new();
    let (mut url, mut data_dir) = (None, None);
    for line in toml.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            section = line
                .trim_matches(|c| c == '[' || c == ']')
                .trim()
                .to_string();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim(), toml_string(v));
        match (section.as_str(), k) {
            ("database", "url") => url = v,
            ("", "data_dir") => data_dir = v,
            _ => {}
        }
    }
    if let Some(u) = url.filter(|u| !u.is_empty()) {
        // a relative SQLite path is relative to where silvermere runs: the file's folder
        if let Some(rest) = u
            .strip_prefix("sqlite://")
            .or_else(|| u.strip_prefix("sqlite:"))
            && !rest.is_empty()
            && Path::new(rest.split('?').next().unwrap_or(rest)).is_relative()
            && !rest.contains(":memory:")
        {
            return Some(format!("sqlite:{}", dir.join(rest).display()));
        }
        return Some(u);
    }
    let candidates = match data_dir {
        Some(d) => vec![dir.join(d)],
        None => vec![dir.join("data"), dir.to_path_buf()],
    };
    candidates
        .into_iter()
        .map(|d| d.join("silvermere.db"))
        .find(|f| f.is_file())
        .map(|f| format!("sqlite:{}", f.display()))
}

/// The string `key` of `[section]` (`""`: the top level) in a settings file, read as
/// [`silvermere_url`] reads one: no TOML library, just the lines.
pub fn toml_get(toml: &str, section: &str, key: &str) -> Option<String> {
    let mut current = String::new();
    for line in toml.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            current = line
                .trim_matches(|c| c == '[' || c == ']')
                .trim()
                .to_string();
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            continue;
        };
        if current == section && k.trim() == key {
            return toml_string(v);
        }
    }
    None
}

/// A TOML value as a string: a quoted string's contents (comment after it dropped).
fn toml_string(v: &str) -> Option<String> {
    let v = v.trim();
    let quote = v.chars().next().filter(|c| *c == '"' || *c == '\'')?;
    let rest = &v[1..];
    let end = rest.find(quote)?;
    Some(rest[..end].to_string())
}

/// `KEY=value` (or `KEY='value'`) from an environment file.
pub fn env_value(text: &str, key: &str) -> Option<String> {
    text.lines().find_map(|l| {
        let l = l.trim().strip_prefix("export ").unwrap_or(l.trim());
        let (k, v) = l.split_once('=')?;
        if k.trim() != key {
            return None;
        }
        let v = v.trim().trim_matches(|c| c == '"' || c == '\'').to_string();
        (!v.is_empty()).then_some(v)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(n: &[&str]) -> Vec<String> {
        n.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn btrieve_folders_are_wcc_games() {
        let f = classify(
            Path::new("/bbs/WGSERV"),
            &names(&["WGSERVER.EXE", "WCCITEM2.DAT", "WCCKNMS2.DAT", "BBSUSR.DAT"]),
            "/bbs",
        );
        assert_eq!(f.len(), 1);
        assert!(matches!(f[0].source, Source::Wcc { .. }));
        assert_eq!(f[0].label, "WGSERV (Worldgroup)");
        assert!(!f[0].live);
    }

    #[test]
    fn one_stray_file_is_not_a_game() {
        assert!(classify(Path::new("/x"), &names(&["WCCITEMS.DAT"]), "/").is_empty());
        assert!(
            classify(
                Path::new("/x"),
                &names(&["WCCKNMSR.DAT", "WCCSPELS.DAT"]),
                "/"
            )
            .is_empty()
        );
    }

    /// MBBSEmu as it is set up: its settings in its own folder, MajorMUD's files in the
    /// module's folder under it.
    #[test]
    fn a_module_folder_under_mbbsemu_is_mbbsemus() {
        let tmp = tempfile::tempdir().unwrap();
        let module = tmp.path().join("WCCMMUD");
        std::fs::create_dir_all(&module).unwrap();
        std::fs::write(tmp.path().join("appsettings.json"), "{}").unwrap();
        let f = classify(
            &module,
            &names(&["WCCITEMS.DAT", "WCCITEMS.db", "WCCKNMSR.db"]),
            "/",
        );
        assert_eq!(f[0].label, "WCCMMUD (MBBSEmu, .db files)");
        assert!(f[0].live);
    }

    /// A folder named MBBSEmu beside a game (`C:\MBBSEmu` beside `C:\WGSERV`) does not make
    /// the game MBBSEmu's.
    #[test]
    fn an_mbbsemu_folder_beside_a_game_is_not_its_emulator() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join("MBBSEmu")).unwrap();
        let wg = tmp.path().join("WGSERV");
        std::fs::create_dir_all(&wg).unwrap();
        let f = classify(
            &wg,
            &names(&["WGSERVER.EXE", "WCCITEMS.DAT", "WCCKNMSR.DAT"]),
            "/",
        );
        assert_eq!(f[0].label, "WGSERV (Worldgroup)");
        let bbs = tmp.path().join("BBS");
        std::fs::create_dir_all(&bbs).unwrap();
        let f = classify(&bbs, &names(&["WCCITEMS.DAT", "WCCKNMSR.DAT"]), "/");
        assert_eq!(f[0].label, "BBS (MajorMUD)");
    }

    #[test]
    fn db_files_beside_btrieve_files_are_live() {
        let f = classify(
            Path::new("/emu"),
            &names(&["WCCITEMS.DAT", "WCCITEMS.DB", "WCCKNMSR.DB", "MBBSEmu.exe"]),
            "/",
        );
        assert_eq!(f.len(), 1);
        assert!(matches!(f[0].source, Source::Db { .. }));
        assert!(f[0].live);
        assert_eq!(f[0].label, "emu (MBBSEmu, .db files)");
        let realm = classify(
            Path::new("/realm"),
            &names(&["WCCITEMS.db", "WCCKNMSR.db"]),
            "/",
        );
        assert!(!realm[0].live);
        assert_eq!(realm[0].label, "realm (realm folder)");
    }

    #[test]
    fn silvermere_settings_name_the_database() {
        let dir = Path::new("/srv/sm");
        assert_eq!(
            silvermere_url("[database]\nurl = \"postgres://u:p@h/db\"  # neon\n", dir).as_deref(),
            Some("postgres://u:p@h/db")
        );
        assert_eq!(
            silvermere_url("[database]\nurl = \"sqlite://data/world.db\"\n", dir).as_deref(),
            Some("sqlite:/srv/sm/data/world.db")
        );
        // the default: data/silvermere.db, only when it is there
        assert_eq!(silvermere_url("[database]\nurl = \"\"\n", dir), None);
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir(tmp.path().join("data")).unwrap();
        std::fs::write(tmp.path().join("data/silvermere.db"), b"").unwrap();
        let url = silvermere_url("[server]\nurl = \"no\"\n", tmp.path()).unwrap();
        assert!(url.ends_with("silvermere.db"), "{url}");
    }

    #[test]
    fn hosted_databases_are_named_by_host() {
        let f = silvermere(
            "postgres://u:secret@ep-x.neon.tech:5432/db?sslmode=require",
            "env".into(),
        );
        assert_eq!(f.label, "silvermere on ep-x.neon.tech");
        assert_eq!(
            f.source.shown(),
            "postgres://u:****@ep-x.neon.tech:5432/db?sslmode=require"
        );
        assert_eq!(
            silvermere("/srv/sm/data/silvermere.db", "x".into()).label,
            "silvermere"
        );
    }

    #[test]
    fn environment_files() {
        let t = "# x\nSILVERMERE_DATABASE_URL='postgres://a@b/c?sslmode=require'\n";
        assert_eq!(
            env_value(t, "SILVERMERE_DATABASE_URL").as_deref(),
            Some("postgres://a@b/c?sslmode=require")
        );
        assert_eq!(env_value("OTHER=1", "SILVERMERE_DATABASE_URL"), None);
    }

    #[test]
    fn searching_finds_games_below_a_root() {
        let tmp = tempfile::tempdir().unwrap();
        let game = tmp.path().join("bbs").join("WGSERV");
        std::fs::create_dir_all(&game).unwrap();
        for f in ["WCCITEMS.DAT", "WCCKNMSR.DAT", "WCCMP001.DAT"] {
            std::fs::write(game.join(f), b"").unwrap();
        }
        let hidden = tmp.path().join(".hidden").join("game");
        let backup = game.join("daydream-backup-20261126-120000");
        for dir in [&hidden, &backup] {
            std::fs::create_dir_all(dir).unwrap();
            for f in ["WCCITEMS.DAT", "WCCKNMSR.DAT"] {
                std::fs::write(dir.join(f), b"").unwrap();
            }
        }
        let roots = Roots {
            dirs: vec![(tmp.path().to_path_buf(), 3)],
            skip: Vec::new(),
            guarded: Vec::new(),
        };
        let found: Vec<_> = discover(&roots)
            .into_iter()
            .filter(|f| !matches!(f.source, Source::Silvermere { .. }))
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            found[0].source,
            Source::Wcc {
                dir: canonical(&game).unwrap()
            }
        );
        // too shallow to reach it
        let roots = Roots {
            dirs: vec![(tmp.path().to_path_buf(), 1)],
            skip: Vec::new(),
            guarded: Vec::new(),
        };
        assert!(
            discover(&roots)
                .iter()
                .all(|f| matches!(f.source, Source::Silvermere { .. }))
        );
    }

    /// A database with silvermere's real schema (its first migration), in WAL as silvermere
    /// keeps it.
    fn silvermere_schema(path: &Path) -> rusqlite::Connection {
        let conn = rusqlite::Connection::open(path).unwrap();
        conn.pragma_update(None, "journal_mode", "wal").unwrap();
        conn.execute_batch(include_str!(
            "../../../daydream-silvermere/migrations/sqlite/0001_schema.sql"
        ))
        .unwrap();
        conn
    }

    #[test]
    fn silvermere_under_another_name_is_found_by_its_tables() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("quicksilver").join("data");
        std::fs::create_dir_all(&data).unwrap();
        let db = data.join("quicksilver.db");
        let writer = silvermere_schema(&db);
        // silvermere running: a write under way in the WAL, its lock file beside
        writer
            .execute_batch("BEGIN IMMEDIATE; DELETE FROM rooms;")
            .unwrap();
        std::fs::write(data.join("quicksilver.db.lock"), b"1234").unwrap();
        // unrelated SQLite files, a file that only looks like one, a MajorMUD file
        let other = rusqlite::Connection::open(data.join("notes.sqlite")).unwrap();
        other
            .execute_batch("CREATE TABLE rooms (id INTEGER); CREATE TABLE items (id INTEGER);")
            .unwrap();
        drop(other);
        std::fs::write(data.join("cache.db"), b"not a database at all").unwrap();
        std::fs::write(data.join("WCCITEMS.db"), b"").unwrap();
        assert!(is_silvermere_db(&db));
        assert!(!is_silvermere_db(&data.join("notes.sqlite")));
        assert!(!is_silvermere_db(&data.join("cache.db")));
        assert!(!is_silvermere_db(&data.join("missing.db")));

        let roots = Roots {
            dirs: vec![(tmp.path().to_path_buf(), 3)],
            skip: Vec::new(),
            guarded: Vec::new(),
        };
        let found: Vec<_> = discover(&roots)
            .into_iter()
            .filter(|f| f.found_by == canonical(tmp.path()).unwrap().display().to_string())
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].label, "quicksilver (silvermere)");
        let Source::Silvermere { url } = &found[0].source else {
            panic!("{found:?}");
        };
        assert!(url.ends_with("quicksilver.db"), "{url}");
        writer.execute_batch("ROLLBACK").unwrap();
    }

    #[test]
    fn silvermere_db_is_found_once() {
        let tmp = tempfile::tempdir().unwrap();
        drop(silvermere_schema(&tmp.path().join("silvermere.db")));
        let names = names(&["silvermere.db", "silvermere.db-wal", "silvermere.db-shm"]);
        let f = classify(tmp.path(), &names, "/");
        assert_eq!(f.len(), 1, "{f:?}");
        assert_eq!(f[0].label, "silvermere");
    }

    #[test]
    fn sqlite_candidates() {
        for n in [
            "quicksilver.db",
            "World.SQLITE",
            "a.sqlite3",
            "b.db3",
            "world-2026.db",
            "silvermere-20261207.db",
            "silvermere-2026120x-031500.db",
        ] {
            assert!(sqlite_candidate(n), "{n}");
        }
        for n in [
            "silvermere.db",
            "SILVERMERE.DB",
            "WCCITEMS.db",
            "x.db-wal",
            "x.db-shm",
            "x.db.lock",
            ".db",
            "notes.txt",
            "silvermere-20261207-031500.db",
            "quicksilver-20261207-031500.db",
            "-20261207-031500.db",
        ] {
            assert!(!sqlite_candidate(n), "{n}");
        }
    }

    #[test]
    fn silvermere_backups_are_not_games() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tmp.path().join("data");
        let backups = data.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        drop(silvermere_schema(&data.join("silvermere.db")));
        for at in ["20261206-031500", "20261207-031500"] {
            let file = format!("silvermere-{at}.db");
            drop(silvermere_schema(&backups.join(&file)));
            std::fs::create_dir_all(backups.join(format!("{file}.assets"))).unwrap();
        }
        // what a restore leaves beside the live database
        std::fs::write(data.join("silvermere.db.pre-restore-20261207-040000"), b"").unwrap();
        let found = discover(&Roots {
            dirs: vec![(tmp.path().to_path_buf(), 3)],
            skip: Vec::new(),
            guarded: Vec::new(),
        });
        assert_eq!(found.len(), 1, "{found:#?}");
        assert!(found[0].label.contains("silvermere"), "{}", found[0].label);
    }

    #[test]
    fn a_guarded_folder_is_searched_only_when_it_is_the_root() {
        let tmp = tempfile::tempdir().unwrap();
        let home = canonical(tmp.path()).unwrap();
        let game = home.join("Documents").join("WGSERV");
        std::fs::create_dir_all(&game).unwrap();
        for f in ["WCCITEMS.DAT", "WCCKNMSR.DAT"] {
            std::fs::write(game.join(f), b"").unwrap();
        }
        let wcc = |roots: &Roots| {
            discover(roots)
                .into_iter()
                .filter(|f| matches!(f.source, Source::Wcc { .. }))
                .count()
        };
        let guarded = vec![home.join("Documents")];
        let from_home = Roots {
            dirs: vec![(home.clone(), 3)],
            skip: Vec::new(),
            guarded: guarded.clone(),
        };
        assert_eq!(wcc(&from_home), 0);
        let given = Roots {
            dirs: vec![(home.join("Documents"), 3)],
            skip: Vec::new(),
            guarded,
        };
        assert_eq!(wcc(&given), 1);
    }
}
