//! Read-only batch review. Full SWEX exports are the baseline. Live events
//! update a sparse, account-local overlay; they never replace a full profile.
use crate::{
    gear::{main_stat, next_target, Gear, Profile},
    score::{Config, Decision},
    storage::{err, Row, Store},
    Result,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    time::{SystemTime, UNIX_EPOCH},
};

mod events;
mod lifecycle;
pub use lifecycle::SaleView;
mod stages;
pub use events::is_event;

const LIMIT: usize = 30;
pub fn millis(t: SystemTime) -> u64 {
    t.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Pick {
    pub id: String,
    pub position: usize,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Sample {
    id: String,
    position: Option<usize>,
    before: Option<Gear>,
    after: Option<Gear>,
    sold: bool,
    issue: Option<String>,
    /// A screen estimate belongs to this review, never to the SWEX overlay.
    #[serde(default)]
    screen: bool,
}
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Session {
    number: u64,
    time: u64,
    #[serde(default)]
    started_ms: u64,
    #[serde(default)]
    screen_ms: u64,
    source: String,
    goal: Option<i64>,
    open: bool,
    #[serde(default)]
    unexpected: bool,
    entries: Vec<Sample>,
    // Never overwrite the grid order chosen by the user with the request.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    submitted: Vec<String>,
    #[serde(default)]
    previous: Option<u64>,
}
#[derive(Serialize, Deserialize, Default, Debug, PartialEq)]
pub(crate) struct Book {
    pub(crate) baseline: u64,
    #[serde(default)]
    pub(crate) last_live: u64,
    // At most five known pre-upgrade stages per present rune, even after
    // its batch has aged out of the short display history.
    #[serde(default)]
    trails: BTreeMap<String, Vec<Gear>>,
    revision: u64,
    overlay: BTreeMap<String, Option<Gear>>,
    #[serde(default)]
    arrivals: Vec<String>,
    sessions: Vec<Session>,
    #[serde(default)]
    ledger: lifecycle::Ledger,
    #[serde(default)]
    consumption: crate::rta::Consumption,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) tracking: Option<crate::rta::Tracking>,
    // Only the last complete set per tracked member. A missing roster or
    // temporarily missing slot must not silently clear a no-sale decision.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) last_sets: BTreeMap<String, [String; 6]>,
    #[serde(skip)]
    pub(crate) deferred: std::collections::BTreeSet<String>,
    #[serde(skip)]
    pub(crate) needs: BTreeMap<String, crate::rta::Need>,
    #[serde(skip)]
    pub(crate) stones: crate::score::stock::Index,
}

#[derive(Serialize)]
pub struct Review {
    pub revision: u64,
    pub live: usize,
    pub file_ms: u64,
    pub sessions: Vec<BatchView>,
    pub sales: Vec<SaleView>,
}
#[derive(Serialize)]
pub struct BatchView {
    pub number: u64,
    pub time: u64,
    pub started_ms: u64,
    pub source: String,
    pub goal: Option<i64>,
    pub open: bool,
    pub unexpected: bool,
    pub entries: Vec<ResultView>,
    pub submitted: Vec<String>,
    pub previous: Option<u64>,
}
#[derive(Serialize)]
pub struct ResultView {
    pub id: String,
    pub position: Option<usize>,
    pub before: Option<Row>,
    pub after: Option<Row>,
    pub sold: bool,
    pub issue: Option<String>,
    pub screen: bool,
    pub pending: bool,
    pub repurchased: bool,
}
fn by_id(profile: &Profile) -> HashMap<&str, &Gear> {
    profile
        .items
        .iter()
        .filter(|g| g.kind == "符文")
        .map(|g| (g.id.as_str(), g))
        .collect()
}
fn same_identity(a: &Gear, b: &Gear) -> bool {
    a.id == b.id
        && a.kind == b.kind
        && a.group == b.group
        && a.slot == b.slot
        && a.stars == b.stars
        && a.quality == b.quality
        && a.ancient == b.ancient
        && a.main == b.main
        && a.innate == b.innate
}
fn same_stats(a: &Gear, b: &Gear) -> bool {
    same_identity(a, b)
        && a.level == b.level
        && a.value == b.value
        && a.subs.len() == b.subs.len()
        && a.subs.iter().all(|s| b.subs.contains(s))
}

// A new stone can replace a smaller bonus without changing a single raw
// roll. Preserve the prior milestone observations in that case.
fn same_rolls(a: &Gear, b: &Gear) -> bool {
    same_identity(a, b)
        && a.level == b.level
        && a.value == b.value
        && a.subs.len() == b.subs.len()
        && a.subs.iter().all(|x| {
            b.subs
                .iter()
                .any(|y| x.code == y.code && x.base == y.base && x.converted == y.converted)
        })
}

// A changed grind, conversion, missing stat or second change at a single
// milestone is not evidence of a normal power-up. Never recommend selling it.
fn issue(a: &Gear, b: &Gear) -> Option<String> {
    if !same_identity(a, b) || b.level <= a.level || b.value <= a.value {
        return Some("身份、等级或主属性变化不符".into());
    }
    if b.stars == 6 && b.level == 15 && main_stat(b.main, 15) != Some(b.value) {
        return Some("主属性与六星 +15 数值不符".into());
    }
    let rolls = (b.level.min(12) / 3 - a.level.min(12) / 3) as usize;
    if b.subs.len() < a.subs.len() {
        return Some("原副属性消失".into());
    }
    let mut changes = 0;
    for old in &a.subs {
        let Some(new) = b.subs.iter().find(|s| s.code == old.code) else {
            return Some("原副属性消失".into());
        };
        if old.grind != new.grind || old.converted != new.converted || new.base < old.base {
            return Some("同时发生精炼、转换或数值回退".into());
        }
        changes += usize::from(new.base > old.base);
    }
    changes += b.subs.len() - a.subs.len();
    if changes > rolls || (rolls > 0 && changes == 0) {
        return Some("变化词条数与强化档位不符".into());
    }
    None
}

impl Sample {
    fn waiting_for(&self, goal: Option<i64>) -> bool {
        self.position.is_some()
            && !self.sold
            && goal.is_some_and(|n| self.after.as_ref().is_none_or(|g| g.level < n))
    }
}
impl Session {
    fn pending(&self) -> bool {
        self.entries.iter().any(|e| e.waiting_for(self.goal))
    }
}
impl Book {
    pub(crate) fn contested(&self) -> impl Iterator<Item = &String> {
        self.ledger.holds.keys()
    }
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }
    pub(crate) fn evaluate(&self, cfg: &Config, g: &Gear) -> Decision {
        let mut d = cfg.evaluate_with(
            g,
            self.trails
                .get(&g.id)
                .map(Vec::as_slice)
                .unwrap_or_default(),
        );
        self.stones.annotate(cfg, g, &mut d);
        self.consider_need(cfg, g, &mut d);
        self.guard(g, &mut d);
        d
    }
    fn guard(&self, g: &Gear, d: &mut Decision) {
        if self.ledger.holds.contains_key(&g.id) {
            d.protect(&["冲突待复核".into()])
        }
        if self.protected_purchase(&g.id) {
            if d.action == "出售" {
                d.protect(&["回购防误售".into()])
            } else {
                d.reasons.insert(0, "回购防误售".into());
            }
        }
    }
    fn remember(&mut self, sample: &Sample) {
        let (Some(a), Some(b)) = (&sample.before, &sample.after) else {
            return;
        };
        if sample.issue.is_some() {
            self.trails.remove(&sample.id);
            return;
        }
        let stage = a.level / 3;
        if stage >= b.level / 3 {
            return;
        }
        let trail = self.trails.entry(sample.id.clone()).or_default();
        trail.retain(|g| g.level / 3 < stage);
        trail.push(a.clone());
    }
    pub(crate) fn apply(&self, p: &mut Profile) {
        self.consumption.apply(&mut p.roster);
        if self.overlay.is_empty() {
            return;
        }
        let mut pending = self.overlay.clone();
        p.items.retain_mut(|g| match pending.remove(&g.id) {
            Some(Some(new)) => {
                *g = new;
                true
            }
            Some(None) => false,
            None => true,
        });
        for id in &self.arrivals {
            if let Some(Some(g)) = pending.remove(id) {
                p.items.push(g);
            }
        }
        // Older overlays don't contain arrival order.
        p.items.extend(pending.into_values().flatten());
    }
    pub(crate) fn view(mut self, cfg: &Config, items: &[Row], marks: &[String]) -> Review {
        let current: HashMap<_, _> = items
            .iter()
            .map(|r| (r.gear.id.as_str(), &r.gear))
            .collect();
        let estimates = self.screen_trails();
        let batches = std::mem::take(&mut self.sessions);
        let sales = self.sale_views(cfg);
        let score = |gear: Gear, screen: bool| {
            let history = if screen { &estimates } else { &self.trails };
            let mut decision = cfg.evaluate_with(
                &gear,
                history.get(&gear.id).map(Vec::as_slice).unwrap_or_default(),
            );
            if !screen
                && current
                    .get(gear.id.as_str())
                    .is_some_and(|cur| same_stats(cur, &gear))
            {
                self.stones.annotate(cfg, &gear, &mut decision);
                self.consider_need(cfg, &gear, &mut decision);
            }
            self.guard(&gear, &mut decision);
            Row { decision, gear }
        };
        let mut sessions = Vec::new();
        for b in batches {
            let mut entries = vec![];
            for e in b.entries {
                let missing = e.waiting_for(b.goal);
                let mut issue = e.issue;
                let cur = current.get(e.id.as_str()).copied();
                if !e.sold && !issue.as_deref().is_some_and(|r| r.starts_with("冲突")) {
                    // Older versions stored intermediate progress as an error.
                    if missing && issue.as_deref() == Some("尚未到达目标档位") {
                        issue = None;
                    }
                    if marks.contains(&e.id) {
                        issue = Some("本地已标记，请复核".into())
                    } else if cur.is_none() {
                        issue = Some("当前仓库已找不到该 ID".into())
                    } else if let (Some(after), Some(g)) = (&e.after, cur) {
                        if !same_stats(g, after) && (!e.screen || g.level >= after.level) {
                            issue = Some("已有更新的属性，勿按此记录出售".into())
                        } else if !g.batch_allowed() || !g.warnings.is_empty() {
                            issue = Some(
                                [g.protected.join("、"), g.warnings.join("、")]
                                    .into_iter()
                                    .filter(|s| !s.is_empty())
                                    .collect::<Vec<_>>()
                                    .join("、"),
                            );
                        }
                    }
                    if issue.is_none() {
                        if missing && !b.open {
                            issue = Some("已结束等待，未收到目标档位结果".into());
                        } else if b.goal.is_some() && e.position.is_none() {
                            issue = Some("不在预选批次内，请单独核对".into());
                        }
                    }
                }
                entries.push(ResultView {
                    pending: b.open && missing,
                    repurchased: e.sold && cur.is_some(),
                    id: e.id,
                    position: e.position,
                    before: e.before.map(|g| score(g, e.screen)),
                    after: e.after.map(|g| score(g, e.screen)),
                    sold: e.sold,
                    issue,
                    screen: e.screen,
                });
            }
            sessions.push(BatchView {
                number: b.number,
                time: b.time,
                started_ms: if b.started_ms == 0 {
                    b.time * 1000
                } else {
                    b.started_ms
                },
                goal: b.goal,
                source: b.source,
                open: b.open,
                unexpected: b.unexpected,
                previous: b.previous,
                submitted: b.submitted,
                entries,
            });
        }
        Review {
            revision: self.revision,
            live: self.overlay.len(),
            file_ms: self.last_live.max(self.baseline),
            sessions,
            sales,
        }
    }
    fn push(&mut self, source: &str, goal: Option<i64>, entries: Vec<Sample>) {
        let number = self.sessions.first().map_or(1, |b| b.number + 1);
        if let Some(b) = self.sessions.first_mut() {
            b.open = false
        }
        let started_ms = millis(SystemTime::now());
        self.sessions.insert(
            0,
            Session {
                number,
                time: started_ms / 1000,
                started_ms,
                screen_ms: 0,
                source: source.into(),
                goal,
                open: goal.is_some(),
                unexpected: false,
                entries,
                previous: None,
                submitted: vec![],
            },
        );
        self.sessions.truncate(12);
    }
    fn update(&mut self, source: &str, mut received: Vec<Sample>) {
        received.retain(|incoming| !self.reconcile_screen(source, incoming));
        if received.is_empty() {
            return;
        }
        if let Some(wait) = self.sessions.first_mut().filter(|s| s.open) {
            for incoming in received.drain(..) {
                if let Some(expected) = wait.entries.iter_mut().find(|e| e.id == incoming.id) {
                    if let (Some(before), Some(after)) = (&expected.before, &incoming.after) {
                        expected.issue = issue(before, after).or(incoming.issue);
                        expected.screen = false;
                        if wait.goal.is_some_and(|n| after.level > n) {
                            expected.issue = Some("实际强化超过目标档位".into());
                            wait.unexpected = true;
                        }
                    } else {
                        expected.issue = incoming.issue
                    }
                    expected.after = incoming.after;
                } else {
                    wait.unexpected = true;
                    wait.entries.push(incoming);
                }
            }
            wait.source = source.into();
            wait.open = wait.pending();
        } else {
            self.push(source, None, received);
        }
    }
    pub(crate) fn profile(
        &mut self,
        previous: Option<&mut Profile>,
        next: &Profile,
        modified: u64,
    ) -> Result<()> {
        self.check_screen_profile(next, modified);
        let resolved = self.reconcile_inventory(next, modified);
        if let Some(prev) = previous {
            self.apply(prev);
            let old = by_id(prev);
            let mut entries = vec![];
            let present = by_id(next);
            self.trails.retain(
                |id, _| match (old.get(id.as_str()), present.get(id.as_str())) {
                    (Some(a), Some(b)) => {
                        same_identity(a, b) && (a.level < b.level || same_rolls(a, b))
                    }
                    _ => self
                        .ledger
                        .sales
                        .get(id)
                        .is_some_and(|s| s.restored == Some(modified)),
                },
            );
            for g in next.items.iter().filter(|g| g.kind == "符文") {
                if old
                    .get(g.id.as_str())
                    .is_some_and(|a| same_identity(a, g) && a.level > g.level)
                {
                    return Err(format!("{} 等级回退，请使用最新完整导出", g.id));
                }
                if resolved.contains(&g.id) {
                    continue;
                }
                if let Some(a) = old.get(g.id.as_str()).filter(|a| a.level < g.level) {
                    self.release_on_upgrade(&g.id);
                    entries.push(Sample {
                        id: g.id.clone(),
                        before: Some((*a).clone()),
                        after: Some(g.clone()),
                        sold: false,
                        position: None,
                        issue: issue(a, g),
                        screen: false,
                    });
                }
            }
            for sample in &entries {
                self.remember(sample)
            }
            self.update("整仓对比", entries);
        }
        self.baseline = modified;
        self.last_live = 0;
        self.overlay.clear();
        self.arrivals.clear();
        self.consumption = Default::default();
        Ok(())
    }
}

impl Store {
    pub(crate) fn book(&self, account: &str) -> Result<Book> {
        let data = self.get(&format!("review:{account}"))?;
        if data.is_none() {
            // Accounts created before the live overlay existed.
            return Ok(Book {
                baseline: self.snapshot_time(account)?,
                ..Default::default()
            });
        }
        data.map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(err)
            .map(Option::unwrap_or_default)
    }
    pub(crate) fn save_book(&self, account: &str, b: &mut Book) -> Result<()> {
        b.revision += 1;
        self.store_book(account, b)
    }
    pub(crate) fn store_book(&self, account: &str, b: &Book) -> Result<()> {
        self.put(
            &format!("review:{account}"),
            &serde_json::to_string(&b).map_err(err)?,
        )
    }
    pub fn plan_review(
        &self,
        account: &str,
        revision: u64,
        goal: i64,
        picks: &[Pick],
    ) -> Result<()> {
        let report = self.report(account, None)?;
        if report.review.revision != revision {
            return Err("仓库已更新，请重新核对本批".into());
        }
        if picks.is_empty() || picks.len() > LIMIT || !matches!(goal, 3 | 6 | 9 | 12 | 15) {
            return Err("请选择同一目标档位的 1 至 30 枚符文".into());
        }
        // Each new slot may begin on a fresh eight-column row. Compute an
        // upper bound from the full inventory before any local filters.
        let mut counts = BTreeMap::<i64, usize>::new();
        for r in report.items.iter().filter(|r| r.gear.kind == "符文") {
            *counts.entry(r.gear.slot).or_default() += 1;
        }
        let last_position = counts
            .values()
            .fold(0usize, |n, count| n.div_ceil(8) * 8 + count);
        let mut entries = vec![];
        let mut positions = HashSet::new();
        let mut ids = HashSet::new();
        for p in picks {
            let row = report
                .items
                .iter()
                .find(|r| r.gear.id == p.id)
                .ok_or("符文不存在")?;
            let g = &row.gear;
            if g.stars != 6
                || !g.warnings.is_empty()
                || !g.batch_allowed()
                || !positions.insert(p.position)
                || p.position == 0
                || !ids.insert(&p.id)
                || p.position > last_position
                || g.kind != "符文"
                || !matches!(row.decision.action.as_str(), "强化" | "出售")
                || g.level >= goal
                || report.marks.contains(&p.id)
            {
                return Err("符文已受保护、重复、无法评估或已达到目标档位".into());
            }
            entries.push(Sample {
                id: p.id.clone(),
                before: Some(g.clone()),
                after: None,
                sold: false,
                position: Some(p.position),
                issue: None,
                screen: false,
            });
        }
        let mut b = self.book(account)?;
        if b.sessions.first().is_some_and(|s| s.open) {
            return Err("请先结束当前批次".into());
        }
        b.push("等待结果", Some(goal), entries);
        self.save_book(account, &mut b)
    }
    pub fn stop_review(&self, account: &str, number: u64) -> Result<()> {
        let mut b = self.book(account)?;
        let s = b
            .sessions
            .first_mut()
            .filter(|s| s.number == number && s.open)
            .ok_or("该批次已结束")?;
        s.open = false;
        self.save_book(account, &mut b)
    }
}

#[derive(Serialize)]
pub struct Identified {
    pub row: Row,
    pub provisional: bool,
}
// This lookup is side-effect free. Include protected and unselected
// duplicates when checking uniqueness. Screen history is only for review.
impl Store {
    pub fn identify_review(
        &self,
        account: &str,
        revision: u64,
        reading: &crate::screen::vision::Reading,
    ) -> Result<Identified> {
        let report = self.report(account, None)?;
        if report.review.revision != revision {
            return Err("仓库已更新，请重新读取".into());
        }
        let pending = report
            .review
            .sessions
            .first()
            .filter(|s| s.open && s.goal == Some(reading.level));
        let book = self.book(account)?;
        let estimates = book.screen_trails();
        let mut found = None;
        for mut row in report.items {
            if let Some(last) = estimates.get(&row.gear.id).and_then(|t| t.last()) {
                if last.level > row.gear.level
                    && same_identity(&row.gear, last)
                    && row.gear.protected.is_empty()
                    && row.gear.warnings.is_empty()
                {
                    row.gear = last.clone();
                    row.decision = report.config.evaluate_with(last, &estimates[&last.id]);
                }
            }
            let g = &row.gear;
            let provisional = !reading.matches(g);
            let mut observed = None;
            if provisional {
                if pending.is_none()
                    || g.kind != "符文"
                    || next_target(g.level) != Some(reading.level)
                {
                    continue;
                }
                if g.stars != 6
                    || main_stat(g.main, g.level) != Some(g.value)
                    || main_stat(g.main, reading.level) != Some(reading.main.1 as f64)
                {
                    continue;
                }
                let next = if reading.level == 15 {
                    // Read-only final-stage estimate. Every secondary line,
                    // including innate and grind values, must be identical.
                    let mut next = g.clone();
                    next.level = 15;
                    next.value = reading.main.1 as f64;
                    if !reading.matches(&next) {
                        continue;
                    }
                    next
                } else if let Some(next) = reading.upgraded(g, reading.level) {
                    next
                } else {
                    continue;
                };
                observed = Some(next);
            }
            if found.is_some() {
                return Err("同属性候选不唯一，请核对 ID".into());
            }
            if let Some(next) = observed {
                if !pending.is_some_and(|s| {
                    s.entries
                        .iter()
                        .any(|e| e.id == g.id && !e.sold && e.position.is_some())
                }) {
                    return Err("可能与本批以外的符文混淆，等待导出".into());
                }
                let mut trail = estimates
                    .get(&g.id)
                    .or_else(|| book.trails.get(&g.id))
                    .cloned()
                    .unwrap_or_default();
                trail.retain(|prior| prior.level / 3 < g.level / 3);
                trail.push(g.clone());
                row.decision = report.config.evaluate_with(&next, &trail);
                if row.decision.rolls.is_none() {
                    return Err("读数与强化范围不符".into());
                }
                row.gear = next;
            }
            if report.marks.contains(&row.gear.id) {
                row.decision.action = "复核".into();
                row.decision.reasons = vec!["本地已标记".into()];
            }
            found = Some(Identified { row, provisional });
        }
        found.ok_or_else(|| "未找到唯一匹配，请等待完整结果".into())
    }
}
