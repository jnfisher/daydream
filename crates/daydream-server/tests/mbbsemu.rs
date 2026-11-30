//! An opt-in check of publishing into a real MBBSEmu running MajorMUD 1.11p: the game runs,
//! Daydream opens it into a working copy, an edit is made there, Publish waits while the
//! sysop stops the game (this test sends MBBSEmu Ctrl-C, as a sysop would), writes the
//! game's `.db` files, and once the game is started again a player sees the edit.
//!
//! The edit is race 1's name, "Human": MajorMUD lists the races to a new character before
//! anything else, so the check is a telnet login away, and race records are in the update
//! file MajorMUD merges into its world at every start (`wccmmutl -needed`), the trap that
//! would undo an edit which only went into the `.db` files.
//!
//! Without `DAYDREAM_MBBSEMU` the test passes without checking anything. Unix only (the
//! sysop's Ctrl-C is a SIGINT).
//!
//! | Variable | |
//! |---|---|
//! | `DAYDREAM_MBBSEMU` | the MBBSEmu program (`.../MBBSEmu`), or `download`: the newest release from GitHub (`DAYDREAM_MBBSEMU_TAG` for another), cached under the stock cache's `mbbsemu/` |
//! | `DAYDREAM_STOCK_ZIP` | `WCCMMUD_1.11p_DOS_MBBSEmu_v2.zip` where its download is blocked (`~/Downloads` is looked in too); see [`daydream_wcc::stock`] |
//! | `DAYDREAM_MBBSEMU_KEEP` | keep the game's folder afterwards, and say where it is |
//!
//! ```sh
//! DAYDREAM_MBBSEMU=download cargo test -p daydream-server --test mbbsemu -- --nocapture
//! ```
//!
//! MajorMUD runs in its demo mode (no activation code): enough to log in and list the races.
#![cfg(unix)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use daydream_server::Options;
use daydream_server::games::Config;
use daydream_store::WbtrvDb;
use daydream_wcc::zip::Archive;
use serde_json::{Value, json};
use tower::ServiceExt;

/// The sysop's BBS password (`-DBRESET`).
const SYSOP_PASSWORD: &str = "sysop";

/// What race 1 is called after the edit.
const NEW_NAME: &str = "Daydreamer";

fn enabled() -> Option<String> {
    std::env::var("DAYDREAM_MBBSEMU")
        .ok()
        .filter(|v| !v.is_empty())
}

// ---------------------------------------------------------------------------------------
// MBBSEmu and the game's files

/// The MBBSEmu program: the one named, or the release downloaded into the cache.
fn mbbsemu_program(setting: &str) -> PathBuf {
    if setting != "download" {
        let p = PathBuf::from(setting);
        let p = if p.is_dir() { p.join("MBBSEmu") } else { p };
        assert!(
            p.is_file(),
            "DAYDREAM_MBBSEMU={setting}: no MBBSEmu program there"
        );
        return p;
    }
    let tag = std::env::var("DAYDREAM_MBBSEMU_TAG")
        .ok()
        .filter(|t| !t.is_empty());
    let api = match &tag {
        Some(t) => format!("https://api.github.com/repos/mbbsemu/MBBSEmu/releases/tags/{t}"),
        None => "https://api.github.com/repos/mbbsemu/MBBSEmu/releases/latest".into(),
    };
    let text = ureq::get(&api)
        .header("Accept", "application/vnd.github+json")
        .header("User-Agent", "daydream-tests")
        .call()
        .and_then(|mut r| r.body_mut().read_to_string())
        .unwrap_or_else(|e| panic!("{api}: {e}"));
    let release: Value = serde_json::from_str(&text).unwrap();
    let tag = release["tag_name"]
        .as_str()
        .expect("a release tag")
        .to_string();
    let os = match std::env::consts::OS {
        "macos" => "osx",
        o => o,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "arm64",
        a => a,
    };
    let want = format!("{os}-{arch}");
    let asset = release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|a| {
            let n = a["name"].as_str().unwrap_or("").to_ascii_lowercase();
            n.contains(&want) && n.ends_with(".zip")
        })
        .unwrap_or_else(|| panic!("MBBSEmu {tag} has no {want} zip: {}", release["assets"]));
    let dir = daydream_wcc::stock_files::cache_dir()
        .join("mbbsemu")
        .join(format!("{tag}-{want}"));
    let program = dir.join("MBBSEmu");
    if dir.join(".complete").is_file() {
        return program;
    }
    let url = asset["browser_download_url"].as_str().unwrap();
    eprintln!("downloading {url}");
    let mut bytes = Vec::new();
    ureq::get(url)
        .header("User-Agent", "daydream-tests")
        .call()
        .unwrap_or_else(|e| panic!("{url}: {e}"))
        .body_mut()
        .as_reader()
        .read_to_end(&mut bytes)
        .unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    unzip(&bytes, "mbbsemu.zip", &dir);
    // a zip keeps no Unix modes
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::write(dir.join(".complete"), b"").unwrap();
    program
}

/// Unpacks `bytes` into `dir`, keeping the members' folders.
fn unzip(bytes: &[u8], name: &str, dir: &Path) {
    let archive = Archive::new(name, bytes).unwrap();
    for e in archive.entries().iter().filter(|e| !e.is_dir()) {
        let rel: PathBuf = e
            .name
            .split(['/', '\\'])
            .filter(|p| !p.is_empty() && *p != "." && *p != "..")
            .collect();
        let path = dir.join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, archive.read(e).unwrap()).unwrap();
    }
}

/// A port nobody listens on.
fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// MajorMUD installed for MBBSEmu in `bbs/`: the emulator's settings there, the module in
/// `bbs/WCCMMUD/` as a sysop installs it (each `.DAT` made from its virgin `.VIR`, the
/// descriptions unpacked as `WCCMISC.BAT` does).
fn install(bbs: &Path, port: u16) {
    let module = bbs.join("WCCMMUD");
    let (zip, _) = daydream_wcc::stock::cached(&daydream_wcc::stock_files::cache_dir(), false)
        .unwrap_or_else(|e| panic!("the MajorMUD package: {e}"));
    let bytes = std::fs::read(&zip).unwrap();
    unzip(&bytes, daydream_wcc::stock::FILE_NAME, &module);
    for z in ["WCCHSE", "WCCEMB", "WCCBAN", "WCCSTA", "WCCSTO"] {
        let inner = std::fs::read(module.join(format!("{z}.ZIP"))).unwrap();
        unzip(&inner, z, &module);
    }
    for e in std::fs::read_dir(&module).unwrap().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if let Some(stem) = name.strip_suffix(".VIR") {
            let dat = module.join(format!("{stem}.DAT"));
            if !dat.exists() {
                std::fs::copy(e.path(), dat).unwrap();
            }
        }
    }
    let settings = json!({
        "BBS.Title": "Daydream test",
        "BBS.Channels": "4",
        "Cleanup.Time": "03:00",
        "GSBL.BTURNO": "12345678",
        "Module.DoLoginRoutine": "True",
        "Telnet.Enabled": "True",
        "Telnet.IP": "127.0.0.1",
        "Telnet.Port": port.to_string(),
        "Telnet.Heartbeat": "False",
        "Telnet.ConvertCP437ToUTF8": "False",
        "Rlogin.Enabled": "False",
        "Database.File": "mbbsemu.db",
        "Timer.Hertz": 1000,
        "File.LogName": "mbbsemu.log",
        "File.LogLevel": "Info",
        "Account.DefaultKeys": ["DEMO", "NORMAL", "USER"],
    });
    std::fs::write(bbs.join("appsettings.json"), settings.to_string()).unwrap();
    let modules = json!({"Modules": [{
        "Identifier": "WCCMMUD",
        "Path": format!("{}/", module.display()),
        "MenuOptionKey": "M",
        "Enabled": 1,
    }]});
    std::fs::write(bbs.join("modules.json"), modules.to_string()).unwrap();
}

/// MBBSEmu running on `bbs`; stopped (Ctrl-C, then killed) when dropped.
struct Emu {
    child: Option<Child>,
    log: PathBuf,
}

impl Emu {
    /// Starts it (the first time with a fresh BBS database and the sysop's password) and
    /// waits until it takes logins.
    fn start(program: &Path, bbs: &Path, port: u16, first: bool) -> Self {
        let log = bbs.join("console.log");
        let out = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .unwrap();
        let mut cmd = Command::new(program);
        cmd.current_dir(bbs)
            .args(["-S", "appsettings.json", "-C", "modules.json", "-CLI"])
            .stdin(Stdio::null())
            .stdout(out.try_clone().unwrap())
            .stderr(out);
        if first {
            cmd.args(["-DBRESET", SYSOP_PASSWORD]);
        }
        let child = cmd
            .spawn()
            .unwrap_or_else(|e| panic!("starting {}: {e}", program.display()));
        let mut emu = Self {
            child: Some(child),
            log,
        };
        let end = Instant::now() + Duration::from_secs(120);
        loop {
            if let Some(status) = emu.child.as_mut().unwrap().try_wait().unwrap() {
                panic!(
                    "MBBSEmu exited ({status}) before taking logins:\n{}",
                    emu.tail()
                );
            }
            if let Ok(mut t) = Telnet::connect(port)
                && t.read_until("Username:", Duration::from_secs(5)).is_ok()
            {
                break;
            }
            assert!(
                Instant::now() < end,
                "MBBSEmu took no logins in 2 minutes:\n{}",
                emu.tail()
            );
            std::thread::sleep(Duration::from_millis(500));
        }
        emu
    }

    fn pid(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }

    /// The end of its console.
    fn tail(&self) -> String {
        let text = std::fs::read_to_string(&self.log).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(30)..].join("\n")
    }

    /// The sysop's Ctrl-C; waits for it to exit.
    fn stop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        let _ = Command::new("kill")
            .args(["-INT", &child.id().to_string()])
            .status();
        let end = Instant::now() + Duration::from_secs(60);
        while Instant::now() < end {
            if let Ok(Some(status)) = child.try_wait() {
                assert!(
                    status.success(),
                    "MBBSEmu stopped with {status}:\n{}",
                    self.tail()
                );
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("MBBSEmu did not stop on Ctrl-C:\n{}", self.tail());
    }
}

impl Drop for Emu {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = Command::new("kill")
                .args(["-INT", &child.id().to_string()])
                .status();
            for _ in 0..50 {
                if let Ok(Some(_)) = child.try_wait() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

// ---------------------------------------------------------------------------------------
// A player

/// A telnet session: answers every option offered with no, and reads text with the ANSI
/// codes taken out.
struct Telnet {
    stream: TcpStream,
    seen: String,
}

impl Telnet {
    fn connect(port: u16) -> std::io::Result<Self> {
        let stream = TcpStream::connect(("127.0.0.1", port))?;
        stream.set_read_timeout(Some(Duration::from_millis(200)))?;
        Ok(Self {
            stream,
            seen: String::new(),
        })
    }

    /// Reads until `want` has been seen (since the last match); returns what was read.
    fn read_until(&mut self, want: &str, within: Duration) -> Result<String, String> {
        let end = Instant::now() + within;
        let mut buf = [0u8; 8192];
        loop {
            if let Some(at) = self.seen.find(want) {
                let upto = at + want.len();
                let got = self.seen[..upto].to_string();
                self.seen.drain(..upto);
                return Ok(got);
            }
            if Instant::now() > end {
                return Err(format!("no {want:?} in {:?}", self.seen));
            }
            match self.stream.read(&mut buf) {
                Ok(0) => return Err(format!("closed before {want:?}: {:?}", self.seen)),
                Ok(n) => {
                    let text = self.take(&buf[..n]);
                    self.seen.push_str(&text);
                }
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                    ) => {}
                Err(e) => return Err(e.to_string()),
            }
        }
    }

    /// Telnet commands answered and dropped, ANSI escapes dropped, CP437 as text.
    fn take(&mut self, bytes: &[u8]) -> String {
        let mut out = String::new();
        let mut i = 0;
        while i < bytes.len() {
            let b = bytes[i];
            if b == 255 && i + 1 < bytes.len() {
                let cmd = bytes[i + 1];
                if (251..=254).contains(&cmd) && i + 2 < bytes.len() {
                    let opt = bytes[i + 2];
                    let answer = match cmd {
                        253 => Some(252), // DO -> WONT
                        251 => Some(254), // WILL -> DONT
                        _ => None,
                    };
                    if let Some(a) = answer {
                        let _ = self.stream.write_all(&[255, a, opt]);
                    }
                    i += 3;
                } else {
                    i += 2;
                }
                continue;
            }
            if b == 0x1b && bytes.get(i + 1) == Some(&b'[') {
                i += 2;
                while i < bytes.len() && !bytes[i].is_ascii_alphabetic() {
                    i += 1;
                }
                i += 1;
                continue;
            }
            out.push(if b.is_ascii() { b as char } else { '?' });
            i += 1;
        }
        out
    }

    fn send(&mut self, line: &str) {
        self.stream
            .write_all(format!("{line}\r").as_bytes())
            .unwrap();
    }
}

/// The races MajorMUD offers a new character, as the sysop sees them.
fn races_offered(port: u16) -> String {
    let wait = Duration::from_secs(20);
    let mut t = Telnet::connect(port).unwrap();
    t.read_until("Username:", wait).unwrap();
    t.send("sysop");
    t.read_until("Password:", wait).unwrap();
    t.send(SYSOP_PASSWORD);
    t.read_until("Make your selection", wait).unwrap();
    t.send("M");
    t.read_until("[MAJORMUD]:", wait).unwrap();
    t.send("E");
    t.read_until("Please choose your race", wait).unwrap()
}

// ---------------------------------------------------------------------------------------
// Daydream

async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "127.0.0.1:7340")
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// The publish job once `until` holds for it, or it has ended.
async fn job_when(app: &axum::Router, within: Duration, until: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + within;
    loop {
        let (status, job) = call(app, "GET", "/api/publish/job", None).await;
        assert_eq!(status, StatusCode::OK, "{job}");
        if until(&job) || job["state"] != "running" {
            return job;
        }
        assert!(Instant::now() < end, "the publish got no further: {job}");
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

fn step<'a>(job: &'a Value, id: &str) -> &'a Value {
    job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap_or_else(|| panic!("no {id} step: {job}"))
}

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_published_into_a_running_mbbsemu_reaches_its_players() {
    let Some(setting) = enabled() else {
        eprintln!("DAYDREAM_MBBSEMU is not set: the real MBBSEmu is not checked");
        return;
    };
    let program = mbbsemu_program(&setting);
    let tmp = tempfile::tempdir().unwrap();
    let root = std::fs::canonicalize(tmp.path()).unwrap();
    let bbs = root.join("games").join("mbbsemu");
    std::fs::create_dir_all(&bbs).unwrap();
    let port = free_port();
    install(&bbs, port);

    // the game, as its players see it before
    let emu = Emu::start(&program, &bbs, port, true);
    let before = tokio::task::spawn_blocking(move || races_offered(port))
        .await
        .unwrap();
    assert!(before.contains("[1]  Human"), "{before}");

    // Daydream finds it running and opens it into a working copy
    let app = daydream_server::router_with(
        None,
        Options {
            games: Config {
                workspace: Some(root.join("workspace")),
                search: vec![root.join("games")],
                default_search: false,
                ..Config::default()
            },
            ..Options::default()
        },
    );
    let (_, list) = call(&app, "GET", "/api/games", None).await;
    let game = list["games"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["kind"] == "db")
        .unwrap_or_else(|| panic!("MBBSEmu's game was not found: {list}"))
        .clone();
    assert_eq!(game["label"], "WCCMMUD (MBBSEmu, .db files)", "{list}");
    let (status, opened) = call(
        &app,
        "POST",
        "/api/games/open",
        Some(json!({"id": game["id"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    assert_eq!(opened["current"]["copy"], true, "{opened}");

    // the edit, in the copy, while the game plays on
    let (status, saved) = call(
        &app,
        "PUT",
        "/api/tables/Races/row?key=%5B1%5D",
        Some(json!({"values": {"Name": NEW_NAME}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["updated"], 1, "{saved}");

    let (_, plan) = call(&app, "GET", "/api/publish", None).await;
    assert_eq!(plan["changes"], 1, "{plan}");

    let game_races = bbs.join("WCCMMUD").join("WCCRACE.db");
    publish_round(&app, emu).await;
    assert!(
        race_named(&game_races, 1).contains(NEW_NAME),
        "the game's race 1 after publishing: {:?}",
        race_named(&game_races, 1)
    );

    // the sysop starts it again (MajorMUD merges its update file now): players see the edit
    let (p, b) = (program.clone(), bbs.clone());
    let emu = tokio::task::spawn_blocking(move || Emu::start(&p, &b, port, false))
        .await
        .unwrap();
    let after = tokio::task::spawn_blocking(move || races_offered(port))
        .await
        .unwrap();
    assert!(
        after.contains(&format!("[1]  {NEW_NAME}")),
        "the races offered after publishing:\n{after}\n{}",
        emu.tail()
    );
    assert!(after.contains("[2]  Dwarf"), "{after}");

    // a second round on the same copy: another edit and a race of its own
    let (status, saved) = call(
        &app,
        "PUT",
        "/api/tables/Races/row?key=%5B2%5D",
        Some(json!({"values": {"Name": "Stonefolk"}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (status, added) = call(
        &app,
        "POST",
        "/api/tables/Races/row",
        Some(json!({"values": {"Number": 14, "Name": "Dreamer"}})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    let (_, plan) = call(&app, "GET", "/api/publish", None).await;
    assert_eq!(
        plan["changes"], 2,
        "only the new edits are left to publish: {plan}"
    );
    publish_round(&app, emu).await;
    let (p, b) = (program.clone(), bbs.clone());
    let emu = tokio::task::spawn_blocking(move || Emu::start(&p, &b, port, false))
        .await
        .unwrap();
    let after = tokio::task::spawn_blocking(move || races_offered(port))
        .await
        .unwrap();
    for want in [
        format!("[1]  {NEW_NAME}"),
        "[2]  Stonefolk".to_string(),
        "[14] Dreamer".to_string(),
    ] {
        assert!(
            after.contains(&want),
            "no {want:?} among the races offered after the second publish:\n{after}\n{}",
            emu.tail()
        );
    }
    drop(emu);

    if std::env::var_os("DAYDREAM_MBBSEMU_KEEP").is_some() {
        eprintln!("the game is kept in {}", tmp.keep().display());
    }
}

/// One publish into the running game: Publish waits for the sysop to stop it and writes
/// nothing until then; the sysop stops it (Ctrl-C); Daydream writes and leaves the start to
/// the sysop.
async fn publish_round(app: &axum::Router, emu: Emu) {
    let (status, plan) = call(app, "GET", "/api/publish", None).await;
    assert_eq!(status, StatusCode::OK, "{plan}");
    assert_eq!(plan["engine"], "mbbsemu", "{plan}");
    assert_eq!(
        plan["running"]["running"], true,
        "MBBSEmu is running: {plan}"
    );
    assert!(
        plan["running"]["by"]
            .as_str()
            .unwrap_or("")
            .contains("MBBSEmu"),
        "{plan}"
    );
    assert_eq!(plan["ways"][0]["id"], "now", "{plan}");
    assert_eq!(plan["ways"][0]["ready"], true, "{plan}");

    let (status, job) = call(app, "POST", "/api/publish", Some(json!({"way": "now"}))).await;
    assert_eq!(status, StatusCode::OK, "{job}");
    let job = job_when(app, Duration::from_secs(30), |j| {
        step(j, "stop")["log"].to_string().contains("Waiting for")
    })
    .await;
    assert_eq!(job["state"], "running", "{job}");
    assert!(
        step(&job, "stop")["log"]
            .to_string()
            .contains("Waiting for MBBSEmu to stop"),
        "{job}"
    );
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (_, job) = call(app, "GET", "/api/publish/job", None).await;
    assert_eq!(
        step(&job, "write")["state"],
        "waiting",
        "MBBSEmu {} still runs: {job}",
        emu.pid()
    );

    tokio::task::spawn_blocking(move || {
        let mut emu = emu;
        emu.stop();
    })
    .await
    .unwrap();
    let job = job_when(app, Duration::from_secs(60), |_| false).await;
    assert_eq!(job["state"], "done", "{job}");
    assert!(
        step(&job, "write")["log"].to_string().contains("WCCRACE"),
        "{job}"
    );
    assert_eq!(step(&job, "start")["state"], "yours", "{job}");
    assert_eq!(job["skipped"], json!([]), "{job}");
    let (_, changes) = call(app, "GET", "/api/changes", None).await;
    assert_eq!(
        changes["changes"],
        json!([]),
        "everything was published: {changes}"
    );
}

/// The text of race `number` in a game's race file (found by its number, the record's
/// first two bytes, not by where it is in the file).
fn race_named(file: &Path, number: u16) -> String {
    let races = WbtrvDb::open_read_only(file).unwrap();
    races
        .records()
        .unwrap()
        .into_iter()
        .map(|r| r.1)
        .find(|r| r.starts_with(&number.to_le_bytes()))
        .map(|r| String::from_utf8_lossy(&r).into_owned())
        .unwrap_or_else(|| panic!("no race {number} in {}", file.display()))
}
