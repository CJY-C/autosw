use super::search::Search;
use super::vision::{Frame, Page, Quote, Reading};
use crate::{
    gear::Gear,
    storage::{err, Report, Store},
    Result,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Attempt {
    pub id: String,
    pub snapshot: i64,
    pub time: u64,
    pub before: i64,
    pub target: i64,
    pub balance: u64,
    pub cost: u64,
    pub observed: Option<Gear>,
    pub verdict: String,
    pub reconciliation: String,
}
impl Store {
    pub fn snapshot(&self, account: &str) -> Result<i64> {
        self.snapshot_id(account)
    }
    pub fn attempts(&self, account: &str) -> Result<Vec<Attempt>> {
        serde_json::from_str(
            &self
                .get(&format!("attempts:{account}"))?
                .unwrap_or("[]".into()),
        )
        .map_err(err)
    }
    pub fn audit(&self, account: &str, report: &Report) -> Result<Vec<Attempt>> {
        let mut all = self.attempts(account)?;
        let latest = self.snapshot(account)?;
        let mut changed = false;
        for a in &mut all {
            if a.snapshot >= latest || !a.reconciliation.is_empty() {
                continue;
            }
            if let Some(row) = report.items.iter().find(|r| r.gear.id == a.id) {
                let g = &row.gear;
                if g.level == a.before && a.observed.is_none() {
                    continue;
                }
                a.reconciliation = match &a.observed {
                    Some(o)
                        if g.id == o.id
                            && g.kind == o.kind
                            && g.stars == o.stars
                            && g.group == o.group
                            && g.slot == o.slot
                            && g.quality == o.quality
                            && g.level == a.target
                            && g.level == o.level
                            && g.main == o.main
                            && g.value == o.value
                            && g.innate == o.innate
                            && g.subs.len() == o.subs.len()
                            && g.subs.iter().all(|s| o.subs.contains(s)) =>
                    {
                        "已核对"
                    }
                    None if g.level == a.target => "已核对等级，请复核词条",
                    _ => "快照与记录不符，请复核",
                }
                .into();
                changed = true;
            }
        }
        if changed {
            self.save_attempts(account, &all)?
        }
        Ok(all)
    }
    fn save_attempts(&self, account: &str, all: &[Attempt]) -> Result<()> {
        self.put(
            &format!("attempts:{account}"),
            &serde_json::to_string(all).map_err(err)?,
        )
    }
    pub fn reserve(&self, account: &str, a: Attempt) -> Result<()> {
        let mut all = self.attempts(account)?;
        if self.snapshot(account)? != a.snapshot
            || all.iter().any(|old| {
                old.id == a.id && (old.reconciliation != "已核对" || old.before >= a.before)
            })
        {
            return Err("快照已变化或强化记录未核对，禁止重试".into());
        }
        all.insert(0, a);
        self.save_attempts(account, &all)
    }
    pub fn record(&self, account: &str, id: &str, gear: Gear, verdict: String) -> Result<()> {
        let mut all = self.attempts(account)?;
        let last = all
            .first_mut()
            .filter(|a| a.id == id && a.observed.is_none())
            .ok_or("找不到待核对操作")?;
        last.observed = Some(gear);
        last.verdict = verdict;
        self.save_attempts(account, &all)
    }
}

pub fn next(g: &Gear) -> i64 {
    (g.level / 3 + 1) * 3
}
pub fn eligible(g: &Gear) -> bool {
    g.kind == "符文"
        && g.stars == 6
        && (0..12).contains(&g.level)
        && g.protected.is_empty()
        && g.warnings.is_empty()
        && g.subs.iter().all(|s| s.grind == 0. && !s.converted)
}
pub fn unique<'a>(r: &Reading, report: &'a Report) -> Option<&'a Gear> {
    let mut matches = report.items.iter().filter(|item| r.matches(&item.gear));
    let g = &matches.next()?.gear;
    (matches.next().is_none() && eligible(g)).then_some(g)
}
#[derive(PartialEq, Debug, Clone)]
pub enum Action {
    Wait,
    Click(i32, i32),
    Scroll(i32),
    Digits(u16),
    Pay(AttemptInfo),
    Record(Gear),
    Finish,
}
#[derive(PartialEq, Debug, Clone)]
pub struct AttemptInfo {
    pub id: String,
    pub quote: Quote,
}
#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Estimate {
    pub id: String,
    pub target: i64,
    pub cost: u64,
}
#[derive(Debug)]
enum Phase {
    Top,
    Scroll(i32),
    Scan,
    Detail,
    Upgrade,
    Confirm,
    Receipt,
    Return,
    Grid,
    End,
}
pub struct Task {
    pub report: Report,
    pub queue: Vec<Gear>,
    pub spent: u64,
    pub done: Vec<String>,
    pub message: String,
    phase: Phase,
    pub floor: u64,
    pub initial: Option<u64>,
    pub advanced: bool,
    pub exact: bool,
    pub estimates: Vec<Estimate>,
    search: Option<Search>,
    budget: u64,
    dry: bool,
    grid: Vec<u8>,
    visited: Vec<(i32, i32)>,
    selected: Option<Gear>,
    quote: Option<Quote>,
    expected: Option<u64>,
    seen: Option<Gear>,
    scrolls: u32,
}
fn same_view(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b)
            .filter(|(x, y)| x.abs_diff(**y) > 30)
            .count()
            < a.len() / 40
}
impl Task {
    pub fn new(report: Report, ids: &[String], budget: u64, dry: bool) -> Result<Self> {
        if ids.is_empty()
            || ids.len() > 3
            || ids.iter().collect::<HashSet<_>>().len() != ids.len()
            || budget == 0
            || budget > 9_999_999_999
        {
            return Err("请设置蓝水预算并勾选 1 至 3 枚不同符文".into());
        }
        let mut queue = vec![];
        for id in ids {
            let row = report
                .items
                .iter()
                .find(|r| &r.gear.id == id)
                .ok_or("快照不含目标符文")?;
            if !eligible(&row.gear) || row.decision.action != "强化" {
                return Err(format!("{id} 不是可强化候选"));
            }
            queue.push(row.gear.clone())
        }
        Ok(Self {
            report,
            queue,
            spent: 0,
            done: vec![],
            message: "返回列表顶部".into(),
            phase: Phase::Top,
            floor: 0,
            initial: None,
            advanced: false,
            exact: false,
            estimates: vec![],
            search: None,
            budget,
            dry,
            grid: vec![],
            visited: vec![],
            selected: None,
            quote: None,
            seen: None,
            expected: None,
            scrolls: 0,
        })
    }
    pub fn bind_plan(&mut self, initial: Option<u64>, estimates: &[Estimate]) -> Result<()> {
        if self.dry
            || initial.is_none()
            || estimates.len() != self.queue.len()
            || self.queue.iter().any(|g| {
                !estimates
                    .iter()
                    .any(|e| e.id == g.id && e.target == next(g) && e.cost > 0)
            })
        {
            return Err("演练报价缺失或目标不一致".into());
        }
        self.initial = initial;
        self.estimates = estimates.to_vec();
        Ok(())
    }
    pub fn after_rehearsal(self, ids: &[String]) -> Result<Self> {
        if !self.dry || !self.queue.is_empty() || !matches!(self.phase, Phase::End) {
            return Err("全队演练未完成".into());
        }
        let mut paid = Self::new(self.report, ids, self.budget, false)?;
        paid.floor = self.floor;
        paid.advanced = self.advanced;
        paid.exact = self.exact;
        paid.bind_plan(self.initial, &self.estimates)?;
        Ok(paid)
    }
    pub fn stage(&self) -> String {
        format!("{:?}", self.phase)
    }
    pub fn current(&self) -> Option<String> {
        self.selected.as_ref().map(|g| g.id.clone())
    }
    fn scroll(&mut self, f: &Frame, delta: i32) -> Result<Action> {
        self.scrolls += 1;
        if self.scrolls > 1200 {
            return Err("达到滚动上限".into());
        }
        self.grid = f.grid_key();
        self.phase = Phase::Scroll(delta);
        Ok(Action::Scroll(delta))
    }
    pub fn step(&mut self, f: &Frame) -> Result<Action> {
        use Phase::*;
        if self.advanced && !self.queue.is_empty() && matches!(self.phase, Top) {
            let g = &self.queue[0];
            self.message = format!("正在筛选 {} 的 {} 条副属性", g.id, g.subs.len());
            if self.search.is_none() {
                let count = self
                    .report
                    .items
                    .iter()
                    .filter(|row| row.gear.kind == "符文")
                    .count();
                if f.inventory_count() != Some(count) {
                    return Err("筛选前仓库数量与快照不符".into());
                }
            }
            if let Some(action) = self
                .search
                .get_or_insert_with(Search::default)
                .step(f, g, self.exact)?
            {
                return Ok(action);
            }
            self.search = None;
        }
        let page = f.page();
        let wrong = || format!("当前页面不符合预期 ({page:?})，停止操作");
        match self.phase {
            Top | Scroll(_) | Scan | Grid => {
                if page != Page::Grid {
                    return Err(wrong());
                }
                let count = self
                    .report
                    .items
                    .iter()
                    .filter(|g| g.gear.kind == "符文")
                    .count();
                if f.inventory_count() != Some(count) {
                    return Err("仓库数量与快照不符或无法识别".into());
                }
                if matches!(self.phase, Top) {
                    return self.scroll(f, 360);
                }
                let key = f.grid_key();
                let unchanged = same_view(&key, &self.grid);
                if let Scroll(delta) = self.phase {
                    if !unchanged && delta > 0 {
                        return self.scroll(f, delta);
                    }
                    if unchanged && delta < 0 {
                        self.phase = End;
                        self.message = "已到列表末尾，未匹配项已跳过".into();
                        return Ok(Action::Finish);
                    }
                    self.visited.clear();
                } else if !unchanged && !self.grid.is_empty() {
                    if !matches!(self.phase, Grid) {
                        return Err("符文列表在查找时变化".into());
                    }
                    self.visited.clear()
                }
                self.grid = key;
                self.phase = Scan;
                if self.queue.is_empty() {
                    self.phase = End;
                    self.message = "批次完成".into();
                    return Ok(Action::Finish);
                }
                let zero_only = self.queue.iter().all(|g| g.level == 0);
                let cells = f.cells();
                if cells.is_empty() {
                    return Err("未识别到符文网格".into());
                }
                for p in cells {
                    if self
                        .visited
                        .iter()
                        .any(|q| q.0 == p.0 && q.1.abs_diff(p.1) < 12)
                        || !f.candidate(p, zero_only)
                    {
                        continue;
                    }
                    self.visited.push(p);
                    self.phase = Detail;
                    self.message = format!("检查候选格 {}, {}", p.0, p.1);
                    return Ok(Action::Click(p.0, p.1));
                }
                self.scroll(f, -120)
            }
            Detail => {
                if page != Page::Detail {
                    return Err(wrong());
                }
                let g = f
                    .reading()
                    .as_ref()
                    .and_then(|r| unique(r, &self.report))
                    .filter(|g| {
                        Some(g.quality) == f.quality()
                            && self.queue.iter().any(|t| g.id == t.id)
                            && (!self.advanced || self.queue[0].id == g.id)
                    });
                if let Some(g) = g {
                    self.selected = Some(g.clone());
                    self.message = format!("唯一匹配 {}，打开强化页", g.id);
                    self.phase = Upgrade;
                    Ok(Action::Click(1444, 302))
                } else {
                    self.phase = Grid;
                    self.message = "非目标、属性不唯一或无法完整识别，跳过".into();
                    Ok(Action::Click(1512, 40))
                }
            }
            Upgrade | Confirm => {
                if page != Page::Upgrade {
                    return Err(wrong());
                }
                let g = self.selected.as_ref().ok_or("无选中目标")?;
                let q = f.quote().ok_or("无法读取强化详情或费用")?;
                if !q.rune.matches(g) || self.expected.is_some_and(|n| n != q.balance) {
                    return Err("符文信息或余额发生变化".into());
                }
                let start = *self.initial.get_or_insert(q.balance);
                let paid = if self.dry { 0 } else { self.spent };
                if start.checked_sub(paid) != Some(q.balance) {
                    return Err("余额意外变化".into());
                }
                let goal = next(g);
                if matches!(self.phase, Upgrade) {
                    if q.goal != g.level + 1 {
                        return Err("非默认强化档位".into());
                    }
                    self.phase = Confirm;
                    self.message = format!("选择 +{goal} 档位");
                    return Ok(Action::Click(381 + (goal as i32 / 3 - 1) * 99, 607));
                }
                if self.spent + q.cost + self.floor > start
                    || goal > 12
                    || goal != q.goal
                    || q.cost > q.balance
                    || q.cost > self.budget - self.spent
                {
                    return Err("档位不符、低于蓝水保留额或超出预算".into());
                }
                if let Some(prev) = &self.quote {
                    if &q != prev {
                        return Err("两次报价不一致".into());
                    }
                } else {
                    self.quote = Some(q);
                    return Ok(Action::Wait);
                }
                let estimate = Estimate {
                    id: g.id.clone(),
                    target: goal,
                    cost: q.cost,
                };
                if self.dry {
                    self.estimates.push(estimate);
                    self.message = format!("演练 {} → +{}，预计 {} 蓝水", g.id, goal, q.cost);
                    self.spent += q.cost;
                    self.phase = Return;
                    self.done.push(g.id.clone());
                    self.queue.retain(|x| x.id != g.id);
                    return Ok(Action::Click(777, 893));
                }
                if !self.estimates.contains(&estimate) {
                    return Err("未演练此符文或报价已变化，取消提交".into());
                }
                self.message = format!("提交 {} → +{}，{} 蓝水", g.id, goal, q.cost);
                self.spent += q.cost;
                self.expected = Some(q.balance - q.cost);
                self.phase = Receipt;
                Ok(Action::Pay(AttemptInfo {
                    id: g.id.clone(),
                    quote: q,
                }))
            }
            Receipt => {
                if page != Page::Upgrade {
                    return Err("强化结果页面未知，禁止重试，请重新导出核对".into());
                }
                let g = self.selected.as_ref().ok_or("无选中目标")?;
                if f.balance() != self.expected {
                    self.seen = None;
                    return Ok(Action::Wait);
                }
                let Some(after) = f.reading().and_then(|r| r.upgraded(g, next(g))) else {
                    self.seen = None;
                    return Ok(Action::Wait);
                };
                if self.seen.as_ref() != Some(&after) {
                    self.seen = Some(after);
                    return Ok(Action::Wait);
                }
                self.phase = Return;
                self.done.push(g.id.clone());
                self.queue.retain(|x| x.id != g.id);
                // The newly upgraded rune may now be an exact duplicate of a
                // later target. Include it in every subsequent uniqueness check.
                let d = self.report.config.evaluate(&after);
                let row = self
                    .report
                    .items
                    .iter_mut()
                    .find(|row| row.gear.id == after.id)
                    .ok_or("强化目标已丢失")?;
                row.gear = after.clone();
                self.message = format!(
                    "{} +{}，得分 {:.2}，建议{}",
                    g.id,
                    after.level,
                    d.score.ok_or("无法重评")?,
                    d.action
                );
                Ok(Action::Record(after))
            }
            Return => {
                self.selected = None;
                self.quote = None;
                self.seen = None;
                if self.advanced && !self.queue.is_empty() {
                    self.phase = Top;
                    self.grid.clear();
                    self.visited.clear()
                } else {
                    self.phase = Grid;
                }
                match page {
                    Page::Detail => Ok(Action::Click(1512, 40)),
                    Page::Grid => Ok(Action::Wait),
                    _ => Err(wrong()),
                }
            }
            End => Ok(Action::Finish),
        }
    }
}
