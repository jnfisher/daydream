//! NMR's Database Export in the browser: every record of the world, as NMR's Export Records
//! writes them, over the same library call (`daydream_nmr::export`) the command line's
//! `daydream nmr-export` makes. It is how a sysop keeps a copy of their world now and then,
//! in case something goes wrong; the Workshop's NMR database import brings it back, and NMR's
//! own Database Import reads the `.mdb`.
//!
//! | Route | Answer |
//! |---|---|
//! | `POST /api/nmr/export` | `{keep_runtime, custom, format}`: the export, as `format` asks |
//!
//! `format` is `summary` (each table's row count, as JSON), `json` (the tables as JSON, which
//! any machine writes and Daydream's import reads) or `mdb` (the `.mdb` itself, written
//! through Windows' Jet; `GET /api/mme` says whether this machine has it). `keep_runtime`
//! keeps the running game's state (room cash and floor items, shop stock, monster kills),
//! which NMR's export zeroes. The export only reads the realm.

use std::sync::Arc;

use axum::Json;
use axum::extract::State;
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use daydream_store::Realm;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{ApiError, AppState, blocking};

/// What an export answers with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    #[default]
    Summary,
    Json,
    Mdb,
}

/// The body of an export.
#[derive(Debug, Default, Deserialize)]
pub struct ExportJson {
    #[serde(default)]
    keep_runtime: bool,
    #[serde(default)]
    custom: String,
    #[serde(default)]
    format: Format,
}

fn attachment(bytes: Vec<u8>, content_type: &'static str, name: &str) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        bytes,
    )
        .into_response()
}

pub(crate) async fn export(
    State(s): State<Arc<AppState>>,
    Json(body): Json<ExportJson>,
) -> Result<Response, ApiError> {
    blocking(move || {
        let realm = Realm::open(&s.realm_dir()?)?;
        // VB's Date and Time in the US format NMR's users mostly have, as the command line
        let now = jiff::Zoned::now();
        let opts = daydream_nmr::ExportOptions {
            zero_runtime: !body.keep_runtime,
            custom: body.custom,
            date: now.strftime("%-m/%-d/%Y").to_string(),
            time: now.strftime("%-I:%M:%S %p").to_string(),
            layout: daydream_nmr::layout_of_realm(&realm),
        };
        let data = daydream_nmr::export(&realm, &opts).map_err(internal)?;
        match body.format {
            Format::Summary => {
                let tables: Vec<Value> = data
                    .tables
                    .iter()
                    .map(|t| json!({ "name": t.name, "rows": t.rows.len() }))
                    .collect();
                Ok(Json(json!({ "tables": tables })).into_response())
            }
            Format::Json => Ok(attachment(
                serde_json::to_vec(&data).map_err(internal)?,
                "application/json",
                "world.json",
            )),
            Format::Mdb => {
                let dir = tempfile::tempdir().map_err(internal)?;
                let out = dir.path().join("world.mdb");
                daydream_nmr::jet::write_mdb(&data, &out).map_err(|e| match e {
                    daydream_nmr::jet::JetError::NoJet => {
                        ApiError(StatusCode::NOT_IMPLEMENTED, e.to_string())
                    }
                    e => internal(e),
                })?;
                let bytes = std::fs::read(&out).map_err(internal)?;
                Ok(attachment(bytes, "application/x-msaccess", "world.mdb"))
            }
        }
    })
    .await
}

fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}
