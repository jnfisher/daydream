//! `daydream_records`: each exported record's bytes, kept in silvermere's database beside
//! its row.
//!
//! silvermere's tables hold what the game uses of a record, not every byte of it (see
//! [`crate::records`]). So that a realm comes back from silvermere byte for byte, an export
//! keeps each record it wrote, deflated, in this table of its own, keyed by silvermere's table
//! and the row's key; an import rebuilds each record over these bytes. silvermere never reads
//! or writes the table, so it is left alone by `serve`, `import`, backups and migrations; a
//! row silvermere added has no bytes here and is built over an empty record.
//!
//! The bytes are in the layout of the realm they were exported from: a Worldgroup 3 realm's
//! aligned records or a DOS realm's packed ones. Each kind's layout set is kept beside its
//! records (kind [`LAYOUTS`], keyed by the kind), so an import into a realm of the other
//! layout can lay them out again ([`crate::sync`]).

use std::collections::HashMap;

use daydream_types::records::LayoutSet;
use miniz_oxide::deflate::compress_to_vec;
use miniz_oxide::inflate::decompress_to_vec;
use sqlx::Row;

use crate::Result;
use crate::db::{Db, DbError, Dialect};

/// The table's name in silvermere's database.
pub const TABLE: &str = "daydream_records";

/// The kind of the rows that say each kind's layout set (`dos` or `worldgroup`): no
/// silvermere table has this name.
pub const LAYOUTS: &str = "daydream:layouts";

/// Records per insert statement (three values each).
const PER_STATEMENT: usize = 150;

fn create_sql(dialect: Dialect) -> String {
    let blob = match dialect {
        Dialect::Sqlite => "BLOB",
        Dialect::Postgres => "BYTEA",
    };
    format!(
        "CREATE TABLE {TABLE} (\
         kind TEXT NOT NULL, \
         key TEXT NOT NULL, \
         record {blob} NOT NULL, \
         PRIMARY KEY (kind, key))"
    )
}

/// Whether the table is there.
pub async fn exists(db: &Db) -> Result<bool> {
    crate::table_exists(db, TABLE).await
}

fn set_name(set: LayoutSet) -> &'static str {
    match set {
        LayoutSet::Dos => "dos",
        LayoutSet::Worldgroup => "worldgroup",
    }
}

/// Replaces the records of `kind` with `records` (key, bytes) in `set`'s layout; with none,
/// only removes.
pub async fn replace(
    db: &Db,
    kind: &str,
    set: LayoutSet,
    records: &[(String, &[u8])],
) -> Result<()> {
    let pool = db.pool();
    if records.is_empty() && !exists(db).await? {
        return Ok(());
    }
    let create = !exists(db).await?;
    let mut tx = pool.begin().await.map_err(DbError::from)?;
    if create {
        sqlx::query(sqlx::AssertSqlSafe(create_sql(db.dialect())))
            .execute(&mut *tx)
            .await
            .map_err(DbError::from)?;
    }
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM {TABLE} WHERE kind = $1"
    )))
    .bind(kind)
    .execute(&mut *tx)
    .await
    .map_err(DbError::from)?;
    sqlx::query(sqlx::AssertSqlSafe(format!(
        "DELETE FROM {TABLE} WHERE kind = $1 AND key = $2"
    )))
    .bind(LAYOUTS)
    .bind(kind)
    .execute(&mut *tx)
    .await
    .map_err(DbError::from)?;
    if !records.is_empty() {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "INSERT INTO {TABLE} (kind, key, record) VALUES ($1, $2, $3)"
        )))
        .bind(LAYOUTS)
        .bind(kind)
        .bind(compress_to_vec(set_name(set).as_bytes(), 6))
        .execute(&mut *tx)
        .await
        .map_err(DbError::from)?;
    }
    for chunk in records.chunks(PER_STATEMENT) {
        let values: Vec<String> = (0..chunk.len())
            .map(|i| format!("(${}, ${}, ${})", 3 * i + 1, 3 * i + 2, 3 * i + 3))
            .collect();
        let sql = format!(
            "INSERT INTO {TABLE} (kind, key, record) VALUES {}",
            values.join(", ")
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for (key, bytes) in chunk {
            q = q
                .bind(kind.to_string())
                .bind(key.clone())
                .bind(compress_to_vec(bytes, 6));
        }
        q.execute(&mut *tx).await.map_err(DbError::from)?;
    }
    tx.commit().await.map_err(DbError::from)?;
    Ok(())
}

/// The records of `kind`, by key.
pub async fn load(db: &Db, kind: &str) -> Result<HashMap<String, Vec<u8>>> {
    if !exists(db).await? {
        return Ok(HashMap::new());
    }
    let rows = sqlx::query(sqlx::AssertSqlSafe(format!(
        "SELECT key, record FROM {TABLE} WHERE kind = $1"
    )))
    .bind(kind)
    .fetch_all(&db.pool())
    .await
    .map_err(DbError::from)?;
    let mut out = HashMap::with_capacity(rows.len());
    for row in rows {
        let key: String = row.try_get(0).map_err(DbError::from)?;
        let packed: Vec<u8> = row.try_get(1).map_err(DbError::from)?;
        let bytes = decompress_to_vec(&packed).map_err(|e| {
            crate::Error::Record(format!("{TABLE} {kind} {key}: not deflated ({e:?})"))
        })?;
        out.insert(key, bytes);
    }
    Ok(out)
}

/// The layout set `kind`'s records were kept in, when the export said (an export from
/// before the sets were kept did not).
pub async fn layout(db: &Db, kind: &str) -> Result<Option<LayoutSet>> {
    let mut sets = load(db, LAYOUTS).await?;
    Ok(match sets.remove(kind).as_deref() {
        Some(b"dos") => Some(LayoutSet::Dos),
        Some(b"worldgroup") => Some(LayoutSet::Worldgroup),
        _ => None,
    })
}
