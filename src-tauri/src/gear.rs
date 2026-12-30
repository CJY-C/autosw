use crate::Result;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Stat {
    pub code: i64,
    pub base: f64,
    pub grind: f64,
    pub converted: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Gear {
    pub id: String,
    pub kind: String,
    #[serde(deserialize_with = "crate::gear::read_group")]
    pub group: String,
    pub slot: i64,
    pub stars: i64,
    pub quality: i64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ancient: bool,
    pub level: i64,
    pub main: i64,
    pub value: f64,
    pub innate: Option<(i64, f64)>,
    pub subs: Vec<Stat>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub arena_owner: Option<String>,
    pub protected: Vec<String>,
    pub warnings: Vec<String>,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Profile {
    pub account: String,
    pub name: String,
    pub items: Vec<Gear>,
    #[serde(default)]
    pub roster: crate::rta::Roster,
}

// Six-star main stats grow linearly through +14, with a separate final value.
// Keep these game values independent of editable substat scoring parameters.
pub(crate) fn main_stat(code: i64, level: i64) -> Option<f64> {
    let (base, gain, max) = match code {
        1 => (360, 120, 2448),
        3 | 5 => (22, 8, 160),
        2 | 4 | 6 => (11, 3, 63),
        8 => (7, 2, 42),
        9 => (7, 3, 58),
        10 => (11, 4, 80),
        11 | 12 => (12, 3, 64),
        _ => return None,
    };
    match level {
        0..=14 => Some((base + level * gain) as f64),
        15 => Some(max as f64),
        _ => None,
    }
}

pub(crate) fn next_target(level: i64) -> Option<i64> {
    (0..15).contains(&level).then(|| (level / 3 + 1) * 3)
}

pub(crate) fn int(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str()?.parse().ok())
}
fn number(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| *n >= 0.)
}
fn flag(v: &Value) -> Option<bool> {
    v.as_bool().or_else(|| match int(v)? {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    })
}
pub(crate) fn id(v: &Value) -> Option<i64> {
    int(v).filter(|x| *x > 0)
}
// Old snapshots and custom rules stored translated names rather than set IDs.
pub(crate) fn read_group<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> std::result::Result<String, D::Error> {
    let s = String::deserialize(d)?;
    Ok(match s.as_str() {
        "元气" => "祝福".into(),
        "破坏" => "覆灭".into(),
        "强化" => "发扬".into(),
        "宽容" => "韧性".into(),
        _ => s,
    })
}
pub(crate) fn set(x: i64) -> Option<&'static str> {
    Some(match x {
        1 => "祝福",
        2 => "守护",
        3 => "迅速",
        4 => "刀刃",
        5 => "激怒",
        6 => "集中",
        7 => "忍耐",
        8 => "猛攻",
        10 => "绝望",
        11 => "吸血",
        13 => "暴走",
        14 => "应报",
        15 => "意志",
        16 => "保护",
        17 => "反击",
        18 => "覆灭",
        19 => "斗志",
        20 => "决心",
        21 => "发扬",
        22 => "命中",
        23 => "韧性",
        24 => "封印",
        25 => "无形",
        _ => return None,
    })
}

fn refs(data: &Value, key: &str, field: &str) -> Option<HashSet<i64>> {
    data[key]
        .as_array()?
        .iter()
        .map(|v| id(&v[field]).or_else(|| id(&v["rid"])).or_else(|| id(v)))
        .collect()
}
struct Context {
    art: bool,
    locks: Option<HashSet<i64>>,
    arena: Option<HashSet<i64>>,
}
impl Context {
    fn parse(&self, v: &Value, equipped: bool) -> Result<Gear> {
        let art = self.art;
        let n = |key: &str| int(&v[key]).unwrap_or(-1);
        let raw = if art {
            id(&v["rid"]).or_else(|| id(&v["artifact_id"]))
        } else {
            id(&v["rune_id"])
        }
        .ok_or("装备缺少 ID，未保存快照")?;
        let mut protected = vec![];
        let mut warnings = vec![];
        if equipped || n("occupied_id") > 0 || n("unit_id") > 0 {
            protected.push("已装备".into())
        }
        match &self.arena {
            None => warnings.push("缺少完整 RTA 装备信息".into()),
            Some(s) if s.contains(&raw) => protected.push("RTA 装备".into()),
            _ => (),
        }
        let locked = flag(&v["locked"])
            .or_else(|| flag(&v["is_locked"]))
            .or_else(|| flag(&v["lock"]));
        if locked == Some(true) || self.locks.as_ref().is_some_and(|s| s.contains(&raw)) {
            protected.push("已锁定或标记".into())
        } else if locked.is_none() && self.locks.is_none() {
            warnings.push("锁定状态未知".into())
        }
        let slot = n(if art { "type" } else { "slot_no" });
        let group = if art {
            match (slot, n("attribute"), n("unit_style")) {
                (1, 1..=5, _) => Some(["", "水", "火", "风", "光", "暗"][n("attribute") as usize]),
                (2, _, 1..=4) => {
                    Some(["", "攻击型", "防御型", "体力型", "辅助型"][n("unit_style") as usize])
                }
                _ => None,
            }
        } else {
            set(n("set_id"))
        };
        if group.is_none() {
            warnings.push("未知套装或神器类别".into())
        }
        let stars = if art { 0 } else { n("class") % 10 };
        let rank = if art {
            int(&v["natural_rank"]).unwrap_or(n("rank"))
        } else {
            n("extra")
        };
        let quality = rank % 10;
        if !matches!(rank,1..=5|11..=15) || (!art && !matches!(n("class"), 6 | 16)) {
            warnings.push("未知品质或非六星符文".into())
        }
        let level = n(if art { "level" } else { "upgrade_curr" });
        let pri = &v[if art { "pri_effect" } else { "pri_eff" }];
        let main = int(&pri[0]).unwrap_or(-1);
        let value = number(&pri[1]).unwrap_or(-1.);
        if !(1..=5).contains(&quality)
            || !(0..=15).contains(&level)
            || value <= 0.
            || (!art && (!(1..=6).contains(&slot) || stars != 6))
            || (art && level != 15)
        {
            warnings.push("等级、星级或品质不适用".into())
        }
        let innate = if art {
            None
        } else {
            match int(&v["prefix_eff"][0]) {
                Some(0) | None => None,
                Some(c) => Some((c, number(&v["prefix_eff"][1]).unwrap_or(-1.))),
            }
        };
        let mut subs = Vec::new();
        for e in v[if art { "sec_effects" } else { "sec_eff" }]
            .as_array()
            .ok_or("装备缺少副属性列表")?
        {
            let code = int(&e[0]).unwrap_or(-1);
            if code == 0 {
                continue;
            }
            let base = number(&e[1]).unwrap_or(-1.);
            let grind = if art {
                0.
            } else {
                number(&e[3]).unwrap_or(-1.)
            };
            let changed = int(&e[if art { 4 } else { 2 }]);
            if changed.is_none()
                || (!art && !matches!(changed, Some(0 | 1)))
                || grind < 0.
                || base <= 0.
                || subs.iter().any(|s: &Stat| s.code == code)
            {
                warnings.push("副属性数据不完整或重复".into())
            }
            subs.push(Stat {
                code,
                base,
                grind,
                converted: changed.is_some_and(|x| x != 0),
            })
        }
        if subs.iter().any(|s| s.converted) || n("variation") > 0 {
            protected.push("已转换或使用宝石".into())
        }
        if subs.len() > 4
            || subs.len()
                < if art {
                    4
                } else {
                    (level / 3).max(quality - 1).clamp(0, 4) as usize
                }
        {
            warnings.push("副属性数量异常".into())
        }
        let kind = if art { "神器" } else { "符文" }.to_string();
        Ok(Gear {
            id: format!("{kind}-{raw}"),
            kind,
            group: group.unwrap_or("未知").into(),
            slot,
            stars,
            quality,
            ancient: !art && (n("class") == 16 || (11..=15).contains(&rank)),
            level,
            main,
            value,
            innate,
            subs,
            owner: id(&v["occupied_id"])
                .or_else(|| id(&v["unit_id"]))
                .map(|n| n.to_string()),
            arena_owner: None,
            protected,
            warnings,
        })
    }
}

impl Gear {
    pub fn batch_allowed(&self) -> bool {
        self.protected.iter().all(|reason| reason == "已锁定或标记")
    }
}

pub fn parse(bytes: &[u8]) -> Result<Profile> {
    let data: Value = serde_json::from_slice(bytes.strip_prefix(&[239, 187, 191]).unwrap_or(bytes))
        .map_err(|_| "无法解析 JSON，请确认文件写入完成")?;
    let info = &data["wizard_info"];
    let account = id(&info["wizard_id"])
        .ok_or("请选择 SWEX 完整账号 JSON")?
        .to_string();
    let name = info["wizard_name"].as_str().unwrap_or("召唤师").to_owned();
    let units = data["unit_list"].as_array().ok_or("缺少魔灵列表")?;
    // Preserve the order in the SWEX arrays. String sorting by ID would
    // turn 2, 11, 3 into 11, 2, 3 and destroy a useful tie breaker.
    let mut items: Vec<Gear> = Vec::new();
    let mut positions = HashMap::<String, usize>::new();
    for (key, singular, field) in [
        ("runes", "rune", "rune_id"),
        ("artifacts", "artifact", "artifact_id"),
    ] {
        let ctx = Context {
            art: key == "artifacts",
            locks: refs(&data, &format!("{singular}_lock_list"), field),
            arena: refs(&data, &format!("world_arena_{singular}_equip_list"), field),
        };
        let inventory = data[key]
            .as_array()
            .ok_or_else(|| format!("缺少完整仓库 {key}"))?;
        let mut arena = HashMap::new();
        if let Some(rows) = data[format!("world_arena_{singular}_equip_list")].as_array() {
            for entry in rows {
                if let (Some(gear), Some(owner)) = (
                    id(&entry[field]).or_else(|| id(&entry["rid"])),
                    id(&entry["occupied_id"]).or_else(|| id(&entry["unit_id"])),
                ) {
                    if arena.insert(gear, owner).is_some_and(|old| old != owner) {
                        return Err("RTA 同一装备出现多个归属，请更新整仓".into());
                    }
                }
            }
        }
        let mut add = |v: &Value, unit: Option<&Value>| -> Result<()> {
            let mut gear = ctx.parse(v, unit.is_some())?;
            if let Some(owner) = unit.and_then(|u| id(&u["unit_id"])) {
                if gear.owner.as_ref().is_some_and(|s| *s != owner.to_string()) {
                    return Err("普通装备归属与魔灵不符".into());
                }
                gear.owner = Some(owner.to_string());
            }
            gear.arena_owner = id(&v[field])
                .or_else(|| id(&v["rid"]))
                .and_then(|n| arena.get(&n))
                .map(ToString::to_string);
            if let Some(&index) = positions.get(&gear.id) {
                let prev = &mut items[index];
                for reason in &prev.protected {
                    if !gear.protected.contains(reason) {
                        gear.protected.push(reason.clone())
                    }
                }
                gear.owner = gear.owner.or_else(|| prev.owner.clone());
                if prev.owner.is_none() {
                    prev.owner = gear.owner.clone();
                }
                prev.protected = gear.protected.clone();
                if *prev != gear {
                    return Err(format!("{} 数据冲突", gear.id));
                }
            } else {
                positions.insert(gear.id.clone(), items.len());
                items.push(gear);
            }
            Ok(())
        };
        for v in inventory {
            add(v, None)?
        }
        for unit in units {
            if !unit.is_object() {
                return Err("魔灵记录异常".into());
            }
            if let Some(v) = unit.get(key) {
                for entry in v.as_array().ok_or("已装备列表异常")? {
                    add(entry, Some(unit))?
                }
            }
        }
    }
    if items.is_empty() {
        return Err("未找到装备，保留上次数据".into());
    }
    Ok(Profile {
        account,
        name,
        roster: crate::rta::read(&data, &items),
        items,
    })
}

/// Parse a rune from a local event with the same rules as a full profile.
/// An event cannot clear a protection or supply a missing account-wide list.
pub(crate) fn event_rune(v: &Value, previous: Option<&Gear>) -> Result<Gear> {
    let mut raw = v.clone();
    if let Some(g) = previous {
        let obj = raw.as_object_mut().ok_or("强化结果不是符文对象")?;
        if !obj.contains_key("set_id") {
            let key = (1..=25)
                .find(|k| set(*k) == Some(g.group.as_str()))
                .ok_or("未知套装")?;
            obj.insert("set_id".into(), key.into());
        }
        obj.entry("slot_no").or_insert(g.slot.into());
        obj.entry("class")
            .or_insert((g.stars + if g.ancient { 10 } else { 0 }).into());
        obj.entry("extra").or_insert(g.quality.into());
        if let Some(innate) = g.innate {
            obj.entry("prefix_eff").or_insert(serde_json::json!(innate));
        }
    }
    let ctx = Context {
        art: false,
        locks: previous.map(|_| HashSet::new()),
        arena: previous.map(|_| HashSet::new()),
    };
    let mut gear = ctx.parse(&raw, false)?;
    if !(0..=15).contains(&gear.level) || gear.value <= 0. || gear.main <= 0 || gear.subs.len() > 4
    {
        return Err("强化结果缺少等级、主属性或副属性".into());
    }
    if let Some(old) = previous {
        gear.owner = gear.owner.or_else(|| old.owner.clone());
        gear.arena_owner = old.arena_owner.clone();
        for reason in &old.protected {
            if !gear.protected.contains(reason) {
                gear.protected.push(reason.clone())
            }
        }
        for reason in &old.warnings {
            if !gear.warnings.contains(reason) {
                gear.warnings.push(reason.clone())
            }
        }
    }
    Ok(gear)
}
