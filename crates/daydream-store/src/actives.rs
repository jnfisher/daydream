//! Monsters in play keep a copy of their known monster: when MajorMUD makes one, it copies
//! the known monster's name, level, armour, experience, hit points and the rest into the
//! active monster's record (`WCCACMSR`), and shows and fights it from that copy from then on.
//! A known monster's edit reaches the game's file, but a monster already in play (a
//! shopkeeper who never dies, say) would keep its old name and numbers until it dies and
//! comes back, which for some is never.
//!
//! So publishing a world into its game ([`crate::dat::write_dat`],
//! [`crate::game_db::write_db`]) also brings the monsters in play up to date: for each known
//! monster edited, each of its active monsters takes the members the edit changed, and only
//! those (a name one of the known monster's random names gave it is kept unless it was the
//! known name). Hit points and energy follow a changed maximum: one at its maximum goes to
//! the new one, one below it stays, at most the new maximum.

use std::collections::{BTreeMap, HashMap};

use daydream_types::records::LayoutSet;
use daydream_types::records::layout::{Field, Layout};
use daydream_wcc::tables::Table;

use crate::dat::{Change, changes_of};
use crate::db::{StoreError, WbtrvDb};
use crate::journal;
use crate::realm::{Realm, layout_of};

/// The members an active monster copies from its known monster: (active's, known's).
const COPIED: &[(&str, &str)] = &[
    ("level", "level"),
    ("exp", "exp"),
    ("ac", "ac"),
    ("dr", "dr"),
    ("alignment", "alignment"),
    ("followpct", "followpct"),
    ("montype", "montype"),
    ("grouprole", "grouprole"),
    ("hpregen", "hpregen"),
    ("weapon", "weapon"),
    ("wornitem", "wornitem"),
];

/// The known monsters' edits about to be published: by number, (as the edit found it, as
/// it is now). Additions and deletions have no monsters in play to bring up to date.
#[derive(Debug, Default)]
pub(crate) struct KnownEdits {
    set: LayoutSet,
    by_number: HashMap<i64, (Vec<u8>, Vec<u8>)>,
}

impl KnownEdits {
    /// The known-monster edits among `edits` (the base journal's entries, by stem), read
    /// from `realm`.
    pub(crate) fn of(
        realm: &Realm,
        edits: &BTreeMap<String, Vec<journal::Entry>>,
    ) -> Result<Self, StoreError> {
        let set = realm.layout_set();
        let mut by_number = HashMap::new();
        let known = layout_of(Table::Monsters, set);
        let Some(number) = known.field("number") else {
            return Ok(Self { set, by_number });
        };
        for f in realm.files_of(Table::Monsters) {
            let Some(entries) = edits.get(&f.stem) else {
                continue;
            };
            let db = WbtrvDb::open_read_only(&f.path)?;
            for (_, change) in changes_of(&db, entries)? {
                if let Change::Edit { base, now } = change
                    && let (Some(a), Some(b)) = (int(&base, number), int(&now, number))
                    && a == b
                {
                    by_number.insert(a, (base, now));
                }
            }
        }
        Ok(Self { set, by_number })
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.by_number.is_empty()
    }

    /// Brings each of `actives` (active monster records) whose known monster was edited up
    /// to date; returns how many changed.
    pub(crate) fn refresh(&self, actives: &mut [Vec<u8>]) -> usize {
        if self.is_empty() {
            return 0;
        }
        let active = layout_of(Table::ActiveMonsters, self.set);
        let known = layout_of(Table::Monsters, self.set);
        let Some(knownnum) = active.field("knownnum") else {
            return 0;
        };
        let mut changed = 0;
        for record in actives.iter_mut() {
            let Some((base, now)) = int(record, knownnum).and_then(|n| self.by_number.get(&n))
            else {
                continue;
            };
            let before = record.clone();
            refresh_one(record, active, known, base, now);
            if *record != before {
                changed += 1;
            }
        }
        changed
    }
}

fn refresh_one(record: &mut [u8], active: &Layout, known: &Layout, base: &[u8], now: &[u8]) {
    let pair = |a: &str, k: &str| Some((active.field(a)?, known.field(k)?));
    let differs =
        |k: &Field| base.get(k.offset..k.offset + k.size) != now.get(k.offset..k.offset + k.size);
    for &(a, k) in COPIED {
        if let Some((af, kf)) = pair(a, k)
            && differs(kf)
            && let Some(v) = int(now, kf)
        {
            put(record, af, v);
        }
    }
    // the name, unless the monster has one of its random names
    if let Some((af, kf)) = pair("name", "name")
        && differs(kf)
        && text(record, af) == text(base, kf)
    {
        let name = text(now, kf);
        if let Some(slot) = record.get_mut(af.offset..af.offset + af.size) {
            slot.fill(0);
            let n = name.len().min(af.size.saturating_sub(1));
            slot[..n].copy_from_slice(&name[..n]);
        }
    }
    // a maximum, and the current value that follows it
    for (max_a, cur_a, max_k) in [("maxhp", "hp", "maxhp"), ("maxenergy", "energy", "energy")] {
        let (Some((maf, mkf)), Some(caf)) = (pair(max_a, max_k), active.field(cur_a)) else {
            continue;
        };
        if !differs(mkf) {
            continue;
        }
        let (Some(new_max), Some(old_max), Some(cur)) =
            (int(now, mkf), int(record, maf), int(record, caf))
        else {
            continue;
        };
        put(record, maf, new_max);
        put(
            record,
            caf,
            if cur >= old_max {
                new_max
            } else {
                cur.min(new_max)
            },
        );
    }
}

/// A member's value as a little-endian signed number (its first element).
fn int(record: &[u8], f: &Field) -> Option<i64> {
    let b = record.get(f.offset..f.offset + f.elem)?;
    Some(match f.elem {
        1 => i64::from(b[0]),
        2 => i64::from(i16::from_le_bytes([b[0], b[1]])),
        4 => i64::from(i32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        _ => return None,
    })
}

fn put(record: &mut [u8], f: &Field, v: i64) {
    let Some(slot) = record.get_mut(f.offset..f.offset + f.elem) else {
        return;
    };
    match f.elem {
        1 => slot[0] = v as u8,
        2 => slot.copy_from_slice(&(v as i16).to_le_bytes()),
        4 => slot.copy_from_slice(&(v as i32).to_le_bytes()),
        _ => {}
    }
}

/// A text member up to its NUL.
fn text<'a>(record: &'a [u8], f: &Field) -> &'a [u8] {
    let b = record.get(f.offset..f.offset + f.size).unwrap_or(&[]);
    &b[..b.iter().position(|&c| c == 0).unwrap_or(b.len())]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(rec: &mut [u8], l: &Layout, name: &str, v: i64) {
        put(rec, l.field(name).unwrap(), v);
    }
    fn get(rec: &[u8], l: &Layout, name: &str) -> i64 {
        int(rec, l.field(name).unwrap()).unwrap()
    }
    fn named(rec: &mut [u8], l: &Layout, name: &str) {
        let f = l.field("name").unwrap();
        rec[f.offset..f.offset + f.size].fill(0);
        rec[f.offset..f.offset + name.len()].copy_from_slice(name.as_bytes());
    }

    /// Known monster 75 renamed and made tougher: its monster in play follows, keeping
    /// its wounds; another known monster's is left alone; a random name is kept.
    #[test]
    fn monsters_in_play_take_what_the_edit_changed() {
        for s in [LayoutSet::Dos, LayoutSet::Worldgroup] {
            let known = layout_of(Table::Monsters, s);
            let active = layout_of(Table::ActiveMonsters, s);
            let mut base = vec![0u8; known.len];
            set(&mut base, known, "number", 75);
            named(&mut base, known, "Betram");
            set(&mut base, known, "maxhp", 1000);
            set(&mut base, known, "ac", 5);
            set(&mut base, known, "exp", 5);
            let mut now = base.clone();
            named(&mut now, known, "Bertrand");
            set(&mut now, known, "maxhp", 2000);
            set(&mut now, known, "ac", 9);

            let mut mon = vec![0u8; active.len];
            set(&mut mon, active, "knownnum", 75);
            named(&mut mon, active, "Betram");
            set(&mut mon, active, "maxhp", 1000);
            set(&mut mon, active, "hp", 1000);
            set(&mut mon, active, "ac", 5);
            set(&mut mon, active, "exp", 7); // play's own: the edit left exp alone
            let mut hurt = mon.clone();
            set(&mut hurt, active, "hp", 300);
            let mut random = mon.clone();
            named(&mut random, active, "Bob");
            let mut other = mon.clone();
            set(&mut other, active, "knownnum", 76);

            let edits = KnownEdits {
                set: s,
                by_number: HashMap::from([(75, (base, now))]),
            };
            let mut all = vec![mon, hurt, random, other.clone()];
            assert_eq!(edits.refresh(&mut all), 3);
            let name = |r: &[u8]| {
                String::from_utf8_lossy(text(r, active.field("name").unwrap())).into_owned()
            };
            assert_eq!(name(&all[0]), "Bertrand");
            assert_eq!(get(&all[0], active, "ac"), 9);
            assert_eq!(get(&all[0], active, "exp"), 7);
            assert_eq!(
                (get(&all[0], active, "maxhp"), get(&all[0], active, "hp")),
                (2000, 2000)
            );
            assert_eq!(
                (get(&all[1], active, "maxhp"), get(&all[1], active, "hp")),
                (2000, 300)
            );
            assert_eq!(name(&all[2]), "Bob");
            assert_eq!(get(&all[2], active, "ac"), 9);
            assert_eq!(all[3], other);
        }
    }
}
