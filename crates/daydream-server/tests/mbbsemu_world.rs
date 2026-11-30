//! Opt-in, as `mbbsemu.rs` (`DAYDREAM_MBBSEMU`): an item, a text block and a monster edited
//! in Daydream and published into a real MBBSEmu running MajorMUD 1.11p, each seen by a
//! player in the realm afterwards, after one restart and again after a second (MajorMUD
//! merges its update file at every start):
//!
//! - item 1098 "newbie manual", lying at Newhaven's Village Entrance, renamed: the room
//!   lists it by its new name;
//! - text block 9035 (the manual's text, shown on `look manual`), its last part changed;
//! - monster 75, Betram the armourer, renamed: the Armour Shop (south) shows him so.
#![cfg(unix)]

mod emu;

use axum::http::StatusCode;
use emu::*;
use serde_json::{Value, json};

const ITEM: &str = "dream journal";
const TEXT: &str = "Most importantly, dream well!\n";
const MONSTER: &str = "Bertrand";

async fn put(app: &axum::Router, table: &str, key: Value, values: Value) {
    let uri = format!(
        "/api/tables/{table}/row?key={}",
        url_escape(&key.to_string())
    );
    let (status, saved) = call(app, "PUT", &uri, Some(json!({ "values": values }))).await;
    assert_eq!(status, StatusCode::OK, "{table} {key}: {saved}");
    assert_eq!(saved["updated"], 1, "{table} {key}: {saved}");
}

/// What a player sees at the Village Entrance, reading the manual, and in the Armour Shop.
async fn seen(port: u16) -> String {
    tokio::task::spawn_blocking(move || play(port, &["look journal", "look manual", "s", "n"]))
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn items_text_blocks_and_monsters_reach_the_realm() {
    let Some(stage) = Stage::new() else {
        return;
    };
    let port = stage.port;
    let emu = stage.start(true).await;
    tokio::task::spawn_blocking(move || new_character(port))
        .await
        .unwrap();
    let before = seen(port).await;
    for want in [
        "You notice large sign, newbie manual here.",
        "Most importantly, have a good time!",
        "Also here: Betram.",
    ] {
        assert!(before.contains(want), "no {want:?} before:\n{before}");
    }

    let app = stage.daydream();
    open_the_game(&app).await;
    put(&app, "Items", json!([1098]), json!({"Name": ITEM})).await;
    put(&app, "Textblocks", json!([9035, 3]), json!({"Data": TEXT})).await;
    put(&app, "Monsters", json!([75]), json!({"Name": MONSTER})).await;
    let (_, plan) = call(&app, "GET", "/api/publish", None).await;
    assert_eq!(plan["changes"], 3, "{plan}");
    publish_round_with(&app, emu, "WCCITEMS").await;

    for round in ["after publishing", "after a second restart"] {
        let emu = stage.start(false).await;
        let after = seen(port).await;
        for want in [
            format!("You notice large sign, {ITEM} here."),
            TEXT.trim().to_string(),
            format!("Also here: {MONSTER}."),
        ] {
            assert!(
                after.contains(&want),
                "no {want:?} {round}:\n{after}\n{}",
                emu.tail()
            );
        }
        drop(emu);
    }
    stage.finish();
}
