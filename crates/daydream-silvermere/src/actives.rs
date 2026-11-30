//! Monsters in play keep a copy of their known monster: when silvermere makes one, as
//! MajorMUD does, it copies the known monster's name, level, armour, experience, hit points
//! and the rest into the active monster's row (`active_monsters`), and shows and fights it
//! from that copy from then on. An export rewrites `monsters`, but a monster already in play
//! (a shopkeeper who never dies) would keep its old name and numbers until it died and came
//! back, which for some is never.
//!
//! So an export also brings the monsters in play up to date, by the rules Daydream's WCC and
//! MBBSEmu publishing follow (`daydream_store::actives`): for each known monster the export
//! changed, each of its active monsters takes the members the change touched, and only those.
//! A name one of its random names gave it is kept unless it was the known name. Hit points
//! and energy follow a changed maximum: one at its maximum goes to the new one, one below it
//! stays, at most the new maximum.
//!
//! This is the database's copy. A silvermere running while it is written (a publish under
//! its hold) keeps its monsters in memory and saves them from there, so it is the reload
//! that must bring those up to date.

use std::collections::HashMap;

use sqlx::Row;

use crate::db::{Db, Result};

/// The members an active monster copies from its known monster, by the same column name in
/// both tables.
const COPIED: &[&str] = &[
    "level",
    "exp",
    "ac",
    "dr",
    "alignment",
    "followpct",
    "montype",
    "grouprole",
    "hpregen",
    "weapon",
    "wornitem",
];

/// The maxima an active monster copies, and the current values that follow them:
/// (active's maximum, active's current, known's).
const MAXIMA: &[(&str, &str, &str)] =
    &[("maxhp", "hp", "maxhp"), ("maxenergy", "energy", "energy")];

/// What each known monster's active monsters copy from it, by number.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Known(HashMap<i64, Copied>);

#[derive(Debug, Clone, PartialEq, Eq)]
struct Copied {
    name: String,
    /// [`COPIED`], then [`MAXIMA`]'s known columns.
    values: Vec<i64>,
}

/// The known monsters as the database has them now.
pub(crate) async fn read(db: &Db) -> Result<Known> {
    let cols: Vec<&str> = COPIED
        .iter()
        .copied()
        .chain(MAXIMA.iter().map(|m| m.2))
        .collect();
    let sql = format!("SELECT number, name, {} FROM monsters", cols.join(", "));
    let rows = sqlx::query(sqlx::AssertSqlSafe(sql))
        .fetch_all(&db.pool())
        .await?;
    let mut out = HashMap::new();
    for r in rows {
        let number: i64 = r.try_get(0)?;
        let name: String = r.try_get(1)?;
        let values = (0..cols.len())
            .map(|i| r.try_get::<i64, _>(i + 2))
            .collect::<std::result::Result<_, _>>()?;
        out.insert(number, Copied { name, values });
    }
    Ok(Known(out))
}

/// Brings the active monsters of each known monster changed from `before` to `after` up to
/// date; returns how many rows changed.
pub(crate) async fn refresh(db: &Db, before: &Known, after: &Known) -> Result<u64> {
    let mut changed = 0;
    for (number, now) in &after.0 {
        let Some(was) = before.0.get(number).filter(|was| *was != now) else {
            continue;
        };
        let mut sets = Vec::new();
        let mut binds: Vec<Bind> = Vec::new();
        let param = |b: Bind, binds: &mut Vec<Bind>| {
            binds.push(b);
            format!("${}", binds.len())
        };
        for (i, col) in COPIED.iter().enumerate() {
            if was.values[i] != now.values[i] {
                let p = param(Bind::Int(now.values[i]), &mut binds);
                sets.push(format!("{col} = {p}"));
            }
        }
        if was.name != now.name {
            let old = param(Bind::Text(was.name.clone()), &mut binds);
            let new = param(Bind::Text(now.name.clone()), &mut binds);
            sets.push(format!(
                "name = CASE WHEN name = {old} THEN {new} ELSE name END"
            ));
        }
        for (j, (max, cur, _)) in MAXIMA.iter().enumerate() {
            let i = COPIED.len() + j;
            if was.values[i] != now.values[i] {
                let p = param(Bind::Int(now.values[i]), &mut binds);
                // the right-hand sides all read the row as it was
                sets.push(format!(
                    "{cur} = CASE WHEN {cur} >= {max} OR {cur} > {p} THEN {p} ELSE {cur} END"
                ));
                sets.push(format!("{max} = {p}"));
            }
        }
        if sets.is_empty() {
            continue;
        }
        let k = param(Bind::Int(*number), &mut binds);
        let sql = format!(
            "UPDATE active_monsters SET {} WHERE knownnum = {k}",
            sets.join(", ")
        );
        let mut q = sqlx::query(sqlx::AssertSqlSafe(sql));
        for b in binds {
            q = match b {
                Bind::Int(v) => q.bind(v),
                Bind::Text(v) => q.bind(v),
            };
        }
        changed += q.execute(&db.pool()).await?.rows_affected();
    }
    Ok(changed)
}

enum Bind {
    Int(i64),
    Text(String),
}
