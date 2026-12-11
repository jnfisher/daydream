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
//! - **No closing mid-publish.** While a publish is writing the game's files, closing the
//!   window asks first.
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
        .setup(move |app| {
            let handle = app.handle().clone();
            start_server(listener, addr, handle.clone())?;
            let window = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::External(url))
                .title("Daydream")
                .inner_size(1360.0, 860.0)
                .min_inner_size(720.0, 480.0)
                .center()
                .build()?;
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
