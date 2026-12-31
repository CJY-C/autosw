//! Public numeric game data, shipped offline. One copy per distinct form
//! in the report; never infer a skill level from its position in a list.
use super::Member;
use serde::Serialize;
use serde_json::Value;
use std::{collections::BTreeMap, sync::LazyLock};

static CATALOG: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../data/catalog.json"))
        .expect("validated skill catalog")
});
#[derive(Serialize)]
pub struct Entry {
    pub unit: &'static Value,
    pub skills: Vec<&'static Value>,
}
pub(super) fn read(members: &[Member]) -> BTreeMap<i64, Entry> {
    let mut out = BTreeMap::new();
    for m in members {
        let master = m.unit.master;
        if master <= 0 || out.contains_key(&master) {
            continue;
        }
        let unit = &CATALOG["units"][master.to_string()];
        let Some(refs) = unit["skills"].as_array() else {
            continue;
        };
        let skills = refs
            .iter()
            .filter_map(|id| CATALOG["skills"].get(id.to_string()))
            .collect();
        out.insert(master, Entry { unit, skills });
    }
    out
}
