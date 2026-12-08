//! The editors' API: a realm's records as the rows of NMR's tables.
//!
//! The editors work in NMR's terms. Each table is one of NMR's `.mdb` tables, with its
//! columns (names as NMR's forms label them, types and sizes as its Access export makes
//! them), and each record is a row keyed by the table's index columns: the number, map
//! and room for rooms, number and part for text blocks, the name for actions. Reads come
//! from [`daydream_nmr::export_table`], and every write goes through
//! [`daydream_nmr::import`] with its default (strict) rules, so an edit made in the browser
//! lands in the record exactly as the same edit made in Access and imported would.
//!
//! Text is served up to its first NUL, as NMR's forms show it. Saved back unchanged, it
//! leaves the record's bytes alone.
//!
//! | Route | Answer |
//! |---|---|
//! | `GET /api/tables` | every table: name, index columns, columns with type and size |
//! | `GET /api/tables/{table}/rows?columns=&nonzero=&match=&values=` | every row's key and title (`Name`, `Line 1`, ...), and the values of `columns` (comma separated) when asked; with `nonzero`, only the rows where one of those columns holds something, and with `match`, the rows where one of those columns holds one of the numbers `values` (with both, the rows either picks) |
//! | `GET /api/tables/{table}/row?key=[...]&missing=null` | one row: `{key, values: {column: value}, published}`; with `missing=null`, a row the realm lacks is `values: null` rather than a 404 |
//! | `GET /api/references?table=&key=[...]` | the rows that name a record: `{references: [{table, key, title, column, by}], more}`; for a message, each also says what it `reads` (`[{line, when, to, fills}]`, or `null` where the game does not read its lines one by one) |
//! | `GET /api/spawns?group=` | where a monster group spawns: `{group, monsters: [[number, name, index]], ranges: [{min, max, rooms, maps: [[map, rooms]], names: [[name, rooms]]}], idle}` |
//! | `GET /api/room-spawns?map=&room=` | what a room spawns: `{type, group, min, max, regen, delay, spawns, perm, control: {room, name, max_area}, max_area, controls, pool: [{number, name, index, chance, limit, regen_hours, kind, active, killed}]}` (`perm` is a monster like the pool's, without its chance) |
//! | `PUT /api/tables/{table}/row?key=[...]` | `{values}` over the row; the import's report |
//! | `POST /api/tables/{table}/row` | `{values}` as a new row; the import's report |
//! | `DELETE /api/tables/{table}/row?key=[...]` | removes the row; the report |
//!
//! A key is a JSON array of the index columns' values, in the index's order. A `PUT` may
//! not change the key (that would be a new record); a `POST` of a key the realm already
//! has is refused.
//!
//! A row's `published` is what it was when the realm was last read from its game or written
//! back into it (its last publish): `null` when it is as it was then (or the realm's changes
//! are not known), `{added: true}` when it is new since, and `{was: {column: value}}` with the
//! columns that changed since, as they were.
//!
//! The rows that name a record ([`daydream_nmr::refs`]) are those of every table: a column
//! that holds its number, an exit's parameter, an exit into a room, a room that spawns a
//! monster (with no `column`). `by` says how, for a person; at most
//! [`daydream_nmr::refs::MAX`] come back, and `more` says whether there were more.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path as UrlPath, Query, State};
use axum::http::StatusCode;
use daydream_nmr::rows::{
    self, Edit, Published, RowError, cell_json, find_row, index_columns, key_of_row, record_table,
    report_json, title_json,
};
use daydream_nmr::{messages, refs};
use daydream_store::Realm;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use crate::{ApiError, AppState, blocking, not_found};

impl From<RowError> for ApiError {
    fn from(e: RowError) -> Self {
        let status = match &e {
            RowError::Bad(_) => StatusCode::BAD_REQUEST,
            RowError::NotFound(_) => StatusCode::NOT_FOUND,
            RowError::Conflict(_) => StatusCode::CONFLICT,
            RowError::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
            RowError::Store(_) | RowError::Other(_) => StatusCode::INTERNAL_SERVER_ERROR,
        };
        ApiError(status, e.to_string())
    }
}

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

/// The key in a `?key=` parameter, as cells of the index columns' types.
fn parse_key(
    t: &daydream_nmr::schema::NmrTable,
    raw: &str,
) -> Result<Vec<daydream_nmr::Value>, ApiError> {
    let v: Value = serde_json::from_str(raw).map_err(|e| bad(format!("key is not JSON: {e}")))?;
    Ok(rows::parse_key(t, &v)?)
}

pub(crate) async fn tables() -> Json<Value> {
    let tables: Vec<Value> = rows::record_tables()
        .map(|t| {
            let columns: Vec<Value> = t
                .columns
                .iter()
                .map(|c| {
                    let (ty, size) = rows::column_type(c.ty);
                    let range = rows::column_range(c).map(|(lo, hi)| [lo, hi]);
                    json!({ "name": c.name, "type": ty, "size": size, "range": range })
                })
                .collect();
            json!({
                "name": t.name,
                "key": index_columns(t),
                "title": rows::title_column(t),
                "columns": columns,
            })
        })
        .collect();
    Json(json!({ "tables": tables }))
}

/// `?columns=`: more columns for each row of a row list, comma separated. `?nonzero=`: only
/// the rows where one of these columns (comma separated) holds a number other than 0 or some
/// text, such as the rooms that have commands. `?match=` with `?values=`: only the rows where
/// one of these columns holds one of these numbers, such as the rooms with an exit of a type.
/// Given both, a row either picks is listed: the rooms with commands or with such an exit.
#[derive(Debug, Default, Deserialize)]
pub struct RowsQuery {
    columns: Option<String>,
    nonzero: Option<String>,
    #[serde(rename = "match")]
    matching: Option<String>,
    values: Option<String>,
}

/// Whether a value holds something: a number other than 0, or text before its NUL.
fn holds(v: &daydream_nmr::Value) -> bool {
    use daydream_nmr::Value as V;
    match v {
        V::Null => false,
        V::Long(n) => *n != 0,
        V::Double(d) => *d != 0.0,
        V::Text(s) => !s.split('\0').next().unwrap_or("").is_empty(),
    }
}

pub(crate) async fn rows(
    State(s): State<Arc<AppState>>,
    UrlPath(table): UrlPath<String>,
    Query(q): Query<RowsQuery>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let t = record_table(&table)?;
        let realm = Realm::open(&s.realm_dir()?)?;
        // only the columns the list shows or picks by: a big table's list decodes a few
        let asked = [&q.columns, &q.nonzero, &q.matching];
        let wanted: Vec<&str> = rows::TITLE_COLUMNS
            .iter()
            .copied()
            .chain(
                asked
                    .iter()
                    .flat_map(|l| l.as_deref().unwrap_or("").split(','))
                    .filter(|c| !c.is_empty()),
            )
            .collect();
        let (_, rows) = rows::load_columns(&realm, t, &wanted)?;
        let index = index_columns(t);
        let title = rows::TITLE_COLUMNS.iter().find_map(|c| rows.position(c));
        let positions = |list: Option<&str>| {
            list.unwrap_or("")
                .split(',')
                .filter(|c| !c.is_empty())
                .map(|c| {
                    rows.position(c)
                        .ok_or_else(|| bad(format!("{} has no column {c}", t.name)))
                })
                .collect::<Result<Vec<usize>, _>>()
        };
        let more = positions(q.columns.as_deref())?;
        let some = positions(q.nonzero.as_deref())?;
        let matching = positions(q.matching.as_deref())?;
        let values = q
            .values
            .as_deref()
            .unwrap_or("")
            .split(',')
            .filter(|v| !v.is_empty())
            .map(|v| {
                v.trim()
                    .parse::<i32>()
                    .map_err(|_| bad(format!("{v} is not a whole number")))
            })
            .collect::<Result<Vec<i32>, _>>()?;
        if matching.is_empty() != values.is_empty() {
            return Err(bad("match and values go together"));
        }
        let is = |v: &daydream_nmr::Value| matches!(v, daydream_nmr::Value::Long(n) if values.contains(n));
        let list: Vec<Value> = rows
            .rows
            .iter()
            .filter(|r| {
                (some.is_empty() && matching.is_empty())
                    || some.iter().any(|&i| holds(&r[i]))
                    || matching.iter().any(|&i| is(&r[i]))
            })
            .map(|r| {
                let key: Vec<Value> = key_of_row(&rows, r, &index).iter().map(cell_json).collect();
                let title = title.map(|i| title_json(&r[i]));
                if more.is_empty() {
                    json!([key, title])
                } else {
                    json!([
                        key,
                        title,
                        more.iter().map(|&i| cell_json(&r[i])).collect::<Vec<_>>()
                    ])
                }
            })
            .collect();
        Ok(Json(json!({ "table": t.name, "key": index, "rows": list })))
    })
    .await
}

/// `?key=`, and for a read `?missing=null`: a row the realm lacks answers `values: null`
/// (for a reader that asks after rows that may not be there, a text block's next part).
#[derive(Debug, Deserialize)]
pub struct KeyQuery {
    key: String,
    missing: Option<String>,
}

pub(crate) async fn row(
    State(s): State<Arc<AppState>>,
    UrlPath(table): UrlPath<String>,
    Query(q): Query<KeyQuery>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let t = record_table(&table)?;
        let key = parse_key(t, &q.key)?;
        let realm = Realm::open(&s.realm_dir()?)?;
        let (_, rows) = rows::load_row(&realm, t, &key)?;
        let Some(row) = find_row(&rows, &index_columns(t), &key) else {
            if q.missing.as_deref() == Some("null") {
                return Ok(Json(json!({
                    "table": t.name,
                    "key": key.iter().map(cell_json).collect::<Vec<_>>(),
                    "values": Value::Null,
                    "published": Value::Null,
                })));
            }
            return Err(not_found(format!("{} {}", t.name, q.key)));
        };
        // the row's own key, as the record has it: `thieves` for a gang asked for as `THIEVES`
        let key = key_of_row(&rows, row, &index_columns(t));
        let published = match rows::published(&realm, t, &key)? {
            Published::Same => Value::Null,
            Published::Added => json!({ "added": true }),
            Published::Was(was) => {
                // the columns that look different: text up to its NUL, as the editors show it
                let changed: Map<String, Value> = rows
                    .columns
                    .iter()
                    .zip(row.iter().zip(&was))
                    .filter(|(_, (now, then))| cell_json(now) != cell_json(then))
                    .map(|(c, (_, then))| (c.clone(), cell_json(then)))
                    .collect();
                if changed.is_empty() {
                    Value::Null
                } else {
                    json!({ "was": changed })
                }
            }
        };
        Ok(Json(json!({
            "table": t.name,
            "key": key.iter().map(cell_json).collect::<Vec<_>>(),
            "values": rows::row_json(&rows, row),
            "published": published,
        })))
    })
    .await
}

/// `?table=&key=`.
#[derive(Debug, Deserialize)]
pub struct RecordQuery {
    table: String,
    key: String,
}

/// The rows of every table that name a record.
pub(crate) async fn references(
    State(s): State<Arc<AppState>>,
    Query(q): Query<RecordQuery>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let t = record_table(&q.table)?;
        let key = parse_key(t, &q.key)?;
        let realm = Realm::open(&s.realm_dir()?)?;
        let mut tables = refs::Tables::new(&realm);
        if find_row(tables.rows(t)?, &index_columns(t), &key).is_none() {
            return Err(not_found(format!("{} {}", t.name, q.key)));
        }
        let search: Vec<_> = rows::record_tables().collect();
        let json_of = |r: &refs::Reference| {
            json!({
                "table": r.table,
                "key": r.key.iter().map(cell_json).collect::<Vec<_>>(),
                "title": r.title.as_ref().map(title_json),
                "column": r.column,
                "by": r.by,
            })
        };
        // a message's uses say which of its lines each reads, for whom, filled with what
        let (list, more): (Vec<Value>, bool) = match (t.name, key.first().and_then(refs::num)) {
            ("Messages", Some(number)) => {
                let (uses, more) = messages::uses(&mut tables, &search, number)?;
                let list = uses
                    .iter()
                    .map(|u| {
                        let mut v = json_of(&u.reference);
                        v["reads"] = json!(u.reads.as_ref().map(|reads| {
                            reads
                                .iter()
                                .map(|r| json!({ "line": r.line, "when": r.when, "to": r.to, "fills": r.fills }))
                                .collect::<Vec<_>>()
                        }));
                        v
                    })
                    .collect();
                (list, more)
            }
            _ => {
                let found = refs::pointing_at(&mut tables, &search, t, &key)?;
                (found.list.iter().map(json_of).collect(), found.more)
            }
        };
        Ok(Json(json!({
            "table": t.name,
            "key": key.iter().map(cell_json).collect::<Vec<_>>(),
            "references": list,
            "more": more,
        })))
    })
    .await
}

/// `?group=`.
#[derive(Debug, Deserialize)]
pub struct GroupQuery {
    group: i64,
}

/// Where a monster group spawns: its monsters by Index, and the rooms that spawn from it by
/// their Index range ([`refs::spawn_ladder`]).
pub(crate) async fn spawns(
    State(s): State<Arc<AppState>>,
    Query(q): Query<GroupQuery>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let realm = Realm::open(&s.realm_dir()?)?;
        let mut tables = refs::Tables::new(&realm);
        let ladder = refs::spawn_ladder(&mut tables, q.group)?;
        let monsters: Vec<Value> = ladder
            .monsters
            .iter()
            .map(|(n, name, index)| json!([n, name, index]))
            .collect();
        let ranges: Vec<Value> = ladder
            .ranges
            .iter()
            .map(|r| {
                json!({
                    "min": r.min,
                    "max": r.max,
                    "rooms": r.rooms,
                    "maps": r.maps,
                    "names": r.names,
                })
            })
            .collect();
        Ok(Json(json!({
            "group": q.group,
            "monsters": monsters,
            "ranges": ranges,
            "idle": ladder.idle,
        })))
    })
    .await
}

/// `?map=&room=`.
#[derive(Debug, Deserialize)]
pub struct RoomQuery {
    map: i64,
    room: i64,
}

/// What a room spawns ([`refs::room_spawns`]).
pub(crate) async fn room_spawns(
    State(s): State<Arc<AppState>>,
    Query(q): Query<RoomQuery>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let realm = Realm::open(&s.realm_dir()?)?;
        let mut tables = refs::Tables::new(&realm);
        let Some(r) = refs::room_spawns(&mut tables, q.map, q.room)? else {
            return Err(not_found(format!("room {}/{}", q.map, q.room)));
        };
        let mon = |p: &refs::SpawnPick, chance: bool| {
            let mut v = json!({
                "number": p.number,
                "name": p.name,
                "index": p.index,
                "limit": p.limit,
                "regen_hours": p.regen_hours,
                "kind": p.kind,
                "active": p.active,
                "killed": p.killed,
            });
            if chance {
                v["chance"] = json!(p.chance);
            }
            v
        };
        let sp = r.spawning;
        Ok(Json(json!({
            "type": sp.room_type,
            "group": sp.group,
            "min": sp.min,
            "max": sp.max,
            "regen": sp.regen,
            "delay": r.delay,
            "spawns": sp.spawns(),
            "perm": r.perm.as_ref().map(|p| mon(p, false)),
            "control": r.control.as_ref().map(|(room, name, area)| json!({"room": room, "name": name, "max_area": area})),
            "max_area": r.max_area,
            "controls": r.controls,
            "pool": r.pool.iter().map(|p| mon(p, true)).collect::<Vec<_>>(),
        })))
    })
    .await
}

/// The body of a `PUT` or `POST`.
#[derive(Debug, Deserialize)]
pub struct RowBody {
    values: Map<String, Value>,
    /// For an update: what the editor saw in each column it changed, as the row read gave
    /// it. When the record holds something else now (another tab, an agent or a tool changed
    /// it since), nothing is written and the answer is 409, so one edit never silently
    /// replaces another made since the card opened.
    #[serde(default)]
    expect: Option<Map<String, Value>>,
}

/// Whether two cells as the row reads give them are the same: numbers by value (a double
/// read as `5.0` comes back from the browser as `5`).
fn same_cell(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

/// Refuses an update whose `expect`ed values are no longer the record's (see [`RowBody`]).
fn check_expected(
    realm: &Realm,
    table: &str,
    key: &Value,
    expect: &Map<String, Value>,
) -> Result<(), ApiError> {
    let t = record_table(table)?;
    let key = rows::parse_key(t, key)?;
    let (_, rows) = rows::load_row(realm, t, &key)?;
    let Some(row) = find_row(&rows, &index_columns(t), &key) else {
        return Ok(()); // the update itself says it is gone
    };
    let now = rows::row_json(&rows, row);
    let moved: Vec<String> = expect
        .iter()
        .filter_map(|(c, was)| {
            let (name, v) = now.iter().find(|(n, _)| n.eq_ignore_ascii_case(c))?;
            (!same_cell(v, was)).then(|| format!("{name} is now {v}"))
        })
        .collect();
    if moved.is_empty() {
        return Ok(());
    }
    Err(ApiError(
        StatusCode::CONFLICT,
        format!(
            "{} {} changed since you opened it ({}), in another tab or by an agent. \
             Your edits are kept: Save again to put yours over it.",
            t.name,
            rows::key_display(&key),
            moved.join(", ")
        ),
    ))
}

/// `?key=` as the JSON an [`Edit`] takes.
fn key_json(raw: &str) -> Result<Value, ApiError> {
    serde_json::from_str(raw).map_err(|e| bad(format!("key is not JSON: {e}")))
}

/// A key for a person: `12`, `1/5`.
fn key_text(key: &Value) -> String {
    let one = |v: &Value| match v {
        Value::String(s) => s.clone(),
        v => v.to_string(),
    };
    match key {
        Value::Array(parts) => parts.iter().map(one).collect::<Vec<_>>().join("/"),
        v => one(v),
    }
}

/// What a save is, for the history: `Save Items 12`.
fn label(edit: &Edit) -> String {
    match edit {
        Edit::Update { table, key, .. } => format!("Save {table} {}", key_text(key)),
        Edit::Insert { table, .. } => format!("Add to {table}"),
        Edit::Delete { table, key } => format!("Delete {table} {}", key_text(key)),
    }
}

/// Makes an edit under the write lock: one step of the history.
fn commit(s: &AppState, edit: &Edit) -> Result<Value, ApiError> {
    let (_writing, dir) = s.lock_write(false, &label(edit))?;
    let realm = Realm::open(&dir)?;
    Ok(report_json(&rows::commit(&realm, edit)?))
}

pub(crate) async fn update(
    State(s): State<Arc<AppState>>,
    UrlPath(table): UrlPath<String>,
    Query(q): Query<KeyQuery>,
    Json(body): Json<RowBody>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let edit = Edit::Update {
            table,
            key: key_json(&q.key)?,
            values: body.values,
        };
        let (_writing, dir) = s.lock_write(false, &label(&edit))?;
        let realm = Realm::open(&dir)?;
        if let (Some(expect), Edit::Update { table, key, .. }) = (&body.expect, &edit) {
            check_expected(&realm, table, key, expect)?;
        }
        Ok(Json(report_json(&rows::commit(&realm, &edit)?)))
    })
    .await
}

pub(crate) async fn insert(
    State(s): State<Arc<AppState>>,
    UrlPath(table): UrlPath<String>,
    Json(body): Json<RowBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    blocking(move || {
        let edit = Edit::Insert {
            table,
            values: body.values,
        };
        Ok((StatusCode::CREATED, Json(commit(&s, &edit)?)))
    })
    .await
}

pub(crate) async fn remove(
    State(s): State<Arc<AppState>>,
    UrlPath(table): UrlPath<String>,
    Query(q): Query<KeyQuery>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let edit = Edit::Delete {
            table,
            key: key_json(&q.key)?,
        };
        Ok(Json(commit(&s, &edit)?))
    })
    .await
}
