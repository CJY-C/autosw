//! Offline SWEX import and RTA planning. Storage uses instance IDs throughout:
//! two copies of the same monster must never share a slot or user preference.
mod advice;
mod catalog;
mod craft;
mod materials;
mod tracking;
pub(crate) use advice::Offer;
pub use advice::{Advice, Need};
pub use timing::Tower;
pub use tracking::{Tracked, Tracking};
mod gaps;
mod names;
mod panel;
mod plan;
mod search;
mod team;
mod timing;
mod wishes;
use crate::gear::{id, int, Gear};
pub(crate) use craft::Consumption;
pub use craft::Craft;
pub use panel::{Equipped, Panel, Stats};
pub use plan::{Build, Plan, Request, Snapshot, SpeedMode, Target};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
pub use wishes::{WishList, WishRequest};

#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub struct Unit {
    pub id: String,
    pub master: i64,
    pub name: String,
    pub attribute: i64,
    pub style: i64,
    pub level: i64,
    pub stars: i64,
    pub favorite: bool,
    pub skills: Vec<[i64; 2]>,
    pub base: Option<Stats>,
    pub relic: Option<[i32; 2]>,
}

#[derive(Default, Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Roster {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub units: Vec<Unit>,
    pub crafts: Vec<Craft>,
    pub mana: Option<i64>,
    pub speed_tower: Option<Tower>,
    pub runes_known: bool,
    pub artifacts_known: bool,
    pub crafts_known: bool,
    pub crafts_uncertain: bool,
    pub skipped_crafts: usize,
    pub skipped_units: usize,
    pub unknown_relics: usize,
    pub used: u32,
}
#[derive(Serialize)]
pub struct Member {
    #[serde(flatten)]
    pub unit: Unit,
    pub leo: bool,
    pub normal: Equipped,
    pub arena: Equipped,
}
#[derive(Serialize)]
pub struct View {
    pub catalog: std::collections::BTreeMap<i64, catalog::Entry>,
    pub role_weights: std::collections::BTreeMap<crate::score::Role, [f64; 8]>,
    pub members: Vec<Member>,
    pub upgrade_cost: [u64; 16],
    #[serde(flatten)]
    pub info: Roster,
}
impl Unit {
    // Unawakened and awakened Wind Dragon Knight. Names and local aliases
    // are editable and cannot identify the passive.
    pub fn is_leo(&self) -> bool {
        matches!(self.master, 16603 | 16613)
    }
}
impl Roster {
    pub(crate) fn view(mut self, items: &[Gear]) -> View {
        let mut normal = HashMap::<&str, Vec<&Gear>>::new();
        let mut arena = HashMap::<&str, Vec<&Gear>>::new();
        for g in items {
            if let Some(id) = g.owner.as_deref() {
                normal.entry(id).or_default().push(g)
            }
            if let Some(id) = g.arena_owner.as_deref() {
                arena.entry(id).or_default().push(g)
            } else if g.protected.iter().any(|p| p == "RTA 装备") {
                if g.kind == "符文" {
                    self.runes_known = false
                } else {
                    self.artifacts_known = false
                }
            }
        }
        let mut members = vec![];
        for unit in std::mem::take(&mut self.units) {
            let key = unit.id.as_str();
            members.push(Member {
                leo: unit.is_leo(),
                normal: panel::equipped(
                    &unit,
                    normal.get(key).map(Vec::as_slice).unwrap_or_default(),
                ),
                arena: panel::equipped(
                    &unit,
                    arena.get(key).map(Vec::as_slice).unwrap_or_default(),
                ),
                unit,
            });
        }
        members.sort_by_key(|m| {
            std::cmp::Reverse((
                m.unit.favorite,
                m.arena.runes.iter().any(Option::is_some),
                m.unit.stars,
                m.unit.level,
            ))
        });
        View {
            catalog: catalog::read(&members),
            role_weights: crate::score::ROLES
                .into_iter()
                .map(|r| (r, gaps::CODES.map(|c| r.weight(c))))
                .collect(),
            upgrade_cost: advice::MANA,
            members,
            info: self,
        }
    }
}

fn favorite_ids(data: &Value) -> HashSet<i64> {
    fn flatten(ids: &mut HashSet<i64>, v: &Value) {
        if let Some(a) = v.as_array() {
            for n in a {
                flatten(ids, n)
            }
        } else if let Some(n) = id(v) {
            ids.insert(n);
        }
    }
    let mut ids = HashSet::new();
    if let Some(groups) = data["favorite_unit_list"].as_array() {
        let has_type = groups.iter().any(|g| int(&g["type"]) == Some(1));
        for g in groups
            .iter()
            .filter(|g| !has_type || int(&g["type"]) == Some(1))
        {
            flatten(&mut ids, &g["unit_id_list"]);
        }
    }
    if ids.is_empty() {
        flatten(&mut ids, &data["world_arena_favorite_unit_id_list"]);
    }
    ids
}
fn base(u: &Value) -> Option<Stats> {
    let read = |key: &str, lo, max| {
        int(&u[key])
            .filter(|n| (lo..=max).contains(n))
            .map(|n| n as i32)
    };
    Some([
        read("con", 1, 100000)? * 15,
        read("atk", 1, 100000)?,
        read("def", 1, 100000)?,
        read("spd", 1, 1000)?,
        read("critical_rate", 0, 100)?,
        read("critical_damage", 0, 1000)?,
        read("resist", 0, 100)?,
        read("accuracy", 0, 100)?,
    ])
}

pub(crate) fn read(data: &Value, items: &[Gear]) -> Roster {
    let mut out = Roster {
        speed_tower: timing::tower(data),
        ..Default::default()
    };
    let fav = favorite_ids(data);
    let units = data["unit_list"].as_array().unwrap();
    let mut seen = HashSet::new();
    let duplicates: HashSet<_> = units
        .iter()
        .filter_map(|u| id(&u["unit_id"]))
        .filter(|n| !seen.insert(*n))
        .collect();
    for u in units {
        let Some(key) = id(&u["unit_id"]).filter(|n| !duplicates.contains(n)) else {
            out.skipped_units += 1;
            continue;
        };
        let master = id(&u["unit_master_id"]).unwrap_or_default();
        let attribute = int(&u["attribute"])
            .filter(|n| (1..=5).contains(n))
            .unwrap_or(master % 10);
        let prefix = ["", "水", "火", "风", "光", "暗"]
            .get(attribute as usize)
            .copied()
            .unwrap_or("");
        let name = if let Some(s) = u["unit_name"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            s.chars().take(40).collect()
        } else if let Some(family) = names::family(master / 100) {
            format!("{prefix}{family}")
        } else if master > 0 {
            format!("{prefix}魔灵 #{master}")
        } else {
            format!("魔灵 #{key}")
        };
        let mut relic = None;
        if let Some(list) = u["relics"].as_array().filter(|a| !a.is_empty()) {
            let eff = &list[0]["pri_effect"];
            if let (Some(c @ 100..=102), Some(n @ 1..=100), 1) =
                (int(&eff[0]), int(&eff[1]), list.len())
            {
                relic = Some([c as i32, n as i32]);
            } else {
                out.unknown_relics += 1
            }
        }
        out.units.push(Unit {
            id: key.to_string(),
            master,
            name,
            attribute,
            style: int(&u["unit_style"]).unwrap_or_default(),
            level: int(&u["unit_level"])
                .filter(|n| (1..=100).contains(n))
                .unwrap_or(0),
            stars: int(&u["class"])
                .filter(|n| (1..=6).contains(n))
                .unwrap_or(0),
            favorite: fav.contains(&key),
            base: base(u),
            relic,
            skills: u["skills"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| Some([id(&s[0])?, int(&s[1])?]))
                .take(10)
                .collect(),
        })
    }
    let arena_complete = |kind: &str, key: &str, gear_key: &str| {
        let assigned: HashMap<_, _> = items
            .iter()
            .filter(|g| g.kind == kind)
            .filter_map(|g| Some((g.id.as_str(), g.arena_owner.as_deref()?)))
            .collect();
        data[key].as_array().is_some_and(|list| {
            list.iter().all(|x| {
                let Some(gear) = id(&x[gear_key]).or_else(|| id(&x["rid"])) else {
                    return false;
                };
                let owner = id(&x["occupied_id"]).or_else(|| id(&x["unit_id"]));
                owner.is_some_and(|n| {
                    assigned.get(format!("{kind}-{gear}").as_str()).copied()
                        == Some(n.to_string().as_str())
                })
            })
        })
    };
    out.runes_known = arena_complete("符文", "world_arena_rune_equip_list", "rune_id");
    out.artifacts_known = arena_complete("神器", "world_arena_artifact_equip_list", "artifact_id");
    out.mana = int(&data["wizard_info"]["wizard_mana"])
        .or_else(|| int(&data["wizard_info"]["mana"]))
        .filter(|n| (0..=9_007_199_254_740_991).contains(n));
    if let Some(list) = data["rune_craft_item_list"].as_array() {
        out.crafts_known = true;
        (out.crafts, out.skipped_crafts) = craft::read(list);
    }
    out
}
