//! What the real-MBBSEmu tests share (see `mbbsemu.rs`): MBBSEmu and MajorMUD installed and
//! run, a telnet player, and Daydream publishing into the game.
#![allow(dead_code)]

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

/// The sysop's BBS password (`-DBRESET`)./// The sysop's BBS password (`-DBRESET`).
pub const SYSOP_PASSWORD: &str = "sysop";

pub fn enabled() -> Option<String> {
    std::env::var("DAYDREAM_MBBSEMU")
        .ok()
        .filter(|v| !v.is_empty())
}

// ---------------------------------------------------------------------------------------
// MBBSEmu and the game's files

/// The MBBSEmu program: the one named, or the release downloaded into the cache.
pub fn mbbsemu_program(setting: &str) -> PathBuf {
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
pub fn unzip(bytes: &[u8], name: &str, dir: &Path) {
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
pub fn free_port() -> u16 {
    TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// MajorMUD installed for MBBSEmu in `bbs/`: the emulator's settings there, the module in
/// `bbs/WCCMMUD/` as a sysop installs it (each `.DAT` made from its virgin `.VIR`, the
/// descriptions unpacked as `WCCMISC.BAT` does).
pub fn install(bbs: &Path, port: u16) {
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
pub struct Emu {
    child: Option<Child>,
    log: PathBuf,
}

impl Emu {
    /// Starts it (the first time with a fresh BBS database and the sysop's password) and
    /// waits until it takes logins.
    pub fn start(program: &Path, bbs: &Path, port: u16, first: bool) -> Self {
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

    pub fn pid(&self) -> u32 {
        self.child.as_ref().unwrap().id()
    }

    /// The end of its console.
    pub fn tail(&self) -> String {
        let text = std::fs::read_to_string(&self.log).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(30)..].join("\n")
    }

    /// The sysop's Ctrl-C; waits for it to exit.
    pub fn stop(&mut self) {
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
pub struct Telnet {
    stream: TcpStream,
    seen: String,
}

impl Telnet {
    pub fn connect(port: u16) -> std::io::Result<Self> {
        let stream = TcpStream::connect(("127.0.0.1", port))?;
        stream.set_read_timeout(Some(Duration::from_millis(200)))?;
        Ok(Self {
            stream,
            seen: String::new(),
        })
    }

    /// Reads until `want` has been seen (since the last match); returns what was read.
    pub fn read_until(&mut self, want: &str, within: Duration) -> Result<String, String> {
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
            // the realm writes a direction's random capital and takes it back: `nJ\borth`
            if b == 0x08 {
                out.pop();
                i += 1;
                continue;
            }
            out.push(if b.is_ascii() { b as char } else { '?' });
            i += 1;
        }
        out
    }

    /// Sends `keys` as they are (no Enter).
    pub fn keys(&mut self, keys: &str) {
        self.stream.write_all(keys.as_bytes()).unwrap();
    }

    pub fn send(&mut self, line: &str) {
        self.stream
            .write_all(format!("{line}\r").as_bytes())
            .unwrap();
    }
}

/// The races MajorMUD offers a new character, as the sysop sees them.
pub fn races_offered(port: u16) -> String {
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

pub async fn call(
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
pub async fn job_when(
    app: &axum::Router,
    within: Duration,
    until: impl Fn(&Value) -> bool,
) -> Value {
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

pub fn step<'a>(job: &'a Value, id: &str) -> &'a Value {
    job["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["id"] == id)
        .unwrap_or_else(|| panic!("no {id} step: {job}"))
}

/// One publish into the running game: Publish waits for the sysop to stop it and writes
/// nothing until then; the sysop stops it (Ctrl-C); Daydream writes and leaves the start to
/// the sysop.
pub async fn publish_round(app: &axum::Router, emu: Emu) {
    publish_round_with(app, emu, "WCCRACE").await;
}

/// [`publish_round`], for edits to the file `stem` (its write is logged).
pub async fn publish_round_with(app: &axum::Router, emu: Emu, stem: &str) {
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
        step(&job, "write")["log"].to_string().contains(stem),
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
pub fn race_named(file: &Path, number: u16) -> String {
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

/// MBBSEmu with MajorMUD installed in a folder of its own, not yet started.
pub struct Stage {
    pub tmp: tempfile::TempDir,
    /// The searched folder: `<root>/games`; Daydream's workspace is `<root>/workspace`.
    pub root: PathBuf,
    /// The emulator's folder (MajorMUD in its `WCCMMUD/`).
    pub bbs: PathBuf,
    pub program: PathBuf,
    pub port: u16,
}

impl Stage {
    /// `None` (and a note) without `DAYDREAM_MBBSEMU`.
    pub fn new() -> Option<Self> {
        let Some(setting) = enabled() else {
            eprintln!("DAYDREAM_MBBSEMU is not set: the real MBBSEmu is not checked");
            return None;
        };
        let program = mbbsemu_program(&setting);
        let tmp = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(tmp.path()).unwrap();
        let bbs = root.join("games").join("mbbsemu");
        std::fs::create_dir_all(&bbs).unwrap();
        let port = free_port();
        install(&bbs, port);
        Some(Self {
            tmp,
            root,
            bbs,
            program,
            port,
        })
    }

    /// The module's folder: MajorMUD's files.
    pub fn module(&self) -> PathBuf {
        self.bbs.join("WCCMMUD")
    }

    /// Starts MBBSEmu (blocking until it takes logins; `first`: a fresh BBS database).
    pub async fn start(&self, first: bool) -> Emu {
        let (p, b, port) = (self.program.clone(), self.bbs.clone(), self.port);
        tokio::task::spawn_blocking(move || Emu::start(&p, &b, port, first))
            .await
            .unwrap()
    }

    /// Daydream on this machine, looking for games in the stage.
    pub fn daydream(&self) -> axum::Router {
        daydream_server::router_with(
            None,
            Options {
                games: Config {
                    workspace: Some(self.root.join("workspace")),
                    search: vec![self.root.join("games")],
                    default_search: false,
                    ..Config::default()
                },
                ..Options::default()
            },
        )
    }

    /// Keeps the folder when `DAYDREAM_MBBSEMU_KEEP` is set, and says where it is.
    pub fn finish(self) {
        if std::env::var_os("DAYDREAM_MBBSEMU_KEEP").is_some() {
            eprintln!("the game is kept in {}", self.tmp.keep().display());
        }
    }
}

/// Finds MBBSEmu's game in Daydream and opens it into a working copy.
pub async fn open_the_game(app: &axum::Router) {
    let (_, list) = call(app, "GET", "/api/games", None).await;
    let game = list["games"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["kind"] == "db")
        .unwrap_or_else(|| panic!("MBBSEmu's game was not found: {list}"))
        .clone();
    assert_eq!(game["label"], "WCCMMUD (MBBSEmu, .db files)", "{list}");
    let (status, opened) = call(
        app,
        "POST",
        "/api/games/open",
        Some(json!({"id": game["id"]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{opened}");
    assert_eq!(opened["current"]["copy"], true, "{opened}");
}

/// The races offered, read in a blocking task.
pub async fn races_now(port: u16) -> String {
    tokio::task::spawn_blocking(move || races_offered(port))
        .await
        .unwrap()
}

/// The player the realm tests make: a BBS account and its character.
pub const USER: &str = "Aldric";
pub const PASSWORD: &str = "aldric1";

/// A new BBS account and a new Human Warrior, the keystrokes of the original game's
/// full-screen character editor; leaves the realm again (which saves the character).
/// Returns what the first room showed.
pub fn new_character(port: u16) -> String {
    let wait = Duration::from_secs(20);
    let mut t = Telnet::connect(port).unwrap();
    t.read_until("Username:", wait).unwrap();
    t.send("NEW");
    t.read_until("Username (Max", wait).unwrap();
    t.send(USER);
    t.read_until("Password:", wait).unwrap();
    t.send(PASSWORD);
    t.read_until("confirm:", wait).unwrap();
    t.send(PASSWORD);
    t.read_until("e-Mail", wait).unwrap();
    t.send("aldric@example.com");
    t.read_until("gender", wait).unwrap();
    t.send("M");
    t.read_until("Make your selection", wait).unwrap();
    t.send("M");
    t.read_until("[MAJORMUD]:", wait).unwrap();
    t.send("E");
    t.read_until("choose your race", wait).unwrap();
    t.send("1");
    t.read_until("choose your class", wait).unwrap();
    t.send("1");
    t.read_until("Lawful?", wait).unwrap();
    t.send("N");
    t.read_until("Left:", wait).unwrap();
    // given name (the account's), family name, Strength 50, Health 50, the looks, SAVE
    let keys = [
        "\r",
        "Stonebrook",
        "\r",
        "5",
        "0",
        "\r",
        "\r",
        "\r",
        "\r",
        "5",
        "0",
        "\r",
        "\r",
        " ",
        "\r",
        "\r",
        "\r",
    ];
    for k in keys {
        std::thread::sleep(Duration::from_millis(400));
        t.keys(k);
    }
    std::thread::sleep(Duration::from_millis(400));
    t.keys("\r");
    t.read_until("[HP=", Duration::from_secs(120)).unwrap();
    t.send("");
    let room = t.read_until("[HP=", wait).unwrap();
    t.send("x");
    t.read_until("[MAJORMUD]:", Duration::from_secs(90))
        .unwrap();
    room
}

/// Logs the existing character in, enters the realm and runs `commands`, each until its
/// prompt (`[HP=..]:`); leaves the realm again. Returns everything seen.
pub fn play(port: u16, commands: &[&str]) -> String {
    let wait = Duration::from_secs(20);
    let mut t = Telnet::connect(port).unwrap();
    t.read_until("Username:", wait).unwrap();
    t.send(USER);
    t.read_until("Password:", wait).unwrap();
    t.send(PASSWORD);
    t.read_until("Make your selection", wait).unwrap();
    t.send("M");
    t.read_until("[MAJORMUD]:", wait).unwrap();
    t.send("E");
    let mut seen = String::new();
    let prompt = |t: &mut Telnet, seen: &mut String| match t
        .read_until("[HP=", wait)
        .and_then(|a| t.read_until("]:", wait).map(|b| a + &b))
    {
        Ok(text) => seen.push_str(&text),
        Err(e) => panic!("{seen}\n{e}"),
    };
    prompt(&mut t, &mut seen);
    for c in commands {
        t.send(c);
        prompt(&mut t, &mut seen);
    }
    t.send("x");
    let _ = t.read_until("[MAJORMUD]:", Duration::from_secs(90));
    seen
}

pub fn url_escape(text: &str) -> String {
    let mut out = String::new();
    for b in text.bytes() {
        match b {
            b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'_' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}
