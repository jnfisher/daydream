//! Opt-in, with a real MBBSEmu (see `mbbsemu.rs` for the settings): what play changes
//! between Daydream taking its copy and publishing is kept. A player makes a character after
//! Daydream has opened the game; the room the character stands in is renamed in Daydream and
//! published; the character is still there afterwards, and stands in the renamed room.
#![cfg(unix)]

mod emu;

use std::time::Duration;

use axum::http::StatusCode;
use emu::*;
use serde_json::json;

const ROOM: &str = "Newhaven, Dreamers' Gate";

/// The existing character's first room, after logging in.
fn back_in(port: u16) -> String {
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
    // a prompt (`[HP=35]:`) after entering, and another after looking
    let mut seen = t.read_until("[HP=", wait).unwrap();
    seen.push_str(&t.read_until("]:", wait).unwrap());
    t.send("look");
    match t.read_until("Obvious exits", wait) {
        Ok(text) => seen.push_str(&text),
        Err(e) => panic!("{seen}\n{e}"),
    }
    t.send("x");
    let _ = t.read_until("[MAJORMUD]:", Duration::from_secs(90));
    seen
}

#[tokio::test(flavor = "multi_thread")]
async fn play_after_the_copy_is_kept_when_publishing() {
    let Some(stage) = Stage::new() else {
        return;
    };
    let port = stage.port;
    let emu = stage.start(true).await;

    // Daydream takes its copy first...
    let app = stage.daydream();
    open_the_game(&app).await;

    // ...then a player makes a character, which the copy knows nothing of
    let first = tokio::task::spawn_blocking(move || new_character(port))
        .await
        .unwrap();
    assert!(first.contains("Newhaven, Village Entrance"), "{first}");

    // the room the character stands in, renamed in the copy
    let (status, rooms) = call(&app, "GET", "/api/tables/Rooms/rows", None).await;
    assert_eq!(status, StatusCode::OK, "{rooms}");
    let row = rooms["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r.to_string().contains("Newhaven, Village Entrance"))
        .unwrap_or_else(|| panic!("no Village Entrance among {}", &rooms.to_string()[..2000]));
    eprintln!("the room: {row}");
    let key = row[0].to_string();
    let uri = format!("/api/tables/Rooms/row?key={}", url_escape(&key));
    let (status, saved) = call(&app, "PUT", &uri, Some(json!({"values": {"Name": ROOM}}))).await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["updated"], 1, "{saved}");

    publish_round_with(&app, emu, "WCCMP001").await;
    let emu = stage.start(false).await;
    let seen = tokio::task::spawn_blocking(move || back_in(port))
        .await
        .unwrap();
    assert!(
        !seen.contains("choose your race"),
        "the character made after Daydream's copy is gone:\n{seen}\n{}",
        emu.tail()
    );
    assert!(
        seen.contains(ROOM),
        "the room was not renamed in the game:\n{seen}"
    );
    drop(emu);
    stage.finish();
}
