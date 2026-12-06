//! NMR's Universal Modifier: one change applied to many records at once, planned first so
//! every changed value can be shown before anything is written.
//!
//! A [`Modify`] names a table, an [`Action`], an optional range of records and "only if"
//! [`Condition`]s, as NMR's form does. [`plan`] works out every change from the realm's
//! rows without writing; [`apply`] writes a plan's rows through the strict import, so only
//! the changed values reach the records.
//!
//! The arithmetic is NMR's `DoMath`: `+ - * /`, `%` (the value times percent / 100) and
//! `=`; then the limit ("Limit to <= n" or ">= n"); then VB's `Round`, which rounds halves to
//! even; then the value is held inside its element's type (a 16-bit Integer, a 32-bit
//! Long, a Byte, or an unsigned 32-bit value), as NMR clamps it.

use daydream_store::Realm;
use daydream_types::records::LayoutSet;

use crate::data::{NmrData, NmrRows};
use crate::export::export_table;
use crate::import::{ImportError, ImportOptions, Range, TableReport, import};
use crate::schema::{self, NmrTable, Source, Value, Vb};

/// Arithmetic of the modifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    /// The value times `value` percent.
    Percent,
    Set,
    /// `(100 + value) × by − 100`: a percentage that adds to 100, such as a class's
    /// `EXP %` (a level takes the base times `100 + race + class` percent), scaled as a
    /// whole, so `× 0.5` halves what it stands for: 0 becomes −50, 50 becomes −25.
    #[serde(rename = "over_100")]
    Over100,
}

/// A comparison of the "only if" and limit boxes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cmp {
    Eq,
    Le,
    Ge,
    Ne,
}

impl Cmp {
    fn test(self, a: f64, b: f64) -> bool {
        match self {
            Cmp::Eq => a == b,
            Cmp::Le => a <= b,
            Cmp::Ge => a >= b,
            Cmp::Ne => a != b,
        }
    }
}

/// What to do to each record.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Action {
    /// `columns op value` (one column, or several, such as every `Item Drop % n`), then held
    /// under or over `limit`.
    Math {
        columns: Vec<String>,
        op: Op,
        value: f64,
        #[serde(default)]
        limit: Option<(Cmp, f64)>,
    },
    /// Put `ability` with `value` in the first empty ability slot, unless a slot already
    /// has that ability with that value.
    GiveAbility { ability: i64, value: i64 },
    /// Empty every slot holding `ability` (NMR leaves the value; `clear_value` zeroes it too).
    TakeAbility {
        ability: i64,
        #[serde(default)]
        clear_value: bool,
    },
    /// Apply the arithmetic to the value of every slot holding `ability`.
    ChangeAbility {
        ability: i64,
        op: Op,
        value: f64,
        #[serde(default)]
        limit: Option<(Cmp, f64)>,
    },
    /// Set each column to its value: NMR's Mass Room Editor (and any table's). Text and
    /// numbers alike; a key column cannot be set.
    Set { values: Vec<(String, Value)> },
    /// The arithmetic on the first number of every `keyword` clause of the text block
    /// scripts (`addexp 500`, `givecoins 20 g`): what quests give. Text blocks only.
    Script {
        keyword: String,
        op: Op,
        value: f64,
        #[serde(default)]
        limit: Option<(Cmp, f64)>,
    },
}

/// An "only if" box.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Condition {
    /// `column cmp value`.
    Column {
        column: String,
        cmp: Cmp,
        value: f64,
    },
    /// Some slot holds `ability` with a value that passes `cmp value`.
    HasAbility { ability: i64, cmp: Cmp, value: f64 },
    /// No slot does.
    LacksAbility { ability: i64, cmp: Cmp, value: f64 },
}

/// One run of the modifier.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Modify {
    pub table: String,
    pub action: Action,
    #[serde(default)]
    pub range: Option<Range>,
    /// Only these records of the range, by number (a room's, on the range's map), when any
    /// are listed: the rooms picked on the World map.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only: Vec<i64>,
    #[serde(default)]
    pub only_if: Vec<Condition>,
}

impl Modify {
    /// What the run is called in the history of saves: "Experience × 1.5 on Monsters".
    pub fn label(&self) -> String {
        let t = &self.table;
        let n = |v: f64| {
            let s = format!("{v}");
            s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
        };
        let math = |what: &str, op: Op, v: f64| match op {
            Op::Add if v < 0.0 => format!("{what} − {} on {t}", n(-v)),
            Op::Add => format!("{what} + {} on {t}", n(v)),
            Op::Sub => format!("{what} − {} on {t}", n(v)),
            Op::Mul => format!("{what} × {} on {t}", n(v)),
            Op::Div => format!("{what} ÷ {} on {t}", n(v)),
            Op::Percent => format!("{what} to {}% on {t}", n(v)),
            Op::Set => format!("Set {what} to {} on {t}", n(v)),
            Op::Over100 => format!("{what} (on top of 100) × {} on {t}", n(v)),
        };
        match &self.action {
            Action::Math {
                columns, op, value, ..
            } => {
                let what = match columns.as_slice() {
                    [one] => one.clone(),
                    [first, ..] => {
                        // a numbered family: `Item Drop % 0` .. `Item Drop % 9`
                        let stem = first
                            .trim_end_matches(|c: char| c.is_ascii_digit())
                            .trim_end();
                        if columns.iter().all(|c| c.starts_with(stem)) {
                            stem.to_string()
                        } else {
                            format!("{} fields", columns.len())
                        }
                    }
                    [] => "nothing".into(),
                };
                math(&what, *op, *value)
            }
            Action::ChangeAbility {
                ability, op, value, ..
            } => math(&format!("ability {ability}"), *op, *value),
            Action::GiveAbility { ability, value } => {
                format!("Give ability {ability} ({value}) on {t}")
            }
            Action::TakeAbility { ability, .. } => format!("Take ability {ability} off {t}"),
            Action::Set { values } => match values.as_slice() {
                [(column, _)] => format!("Set {column} on {t}"),
                _ => format!("Set {} fields on {t}", values.len()),
            },
            Action::Script {
                keyword, op, value, ..
            } => math(keyword, *op, *value),
        }
    }
}

/// One changed value.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Change {
    pub key: Vec<Value>,
    pub column: String,
    pub before: Value,
    pub after: Value,
}

/// What a run would do.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize)]
pub struct Plan {
    pub table: String,
    /// Every value that changes.
    pub changes: Vec<Change>,
    /// Records in range the "only if" boxes left out.
    pub skipped: usize,
    /// Records in range the action changed nothing in.
    pub unchanged: usize,
    /// Things worth a look that the run could not change, as NMR logs them.
    pub notes: Vec<String>,
    /// The changed and new rows, whole, for [`apply`].
    #[serde(skip)]
    pub(crate) rows: Option<NmrRows>,
    /// The keys of records to delete.
    #[serde(skip)]
    pub(crate) deletes: Vec<Vec<Value>>,
    /// How many of the deletes are records moved to a new key (their new rows are in
    /// `rows`), so a move counts as one record.
    #[serde(skip)]
    pub(crate) moved: usize,
}

impl Plan {
    /// How many records change, are added or go.
    pub fn records(&self) -> usize {
        self.rows.as_ref().map_or(0, |r| r.rows.len()) + self.deletes.len() - self.moved
    }

    /// Keeps only the changes `keep` keeps: a record's other values go back to what they
    /// were, and a record left with no change drops out of the plan. Deletes are kept.
    pub fn retain(&mut self, t: &NmrTable, mut keep: impl FnMut(&Change) -> bool) {
        let (kept, gone): (Vec<Change>, Vec<Change>) = std::mem::take(&mut self.changes)
            .into_iter()
            .partition(|c| keep(c));
        self.changes = kept;
        let Some(rows) = self.rows.as_mut() else {
            return;
        };
        if gone.is_empty() {
            return;
        }
        let index: Vec<usize> = t
            .index
            .as_ref()
            .map(|i| i.columns.iter().filter_map(|c| rows.position(c)).collect())
            .unwrap_or_default();
        let key_of =
            |row: &[Value]| -> Vec<Value> { index.iter().map(|&i| row[i].clone()).collect() };
        for g in &gone {
            let Some(col) = rows.position(&g.column) else {
                continue;
            };
            if let Some(row) = rows.rows.iter_mut().find(|r| key_of(r) == g.key) {
                row[col] = g.before.clone();
            }
        }
        let still: Vec<Vec<Value>> = self.changes.iter().map(|c| c.key.clone()).collect();
        let before = rows.rows.len();
        rows.rows.retain(|r| still.contains(&key_of(r)));
        self.unchanged += before - rows.rows.len();
    }
}

/// Why a run cannot be planned.
#[derive(Debug, thiserror::Error)]
pub enum ModifyError {
    #[error("no table {0}")]
    NoTable(String),
    #[error("{table} has no column {column}")]
    NoColumn { table: String, column: String },
    #[error("{table}.{column} is not a number")]
    NotNumber { table: String, column: String },
    #[error("{table}.{column} holds whole numbers from {lo} to {hi}, not {value}")]
    OutOfRange {
        table: String,
        column: String,
        value: f64,
        lo: f64,
        hi: f64,
    },
    #[error("{0} has no abilities")]
    NoAbilities(String),
    #[error("{0} is part of the record's key and cannot be set")]
    KeyColumn(String),
    #[error("can't divide by zero")]
    DivideByZero,
    #[error("{0} is not a script command that gives a number")]
    NoKeyword(String),
    #[error("only text blocks hold scripts, not {0}")]
    NotScripts(String),
    #[error(transparent)]
    Export(#[from] crate::export::ExportError),
    #[error(transparent)]
    Import(#[from] ImportError),
}

pub(crate) fn num(v: &Value) -> f64 {
    schema::number(v).unwrap_or(0.0)
}

/// The range a column's element holds, as NMR clamps to it.
pub(crate) fn bounds(t: &NmrTable, column: &str) -> Option<(f64, f64)> {
    let c = t.column(column)?;
    Some(match &c.source {
        Source::Element {
            vb: Vb::Integer, ..
        } => (f64::from(i16::MIN), f64::from(i16::MAX)),
        Source::Element { vb: Vb::Long, .. } => (f64::from(i32::MIN), f64::from(i32::MAX)),
        Source::Element { vb: Vb::Byte, .. } => (0.0, 255.0),
        Source::Unsigned(_) => (0.0, f64::from(u32::MAX)),
        _ => return None,
    })
}

/// NMR's `DoMath`.
fn math(value: f64, op: Op, by: f64, limit: Option<(Cmp, f64)>, (lo, hi): (f64, f64)) -> f64 {
    let mut out = match op {
        Op::Add => value + by,
        Op::Sub => value - by,
        Op::Mul => value * by,
        Op::Div => value / by,
        Op::Percent => value * (by / 100.0),
        Op::Set => by,
        Op::Over100 => (100.0 + value) * by - 100.0,
    };
    match limit {
        Some((Cmp::Le, cap)) if out > cap => out = cap,
        Some((Cmp::Ge, floor)) if out < floor => out = floor,
        _ => {}
    }
    out.round_ties_even().clamp(lo, hi)
}

/// A number in the cell's own form: a Double column stays a Double.
pub(crate) fn cell(like: &Value, n: f64) -> Value {
    match like {
        Value::Double(_) => Value::Double(n),
        _ => Value::Long(n as i32),
    }
}

/// The ability slots of a table: (ability column, value column) positions.
pub(crate) fn slots(rows: &NmrRows) -> Vec<(usize, usize)> {
    (0..)
        .map_while(|i| {
            Some((
                rows.position(&format!("Ability {i}"))?,
                rows.position(&format!("Ability Value {i}"))?,
            ))
        })
        .collect()
}

/// A record's map (rooms only) and number, from its key.
fn number_of(t: &NmrTable, rows: &NmrRows, row: &[Value]) -> (Option<i64>, i64) {
    let index = t.index.as_ref().map(|i| i.columns).unwrap_or(&[]);
    let at = |i: usize| {
        index
            .get(i)
            .and_then(|c| rows.position(c))
            .map(|p| num(&row[p]) as i64)
    };
    if t.table == Some(daydream_wcc::tables::Table::Rooms) {
        (at(0), at(1).unwrap_or(0))
    } else {
        (None, at(0).unwrap_or(0))
    }
}

fn in_range(t: &NmrTable, rows: &NmrRows, row: &[Value], range: &Range) -> bool {
    let (map, number) = number_of(t, rows, row);
    range.map.is_none_or(|m| Some(m) == map) && (range.from..=range.to).contains(&number)
}

fn passes(rows: &NmrRows, slots: &[(usize, usize)], row: &[Value], c: &Condition) -> bool {
    match c {
        Condition::Column { column, cmp, value } => rows
            .position(column)
            .is_some_and(|i| cmp.test(num(&row[i]), *value)),
        Condition::HasAbility {
            ability,
            cmp,
            value,
        } => slots
            .iter()
            .any(|&(a, v)| num(&row[a]) as i64 == *ability && cmp.test(num(&row[v]), *value)),
        Condition::LacksAbility {
            ability,
            cmp,
            value,
        } => !slots
            .iter()
            .any(|&(a, v)| num(&row[a]) as i64 == *ability && cmp.test(num(&row[v]), *value)),
    }
}

/// Works out every change `m` makes to the realm, writing nothing.
pub fn plan(realm: &Realm, m: &Modify, layout: LayoutSet) -> Result<Plan, ModifyError> {
    let t = schema::table(&m.table)
        .filter(|t| t.table.is_some())
        .ok_or_else(|| ModifyError::NoTable(m.table.clone()))?;
    let rows = export_table(realm, t, layout)?;
    let slots = slots(&rows);
    let no_column = |column: &str| ModifyError::NoColumn {
        table: t.name.to_string(),
        column: column.to_string(),
    };
    // check the action and the boxes before touching a row
    match &m.action {
        Action::Math {
            columns, op, value, ..
        } => {
            for c in columns {
                rows.position(c).ok_or_else(|| no_column(c))?;
                bounds(t, c).ok_or_else(|| ModifyError::NotNumber {
                    table: t.name.to_string(),
                    column: c.clone(),
                })?;
            }
            if *op == Op::Div && *value == 0.0 {
                return Err(ModifyError::DivideByZero);
            }
        }
        Action::ChangeAbility { op, value, .. } if *op == Op::Div && *value == 0.0 => {
            return Err(ModifyError::DivideByZero);
        }
        Action::Script {
            keyword,
            op,
            value,
            limit,
        } => {
            if !SCRIPT_NUMBERS.contains(&keyword.as_str()) {
                return Err(ModifyError::NoKeyword(keyword.clone()));
            }
            if rows.position("Data").is_none() || rows.position("Part #").is_none() {
                return Err(ModifyError::NotScripts(t.name.to_string()));
            }
            if *op == Op::Div && *value == 0.0 {
                return Err(ModifyError::DivideByZero);
            }
            let in_scope = |row: &[Value]| {
                m.range.as_ref().is_none_or(|r| in_range(t, &rows, row, r))
                    && (m.only.is_empty() || m.only.contains(&number_of(t, &rows, row).1))
            };
            return Ok(script_plan(
                t, &rows, keyword, *op, *value, *limit, in_scope,
            ));
        }
        Action::Set { values } => {
            let keys = t.index.as_ref().map(|i| i.columns).unwrap_or(&[]);
            for (c, v) in values {
                let col = t.column(c).ok_or_else(|| no_column(c))?;
                if keys.contains(&c.as_str()) {
                    return Err(ModifyError::KeyColumn(c.clone()));
                }
                let text = matches!(
                    col.ty,
                    schema::ColumnType::Text(_) | schema::ColumnType::Memo
                );
                if text {
                    continue;
                }
                let Ok(n) = schema::number(v) else {
                    return Err(ModifyError::NotNumber {
                        table: t.name.to_string(),
                        column: c.clone(),
                    });
                };
                // a number its record cannot hold would be cut short when written
                if let Some((lo, hi)) = bounds(t, c)
                    && (n.fract() != 0.0 || n < lo || n > hi)
                {
                    return Err(ModifyError::OutOfRange {
                        table: t.name.to_string(),
                        column: c.clone(),
                        value: n,
                        lo,
                        hi,
                    });
                }
            }
        }
        _ if slots.is_empty() => return Err(ModifyError::NoAbilities(t.name.to_string())),
        _ => {}
    }
    for c in &m.only_if {
        match c {
            Condition::Column { column, .. } => {
                rows.position(column).ok_or_else(|| no_column(column))?;
            }
            _ if slots.is_empty() => return Err(ModifyError::NoAbilities(t.name.to_string())),
            _ => {}
        }
    }
    let value_bounds = slots
        .first()
        .and_then(|&(_, v)| bounds(t, &rows.columns[v]))
        .unwrap_or((f64::from(i16::MIN), f64::from(i16::MAX)));
    let only: std::collections::BTreeSet<i64> = m.only.iter().copied().collect();
    let in_scope = |row: &[Value]| {
        m.range.as_ref().is_none_or(|r| in_range(t, &rows, row, r))
            && (only.is_empty() || only.contains(&number_of(t, &rows, row).1))
    };
    let only_if = |row: &[Value]| m.only_if.iter().all(|c| passes(&rows, &slots, row, c));
    let each = |row: &[Value]| -> Step {
        if !in_scope(row) {
            return Step::Out;
        }
        if !only_if(row) {
            return Step::Skip;
        }
        let mut new = row.to_vec();
        match &m.action {
            Action::Math {
                columns,
                op,
                value,
                limit,
            } => {
                for c in columns {
                    let i = rows.position(c).expect("checked");
                    let n = math(
                        num(&row[i]),
                        *op,
                        *value,
                        *limit,
                        bounds(t, c).expect("checked"),
                    );
                    new[i] = cell(&row[i], n);
                }
            }
            Action::GiveAbility { ability, value } => {
                let has = slots.iter().any(|&(a, v)| {
                    num(&row[a]) as i64 == *ability && num(&row[v]) as i64 == *value
                });
                if !has && let Some(&(a, v)) = slots.iter().find(|&&(a, _)| num(&row[a]) == 0.0) {
                    new[a] = cell(&row[a], *ability as f64);
                    new[v] = cell(&row[v], *value as f64);
                }
            }
            Action::TakeAbility {
                ability,
                clear_value,
            } => {
                for &(a, v) in &slots {
                    if num(&row[a]) as i64 == *ability {
                        new[a] = cell(&row[a], 0.0);
                        if *clear_value {
                            new[v] = cell(&row[v], 0.0);
                        }
                    }
                }
            }
            Action::ChangeAbility {
                ability,
                op,
                value,
                limit,
            } => {
                for &(a, v) in &slots {
                    if num(&row[a]) as i64 == *ability {
                        new[v] = cell(
                            &row[v],
                            math(num(&row[v]), *op, *value, *limit, value_bounds),
                        );
                    }
                }
            }
            Action::Set { values } => {
                for (c, v) in values {
                    let i = rows.position(c).expect("checked");
                    new[i] = match (v, &row[i]) {
                        // the same text up to the record's NUL is no change
                        (Value::Text(to), Value::Text(was))
                            if was.split('\0').next() == Some(to) =>
                        {
                            row[i].clone()
                        }
                        (Value::Text(_) | Value::Null, _) => v.clone(),
                        _ => cell(&row[i], num(v)),
                    };
                }
            }
            Action::Script { .. } => unreachable!("planned over whole blocks"),
        }
        Step::Row(new)
    };
    Ok(collect(t, &rows, each))
}

/// The script commands whose first number [`Action::Script`] can change: experience and coins
/// given (both 32-bit).
pub const SCRIPT_NUMBERS: [&str; 2] = ["addexp", "givecoins"];

/// Where the first number of each `keyword` clause of `text` is: its bytes (sign and digits).
/// A clause starts the text, a line, or follows a `:`, and starts with its keyword, as the game
/// reads it ([`crate::script`]); the number follows the keyword's word and white space.
pub fn script_numbers(text: &str, keyword: &str) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let b = text.as_bytes();
    let mut start = 0;
    while start <= text.len() {
        let end = b[start..]
            .iter()
            .position(|&c| c == b':' || c == b'\n')
            .map_or(text.len(), |i| start + i);
        let piece = &text[start..end];
        if crate::script::keyword_of(piece) == Some(keyword_static(keyword)) {
            let after = crate::script::skip_blanks(crate::script::skip_word(piece));
            let at = start + (piece.len() - after.len());
            let mut i = at;
            if matches!(b.get(i), Some(b'-' | b'+')) {
                i += 1;
            }
            let digits = b[i..end].iter().take_while(|c| c.is_ascii_digit()).count();
            if digits > 0 {
                out.push(at..i + digits);
            }
        }
        start = end + 1;
    }
    out
}

fn keyword_static(k: &str) -> &'static str {
    crate::script::KEYWORDS
        .iter()
        .copied()
        .find(|x| *x == k)
        .unwrap_or("")
}

/// A number's place in a part, its new text, and the value before and after.
type Edit = (std::ops::Range<usize>, String, i32, i32);

/// [`Action::Script`] over the text blocks: each block's parts read as one text, so a clause
/// may go on from one part to the next. A number cut by a part's end, or one that would make
/// its part too long, is left as it is and noted.
fn script_plan(
    t: &NmrTable,
    rows: &NmrRows,
    keyword: &str,
    op: Op,
    by: f64,
    limit: Option<(Cmp, f64)>,
    in_scope: impl Fn(&[Value]) -> bool,
) -> Plan {
    use std::collections::BTreeMap;
    let (number, part, data) = (
        rows.position("Number").expect("checked"),
        rows.position("Part #").expect("checked"),
        rows.position("Data").expect("checked"),
    );
    let bounds = (f64::from(i32::MIN), f64::from(i32::MAX));
    let most = daydream_types::TEXTSIZE - 1;
    let id = |row: &[Value]| (num(&row[number]) as i64, num(&row[part]) as i64);
    let mut blocks: BTreeMap<i64, Vec<usize>> = BTreeMap::new();
    let mut plan = Plan {
        table: t.name.to_string(),
        ..Plan::default()
    };
    for (i, row) in rows.rows.iter().enumerate() {
        if in_scope(row) {
            blocks.entry(id(row).0).or_default().push(i);
        }
    }
    let text_of = |row: &[Value]| match &row[data] {
        Value::Text(s) => s.split('\0').next().unwrap_or("").to_string(),
        _ => String::new(),
    };
    let mut changed_rows = Vec::new();
    for (n, mut parts) in blocks {
        parts.sort_by_key(|&i| id(&rows.rows[i]).1);
        let texts: Vec<String> = parts.iter().map(|&i| text_of(&rows.rows[i])).collect();
        let whole = texts.concat();
        let found = script_numbers(&whole, keyword);
        // a block without the command is not counted: it is not what the run is about
        if found.is_empty() {
            continue;
        }
        let mut new = texts.clone();
        // each part's edits, last first so the earlier positions hold
        let mut edits: Vec<Vec<Edit>> = vec![Vec::new(); parts.len()];
        let mut start = 0;
        let spans: Vec<(usize, usize)> = texts
            .iter()
            .map(|p| {
                let s = (start, start + p.len());
                start += p.len();
                s
            })
            .collect();
        for r in found {
            let Some(k) = spans.iter().position(|&(a, b)| r.start >= a && r.end <= b) else {
                plan.notes.push(format!(
                    "Text block #{n}: a {keyword} number runs from one part into the next, left as it is"
                ));
                continue;
            };
            let old = crate::script::leading_int32(&whole[r.clone()]);
            let to = math(f64::from(old), op, by, limit, bounds) as i32;
            if to != old {
                let local = r.start - spans[k].0..r.end - spans[k].0;
                edits[k].push((local, to.to_string(), old, to));
            }
        }
        for (k, e) in edits.iter().enumerate() {
            if e.is_empty() {
                continue;
            }
            let mut s = texts[k].clone();
            for (r, to, _, _) in e.iter().rev() {
                s.replace_range(r.clone(), to);
            }
            if s.len() > most {
                plan.notes.push(format!(
                    "Text block #{n} part {k}: the new numbers would make it longer than a part holds, left as it is"
                ));
                continue;
            }
            new[k] = s;
            let row = &rows.rows[parts[k]];
            let key = vec![row[number].clone(), row[part].clone()];
            for (j, (_, _, old, to)) in e.iter().enumerate() {
                plan.changes.push(Change {
                    key: key.clone(),
                    column: if j == 0 {
                        keyword.to_string()
                    } else {
                        format!("{keyword} ({})", j + 1)
                    },
                    before: Value::Long(*old),
                    after: Value::Long(*to),
                });
            }
            let mut out = row.clone();
            out[data] = Value::Text(new[k].clone());
            changed_rows.push(out);
        }
        plan.unchanged += parts.len() - edits.iter().filter(|e| !e.is_empty()).count();
    }
    plan.rows = Some(NmrRows {
        name: rows.name.clone(),
        columns: rows.columns.clone(),
        rows: changed_rows,
    });
    plan
}

/// What a run does with one record.
pub(crate) enum Step {
    /// Outside the run's range: not counted.
    Out,
    /// Left out by an "only if" box.
    Skip,
    /// The record as the run leaves it.
    Row(Vec<Value>),
}

/// Runs `each` over every row and gathers the changes into a plan.
pub(crate) fn collect(
    t: &NmrTable,
    rows: &NmrRows,
    mut each: impl FnMut(&[Value]) -> Step,
) -> Plan {
    let index: Vec<usize> = t
        .index
        .as_ref()
        .map(|i| i.columns.iter().filter_map(|c| rows.position(c)).collect())
        .unwrap_or_default();
    let mut plan = Plan {
        table: t.name.to_string(),
        ..Plan::default()
    };
    let mut changed_rows = Vec::new();
    for row in &rows.rows {
        let new = match each(row) {
            Step::Out => continue,
            Step::Skip => {
                plan.skipped += 1;
                continue;
            }
            Step::Row(new) => new,
        };
        let key: Vec<Value> = index.iter().map(|&i| row[i].clone()).collect();
        let before = plan.changes.len();
        for (i, (a, b)) in row.iter().zip(&new).enumerate() {
            if a != b {
                plan.changes.push(Change {
                    key: key.clone(),
                    column: rows.columns[i].clone(),
                    before: a.clone(),
                    after: b.clone(),
                });
            }
        }
        if plan.changes.len() == before {
            plan.unchanged += 1;
        } else {
            changed_rows.push(new);
        }
    }
    plan.rows = Some(NmrRows {
        name: rows.name.clone(),
        columns: rows.columns.clone(),
        rows: changed_rows,
    });
    plan
}

/// Writes a plan's changed rows to the realm through the strict import.
pub fn apply(realm: &Realm, plan: &Plan, layout: LayoutSet) -> Result<TableReport, ModifyError> {
    let mut report = match &plan.rows {
        Some(rows) if !rows.rows.is_empty() => {
            let data = NmrData {
                tables: vec![rows.clone()],
            };
            let opts = ImportOptions {
                layout,
                ..ImportOptions::default()
            };
            import(realm, &data, &opts)?
                .into_iter()
                .next()
                .unwrap_or_default()
        }
        _ => TableReport {
            table: plan.table.clone(),
            ..TableReport::default()
        },
    };
    if !plan.deletes.is_empty() {
        let d = crate::import::delete(realm, &plan.table, &plan.deletes, layout)?;
        report.deleted += d.deleted;
        report.errors.extend(d.errors);
    }
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn script_numbers_are_found_as_the_game_reads_clauses() {
        let t = "checkitem 5 10:addexp 500:givecoins 20 g\naddexp  -7\nsay addexp 9:AddExp 3:addexp:addexpx 4";
        let at =
            |k: &str| -> Vec<&str> { script_numbers(t, k).into_iter().map(|r| &t[r]).collect() };
        // a clause starts the text, a line or follows a `:`; a word that merely holds the
        // keyword does not count, nor a clause with no number
        assert_eq!(at("addexp"), ["500", "-7", "3", "4"]);
        assert_eq!(at("givecoins"), ["20"]);
    }

    #[test]
    fn math_is_nmrs() {
        let int = (f64::from(i16::MIN), f64::from(i16::MAX));
        assert_eq!(math(10.0, Op::Add, 5.0, None, int), 15.0);
        assert_eq!(math(10.0, Op::Percent, 150.0, None, int), 15.0);
        assert_eq!(math(0.0, Op::Over100, 0.5, None, int), -50.0);
        assert_eq!(math(50.0, Op::Over100, 0.5, None, int), -25.0);
        assert_eq!(math(-50.0, Op::Over100, 2.0, None, int), 0.0);
        // VB's Round: halves to even
        assert_eq!(math(5.0, Op::Div, 2.0, None, int), 2.0);
        assert_eq!(math(7.0, Op::Div, 2.0, None, int), 4.0);
        assert_eq!(
            math(100.0, Op::Mul, 3.0, Some((Cmp::Le, 250.0)), int),
            250.0
        );
        assert_eq!(math(1.0, Op::Sub, 5.0, Some((Cmp::Ge, 0.0)), int), 0.0);
        assert_eq!(math(30000.0, Op::Mul, 2.0, None, int), 32767.0);
        assert_eq!(math(3.0, Op::Sub, 9.0, None, (0.0, 255.0)), 0.0);
    }

    #[test]
    fn a_run_is_named_for_the_history() {
        let run = |action: serde_json::Value| -> Modify {
            serde_json::from_value(serde_json::json!({"table": "Monsters", "action": action}))
                .unwrap()
        };
        let math = |columns: serde_json::Value, op: &str, value: f64| {
            run(serde_json::json!({"kind": "math", "columns": columns, "op": op, "value": value}))
                .label()
        };
        assert_eq!(
            math(serde_json::json!(["Experience"]), "mul", 1.5),
            "Experience × 1.5 on Monsters"
        );
        assert_eq!(
            math(serde_json::json!(["Experience"]), "add", -10.0),
            "Experience − 10 on Monsters"
        );
        assert_eq!(
            math(
                serde_json::json!(["Item Drop % 0", "Item Drop % 1"]),
                "percent",
                50.0
            ),
            "Item Drop % to 50% on Monsters"
        );
        assert_eq!(
            math(serde_json::json!(["Experience", "Gold"]), "set", 0.0),
            "Set 2 fields to 0 on Monsters"
        );
        assert_eq!(
            run(serde_json::json!({"kind": "take_ability", "ability": 135})).label(),
            "Take ability 135 off Monsters"
        );
    }
}
