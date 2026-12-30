//! Stacks are inventory. A craft ID identifies a stack; craft_type_id
//! describes its set, substat and grade. Never infer the former from the latter.
use crate::gear::{id, int, set, Gear};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Craft {
    pub id: String,
    pub group: String,
    pub code: i64,
    pub quality: u8,
    pub ancient: bool,
    pub universal: bool,
    pub gem: bool,
    pub amount: u32,
    pub range: [i32; 2],
}

impl Craft {
    pub fn fits(&self, rune: &Gear) -> bool {
        rune.kind == "符文"
            && self.amount > 0
            && self.ancient == rune.ancient
            && (self.universal || self.group == rune.group)
    }
    fn parse(v: &Value) -> Option<Self> {
        let kind = int(&v["craft_type"]).filter(|v| (1..=6).contains(v))?;
        let spec = id(&v["craft_type_id"])?;
        let set_no = spec / 10000;
        let code = spec / 100 % 100;
        let ancient = kind >= 5;
        let gem = kind % 2 == 1;
        let universal = matches!(kind, 3 | 4);
        let grade = spec % 100 - if ancient { 10 } else { 0 };
        if !(1..=5).contains(&grade) || (set_no == 99) != universal {
            return None;
        }
        let group = if universal { "万能" } else { set(set_no)? };
        Some(Self {
            id: id(&v["craft_item_id"])?.to_string(),
            group: group.into(),
            code,
            quality: grade as u8,
            ancient,
            universal,
            gem,
            amount: u32::try_from(int(&v["amount"])?).ok()?,
            range: range(gem, ancient, code, (grade - 1) as usize)?,
        })
    }
}

fn range(gem: bool, ancient: bool, code: i64, grade: usize) -> Option<[i32; 2]> {
    // Ancient stones have a higher upper endpoint, the same lower bound.
    let (values, extra) = match (gem, code) {
        (false, 1) => (
            [[80, 120], [100, 200], [180, 250], [230, 450], [430, 550]],
            60,
        ),
        (false, 2 | 4 | 6) => ([[1, 3], [2, 5], [3, 6], [4, 7], [5, 10]], 2),
        (false, 3 | 5) => ([[4, 8], [6, 12], [10, 18], [12, 22], [18, 30]], 4),
        (false, 8) => ([[1, 2], [1, 2], [2, 3], [3, 4], [4, 5]], 1),
        (true, 1) => (
            [[100, 150], [130, 220], [200, 310], [290, 420], [400, 580]],
            60,
        ),
        (true, 2 | 4 | 6) => ([[2, 4], [3, 7], [5, 9], [7, 11], [9, 13]], 2),
        (true, 3 | 5) => ([[8, 12], [10, 16], [15, 23], [20, 30], [28, 40]], 4),
        (true, 8) => ([[1, 3], [2, 4], [3, 6], [5, 8], [7, 10]], 1),
        (true, 9) => ([[1, 3], [2, 4], [3, 5], [4, 7], [6, 9]], 1),
        (true, 10) => ([[2, 4], [3, 5], [4, 6], [5, 8], [7, 10]], 2),
        (true, 11 | 12) => ([[2, 4], [3, 6], [5, 8], [6, 9], [8, 11]], 2),
        _ => return None,
    };
    let [lo, hi] = values[grade];
    Some([lo, hi + if ancient { extra } else { 0 }])
}

pub(super) fn gem_limit(code: i64, ancient: bool) -> Option<i32> {
    Some(range(true, ancient, code, 4)?[1])
}

pub(super) fn read(stacks: &[Value]) -> (Vec<Craft>, usize) {
    let mut seen = HashSet::new();
    let duplicate: HashSet<_> = stacks
        .iter()
        .filter_map(|v| id(&v["craft_item_id"]))
        .filter(|n| !seen.insert(*n))
        .collect();
    let mut skipped = 0;
    let mut crafts = vec![];
    for v in stacks {
        let Some(c) = Craft::parse(v)
            .filter(|_| !id(&v["craft_item_id"]).is_some_and(|n| duplicate.contains(&n)))
        else {
            skipped += 1;
            continue;
        };
        if c.amount > 0 {
            crafts.push(c)
        }
    }
    (crafts, skipped)
}

// LiveSync stamps the server response, while AutoSWReview stamps the
// file locally. Pair the two sources one-to-one by outcome and file time.
// A second try from the same source still costs a stone, even on no gain.
#[derive(Debug, Serialize, Deserialize, PartialEq)]
struct Receipt {
    stack: String,
    rune: i64,
    level: i64,
    lines: Vec<[i64; 4]>,
    modified: u64,
    live: Option<u64>,
    review: Option<u64>,
}

impl Receipt {
    fn new(stack: &str, v: &Value, modified: u64) -> Option<Self> {
        let r = &v["rune"];
        let lines = r["sec_eff"].as_array()?;
        if lines.is_empty() || lines.len() > 4 {
            return None;
        }
        let mut stats = Vec::new();
        for x in lines {
            let code = int(&x[0])?;
            if code != 0 {
                stats.push([code, int(&x[1])?, int(&x[2])?, int(&x[3])?]);
            }
        }
        if stats.is_empty() {
            return None;
        }
        Some(Self {
            stack: stack.to_owned(),
            rune: id(&r["rune_id"])?,
            level: int(&r["upgrade_curr"])?,
            lines: stats,
            modified,
            live: None,
            review: None,
        })
    }
    fn same_result(&self, x: &Self) -> bool {
        self.stack == x.stack
            && self.rune == x.rune
            && self.level == x.level
            && self.lines == x.lines
    }
    fn stamp(&mut self, live: bool) -> &mut Option<u64> {
        if live {
            &mut self.live
        } else {
            &mut self.review
        }
    }
}
#[derive(Default, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Consumption {
    spent: BTreeMap<String, (u32, u64)>,
    uncertain: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    recent: Vec<Receipt>,
    #[serde(default)]
    retired_through: u64,
}
impl Consumption {
    pub(crate) fn invalidate(&mut self) -> bool {
        !std::mem::replace(&mut self.uncertain, true)
    }
    pub(crate) fn observe(
        &mut self,
        roster: &super::Roster,
        v: &Value,
        at: u64,
        modified: u64,
    ) -> bool {
        if !roster.crafts_known || modified <= self.retired_through {
            return false;
        }
        let Some(key) = id(&v["craft_id"])
            .or_else(|| id(&v["craft_item_id"]))
            .map(|n| n.to_string())
        else {
            return self.invalidate();
        };
        if let Some(mut receipt) =
            Receipt::new(&key, v, modified).filter(|_| v["action"] == "amplify_rune")
        {
            let live = v["type"] == "raw";
            if self
                .recent
                .iter_mut()
                .any(|x| x.same_result(&receipt) && *x.stamp(live) == Some(at))
            {
                return false;
            }
            for earlier in &mut self.recent {
                if earlier.modified.abs_diff(modified) <= 2000
                    && earlier.same_result(&receipt)
                    && earlier.stamp(live).is_none()
                {
                    *earlier.stamp(live) = Some(at);
                    earlier.modified = earlier.modified.max(modified);
                    // Persist the pairing even if the rune itself did not change.
                    return true;
                }
            }
            *receipt.stamp(live) = Some(at);
            if self.recent.len() >= 32 {
                // The watcher replays the entire live directory on launch.
                // Do not charge old events again once their receipts age out.
                let retired = self.recent.remove(0);
                self.retired_through = self.retired_through.max(retired.modified);
            }
            self.recent.push(receipt);
        } else if self.spent.get(&key).is_some_and(|(_, time)| *time >= at) {
            return false;
        }
        if !roster.crafts.iter().any(|c| c.id == key) {
            return self.invalidate();
        }
        let entry = self.spent.entry(key).or_default();
        entry.0 = entry.0.saturating_add(1);
        entry.1 = entry.1.max(at);
        true
    }
    pub(crate) fn apply(&self, r: &mut super::Roster) {
        r.crafts_uncertain |= self.uncertain;
        for c in &mut r.crafts {
            if let Some((n, _)) = self.spent.get(&c.id) {
                r.crafts_uncertain |= *n > c.amount;
                c.amount = c.amount.saturating_sub(*n);
                r.used = r.used.saturating_add(*n);
            }
        }
        r.crafts.retain(|c| c.amount > 0);
    }
}
