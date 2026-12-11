//! NMR's database tools in the browser: the Database Importer, the Database Deleter, Merge
//! Users and the Universal Modifier, over the same library calls the command line uses.
//!
//! | Route | Answer |
//! |---|---|
//! | `POST /api/tools/import?options={...}` | body: a `.mdb` or NMR JSON export; the import's reports |
//! | `POST /api/tools/delete` | `{table, range?, dry_run}`; the deleter's report |
//! | `POST /api/tools/merge-users?dry_run=` | body: a user file (`.DAT` or `.db`); what was copied |
//! | `POST /api/tools/modify` | a [`Modify`](daydream_nmr::modify::Modify), `dry_run` and `label?` (the history's name for it); every change, then the write's report and the history's `step` |
//! | `POST /api/tools/preset` | one of NMR's fixes ([`Preset`](daydream_nmr::presets::Preset)), `dry_run` and `label?`; as `modify` |
//! | `POST /api/map/dig` | a [`Dig`](daydream_nmr::map::Dig) (`count` digs a line of new rooms; `brush` a seed room they copy, `blank` blank ones) and `dry_run`; as `modify` |
//! | `POST /api/map/stamp` | a [`Stamp`](daydream_nmr::map::Stamp) (`blank`: blank new rooms) and `dry_run`; as `modify`, with `stamp` (`{rooms, exits, joined, left}`) and the history's `step` |
//! | `POST /api/map/set` | a [`Bulk`](daydream_nmr::map::Bulk) (`{map, rooms, values: [[column, value]], what}`) and `dry_run`; as `modify` |
//! | `POST /api/tools/renumber` | a [`Renumber`](daydream_nmr::renumber::Renumber), `dry_run` and `label?`; `{dry_run, tables: [as modify, per table], step}` |
//! | `POST /api/tools/monster-indexes` | `{changes: [`[`IndexChange`](daydream_nmr::presets::IndexChange)`], dry_run, label?}`: the monsters, then the rooms that spawn them; as `renumber` |
//! | `POST /api/tools/exp-to-level` | `{factor, dry_run, label?}`: the experience every level takes, times `factor`, over Classes and Races; as `renumber` |
//! | `POST /api/tools/write-dat` | `{wcc?, out?, backup, dry_run, force}`; `{files: [{stem, dest, action, records}], backup?}` |
//!
//! `options` is JSON: `tables` (names, or absent for all), `ranges` (`[{table, map?, from,
//! to}]`), `skip_existing`, `room_parts` (`all`, `only_items`, `not_items`), `extra_parts`
//! and `dry_run`. Like the editors, the tools write the realm's files: stop the realm first.
//! `write-dat` writes the realm back into its Btrieve files (`daydream write-dat`): `wcc`
//! is the folder the realm was converted from, on the machine the server runs on; left out,
//! the open game's ([`crate::games`]). It is refused while a game runs on the folder, and
//! with an access token only a WCC game Daydream knows may be named, and `out` not at all.

use std::sync::Arc;

use axum::Json;
use axum::body::Bytes;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use daydream_nmr::{ImportOptions, NmrData, Range, RoomParts};
use daydream_store::{Realm, WbtrvDb};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{ApiError, AppState, blocking};

/// The largest file the tools take: a whole realm's `.mdb` is about 64 MB.
pub const MAX_UPLOAD: usize = 512 * 1024 * 1024;

fn bad(msg: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, msg.into())
}

pub(crate) fn internal(e: impl std::fmt::Display) -> ApiError {
    ApiError(StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
}

/// One table's range, as the UI sends it.
#[derive(Debug, Deserialize)]
pub struct RangeJson {
    table: String,
    #[serde(default)]
    map: Option<i64>,
    from: i64,
    to: i64,
}

impl From<RangeJson> for Range {
    fn from(r: RangeJson) -> Self {
        Range {
            table: r.table,
            map: r.map,
            from: r.from,
            to: r.to,
        }
    }
}

/// The importer's options, as the UI sends them.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct ImportJson {
    tables: Option<Vec<String>>,
    ranges: Vec<RangeJson>,
    skip_existing: bool,
    room_parts: Option<String>,
    extra_parts: bool,
    dry_run: bool,
}

/// `?options=`.
#[derive(Debug, Deserialize)]
pub struct ImportQuery {
    #[serde(default)]
    options: Option<String>,
}

/// The file's tables: NMR's JSON export when it parses as JSON, else a `.mdb`.
fn read_export(body: &[u8]) -> Result<NmrData, ApiError> {
    if body.first() == Some(&b'{') {
        return serde_json::from_slice(body)
            .map_err(|e| bad(format!("not a database JSON export: {e}")));
    }
    let dir = tempfile::tempdir().map_err(internal)?;
    let path = dir.path().join("import.mdb");
    std::fs::write(&path, body).map_err(internal)?;
    daydream_nmr::mdb::read(&path).map_err(|e| bad(format!("not a database .mdb export: {e}")))
}

pub(crate) async fn import(
    State(s): State<Arc<AppState>>,
    Query(q): Query<ImportQuery>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let o: ImportJson = match q.options.as_deref() {
            Some(text) => serde_json::from_str(text).map_err(|e| bad(format!("options: {e}")))?,
            None => ImportJson::default(),
        };
        if body.is_empty() {
            return Err(bad("send the .mdb (or JSON export) as the request body"));
        }
        let data = read_export(&body)?;
        let (writing, dir) = s.lock_write(o.dry_run, "Import")?;
        let realm = Realm::open(&dir)?;
        let opts = ImportOptions {
            skip_existing: o.skip_existing,
            dry_run: o.dry_run,
            layout: daydream_nmr::layout_of_realm(&realm),
            like_nmr: false,
            tables: o.tables,
            ranges: o.ranges.into_iter().map(Range::from).collect(),
            room_parts: match o.room_parts.as_deref() {
                None | Some("all") => RoomParts::All,
                Some("only_items") => RoomParts::OnlyItems,
                Some("not_items") => RoomParts::NotItems,
                Some(other) => return Err(bad(format!("room_parts: {other}?"))),
            },
            extra_parts: o.extra_parts,
        };
        let reports = daydream_nmr::import(&realm, &data, &opts).map_err(|e| bad(e.to_string()))?;
        let reports: Vec<Value> = reports
            .iter()
            .map(daydream_nmr::rows::report_json)
            .collect();
        let step = writing.finish();
        Ok(Json(
            json!({ "dry_run": opts.dry_run, "reports": reports, "step": step }),
        ))
    })
    .await
}

/// The body of a delete.
#[derive(Debug, Deserialize)]
pub struct DeleteJson {
    table: String,
    #[serde(default)]
    range: Option<RangeJson>,
    /// Must be true to delete a whole table, so a missing range never empties one.
    #[serde(default)]
    all: bool,
    #[serde(default)]
    dry_run: bool,
}

pub(crate) async fn delete(
    State(s): State<Arc<AppState>>,
    Json(body): Json<DeleteJson>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        if body.range.is_none() && !body.all {
            return Err(bad("give a range, or all: true to delete every record"));
        }
        let (writing, dir) =
            s.lock_write(body.dry_run, &format!("Delete {} records", body.table))?;
        let realm = Realm::open(&dir)?;
        let range = body.range.map(|mut r| {
            r.table = body.table.clone();
            Range::from(r)
        });
        let report = daydream_nmr::delete_range(
            &realm,
            &body.table,
            range.as_ref(),
            daydream_nmr::layout_of_realm(&realm),
            body.dry_run,
        )
        .map_err(|e| bad(e.to_string()))?;
        let step = writing.finish();
        Ok(Json(json!({
            "dry_run": body.dry_run,
            "report": daydream_nmr::rows::report_json(&report),
            "step": step,
        })))
    })
    .await
}

/// `?dry_run=`.
#[derive(Debug, Deserialize)]
pub struct DryRun {
    #[serde(default)]
    dry_run: bool,
}

pub(crate) async fn merge_users(
    State(s): State<Arc<AppState>>,
    Query(q): Query<DryRun>,
    body: Bytes,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        if body.is_empty() {
            return Err(bad("send the user file as the request body"));
        }
        let dir = tempfile::tempdir().map_err(internal)?;
        // a .db is SQLite; anything else is taken for a Btrieve file and converted
        let source_path = if body.starts_with(b"SQLite format 3\0") {
            let p = dir.path().join("users.db");
            std::fs::write(&p, &body).map_err(internal)?;
            p
        } else {
            let dat = dir.path().join("users.dat");
            std::fs::write(&dat, &body).map_err(internal)?;
            let p = dir.path().join("users.db");
            WbtrvDb::convert(&dat, &p).map_err(|e| bad(format!("not a user file: {e}")))?;
            p
        };
        let (writing, dir) = s.lock_write(q.dry_run, "Merge users")?;
        let realm = Realm::open(&dir)?;
        let into_path = realm
            .files_of(daydream_wcc::tables::Table::Users)
            .next()
            .map(|f| f.path.clone())
            .ok_or_else(|| bad("the realm has no user file"))?;
        let source = WbtrvDb::open_read_only(&source_path)?;
        let mut into = WbtrvDb::open(&into_path)?;
        let r = daydream_store::merge::merge(&source, &mut into, q.dry_run)
            .map_err(|e| bad(e.to_string()))?;
        let skipped: Vec<String> = r
            .skipped
            .iter()
            .map(|k| {
                String::from_utf8_lossy(k)
                    .trim_end_matches('\0')
                    .to_string()
            })
            .collect();
        // the source and the realm's user file close before the step is kept
        drop((source, into));
        let step = writing.finish();
        Ok(Json(
            json!({ "dry_run": q.dry_run, "copied": r.copied, "skipped": skipped, "step": step }),
        ))
    })
    .await
}

/// The body of a Universal Modifier run: the run itself, whether to only preview it, and
/// what to call it in the history (left out, [`Modify::label`](daydream_nmr::modify::Modify::label)).
#[derive(Debug, Deserialize)]
pub struct ModifyJson {
    #[serde(flatten)]
    modify: daydream_nmr::modify::Modify,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    label: Option<String>,
}

/// The history's name for a run: the one asked for (trimmed, and not too long), or its own.
fn label_or(asked: Option<String>, own: impl FnOnce() -> String) -> String {
    match asked.as_deref().map(str::trim).filter(|l| !l.is_empty()) {
        Some(l) => l.chars().take(120).collect(),
        None => own(),
    }
}

/// The most changes an answer lists; the count is always whole.
const MAX_LISTED: usize = 2000;

pub(crate) async fn modify(
    State(s): State<Arc<AppState>>,
    Json(body): Json<ModifyJson>,
) -> Result<Json<Value>, ApiError> {
    let label = label_or(body.label, || body.modify.label());
    run_plan(s, body.dry_run, label, move |realm, layout| {
        daydream_nmr::modify::plan(realm, &body.modify, layout).map_err(|e| bad(e.to_string()))
    })
    .await
}

/// The body of one of NMR's fixes: the fix, whether to only preview it, and what to call it
/// in the history (left out, [`Preset::label`](daydream_nmr::presets::Preset::label)).
#[derive(Debug, Deserialize)]
pub struct PresetJson {
    #[serde(flatten)]
    preset: daydream_nmr::presets::Preset,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    label: Option<String>,
}

pub(crate) async fn preset(
    State(s): State<Arc<AppState>>,
    Json(body): Json<PresetJson>,
) -> Result<Json<Value>, ApiError> {
    let label = label_or(body.label, || body.preset.label());
    run_plan(s, body.dry_run, label, move |realm, layout| {
        daydream_nmr::presets::plan(realm, &body.preset, layout).map_err(|e| bad(e.to_string()))
    })
    .await
}

/// The body of a Map Editor dig.
#[derive(Debug, Deserialize)]
pub struct DigJson {
    #[serde(flatten)]
    dig: daydream_nmr::map::Dig,
    #[serde(default)]
    dry_run: bool,
}

pub(crate) async fn dig(
    State(s): State<Arc<AppState>>,
    Json(body): Json<DigJson>,
) -> Result<Json<Value>, ApiError> {
    let label = body.dig.label();
    run_plan(s, body.dry_run, label, move |realm, layout| {
        daydream_nmr::map::dig(realm, layout, &body.dig).map_err(|e| bad(e.to_string()))
    })
    .await
}

/// The body of a stamp from the World map.
#[derive(Debug, Deserialize)]
pub struct StampJson {
    #[serde(flatten)]
    stamp: daydream_nmr::map::Stamp,
    #[serde(default)]
    dry_run: bool,
}

/// Puts a stamp's rooms and exits down as one step of the history, and answers which step,
/// so the map can take the places it drew them in back with it.
pub(crate) async fn stamp(
    State(s): State<Arc<AppState>>,
    Json(body): Json<StampJson>,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let (writing, dir) = s.lock_write(body.dry_run, &body.stamp.label())?;
        let realm = Realm::open(&dir)?;
        let layout = daydream_nmr::layout_of_realm(&realm);
        let (plan, done) = daydream_nmr::map::stamp(&realm, layout, &body.stamp)
            .map_err(|e| bad(e.to_string()))?;
        let report = if body.dry_run {
            None
        } else {
            let r = daydream_nmr::modify::apply(&realm, &plan, layout)
                .map_err(|e| bad(e.to_string()))?;
            Some(daydream_nmr::rows::report_json(&r))
        };
        let step = writing.finish();
        let mut out = plan_json(&plan, body.dry_run, report);
        out["stamp"] = json!(done);
        out["step"] = json!(step);
        Ok(Json(out))
    })
    .await
}

/// The body of a set on rooms picked on the World map.
#[derive(Debug, Deserialize)]
pub struct BulkJson {
    #[serde(flatten)]
    bulk: daydream_nmr::map::Bulk,
    #[serde(default)]
    dry_run: bool,
}

/// Sets fields on the rooms picked on the World map, as one step of the history.
pub(crate) async fn bulk(
    State(s): State<Arc<AppState>>,
    Json(body): Json<BulkJson>,
) -> Result<Json<Value>, ApiError> {
    let label = body.bulk.label();
    run_plan(s, body.dry_run, label, move |realm, layout| {
        daydream_nmr::map::bulk(realm, layout, &body.bulk).map_err(|e| bad(e.to_string()))
    })
    .await
}

/// The body of a Record Number Changer run.
#[derive(Debug, Deserialize)]
pub struct RenumberJson {
    #[serde(flatten)]
    run: daydream_nmr::renumber::Renumber,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    label: Option<String>,
}

/// One plan's answer, as `modify` gives it.
fn plan_json(plan: &daydream_nmr::modify::Plan, dry_run: bool, report: Option<Value>) -> Value {
    let listed = &plan.changes[..plan.changes.len().min(MAX_LISTED)];
    json!({
        "dry_run": dry_run,
        "table": plan.table,
        "changed": plan.changes.len(),
        "records": plan.records(),
        "skipped": plan.skipped,
        "unchanged": plan.unchanged,
        "notes": plan.notes,
        "changes": listed,
        "report": report,
    })
}

pub(crate) async fn renumber(
    State(s): State<Arc<AppState>>,
    Json(body): Json<RenumberJson>,
) -> Result<Json<Value>, ApiError> {
    let label = label_or(body.label, || "Change record numbers".into());
    run_plans(s, body.dry_run, label, move |realm, layout| {
        daydream_nmr::renumber::plan(realm, &body.run, layout).map_err(|e| bad(e.to_string()))
    })
    .await
}

/// The body of a Monster Group/Index Changer run.
#[derive(Debug, Deserialize)]
pub struct IndexesJson {
    changes: Vec<daydream_nmr::presets::IndexChange>,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    label: Option<String>,
}

/// NMR's Monster Group/Index Changer: the monsters move to their new groups and indexes, then
/// the rooms whose ranges spawn them, as NMR runs it, and as one step of the history.
pub(crate) async fn monster_indexes(
    State(s): State<Arc<AppState>>,
    Json(body): Json<IndexesJson>,
) -> Result<Json<Value>, ApiError> {
    use daydream_nmr::presets::{IndexTable, Preset};
    let label = label_or(body.label, || "Move monster groups and indexes".into());
    run_plans(s, body.dry_run, label, move |realm, layout| {
        [IndexTable::Monsters, IndexTable::Rooms]
            .into_iter()
            .map(|table| {
                let fix = Preset::ChangeMonsterIndexes {
                    table,
                    changes: body.changes.clone(),
                };
                daydream_nmr::presets::plan(realm, &fix, layout).map_err(|e| bad(e.to_string()))
            })
            .collect()
    })
    .await
}

/// The body of `exp-to-level`.
#[derive(Debug, Deserialize)]
pub struct ExpToLevelJson {
    factor: f64,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    label: Option<String>,
}

/// The experience every level takes, times `factor`, for every class and race together. A
/// level takes the base times `100 + race EXP % + class EXP %` percent, so the percentages
/// are not multiplied as they are: each class's is scaled on top of 100
/// ([`Op::Over100`](daydream_nmr::modify::Op::Over100)) and each race's plainly, which
/// scales their sum on top of 100 by `factor` for every pairing.
pub(crate) async fn exp_to_level(
    State(s): State<Arc<AppState>>,
    Json(body): Json<ExpToLevelJson>,
) -> Result<Json<Value>, ApiError> {
    use daydream_nmr::modify::{Action, Modify, Op};
    let factor = body.factor;
    if !(factor.is_finite() && factor > 0.0) {
        return Err(bad("the factor must be a number above 0"));
    }
    let label = label_or(body.label, || format!("Experience to level × {factor}"));
    run_plans(s, body.dry_run, label, move |realm, layout| {
        [("Classes", Op::Over100), ("Races", Op::Mul)]
            .into_iter()
            .map(|(table, op)| {
                let m = Modify {
                    table: table.into(),
                    action: Action::Math {
                        columns: vec!["EXP %".into()],
                        op,
                        value: factor,
                        limit: None,
                    },
                    range: None,
                    only: vec![],
                    only_if: vec![],
                };
                daydream_nmr::modify::plan(realm, &m, layout).map_err(|e| bad(e.to_string()))
            })
            .collect()
    })
    .await
}

/// Plans a run over several tables, writes the plans in order unless `dry_run`, and answers
/// with each one's changes and the one step of the history they make together.
async fn run_plans(
    s: Arc<AppState>,
    dry_run: bool,
    label: String,
    plan: impl FnOnce(
        &Realm,
        daydream_types::records::LayoutSet,
    ) -> Result<Vec<daydream_nmr::modify::Plan>, ApiError>
    + Send
    + 'static,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let (writing, dir) = s.lock_write(dry_run, &label)?;
        let realm = Realm::open(&dir)?;
        let layout = daydream_nmr::layout_of_realm(&realm);
        let plans = plan(&realm, layout)?;
        let mut tables = Vec::with_capacity(plans.len());
        for p in &plans {
            let report = if dry_run {
                None
            } else {
                let r = daydream_nmr::modify::apply(&realm, p, layout)
                    .map_err(|e| bad(e.to_string()))?;
                Some(daydream_nmr::rows::report_json(&r))
            };
            tables.push(plan_json(p, dry_run, report));
        }
        let step = writing.finish();
        Ok(Json(
            json!({ "dry_run": dry_run, "tables": tables, "step": step }),
        ))
    })
    .await
}

/// Plans a run, writes it unless `dry_run`, and answers with what changes and the step of the
/// history it made (none for a dry run).
async fn run_plan(
    s: Arc<AppState>,
    dry_run: bool,
    label: String,
    plan: impl FnOnce(
        &Realm,
        daydream_types::records::LayoutSet,
    ) -> Result<daydream_nmr::modify::Plan, ApiError>
    + Send
    + 'static,
) -> Result<Json<Value>, ApiError> {
    blocking(move || {
        let (writing, dir) = s.lock_write(dry_run, &label)?;
        let realm = Realm::open(&dir)?;
        let layout = daydream_nmr::layout_of_realm(&realm);
        let plan = plan(&realm, layout)?;
        let report = if dry_run {
            None
        } else {
            let r = daydream_nmr::modify::apply(&realm, &plan, layout)
                .map_err(|e| bad(e.to_string()))?;
            Some(daydream_nmr::rows::report_json(&r))
        };
        let step = writing.finish();
        let mut out = plan_json(&plan, dry_run, report);
        out["step"] = json!(step);
        Ok(Json(out))
    })
    .await
}

/// The body of `write-dat`.
#[derive(Debug, Deserialize)]
pub struct WriteDatJson {
    /// The WCC folder; left out, the open game's.
    #[serde(default)]
    wcc: Option<String>,
    #[serde(default)]
    out: Option<String>,
    #[serde(default = "yes")]
    backup: bool,
    #[serde(default)]
    dry_run: bool,
    #[serde(default)]
    force: bool,
}

fn yes() -> bool {
    true
}

pub(crate) async fn write_dat(
    State(s): State<Arc<AppState>>,
    Json(body): Json<WriteDatJson>,
) -> Result<Json<Value>, ApiError> {
    use daydream_store::dat::{Action, DatError, WriteOptions};
    blocking(move || {
        let wcc = s.wcc_target(body.wcc.as_deref())?;
        let out = body
            .out
            .map(|o| o.trim().to_string())
            .filter(|o| !o.is_empty())
            .map(std::path::PathBuf::from);
        if out.is_some() && !s.custom_allowed() {
            return Err(crate::games::not_allowed("writing to another folder"));
        }
        if out.is_none() && !body.dry_run {
            let r = crate::games::running::check(&wcc);
            if let Some(by) = r.by {
                return Err(ApiError(
                    StatusCode::CONFLICT,
                    format!(
                        "the game is running on {} ({by}): stop it before writing its files",
                        wcc.display()
                    ),
                ));
            }
        }
        let backup = (out.is_none() && body.backup).then(|| {
            let at = jiff::Zoned::now().strftime("%Y%m%d-%H%M%S").to_string();
            wcc.join(format!("daydream-backup-{at}"))
        });
        let options = WriteOptions {
            out,
            backup: backup.clone(),
            dry_run: body.dry_run,
            force: body.force,
        };
        // the realm is only read here
        let (_writing, dir) = s.lock_write(true, "Write to WCC files")?;
        let realm = Realm::open(&dir)?;
        let written =
            daydream_store::dat::write_dat(&realm, &wcc, &options).map_err(|e| match e {
                DatError::NoSource { .. }
                | DatError::SourceChanged { .. }
                | DatError::Build { .. } => ApiError(StatusCode::CONFLICT, e.to_string()),
                e => internal(e),
            })?;
        let files: Vec<Value> = written
            .iter()
            .map(|w| {
                let (action, records) = match w.action {
                    Action::Unchanged => ("unchanged", None),
                    Action::Updated(n) => ("updated", Some(n)),
                    Action::Rebuilt(n) => ("rebuilt", Some(n)),
                    Action::Rows {
                        changed,
                        added,
                        deleted,
                    } => ("written", Some(changed + added + deleted)),
                };
                json!({
                    "stem": w.stem,
                    "dest": w.dest.display().to_string(),
                    "action": action,
                    "records": records,
                    "merged": w.merged,
                    "skipped": w.skipped,
                })
            })
            .collect();
        let backup = backup
            .filter(|b| b.exists())
            .map(|b| b.display().to_string());
        Ok(Json(
            json!({ "dry_run": body.dry_run, "files": files, "backup": backup }),
        ))
    })
    .await
}
