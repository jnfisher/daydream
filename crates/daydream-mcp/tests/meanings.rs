//! What columns mean, and what points at a record.

use daydream_mcp::{Options, Server};
use serde_json::{Value, json};

use crate::support::{Client, empty_realm};

#[test]
fn describe_table_explains_the_columns() {
    let tmp = tempfile::tempdir().unwrap();
    empty_realm(tmp.path());
    let server = Server::new(tmp.path(), Options::default());
    let mut c = Client::new(&server);
    let rooms = c.call("describe_table", json!({ "table": "Rooms" }));
    let column = |d: &Value, name: &str| {
        d["columns"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["name"] == name)
            .unwrap()
            .clone()
    };
    assert_eq!(column(&rooms, "Type")["options"], "ROOM_TYPE");
    assert_eq!(column(&rooms, "Room Item 3")["refers_to"], "Items");
    assert_eq!(column(&rooms, "Exit 4")["refers_to"], "Rooms");
    assert_eq!(rooms["lists"]["ROOM_TYPE"]["2"], "Arena");
    assert!(
        rooms["notes"]["Max Index"]["note"]
            .as_str()
            .unwrap()
            .contains("highest player level")
    );
    // a family's note is given once
    assert!(rooms["notes"]["Exit #"].is_object());
    assert!(rooms["notes"].get("Exit 4").is_none());
    assert_eq!(
        rooms["exit_params"]["types"]["2 Key"]["Para1"]["links"],
        "Items"
    );
    assert!(rooms["note"].as_str().unwrap().contains("Mon Type"));

    let monsters = c.call("describe_table", json!({ "table": "Monsters" }));
    assert_eq!(column(&monsters, "Death Msg")["refers_to"], "Messages");
    assert_eq!(column(&monsters, "Ability 0")["ability"], true);
    assert_eq!(monsters["abilities"]["1"], "Damage");
    assert!(monsters.get("exit_params").is_none());
    let with = c.call(
        "describe_table",
        json!({ "table": "Monsters", "ability_notes": true }),
    );
    assert!(with["abilities"]["1"]["note"].is_string());
    // what a monster with Magical needs is said where an agent copying one reads it
    assert!(
        with["abilities"]["28"]["note"]
            .as_str()
            .unwrap()
            .contains("On a monster")
    );
}

/// The tables an area needs besides rooms and monsters say what their columns do, and a
/// text block's script is spelled out.
#[test]
fn describe_table_explains_shops_items_and_scripts() {
    let tmp = tempfile::tempdir().unwrap();
    empty_realm(tmp.path());
    let server = Server::new(tmp.path(), Options::default());
    let mut c = Client::new(&server);
    let shops = c.call("describe_table", json!({ "table": "Shops" }));
    for family in [
        "Max #",
        "Normal #",
        "Regen Time #",
        "Regen Number#",
        "Regen %#",
        "MarkUp",
    ] {
        assert!(shops["notes"][family]["note"].is_string(), "{family}");
    }
    let items = c.call("describe_table", json!({ "table": "Items" }));
    assert!(items["notes"]["Uses"]["note"].is_string());
    let rooms = c.call("describe_table", json!({ "table": "Rooms" }));
    assert!(rooms["notes"]["Placed Item #"]["note"].is_string());
    assert!(
        rooms["notes"]["Command Text"]["note"]
            .as_str()
            .unwrap()
            .contains("shop")
    );
    assert!(
        rooms["exit_params"]["types"]["2 Key"]["Para2"]["means"]
            .as_str()
            .unwrap()
            .contains("2 locked")
    );
    let blocks = c.call("describe_table", json!({ "table": "Textblocks" }));
    let script = &blocks["script"];
    assert_eq!(script["keywords"]["takeitem"], "item msg");
    assert_eq!(script["keywords"]["giveitem"], "item");
    assert_eq!(script["keywords"]["teleport"], "room map");
    assert!(script["about"].as_str().unwrap().contains("Command Text"));
    assert!(blocks["notes"]["Data"]["note"].is_string());
    assert!(
        c.call("describe_table", json!({ "table": "Items" }))
            .get("script")
            .is_none()
    );
}

#[test]
fn references_find_what_names_a_record() {
    let tmp = tempfile::tempdir().unwrap();
    empty_realm(tmp.path());
    let server = Server::new(tmp.path(), Options::default());
    let mut c = Client::new(&server);
    let p = c.call("preview_edits", json!({ "edits": [
        { "op": "insert", "table": "Messages", "values": { "Number": 9, "Line 3": "The newt dies." } },
        { "op": "insert", "table": "Items", "values": { "Number": 1, "Name": "iron key" } },
        { "op": "insert", "table": "Monsters", "values": { "Number": 1, "Name": "cave newt", "Group": 6, "Index": 4, "Death Msg": 9 } },
        { "op": "insert", "table": "Monsters", "values": { "Number": 2, "Name": "bat", "Group": 6, "Index": 40, "Attack Hit Msg 0": 9 } },
        { "op": "insert", "table": "Rooms", "values": {
            "Map Number": 1, "Room Number": 1, "Name": "Grotto",
            "Mon Type": 6, "Min Index": 1, "Max Index": 10, "Max Regen": 2,
            "Exit 0": 2, "Type 0": 2, "Para1 0": 1,
            "Room Item 0": 1, "Room Item 0 QTY": 1 } },
        { "op": "insert", "table": "Rooms", "values": { "Map Number": 1, "Room Number": 2, "Name": "Ledge", "Exit 1": 1 } },
        { "op": "insert", "table": "Rooms", "values": { "Map Number": 2, "Room Number": 5, "Name": "Elsewhere", "Exit 1": 2 } },
        // group 6 rooms that spawn nothing: no Max Index (a pick from the group needs one),
        // and a jail, which the spawn passes leave alone
        { "op": "insert", "table": "Rooms", "values": {
            "Map Number": 2, "Room Number": 6, "Name": "Pit", "Mon Type": 6, "Max Regen": 3 } },
        { "op": "insert", "table": "Rooms", "values": {
            "Map Number": 2, "Room Number": 7, "Name": "Cell", "Type": 6,
            "Mon Type": 6, "Min Index": 1, "Max Index": 10, "Max Regen": 3 } },
        { "op": "insert", "table": "Rooms", "values": {
            "Map Number": 2, "Room Number": 8, "Name": "Grotto",
            "Mon Type": 6, "Min Index": 1, "Max Index": 10, "Max Regen": 1 } }
    ] }));
    c.call("apply_edits", json!({ "token": p["token"] }));
    let by = |v: &Value| -> Vec<String> {
        v["references"]
            .as_array()
            .unwrap()
            .iter()
            .map(|r| format!("{} {} {}", r["table"], r["key"], r["by"].as_str().unwrap()))
            .collect()
    };

    let item = c.call("find_references", json!({ "table": "Items", "key": [1] }));
    let item = by(&item);
    assert!(
        item.contains(&"\"Rooms\" [1,1] Room Item 0".to_string()),
        "{item:?}"
    );
    assert!(
        item.iter()
            .any(|r| r.contains("Para1 0 (Key: the key item)")),
        "{item:?}"
    );

    // the exit into room 2 is from map 1, not the one on map 2
    let room = by(&c.call(
        "find_references",
        json!({ "table": "Rooms", "key": [1, 2] }),
    ));
    assert_eq!(room, ["\"Rooms\" [1,1] Exit 0"]);

    let monster = by(&c.call(
        "find_references",
        json!({ "table": "Monsters", "key": [1] }),
    ));
    assert_eq!(monster.len(), 2, "{monster:?}");
    assert!(
        monster[0].starts_with("\"Rooms\" [1,1] spawns it"),
        "{monster:?}"
    );
    assert!(
        monster[1].starts_with("\"Rooms\" [2,8] spawns it"),
        "{monster:?}"
    );
    // out of the room's index range: nothing spawns it
    let bat = c.call(
        "find_references",
        json!({ "table": "Monsters", "key": [2] }),
    );
    assert!(by(&bat).is_empty());

    // the group's ladder: its monsters by index, its spawning rooms by range
    let realm = daydream_store::Realm::open(tmp.path()).unwrap();
    let mut tables = daydream_nmr::refs::Tables::new(&realm);
    let ladder = daydream_nmr::refs::spawn_ladder(&mut tables, 6).unwrap();
    assert_eq!(
        ladder.monsters,
        [(1, "cave newt".to_string(), 4), (2, "bat".to_string(), 40)]
    );
    assert_eq!(ladder.ranges.len(), 1, "{:?}", ladder.ranges);
    let r = &ladder.ranges[0];
    assert_eq!((r.min, r.max, r.rooms), (1, 10, 2));
    assert_eq!(r.maps, [(1, 1), (2, 1)]);
    assert_eq!(r.names, [("Grotto".to_string(), 2)]);
    assert_eq!(ladder.idle, 2);

    let msg = by(&c.call(
        "find_references",
        json!({ "table": "Messages", "key": [9] }),
    ));
    assert_eq!(msg.len(), 2, "{msg:?}");
    assert!(
        msg.contains(&"\"Monsters\" [1] Death Msg".to_string()),
        "{msg:?}"
    );

    assert!(
        c.fails("find_references", json!({ "table": "Items", "key": [77] }))
            .contains("not found")
    );

    let groups = c.call(
        "free_numbers",
        json!({ "table": "Monsters", "column": "Group", "from": 6, "to": 35, "count": 3 }),
    );
    assert_eq!(groups["free"], json!([7, 8, 9]));
}

#[test]
fn previews_warn_of_what_would_point_at_nothing() {
    let tmp = tempfile::tempdir().unwrap();
    empty_realm(tmp.path());
    let server = Server::new(tmp.path(), Options::default());
    let mut c = Client::new(&server);
    let p = c.call("preview_edits", json!({ "edits": [
        { "op": "insert", "table": "Messages", "values": { "Number": 9, "Line 3": "The newt dies." } },
        { "op": "insert", "table": "Items", "values": { "Number": 1, "Name": "iron key" } },
        { "op": "insert", "table": "Monsters", "values": { "Number": 1, "Name": "cave newt", "Death Msg": 9, "Weapon Number": 1 } },
        { "op": "insert", "table": "Monsters", "values": { "Number": 2, "Name": "bat", "Weapon Number": 1 } },
        { "op": "insert", "table": "Rooms", "values": { "Map Number": 1, "Room Number": 1, "Name": "Grotto", "Exit 0": 2 } },
        { "op": "insert", "table": "Rooms", "values": { "Map Number": 1, "Room Number": 2, "Name": "Ledge", "Exit 1": 1 } }
    ] }));
    assert!(p.get("warnings").is_none(), "{p}");
    c.call("apply_edits", json!({ "token": p["token"] }));
    let warnings = |c: &mut Client, edits: Value| -> Vec<String> {
        let p = c.call("preview_edits", json!({ "edits": edits }));
        p["warnings"]
            .as_array()
            .map(|w| w.iter().map(|s| s.as_str().unwrap().to_string()).collect())
            .unwrap_or_default()
    };

    // values that name nothing, counting what the batch itself adds
    let w = warnings(
        &mut c,
        json!([
            { "op": "update", "table": "Monsters", "key": [1], "values": { "Death Msg": 99 } },
            { "op": "insert", "table": "Items", "values": { "Number": 2, "Name": "net", "Hit Msg": 10, "Miss Msg": 11 } },
            { "op": "insert", "table": "Messages", "values": { "Number": 10, "Line 1": "Caught!" } },
            { "op": "update", "table": "Rooms", "key": [1, 1], "values": {
                "Exit 1": 7,
                "Exit 2": 1, "Type 2": 8, "Para1 2": 2,
                "Exit 3": 2, "Type 3": 2, "Para1 3": 50 } }
        ]),
    );
    assert_eq!(
        w,
        [
            "Monsters [1]: Death Msg names Messages 99, which the realm does not have",
            "Items [2]: Miss Msg names Messages 11, which the realm does not have",
            "Rooms [1,1]: Exit 1 names room 1/7, which the realm does not have",
            "Rooms [1,1]: Exit 2 names room 2/1, which the realm does not have",
            "Rooms [1,1]: Para1 3 (Key: the key item) names Items 50, which the realm does not have",
        ],
        "{w:?}"
    );

    // a value the edit leaves alone is not the edit's to warn of
    let p = c.call(
        "preview_edits",
        json!({ "edits": [
        { "op": "update", "table": "Monsters", "key": [1], "values": { "Death Msg": 99 } }
    ] }),
    );
    c.call("apply_edits", json!({ "token": p["token"] }));
    assert!(
        warnings(
            &mut c,
            json!([
                { "op": "update", "table": "Monsters", "key": [1], "values": { "Name": "newt" } }
            ])
        )
        .is_empty()
    );

    // deleting what rows still name; a row the batch points elsewhere, or deletes, does not
    let w = warnings(
        &mut c,
        json!([{ "op": "delete", "table": "Items", "key": [1] }]),
    );
    assert_eq!(
        w,
        [
            "deleting Items [1] leaves 2 rows naming it: Monsters [1] Weapon Number, Monsters [2] Weapon Number"
        ],
        "{w:?}"
    );
    let w = warnings(
        &mut c,
        json!([
            { "op": "delete", "table": "Items", "key": [1] },
            { "op": "update", "table": "Monsters", "key": [1], "values": { "Weapon Number": 0 } },
            { "op": "delete", "table": "Monsters", "key": [2] }
        ]),
    );
    assert!(w.is_empty(), "{w:?}");
    let w = warnings(
        &mut c,
        json!([{ "op": "delete", "table": "Rooms", "key": [1, 2] }]),
    );
    assert_eq!(
        w,
        ["deleting Rooms [1,2] leaves 1 row naming it: Rooms [1,1] Exit 0"],
        "{w:?}"
    );
}

#[test]
fn check_world_reads_the_wiring() {
    let tmp = tempfile::tempdir().unwrap();
    empty_realm(tmp.path());
    let server = Server::new(tmp.path(), Options::default());
    let mut c = Client::new(&server);
    let p = c.call("preview_edits", json!({ "edits": [
        // a blank bundle where a blow would be told in the game's own words
        { "op": "insert", "table": "Messages", "values": { "Number": 1 } },
        { "op": "insert", "table": "Messages", "values": { "Number": 2, "Line 1": "It will cost you 50 gold to rest here." } },
        { "op": "insert", "table": "Monsters", "values": {
            "Number": 1, "Name": "cave newt", "Group": 6, "Index": 4,
            "Attack Type 0": 1, "Attack % 0": 100, "Attack Hit Msg 0": 1, "Attack Miss Msg 0": 1 } },
        { "op": "insert", "table": "Textblocks", "values": { "Number": 5, "Part #": 0, "Data": "rest:price 500 2:message 2\n" } },
        { "op": "insert", "table": "Rooms", "values": {
            "Map Number": 1, "Room Number": 1, "Name": "Grotto", "Command Text": 5,
            "Mon Type": 6, "Min Index": 1, "Max Index": 10, "Max Regen": 2 } },
        { "op": "insert", "table": "Rooms", "values": {
            "Map Number": 1, "Room Number": 2, "Name": "Pit",
            "Mon Type": 7, "Min Index": 1, "Max Index": 10, "Max Regen": 2 } }
    ] }));
    c.call("apply_edits", json!({ "token": p["token"] }));
    let all = c.call("check_world", json!({}));
    let says: Vec<String> = all["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            format!(
                "{} {} {}",
                f["check"],
                f["about"]["key"],
                f["says"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(
        says,
        [
            "\"prices\" [5,0] Charges 5 gold, but its own words quote 50 gold: message 2 (It will cost you 50 gold to rest here.).",
            "\"placeholders\" [1] Attack 1's hit and miss messages are message 1, which is blank, so players read an empty line for its blows. 0 tells them in the game's own words.",
            "\"spawns\" [1,2] Spawns from group 7 at indexes 1 to 10, but no monster is in group 7, so it spawns nothing.",
        ],
        "{all}"
    );
    assert_eq!(all["counts"]["placeholders"]["warn"], 1);
    let newt = c.call(
        "check_world",
        json!({ "table": "Monsters", "key": [1], "level": ["warn", "note", "ok"] }),
    );
    assert_eq!(newt["total"], 1, "{newt}");
    assert_eq!(
        newt["findings"][0]["fix"],
        json!({ "Attack Hit Msg 0": 0, "Attack Miss Msg 0": 0 })
    );
    assert_eq!(newt["findings"][0]["column"], "Attack Hit Msg 0");
    let prices = c.call("check_world", json!({ "check": "prices", "level": ["ok"] }));
    assert_eq!(prices["total"], 0);
    assert!(
        c.fails("check_world", json!({ "check": "grammar" }))
            .contains("prices")
    );
    // its fix, applied, is checked again
    let p = c.call(
        "preview_edits",
        json!({ "edits": [
        { "op": "update", "table": "Monsters", "key": [1], "values": newt["findings"][0]["fix"] }
    ] }),
    );
    c.call("apply_edits", json!({ "token": p["token"] }));
    let all = c.call("check_world", json!({}));
    assert_eq!(all["counts"]["placeholders"]["warn"], 0, "{all}");
}

#[test]
fn messages_are_records_of_their_own() {
    let tmp = tempfile::tempdir().unwrap();
    empty_realm(tmp.path());
    let server = Server::new(tmp.path(), Options::default());
    let mut c = Client::new(&server);
    let p = c.call("preview_edits", json!({ "edits": [
        { "op": "insert", "table": "Messages", "values": { "Number": 9,
            "Line 1": "The %s bites you for %d damage!",
            "Line 2": "The %s bites %s for %s damage!",
            "Line 3": "The cave newt squeaks, and dies." } },
        { "op": "insert", "table": "Messages", "values": { "Number": 10, "Line 1": "A %s scurries in from %s." } },
        { "op": "insert", "table": "Monsters", "values": {
            "Number": 1, "Name": "cave newt", "Group": 6, "Index": 4, "Move Msg": 10, "Death Msg": 9,
            "Attack Type 0": 1, "Attack % 0": 100, "Attack Hit Msg 0": 9 } },
        { "op": "insert", "table": "Textblocks", "values": { "Number": 5, "Part #": 0, "Data": "pet newt:message 9\n" } }
    ] }));
    c.call("apply_edits", json!({ "token": p["token"] }));

    // its lines, who reads which, and the names they hold
    let m = c.call("get_message", json!({ "number": 9 }));
    assert_eq!(m["blanks"], json!([2, 3, 0]));
    let uses: Vec<String> = m["uses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|u| format!("{} {} {}", u["table"], u["key"], u["by"].as_str().unwrap()))
        .collect();
    assert_eq!(
        uses,
        [
            "\"Monsters\" [1] Death Msg",
            "\"Monsters\" [1] Attack Hit Msg 0",
            "\"Textblocks\" [5,0] line 1: message 9",
        ],
        "{m}"
    );
    assert_eq!(m["uses"][0]["reads"][0]["line"], 3);
    assert_eq!(
        m["uses"][1]["reads"][0]["reads_as"],
        "The cave newt bites you for <the damage> damage!"
    );
    assert_eq!(m["uses"][1]["reads"][1]["to"], "the room");
    assert_eq!(
        m["uses"][2]["reads"][1]["fills"],
        json!(["the player's name"])
    );
    assert_eq!(m["names"][0]["line"], 3);
    assert_eq!(m["names"][0]["monsters"][0]["reads_it"], true);
    assert!(
        c.fails("get_message", json!({ "number": 77 }))
            .contains("77")
    );

    // a script that names it is a reference too
    let refs = c.call(
        "find_references",
        json!({ "table": "Messages", "key": [9] }),
    );
    assert!(
        refs["references"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["table"] == "Textblocks" && r["by"] == "line 1: message 9"),
        "{refs}"
    );

    // a clone with messages gets copies of those that name it, its name in them
    let p = c.call(
        "preview_edits",
        json!({ "edits": [
        { "op": "clone", "table": "Monsters", "from": [1], "messages": "named",
          "values": { "Number": 2, "Name": "marsh toad" } }
    ] }),
    );
    c.call("apply_edits", json!({ "token": p["token"] }));
    let toad = c.call("get_row", json!({ "table": "Monsters", "key": [2] }));
    let v = |col: &str| toad["values"][col].clone();
    assert_eq!(v("Death Msg"), 11, "{toad}");
    assert_eq!(v("Attack Hit Msg 0"), 11);
    assert_eq!(
        v("Move Msg"),
        10,
        "a line that does not name it stays shared"
    );
    let copy = c.call("get_row", json!({ "table": "Messages", "key": [11] }));
    assert_eq!(
        copy["values"]["Line 3"],
        "The marsh toad squeaks, and dies."
    );
    assert_eq!(copy["values"]["Line 1"], "The %s bites you for %d damage!");
    assert!(
        c.fails(
            "preview_edits",
            json!({ "edits": [{ "op": "clone", "table": "Monsters", "from": [1], "messages": "some",
                "values": { "Number": 3 } }] })
        )
        .contains("named or all")
    );

    // the arrival line reads backwards without a name list; the borrowed death line is gone
    let found = c.call("check_world", json!({ "check": "messages" }));
    let says: Vec<String> = found["findings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            format!(
                "{} {} {}",
                f["level"],
                f["about"]["key"],
                f["says"].as_str().unwrap()
            )
        })
        .collect();
    assert_eq!(says.len(), 2, "{found}");
    assert!(
        says[0].starts_with("\"warn\" [1] When it appears, the room reads “A the north scurries in from cave newt.” (line 1 of message 10"),
        "{says:?}"
    );
    assert!(says[1].starts_with("\"warn\" [2]"), "{says:?}");
}
