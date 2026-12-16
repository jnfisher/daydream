//! Whether a silvermere database has a schema Daydream can work with.
//!
//! silvermere migrates its own database (`sqlx`'s `_sqlx_migrations`). Daydream carries the
//! migrations that make the world tables (`migrations/`, applied to a database it creates)
//! and knows of later ones that leave those tables alone ([`LATER`]). A database a still
//! newer silvermere migrated is not refused for that alone: its tables are compared with the
//! ones Daydream knows, and it is opened, with a note saying so, when every table and column
//! Daydream knows is still there. A column added since that must be given on every insert
//! (`NOT NULL` with no default) would make Daydream's writes fail, so such a database is
//! read but not written.

use sqlx::Row;

use crate::db::{Db, Dialect};
use crate::{Error, Result, table_exists};

/// Migrations of later silvermere releases that Daydream has read, with what they add. They
/// add tables of the game's own (players, moderation, add-ons) and change no table Daydream
/// reads or writes, so a database that has them has the world schema Daydream knows. They
/// are not applied to a database Daydream creates: silvermere applies them when it next
/// starts, so a new database also suits a silvermere older than them.
pub const LATER: &[(i64, &str)] = &[
    (4, "silvermere 1.2.0: MajorMUD Plus character descriptions"),
    (5, "silvermere 1.2.0: MajorMUD Plus character registries"),
];

/// The newest silvermere whose schema Daydream knows in full.
pub const KNOWN_RELEASE: &str = "1.2.0";

/// What Daydream is about to do with the database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Use {
    /// Read it (an import, a status).
    Read,
    /// Write its world (an export into it).
    Write,
    /// Write its world, giving an empty database silvermere's schema first.
    Create,
}

/// A schema Daydream can work with.
#[derive(Debug, Clone, Default)]
pub(crate) struct Checked {
    /// Said when a newer silvermere than Daydream knows migrated it.
    pub note: Option<String>,
}

/// Checks the schema of `db` for `usage` (see the module docs).
pub(crate) async fn check(db: &Db, shown: &str, usage: Use) -> Result<Checked> {
    let schema = |reason: String| Error::Schema {
        url: shown.to_string(),
        reason,
    };
    let ours: Vec<i64> = db.dialect().migrator().iter().map(|m| m.version).collect();
    if !table_exists(db, "_sqlx_migrations").await? {
        return if table_exists(db, "rooms").await? {
            Err(schema(
                "has a rooms table but no migrations: not a silvermere database".into(),
            ))
        } else if usage == Use::Create {
            db.migrate().await?;
            Ok(Checked::default())
        } else {
            Err(schema("no silvermere world here (no schema)".into()))
        };
    }
    // the flag as a number: the Any driver cannot decode a SQLite BOOLEAN
    let rows = sqlx::query(
        "SELECT version, CAST(CASE WHEN success THEN 1 ELSE 0 END AS BIGINT) \
         FROM _sqlx_migrations ORDER BY version",
    )
    .fetch_all(&db.pool())
    .await?;
    let mut versions = Vec::new();
    for r in rows {
        let v: i64 = r.try_get(0)?;
        let ok = r.try_get::<i64, _>(1)? != 0;
        if !ok {
            return Err(schema(format!(
                "silvermere's migration {v} did not finish; run `silvermere migrate`"
            )));
        }
        versions.push(v);
    }
    let missing: Vec<i64> = ours
        .iter()
        .copied()
        .filter(|v| !versions.contains(v))
        .collect();
    let unknown: Vec<i64> = versions
        .iter()
        .copied()
        .filter(|v| !ours.contains(v) && !LATER.iter().any(|(l, _)| l == v))
        .collect();
    if !missing.is_empty() {
        // only a database that stopped part way through Daydream's own migrations is
        // finished here; anything else is silvermere's to migrate
        let prefix = versions.iter().all(|v| ours.contains(v));
        if usage != Use::Create || !prefix {
            return Err(schema(
                "silvermere's schema is not up to date; run `silvermere migrate`".into(),
            ));
        }
        db.migrate().await?;
    }
    if unknown.is_empty() {
        return Ok(Checked::default());
    }
    let newest = unknown.iter().max().copied().unwrap_or_default();
    let diff = compare(db).await?;
    if !diff.missing.is_empty() {
        return Err(schema(format!(
            "written by a newer silvermere (migration {newest}) that changed tables Daydream \
             uses: {} {} gone. This Daydream knows silvermere {KNOWN_RELEASE}'s schema; \
             update Daydream",
            list(&diff.missing),
            if diff.missing.len() == 1 { "is" } else { "are" }
        )));
    }
    if usage != Use::Read && !diff.required.is_empty() {
        return Err(schema(format!(
            "written by a newer silvermere (migration {newest}) that added {} {} Daydream \
             cannot fill in, so it can read this world but not write it. This Daydream knows \
             silvermere {KNOWN_RELEASE}'s schema; update Daydream",
            if diff.required.len() == 1 {
                "a column"
            } else {
                "columns"
            },
            list(&diff.required)
        )));
    }
    Ok(Checked {
        note: Some(format!(
            "A newer silvermere than this Daydream knows (migration {newest}; it knows \
             {KNOWN_RELEASE}) has migrated this database. The tables Daydream uses are as \
             it knows them, so it works with it; update Daydream when you can."
        )),
    })
}

fn list(names: &[String]) -> String {
    const SHOWN: usize = 6;
    let mut s = names
        .iter()
        .take(SHOWN)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if names.len() > SHOWN {
        s.push_str(&format!(" and {} more", names.len() - SHOWN));
    }
    s
}

/// How a database's tables differ from the ones Daydream's migrations make.
#[derive(Debug, Default)]
struct Diff {
    /// Tables and columns (`table.column`) Daydream knows that are not there.
    missing: Vec<String>,
    /// Columns that are there, not known to Daydream, and must be given on insert.
    required: Vec<String>,
}

/// A column: its name, and whether an insert must give it.
struct Column {
    name: String,
    required: bool,
}

/// Compares `db`'s tables with a scratch database given Daydream's migrations.
async fn compare(db: &Db) -> Result<Diff> {
    let scratch = Db::connect("sqlite::memory:").await?;
    scratch.migrate().await?;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_master WHERE type = 'table' \
         AND name NOT LIKE 'sqlite_%' AND name <> '_sqlx_migrations' ORDER BY name",
    )
    .fetch_all(&scratch.pool())
    .await?;
    let mut diff = Diff::default();
    for t in tables {
        let known = columns(&scratch, &t).await?;
        let have = columns(db, &t).await?;
        if have.is_empty() {
            diff.missing.push(t);
            continue;
        }
        for c in &known {
            if !have.iter().any(|h| h.name.eq_ignore_ascii_case(&c.name)) {
                diff.missing.push(format!("{t}.{}", c.name));
            }
        }
        for h in &have {
            if h.required && !known.iter().any(|c| c.name.eq_ignore_ascii_case(&h.name)) {
                diff.required.push(format!("{t}.{}", h.name));
            }
        }
    }
    scratch.close().await;
    Ok(diff)
}

/// The columns of `table` (none when there is no such table).
async fn columns(db: &Db, table: &str) -> Result<Vec<Column>> {
    let sql = match db.dialect() {
        // a primary key column is filled in by the database
        Dialect::Sqlite => {
            "SELECT name, CAST(CASE WHEN \"notnull\" <> 0 AND dflt_value IS NULL AND pk = 0 \
             THEN 1 ELSE 0 END AS BIGINT) FROM pragma_table_info($1)"
        }
        Dialect::Postgres => {
            "SELECT CAST(column_name AS TEXT), CAST(CASE WHEN is_nullable = 'NO' \
             AND column_default IS NULL AND is_identity = 'NO' THEN 1 ELSE 0 END AS BIGINT) \
             FROM information_schema.columns \
             WHERE table_schema = current_schema() AND table_name = $1"
        }
    };
    let rows = sqlx::query(sql).bind(table).fetch_all(&db.pool()).await?;
    rows.into_iter()
        .map(|r| {
            Ok(Column {
                name: r.try_get(0)?,
                required: r.try_get::<i64, _>(1)? != 0,
            })
        })
        .collect()
}
