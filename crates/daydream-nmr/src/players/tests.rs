//! The player tables' shapes: each column reads the member it names, in both layouts, and a
//! row written through the import reads back as it was.

use daydream_store::key::{Key, Segment, ty};
use daydream_store::{Metadata, Realm, WbtrvDb};
use daydream_types::records::{Layout, LayoutSet};
use daydream_wcc::tables::Table;

use super::TABLES;
use crate::rows::{self, record_key, title_column};
use crate::schema::{self, ColumnType, NmrTable, Source, Value};

fn table(name: &str) -> &'static NmrTable {
    TABLES.iter().find(|t| t.name == name).unwrap()
}

/// `bytes` at member `name` of `r`, from its start.
fn put(layout: &Layout, r: &mut [u8], name: &str, bytes: &[u8]) {
    let f = layout.field(name).unwrap();
    assert!(bytes.len() <= f.size, "{name}");
    r[f.offset..f.offset + bytes.len()].copy_from_slice(bytes);
}

fn cell<'a>(t: &NmrTable, row: &'a [Value], column: &str) -> &'a Value {
    &row[t.columns.iter().position(|c| c.name == column).unwrap()]
}

/// Text cells up to their NUL, as the editors show them.
fn clipped(row: Vec<Value>) -> Vec<Value> {
    row.into_iter()
        .map(|v| match v {
            Value::Text(s) => Value::Text(s.split('\0').next().unwrap().to_string()),
            v => v,
        })
        .collect()
}

fn text(s: &str) -> Value {
    Value::Text(s.into())
}

/// A gang record of `layout`: Thieves, led by Ann, with numbers past what a signed member
/// holds.
fn gang(layout: &Layout) -> Vec<u8> {
    let mut r = vec![0u8; layout.len];
    put(layout, &mut r, "key", b"thieves");
    put(layout, &mut r, "name", b"Thieves Guild");
    put(layout, &mut r, "exp", &3_000_000_000u32.to_le_bytes());
    put(layout, &mut r, "leader", b"Ann");
    // 2026-11-30 as a DOS date
    put(
        layout,
        &mut r,
        "created",
        &(((46u16) << 9) | (11 << 5) | 30).to_le_bytes(),
    );
    put(layout, &mut r, "members", &4i16.to_le_bytes());
    put(layout, &mut r, "flags", &0x5Au32.to_le_bytes());
    put(layout, &mut r, "overexp", &u32::MAX.to_le_bytes());
    put(layout, &mut r, "overflows", &2i16.to_le_bytes());
    r
}

/// Ann's book at bank 3, holding more than 2147483647 copper and owing 12.
fn bank_book(layout: &Layout) -> Vec<u8> {
    let mut r = vec![0u8; layout.len];
    put(layout, &mut r, "userid", b"Ann");
    put(layout, &mut r, "bank", &3i32.to_le_bytes());
    put(layout, &mut r, "balance", &3_000_000_000u32.to_le_bytes());
    put(layout, &mut r, "loan", &12u32.to_le_bytes());
    r
}

#[test]
fn the_player_tables_are_daydreams_own() {
    let names: Vec<&str> = TABLES.iter().map(|t| t.name).collect();
    assert_eq!(names, ["Users", "BankBooks", "Gangs"]);
    for (t, kind) in TABLES
        .iter()
        .zip([Table::Users, Table::BankBooks, Table::Gangs])
    {
        assert_eq!(t.table, Some(kind));
        // NMR's .mdb has no such table, so the export never writes one
        assert!(crate::columns::TABLES.iter().all(|c| c.name != t.name));
        assert!(crate::columns::TABLES.iter().all(|c| c.table != Some(kind)));
        // yet every lookup by name finds it, as the editors and the import look
        assert!(std::ptr::eq(schema::table(t.name).unwrap(), t));
        assert!(std::ptr::eq(rows::record_table(t.name).unwrap(), t));
        // keyed by its leading columns, the way NMR's editors open one
        let index = rows::index_columns(t);
        let lead: Vec<&str> = t.columns[..index.len()].iter().map(|c| c.name).collect();
        assert_eq!(index, lead, "{}", t.name);
        let mut seen = std::collections::HashSet::new();
        assert!(t.columns.iter().all(|c| seen.insert(c.name)), "{}", t.name);
        assert!(t.columns.iter().all(|c| !c.optional), "{}", t.name);
    }
    assert_eq!(rows::index_columns(table("Gangs")), ["KeyName"]);
    assert_eq!(
        rows::index_columns(table("BankBooks")),
        ["BBS Name", "Shop #"]
    );
    assert_eq!(title_column(table("Gangs")), Some("Display Name"));
    assert_eq!(title_column(table("Users")), Some("First Name"));
    assert_eq!(title_column(table("BankBooks")), None);
}

#[test]
fn text_columns_are_as_long_as_their_members() {
    for t in TABLES {
        for set in [LayoutSet::Dos, LayoutSet::Worldgroup] {
            let layout = schema::layout_of(t.table.unwrap(), set);
            for c in t.columns {
                let (ColumnType::Text(n), Source::Element { pieces, .. }) = (c.ty, &c.source)
                else {
                    continue;
                };
                let f = layout.field(pieces[0].member).unwrap();
                assert_eq!(usize::from(n), f.size, "{} {}", t.name, c.name);
            }
        }
    }
}

#[test]
fn unsigned_members_are_never_shown_negative() {
    // what the game keeps as an unsigned 32-bit number is a Double, as a gang's experience is
    let range = |t: &str, c: &str| rows::column_range(table(t).column(c).unwrap());
    for (t, c) in [
        ("Gangs", "Base Exp"),
        ("Gangs", "Roll Over Exp"),
        ("BankBooks", "Amount"),
        ("BankBooks", "Loan"),
        ("Users", "Exp"),
        ("Users", "Exp Billions"),
        ("Users", "Runic"),
        ("Users", "Platinum"),
        ("Users", "Gold"),
        ("Users", "Silver"),
        ("Users", "Copper"),
    ] {
        let col = table(t).column(c).unwrap();
        assert_eq!(col.ty, ColumnType::Double, "{t} {c}");
        assert!(matches!(col.source, Source::Unsigned(_)), "{t} {c}");
        assert_eq!(range(t, c), None, "{t} {c}");
    }
    // a bank number is signed, as the game keeps it; a gang's counts are 16-bit
    assert_eq!(
        range("BankBooks", "Shop #"),
        Some((i32::MIN.into(), i32::MAX.into()))
    );
    assert_eq!(range("Gangs", "Members"), Some((-32768, 32767)));
    assert_eq!(range("Gangs", "Date Created"), Some((-32768, 32767)));
}

#[test]
fn a_gang_reads_from_its_record_in_both_layouts() {
    let t = table("Gangs");
    for set in [LayoutSet::Dos, LayoutSet::Worldgroup] {
        let layout = schema::layout_of(Table::Gangs, set);
        let row = clipped(crate::export::row_of(t, layout, &gang(layout)));
        assert_eq!(
            row,
            [
                text("thieves"),
                text("Thieves Guild"),
                Value::Double(3e9),
                text("Ann"),
                Value::Long((46 << 9) | (11 << 5) | 30),
                Value::Long(4),
                Value::Double(f64::from(u32::MAX)),
                Value::Long(2),
            ],
            "{set:?}"
        );
        let (found, key) = record_key(Table::Gangs, set, &gang(layout)).unwrap();
        assert_eq!(found.name, "Gangs");
        assert_eq!(rows::key_display(&key), r#"["thieves"]"#);
    }
}

#[test]
fn a_bank_book_reads_from_its_record_in_both_layouts() {
    let t = table("BankBooks");
    for set in [LayoutSet::Dos, LayoutSet::Worldgroup] {
        let layout = schema::layout_of(Table::BankBooks, set);
        let row = crate::export::row_of(t, layout, &bank_book(layout));
        assert_eq!(cell(t, &row, "Shop #"), &Value::Long(3), "{set:?}");
        assert_eq!(cell(t, &row, "Amount"), &Value::Double(3e9), "{set:?}");
        assert_eq!(cell(t, &row, "Loan"), &Value::Double(12.0), "{set:?}");
        let (found, key) = record_key(Table::BankBooks, set, &bank_book(layout)).unwrap();
        assert_eq!(found.name, "BankBooks");
        assert_eq!(rows::key_display(&key), r#"["Ann",3]"#);
    }
    // the Worldgroup record aligns the bank number to 4 bytes: 0x20, not the DOS 0x1E
    let at = |set| {
        schema::layout_of(Table::BankBooks, set)
            .field("bank")
            .unwrap()
            .offset
    };
    assert_eq!(
        (at(LayoutSet::Dos), at(LayoutSet::Worldgroup)),
        (0x1E, 0x20)
    );
}

#[test]
fn keys_match_as_nmr_matches_them() {
    // a name's case and trailing blanks are not its own
    assert!(rows::same_key(&[text("Thieves ")], &[text("thieves")]));
    assert!(rows::same_key(
        &[text("ANN"), Value::Long(3)],
        &[text("ann"), Value::Long(3)]
    ));
    assert!(!rows::same_key(
        &[text("Ann"), Value::Long(3)],
        &[text("Ann"), Value::Long(4)]
    ));
    let gangs = table("Gangs");
    assert!(rows::parse_key(gangs, &serde_json::json!(["thieves"])).is_ok());
    assert!(rows::parse_key(gangs, &serde_json::json!(["a", "b"])).is_err());
    let books = table("BankBooks");
    assert_eq!(
        rows::parse_key(books, &serde_json::json!(["Ann", "3"])).unwrap(),
        [text("Ann"), Value::Long(3)]
    );
    let err = rows::parse_key(books, &serde_json::json!(["Ann"])).unwrap_err();
    assert!(err.to_string().contains("BBS Name, Shop #"), "{err}");
    // a gang's key is 20 characters at most, a user's 30
    let long = "x".repeat(21);
    assert!(rows::cell_of("KeyName", ColumnType::Text(20), &serde_json::json!(long)).is_err());
    assert!(rows::parse_key(books, &serde_json::json!([long, 1])).is_ok());
}

#[test]
fn members_are_labelled_as_the_player_editors_label_them() {
    assert_eq!(
        rows::member_labels(table("Gangs"), &["exp", "overexp", "flags", "modified"]),
        ["Base Exp", "Roll Over Exp"]
    );
    assert_eq!(
        rows::member_labels(table("BankBooks"), &["balance", "loan", "dirty"]),
        ["Amount", "Loan"]
    );
    // a numbered family of columns is named once
    assert_eq!(
        rows::member_labels(table("Users"), &["items", "itemuses", "gang"]),
        ["Item", "Item Uses", "Gang"]
    );
}

fn number_key() -> Vec<Key> {
    vec![Key {
        segments: vec![Segment {
            number: 0,
            index: 0,
            attributes: 0x100,
            data_type: ty::ZSTRING,
            offset: 0,
            length: 20,
            null_value: 0,
            acs: None,
        }],
        acs_name: None,
        acs: None,
    }]
}

/// A realm of one empty file for `table`, in `set`'s layout and named as that build names it.
fn realm_of(table: Table, set: LayoutSet) -> (tempfile::TempDir, Realm) {
    let dir = tempfile::tempdir().unwrap();
    let layout = schema::layout_of(table, set);
    let files = match set {
        LayoutSet::Dos => daydream_wcc::tables::FILES,
        LayoutSet::Worldgroup => daydream_wcc::tables::WORLDGROUP_FILES,
    };
    let stem = files.iter().find(|f| f.table == table).unwrap().stem;
    let meta = Metadata {
        record_length: layout.len,
        physical_record_length: layout.len + 4,
        page_length: 4096,
        variable_length_records: false,
        version: 4,
    };
    let keys = if table == Table::Gangs {
        number_key()
    } else {
        Vec::new()
    };
    WbtrvDb::create(&dir.path().join(format!("{stem}.db")), meta, keys).unwrap();
    let realm = Realm::open(dir.path()).unwrap();
    assert_eq!(realm.layout_set(), set);
    (dir, realm)
}

#[test]
fn rows_written_read_back_as_they_were_in_both_layouts() {
    for set in [LayoutSet::Dos, LayoutSet::Worldgroup] {
        for (name, kind) in [("Gangs", Table::Gangs), ("BankBooks", Table::BankBooks)] {
            let t = table(name);
            let (_dir, realm) = realm_of(kind, set);
            let layout = schema::layout_of(kind, set);
            let record = if kind == Table::Gangs {
                gang(layout)
            } else {
                bank_book(layout)
            };
            // the row the record reads as, as the editors send it
            let row = clipped(crate::export::row_of(t, layout, &record));
            let report = rows::write_row(&realm, set, t, row.clone(), false).unwrap();
            assert_eq!(report.inserted, 1, "{name} {set:?}");
            let db = WbtrvDb::open_read_only(&realm.files_of(kind).next().unwrap().path).unwrap();
            let stored = db.records().unwrap();
            assert_eq!(stored.len(), 1);
            let (_, bytes) = &stored[0];
            // every member a column shows is as the record had it
            for f in layout.fields {
                let shown = rows::member_labels(t, &[f.name]);
                if shown.is_empty() {
                    continue;
                }
                let span = f.offset..f.offset + f.size;
                assert_eq!(
                    bytes[span.clone()],
                    record[span],
                    "{name} {set:?} {}",
                    f.name
                );
            }
            // and saving the same row again changes nothing
            let again = rows::write_row(&realm, set, t, row, false).unwrap();
            assert_eq!((again.updated, again.unchanged), (0, 1), "{name} {set:?}");
        }
    }
}

#[test]
fn a_value_past_what_a_member_holds_is_refused() {
    let (_dir, realm) = realm_of(Table::Gangs, LayoutSet::Dos);
    let t = table("Gangs");
    let mut row: Vec<Value> = t.columns.iter().map(|c| rows::blank(c.ty)).collect();
    row[0] = text("x");
    let members = t.columns.iter().position(|c| c.name == "Members").unwrap();
    row[members] = Value::Long(40_000);
    let err = rows::write_row(&realm, LayoutSet::Dos, t, row.clone(), true).unwrap_err();
    assert!(err.to_string().contains("Members"), "{err}");
    // an unsigned one takes all of its 32 bits, and a fraction is refused
    row[members] = Value::Long(1);
    let exp = t.columns.iter().position(|c| c.name == "Base Exp").unwrap();
    row[exp] = Value::Double(4_294_967_295.0);
    rows::write_row(&realm, LayoutSet::Dos, t, row.clone(), true).unwrap();
    row[exp] = Value::Double(1.5);
    assert!(rows::write_row(&realm, LayoutSet::Dos, t, row, true).is_err());
}
