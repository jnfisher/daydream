//! silvermere's characters read back into a realm's users (WCCUSERS), and a realm read from
//! a running silvermere's SQLite file.

use daydream_silvermere::db::{Db, TryAcquire, WriterGuard};
use daydream_silvermere::{ExportOptions, ImportOptions, export, import};
use daydream_store::{Metadata, Realm, WbtrvDb};
use daydream_types::ids::{AccountId, ItemNo, SpellNo};
use daydream_types::records::{Character, LayoutSet};
use daydream_wcc::decode::{LegacyClock, PlayerRecord, Record, to_character};

use crate::support::{database, random_realm};

/// A realm of random world records and an empty WCCUSERS, as a working copy laid out from
/// the stock files has.
fn realm_with_users(dir: &std::path::Path) {
    random_realm(dir, LayoutSet::Dos, 3, 5);
    let len = PlayerRecord::layout(LayoutSet::Dos).len;
    WbtrvDb::create(
        &dir.join("WCCUSERS.db"),
        Metadata {
            record_length: len,
            physical_record_length: len,
            page_length: 4096,
            variable_length_records: false,
            version: 4,
        },
        Vec::new(),
    )
    .unwrap();
}

fn clock() -> LegacyClock {
    LegacyClock::new(jiff::tz::TimeZone::UTC, jiff::Timestamp::now())
}

/// A character with something in most of its parts: spells, inventory, keys, abilities.
fn character(userid: &str, first: &str, level: u16) -> Character {
    let blank = PlayerRecord::decode_as(
        &vec![0; PlayerRecord::layout(LayoutSet::Dos).len],
        LayoutSet::Dos,
    )
    .unwrap();
    let mut c = to_character(&blank, &clock()).unwrap();
    c.userid = userid.into();
    c.firstname = first.into();
    c.lastname = "Tester".into();
    c.title = "Apprentice".into();
    c.level = level;
    c.exp = 1234;
    c.hp = 55;
    c.maxhp = 60;
    c.mana = 10;
    c.ninvslots = 100;
    c.items[0] = ItemNo(12);
    c.itemuses[0] = 3;
    c.keys[1] = ItemNo(40);
    c.spellbook[2] = SpellNo(7);
    c.spells[0] = SpellNo(9);
    c.spellrnds[0] = 4;
    c.coins.gold = 25;
    c.gang = "Rats".into();
    // midnight: the record keeps a date and no time
    c.lastdate = 1_700_006_400;
    c
}

/// The realm's users, as characters, by userid.
fn users(dir: &std::path::Path) -> Vec<Character> {
    let db = WbtrvDb::open_read_only(&dir.join("WCCUSERS.db")).unwrap();
    let mut out: Vec<Character> = db
        .records()
        .unwrap()
        .into_iter()
        .map(|(_, b)| {
            to_character(
                &PlayerRecord::decode_as(&b, LayoutSet::Dos).unwrap(),
                &clock(),
            )
            .unwrap()
        })
        .collect();
    out.sort_by(|a, b| a.userid.cmp(&b.userid));
    out
}

async fn with_characters(url: &str, realm: &Realm) -> Vec<Character> {
    export(realm, url, &ExportOptions::default()).await.unwrap();
    let db = Db::connect(url).await.unwrap();
    let mut made = Vec::new();
    for (i, c) in [character("john", "John", 1), character("ada", "Ada", 70)]
        .into_iter()
        .enumerate()
    {
        let account: i64 = sqlx::query_scalar(
            "INSERT INTO accounts (username, password_hash, created) \
             VALUES ($1, '', '2026-01-01T00:00:00Z') RETURNING id",
        )
        .bind(&c.userid)
        .fetch_one(&db.pool())
        .await
        .unwrap();
        db.characters()
            .insert(AccountId(account), &c)
            .await
            .unwrap_or_else(|e| panic!("character {i}: {e}"));
        made.push(c);
    }
    db.close().await;
    // as silvermere holds them
    let db = Db::connect(url).await.unwrap();
    let mut back: Vec<Character> = db
        .characters()
        .all()
        .await
        .unwrap()
        .into_iter()
        .map(|r| r.character)
        .collect();
    db.close().await;
    back.sort_by(|a, b| a.userid.cmp(&b.userid));
    assert_eq!(back.len(), made.len());
    back
}

#[tokio::test]
async fn characters_come_back_as_users_when_asked() {
    let dir = tempfile::tempdir().unwrap();
    realm_with_users(dir.path());
    let realm = Realm::open(dir.path()).unwrap();
    let url_db = database(false).await;
    let url = url_db.url.clone();
    let theirs = with_characters(&url, &realm).await;

    // not asked: the users are left alone
    let r = import(&realm, &url, &ImportOptions::default())
        .await
        .unwrap();
    assert!(r.iter().all(|t| t.table != "characters"));
    assert!(users(dir.path()).is_empty());

    let with = ImportOptions {
        users: true,
        ..ImportOptions::default()
    };
    let r = import(&realm, &url, &with).await.unwrap();
    let t = r.iter().find(|t| t.table == "characters").unwrap();
    assert_eq!((t.inserted, t.updated, t.deleted), (2, 0, 0));
    assert_eq!(users(dir.path()), theirs);

    // again: nothing to change
    let r = import(&realm, &url, &with).await.unwrap();
    let t = r.iter().find(|t| t.table == "characters").unwrap();
    assert_eq!((t.inserted, t.updated, t.unchanged), (0, 0, 2));
}

/// A running silvermere (its writer guard held) on a SQLite file is read from a copy.
#[tokio::test]
async fn a_running_silvermere_is_read_from_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    realm_with_users(dir.path());
    let realm = Realm::open(dir.path()).unwrap();
    let url_db = database(false).await;
    let url = url_db.url.clone();
    let theirs = with_characters(&url, &realm).await;
    let held = match WriterGuard::try_acquire(&url).await.unwrap() {
        TryAcquire::Taken(g) => g,
        TryAcquire::Held(h) => panic!("held: {h}"),
    };
    let fresh = tempfile::tempdir().unwrap();
    realm_with_users(fresh.path());
    let into = Realm::open(fresh.path()).unwrap();
    let with = ImportOptions {
        users: true,
        ..ImportOptions::default()
    };
    import(&into, &url, &with).await.unwrap();
    assert_eq!(users(fresh.path()), theirs);
    // the guard is still silvermere's
    assert!(matches!(
        WriterGuard::try_acquire(&url).await.unwrap(),
        TryAcquire::Held(_)
    ));
    held.release().await;
}
