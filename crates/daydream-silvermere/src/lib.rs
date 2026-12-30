//! A realm's world in silvermere's own database.
//!
//! silvermere (a Rust MajorMUD 1.11p server by the same author) keeps its world in SQLite or
//! PostgreSQL, in a normalised schema. This crate moves a Daydream realm's world into that
//! database ([`export`]) and back ([`import`]), straight in the database and not through
//! silvermere's API, while silvermere is stopped, or while it runs with its writes held
//! ([`export_held`]):
//!
//! - **The writer lock.** silvermere's `serve` holds a single-writer guard for as long as it
//!   runs: an exclusive lock on `<database>.lock` beside a SQLite file, or a PostgreSQL
//!   advisory lock. Both directions take the same guard first, so Daydream never writes
//!   under a running server or reads a world it is still changing. While it is held, an
//!   export refuses, and an import of a SQLite file reads a copy taken in one read
//!   (`VACUUM INTO`, as [`backup_sqlite`]) instead; a PostgreSQL one refuses. The one export
//!   that goes ahead is [`export_held`]: silvermere 1.0.5 and later hold their own writes
//!   for an editor (`POST /v1/world-hold`), and that hold stands in for the guard while it
//!   lasts; the caller takes it, writes, and has silvermere reload the world.
//! - **The schema.** silvermere 1.0.1's migrations are copied here ([`db`]); an empty
//!   database is given them. Later releases' migrations that leave the world alone are
//!   known too, and a database a still newer silvermere migrated is compared table by table
//!   and worked with when the tables Daydream uses are unchanged ([`schema`]).
//! - **The tables.** The world content: rooms, items, known monsters, spells, classes, races,
//!   shops, messages, text blocks and actions, written as `silvermere import` writes them,
//!   with their live state (room floors, shop stock, monster kills, items in play) kept or
//!   reset ([`State`]). Players are read back into a realm when asked
//!   ([`ImportOptions::users`]) and never exported; gangs, bank books, active monsters and
//!   help topics are not touched.
//! - **Lossless.** silvermere's rows do not hold every byte of a record, so an export also
//!   keeps the records' bytes in a table of Daydream's own ([`raw`]), and an import rebuilds
//!   each record over them ([`records`]): a realm that goes out and comes back unchanged
//!   comes back byte for byte, and a change made in silvermere changes only its own bytes.
//!
//! The functions are async (sqlx); [`block_on`] runs one from synchronous code.

#![forbid(unsafe_code)]

mod actives;
#[allow(dead_code)]
pub mod db;
pub mod raw;
pub mod records;
pub mod schema;
mod sync;

use std::path::Path;

use daydream_store::{Realm, StoreError};
use daydream_types::records::LayoutSet;
use daydream_wcc::tables::{Table, WORLDGROUP_FILES};
use jiff::tz::TimeZone;
use serde::Serialize;

pub use db::{Db, DbError, Dialect, redact_url};
pub use sync::{State, TableReport};

use db::{TryAcquire, WriterGuard};
use schema::Use;
use sync::{
    Actions, Classes, Ctx, Items, Messages, Monsters, Races, Rooms, Shops, Spells, TextBlocks,
    Users,
};

/// What went wrong.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// silvermere is running on the database (or something else holds its writer lock).
    #[error("silvermere is running on {url}: {holder}. Stop it first")]
    Running { url: String, holder: String },
    /// [`export_held`] on a database no silvermere is running on: there is no hold.
    #[error("silvermere is not running on {0}: there are no writes to hold")]
    NotRunning(String),
    /// The database has no silvermere schema, or one Daydream does not know.
    #[error("{url}: {reason}")]
    Schema { url: String, reason: String },
    /// A SQLite database to read from is not there.
    #[error("{0}: no such database file")]
    NoDatabase(String),
    /// A file that is there but is not a SQLite database.
    #[error("{0}: not a SQLite database file")]
    NotSqlite(String),
    /// The realm has no file of a table it is to take in.
    #[error("the realm has no file for {0:?}")]
    NoFile(Table),
    /// A record or row that cannot be converted.
    #[error("{0}")]
    Record(String),
    #[error(transparent)]
    Db(#[from] DbError),
    #[error(transparent)]
    Store(#[from] StoreError),
}

impl From<sqlx::Error> for Error {
    fn from(e: sqlx::Error) -> Self {
        Self::Db(e.into())
    }
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

/// How [`export`] writes.
#[derive(Debug, Clone)]
pub struct ExportOptions {
    /// What happens to the live state of rows silvermere already has.
    pub state: State,
    /// Delete the rows the realm does not have.
    pub delete: bool,
    /// Keep the records' bytes in `daydream_records`, so they come back byte for byte.
    pub raw: bool,
    /// Report what would be written without writing.
    pub dry_run: bool,
    /// The zone the realm's dates are in (silvermere's `import --legacy-tz`).
    pub legacy_tz: TimeZone,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            state: State::Keep,
            delete: true,
            raw: true,
            dry_run: false,
            legacy_tz: TimeZone::UTC,
        }
    }
}

/// How [`import`] writes.
#[derive(Debug, Clone)]
pub struct ImportOptions {
    /// Delete the realm's records silvermere does not have.
    pub delete: bool,
    /// Report what would change without writing.
    pub dry_run: bool,
    /// The zone the realm's dates are in.
    pub legacy_tz: TimeZone,
    /// Read silvermere's characters into the realm's users too (WCCUSERS). Off, the realm's
    /// users are left as they are: an export never writes them, so a realm's own users
    /// would otherwise be deleted.
    pub users: bool,
    /// Read the world's tables. Off, with `users` on, only the characters are read, and the
    /// realm's world is left as it is.
    pub world: bool,
}

impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            delete: true,
            dry_run: false,
            legacy_tz: TimeZone::UTC,
            users: false,
            world: true,
        }
    }
}

/// A connection URL from what a user gives: a `sqlite:`, `postgres:` or `postgresql:` URL
/// as it is, or a path to a SQLite file.
pub fn database_url(given: &str) -> String {
    let given = given.trim();
    if Dialect::from_url(given).is_ok() {
        given.to_string()
    } else {
        format!("sqlite:{given}")
    }
}

/// A SQLite file that is there and is one: SQLite's own error on another file comes only
/// when a connection is made, which the pool retries until it times out, half a minute on.
/// `create`: a missing file is made, so only a file that is there is looked at.
fn check_sqlite_file(url: &str, create: bool) -> Result<()> {
    let Some(p) = sqlite_path(url) else {
        return Ok(());
    };
    let path = Path::new(p);
    if !path.exists() {
        return if create {
            Ok(())
        } else {
            Err(Error::NoDatabase(p.to_string()))
        };
    }
    let mut head = [0u8; 16];
    let read = std::fs::File::open(path).and_then(|mut f| {
        use std::io::Read;
        f.read(&mut head)
    });
    match read {
        // an empty file is an empty database
        Ok(0) => Ok(()),
        Ok(_) if &head == b"SQLite format 3\0" => Ok(()),
        _ => Err(Error::NotSqlite(p.to_string())),
    }
}

/// The SQLite file a URL names, if it names one.
pub fn sqlite_path(url: &str) -> Option<&str> {
    let rest = url
        .strip_prefix("sqlite://")
        .or_else(|| url.strip_prefix("sqlite:"))?;
    let rest = rest.split('?').next().unwrap_or(rest);
    (!rest.is_empty() && !rest.contains(":memory:")).then_some(rest)
}

/// silvermere's database, opened with its writer guard held, or under a hold of
/// silvermere's writes (no guard of Daydream's own).
struct Opened {
    db: Db,
    _guard: Option<WriterGuard>,
}

/// Takes the writer guard of `url` and opens the database, giving an empty one silvermere's
/// schema when `create`.
async fn open(url: &str, create: bool) -> Result<Opened> {
    let shown = redact_url(url);
    Dialect::from_url(url)?;
    check_sqlite_file(url, create)?;
    let guard = match WriterGuard::try_acquire(url).await? {
        TryAcquire::Taken(g) => g,
        TryAcquire::Held(holder) => return Err(Error::Running { url: shown, holder }),
    };
    let db = Db::connect(url).await?;
    check_schema(&db, &shown, create).await?;
    Ok(Opened {
        db,
        _guard: Some(guard),
    })
}

/// Checks the schema of `db` before a write (see [`schema`]): `create` gives an empty database silvermere's
/// schema. One Daydream could read but not write is refused.
async fn check_schema(db: &Db, shown: &str, create: bool) -> Result<Option<String>> {
    let usage = if create { Use::Create } else { Use::Write };
    Ok(schema::check(db, shown, usage).await?.note)
}

/// [`check_schema`] for reading only.
async fn check_schema_read(db: &Db, shown: &str) -> Result<Option<String>> {
    Ok(schema::check(db, shown, Use::Read).await?.note)
}

/// Whether the database (on PostgreSQL, the current schema) has a table `name`.
pub(crate) async fn table_exists(db: &Db, name: &str) -> Result<bool> {
    let sql = match db.dialect() {
        Dialect::Sqlite => "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = $1",
        Dialect::Postgres => {
            "SELECT COUNT(*) FROM information_schema.tables \
             WHERE table_schema = current_schema() AND table_name = $1"
        }
    };
    let n: i64 = sqlx::query_scalar(sql)
        .bind(name)
        .fetch_one(&db.pool())
        .await?;
    Ok(n > 0)
}

/// The layout set of a realm's records: a Worldgroup 3 realm (`WCCITEM2`, ...) holds the
/// aligned layouts.
pub fn layout_of_realm(realm: &Realm) -> LayoutSet {
    let wg = realm
        .files()
        .iter()
        .any(|f| WORLDGROUP_FILES.iter().any(|w| w.stem == f.stem));
    if wg {
        LayoutSet::Worldgroup
    } else {
        LayoutSet::Dos
    }
}

/// Writes `realm`'s world into silvermere's database at `url`, creating silvermere's schema
/// in an empty database. silvermere must be stopped. A preview (`dry_run`) into a SQLite file
/// not made yet says what a new one would take, which is everything, and makes no file.
pub async fn export(realm: &Realm, url: &str, opts: &ExportOptions) -> Result<Vec<TableReport>> {
    if opts.dry_run
        && let Some(p) = sqlite_path(url)
        && !Path::new(p).exists()
    {
        let scratch = Db::connect("sqlite::memory:").await?;
        scratch.migrate().await?;
        return export_tables(realm, &scratch, opts).await;
    }
    let opened = open(url, !opts.dry_run).await?;
    export_tables(realm, &opened.db, opts).await
}

/// [`export`] into the database of a silvermere that is running, with its writes held
/// (`POST /v1/world-hold`, which the caller has taken): its writer guard is silvermere's,
/// and the hold keeps silvermere's own writes out of the way while this one writes. The
/// caller then has silvermere reload the world and end the hold. Refused when nobody holds
/// the guard, since then there is no hold either (use [`export`]).
pub async fn export_held(
    realm: &Realm,
    url: &str,
    opts: &ExportOptions,
) -> Result<Vec<TableReport>> {
    let shown = redact_url(url);
    Dialect::from_url(url)?;
    check_sqlite_file(url, false)?;
    match WriterGuard::try_acquire(url).await? {
        TryAcquire::Taken(g) => {
            g.release().await;
            return Err(Error::NotRunning(shown));
        }
        TryAcquire::Held(_) => {}
    }
    let db = Db::connect(url).await?;
    check_schema(&db, &shown, false).await?;
    export_tables(realm, &db, opts).await
}

/// Copies silvermere's SQLite database at `url` to the new file `dest` in one consistent
/// read (`VACUUM INTO`), with or without silvermere running on it.
pub async fn backup_sqlite(url: &str, dest: &Path) -> Result<()> {
    if sqlite_path(url).is_none() {
        return Err(Error::Record(format!(
            "{}: not a SQLite file",
            redact_url(url)
        )));
    }
    let db = Db::connect(url).await?;
    let to = dest.to_string_lossy().replace('\'', "''");
    sqlx::query(sqlx::AssertSqlSafe(format!("VACUUM INTO '{to}'")))
        .execute(&db.pool())
        .await?;
    db.close().await;
    Ok(())
}

/// The export into an open database.
async fn export_tables(realm: &Realm, db: &Db, opts: &ExportOptions) -> Result<Vec<TableReport>> {
    let ctx = Ctx::new(layout_of_realm(realm), opts.legacy_tz.clone());
    if !opts.dry_run {
        db::world_import::begin(db).await?;
    }
    let mut out = Vec::new();
    // rooms first, as silvermere's import: a cut-off export leaves rooms and an unfinished mark
    if realm.files_of(Table::Rooms).next().is_some() {
        out.push(sync::export_table::<Rooms>(realm, db, &ctx, opts).await?);
    }
    macro_rules! table {
        ($k:ty) => {
            if realm.files_of(<$k as sync::Kind>::TABLE).next().is_some() {
                out.push(sync::export_table::<$k>(realm, db, &ctx, opts).await?);
            }
        };
    }
    table!(Items);
    // the monsters in play follow their known monsters' changes (see `actives`)
    let known = if opts.dry_run {
        None
    } else {
        Some(actives::read(db).await?)
    };
    table!(Monsters);
    if let Some(before) = known {
        let after = actives::read(db).await?;
        actives::refresh(db, &before, &after).await?;
    }
    table!(Spells);
    table!(Classes);
    table!(Races);
    table!(Shops);
    table!(Messages);
    table!(TextBlocks);
    table!(Actions);
    if !opts.dry_run {
        db::world_import::finish(db).await?;
    }
    db.close().await;
    Ok(out)
}

/// Rewrites `realm`'s world from silvermere's database at `url`: each realm record becomes
/// silvermere's row, rebuilt over the bytes it was exported from (see the crate docs). With
/// silvermere running on a SQLite file, it is read from a copy taken in one read; on
/// PostgreSQL silvermere must be stopped. Stop the realm too.
pub async fn import(realm: &Realm, url: &str, opts: &ImportOptions) -> Result<Vec<TableReport>> {
    let shown = redact_url(url);
    Dialect::from_url(url)?;
    check_sqlite_file(url, false)?;
    match WriterGuard::try_acquire(url).await? {
        TryAcquire::Taken(guard) => {
            let db = Db::connect(url).await?;
            check_schema_read(&db, &shown).await?;
            let tables = import_tables(realm, &db, opts).await?;
            guard.release().await;
            Ok(tables)
        }
        TryAcquire::Held(holder) => {
            if sqlite_path(url).is_none() {
                return Err(Error::Running { url: shown, holder });
            }
            let dir = tempfile::tempdir().map_err(|e| Error::Record(e.to_string()))?;
            let copy = dir.path().join("silvermere.db");
            backup_sqlite(url, &copy).await?;
            let db = Db::connect(&database_url(&copy.display().to_string())).await?;
            check_schema_read(&db, &shown).await?;
            import_tables(realm, &db, opts).await
        }
    }
}

/// The import from an open database.
async fn import_tables(realm: &Realm, db: &Db, opts: &ImportOptions) -> Result<Vec<TableReport>> {
    let scratch = Db::connect("sqlite::memory:").await?;
    scratch.migrate().await?;
    let ctx = Ctx::new(layout_of_realm(realm), opts.legacy_tz.clone());
    let mut out = Vec::new();
    macro_rules! table {
        ($k:ty) => {
            if realm.files_of(<$k as sync::Kind>::TABLE).next().is_some() {
                out.push(sync::import_table::<$k>(realm, db, &scratch, &ctx, opts).await?);
            }
        };
    }
    if opts.world {
        table!(Rooms);
        table!(Items);
        table!(Monsters);
        table!(Spells);
        table!(Classes);
        table!(Races);
        table!(Shops);
        table!(Messages);
        table!(TextBlocks);
        table!(Actions);
    }
    if opts.users {
        table!(Users);
    }
    scratch.close().await;
    db.close().await;
    Ok(out)
}

/// What a silvermere database holds, for a status line.
#[derive(Debug, Clone, Serialize)]
pub struct Info {
    /// The URL, password masked.
    pub url: String,
    /// The writer guard's holder when silvermere is running.
    pub running: Option<String>,
    /// Rows per world table.
    pub tables: Vec<(&'static str, i64)>,
    /// Whether it keeps the bytes of an export from Daydream.
    pub raw: bool,
    /// Said when a newer silvermere than Daydream knows migrated it, though Daydream can
    /// still work with it.
    pub note: Option<String>,
}

/// Looks at silvermere's database at `url` without changing it. A running silvermere is
/// reported, and the rows are counted anyway (a count needs no lock).
pub async fn info(url: &str) -> Result<Info> {
    let shown = redact_url(url);
    check_sqlite_file(url, false)?;
    let running = running(url).await?;
    let db = Db::connect(url).await?;
    let note = check_schema_read(&db, &shown).await?;
    let mut tables = Vec::new();
    for t in [
        "rooms",
        "items",
        "monsters",
        "spells",
        "classes",
        "races",
        "shops",
        "messages",
        "text_blocks",
        "actions",
    ] {
        let n: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(format!("SELECT COUNT(*) FROM {t}")))
            .fetch_one(&db.pool())
            .await?;
        tables.push((t, n));
    }
    let raw = raw::exists(&db).await?;
    db.close().await;
    Ok(Info {
        url: shown,
        running,
        tables,
        raw,
        note,
    })
}

/// Whether silvermere is running on the database at `url`: the holder of its writer lock,
/// if anything holds it. Unlike [`info`] it does not open the database, so it answers
/// whatever silvermere's schema is.
pub async fn running(url: &str) -> Result<Option<String>> {
    check_sqlite_file(url, false)?;
    Ok(match WriterGuard::try_acquire(url).await? {
        TryAcquire::Taken(g) => {
            g.release().await;
            None
        }
        TryAcquire::Held(holder) => Some(holder),
    })
}

/// Runs `f` to completion from synchronous code: on the current Tokio runtime when called
/// from one of its blocking threads (`spawn_blocking`), else on a runtime of its own.
pub fn block_on<F: std::future::Future>(f: F) -> F::Output {
    match tokio::runtime::Handle::try_current() {
        Ok(h) => h.block_on(f),
        Err(_) => tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a Tokio runtime")
            .block_on(f),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_not_sqlite_is_said_at_once() {
        let tmp = tempfile::tempdir().unwrap();
        let text = tmp.path().join("readme.txt");
        std::fs::write(&text, "no database here").unwrap();
        let url = database_url(&text.display().to_string());
        assert!(matches!(
            check_sqlite_file(&url, false),
            Err(Error::NotSqlite(_))
        ));
        // not even to write into
        assert!(matches!(
            check_sqlite_file(&url, true),
            Err(Error::NotSqlite(_))
        ));

        let empty = tmp.path().join("empty.db");
        std::fs::write(&empty, "").unwrap();
        assert!(check_sqlite_file(&database_url(&empty.display().to_string()), false).is_ok());

        let missing = database_url(&tmp.path().join("missing.db").display().to_string());
        assert!(matches!(
            check_sqlite_file(&missing, false),
            Err(Error::NoDatabase(_))
        ));
        assert!(check_sqlite_file(&missing, true).is_ok());
        // a server is not a file
        assert!(check_sqlite_file("postgres://u:p@host/db", false).is_ok());
    }
}
