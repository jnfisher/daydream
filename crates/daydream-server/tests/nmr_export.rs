//! The Database Export route over a small realm: the summary counts the world's records, and
//! the JSON download is a copy Daydream's own import brings back unchanged.

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use daydream_nmr::Value as V;
use daydream_nmr::columns::TABLES;
use daydream_nmr::schema::layout_of;
use daydream_store::{Metadata, Realm, WbtrvDb};
use daydream_types::records::LayoutSet;
use daydream_wcc::tables::FILES;
use serde_json::{Value, json};
use tower::ServiceExt;

/// The router for `dir` as this machine's browser reaches it: with a local `Host`.
fn app(dir: &std::path::Path) -> axum::Router {
    daydream_server::router(dir).layer(axum::middleware::map_request(
        |mut req: Request<Body>| async move {
            req.headers_mut()
                .entry("host")
                .or_insert(axum::http::HeaderValue::from_static("127.0.0.1:7340"));
            req
        },
    ))
}

/// An empty `.db` for every NMR table, then two rooms on map 1 (one of them NMR's default
/// exclusion 1/164) and one on map 2.
fn realm() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for t in TABLES.iter().chain(daydream_nmr::players::TABLES) {
        let Some(table) = t.table else { continue };
        let layout = layout_of(table, LayoutSet::Dos);
        let variable = table.is_variable_length();
        let fixed = if variable {
            layout.field("text").unwrap().offset
        } else {
            layout.len
        };
        let meta = Metadata {
            record_length: fixed,
            physical_record_length: fixed,
            page_length: 4096,
            variable_length_records: variable,
            version: 4,
        };
        let stem = FILES.iter().find(|f| f.table == table).unwrap().stem;
        WbtrvDb::create(&dir.path().join(format!("{stem}.db")), meta, Vec::new()).unwrap();
    }
    let realm = Realm::open(dir.path()).unwrap();
    let rooms = daydream_nmr::schema::table("Rooms").unwrap();
    let given = [
        (1, 10, "town square"),
        (1, 164, "sysop support chamber"),
        (2, 5, "my test room"),
    ];
    let rows = given
        .iter()
        .map(|&(map, room, name)| {
            rooms
                .columns
                .iter()
                .map(|c| match c.name {
                    "Map Number" => V::Long(map),
                    "Room Number" => V::Long(room),
                    "Name" => V::Text(name.into()),
                    _ => match c.ty {
                        daydream_nmr::schema::ColumnType::Long => V::Long(0),
                        daydream_nmr::schema::ColumnType::Double => V::Double(0.0),
                        _ => V::Text(String::new()),
                    },
                })
                .collect()
        })
        .collect();
    let data = daydream_nmr::NmrData {
        tables: vec![daydream_nmr::NmrRows {
            name: rooms.name.into(),
            columns: rooms.columns.iter().map(|c| c.name.to_string()).collect(),
            rows,
        }],
    };
    let report = daydream_nmr::import(&realm, &data, &Default::default()).unwrap();
    assert!(report.iter().all(|r| r.errors.is_empty()), "{report:?}");
    dir
}

async fn send(dir: &std::path::Path, req: Request<Body>) -> (StatusCode, String, Vec<u8>) {
    let res = app(dir).oneshot(req).await.unwrap();
    let status = res.status();
    let disposition = res
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .map(|v| v.to_str().unwrap().to_string())
        .unwrap_or_default();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (status, disposition, body.to_vec())
}

async fn export(dir: &std::path::Path, body: Value) -> (StatusCode, String, Vec<u8>) {
    let req = Request::post("/api/nmr/export")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap();
    send(dir, req).await
}

#[tokio::test]
async fn the_summary_counts_every_room() {
    let dir = realm();
    let (status, _, body) = export(dir.path(), json!({})).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    let v: Value = serde_json::from_slice(&body).unwrap();
    let rooms = v["tables"]
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "Rooms")
        .unwrap();
    // unlike the MME export, nothing is left out: 1/164 is there too
    assert_eq!(rooms["rows"], 3);
}

#[tokio::test]
async fn the_json_copy_imports_back_unchanged() {
    let dir = realm();
    let (status, disposition, body) = export(
        dir.path(),
        json!({ "format": "json", "keep_runtime": true }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&body));
    assert_eq!(disposition, "attachment; filename=\"world.json\"");
    let data: daydream_nmr::NmrData = serde_json::from_slice(&body).unwrap();
    assert!(data.table("Rooms").is_some());

    // the copy brought back into the world it came from changes nothing
    let realm = Realm::open(dir.path()).unwrap();
    let opts = daydream_nmr::ImportOptions {
        dry_run: true,
        layout: daydream_nmr::layout_of_realm(&realm),
        ..Default::default()
    };
    let reports = daydream_nmr::import(&realm, &data, &opts).unwrap();
    assert!(reports.iter().all(|r| r.errors.is_empty()), "{reports:?}");
    assert!(
        reports
            .iter()
            .all(|r| r.inserted + r.updated + r.deleted == 0),
        "{reports:?}"
    );

    // and through the Workshop's import route, which reads the same file
    let req = Request::post(format!(
        "/api/tools/import?options={}",
        urlencode(&json!({ "dry_run": true }).to_string())
    ))
    .body(Body::from(body))
    .unwrap();
    let (status, _, out) = send(dir.path(), req).await;
    assert_eq!(status, StatusCode::OK, "{}", String::from_utf8_lossy(&out));
}

#[tokio::test]
async fn an_mdb_needs_jet() {
    if daydream_nmr::jet::powershell32().is_some() {
        return;
    }
    let dir = realm();
    let (status, _, _) = export(dir.path(), json!({ "format": "mdb" })).await;
    assert_eq!(status, StatusCode::NOT_IMPLEMENTED);
}

fn urlencode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}
