//! Normalize the two local SWEX file formats. An event is accepted
//! atomically only after every identity and the optional ID order agree.
use super::{by_id, issue, same_identity, same_rolls, same_stats, Sample, LIMIT};
use crate::{
    gear::{self, Profile},
    storage::{err, Store},
    Result,
};
use serde_json::Value;
use std::collections::HashSet;

pub(super) fn positive(v: &Value) -> Option<u64> {
    v.as_u64()
        .or_else(|| v.as_str()?.parse().ok())
        .filter(|x| *x > 0 && *x <= i64::MAX as u64)
}
pub(super) fn rune_id(v: &Value) -> Result<String> {
    positive(v)
        .map(|n| format!("符文-{n}"))
        .ok_or_else(|| "事件缺少有效符文 ID".into())
}
fn ids(list: &Value) -> Result<Vec<String>> {
    let ids = list
        .as_array()
        .ok_or("事件缺少符文 ID 列表")?
        .iter()
        .map(rune_id)
        .collect::<Result<Vec<_>>>()?;
    if ids.is_empty() || ids.len() > 10000 || ids.iter().collect::<HashSet<_>>().len() != ids.len()
    {
        return Err("事件符文数量或编号异常".into());
    }
    Ok(ids)
}
pub fn is_event(v: &Value) -> bool {
    matches!(
        v.get("action").and_then(Value::as_str),
        Some(
            "upgrade_rune"
                | "upgrade_runes"
                | "sell_rune"
                | "sell_craft"
                | "repurchase_rune"
                | "rune_buyback_list"
                | "unequip_rune"
                | "equip_rune"
                | "equip_rune_list"
                | "convert_rune"
                | "amplify_rune"
                | "reappraise_rune"
                | "new_rune"
                | "review_required"
        )
    )
}
impl Store {
    pub fn import_event(&self, v: &Value, modified: u64) -> Result<(String, bool)> {
        let account = positive(&v["wizard_id"])
            .ok_or("事件缺少账号 ID")?
            .to_string();
        let mut b = self.book(&account)?;
        if modified < b.baseline {
            return Ok((account, false));
        }
        let Some(data) = self.latest(&account)? else {
            return Err("请先导入该账号的完整 SWEX 档案".into());
        };
        let mut p: Profile = serde_json::from_str(&data).map_err(err)?;
        b.apply(&mut p);
        let current = by_id(&p);
        let action = v["action"].as_str().ok_or("缺少事件类型")?;
        let at = positive(&v["timestamp"])
            .filter(|t| *t >= 1_000_000_000_000 && *t <= modified.saturating_add(1000))
            .unwrap_or(modified);
        if at < b.baseline && modified.saturating_sub(at) > 1500 {
            return Ok((account, false));
        }
        let mut changed = false;
        match action {
            "upgrade_rune" | "upgrade_runes" | "new_rune" => {
                let raw = if action == "upgrade_runes" {
                    v["runes"].as_array().ok_or("缺少批量强化数据")?.as_slice()
                } else {
                    std::slice::from_ref(&v["rune"])
                };
                if raw.is_empty() || raw.len() > LIMIT {
                    return Err("批量强化结果数量异常".into());
                }
                let mut received = vec![];
                let mut repeated = vec![];
                let mut conflict = false;
                let mut isolated = vec![];
                let mut seen = HashSet::new();
                let mut original = Vec::new();
                for value in raw {
                    let id = rune_id(&value["rune_id"])?;
                    if !seen.insert(id.clone()) {
                        return Err("结果中含重复符文".into());
                    }
                    original.push(id.clone());
                    if value
                        .get("wizard_id")
                        .is_some_and(|x| positive(x).is_none_or(|n| n.to_string() != account))
                    {
                        return Err("账号与符文归属不一致".into());
                    }
                    if b.stale_change(&id, at) {
                        conflict = true;
                        continue;
                    }
                    if b.overlay.get(&id) == Some(&None) || b.sold(&id).is_some() {
                        let before = b.sold(&id).cloned().or_else(|| {
                            b.sessions
                                .iter()
                                .flat_map(|s| s.entries.iter())
                                .filter(|e| e.id == id && e.sold)
                                .find_map(|e| e.after.clone())
                        });
                        let reported = gear::event_rune(value, before.as_ref())?;
                        if action != "new_rune"
                            && !(raw.len() == 1
                                && before.as_ref().is_some_and(|a| {
                                    same_stats(a, &reported) || a.level > reported.level
                                }))
                        {
                            if let Some(sample) = b.quarantine(
                                before,
                                reported,
                                at,
                                "已售出，未确认回购，请核对回购结果或最新整仓",
                            ) {
                                isolated.push(sample);
                            }
                        }
                        conflict = true;
                        continue;
                    }
                    let old = current.get(id.as_str()).copied();
                    if action == "new_rune" && old.is_some() {
                        continue;
                    }
                    let mut g = gear::event_rune(value, old)?;
                    let issue = match old {
                        Some(a) if !same_identity(a, &g) => {
                            if let Some(sample) = b.quarantine(
                                Some(a.clone()),
                                g,
                                at,
                                "同一编号的套装或身份变化，请核对最新整仓",
                            ) {
                                isolated.push(sample);
                            }
                            conflict = true;
                            continue;
                        }
                        Some(a) if a.level >= g.level => {
                            if !same_stats(a, &g) {
                                if a.level == g.level || raw.len() > 1 {
                                    if let Some(sample) = b.quarantine(
                                        Some(a.clone()),
                                        g,
                                        at,
                                        "等级或同档属性冲突，请更新整仓",
                                    ) {
                                        isolated.push(sample);
                                    }
                                }
                                conflict = true;
                            } else if raw.len() > 1 {
                                // A native LiveSync event may precede the matching
                                // plugin batch. Keep its cell, without counting the
                                // upgrade or its rolls a second time.
                                let prior = b.sessions.iter().flat_map(|s| &s.entries).find(|e| {
                                    e.id == id
                                        && e.after.as_ref().is_some_and(|r| same_stats(r, &g))
                                });
                                let mut cell = prior.cloned().unwrap_or_else(|| {
                                    // A 30-file burst can outlive the 12 visible
                                    // sessions. The last milestone is still known.
                                    let before = b.trails.get(&id).and_then(|t| t.last()).cloned();
                                    let issue = match &before {
                                        Some(a) => issue(a, &g),
                                        None => Some("缺少强化前对照".into()),
                                    };
                                    Sample {
                                        id: id.clone(),
                                        position: None,
                                        before,
                                        after: Some(g.clone()),
                                        sold: false,
                                        issue,
                                        screen: false,
                                    }
                                });
                                cell.position = None;
                                repeated.push(cell);
                            }
                            continue;
                        }
                        Some(a) => issue(a, &g),
                        None => Some("缺少原始符文，需完整快照复核".into()),
                    };
                    if let Some(ref reason) = issue {
                        if !g.warnings.contains(reason) {
                            g.warnings.push(reason.clone())
                        }
                    }
                    if action != "new_rune" {
                        received.push(Sample {
                            id: id.clone(),
                            before: old.cloned(),
                            after: Some(g.clone()),
                            position: None,
                            sold: false,
                            issue: issue.clone(),
                            screen: false,
                        });
                    }
                    if old.is_none() {
                        b.arrivals.push(id.clone());
                    }
                    if action != "new_rune" && issue.is_none() {
                        b.release_on_upgrade(&id);
                    }
                    b.overlay.insert(id, Some(g));
                    changed = true;
                }
                for sample in &received {
                    b.remember(sample)
                }
                if !isolated.is_empty() {
                    received.extend(isolated);
                    changed = true;
                }
                if !repeated.is_empty() && (!conflict || changed) {
                    let regroup = !changed
                        && repeated
                            .iter()
                            .all(|e| e.before.is_some() || b.overlay.contains_key(&e.id))
                        && b.sessions.first().is_some_and(|s| {
                            !s.open && s.entries.len() == 1 && seen.contains(&s.entries[0].id)
                        })
                        && !b.sessions.iter().any(|s| {
                            // The same survivors can advance together several
                            // times. Only suppress a batch of the same results.
                            s.entries.len() == seen.len()
                                && s.entries.iter().all(|e| {
                                    seen.contains(&e.id)
                                        && !e.screen
                                        && e.after
                                            .as_ref()
                                            .zip(current.get(e.id.as_str()))
                                            .is_some_and(|(after, now)| same_stats(after, now))
                                })
                        });
                    if changed || regroup {
                        received.extend(repeated);
                        changed = true;
                    }
                }
                let order = if let Some(list) = v.get("rune_id_list") {
                    let order = ids(list)?;
                    if order.len() != seen.len() || order.iter().any(|id| !seen.contains(id)) {
                        return Err("批量 ID 和结果未一一对应".into());
                    }
                    order
                } else {
                    original
                };
                if conflict && !received.is_empty() && received.len() != order.len() {
                    // Preserve a known conflict's position when another event
                    // for the rest of the batch was delivered later.
                    for id in &order {
                        if received.iter().any(|e| &e.id == id) {
                            continue;
                        }
                        if let Some(h) = b.ledger.holds.get(id) {
                            received.push(Sample {
                                id: id.clone(),
                                position: None,
                                before: b
                                    .sold(id)
                                    .cloned()
                                    .or_else(|| current.get(id.as_str()).copied().cloned()),
                                after: Some(h.candidate.clone()),
                                sold: false,
                                issue: Some(h.reason.clone()),
                                screen: false,
                            });
                        }
                    }
                }
                let incomplete = conflict && !received.is_empty() && received.len() != order.len();
                received.sort_by_key(|e| order.iter().position(|id| id == &e.id));
                b.update(
                    if action == "upgrade_rune" {
                        "LiveSync"
                    } else {
                        "SWEX 批量"
                    },
                    received,
                );
                if incomplete {
                    if let Some(s) = b.sessions.first_mut() {
                        s.unexpected = true;
                    }
                }
                // Native events can finish a planned batch just before the
                // plugin supplies the request list. Attach it only to this
                // exact result set, even when there is no new roll.
                if action == "upgrade_runes" && v.get("rune_id_list").is_some() && !conflict {
                    if let Some(batch) = b.sessions.first_mut().filter(|s| {
                        !s.open
                            && !s.unexpected
                            && s.submitted.is_empty()
                            && s.entries.len() == order.len()
                            && s.entries.iter().all(|e| {
                                seen.contains(&e.id)
                                    && !e.screen
                                    && !e.sold
                                    && e.after.as_ref().is_some_and(|g| {
                                        s.goal.is_none_or(|n| g.level == n)
                                            && b.overlay
                                                .get(&e.id)
                                                .and_then(Option::as_ref)
                                                .is_some_and(|now| same_stats(g, now))
                                    })
                            })
                    }) {
                        batch.submitted = order;
                        changed = true;
                    }
                }
            }
            // LiveSync only reports stack IDs here. Do not guess the quantity sold.
            "sell_craft" => {
                changed = p.roster.crafts_known && b.consumption.invalidate();
            }
            "sell_rune" => {
                let cfg = self.saved_config(&account)?;
                if b.tracking.is_some() {
                    let marks: Vec<String> = serde_json::from_str(
                        &self
                            .get(&format!("marks:{account}"))?
                            .unwrap_or_else(|| "[]".into()),
                    )
                    .map_err(err)?;
                    b.prepare(&p, &marks);
                }
                for id in ids(&v["rune_id_list"])? {
                    if let Some(g) = current.get(id.as_str()) {
                        changed |= b.sell(g, at, &cfg);
                    }
                }
                if v.get("list").is_some() {
                    changed |= b.listing(&v["list"], &account, at, false, &current)?;
                }
            }
            "rune_buyback_list" => changed = b.listing(&v["list"], &account, at, true, &current)?,
            "repurchase_rune" => changed = b.repurchase(v, &account, at, &current)?,
            "equip_rune" | "unequip_rune" | "equip_rune_list" => {
                let list = |v: &Value| {
                    if v.as_array().is_some_and(Vec::is_empty) {
                        Ok(vec![])
                    } else {
                        ids(v)
                    }
                };
                let (added, removed) = match action {
                    "equip_rune" => (vec![rune_id(&v["rune_id"])?], vec![]),
                    "unequip_rune" => (vec![], vec![rune_id(&v["rune_id"])?]),
                    _ => (
                        list(&v["equip_rune_id_list"])?,
                        v.get("unequip_rune_id_list")
                            .map(list)
                            .transpose()?
                            .unwrap_or_default(),
                    ),
                };
                let arena = v["arena"].as_bool().unwrap_or(false);
                let owner = positive(&v["mob_id"])
                    .or_else(|| positive(&v["unit_info"]["unit_id"]))
                    .map(|n| n.to_string());
                let label = if arena { "RTA 装备" } else { "已装备" };
                for (id, on) in removed
                    .iter()
                    .filter(|id| !added.contains(id))
                    .map(|id| (id, false))
                    .chain(added.iter().map(|id| (id, true)))
                {
                    let Some(original) = current.get(id.as_str()) else {
                        continue;
                    };
                    let key = format!("{arena}:{id}");
                    if b.ledger.equipment.get(&key).is_some_and(|t| *t > at)
                        || b.stale_change(id, at)
                    {
                        continue;
                    }
                    let mut g = (**original).clone();
                    let target = if arena {
                        &mut g.arena_owner
                    } else {
                        &mut g.owner
                    };
                    if on {
                        if owner.is_some() || !g.protected.iter().any(|s| s == label) {
                            *target = owner.clone();
                        }
                        if !g.protected.iter().any(|s| s == label) {
                            g.protected.push(label.into())
                        }
                    } else {
                        *target = None;
                        g.protected.retain(|s| s != label);
                    }
                    if g != **original {
                        b.ledger.equipment.insert(key, at);
                        b.overlay.insert(id.clone(), Some(g));
                        changed = true;
                    }
                }
            }
            "amplify_rune" | "convert_rune" | "reappraise_rune" => {
                let keys = { vec![rune_id(v.get("rune_id").unwrap_or(&v["rune"]["rune_id"]))?] };
                for id in keys {
                    if let Some(g) = current.get(id.as_str()) {
                        if action != "reappraise_rune" {
                            changed |= b.consumption.observe(&p.roster, v, at, modified);
                        }
                        if action == "amplify_rune" && v["rune"].is_object() {
                            let raw = &v["rune"];
                            if raw
                                .get("rune_id")
                                .map(rune_id)
                                .transpose()?
                                .is_some_and(|v| v != id)
                                || raw.get("wizard_id").is_some_and(|x| {
                                    positive(x).is_none_or(|n| n.to_string() != account)
                                })
                            {
                                return Err("精炼结果与符文或账号不符".into());
                            }
                            // SWEX LiveSync may include the complete rune. An
                            // old stone cannot undo a later, stronger one.
                            if let Ok(next) = gear::event_rune(raw, Some(g)) {
                                if same_rolls(g, &next) {
                                    let downgrade = g.subs.iter().any(|old| {
                                        next.subs
                                            .iter()
                                            .any(|s| s.code == old.code && s.grind < old.grind)
                                    });
                                    if !downgrade && *g != &next {
                                        b.overlay.insert(id, Some(next));
                                        changed = true;
                                    }
                                    continue;
                                }
                            }
                        }
                        let mut g = (*g).clone();
                        let reason = "属性已调整，请同步完整档案";
                        if !g.protected.iter().any(|s| s == reason) {
                            g.protected.push(reason.into());
                            b.overlay.insert(id, Some(g));
                            changed = true;
                        }
                    }
                }
            }
            "review_required" => {
                return Err("收到强化通知，尚无完整属性，请等待或重新导出 SWEX 档案".into())
            }
            _ => return Ok((account, false)),
        }
        if changed {
            b.prune_sales();
            b.last_live = b.last_live.max(modified);
            self.save_book(&account, &mut b)?
        }
        Ok((account, changed))
    }
}
