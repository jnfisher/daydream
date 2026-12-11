//! The desktop app's native dialogs.
//!
//! When Daydream runs as the desktop app (`bin/daydream-desktop`), the server and the window
//! are one process on one machine, so the server can ask the app to show a native folder
//! picker or save dialog on the UI's behalf. The web UI learns it is in the app from
//! `/api/health` (`"desktop": true`) and then uses these routes instead of a typed path or
//! the browser's download:
//!
//! | Route | Does |
//! |---|---|
//! | `POST /api/desktop/pick-folder` | shows a folder picker; answers `{"path": …}` or `{"path": null}` |
//! | `POST /api/desktop/save?name=…` | shows a save dialog for the body's bytes, writes them there; answers `{"path": …}` or `{"path": null}` |
//!
//! Without the app ([`crate::Options::desktop`] is `None`) both answer 404. Both want the
//! header `x-daydream-desktop: 1`, which a page on another site cannot send without a CORS
//! preflight the server never grants.

use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{ApiError, AppState};

/// The largest file the UI may hand the save dialog: an MME export of a big world.
pub const MAX_SAVE: usize = 512 * 1024 * 1024;

/// The header every desktop route wants.
pub const HEADER: &str = "x-daydream-desktop";

/// What the desktop app does for the server. Each call blocks until the person answers the
/// dialog; the server calls them off the async runtime.
pub trait Dialogs: Send + Sync {
    /// A folder the person picks, or `None` when they cancel.
    fn pick_folder(&self, title: &str) -> Option<PathBuf>;
    /// Where to save a file suggested as `name`, or `None` when they cancel.
    fn save_file(&self, name: &str) -> Option<PathBuf>;
}

/// The desktop app's dialogs, as [`crate::Options`] holds them.
#[derive(Clone)]
pub struct Desktop(pub Arc<dyn Dialogs>);

impl fmt::Debug for Desktop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Desktop")
    }
}

fn dialogs(s: &AppState, headers: &HeaderMap) -> Result<Arc<dyn Dialogs>, ApiError> {
    let Some(d) = &s.desktop else {
        return Err(crate::not_found("the desktop app"));
    };
    if headers.get(HEADER).and_then(|v| v.to_str().ok()) != Some("1") {
        return Err(ApiError(
            StatusCode::FORBIDDEN,
            format!("the desktop routes want the header {HEADER}: 1"),
        ));
    }
    Ok(d.0.clone())
}

#[derive(Debug, Default, Deserialize)]
pub struct Pick {
    /// The dialog's title.
    #[serde(default)]
    title: Option<String>,
}

pub async fn pick_folder(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<Pick>,
) -> Result<Json<Value>, ApiError> {
    let d = dialogs(&s, &headers)?;
    let title = q.title.unwrap_or_else(|| "Choose a game folder".into());
    let path = tokio::task::spawn_blocking(move || d.pick_folder(&title))
        .await
        .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
    Ok(Json(json!({ "path": path })))
}

#[derive(Debug, Deserialize)]
pub struct Save {
    /// The file name to suggest.
    name: String,
}

pub async fn save(
    State(s): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<Save>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    let d = dialogs(&s, &headers)?;
    let name = suggested(&q.name);
    let path = tokio::task::spawn_blocking(move || -> Result<Option<PathBuf>, ApiError> {
        let Some(path) = d.save_file(&name) else {
            return Ok(None);
        };
        std::fs::write(&path, &body).map_err(|e| {
            ApiError(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("writing {}: {e}", path.display()),
            )
        })?;
        Ok(Some(path))
    })
    .await
    .map_err(|e| ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))??;
    Ok(Json(json!({ "path": path })))
}

/// The name to suggest: the UI's, with any folders and characters no file system takes
/// left out.
fn suggested(name: &str) -> String {
    let base = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let clean: String = base
        .chars()
        .filter(|c| !matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|') && !c.is_control())
        .collect();
    let clean = clean.trim().trim_start_matches('.').to_string();
    if clean.is_empty() {
        "daydream-export".into()
    } else {
        clean
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggested_names_lose_folders_and_odd_characters() {
        assert_eq!(suggested("rooms.csv"), "rooms.csv");
        assert_eq!(suggested("../../etc/passwd"), "passwd");
        assert_eq!(suggested(r"C:\x\a:b?.csv"), "ab.csv");
        assert_eq!(suggested(".."), "daydream-export");
        assert_eq!(suggested(""), "daydream-export");
    }
}
