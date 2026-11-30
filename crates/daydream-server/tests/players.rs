//! The Players place's tables through the API: gangs and bank books listed, added, saved,
//! deleted, undone and taken back, in both record layouts; the tools that work on any table;
//! and a game's player files written back into its Btrieve files.
//!
//! The files carry the keys MajorMUD 1.11p's own empty WCCGANGS, WCCBANKS and WCCUSERS have:
//! a gang by its key name, a bank book by its user and bank (duplicates allowed), a user by
//! BBS name and, unique, by first and last name. The players are made up.

use std::path::{Path, PathBuf};

use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use daydream_server::Options;
use daydream_server::games::Config;
use daydream_store::key::{Key, Segment, ty};
use daydream_store::{Metadata, WbtrvDb};
use daydream_types::records::{Layout, LayoutSet, layout};
use daydream_wcc::btrieve::build::build;
use daydream_wcc::btrieve::{KeyAttributes, KeyDataType, KeyDef, OpenOptions};
use serde_json::{Value, json};
use tower::ServiceExt;

// ---------------------------------------------------------------------------------------
// the files

/// A key segment as the stock files define it: `(key, attributes, type, offset, length)`.
type Seg = (u16, u16, u8, u16, u16);

/// The keys of the stock 1.11p files, at the offsets of `set`'s layout.
fn stock_keys(table: daydream_wcc::tables::Table, set: LayoutSet) -> Vec<Vec<Seg>> {
    use daydream_wcc::tables::Table;
    let l = daydream_nmr::schema::layout_of(table, set);
    let at = |m: &str| l.field(m).unwrap().offset as u16;
    match table {
        Table::Gangs => vec![
            vec![(0, 0x100, ty::ZSTRING, 0, 20)],
            vec![(1, 0x147, ty::UNSIGNED_BINARY, at("exp"), 4)],
        ],
        Table::BankBooks => vec![vec![
            (0, 0x113, ty::ZSTRING, 0, 30),
            (0, 0x103, ty::INTEGER, at("bank"), 4),
        ]],
        Table::Users => vec![
            vec![(0, 0x100, ty::ZSTRING, 0, 30)],
            vec![(1, 0x102, ty::ZSTRING, at("firstname"), 30)],
            vec![(2, 0x147, ty::UNSIGNED_BINARY, at("exp"), 4)],
        ],
        _ => unreachable!(),
    }
}

fn store_keys(keys: Vec<Vec<Seg>>) -> Vec<Key> {
    keys.into_iter()
        .map(|segs| Key {
            segments: segs
                .into_iter()
                .enumerate()
                .map(
                    |(i, (number, attributes, data_type, offset, length))| Segment {
                        number,
                        index: i as u16,
                        attributes,
                        data_type,
                        offset,
                        length,
                        null_value: 0,
                        acs: None,
                    },
                )
                .collect(),
            acs_name: None,
            acs: None,
        })
        .collect()
}

const PLAYER_TABLES: [daydream_wcc::tables::Table; 3] = [
    daydream_wcc::tables::Table::Users,
    daydream_wcc::tables::Table::BankBooks,
    daydream_wcc::tables::Table::Gangs,
];

fn stem(table: daydream_wcc::tables::Table, set: LayoutSet) -> &'static str {
    let files = match set {
        LayoutSet::Dos => daydream_wcc::tables::FILES,
        LayoutSet::Worldgroup => daydream_wcc::tables::WORLDGROUP_FILES,
    };
    files.iter().find(|f| f.table == table).unwrap().stem
}

/// A realm of the three player files, in `set`'s layout, holding `records` of each.
fn realm_of(
    set: LayoutSet,
    records: &[(daydream_wcc::tables::Table, Vec<Vec<u8>>)],
) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for table in PLAYER_TABLES {
        let l = daydream_nmr::schema::layout_of(table, set);
        let meta = Metadata {
            record_length: l.len,
            physical_record_length: l.len + 2,
            page_length: 4096,
            variable_length_records: false,
            version: 6,
        };
        let path = dir.path().join(format!("{}.db", stem(table, set)));
        let mut db = WbtrvDb::create(&path, meta, store_keys(stock_keys(table, set))).unwrap();
        for (t, rs) in records {
            if *t == table {
                for r in rs {
                    db.insert(r).unwrap();
                }
            }
        }
    }
    dir
}

fn put(l: &Layout, r: &mut [u8], name: &str, bytes: &[u8]) {
    let f = l.field(name).unwrap();
    assert!(bytes.len() <= f.size, "{name}");
    r[f.offset..f.offset + bytes.len()].copy_from_slice(bytes);
}

fn get_u32(l: &Layout, r: &[u8], name: &str) -> u32 {
    let f = l.field(name).unwrap();
    u32::from_le_bytes(r[f.offset..f.offset + 4].try_into().unwrap())
}

fn text_of(l: &Layout, r: &[u8], name: &str) -> String {
    let f = l.field(name).unwrap();
    let b = &r[f.offset..f.offset + f.size];
    String::from_utf8_lossy(&b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]).into()
}

fn gang_layout(set: LayoutSet) -> &'static Layout {
    match set {
        LayoutSet::Dos => &layout::GANG,
        LayoutSet::Worldgroup => &layout::WG_GANG,
    }
}

fn bank_layout(set: LayoutSet) -> &'static Layout {
    match set {
        LayoutSet::Dos => &layout::BANKBOOK,
        LayoutSet::Worldgroup => &layout::WG_BANKBOOK,
    }
}

fn user_layout(set: LayoutSet) -> &'static Layout {
    match set {
        LayoutSet::Dos => &layout::PLAYER,
        LayoutSet::Worldgroup => &layout::WG_PLAYER,
    }
}

fn gang(set: LayoutSet, key: &str, name: &str, leader: &str, members: i16) -> Vec<u8> {
    let l = gang_layout(set);
    let mut r = vec![0u8; l.len];
    put(l, &mut r, "key", key.as_bytes());
    put(l, &mut r, "name", name.as_bytes());
    put(l, &mut r, "leader", leader.as_bytes());
    put(l, &mut r, "members", &members.to_le_bytes());
    // what no column shows, which a save must leave alone
    put(l, &mut r, "flags", &0x0102_0304u32.to_le_bytes());
    put(l, &mut r, "unk_0x04C", &0x7777u16.to_le_bytes());
    r
}

fn book(set: LayoutSet, user: &str, bank: i32, balance: u32, loan: u32) -> Vec<u8> {
    let l = bank_layout(set);
    let mut r = vec![0u8; l.len];
    put(l, &mut r, "userid", user.as_bytes());
    put(l, &mut r, "bank", &bank.to_le_bytes());
    put(l, &mut r, "balance", &balance.to_le_bytes());
    put(l, &mut r, "loan", &loan.to_le_bytes());
    r
}

fn user(set: LayoutSet, bbs: &str, first: &str, gang: &str) -> Vec<u8> {
    let l = user_layout(set);
    let mut r = vec![0u8; l.len];
    put(l, &mut r, "userid", bbs.as_bytes());
    put(l, &mut r, "firstname", first.as_bytes());
    put(l, &mut r, "gang", gang.as_bytes());
    r
}

/// Ann and Bob of the Thieves, Cy of no gang; Ann banks at 1 and 3, Bob at 1.
fn world(set: LayoutSet) -> Vec<(daydream_wcc::tables::Table, Vec<Vec<u8>>)> {
    use daydream_wcc::tables::Table;
    vec![
        (
            Table::Users,
            vec![
                user(set, "Ann", "Annie", "thieves"),
                user(set, "Bob", "Bobby", "thieves"),
                user(set, "Cy", "Cyrus", ""),
            ],
        ),
        (
            Table::Gangs,
            vec![
                gang(set, "thieves", "Thieves Guild", "Ann", 2),
                gang(set, "knights", "Knights", "", 0),
            ],
        ),
        (
            Table::BankBooks,
            vec![
                book(set, "Ann", 1, 500, 0),
                book(set, "Ann", 3, 3_000_000_000, 40),
                book(set, "Bob", 1, 7, 0),
            ],
        ),
    ]
}

// ---------------------------------------------------------------------------------------
// the API

fn app(dir: &Path) -> axum::Router {
    daydream_server::router(dir).layer(axum::middleware::map_request(
        |mut req: Request<Body>| async move {
            req.headers_mut()
                .entry("host")
                .or_insert(axum::http::HeaderValue::from_static("127.0.0.1:7340"));
            req
        },
    ))
}

async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let req = Request::builder()
        .method(method)
        .uri(uri)
        .header("host", "127.0.0.1:7340")
        .header("content-type", "application/json")
        .body(body.map_or_else(Body::empty, |b| Body::from(b.to_string())))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn send(dir: &Path, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    call(&app(dir), method, uri, body).await
}

async fn get(dir: &Path, uri: &str) -> Value {
    let (status, body) = send(dir, "GET", uri, None).await;
    assert_eq!(status, StatusCode::OK, "{uri}: {body}");
    body
}

/// `?key=` for a key.
fn key(k: Value) -> String {
    let mut out = String::new();
    for b in k.to_string().bytes() {
        match b {
            b'0'..=b'9' | b'a'..=b'z' | b'A'..=b'Z' | b'-' | b'_' => out.push(b as char),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn row_uri(table: &str, k: Value) -> String {
    format!("/api/tables/{table}/row?key={}", key(k))
}

/// The records of a `.db`, in id order.
fn records(dir: &Path, stem: &str) -> Vec<Vec<u8>> {
    WbtrvDb::open_read_only(&dir.join(format!("{stem}.db")))
        .unwrap()
        .records()
        .unwrap()
        .into_iter()
        .map(|(_, r)| r)
        .collect()
}

// ---------------------------------------------------------------------------------------
// gangs

#[tokio::test]
async fn the_player_tables_are_described_for_the_editors() {
    let dir = realm_of(LayoutSet::Dos, &world(LayoutSet::Dos));
    let tables = get(dir.path(), "/api/tables").await;
    let of = |name: &str| {
        tables["tables"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["name"] == name)
            .unwrap_or_else(|| panic!("no {name}: {tables}"))
            .clone()
    };
    let gangs = of("Gangs");
    assert_eq!(gangs["key"], json!(["KeyName"]));
    assert_eq!(gangs["title"], "Display Name");
    let col = |t: &Value, c: &str| {
        t["columns"]
            .as_array()
            .unwrap()
            .iter()
            .find(|x| x["name"] == c)
            .unwrap()
            .clone()
    };
    assert_eq!(
        col(&gangs, "KeyName"),
        json!({"name": "KeyName", "type": "text", "size": 20, "range": null})
    );
    assert_eq!(col(&gangs, "Members")["range"], json!([-32768, 32767]));
    assert_eq!(col(&gangs, "Base Exp")["type"], "double");
    let books = of("BankBooks");
    assert_eq!(books["key"], json!(["BBS Name", "Shop #"]));
    assert_eq!(books["title"], Value::Null);
    // a balance is the game's unsigned number: no signed range to hold it to
    assert_eq!(
        col(&books, "Amount"),
        json!({"name": "Amount", "type": "double", "size": null, "range": null})
    );
    assert_eq!(col(&books, "Loan")["type"], "double");
    let users = of("Users");
    assert_eq!(col(&users, "Gold")["type"], "double");
    assert_eq!(col(&users, "Gang")["size"], 20);
}

#[tokio::test]
async fn gangs_are_listed_read_and_saved() {
    let dir = realm_of(LayoutSet::Dos, &world(LayoutSet::Dos));
    let d = dir.path();
    let list = get(d, "/api/tables/Gangs/rows?columns=Leader,Members").await;
    assert_eq!(list["key"], json!(["KeyName"]));
    assert_eq!(
        list["rows"],
        // in the order of their keys
        json!([
            [["knights"], "Knights", ["", 0]],
            [["thieves"], "Thieves Guild", ["Ann", 2]]
        ]),
        "{list}"
    );
    let led = get(d, "/api/tables/Gangs/rows?nonzero=Leader").await;
    assert_eq!(led["rows"], json!([[["thieves"], "Thieves Guild"]]));

    // a gang is opened by its key, in any case, as NMR matches it
    let row = get(d, &row_uri("Gangs", json!(["THIEVES"]))).await;
    assert_eq!(row["key"], json!(["thieves"]), "{row}");
    assert_eq!(row["values"]["Display Name"], "Thieves Guild");
    assert_eq!(row["values"]["Leader"], "Ann");
    assert_eq!(row["published"], Value::Null);
    let (status, _) = send(d, "GET", &row_uri("Gangs", json!(["nobody"])), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let missing = get(
        d,
        &format!("{}&missing=null", row_uri("Gangs", json!(["nobody"]))),
    )
    .await;
    assert_eq!(missing["values"], Value::Null);

    // a save: the columns it names, nothing else of the record
    let before = records(d, "WCCGANGS")[0].clone();
    let (status, report) = send(
        d,
        "PUT",
        &row_uri("Gangs", json!(["thieves"])),
        Some(json!({"values": {"Leader": "Bob", "Base Exp": 3_000_000_000u32, "members": 3}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["updated"], 1, "{report}");
    let after = records(d, "WCCGANGS")[0].clone();
    let l = &layout::GANG;
    assert_eq!(text_of(l, &after, "leader"), "Bob");
    assert_eq!(get_u32(l, &after, "exp"), 3_000_000_000);
    let changed: Vec<&str> = l
        .fields
        .iter()
        .filter(|f| before[f.offset..f.offset + f.size] != after[f.offset..f.offset + f.size])
        .map(|f| f.name)
        .collect();
    assert_eq!(changed, ["exp", "leader", "members"]);
    let row = get(d, &row_uri("Gangs", json!(["thieves"]))).await;
    assert_eq!(row["values"]["Base Exp"], 3e9);
    assert_eq!(row["values"]["Members"], 3);
    // saved again unchanged, nothing changes
    let (_, report) = send(
        d,
        "PUT",
        &row_uri("Gangs", json!(["thieves"])),
        Some(json!({"values": row["values"].clone()})),
    )
    .await;
    assert_eq!(
        (report["updated"].clone(), report["unchanged"].clone()),
        (json!(0), json!(1)),
        "{report}"
    );
    assert_eq!(records(d, "WCCGANGS")[0], after);
}

#[tokio::test]
async fn gang_saves_are_checked_before_anything_is_written() {
    let dir = realm_of(LayoutSet::Dos, &world(LayoutSet::Dos));
    let d = dir.path();
    let before = records(d, "WCCGANGS");
    let uri = row_uri("Gangs", json!(["thieves"]));
    let put = |values: Value| send(d, "PUT", &uri, Some(json!({ "values": values })));
    for (values, status, says) in [
        // a key is the record: changing it is a new one
        (
            json!({"KeyName": "rogues"}),
            StatusCode::BAD_REQUEST,
            "cannot change the key",
        ),
        (
            json!({"Colour": 1}),
            StatusCode::BAD_REQUEST,
            "no column Colour",
        ),
        (
            json!({"Display Name": "x".repeat(21)}),
            StatusCode::BAD_REQUEST,
            "longer than 20",
        ),
        (
            json!({"Members": "many"}),
            StatusCode::BAD_REQUEST,
            "Members",
        ),
        // past what the record's 16 bits hold
        (
            json!({"Members": 40000}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "Members",
        ),
        (
            json!({"Base Exp": 1.5}),
            StatusCode::UNPROCESSABLE_ENTITY,
            "Base Exp",
        ),
    ] {
        let (got, body) = put(values.clone()).await;
        assert_eq!(got, status, "{values}: {body}");
        assert!(
            body["error"].as_str().unwrap_or("").contains(says),
            "{values}: {body}"
        );
    }
    let (status, _) = send(
        d,
        "PUT",
        &row_uri("Gangs", json!(["nobody"])),
        Some(json!({"values": {"Leader": "Ann"}})),
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, body) = send(
        d,
        "PUT",
        "/api/tables/Gangs/row?key=thieves",
        Some(json!({"values": {}})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(records(d, "WCCGANGS"), before);
}

#[tokio::test]
async fn gangs_are_added_and_deleted() {
    let dir = realm_of(LayoutSet::Dos, &world(LayoutSet::Dos));
    let d = dir.path();
    let (status, report) = send(
        d,
        "POST",
        "/api/tables/Gangs/row",
        Some(json!({"values": {"KeyName": "rogues", "Display Name": "Rogues", "Leader": "Cy", "Members": 1}})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{report}");
    assert_eq!(report["inserted"], 1);
    let row = get(d, &row_uri("Gangs", json!(["rogues"]))).await;
    assert_eq!(row["values"]["Leader"], "Cy");
    assert_eq!(row["values"]["Base Exp"], 0.0);
    // the new record is the layout's length, its unshown members zero
    let added = records(d, "WCCGANGS").pop().unwrap();
    assert_eq!(added.len(), layout::GANG.len);
    assert_eq!(get_u32(&layout::GANG, &added, "flags"), 0);

    // a key taken, in any case, is refused; so is a new gang without one
    for values in [json!({"KeyName": "Rogues"}), json!({"KeyName": "rogues "})] {
        let (status, body) = send(
            d,
            "POST",
            "/api/tables/Gangs/row",
            Some(json!({ "values": values })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT, "{values}: {body}");
    }
    let (status, body) = send(
        d,
        "POST",
        "/api/tables/Gangs/row",
        Some(json!({"values": {"Display Name": "Nameless"}})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("KeyName"),
        "{body}"
    );
    assert_eq!(records(d, "WCCGANGS").len(), 3);

    let (status, report) = send(d, "DELETE", &row_uri("Gangs", json!(["Knights"])), None).await;
    assert_eq!(status, StatusCode::OK, "{report}");
    assert_eq!(report["deleted"], 1);
    let (status, _) = send(d, "DELETE", &row_uri("Gangs", json!(["knights"])), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let list = get(d, "/api/tables/Gangs/rows").await;
    assert_eq!(
        list["rows"],
        json!([[["rogues"], "Rogues"], [["thieves"], "Thieves Guild"]])
    );
}

// ---------------------------------------------------------------------------------------
// bank books

#[tokio::test]
async fn bank_books_are_keyed_by_user_and_bank() {
    let dir = realm_of(LayoutSet::Dos, &world(LayoutSet::Dos));
    let d = dir.path();
    let list = get(d, "/api/tables/BankBooks/rows?columns=Amount,Loan").await;
    assert_eq!(list["key"], json!(["BBS Name", "Shop #"]));
    assert_eq!(
        list["rows"],
        json!([
            [["Ann", 1], null, [500.0, 0.0]],
            [["Ann", 3], null, [3e9, 40.0]],
            [["Bob", 1], null, [7.0, 0.0]],
        ]),
        "a balance past 2147483647 is not shown negative: {list}"
    );
    let owing = get(d, "/api/tables/BankBooks/rows?nonzero=Loan").await;
    assert_eq!(owing["rows"], json!([[["Ann", 3], null]]));
    let at_1 = get(d, "/api/tables/BankBooks/rows?match=Shop%20%23&values=1").await;
    assert_eq!(at_1["rows"].as_array().unwrap().len(), 2, "{at_1}");

    let row = get(d, &row_uri("BankBooks", json!(["ann", 3]))).await;
    assert_eq!(row["values"]["Amount"], 3e9);
    let (status, body) = send(d, "GET", &row_uri("BankBooks", json!(["Ann"])), None).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("BBS Name, Shop #"),
        "{body}"
    );
    let (status, _) = send(d, "GET", &row_uri("BankBooks", json!(["Ann", 2])), None).await;
    assert_eq!(status, StatusCode::NOT_FOUND);

    // the balance takes all of its 32 bits, the loan is paid off; Ann's other book stays
    let (status, report) = send(
        d,
        "PUT",
        &row_uri("BankBooks", json!(["Ann", 3])),
        Some(json!({"values": {"Amount": 4_294_967_295u32, "Loan": 0}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    let rs = records(d, "WCCBANKS");
    let l = &layout::BANKBOOK;
    assert_eq!(get_u32(l, &rs[1], "balance"), u32::MAX);
    assert_eq!(get_u32(l, &rs[1], "loan"), 0);
    assert_eq!(rs[0], book(LayoutSet::Dos, "Ann", 1, 500, 0));
    let row = get(d, &row_uri("BankBooks", json!(["Ann", 3]))).await;
    assert_eq!(row["values"]["Amount"], 4_294_967_295.0);

    // the user and the bank are the key
    let (status, body) = send(
        d,
        "PUT",
        &row_uri("BankBooks", json!(["Ann", 3])),
        Some(json!({"values": {"Shop #": 4}})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    // another book: a bank Ann has none at yet, for a user with one already
    let (status, report) = send(
        d,
        "POST",
        "/api/tables/BankBooks/row",
        Some(json!({"values": {"BBS Name": "Ann", "Shop #": 4, "Amount": 10}})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{report}");
    let (status, _) = send(
        d,
        "POST",
        "/api/tables/BankBooks/row",
        Some(json!({"values": {"BBS Name": "ANN", "Shop #": 4}})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
    let (status, body) = send(
        d,
        "POST",
        "/api/tables/BankBooks/row",
        Some(json!({"values": {"BBS Name": "Cy"}})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");

    // one book deleted: only that one
    let (status, _) = send(d, "DELETE", &row_uri("BankBooks", json!(["Ann", 1])), None).await;
    assert_eq!(status, StatusCode::OK);
    let list = get(d, "/api/tables/BankBooks/rows").await;
    assert_eq!(
        list["rows"],
        json!([[["Ann", 3], null], [["Ann", 4], null], [["Bob", 1], null]])
    );
}

#[tokio::test]
async fn a_worldgroup_realms_player_records_are_written_in_its_layout() {
    let set = LayoutSet::Worldgroup;
    let dir = realm_of(set, &world(set));
    let d = dir.path();
    let (_, realm) = send(d, "GET", "/api/realm", None).await;
    let stems: Vec<&str> = realm["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["stem"].as_str().unwrap())
        .collect();
    assert_eq!(stems, ["WCCBANK2", "WCCGANG2", "WCCUSER2"], "{realm}");
    let list = get(d, "/api/tables/BankBooks/rows?columns=Amount").await;
    assert_eq!(list["rows"][1], json!([["Ann", 3], null, [3e9]]), "{list}");

    let (status, report) = send(
        d,
        "POST",
        "/api/tables/BankBooks/row",
        Some(json!({"values": {"BBS Name": "Cy", "Shop #": 2, "Amount": 99, "Loan": 5}})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{report}");
    let added = records(d, "WCCBANK2").pop().unwrap();
    let l = &layout::WG_BANKBOOK;
    assert_eq!(added.len(), l.len);
    assert_eq!(
        added,
        book(set, "Cy", 2, 99, 5),
        "the bank number at 0x20, not the DOS 0x1E"
    );

    let (status, report) = send(
        d,
        "PUT",
        &row_uri("Gangs", json!(["thieves"])),
        Some(json!({"values": {"Roll Over Exp": 12, "Times Rolled": 1}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    let g = records(d, "WCCGANG2")[0].clone();
    let gl = &layout::WG_GANG;
    assert_eq!(get_u32(gl, &g, "overexp"), 12);
    assert_eq!(get_u32(gl, &g, "flags"), 0x0102_0304, "untouched");
}

#[tokio::test]
async fn a_second_new_user_needs_a_name_of_their_own() {
    // WCCUSERS's second key is a user's first and last name, unique: the game refuses two
    // users of one name, and so does a save
    let dir = realm_of(LayoutSet::Dos, &world(LayoutSet::Dos));
    let d = dir.path();
    let (status, body) = send(
        d,
        "POST",
        "/api/tables/Users/row",
        Some(json!({"values": {"BBS Name": "Dee", "First Name": "Annie"}})),
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("First Name"),
        "{body}"
    );
    assert_eq!(records(d, "WCCUSERS").len(), 3);
    let (status, body) = send(
        d,
        "POST",
        "/api/tables/Users/row",
        Some(json!({"values": {"BBS Name": "Dee", "First Name": "Deanna", "Gang": "knights"}})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let members = get(d, "/api/tables/Users/rows?columns=Gang").await;
    assert_eq!(members["rows"][3], json!([["Dee"], "Deanna", ["knights"]]));
}

// ---------------------------------------------------------------------------------------
// history, changes and the tools

#[tokio::test]
async fn player_saves_are_undone_and_listed_as_changes() {
    let dir = realm_of(LayoutSet::Dos, &world(LayoutSet::Dos));
    let d = dir.path();
    daydream_store::journal::reset(d).unwrap();
    let original = (records(d, "WCCGANGS"), records(d, "WCCBANKS"));

    let (status, _) = send(
        d,
        "PUT",
        &row_uri("Gangs", json!(["thieves"])),
        Some(json!({"values": {"Base Exp": 900}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        d,
        "PUT",
        &row_uri("BankBooks", json!(["Bob", 1])),
        Some(json!({"values": {"Loan": 25}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send(
        d,
        "POST",
        "/api/tables/BankBooks/row",
        Some(json!({"values": {"BBS Name": "Cy", "Shop #": 1, "Amount": 1}})),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED);
    let (status, _) = send(d, "DELETE", &row_uri("Gangs", json!(["knights"])), None).await;
    assert_eq!(status, StatusCode::OK);

    // the changes, as a person reads them, and what the editors open each by
    let changes = get(d, "/api/changes").await;
    let mut seen: Vec<Value> = changes["changes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| json!([c["how"], c["what"], c["labels"], c["nmr"], c["key"]]))
        .collect();
    seen.sort_by_key(|c| c[1].to_string());
    assert_eq!(
        seen,
        [
            json!([
                "changed",
                "bank book of Bob at bank 1",
                ["Loan"],
                "BankBooks",
                ["Bob", 1]
            ]),
            json!([
                "added",
                "bank book of Cy at bank 1",
                [],
                "BankBooks",
                ["Cy", 1]
            ]),
            json!(["deleted", "gang Knights", [], "Gangs", ["knights"]]),
            json!([
                "changed",
                "gang Thieves Guild",
                ["Base Exp"],
                "Gangs",
                ["thieves"]
            ]),
        ],
        "{changes}"
    );
    // a saved row says what it was
    let row = get(d, &row_uri("BankBooks", json!(["Bob", 1]))).await;
    assert_eq!(row["published"], json!({"was": {"Loan": 0.0}}), "{row}");
    let row = get(d, &row_uri("BankBooks", json!(["Cy", 1]))).await;
    assert_eq!(row["published"], json!({"added": true}), "{row}");

    // each save one step of the history, newest first, undone one by one
    let history = get(d, "/api/history").await;
    let labels: Vec<&str> = history["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["label"].as_str().unwrap())
        .collect();
    assert_eq!(
        labels,
        [
            "Delete Gangs knights",
            "Add to BankBooks",
            "Save BankBooks Bob/1",
            "Save Gangs thieves"
        ],
        "{history}"
    );
    let (status, body) = send(d, "POST", "/api/undo", Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(records(d, "WCCGANGS").len(), 2, "the gang is back");
    let (status, _) = send(d, "POST", "/api/undo", Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(records(d, "WCCBANKS").len(), 3);
    let (status, _) = send(d, "POST", "/api/redo", Some(json!({}))).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(records(d, "WCCBANKS").len(), 4);

    // and every change taken back: the files as they were
    let (status, body) = send(d, "POST", "/api/changes/revert", Some(json!({"all": true}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let mut gangs = records(d, "WCCGANGS");
    let mut books = records(d, "WCCBANKS");
    let (mut g0, mut b0) = original;
    for v in [&mut gangs, &mut books, &mut g0, &mut b0] {
        v.sort();
    }
    assert_eq!((gangs, books), (g0, b0));
    assert_eq!(get(d, "/api/changes").await["changes"], json!([]));
}

#[tokio::test]
async fn the_tools_work_on_gangs_and_bank_books() {
    let dir = realm_of(LayoutSet::Dos, &world(LayoutSet::Dos));
    let d = dir.path();

    // the Modifier: every loan at bank 1 forgiven, a preview first
    let modify = |dry_run: bool| {
        send(
            d,
            "POST",
            "/api/tools/modify",
            Some(json!({
                "table": "BankBooks",
                "action": {"kind": "math", "columns": ["Amount"], "op": "mul", "value": 2},
                "only_if": [{"kind": "column", "column": "Shop #", "cmp": "eq", "value": 1}],
                "dry_run": dry_run,
            })),
        )
    };
    let (status, body) = modify(true).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        (body["changed"].clone(), body["skipped"].clone()),
        (json!(2), json!(1)),
        "{body}"
    );
    assert_eq!(
        get_u32(&layout::BANKBOOK, &records(d, "WCCBANKS")[0], "balance"),
        500
    );
    let (_, body) = modify(false).await;
    assert_eq!(body["report"]["updated"], 2, "{body}");
    let rs = records(d, "WCCBANKS");
    let balances: Vec<u32> = rs
        .iter()
        .map(|r| get_u32(&layout::BANKBOOK, r, "balance"))
        .collect();
    assert_eq!(balances, [1000, 3_000_000_000, 14]);

    // the importer: NMR's JSON export of gangs, one new and one changed
    let realm = daydream_store::Realm::open(d).unwrap();
    let t = daydream_nmr::schema::table("Gangs").unwrap();
    let mut rows = daydream_nmr::export_table(&realm, t, LayoutSet::Dos).unwrap();
    drop(realm);
    let name = rows.position("Display Name").unwrap();
    let k = rows.position("KeyName").unwrap();
    // text comes whole, NULs and all: as NMR's export has it
    for r in &mut rows.rows {
        for v in r.iter_mut() {
            if let daydream_nmr::Value::Text(s) = v {
                s.truncate(s.find('\0').unwrap_or(s.len()));
            }
        }
    }
    let thieves = rows
        .rows
        .iter()
        .position(|r| r[k] == daydream_nmr::Value::Text("thieves".into()))
        .unwrap();
    rows.rows[thieves][name] = daydream_nmr::Value::Text("Guild of Thieves".into());
    let mut new = rows.rows[thieves].clone();
    new[k] = daydream_nmr::Value::Text("mages".into());
    new[name] = daydream_nmr::Value::Text("Mages".into());
    rows.rows.push(new);
    let file = serde_json::to_vec(&daydream_nmr::NmrData { tables: vec![rows] }).unwrap();
    let req = Request::post("/api/tools/import")
        .body(Body::from(file))
        .unwrap();
    let res = app(d).oneshot(req).await.unwrap();
    let status = res.status();
    let body: Value =
        serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(status, StatusCode::OK, "{body}");
    let report = body["reports"]
        .as_array()
        .or_else(|| body["report"].as_array())
        .map(|r| r[0].clone())
        .unwrap_or_else(|| body.clone());
    assert_eq!(
        (
            report["inserted"].clone(),
            report["updated"].clone(),
            report["unchanged"].clone()
        ),
        (json!(1), json!(1), json!(1)),
        "{body}"
    );
    let list = get(d, "/api/tables/Gangs/rows").await;
    assert_eq!(
        list["rows"],
        json!([
            [["knights"], "Knights"],
            [["mages"], "Mages"],
            [["thieves"], "Guild of Thieves"]
        ])
    );

    // the Deleter: gangs are named, not numbered, so they take no range; all of them do
    let (status, body) = send(
        d,
        "POST",
        "/api/tools/delete",
        Some(json!({"table": "Gangs", "range": {"table": "Gangs", "from": 1, "to": 9}})),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body["error"].as_str().unwrap().contains("not numbered"),
        "{body}"
    );
    let (status, body) = send(
        d,
        "POST",
        "/api/tools/delete",
        Some(json!({"table": "BankBooks", "all": true, "dry_run": true})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["report"]["deleted"], 3);
    assert_eq!(records(d, "WCCBANKS").len(), 3, "a preview deletes nothing");
    let (_, body) = send(
        d,
        "POST",
        "/api/tools/delete",
        Some(json!({"table": "BankBooks", "all": true})),
    )
    .await;
    assert_eq!(body["report"]["deleted"], 3, "{body}");
    assert!(records(d, "WCCBANKS").is_empty());
}

// ---------------------------------------------------------------------------------------
// a game's own files

/// A Btrieve 6 file of `records` with `table`'s stock keys, built on wbtrv32's test file.
fn dat(table: daydream_wcc::tables::Table, records: &[Vec<u8>]) -> Vec<u8> {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../daydream-wcc/tests/fixtures/btrieve/MBBSEMU.DAT");
    let mut file = OpenOptions::new().open(&fixture).unwrap();
    let len = daydream_nmr::schema::layout_of(table, LayoutSet::Dos).len;
    file.header.record_length = len as u16;
    // the stock files' page size
    file.header.page_length = 4096;
    let keys: Vec<daydream_wcc::btrieve::Key> = stock_keys(table, LayoutSet::Dos)
        .into_iter()
        .map(|segs| daydream_wcc::btrieve::Key {
            number: segs[0].0,
            segments: segs
                .iter()
                .enumerate()
                .map(
                    |(i, &(number, attributes, data_type, offset, length))| KeyDef {
                        number,
                        segment: i as u16,
                        attributes: KeyAttributes(attributes),
                        data_type: KeyDataType::from_code(data_type),
                        offset,
                        length,
                        null_value: 0,
                        acs_name: None,
                        acs: None,
                    },
                )
                .collect(),
        })
        .collect();
    file.header.key_count = keys.len() as u16;
    file.keys = keys;
    file.acs.clear();
    file.default_acs = None;
    build(&file, records, 0).unwrap()
}

/// The records of a Btrieve file, in its order, after its indexes check out.
fn dat_records(path: &Path) -> Vec<Vec<u8>> {
    let mut file = OpenOptions::new().open(path).unwrap();
    file.verify_indexes().unwrap();
    let mut out = Vec::new();
    let mut cursor = file.records();
    while let Some(r) = cursor.next_record() {
        out.push(r.unwrap().data.to_vec());
    }
    out
}

/// A machine with the player files of [`world`] (with `books` for WCCBANKS) in two games: a
/// Btrieve one, `bbs/WGSERV`, and an MBBSEmu one in `.db` files, `emu`.
struct Machine {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    workspace: PathBuf,
}

impl Machine {
    fn new(books: &[Vec<u8>]) -> Self {
        use daydream_wcc::tables::Table;
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("games");
        let wg = root.join("bbs").join("WGSERV");
        let emu = root.join("emu");
        std::fs::create_dir_all(&wg).unwrap();
        std::fs::create_dir_all(&emu).unwrap();
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../daydream-wcc/tests/fixtures/btrieve/MBBSEMU.DAT");
        std::fs::copy(&fixture, wg.join("WCCITEMS.DAT")).unwrap();
        std::fs::copy(&fixture, emu.join("WCCITEMS.DAT")).unwrap();
        WbtrvDb::convert(&fixture, &emu.join("WCCITEMS.DB")).unwrap();
        std::fs::write(emu.join("appsettings.json"), "{}").unwrap();
        for (table, rs) in world(LayoutSet::Dos) {
            let rs = if table == Table::BankBooks {
                books.to_vec()
            } else {
                rs
            };
            let stem = stem(table, LayoutSet::Dos);
            std::fs::write(wg.join(format!("{stem}.DAT")), dat(table, &rs)).unwrap();
            std::fs::write(emu.join(format!("{stem}.DAT")), dat(table, &rs)).unwrap();
            WbtrvDb::convert(
                &emu.join(format!("{stem}.DAT")),
                &emu.join(format!("{stem}.DB")),
            )
            .unwrap();
        }
        let workspace = tmp.path().join("workspace");
        Machine {
            _tmp: tmp,
            root,
            workspace,
        }
    }

    fn router(&self) -> axum::Router {
        daydream_server::router_with(
            None,
            Options {
                games: Config {
                    workspace: Some(self.workspace.clone()),
                    search: vec![self.root.clone()],
                    default_search: false,
                    ..Config::default()
                },
                ..Options::default()
            },
        )
    }

    /// The game's folder: `wcc` the Btrieve game's, `db` the MBBSEmu one's.
    fn folder(&self, kind: &str) -> PathBuf {
        let rel = if kind == "wcc" { "bbs/WGSERV" } else { "emu" };
        std::fs::canonicalize(self.root.join(rel)).unwrap()
    }

    /// The game's records of `stem`, in its order.
    fn records(&self, kind: &str, stem: &str) -> Vec<Vec<u8>> {
        if kind == "wcc" {
            dat_records(&self.folder(kind).join(format!("{stem}.DAT")))
        } else {
            WbtrvDb::open_read_only(&self.folder(kind).join(format!("{stem}.DB")))
                .unwrap()
                .records()
                .unwrap()
                .into_iter()
                .map(|(_, r)| r)
                .collect()
        }
    }

    /// The game playing on: `change` gets its bank books, and they are written back as the
    /// game writes them.
    fn game_banks(&self, kind: &str, change: impl FnOnce(&mut Vec<Vec<u8>>)) {
        let mut rs = self.records(kind, "WCCBANKS");
        let before = rs.clone();
        change(&mut rs);
        if kind == "wcc" {
            let path = self.folder(kind).join("WCCBANKS.DAT");
            std::fs::write(path, dat(daydream_wcc::tables::Table::BankBooks, &rs)).unwrap();
        } else {
            let mut db = WbtrvDb::open(&self.folder(kind).join("WCCBANKS.DB")).unwrap();
            db.track(false);
            let ids: Vec<i64> = db
                .records()
                .unwrap()
                .into_iter()
                .map(|(id, _)| id)
                .collect();
            for ((id, was), now) in ids.iter().zip(&before).zip(&rs) {
                if was != now {
                    db.update(*id, now).unwrap();
                }
            }
        }
    }
}

async fn publish_ends(app: &axum::Router) -> Value {
    for _ in 0..200 {
        let (status, job) = call(app, "GET", "/api/publish/job", None).await;
        assert_eq!(status, StatusCode::OK, "{job}");
        if job["state"] != "running" {
            return job;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
    panic!("the publish did not end");
}

/// Opens the game of `kind` on `m`: its working copy's folder.
async fn open(app: &axum::Router, kind: &str) -> PathBuf {
    let (_, list) = call(app, "GET", "/api/games", None).await;
    let g = list["games"]
        .as_array()
        .unwrap()
        .iter()
        .find(|g| g["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} game: {list}"))
        .clone();
    let (status, body) = call(app, "POST", "/api/games/open", Some(json!({"id": g["id"]}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    PathBuf::from(body["current"]["realm_dir"].as_str().unwrap())
}

async fn publish_now(app: &axum::Router) -> Value {
    let (status, job) = call(app, "POST", "/api/publish", Some(json!({"way": "now"}))).await;
    assert_eq!(status, StatusCode::OK, "{job}");
    let job = publish_ends(app).await;
    assert_eq!(job["state"], "done", "{job}");
    job
}

fn books_of(rs: &[Vec<u8>]) -> Vec<(String, u32, u32, u32)> {
    let l = &layout::BANKBOOK;
    rs.iter()
        .map(|r| {
            (
                text_of(l, r, "userid"),
                get_u32(l, r, "bank"),
                get_u32(l, r, "balance"),
                get_u32(l, r, "loan"),
            )
        })
        .collect()
}

async fn gangs_and_bank_books_are_published(kind: &str) {
    use daydream_wcc::tables::Table;
    let books = world(LayoutSet::Dos)
        .into_iter()
        .find(|(t, _)| *t == Table::BankBooks)
        .unwrap()
        .1;
    let m = Machine::new(&books);
    let app = m.router();
    let copy = open(&app, kind).await;

    // the game's players, as the Players place reads them
    let (_, gangs) = call(&app, "GET", "/api/tables/Gangs/rows?columns=Leader", None).await;
    assert_eq!(
        gangs["rows"],
        json!([
            [["knights"], "Knights", [""]],
            [["thieves"], "Thieves Guild", ["Ann"]]
        ]),
        "{gangs}"
    );
    let (_, list) = call(
        &app,
        "GET",
        "/api/tables/BankBooks/rows?columns=Amount",
        None,
    )
    .await;
    assert_eq!(list["rows"][1], json!([["Ann", 3], null, [3e9]]), "{list}");

    // edits: a gang renamed and a new one, a loan forgiven, a book added and one deleted
    for (method, uri, body) in [
        (
            "PUT",
            row_uri("Gangs", json!(["thieves"])),
            json!({"values": {"Display Name": "Night Hands"}}),
        ),
        (
            "POST",
            "/api/tables/Gangs/row".to_string(),
            json!({"values": {"KeyName": "rogues", "Display Name": "Rogues", "Leader": "Cy"}}),
        ),
        (
            "PUT",
            row_uri("BankBooks", json!(["Ann", 3])),
            json!({"values": {"Loan": 0}}),
        ),
        (
            "POST",
            "/api/tables/BankBooks/row".to_string(),
            json!({"values": {"BBS Name": "Cy", "Shop #": 2, "Amount": 75}}),
        ),
        (
            "DELETE",
            row_uri("BankBooks", json!(["Bob", 1])),
            Value::Null,
        ),
    ] {
        let body = (!body.is_null()).then_some(body);
        let (status, report) = call(&app, method, &uri, body).await;
        assert!(status.is_success(), "{method} {uri}: {status} {report}");
    }

    // players go in with the game stopped: the update file holds none of them
    let (_, plan) = call(&app, "GET", "/api/publish", None).await;
    assert_eq!(plan["changes"], 5, "{plan}");
    let now = plan["ways"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == "now")
        .unwrap();
    assert_eq!(now["ready"], true, "{plan}");
    let realm = daydream_store::Realm::open(&copy).unwrap();
    let mut why: Vec<String> = daydream_store::changes::list(&realm)
        .unwrap()
        .changes
        .iter()
        .map(|c| daydream_store::update::carries(c, LayoutSet::Dos).unwrap_err())
        .collect();
    why.sort();
    why.dedup();
    assert_eq!(
        why,
        [
            "the update file holds no bank books",
            "the update file holds no gangs"
        ]
    );

    // meanwhile the game plays: Ann's balance at bank 3 grows (the loan edit still goes in)
    m.game_banks(kind, |rs| {
        put(
            &layout::BANKBOOK,
            &mut rs[1],
            "balance",
            &3_000_000_123u32.to_le_bytes(),
        );
    });

    let job = publish_now(&app).await;
    assert_eq!(job["skipped"], json!([]), "{job}");

    let gl = &layout::GANG;
    let gangs = m.records(kind, "WCCGANGS");
    let mut names: Vec<(String, String, String)> = gangs
        .iter()
        .map(|r| {
            (
                text_of(gl, r, "key"),
                text_of(gl, r, "name"),
                text_of(gl, r, "leader"),
            )
        })
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            ("knights".into(), "Knights".into(), "".into()),
            ("rogues".into(), "Rogues".into(), "Cy".into()),
            ("thieves".into(), "Night Hands".into(), "Ann".into()),
        ]
    );
    // what no column shows came through as the game had it
    let thieves = gangs
        .iter()
        .find(|r| text_of(gl, r, "key") == "thieves")
        .unwrap();
    assert_eq!(get_u32(gl, thieves, "flags"), 0x0102_0304);

    let mut books = books_of(&m.records(kind, "WCCBANKS"));
    books.sort();
    assert_eq!(
        books,
        [
            ("Ann".into(), 1, 500, 0),
            // the loan forgiven, onto the balance the game has now
            ("Ann".into(), 3, 3_000_000_123, 0),
            ("Cy".into(), 2, 75, 0),
        ],
        "{job}"
    );
    let (_, changes) = call(&app, "GET", "/api/changes", None).await;
    assert_eq!(changes["changes"], json!([]), "{changes}");
}

#[tokio::test]
async fn a_btrieve_games_gangs_and_bank_books_are_published_into_its_files() {
    gangs_and_bank_books_are_published("wcc").await;
}

#[tokio::test]
async fn an_mbbsemu_games_gangs_and_bank_books_are_published_into_its_files() {
    gangs_and_bank_books_are_published("db").await;
}

/// Two books of one user at one bank, which the game's file allows: the one edited is found
/// by its bytes, so if play changed it meanwhile the edit waits, said in the editors' words.
async fn a_book_the_game_holds_twice_is_matched_by_its_bytes(kind: &str) {
    let set = LayoutSet::Dos;
    let m = Machine::new(&[
        book(set, "Ann", 3, 10, 5),
        book(set, "Ann", 3, 20, 6),
        book(set, "Bob", 1, 7, 0),
    ]);
    let app = m.router();
    open(&app, kind).await;
    // the editors see the first of them, as NMR does
    let (status, report) = call(
        &app,
        "PUT",
        &row_uri("BankBooks", json!(["Ann", 3])),
        Some(json!({"values": {"Loan": 0}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{report}");
    m.game_banks(kind, |rs| {
        put(
            &layout::BANKBOOK,
            &mut rs[0],
            "balance",
            &11u32.to_le_bytes(),
        );
    });
    let job = publish_now(&app).await;
    assert_eq!(
        job["skipped"],
        json!([
            "bank book of Ann at bank 3: the game changed it meanwhile, so the edit was not written"
        ]),
        "{job}"
    );
    assert_eq!(
        books_of(&m.records(kind, "WCCBANKS")),
        [
            ("Ann".into(), 3, 11, 5),
            ("Ann".into(), 3, 20, 6),
            ("Bob".into(), 1, 7, 0)
        ]
    );
    let (_, changes) = call(&app, "GET", "/api/changes", None).await;
    assert_eq!(
        changes["changes"].as_array().unwrap().len(),
        1,
        "kept: {changes}"
    );
}

#[tokio::test]
async fn a_btrieve_games_doubled_bank_book_is_matched_by_its_bytes() {
    a_book_the_game_holds_twice_is_matched_by_its_bytes("wcc").await;
}

#[tokio::test]
async fn an_mbbsemu_games_doubled_bank_book_is_matched_by_its_bytes() {
    a_book_the_game_holds_twice_is_matched_by_its_bytes("db").await;
}
