//! Inventory membership, availability for repurchase and result cells are
//! independent. A sale never destroys the evidence for an earlier roll.
use super::{by_id, issue, same_identity, same_stats, Book, Gear, Sample, Store};
use crate::{
    gear::{self, Profile},
    score::Config,
    storage::Row,
    Result,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

#[derive(Serialize, Deserialize, Debug, PartialEq, Default, Clone)]
pub(super) struct Ledger {
    pub(super) sales: std::collections::BTreeMap<String, Sale>,
    #[serde(default)]
    pub(super) holds: std::collections::BTreeMap<String, Hold>,
    #[serde(default)]
    pub(super) equipment: std::collections::BTreeMap<String, u64>,
    #[serde(default)]
    listing_ms: u64,
}
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub(super) struct Hold {
    pub(super) at: u64,
    pub(super) candidate: Gear,
    pub(super) reason: String,
}
#[derive(Serialize, Deserialize, Debug, PartialEq, Clone)]
pub(super) struct Sale {
    at: u64,
    gear: Gear,
    trail: Vec<Gear>,
    advice: String,
    listed: Option<u64>,
    #[serde(default)]
    disputed: bool,
    price: Option<u64>,
    rid: Option<String>,
    pub(super) restored: Option<u64>,
    guard: bool,
    count: u32,
}

#[derive(Serialize)]
pub struct SaleView {
    pub at: u64,
    pub row: Row,
    pub advice: String,
    pub listed: Option<u64>,
    pub price: Option<u64>,
    pub restored: Option<u64>,
    pub guard: bool,
    pub count: u32,
    pub conflict: Option<String>,
}
impl Book {
    pub(crate) fn offers(&self) -> Vec<crate::rta::Offer> {
        self.ledger
            .sales
            .values()
            .filter(|s| {
                s.restored.is_none()
                    && s.listed.is_some()
                    && !s.disputed
                    && !self.ledger.holds.contains_key(&s.gear.id)
            })
            .map(|s| crate::rta::Offer {
                gear: s.gear.clone(),
                price: s.price,
            })
            .collect()
    }
    pub(crate) fn protected_purchase(&self, id: &str) -> bool {
        self.ledger.sales.get(id).is_some_and(|s| s.guard)
    }
    pub(super) fn sale_views(&self, cfg: &Config) -> Vec<SaleView> {
        let mut out: Vec<_> = self
            .ledger
            .sales
            .values()
            .map(|s| SaleView {
                at: s.at,
                listed: s.listed,
                price: s.price,
                restored: s.restored,
                guard: s.guard,
                count: s.count,
                row: Row {
                    decision: cfg.evaluate_with(&s.gear, &s.trail),
                    gear: s.gear.clone(),
                },
                advice: s.advice.clone(),
                conflict: self
                    .ledger
                    .holds
                    .get(&s.gear.id)
                    .map(|h| h.reason.clone())
                    .or_else(|| {
                        s.disputed
                            .then(|| "回购列表与出售时属性不符，请重新核对".into())
                    }),
            })
            .collect();
        out.sort_by_key(|s| {
            std::cmp::Reverse(s.restored.unwrap_or(s.at).max(s.listed.unwrap_or(0)))
        });
        out
    }
    pub(super) fn sold(&self, id: &str) -> Option<&Gear> {
        self.ledger
            .sales
            .get(id)
            .filter(|s| s.restored.is_none())
            .map(|s| &s.gear)
    }
    pub(super) fn stale_change(&self, id: &str, at: u64) -> bool {
        self.ledger
            .sales
            .get(id)
            .is_some_and(|s| s.restored.unwrap_or(s.at) > at)
    }
    pub(super) fn release_on_upgrade(&mut self, id: &str) {
        if let Some(s) = self.ledger.sales.get_mut(id) {
            s.guard = false
        }
    }
    pub(super) fn sell(&mut self, g: &Gear, at: u64, cfg: &Config) -> bool {
        let id = &g.id;
        if self.stale_change(id, at)
            || self
                .ledger
                .sales
                .get(id)
                .is_some_and(|s| s.restored == Some(at))
        {
            return false;
        }
        let count = self
            .ledger
            .sales
            .get(id)
            .map_or(1, |s| s.count.saturating_add(1));
        let d = self.evaluate(cfg, g);
        let advice = format!("{} · {}", d.action, d.reasons.join("，"));
        self.ledger.sales.insert(
            id.clone(),
            Sale {
                at,
                gear: g.clone(),
                trail: self.trails.remove(id).unwrap_or_default(),
                advice,
                listed: None,
                disputed: false,
                price: None,
                rid: None,
                restored: None,
                guard: false,
                count,
            },
        );
        self.ledger.holds.remove(id);
        self.arrivals.retain(|key| key != id);
        self.overlay.insert(id.clone(), None);
        for session in &mut self.sessions {
            for e in session.entries.iter_mut().filter(|e| e.id == *id) {
                e.sold = true;
            }
            if session.open && !session.pending() {
                session.open = false;
            }
        }
        true
    }
    pub(super) fn listing(
        &mut self,
        list: &Value,
        account: &str,
        at: u64,
        complete: bool,
        current: &HashMap<&str, &Gear>,
    ) -> Result<bool> {
        let rows = list.as_array().ok_or("回购列表格式无效")?;
        if rows.len() > 1000 {
            return Err("回购列表过大".into());
        }
        if at < self.ledger.listing_ms {
            return Ok(false);
        }
        let mut seen = HashSet::new();
        let mut changed = false;
        for row in rows {
            let raw = &row["rune"];
            let id = checked(raw, account)?;
            if !seen.insert(id.clone()) {
                return Err("回购列表内 ID 重复".into());
            }
            if (current.contains_key(id.as_str()) && self.overlay.get(&id) != Some(&None))
                || self.stale_change(&id, at)
            {
                continue;
            }
            if self
                .ledger
                .sales
                .get(&id)
                .and_then(|s| s.listed)
                .is_some_and(|t| t > at)
            {
                continue;
            }
            let old = self.sold(&id);
            let g = gear::event_rune(raw, old)?;
            if old.is_some_and(|a| !same_stats(a, &g)) {
                if let Some(s) = self.ledger.sales.get_mut(&id) {
                    changed |= !s.disputed;
                    s.disputed = true;
                    s.listed = None;
                    s.price = None;
                }
                continue;
            }
            let sale = self.ledger.sales.entry(id).or_insert_with(|| Sale {
                at: 0,
                gear: g,
                trail: vec![],
                advice: "仅有回购列表，无出售前评分".into(),
                listed: None,
                disputed: false,
                price: None,
                rid: None,
                restored: None,
                guard: false,
                count: 1,
            });
            if sale.restored.is_some() {
                continue;
            }
            let price = super::events::positive(&row["price"]);
            let rid = super::events::positive(&row["rid"]).map(|n| n.to_string());
            if sale.listed != Some(at) || sale.price != price || sale.rid != rid {
                sale.disputed = false;
                sale.listed = Some(at);
                sale.price = price;
                sale.rid = rid;
                changed = true;
            }
        }
        if complete {
            for s in self.ledger.sales.values_mut() {
                if s.listed.is_some_and(|t| t <= at) && !seen.contains(&s.gear.id) {
                    s.listed = None;
                    changed = true;
                }
            }
            changed |= self.ledger.listing_ms != at;
            self.ledger.listing_ms = at;
        }
        Ok(changed)
    }
    /// A late result can fill the original conflicted cell. Do not create
    /// another batch and do not unsell the historical cell.
    fn resolve(&mut self, g: &Gear, at: u64) -> bool {
        let id = &g.id;
        let Some(hold) = self.ledger.holds.get(id) else {
            return false;
        };
        if !same_stats(g, &hold.candidate) || at < hold.at {
            return false;
        }
        self.ledger.holds.remove(id);
        let mut updated = None;
        for s in &mut self.sessions {
            if let Some(e) = s.entries.iter_mut().find(|e| {
                e.id == *id
                    && !e.sold
                    && e.issue.as_deref().is_some_and(|r| r.starts_with("冲突"))
                    && e.after.as_ref().is_some_and(|a| same_stats(a, g))
            }) {
                e.after = Some(g.clone());
                e.issue = e.before.as_ref().and_then(|a| issue(a, g));
                if e.before.is_none() {
                    e.issue = Some("缺少原始属性".into());
                }
                if updated.is_none() {
                    updated = Some(e.clone())
                }
            }
        }
        if let Some(e) = updated {
            self.remember(&e);
        }
        true
    }
    fn restore_history(&mut self, g: &Gear, at: u64) {
        if let Some(s) = self.ledger.sales.get_mut(&g.id) {
            if s.restored.is_some() {
                return;
            }
            if same_stats(&s.gear, g) || issue(&s.gear, g).is_none() {
                self.trails.insert(g.id.clone(), s.trail.clone());
                if g.level > s.gear.level {
                    let trail = self.trails.get_mut(&g.id).unwrap();
                    trail.retain(|r| r.level / 3 < s.gear.level / 3);
                    trail.push(s.gear.clone())
                }
            }
            s.disputed = false;
            s.restored = Some(at);
            s.listed = None;
            s.guard = true;
        }
    }
    pub(super) fn repurchase(
        &mut self,
        event: &Value,
        account: &str,
        at: u64,
        current: &HashMap<&str, &Gear>,
    ) -> Result<bool> {
        let raw = &event["rune"];
        let id = checked(raw, account)?;
        if current.contains_key(id.as_str()) || self.stale_change(&id, at) {
            return Ok(false);
        }
        if let (Some(old), Some(rid)) = (
            self.ledger.sales.get(&id).and_then(|s| s.rid.as_ref()),
            event.get("rid"),
        ) {
            if super::events::positive(rid).map(|n| n.to_string()).as_ref() != Some(old) {
                return Err("回购记录编号不匹配，请核对游戏回购列表".into());
            }
        }
        // Pre-0.7.1 overlays may have only a sold cell.
        let prior = self.sold(&id).or_else(|| {
            self.sessions
                .iter()
                .flat_map(|s| s.entries.iter())
                .filter(|e| e.sold && e.id == id)
                .find_map(|e| e.after.as_ref().or(e.before.as_ref()))
        });
        let mut g = gear::event_rune(raw, prior)?;
        if prior.is_some_and(|old| !same_stats(old, &g)) {
            return Err("回购符文属性与出售记录冲突，已保留原记录，请更新整仓".into());
        }
        if raw
            .get("occupied_type")
            .is_some_and(|x| super::events::positive(x) == Some(3))
        {
            return Err("回购结果仍标为已出售".into());
        }
        self.ledger.sales.entry(id.clone()).or_insert_with(|| Sale {
            at: 0,
            gear: g.clone(),
            trail: vec![],
            advice: "旧版无完整出售记录".into(),
            listed: None,
            disputed: false,
            price: None,
            rid: None,
            restored: None,
            guard: false,
            count: 1,
        });
        self.restore_history(&g, at);
        if let Some(h) = self.ledger.holds.get(&id).cloned() {
            if h.at >= at && issue(&g, &h.candidate).is_none() && self.resolve(&h.candidate, h.at) {
                g = h.candidate;
                self.release_on_upgrade(&id);
            }
        }
        if !self.arrivals.contains(&id) {
            self.arrivals.push(id.clone())
        }
        self.overlay.insert(id, Some(g));
        Ok(true)
    }
    pub(super) fn reconcile_inventory(&mut self, next: &Profile, at: u64) -> HashSet<String> {
        let present = by_id(next);
        let mut reconciled = HashSet::new();
        for (id, g) in &present {
            self.restore_history(g, at);
            if self.resolve(g, at) {
                reconciled.insert((*id).to_string());
            }
        }
        self.ledger.holds.retain(|id, h| {
            h.at > at
                || (present
                    .get(id.as_str())
                    .is_some_and(|g| !same_identity(g, &h.candidate)))
        });
        self.ledger.equipment.clear();
        reconciled
    }
    pub(super) fn quarantine(
        &mut self,
        before: Option<Gear>,
        g: Gear,
        at: u64,
        reason: &str,
    ) -> Option<Sample> {
        let id = g.id.clone();
        if self
            .ledger
            .holds
            .get(&id)
            .is_some_and(|h| h.at > at || same_stats(&h.candidate, &g))
        {
            return None;
        }
        let reason = format!("冲突 · {reason}");
        self.ledger.holds.insert(
            id.clone(),
            Hold {
                at,
                candidate: g.clone(),
                reason: reason.clone(),
            },
        );
        Some(Sample {
            id,
            position: None,
            before,
            after: Some(g),
            sold: false,
            issue: Some(reason),
            screen: false,
        })
    }
    pub(super) fn prune_sales(&mut self) {
        // The game list is bounded. Keep recent receipts, active protections
        // and disputes beyond that limit, without copying all past inventories.
        if self.ledger.sales.len() <= 650 {
            return;
        }
        let mut order: Vec<_> = self
            .ledger
            .sales
            .values()
            .filter(|s| {
                s.listed.is_none() && !s.guard && !self.ledger.holds.contains_key(&s.gear.id)
            })
            .map(|s| (s.restored.unwrap_or(s.at), s.gear.id.clone()))
            .collect();
        order.sort();
        for (_, id) in order.into_iter().take(self.ledger.sales.len() - 600) {
            self.ledger.sales.remove(&id);
        }
    }
}
fn checked(v: &Value, account: &str) -> Result<String> {
    if v.get("wizard_id")
        .is_some_and(|x| super::events::positive(x).is_none_or(|n| n.to_string() != account))
    {
        return Err("回购账号不符".into());
    }
    super::events::rune_id(&v["rune_id"])
}
impl Store {
    pub fn release_buyback(&self, account: &str, id: &str, revision: u64) -> Result<()> {
        let mut b = self.book(account)?;
        if b.revision() != revision || !b.protected_purchase(id) {
            return Err("仓库已更新，请重新核对".into());
        }
        b.release_on_upgrade(id);
        self.save_book(account, &mut b)
    }
}
