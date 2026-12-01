//! What the checks find that is not news: the findings the stock 1.11p world itself has (the
//! game ships with them and runs), and the ones a sysop chose to leave alone.
//!
//! Each finding has a print, a hash of what it says about which record: a health check's
//! value (its record, column and the value before and after its fix), an exit that leads
//! nowhere, or a wiring finding's record, column and words. The stock world's prints are kept
//! in `stock-1.11p.prints` (little-endian `u64`s, sorted), made from the stock world by the
//! `write_stock_baseline` test. A finding on a world whose print is there came with the game;
//! edit the record so the finding reads differently and it is news again.
//!
//! Prints left alone are kept beside the working copy in `.daydream/left-alone.json`.

use std::collections::{BTreeSet, HashSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::modify::Change;
use crate::schema::Value;
use crate::wiring::{Finding, Report};

/// A finding's print.
pub type Print = u64;

/// FNV-1a, 64-bit: stable from build to build and machine to machine.
pub fn fnv(s: &str) -> Print {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn num(v: &Value) -> String {
    match v {
        Value::Text(s) => format!("{s:?}"),
        other => crate::schema::number(other)
            .map(|n| n.to_string())
            .unwrap_or_else(|_| format!("{other:?}")),
    }
}

/// A health check's value: `check` would change `c` on `table`.
pub fn of_change(check: &str, table: &str, c: &Change) -> Print {
    let key: Vec<String> = c.key.iter().map(num).collect();
    fnv(&format!(
        "health|{check}|{table}|{}|{}|{}|{}",
        key.join("/"),
        c.column,
        num(&c.before),
        num(&c.after)
    ))
}

/// An exit of a room that leads to a room the world does not have.
pub fn of_exit(map: i64, room: i64, dir: usize, to_map: i64, to: i64) -> Print {
    fnv(&format!("health|exits|{map}/{room}|{dir}|{to_map}/{to}"))
}

/// A wiring finding.
pub fn of_finding(r: &Report, f: &Finding) -> Print {
    let key: Vec<String> = f.about.key.iter().map(i64::to_string).collect();
    fnv(&format!(
        "wiring|{}|{}|{}|{}|{}",
        f.check.id(),
        f.about.table,
        key.join("/"),
        f.column.as_deref().unwrap_or(""),
        r.text(f)
    ))
}

static STOCK_BYTES: &[u8] = include_bytes!("stock-1.11p.prints");

/// The stock 1.11p world's prints.
pub fn stock() -> &'static HashSet<Print> {
    static SET: OnceLock<HashSet<Print>> = OnceLock::new();
    SET.get_or_init(|| {
        STOCK_BYTES
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| u64::from_le_bytes(*c))
            .collect()
    })
}

/// The prints as the baseline file holds them.
pub fn to_bytes(prints: &BTreeSet<Print>) -> Vec<u8> {
    prints.iter().flat_map(|p| p.to_le_bytes()).collect()
}

/// Where a finding stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Standing {
    /// News: worth a look.
    New,
    /// The stock world has it too.
    Stock,
    /// The sysop left it alone.
    Left,
}

impl Standing {
    pub fn id(self) -> &'static str {
        match self {
            Standing::New => "new",
            Standing::Stock => "stock",
            Standing::Left => "left",
        }
    }
}

/// The baseline a world's findings are read against: the stock world's and those left alone.
#[derive(Debug, Clone, Default)]
pub struct Baseline {
    pub left: HashSet<Print>,
}

impl Baseline {
    /// The realm in `dir`'s.
    pub fn of(dir: &Path) -> Baseline {
        Baseline { left: left(dir) }
    }

    /// Where one print stands.
    pub fn standing(&self, p: Print) -> Standing {
        if self.left.contains(&p) {
            Standing::Left
        } else if stock().contains(&p) {
            Standing::Stock
        } else {
            Standing::New
        }
    }

    /// Where something with several prints stands: news if any of them is, else left alone
    /// if any is, else stock.
    pub fn standing_of(&self, prints: &[Print]) -> Standing {
        let s: Vec<Standing> = prints.iter().map(|&p| self.standing(p)).collect();
        if s.is_empty() || s.contains(&Standing::New) {
            Standing::New
        } else if s.contains(&Standing::Left) {
            Standing::Left
        } else {
            Standing::Stock
        }
    }
}

fn left_file(dir: &Path) -> PathBuf {
    dir.join(".daydream").join("left-alone.json")
}

/// The prints the realm in `dir` leaves alone.
pub fn left(dir: &Path) -> HashSet<Print> {
    std::fs::read(left_file(dir))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|v| {
            v.get("left").and_then(|w| w.as_array()).map(|ws| {
                ws.iter()
                    .filter_map(|w| w.as_str())
                    .filter_map(|w| u64::from_str_radix(w, 16).ok())
                    .collect()
            })
        })
        .unwrap_or_default()
}

/// Leaves `prints` alone in the realm in `dir` (or, with `yes` false, takes them back), and
/// gives how many it leaves alone now. The caller keeps two writers apart.
pub fn leave(dir: &Path, prints: &[Print], yes: bool) -> std::io::Result<usize> {
    let mut all: BTreeSet<Print> = left(dir).into_iter().collect();
    for p in prints {
        if yes {
            all.insert(*p);
        } else {
            all.remove(p);
        }
    }
    let file = left_file(dir);
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    let hex: Vec<String> = all.iter().map(|p| format!("{p:016x}")).collect();
    let body = serde_json::json!({ "daydream": "left-alone", "version": 1, "left": hex });
    let tmp = file.with_extension("json.tmp");
    std::fs::write(
        &tmp,
        serde_json::to_vec_pretty(&body).map_err(std::io::Error::other)?,
    )?;
    std::fs::rename(&tmp, &file)?;
    Ok(all.len())
}

/// The prints of every finding on a realm's world, health and wiring: what the stock
/// baseline is made of.
pub fn all_prints(
    realm: &daydream_store::Realm,
    layout: daydream_types::records::LayoutSet,
) -> Result<BTreeSet<Print>, crate::health::HealthError> {
    let mut out = BTreeSet::new();
    for f in crate::health::report(realm, layout)? {
        for item in &f.items {
            out.extend(item.prints.iter().copied());
        }
    }
    let r = crate::wiring::report(realm.dir())?;
    out.extend(r.findings.iter().map(|f| of_finding(&r, f)));
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prints_are_stable() {
        assert_eq!(fnv(""), 0xcbf2_9ce4_8422_2325);
        assert_eq!(fnv("a"), 0xaf63_dc4c_8601_ec8c);
        assert_eq!(of_exit(1, 2, 3, 1, 9), of_exit(1, 2, 3, 1, 9));
        assert_ne!(of_exit(1, 2, 3, 1, 9), of_exit(1, 2, 3, 1, 8));
    }

    #[test]
    fn the_stock_baseline_is_whole_prints() {
        assert_eq!(STOCK_BYTES.len() % 8, 0);
    }

    #[test]
    fn left_alone_is_kept_and_taken_back() {
        let dir = tempfile::tempdir().unwrap();
        assert!(left(dir.path()).is_empty());
        assert_eq!(leave(dir.path(), &[1, 2, 3], true).unwrap(), 3);
        assert_eq!(leave(dir.path(), &[2], false).unwrap(), 2);
        let b = Baseline::of(dir.path());
        assert_eq!(b.standing(1), Standing::Left);
        assert_eq!(b.standing(2), Standing::New);
        assert_eq!(b.standing_of(&[1, 3]), Standing::Left);
        assert_eq!(b.standing_of(&[1, 2]), Standing::New);
    }
}
