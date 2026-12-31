//! Compare verified equipment with independent alternatives. An observed
//! rune, a projected future roll and a sold item never share inventory.
use super::{
    gaps::CODES,
    materials::{self, Work},
    panel::{self, Sets},
    plan::Goal,
    search::Candidate,
    team::{self, Team},
    timing, Stats,
};
use crate::{
    gear::{main_stat, next_target, Gear},
    rolls,
};
use serde::Serialize;
use std::collections::{BTreeMap, HashSet};

// Cumulative six-star power-up cost. Always compare with the in-game quote.
pub(super) const MANA: [u64; 16] = [
    0, 1000, 2500, 4500, 8000, 13000, 20000, 32000, 50000, 80000, 130000, 200000, 300000, 480000,
    710000, 1000000,
];
pub(super) const STAT_NAMES: [&str; 8] = [
    "体力", "攻击", "防御", "速度", "暴率", "暴伤", "抵抗", "命中",
];

#[derive(Clone, Debug)]
pub(crate) struct Offer {
    pub gear: Gear,
    pub price: Option<u64>,
}
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Need {
    pub id: String,
    pub unit: String,
    pub level: i64,
    pub stage: Option<i64>,
    pub mana: u64,
    pub trial: bool,
    pub reason: String,
}
#[derive(Serialize, Debug)]
pub struct Purchase {
    pub id: String,
    pub unit: String,
    pub price: u64,
    pub before: Option<Stats>,
    pub after: Stats,
}
#[derive(Serialize, Debug, Default)]
pub struct Advice {
    pub needs: Vec<Need>,
    pub purchases: Vec<Purchase>,
    pub buy_met: usize,
    pub buy_complete: usize,
    pub unknown_prices: usize,
    pub over_budget: usize,
    pub stock_mana: Option<u64>,
    pub budget: Option<u64>,
    pub trial_cost: u64,
    pub next_cost: u64,
    pub buy_cost: u64,
    pub work: Vec<Work>,
    pub craft_note: Option<String>,
}

fn need(goal: &Goal, g: &Gear, trial: bool, why: &str) -> Need {
    let stage = next_target(g.level);
    let mana = stage.map_or(0, |t| MANA[t as usize] - MANA[g.level as usize]);
    let name = &goal.unit.name;
    let reason = format!("RTA · {name} #{} · {} 号位 · {why}", goal.unit.id, g.slot);
    Need {
        id: g.id.clone(),
        unit: goal.unit.id.clone(),
        level: g.level,
        stage,
        mana,
        trial,
        reason,
    }
}

pub(super) fn calc(goal: &Goal, c: &Candidate, runes: &[&Gear; 6]) -> Option<Candidate> {
    let mut sets = Sets::default();
    let mut bonus = goal.fixed;
    for r in runes {
        sets.add(panel::set_no(&r.group)?);
        bonus.add(&goal.project(r).0);
    }
    if sets.0[25] > 1 {
        return None;
    }
    let active = sets.active();
    if !goal.accepts(active) {
        return None;
    }
    let stats = bonus.stats(&goal.base, &active);
    if goal.zero && stats[3] != goal.base[3] {
        return None;
    }
    let (score, loss) = goal.evaluate(stats, &active);
    Some(Candidate {
        stats,
        active,
        score,
        loss,
        distance: goal.distance(stats),
        ..*c
    })
}

pub(super) fn no_new_deficit(goal: &Goal, before: &Candidate, after: &Candidate) -> bool {
    let was = goal.missing(before.stats);
    goal.missing(after.stats)
        .iter()
        .zip(was)
        .all(|(a, b)| *a <= b)
}

// Evaluate the two neighbours independently. Closing one speed gap
// cannot justify creating a new gap on the other side of the same unit.
pub(super) struct Bounds {
    pub previous: Option<i32>,
    pub next: Option<i32>,
}
impl Bounds {
    pub fn gaps(&self, goal: &Goal, c: &Candidate) -> [i32; 2] {
        let gap = goal.spacing;
        if gap == 0 {
            return [0, 0];
        }
        let speed = timing::combat(goal, c);
        [
            self.previous.map_or(0, |p| (speed + gap - p).max(0)),
            self.next.map_or(0, |n| (n + gap - speed).max(0)),
        ]
    }
    pub(super) fn current(goals: &[Goal], team: &Team, i: usize) -> Self {
        let picks = &team.assignment.picks;
        let speed = |j: usize| picks[j].as_ref().map(|c| timing::combat(&goals[j], c));
        Self {
            previous: goals[i].earlier(i).find_map(speed),
            next: goals[i].later(i).find_map(speed),
        }
    }
}

/// Reserve only a concrete improvement. A trial can use a known main stat
/// at +15, and at most one future hit on an existing substat. Never assume
/// a missing line, several perfect rolls or imaginary grindstones.
fn trials(goals: &[Goal], team: &Team, reserved: &mut HashSet<String>, out: &mut Advice) {
    for (i, goal) in goals.iter().enumerate() {
        let Some(c) = team.assignment.picks[i] else {
            continue;
        };
        let bounds = Bounds::current(goals, team, i);
        let before = bounds.gaps(goal, &c);
        let gap: i32 = before.iter().sum();
        if c.loss == 0. && c.distance == 0. && gap == 0 {
            continue;
        }
        let mut best = BTreeMap::<usize, (f64, Need)>::new();
        let wanted = goal.wanted(c.stats);
        for g in &goal.data.profile.items {
            if g.level >= 15
                || g.kind != "符文"
                || reserved.contains(&g.id)
                || !goal.can_use(g)
                || !g.warnings.is_empty()
                || !g.batch_allowed()
            {
                continue;
            }
            // can_use already checked the joint hit budget. A lower quality
            // rune reveals new lines only after its original rolls are used.
            let can_hit = g.quality - 1 > g.level / 3;
            let slot = g.slot as usize - 1;
            let mut trial = g.clone();
            trial.level = 15;
            trial.value = main_stat(trial.main, 15).unwrap();
            let mut options = vec![None];
            if can_hit {
                for (j, s) in g.subs.iter().enumerate() {
                    if let Some(k) = CODES.iter().position(|v| *v == s.code) {
                        if wanted[k] > 0 || (k == 3 && gap > 0) {
                            options.push(Some((j, k)))
                        }
                    }
                }
            }
            for hit in options {
                let mut rune = trial.clone();
                let mut text = "仅升主属性".to_string();
                if let Some((j, k)) = hit {
                    let cap = rolls::roll_cap(rune.subs[j].code).unwrap();
                    rune.subs[j].base += f64::from(cap);
                    text = format!("需一次{} +{cap}，仅为上限", STAT_NAMES[k]);
                }
                let mut worn = c.ids.map(|id| goal.gear(id));
                worn[slot] = &rune;
                let Some(next) = calc(goal, &c, &worn) else {
                    continue;
                };
                let after = bounds.gaps(goal, &next);
                let after_gap: i32 = after.iter().sum();
                if after[0] > before[0] || after[1] > before[1] || !no_new_deficit(goal, &c, &next)
                {
                    continue;
                }
                let gain = c.loss - next.loss + c.distance - next.distance
                    + f64::from(gap - after_gap) / 6.;
                if gain <= 0.
                    || (hit.is_some()
                        && (next.loss > 0. || next.distance > 0.)
                        && after_gap >= gap
                        && gain < 0.8)
                {
                    continue;
                }
                let key = (0..8)
                    .find(|k| wanted[*k] > goal.wanted(next.stats)[*k])
                    .unwrap_or(3);
                let points = gain + if hit.is_none() { 1. } else { 0. } + next.score * 0.001;
                if best.get(&key).is_none_or(|(p, _)| *p < points) {
                    let why = format!(
                        "试升补缺 · 按 +15 预览 {} {} → {}，{text}",
                        STAT_NAMES[key], c.stats[key], next.stats[key]
                    );
                    best.insert(key, (points, need(goal, g, true, &why)));
                }
            }
        }
        for (_, n) in best.into_values() {
            if reserved.insert(n.id.clone()) {
                out.needs.push(n);
            }
        }
    }
}

// When a slot cannot be filled at the chosen minimum level, check whether
// actual items below it allow a complete build with the same locks and sets.
fn unfinished(goals: &[Goal], team: &Team, reserved: &mut HashSet<String>, out: &mut Advice) {
    if team.complete == goals.len() {
        return;
    }
    let data = goals[0].data;
    let mut q = goals[0].request.clone();
    q.min_level = 0;
    q.finish = true;
    for (i, g) in goals.iter().enumerate() {
        if team.builds[i].is_some() {
            continue;
        }
        let Ok(relaxed) = Goal::new(data, &q, &q.members[i]) else {
            continue;
        };
        let mut blocked = team.assignment.busy(i);
        for (k, r) in data.profile.items.iter().enumerate() {
            if reserved.contains(&r.id) && !g.target.locks.iter().flatten().any(|id| id == &r.id) {
                blocked.insert(k);
            }
        }
        let pool = super::search::candidates(&relaxed, &blocked);
        if let Some(c) = pool.best(&relaxed, 0) {
            for id in c.ids {
                let r = relaxed.gear(id);
                if reserved.insert(r.id.clone()) {
                    out.needs.push(need(
                        g,
                        r,
                        r.level < g.request.min_level,
                        "放宽强化度后可配齐，仍需核对最终面板",
                    ));
                }
            }
        }
    }
}

fn purchases(goals: &[Goal], team: &Team, out: &mut Advice) {
    let data = goals[0].data;
    let q = goals[0].request;
    if data.listed.is_empty() {
        return;
    }
    let mut trial = data.clone();
    let mut prices = BTreeMap::new();
    let limit = out.budget.unwrap_or(0);
    let current: HashSet<_> = data.profile.items.iter().map(|g| &g.id).collect();

    let mut offers = Vec::new();
    for o in &data.listed {
        if current.contains(&o.gear.id) || !goals.iter().any(|g| g.permitted(&o.gear)) {
            continue;
        }
        let Some(price) = o.price else {
            out.unknown_prices += 1;
            continue;
        };
        if price > limit {
            out.over_budget += 1;
            continue;
        }
        offers.push((price, &o.gear));
    }
    // Evaluate a jointly affordable alternative. If the first combined
    // optimum is over budget, retry with only its affordable subset.
    for round in 0..2 {
        if offers.is_empty() {
            return;
        }
        trial.profile.items.truncate(data.profile.items.len());
        prices.clear();
        for &(price, g) in &offers {
            prices.insert(g.id.clone(), price);
            trial.profile.items.push(g.clone())
        }
        let Ok(expanded) = q.goals(&trial) else {
            return;
        };
        let pools = team::search_all(&expanded);
        let alt = team::assign(&expanded, &pools);
        if alt.met < team.met
            || alt.complete < team.complete
            || alt.spacing_loss > team.spacing_loss
        {
            return;
        }
        let loss = |t: &Team| {
            t.assignment
                .picks
                .iter()
                .flatten()
                .map(|c| c.loss + c.distance)
                .sum::<f64>()
        };
        if alt.met == team.met
            && alt.complete == team.complete
            && alt.spacing_loss == team.spacing_loss
            && loss(&alt) + 0.01 >= loss(team)
        {
            return;
        }
        let mut proposed = vec![];
        let mut rejected = HashSet::new();
        let mut remaining = limit;
        for (i, b) in alt.builds.iter().enumerate() {
            let Some(b) = b else { continue };
            for id in &b.ids {
                let Some(&price) = prices.get(id) else {
                    continue;
                };
                if price > remaining {
                    rejected.insert(id.clone());
                    continue;
                }
                remaining -= price;
                proposed.push(Purchase {
                    id: id.clone(),
                    unit: goals[i].unit.id.clone(),
                    price,
                    before: team.builds[i].as_ref().map(|p| p.panel.stats),
                    after: b.panel.stats,
                });
            }
        }
        if !rejected.is_empty() {
            out.over_budget += rejected.len();
            if round == 1 {
                return;
            }
            offers.retain(|(_, g)| !rejected.contains(&g.id));
            continue;
        }
        if proposed.is_empty() {
            return;
        }
        out.purchases = proposed;
        out.buy_cost = limit - remaining;
        out.buy_met = alt.met;
        out.buy_complete = alt.complete;
        break;
    }
}

pub(super) fn analyze(goals: &[Goal], team: &Team) -> Advice {
    let roster = &goals[0].data.profile.roster;
    let stock_mana = roster.mana.and_then(|n| u64::try_from(n).ok());
    let budget = match (goals[0].request.budget, stock_mana) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    };
    let mut out = Advice {
        stock_mana,
        budget,
        ..Default::default()
    };
    let mut reserved = HashSet::new();
    for (i, goal) in goals.iter().enumerate() {
        for (slot, art) in goal.artifacts.iter().enumerate() {
            if let Some(g) = art.filter(|_| goal.target.artifacts[slot].is_some()) {
                out.needs.push(need(goal, g, false, "方案指定神器"));
            }
        }
        if let Some(c) = &team.assignment.picks[i] {
            for &k in &c.ids {
                let g = goal.gear(k);
                reserved.insert(g.id.clone());
                out.needs.push(need(goal, g, false, "当前配装需要"));
            }
        } else {
            for id in goal.target.locks.iter().flatten() {
                if let Some(g) = goal
                    .data
                    .profile
                    .items
                    .iter()
                    .find(|g| &g.id == id && goal.can_use(g))
                {
                    if reserved.insert(g.id.clone()) {
                        out.needs.push(need(goal, g, false, "固定号位，尚未配齐"))
                    }
                }
            }
        }
    }
    unfinished(goals, team, &mut reserved, &mut out);
    trials(goals, team, &mut reserved, &mut out);
    for n in &out.needs {
        if n.trial {
            out.trial_cost += n.mana
        } else {
            out.next_cost += n.mana
        }
    }
    purchases(goals, team, &mut out);
    materials::suggest(goals, team, &mut out);
    out
}
