//! Daydream as a desktop app: the editor in a window of its own, for sysops who would
//! rather not keep a terminal window and a browser tab open.
//!
//! It is the same server `daydream serve` runs, inside this process: it listens on a free
//! port on this machine's loopback, and the window shows its page. Nothing else changes for
//! the editor, which still talks to the server over HTTP. The app adds:
//!
//! - **One window, one process.** Closing the window ends Daydream, server and all. Opening
//!   the app again while it runs brings its window forward instead of starting another.
//! - **Native dialogs.** A folder picker for the Worlds page and a save dialog for exports
//!   (`daydream_server::desktop`), in place of typed paths and the browser's downloads.
//! - **Other sites open in the browser.** A link to anything but Daydream's own page (the
//!   how-to guides, GitHub) opens in the system's browser, never inside the editor's window.
//! - **No closing mid-publish.** While a publish is writing the game's files, closing the
//!   window asks first.
//! - **Updates.** A few seconds after it starts, the app asks GitHub Releases for a newer
//!   version (`latest.json`, which the release workflow publishes with signed installers). If
//!   there is one, it asks whether to install it now; yes downloads it, checks its signature
//!   against the key in `tauri.conf.json`, installs it and starts the new version. Not while a
//!   publish runs: then it asks at the next start.
//!
//! The command line `daydream` is unchanged and still the way to run Daydream on a server,
//! a Raspberry Pi or for a phone.

// No console window behind the app on Windows (a debug build keeps one, for its log).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use anyhow::Context;
use daydream_server::desktop::{Desktop, Dialogs};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
use tauri_plugin_updater::UpdaterExt;

/// The main window's label.
const MAIN: &str = "main";

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
        .init();
    if let Err(e) = run() {
        tracing::error!("{e:#}");
        std::process::exit(1);
    }
}

fn run() -> anyhow::Result<()> {
    // bound before the window opens, so its first request is queued, never refused
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
        .context("listening on this machine's loopback")?;
    listener.set_nonblocking(true)?;
    let addr = listener.local_addr()?;
    let url: tauri::Url = format!("http://{addr}/").parse()?;

    tauri::Builder::default()
        // first, as its docs ask: a second launch only brings this one's window forward
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            show(app);
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let handle = app.handle().clone();
            start_server(listener, addr, handle.clone())?;
            let home = url.clone();
            let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::External(url))
                // the editor stays on its own page; another site goes to the system's browser
                .on_navigation(move |to| ours(&home, to) || !elsewhere(to))
                // a new tab or window (target="_blank", window.open): the system's browser
                .on_new_window(|to, _| {
                    elsewhere(&to);
                    tauri::webview::NewWindowResponse::Deny
                })
                .title("Daydream")
                .inner_size(1360.0, 860.0)
                .min_inner_size(720.0, 480.0)
                .center()
                .build()?;
            let updates = handle.clone();
            tauri::async_runtime::spawn(async move {
                // after the page has loaded, so the question comes over the editor
                tokio::time::sleep(std::time::Duration::from_secs(5)).await;
                if let Err(e) = offer_update(updates, addr).await {
                    tracing::warn!("checking for an update: {e:#}");
                }
            });
            window.on_window_event(move |event| {
                if let WindowEvent::CloseRequested { api, .. } = event
                    && publishing(addr)
                {
                    api.prevent_close();
                    confirm_close(&handle);
                }
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .context("running the app")
}

/// Serves Daydream on `listener`, on a runtime of its own, for as long as the app runs.
fn start_server(
    listener: std::net::TcpListener,
    addr: SocketAddr,
    app: AppHandle,
) -> anyhow::Result<()> {
    let games = daydream_server::games::Config {
        default_search: true,
        ..Default::default()
    };
    // the game open last, if it is still there, as `daydream` with no command opens
    let realm = games
        .workspace()
        .last()
        .map(|l| l.realm_dir)
        .filter(|d| daydream_store::Realm::open(d).is_ok_and(|r| !r.files().is_empty()));
    let options = daydream_server::Options {
        token: None,
        silvermere: std::env::var("DAYDREAM_SILVERMERE_DATABASE")
            .ok()
            .filter(|s| !s.trim().is_empty()),
        games,
        desktop: Some(Desktop(Arc::new(AppDialogs(app)))),
    };
    let router = daydream_server::router_with(realm.as_deref(), options);
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    std::thread::Builder::new()
        .name("daydream-server".into())
        .spawn(move || {
            runtime.block_on(async move {
                let listener = match tokio::net::TcpListener::from_std(listener) {
                    Ok(l) => l,
                    Err(e) => return tracing::error!("listening on {addr}: {e}"),
                };
                match &realm {
                    Some(r) => tracing::info!("serving {} on http://{addr}/", r.display()),
                    None => tracing::info!("no game open: choose one in the window"),
                }
                if let Err(e) = axum::serve(listener, router).await {
                    tracing::error!("serving on {addr}: {e}");
                }
            });
        })?;
    Ok(())
}

/// Asks GitHub Releases for a newer Daydream and, if the person says yes, installs it and
/// starts it. Quiet when there is none, or when the check cannot reach GitHub.
async fn offer_update(app: AppHandle, addr: SocketAddr) -> anyhow::Result<()> {
    let current = app.package_info().version.to_string();
    let Some(update) = app.updater()?.check().await? else {
        tracing::info!("Daydream {current} is the newest");
        return Ok(());
    };
    if tauri::async_runtime::spawn_blocking(move || publishing(addr)).await? {
        tracing::info!(
            "Daydream {} is out; asking at the next start, after this publish",
            update.version
        );
        return Ok(());
    }
    let notes = update
        .body
        .as_deref()
        .map(str::trim)
        .filter(|b| !b.is_empty())
        .map(|b| format!("\n\nWhat's new:\n{}", first_lines(b, 12)))
        .unwrap_or_default();
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .message(format!(
            "Daydream {} is out (you have {current}). Install it now? Daydream restarts when \
             it is done; your worlds and changes are kept.{notes}",
            update.version,
        ))
        .title("A new Daydream")
        .kind(MessageDialogKind::Info)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Update now".into(),
            "Later".into(),
        ))
        .show(move |yes| {
            let _ = tx.send(yes);
        });
    if !rx.await.unwrap_or(false) {
        return Ok(());
    }
    let window = app.get_webview_window(MAIN);
    let mut got = 0usize;
    let result = update
        .download_and_install(
            |chunk, total| {
                got += chunk;
                if let (Some(w), Some(total)) = (&window, total.filter(|t| *t > 0)) {
                    let pct = (got as u64 * 100 / total).min(100);
                    let _ = w.set_title(&format!("Daydream: downloading the update, {pct}%"));
                }
            },
            || {
                if let Some(w) = &window {
                    let _ = w.set_title("Daydream: installing the update…");
                }
            },
        )
        .await;
    if let Err(e) = result {
        if let Some(w) = app.get_webview_window(MAIN) {
            let _ = w.set_title("Daydream");
        }
        app.dialog()
            .message(format!(
                "The update could not be installed: {e}. Daydream carries on as it is; you can \
                 also download the new version from its releases page."
            ))
            .title("Update failed")
            .kind(MessageDialogKind::Error)
            .show(|_| {});
        return Ok(());
    }
    // Windows has quit already, for its installer; macOS and Linux start the new version
    app.restart();
}

/// The first `n` lines of `text`, with `…` when there were more.
fn first_lines(text: &str, n: usize) -> String {
    let mut lines = text.lines();
    let mut out: Vec<&str> = lines.by_ref().take(n).collect();
    if lines.next().is_some() {
        out.push("…");
    }
    out.join("\n")
}

/// Whether `to` is Daydream's own page: the server inside the app, or the webview's blank and
/// inline pages.
fn ours(home: &tauri::Url, to: &tauri::Url) -> bool {
    !matches!(to.scheme(), "http" | "https") || to.origin() == home.origin()
}

/// Opens `to` in the system's browser if it is a web page (http or https), and says whether
/// it is one. Anything else (a file, a custom scheme) is not opened.
fn elsewhere(to: &tauri::Url) -> bool {
    if !matches!(to.scheme(), "http" | "https") {
        return false;
    }
    if let Err(e) = open::that_detached(to.as_str()) {
        tracing::warn!("opening {to} in the browser: {e}");
    }
    true
}

/// Brings the main window forward.
fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(MAIN) {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}

/// Whether a publish is writing the game's files now (`GET /api/publish/job`).
fn publishing(addr: SocketAddr) -> bool {
    let Ok(mut reply) = ureq::get(format!("http://{addr}/api/publish/job")).call() else {
        return false;
    };
    reply
        .body_mut()
        .read_to_string()
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .is_some_and(|job| job["state"] == "running")
}

/// Asks before closing mid-publish; closes only if the person says so.
fn confirm_close(app: &AppHandle) {
    let app = app.clone();
    app.dialog()
        .message(
            "Daydream is publishing your changes to the game right now. Closing now stops it \
             partway; Daydream backed up the game first, but it is safest to wait until the \
             publish finishes.",
        )
        .title("Still publishing")
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            "Keep Daydream open".into(),
            "Close anyway".into(),
        ))
        .show(move |keep_open| {
            if !keep_open {
                app.exit(0);
            }
        });
}

/// The native dialogs the server asks for ([`daydream_server::desktop`]).
struct AppDialogs(AppHandle);

impl AppDialogs {
    fn dialog(&self) -> tauri_plugin_dialog::FileDialogBuilder<tauri::Wry> {
        let d = self.0.dialog().file();
        match self.0.get_webview_window(MAIN) {
            Some(w) => d.set_parent(&w),
            None => d,
        }
    }
}

impl Dialogs for AppDialogs {
    fn pick_folder(&self, title: &str) -> Option<PathBuf> {
        self.dialog()
            .set_title(title)
            .blocking_pick_folder()
            .and_then(|p| p.into_path().ok())
    }

    fn save_file(&self, name: &str) -> Option<PathBuf> {
        let mut d = self.dialog().set_title("Save").set_file_name(name);
        if let Some(dir) = self.0.path().download_dir().ok().filter(|d| d.is_dir()) {
            d = d.set_directory(dir);
        }
        d.blocking_save_file().and_then(|p| p.into_path().ok())
    }
}
