//! An opt-in check of publishing into a real MBBSEmu running MajorMUD 1.11p: the game runs,
//! Daydream opens it into a working copy, an edit is made there, Publish waits while the
//! sysop stops the game (this test sends MBBSEmu Ctrl-C, as a sysop would), writes the
//! game's `.db` files, and once the game is started again a player sees the edit.
//!
//! The edit is race 1's name, "Human": MajorMUD lists the races to a new character before
//! anything else, so the check is a telnet login away, and race records are in the update
//! file MajorMUD merges into its world at every start (`wccmmutl -needed`), the trap that
//! would undo an edit which only went into the `.db` files.
//!
//! Without `DAYDREAM_MBBSEMU` the test passes without checking anything. Unix only (the
//! sysop's Ctrl-C is a SIGINT).
//!
//! | Variable | |
//! |---|---|
//! | `DAYDREAM_MBBSEMU` | the MBBSEmu program (`.../MBBSEmu`), or `download`: the newest release from GitHub (`DAYDREAM_MBBSEMU_TAG` for another), cached under the stock cache's `mbbsemu/` |
//! | `DAYDREAM_STOCK_ZIP` | `WCCMMUD_1.11p_DOS_MBBSEmu_v2.zip` where its download is blocked (`~/Downloads` is looked in too); see [`daydream_wcc::stock`] |
//! | `DAYDREAM_MBBSEMU_KEEP` | keep the game's folder afterwards, and say where it is |
//!
//! ```sh
//! DAYDREAM_MBBSEMU=download cargo test -p daydream-server --test mbbsemu -- --nocapture
//! ```
//!
//! MajorMUD runs in its demo mode (no activation code): enough to log in and list the races.
#![cfg(unix)]

mod emu;

use axum::http::StatusCode;
use emu::*;
use serde_json::json;

/// What race 1 is called after the edit.
const NEW_NAME: &str = "Daydreamer";

#[tokio::test(flavor = "multi_thread")]
async fn an_edit_published_into_a_running_mbbsemu_reaches_its_players() {
    let Some(stage) = Stage::new() else {
        return;
    };
    let port = stage.port;

    // the game, as its players see it before
    let emu = stage.start(true).await;
    let before = races_now(port).await;
    assert!(before.contains("[1]  Human"), "{before}");

    // Daydream finds it running and opens it into a working copy
    let app = stage.daydream();
    open_the_game(&app).await;

    // the edit, in the copy, while the game plays on
    let (status, saved) = call(
        &app,
        "PUT",
        "/api/tables/Races/row?key=%5B1%5D",
        Some(json!({"values": {"Name": NEW_NAME}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    assert_eq!(saved["updated"], 1, "{saved}");

    let (_, plan) = call(&app, "GET", "/api/publish", None).await;
    assert_eq!(plan["changes"], 1, "{plan}");

    let game_races = stage.module().join("WCCRACE.db");
    publish_round(&app, emu).await;
    assert!(
        race_named(&game_races, 1).contains(NEW_NAME),
        "the game's race 1 after publishing: {:?}",
        race_named(&game_races, 1)
    );

    // the sysop starts it again (MajorMUD merges its update file now): players see the edit
    let emu = stage.start(false).await;
    let after = races_now(port).await;
    assert!(
        after.contains(&format!("[1]  {NEW_NAME}")),
        "the races offered after publishing:\n{after}\n{}",
        emu.tail()
    );
    assert!(after.contains("[2]  Dwarf"), "{after}");

    // a second round on the same copy: another edit and a race of its own
    let (status, saved) = call(
        &app,
        "PUT",
        "/api/tables/Races/row?key=%5B2%5D",
        Some(json!({"values": {"Name": "Stonefolk"}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{saved}");
    let (status, added) = call(
        &app,
        "POST",
        "/api/tables/Races/row",
        Some(json!({"values": {"Number": 14, "Name": "Dreamer"}})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{added}");
    let (_, plan) = call(&app, "GET", "/api/publish", None).await;
    assert_eq!(
        plan["changes"], 2,
        "only the new edits are left to publish: {plan}"
    );
    publish_round(&app, emu).await;
    let emu = stage.start(false).await;
    let after = races_now(port).await;
    for want in [
        format!("[1]  {NEW_NAME}"),
        "[2]  Stonefolk".to_string(),
        "[14] Dreamer".to_string(),
    ] {
        assert!(
            after.contains(&want),
            "no {want:?} among the races offered after the second publish:\n{after}\n{}",
            emu.tail()
        );
    }
    drop(emu);

    stage.finish();
}
