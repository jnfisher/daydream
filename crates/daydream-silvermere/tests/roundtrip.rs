//! A realm through silvermere's database and back, on random records: every byte of every
//! world table, on SQLite and (with `DAYDREAM_POSTGRES_URL`) PostgreSQL.

use daydream_silvermere::{
    Error, ExportOptions, ImportOptions, State, TableReport, export, import, info,
};
use daydream_store::{Realm, WbtrvDb};
use daydream_types::records::LayoutSet;

use crate::support::{
    WORLD, backends, contents, database, empty_realm, random_realm, records, stem,
};

fn quiet(reports: &[TableReport]) -> String {
    reports
        .iter()
        .map(|r| {
            format!(
                "{} +{} ~{} ={} -{}",
                r.table, r.inserted, r.updated, r.unchanged, r.deleted
            )
        })
        .collect::<Vec<_>>()
        .join(", ")
}

async fn out_and_back(set: LayoutSet, postgres: bool) {
    let src = tempfile::tempdir().unwrap();
    random_realm(src.path(), set, 30, 7);
    let before = records(src.path());
    let url_db = database(postgres).await;
    let url = url_db.url.clone();
    let realm = Realm::open(src.path()).unwrap();
    let r = export(&realm, &url, &ExportOptions::default())
        .await
        .unwrap();
    assert_eq!(r.len(), 10, "{}", quiet(&r));
    for t in &r {
        assert_eq!((t.inserted, t.deleted), (30, 0), "{}", quiet(&r));
    }

    // out again: every row is already silvermere's, junk and all
    let dry = ExportOptions {
        dry_run: true,
        ..ExportOptions::default()
    };
    let again = export(&realm, &url, &dry).await.unwrap();
    for t in &again {
        assert_eq!(
            (t.inserted, t.updated, t.unchanged),
            (0, 0, 30),
            "{}",
            quiet(&again)
        );
    }

    // back into the realm it came from: nothing changes
    let back = import(&realm, &url, &ImportOptions::default())
        .await
        .unwrap();
    for t in &back {
        assert_eq!(t.unchanged, 30, "{}", quiet(&back));
    }
    assert_eq!(records(src.path()), before);

    // into an empty realm: every record, byte for byte, from the bytes kept beside the rows
    let dest = tempfile::tempdir().unwrap();
    empty_realm(dest.path(), set);
    let empty = Realm::open(dest.path()).unwrap();
    let r = import(&empty, &url, &ImportOptions::default())
        .await
        .unwrap();
    for t in &r {
        assert_eq!(t.inserted, 30, "{}", quiet(&r));
    }
    assert_eq!(contents(dest.path()), contents(src.path()));
}

#[tokio::test]
async fn a_realm_comes_back_byte_for_byte() {
    for pg in backends() {
        out_and_back(LayoutSet::Dos, pg).await;
    }
}

#[tokio::test]
async fn a_worldgroup_realm_comes_back_byte_for_byte() {
    for pg in backends() {
        out_and_back(LayoutSet::Worldgroup, pg).await;
    }
}

/// `records` with the bytes no member of `set`'s layouts covers (alignment padding) zero.
fn without_padding(
    mut files: Vec<(String, Vec<Vec<u8>>)>,
    set: LayoutSet,
) -> Vec<(String, Vec<Vec<u8>>)> {
    use daydream_wcc::decode::*;
    use daydream_wcc::tables::Table;
    for (stem_, recs) in &mut files {
        let table = WORLD
            .into_iter()
            .find(|t| stem(*t, set) == stem_.as_str())
            .unwrap();
        let layout = match table {
            Table::Rooms => RoomRecord::layout(set),
            Table::Items => ItemRecord::layout(set),
            Table::Monsters => MonsterRecord::layout(set),
            Table::Spells => SpellRecord::layout(set),
            Table::Classes => ClassRecord::layout(set),
            Table::Races => RaceRecord::layout(set),
            Table::Shops => ShopRecord::layout(set),
            Table::Messages => MudmsgRecord::layout(set),
            Table::TextBlocks => TextblkRecord::layout(set),
            Table::Actions => ActionRecord::layout(set),
            t => panic!("{t:?}"),
        };
        for r in recs.iter_mut() {
            for f in layout.fields.iter().filter(|f| f.name.starts_with("pad_")) {
                let end = (f.offset + f.size).min(r.len());
                if f.offset < end {
                    r[f.offset..end].fill(0);
                }
            }
        }
        recs.sort();
    }
    files
}

/// A Worldgroup 3 realm exported into silvermere opens again in a realm of the DOS layout
/// (the working copy Daydream builds from the DOS stock), and every member comes across:
/// back through silvermere into a Worldgroup realm, only the alignment padding differs.
#[tokio::test]
async fn a_worldgroup_realm_comes_back_into_a_dos_realm() {
    for pg in backends() {
        let src = tempfile::tempdir().unwrap();
        random_realm(src.path(), LayoutSet::Worldgroup, 30, 5);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        export(
            &Realm::open(src.path()).unwrap(),
            &url,
            &ExportOptions::default(),
        )
        .await
        .unwrap();

        // an export from before the layout sets were kept is read the same way
        let legacy_db = database(pg).await;
        let legacy = legacy_db.url.clone();
        export(
            &Realm::open(src.path()).unwrap(),
            &legacy,
            &ExportOptions::default(),
        )
        .await
        .unwrap();
        sqlx::any::install_default_drivers();
        let pool = sqlx::AnyPool::connect(&legacy).await.unwrap();
        sqlx::query("DELETE FROM daydream_records WHERE kind = 'daydream:layouts'")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        let old = tempfile::tempdir().unwrap();
        empty_realm(old.path(), LayoutSet::Dos);
        import(
            &Realm::open(old.path()).unwrap(),
            &legacy,
            &ImportOptions::default(),
        )
        .await
        .unwrap();

        let dos = tempfile::tempdir().unwrap();
        empty_realm(dos.path(), LayoutSet::Dos);
        let r = import(
            &Realm::open(dos.path()).unwrap(),
            &url,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(r.len(), 10, "{}", quiet(&r));
        for t in &r {
            assert_eq!(t.inserted, 30, "{}", quiet(&r));
        }
        // read again from the same database: nothing to change
        let again = import(
            &Realm::open(dos.path()).unwrap(),
            &url,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        for t in &again {
            assert_eq!(t.unchanged, 30, "{}", quiet(&again));
        }

        assert_eq!(contents(old.path()), contents(dos.path()));

        // and from the DOS realm, through silvermere, into a Worldgroup one
        let url2_db = database(pg).await;
        let url2 = url2_db.url.clone();
        export(
            &Realm::open(dos.path()).unwrap(),
            &url2,
            &ExportOptions::default(),
        )
        .await
        .unwrap();
        let wg = tempfile::tempdir().unwrap();
        empty_realm(wg.path(), LayoutSet::Worldgroup);
        import(
            &Realm::open(wg.path()).unwrap(),
            &url2,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        assert_eq!(
            without_padding(contents(wg.path()), LayoutSet::Worldgroup),
            without_padding(contents(src.path()), LayoutSet::Worldgroup)
        );
    }
}

/// Without the kept bytes, what silvermere stores still comes back: the realm rebuilt from
/// the rows alone writes the same rows.
#[tokio::test]
async fn without_the_bytes_every_stored_value_comes_back() {
    for pg in backends() {
        let src = tempfile::tempdir().unwrap();
        random_realm(src.path(), LayoutSet::Dos, 20, 11);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        let opts = ExportOptions {
            raw: false,
            ..ExportOptions::default()
        };
        export(&Realm::open(src.path()).unwrap(), &url, &opts)
            .await
            .unwrap();
        let info = info(&url).await.unwrap();
        assert!(!info.raw);
        assert!(info.tables.iter().all(|(_, n)| *n == 20), "{info:?}");

        let dest = tempfile::tempdir().unwrap();
        empty_realm(dest.path(), LayoutSet::Dos);
        let rebuilt = Realm::open(dest.path()).unwrap();
        import(&rebuilt, &url, &ImportOptions::default())
            .await
            .unwrap();
        // a second database, from the rebuilt realm: the same rows
        let url2_db = database(pg).await;
        let url2 = url2_db.url.clone();
        export(&rebuilt, &url2, &opts).await.unwrap();
        // the rebuilt realm, exported and imported once more, is stable
        let again = import(&rebuilt, &url2, &ImportOptions::default())
            .await
            .unwrap();
        for t in &again {
            assert_eq!(t.unchanged, 20, "{}", quiet(&again));
        }
        // and the first realm, every byte there, finds the second database's rows to be
        // its own: every value silvermere stores came back
        let r = import(
            &Realm::open(src.path()).unwrap(),
            &url2,
            &ImportOptions::default(),
        )
        .await
        .unwrap();
        for t in &r {
            assert_eq!(t.unchanged, 20, "{}", quiet(&r));
        }
    }
}

/// A change made in silvermere changes only that member's bytes.
#[tokio::test]
async fn an_edit_in_silvermere_changes_only_its_bytes() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 10, 3);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        let realm = Realm::open(dir.path()).unwrap();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        let before = records(dir.path());

        sqlx::any::install_default_drivers();
        let pool = sqlx::AnyPool::connect(&url).await.unwrap();
        sqlx::query("UPDATE items SET name = 'Daydream sword', cost = 1234 WHERE number = 4")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query("DELETE FROM spells WHERE number = 2")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;

        let r = import(&realm, &url, &ImportOptions::default())
            .await
            .unwrap();
        let items = r.iter().find(|t| t.table == "items").unwrap();
        assert_eq!((items.updated, items.unchanged), (1, 9));
        let spells = r.iter().find(|t| t.table == "spells").unwrap();
        assert_eq!((spells.deleted, spells.unchanged), (1, 9));

        let after = records(dir.path());
        let file = |recs: &[(String, crate::support::Records)], s: &str| {
            recs.iter().find(|(stem, _)| stem == s).unwrap().1.clone()
        };
        let (old, new) = (file(&before, "WCCITEMS"), file(&after, "WCCITEMS"));
        let layout = daydream_types::records::layout::ITEM;
        let name = layout.field("name").unwrap();
        let cost = layout.field("cost").unwrap();
        for ((_, a), (_, b)) in old.iter().zip(&new) {
            if a == b {
                continue;
            }
            assert_eq!(i32::from_le_bytes(a[..4].try_into().unwrap()), 4);
            for (at, (x, y)) in a.iter().zip(b).enumerate() {
                if x != y {
                    let in_name = (name.offset..name.offset + name.size).contains(&at);
                    let in_cost = (cost.offset..cost.offset + cost.size).contains(&at);
                    assert!(in_name || in_cost, "byte {at:#x} changed");
                }
            }
            assert_eq!(&b[name.offset..name.offset + 15], b"Daydream sword\0");
            assert_eq!(&b[cost.offset..cost.offset + 2], &1234u16.to_le_bytes());
        }
        assert_eq!(file(&after, "WCCSPELS").len(), 9);
    }
}

/// An export deletes the rows the realm no longer has; their state and bytes go with them.
#[tokio::test]
async fn deleted_records_leave_silvermere_too() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 6, 5);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        let realm = Realm::open(dir.path()).unwrap();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        let path = dir.path().join(format!(
            "{}.db",
            stem(daydream_wcc::tables::Table::Rooms, LayoutSet::Dos)
        ));
        let mut rooms = WbtrvDb::open(&path).unwrap();
        let first = rooms.records().unwrap()[0].0;
        rooms.delete(first).unwrap();
        drop(rooms);

        let dry = ExportOptions {
            dry_run: true,
            ..ExportOptions::default()
        };
        let r = export(&realm, &url, &dry).await.unwrap();
        assert_eq!(r[0].deleted, 1);
        assert_eq!(info(&url).await.unwrap().tables[0], ("rooms", 6));
        let r = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        assert_eq!(
            (r[0].table, r[0].deleted, r[0].updated, r[0].unchanged),
            ("rooms", 1, 0, 5)
        );
        assert_eq!(info(&url).await.unwrap().tables[0], ("rooms", 5));
        let back = import(&realm, &url, &ImportOptions::default())
            .await
            .unwrap();
        assert!(
            back.iter().all(|t| t.inserted + t.updated + t.deleted == 0),
            "{}",
            quiet(&back)
        );
    }
}

/// Live state silvermere has is kept unless the export resets it.
#[tokio::test]
async fn live_state_is_kept_unless_reset() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 4, 9);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        let realm = Realm::open(dir.path()).unwrap();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        sqlx::any::install_default_drivers();
        let pool = sqlx::AnyPool::connect(&url).await.unwrap();
        sqlx::query("UPDATE room_state SET copper = 777")
            .execute(&pool)
            .await
            .unwrap();
        let copper = || async {
            let n: i64 = sqlx::query_scalar("SELECT MIN(copper) FROM room_state")
                .fetch_one(&pool)
                .await
                .unwrap();
            n
        };
        // the state silvermere keeps is no change to report
        let dry = ExportOptions {
            dry_run: true,
            ..ExportOptions::default()
        };
        let r = export(&realm, &url, &dry).await.unwrap();
        assert!(r.iter().all(|t| t.updated == 0), "{}", quiet(&r));
        let r = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        assert!(r.iter().all(|t| t.updated == 0), "{}", quiet(&r));
        assert_eq!(copper().await, 777);
        // but a reset is: it rewrites the rooms' state
        let r = export(
            &realm,
            &url,
            &ExportOptions {
                state: State::Reset,
                dry_run: true,
                ..ExportOptions::default()
            },
        )
        .await
        .unwrap();
        assert_eq!(r[0].updated, 4, "{}", quiet(&r));
        let reset = ExportOptions {
            state: State::Reset,
            ..ExportOptions::default()
        };
        export(&realm, &url, &reset).await.unwrap();
        assert_ne!(copper().await, 777);
        pool.close().await;
    }
}

/// A monster's `Active` edited in the realm reaches silvermere, though silvermere keeps its
/// own live state for the rest: a copy that came with another monster's count, stuck at its
/// Game Limit, is put right from the editor.
#[tokio::test]
async fn an_edited_active_count_is_written() {
    use daydream_wcc::decode::{MonsterRecord, Record};
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 4, 21);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        let realm = Realm::open(dir.path()).unwrap();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        // silvermere's world is the realm's from here, as after a publish
        daydream_store::journal::establish(dir.path(), &[]).unwrap();
        sqlx::any::install_default_drivers();
        let pool = sqlx::AnyPool::connect(&url).await.unwrap();
        sqlx::query("UPDATE monster_state SET curalive = 9")
            .execute(&pool)
            .await
            .unwrap();
        // the realm sets one monster's Active to 0
        let path = dir.path().join(format!(
            "{}.db",
            stem(daydream_wcc::tables::Table::Monsters, LayoutSet::Dos)
        ));
        let mut db = WbtrvDb::open(&path).unwrap();
        let (id, bytes) = db.records().unwrap().into_iter().next().unwrap();
        let mut m = MonsterRecord::decode(&bytes).unwrap();
        m.curalive = 0;
        let number = i64::from(m.number);
        let mut out = bytes.clone();
        let enc = m.encode();
        out[..enc.len()].copy_from_slice(&enc);
        db.update(id, &out).unwrap();
        drop(db);
        let realm = Realm::open(dir.path()).unwrap();
        let r = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        let mons = r.iter().find(|t| t.table == "monsters").unwrap();
        assert_eq!((mons.updated, mons.state_written), (1, 1), "{}", quiet(&r));
        let alive: Vec<(i64, i64)> =
            sqlx::query_as("SELECT monster_id, curalive FROM monster_state ORDER BY monster_id")
                .fetch_all(&pool)
                .await
                .unwrap();
        for (n, cur) in alive {
            assert_eq!(cur, if n == number { 0 } else { 9 }, "monster {n}");
        }
        // written once: the next export keeps silvermere's count again
        daydream_store::journal::establish(dir.path(), &[]).unwrap();
        sqlx::query("UPDATE monster_state SET curalive = 3")
            .execute(&pool)
            .await
            .unwrap();
        let r = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        assert!(r.iter().all(|t| t.updated == 0), "{}", quiet(&r));
        let kept: i64 = sqlx::query_scalar("SELECT MIN(curalive) FROM monster_state")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(kept, 3);
        pool.close().await;
    }
}

/// A kept shop keeps the live stock of the slots that still sell the same item; a slot
/// whose item changed in the realm (an item added to the shop) takes the realm's quantity,
/// or the new item would never be in stock.
#[tokio::test]
async fn a_shop_slot_with_a_new_item_takes_the_realms_stock() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 4, 13);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        let realm = Realm::open(dir.path()).unwrap();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        sqlx::any::install_default_drivers();
        let pool = sqlx::AnyPool::connect(&url).await.unwrap();
        let qty = || async {
            let rows: Vec<(i64, i64, i64)> =
                sqlx::query_as("SELECT shop_id, slot, qty FROM shop_stock")
                    .fetch_all(&pool)
                    .await
                    .unwrap();
            rows.into_iter()
                .map(|(s, k, q)| ((s, k), q))
                .collect::<std::collections::HashMap<_, _>>()
        };
        // the realm's stock, as the first export wrote it
        let realms = qty().await;
        // the game sold and restocked: every slot now holds 50
        let slots: Vec<(i64, i64)> =
            sqlx::query_as("SELECT shop, slot FROM shop_items ORDER BY shop, slot")
                .fetch_all(&pool)
                .await
                .unwrap();
        assert!(!slots.is_empty());
        sqlx::query("DELETE FROM shop_stock")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO shop_stock (shop_id, slot, qty) SELECT shop, slot, 50 FROM shop_items",
        )
        .execute(&pool)
        .await
        .unwrap();
        // and silvermere sells something else in one slot than the realm now does
        let (shop, slot) = slots[0];
        sqlx::query("UPDATE shop_items SET item = item + 1 WHERE shop = $1 AND slot = $2")
            .bind(shop)
            .bind(slot)
            .execute(&pool)
            .await
            .unwrap();
        let r = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        let shops = r.iter().find(|t| t.table == "shops").unwrap();
        assert_eq!(shops.updated, 1, "{}", quiet(&r));
        let after = qty().await;
        for &(s, k) in &slots {
            let want = if (s, k) == (shop, slot) {
                realms.get(&(s, k)).copied().unwrap_or(0)
            } else {
                50
            };
            assert_eq!(
                after.get(&(s, k)).copied().unwrap_or(0),
                want,
                "shop {s} slot {k}"
            );
        }
        // and nothing is left to change
        let r = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        assert!(r.iter().all(|t| t.updated == 0), "{}", quiet(&r));
        pool.close().await;
    }
}

/// An export reports as changed only the rows whose content differs from silvermere's.
#[tokio::test]
async fn an_export_counts_only_what_changed() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 8, 11);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        let realm = Realm::open(dir.path()).unwrap();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        sqlx::any::install_default_drivers();
        let pool = sqlx::AnyPool::connect(&url).await.unwrap();
        sqlx::query("UPDATE items SET name = 'changed in silvermere' WHERE number = 3")
            .execute(&pool)
            .await
            .unwrap();
        pool.close().await;
        let r = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        let items = r.iter().find(|t| t.table == "items").unwrap();
        assert_eq!((items.updated, items.unchanged), (1, 7), "{}", quiet(&r));
        let r = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        assert!(r.iter().all(|t| t.updated == 0), "{}", quiet(&r));
    }
}

/// A running silvermere holds the writer guard: nothing is written, and on PostgreSQL
/// nothing is read (a SQLite file is read from a copy, `users.rs`).
#[tokio::test]
async fn a_running_silvermere_is_left_alone() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 3, 1);
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        let realm = Realm::open(dir.path()).unwrap();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        let held = match daydream_silvermere::db::WriterGuard::try_acquire(&url)
            .await
            .unwrap()
        {
            daydream_silvermere::db::TryAcquire::Taken(g) => g,
            daydream_silvermere::db::TryAcquire::Held(h) => panic!("held: {h}"),
        };
        let e = export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap_err();
        assert!(matches!(e, Error::Running { .. }), "{e}");
        let read = import(&realm, &url, &ImportOptions::default()).await;
        if pg {
            let e = read.unwrap_err();
            assert!(matches!(e, Error::Running { .. }), "{e}");
        } else {
            read.unwrap();
        }
        assert!(info(&url).await.unwrap().running.is_some());
        held.release().await;
        import(&realm, &url, &ImportOptions::default())
            .await
            .unwrap();
    }
}

/// A database that is not silvermere's is refused.
#[tokio::test]
async fn unknown_schemas_are_refused() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 2, 1);
        let realm = Realm::open(dir.path()).unwrap();
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        // nothing there to import
        let e = import(&realm, &url, &ImportOptions::default())
            .await
            .unwrap_err();
        assert!(
            matches!(e, Error::Schema { .. } | Error::NoDatabase(_)),
            "{e}"
        );
    }
}

/// Runs `sql` (statements split on `;`) on the database at `url`, as a newer silvermere's
/// migration would, and records `version` as applied.
async fn migrate_as_newer(url: &str, pg: bool, version: i64, sql: &str) {
    sqlx::any::install_default_drivers();
    let pool = sqlx::AnyPool::connect(url).await.unwrap();
    for stmt in sql.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        sqlx::query(sqlx::AssertSqlSafe(stmt.to_string()))
            .execute(&pool)
            .await
            .unwrap();
    }
    let checksum = if pg { "'\\x00'::bytea" } else { "x'00'" };
    let success = if pg { "TRUE" } else { "1" };
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "INSERT INTO _sqlx_migrations (version, description, success, checksum, \
         execution_time) VALUES ({version}, 'newer', {success}, {checksum}, 0)"
    )))
    .execute(&pool)
    .await
    .unwrap();
    pool.close().await;
}

/// silvermere 1.2.0's migrations 4 and 5 (MajorMUD Plus tables) are known: its database
/// opens with nothing to say.
#[tokio::test]
async fn silvermere_1_2_0_databases_open() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 2, 1);
        let realm = Realm::open(dir.path()).unwrap();
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        let (int, boolean) = if pg {
            ("BIGINT", "BOOLEAN NOT NULL DEFAULT FALSE")
        } else {
            ("INTEGER", "INTEGER NOT NULL DEFAULT 0")
        };
        migrate_as_newer(
            &url,
            pg,
            4,
            &format!(
                "CREATE TABLE character_descriptions (account_id {int} PRIMARY KEY \
                 REFERENCES accounts (id) ON DELETE CASCADE, text TEXT NOT NULL, \
                 approved {boolean}, updated {int} NOT NULL)"
            ),
        )
        .await;
        migrate_as_newer(
            &url,
            pg,
            5,
            "CREATE TABLE character_registries (firstname TEXT NOT NULL, age INTEGER NOT NULL \
             DEFAULT 0, updated BIGINT NOT NULL)",
        )
        .await;
        assert_eq!(info(&url).await.unwrap().note, None);
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        import(&realm, &url, &ImportOptions::default())
            .await
            .unwrap();
    }
}

/// A database a newer silvermere than Daydream knows migrated opens, with a note, while the
/// tables Daydream uses are as it knows them; a column it does not know of that every insert
/// must give stops writes, and a column it uses that is gone stops everything.
#[tokio::test]
async fn newer_schemas_open_when_they_fit() {
    for pg in backends() {
        let dir = tempfile::tempdir().unwrap();
        random_realm(dir.path(), LayoutSet::Dos, 2, 1);
        let realm = Realm::open(dir.path()).unwrap();
        let url_db = database(pg).await;
        let url = url_db.url.clone();
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        // a new table of its own, and a column with a default on one of Daydream's
        migrate_as_newer(
            &url,
            pg,
            98,
            "CREATE TABLE future_things (id INTEGER PRIMARY KEY, what TEXT NOT NULL); \
             ALTER TABLE rooms ADD COLUMN future INTEGER NOT NULL DEFAULT 0",
        )
        .await;
        let note = info(&url).await.unwrap().note.expect("a note");
        assert!(note.contains("migration 98"), "{note}");
        export(&realm, &url, &ExportOptions::default())
            .await
            .unwrap();
        import(&realm, &url, &ImportOptions::default())
            .await
            .unwrap();
        if pg {
            // a column every insert must give: read, not written
            migrate_as_newer(
                &url,
                pg,
                99,
                "ALTER TABLE rooms ADD COLUMN needed INTEGER NOT NULL DEFAULT 0; \
                 ALTER TABLE rooms ALTER COLUMN needed DROP DEFAULT",
            )
            .await;
            import(&realm, &url, &ImportOptions::default())
                .await
                .unwrap();
            let e = export(&realm, &url, &ExportOptions::default())
                .await
                .unwrap_err();
            assert!(e.to_string().contains("rooms.needed"), "{e}");
        }
        // a column Daydream uses, renamed away
        migrate_as_newer(
            &url,
            pg,
            100,
            "ALTER TABLE rooms RENAME COLUMN name TO title",
        )
        .await;
        let e = info(&url).await.unwrap_err();
        assert!(e.to_string().contains("rooms.name"), "{e}");
        let e = import(&realm, &url, &ImportOptions::default())
            .await
            .unwrap_err();
        assert!(e.to_string().contains("newer silvermere"), "{e}");
    }
}

#[test]
fn paths_become_sqlite_urls() {
    use daydream_silvermere::database_url;
    assert_eq!(
        database_url("world/silvermere.db"),
        "sqlite:world/silvermere.db"
    );
    assert_eq!(database_url("sqlite://x.db"), "sqlite://x.db");
    assert_eq!(database_url(" postgres://u@h/d "), "postgres://u@h/d");
}

/// A preview into a SQLite file not made yet: every record would be new, and no file is made.
#[tokio::test]
async fn a_preview_into_a_new_database_makes_no_file() {
    let dir = tempfile::tempdir().unwrap();
    random_realm(dir.path(), LayoutSet::Dos, 4, 3);
    let realm = Realm::open(dir.path()).unwrap();
    let file = dir.path().join("silvermere.db");
    let url = daydream_silvermere::database_url(&file.display().to_string());
    let dry = ExportOptions {
        dry_run: true,
        ..ExportOptions::default()
    };
    let r = export(&realm, &url, &dry).await.unwrap();
    assert_eq!(r.len(), 10, "{}", quiet(&r));
    for t in &r {
        assert_eq!(
            (t.inserted, t.updated, t.deleted),
            (4, 0, 0),
            "{}",
            quiet(&r)
        );
    }
    assert!(!file.exists());
}
