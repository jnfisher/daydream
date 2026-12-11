//! The desktop app's dialog routes, with stand-in dialogs.

use std::path::PathBuf;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use daydream_server::desktop::{Desktop, Dialogs};
use serde_json::Value;
use tower::ServiceExt;

/// Dialogs that answer at once: the folder and the save path given, or a cancel.
struct Answers {
    folder: Option<PathBuf>,
    save_to: Option<PathBuf>,
}

impl Dialogs for Answers {
    fn pick_folder(&self, _title: &str) -> Option<PathBuf> {
        self.folder.clone()
    }
    fn save_file(&self, _name: &str) -> Option<PathBuf> {
        self.save_to.clone()
    }
}

fn app(dialogs: Option<Answers>) -> axum::Router {
    let options = daydream_server::Options {
        desktop: dialogs.map(|d| Desktop(Arc::new(d))),
        ..Default::default()
    };
    daydream_server::router_with(None, options).layer(axum::middleware::map_request(
        |mut req: Request<Body>| async move {
            req.headers_mut()
                .entry("host")
                .or_insert(axum::http::HeaderValue::from_static("127.0.0.1:7340"));
            req
        },
    ))
}

async fn send(app: axum::Router, req: Request<Body>) -> (StatusCode, Value) {
    let res = app.oneshot(req).await.unwrap();
    let status = res.status();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&body).unwrap_or(Value::Null))
}

fn post(uri: &str, body: &'static [u8], header: bool) -> Request<Body> {
    let mut b = Request::post(uri);
    if header {
        b = b.header("x-daydream-desktop", "1");
    }
    b.body(Body::from(body)).unwrap()
}

#[tokio::test]
async fn health_says_whether_it_is_the_app() {
    let get = || Request::get("/api/health").body(Body::empty()).unwrap();
    let (_, h) = send(app(None), get()).await;
    assert_eq!(h["desktop"], false);
    let none = Answers {
        folder: None,
        save_to: None,
    };
    let (_, h) = send(app(Some(none)), get()).await;
    assert_eq!(h["desktop"], true);
}

#[tokio::test]
async fn without_the_app_the_routes_are_not_there() {
    let (status, _) = send(app(None), post("/api/desktop/pick-folder", b"", true)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn the_routes_want_their_header() {
    let none = Answers {
        folder: Some("/games".into()),
        save_to: None,
    };
    let (status, _) = send(
        app(Some(none)),
        post("/api/desktop/pick-folder", b"", false),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn picking_a_folder_answers_its_path_or_null() {
    let picked = Answers {
        folder: Some("/games/wgserv".into()),
        save_to: None,
    };
    let (status, v) = send(
        app(Some(picked)),
        post("/api/desktop/pick-folder", b"", true),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(v["path"], "/games/wgserv");
    let cancelled = Answers {
        folder: None,
        save_to: None,
    };
    let (_, v) = send(
        app(Some(cancelled)),
        post("/api/desktop/pick-folder", b"", true),
    )
    .await;
    assert!(v["path"].is_null());
}

#[tokio::test]
async fn saving_writes_the_body_where_the_person_chose() {
    let dir = tempfile::tempdir().unwrap();
    let to = dir.path().join("rooms.csv");
    let answers = Answers {
        folder: None,
        save_to: Some(to.clone()),
    };
    let (status, v) = send(
        app(Some(answers)),
        post("/api/desktop/save?name=rooms.csv", b"a,b\n1,2\n", true),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{v}");
    assert_eq!(v["path"], to.display().to_string());
    assert_eq!(std::fs::read(&to).unwrap(), b"a,b\n1,2\n");

    let cancelled = Answers {
        folder: None,
        save_to: None,
    };
    let (_, v) = send(
        app(Some(cancelled)),
        post("/api/desktop/save?name=rooms.csv", b"x", true),
    )
    .await;
    assert!(v["path"].is_null());
}
