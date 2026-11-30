//! Opt-in, as `mbbsemu.rs` (`DAYDREAM_MBBSEMU`): kinds of edit other than a changed field,
//! published into a real MBBSEmu running MajorMUD 1.11p, each checked in the game.
//!
//! - a race deleted: no longer offered to a new character;
//! - a race renumbered (the Record Number Changer): offered under its new number;
//! - a class renamed and a class added: the class list a new character is offered;
//! - a message changed (it shows only in the realm, so it is read back from the game's
//!   `.db` file once MajorMUD has merged its update file at a start).
//!
//! Each is checked after one restart, then again after a second one (MajorMUD merges its
//! update file at every start, so an edit kept only in the `.db` files would be undone).
#![cfg(unix)]

mod emu;

use std::path::Path;
use std::time::Duration;

use axum::http::StatusCode;
use daydream_store::WbtrvDb;
use emu::*;
use serde_json::json;

/// The race and class lists a new character is offered (race 1 picked to reach the classes).
fn lists_offered(port: u16) -> (String, String) {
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
    let races = t.read_until("Please choose your race", wait).unwrap();
    t.send("1");
    let classes = t.read_until("Please choose your class", wait).unwrap();
    (races, classes)
}

async fn lists_now(port: u16) -> (String, String) {
    tokio::task::spawn_blocking(move || lists_offered(port))
        .await
        .unwrap()
}

/// The message holding `text` in a game's message file: its number and its record.
fn message_with(file: &Path, text: &str) -> Option<(u32, String)> {
    let msgs = WbtrvDb::open_read_only(file).unwrap();
    msgs.records()
        .unwrap()
        .into_iter()
        .map(|(_, r)| r)
        .find(|r| r.windows(text.len()).any(|w| w == text.as_bytes()))
        .map(|r| {
            (
                u32::from_le_bytes(r[..4].try_into().unwrap()),
                String::from_utf8_lossy(&r).into_owned(),
            )
        })
}

const OLD_MESSAGE: &str = "A guardsman hears your unlawful attempt at picklocking!";
const NEW_MESSAGE: &str = "A guardsman dreams of your unlawful picklocking!";

#[tokio::test(flavor = "multi_thread")]
async fn deletions_renumbers_additions_and_messages_reach_the_game() {
    let Some(stage) = Stage::new() else {
        return;
    };
    let port = stage.port;
    let emu = stage.start(true).await;
    let (races, classes) = lists_now(port).await;
    assert!(races.contains("[13] Gaunt One"), "{races}");
    assert!(races.contains("[12] Nekojin"), "{races}");
    assert!(classes.contains("[1]  Warrior"), "{classes}");
    assert!(!classes.contains("[16]"), "{classes}");
    let game_msgs = stage.module().join("WCCMSG.db");
    let (msg_number, _) = message_with(&game_msgs, OLD_MESSAGE).expect("the guardsman's message");

    let app = stage.daydream();
    open_the_game(&app).await;

    // a deletion
    let (status, out) = call(&app, "DELETE", "/api/tables/Races/row?key=%5B13%5D", None).await;
    assert_eq!(status, StatusCode::OK, "{out}");
    // a renumber, by NMR's Record Number Changer
    let (status, out) = call(
        &app,
        "POST",
        "/api/tools/renumber",
        Some(json!({"kind": "records", "table": "races", "moves": [{"from": 12, "to": 20}]})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{out}");
    // a class renamed, a class added
    let (status, out) = call(
        &app,
        "PUT",
        "/api/tables/Classes/row?key=%5B1%5D",
        Some(json!({"values": {"Name": "Swordsman"}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{out}");
    let (status, out) = call(
        &app,
        "POST",
        "/api/tables/Classes/row",
        Some(json!({"values": {"Number": 16, "Name": "Dreamwalker"}})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{out}");
    // a message: the line holding the guardsman's words
    let uri = format!("/api/tables/Messages/row?key=%5B{msg_number}%5D");
    let (status, row) = call(&app, "GET", &uri, None).await;
    assert_eq!(status, StatusCode::OK, "{row}");
    let line = ["Line 1", "Line 2", "Line 3"]
        .into_iter()
        .find(|l| {
            row["values"][*l]
                .as_str()
                .is_some_and(|t| t.contains(OLD_MESSAGE))
        })
        .unwrap_or_else(|| panic!("no line holds the guardsman's words: {row}"));
    let (status, out) = call(
        &app,
        "PUT",
        &uri,
        Some(json!({"values": {line: NEW_MESSAGE}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{out}");

    publish_round(&app, emu).await;

    for start in ["the first start", "the second start"] {
        let emu = stage.start(false).await;
        let (races, classes) = lists_now(port).await;
        let tail = emu.tail();
        assert!(
            !races.contains("Gaunt One"),
            "the deleted race is offered after {start}:\n{races}\n{tail}"
        );
        assert!(
            races.contains("[20] Nekojin") && !races.contains("[12]"),
            "the renumbered race after {start}:\n{races}\n{tail}"
        );
        assert!(races.contains("[1]  Human"), "{races}");
        assert!(
            classes.contains("[1]  Swordsman"),
            "the renamed class after {start}:\n{classes}\n{tail}"
        );
        assert!(
            classes.contains("[16] Dreamwalker"),
            "the added class after {start}:\n{classes}\n{tail}"
        );
        assert!(classes.contains("[2]  Witchunter"), "{classes}");
        drop(emu);
        // stopped: the game's own message file, as MajorMUD left it after its merge
        let (n, text) = message_with(&game_msgs, NEW_MESSAGE)
            .unwrap_or_else(|| panic!("the changed message is not in the game after {start}"));
        assert_eq!(n, msg_number, "{text}");
        if let Some((old_n, old)) = message_with(&game_msgs, OLD_MESSAGE) {
            panic!("the old message is back after {start}: {old_n} {old:?}; the new: {text:?}");
        }
    }
    stage.finish();
}
