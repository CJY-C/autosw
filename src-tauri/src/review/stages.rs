//! Keep the next stage local to the reviewed batch. A screen reading can
//! inform another review, but must never become inventory or authorize input.
use super::{issue, same_identity, same_stats, Book, Gear, Pick, Sample, Store, LIMIT};
use crate::{automation::vision::Reading, gear::Profile, Result};
use std::collections::{BTreeMap, HashSet};

impl Book {
    /// Even an identical fresh profile is evidence if it contradicts a
    /// screen estimate. Keep the estimate visible but stop carrying it.
    pub(crate) fn check_screen_profile(&mut self, profile: &Profile, modified: u64) -> bool {
        if !self
            .sessions
            .iter()
            .any(|s| s.screen_ms > 0 && modified >= s.screen_ms)
        {
            return false;
        }
        let actual = super::by_id(profile);
        let mut invalid = HashSet::new();
        let mut changed = false;
        for s in self.sessions.iter_mut().rev() {
            for e in &mut s.entries {
                if e.screen
                    && !e.sold
                    && modified >= s.screen_ms
                    && e.after.as_ref().is_some_and(|after| {
                        actual.get(e.id.as_str()).is_none_or(|g| {
                            !same_identity(g, after)
                                || g.level < after.level
                                || (g.level == after.level && !same_stats(g, after))
                        })
                    })
                {
                    invalid.insert(e.id.clone());
                }
                if invalid.contains(&e.id)
                    && !e.sold
                    && (e.screen || e.after.is_none())
                    && e.issue.is_none()
                {
                    e.issue = Some("最新整仓与屏读不符，请复核".into());
                    s.unexpected = true;
                    changed = true;
                }
            }
        }
        changed
    }
    pub(super) fn screen_trails(&self) -> BTreeMap<String, Vec<Gear>> {
        let mut result = BTreeMap::new();
        for e in self.sessions.iter().rev().flat_map(|s| &s.entries) {
            if !e.screen || e.issue.is_some() || e.sold {
                continue;
            }
            let history = result
                .entry(e.id.clone())
                .or_insert_with(|| self.trails.get(&e.id).cloned().unwrap_or_default());
            for g in e.before.iter().chain(&e.after) {
                if history.last().is_none_or(|old| old.level / 3 < g.level / 3) {
                    history.push(g.clone())
                }
            }
        }
        result
    }

    /// A delayed SWEX result for a previously read stage belongs in that
    /// stage, even if the player has since moved on to the following batch.
    pub(super) fn reconcile_screen(&mut self, source: &str, incoming: &Sample) -> bool {
        let Some(after) = &incoming.after else {
            return false;
        };
        let mut matched = false;
        let mut intermediate = false;
        for s in self.sessions.iter_mut().rev() {
            let Some(e) = s.entries.iter_mut().find(|e| e.id == incoming.id) else {
                continue;
            };
            if e.screen && e.after.as_ref().is_some_and(|g| g.level > after.level) {
                intermediate = true;
            }
            if e.screen && e.after.as_ref().is_some_and(|g| g.level == after.level) {
                let disagreement = !same_stats(e.after.as_ref().unwrap(), after);
                e.screen = false;
                e.after = Some(after.clone());
                e.issue = incoming
                    .issue
                    .clone()
                    .or_else(|| e.before.as_ref().and_then(|g| issue(g, after)));
                if disagreement {
                    s.unexpected = true;
                    e.issue = Some("SWEX 与屏读不同，已采用导出，请复核".into());
                }
                s.source = source.into();
                s.open = s.open && s.pending();
                matched = true;
            } else if matched
                && e.before
                    .as_ref()
                    .is_some_and(|g| g.level == after.level && !same_stats(g, after))
            {
                e.before = Some(after.clone());
                e.issue = Some("上一档屏读与导出不符，请核对".into());
                s.unexpected = true;
            }
        }
        matched || intermediate
    }
}

impl Store {
    /// Only called for the stable reading of an explicitly enabled read-only
    /// session. Keep the screen result in that session, separate from SWEX.
    pub fn record_screen(
        &self,
        account: &str,
        revision: u64,
        number: u64,
        reading: &Reading,
    ) -> Result<bool> {
        let hit = self.identify_review(account, revision, reading)?;
        if !hit.provisional {
            return Ok(false);
        }
        let mut b = self.book(account)?;
        let s = b
            .sessions
            .first_mut()
            .filter(|s| s.open && s.number == number && s.goal == Some(reading.level))
            .ok_or("批次已变更，请重新读取")?;
        let g = hit.row.gear;
        let e = s
            .entries
            .iter_mut()
            .find(|e| e.id == g.id && !e.sold && e.position.is_some())
            .ok_or("符文不在本批")?;
        let before = e.before.as_ref().ok_or("没有强化前属性")?;
        if !g.protected.is_empty()
            || !g.warnings.is_empty()
            || issue(before, &g).is_some()
            || !matches!(hit.row.decision.action.as_str(), "强化" | "保留" | "出售")
        {
            return Err("屏读属性或保护状态需复核，未计入本批".into());
        }
        if e.after.as_ref().is_some_and(|old| old.level >= g.level) {
            return Ok(false);
        }
        e.after = Some(g);
        e.screen = true;
        s.screen_ms = super::millis(std::time::SystemTime::now());
        e.issue = None;
        s.source = "含屏读估算".into();
        s.open = s.pending();
        self.save_book(account, &mut b)?;
        Ok(true)
    }

    /// Picks carry the previous *result-grid* positions, including gaps left
    /// by sold items. An item does not have to go back through the warehouse.
    pub fn advance_review(
        &self,
        account: &str,
        revision: u64,
        number: u64,
        picks: &[Pick],
    ) -> Result<()> {
        let report = self.report(account, None)?;
        let s = report
            .review
            .sessions
            .first()
            .filter(|s| s.number == number)
            .ok_or("只可继续最新批次")?;
        if report.review.revision != revision
            || s.open
            || s.unexpected
            || s.entries.len() > LIMIT
            || picks.is_empty()
            || picks.len() > s.entries.len()
        {
            return Err("本批未收齐、结果有变或没有选中，请核对".into());
        }
        let stage = s
            .goal
            .or_else(|| {
                s.entries
                    .iter()
                    .filter(|e| !e.sold)
                    .find_map(|e| Some(e.after.as_ref()?.gear.level))
            })
            .ok_or("未收到强化档位")?;
        let goal = super::next_target(stage).ok_or("已到 +15，不能继续强化")?;
        if s.entries
            .iter()
            .any(|e| !e.sold && e.after.as_ref().is_none_or(|r| r.gear.level != stage))
        {
            return Err("需收齐同一等级的强化结果".into());
        }
        let mut ids = HashSet::new();
        let mut positions = HashSet::new();
        let mut entries = Vec::new();
        for p in picks {
            let row = s
                .entries
                .iter()
                .find(|e| e.id == p.id && !e.sold && e.issue.is_none())
                .and_then(|e| e.after.as_ref())
                .ok_or("该符文已售、未收到或需要复核")?;
            let g = &row.gear;
            let actual = report
                .items
                .iter()
                .find(|r| r.gear.id == p.id)
                .ok_or("符文已不在仓库")?;
            if !ids.insert(&p.id)
                || !positions.insert(p.position)
                || !(1..=s.entries.len()).contains(&p.position)
                || g.stars != 6
                || !same_identity(&actual.gear, g)
                || !actual.gear.protected.is_empty()
                || !actual.gear.warnings.is_empty()
                || !g.protected.is_empty()
                || !g.warnings.is_empty()
                || report.marks.contains(&p.id)
                || !matches!(row.decision.action.as_str(), "强化" | "出售")
            {
                return Err("有重复、受保护或状态已变化的符文，请重新核对".into());
            }
            entries.push(Sample {
                id: p.id.clone(),
                before: Some(g.clone()),
                after: None,
                position: Some(p.position),
                sold: false,
                issue: None,
                screen: false,
            });
        }
        let mut book = self.book(account)?;
        book.push("等待结果", Some(goal), entries);
        book.sessions[0].previous = Some(number);
        self.save_book(account, &mut book)
    }
}
