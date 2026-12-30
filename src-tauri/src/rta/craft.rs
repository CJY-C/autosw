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

#[derive(Default, Debug, Serialize, Deserialize, PartialEq)]
pub(crate) struct Consumption {
    // The same AmplifyRune result can appear twice, via two local plugins.
    // Count only explicit stack IDs, and only once per timestamp.
    spent: BTreeMap<String, (u32, u64)>,
    uncertain: bool,
}
impl Consumption {
    pub(crate) fn observe(&mut self, roster: &super::Roster, v: &Value, at: u64) -> bool {
        if !roster.crafts_known {
            return false;
        }
        let key = id(&v["craft_id"])
            .or_else(|| id(&v["craft_item_id"]))
            .map(|n| n.to_string());
        if key
            .as_ref()
            .and_then(|id| self.spent.get(id))
            .is_some_and(|(_, time)| *time >= at)
        {
            return false;
        }
        let Some(c) = roster.crafts.iter().find(|c| Some(&c.id) == key.as_ref()) else {
            return !std::mem::replace(&mut self.uncertain, true);
        };
        let entry = self.spent.entry(c.id.clone()).or_default();
        if entry.1 >= at {
            return false;
        }
        entry.0 = entry.0.saturating_add(1);
        entry.1 = at;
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
