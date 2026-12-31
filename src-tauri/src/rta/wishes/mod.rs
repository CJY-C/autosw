//! Read-only event picks. A saved alternative replaces the same instance
//! and holds its teammates' chosen runes fixed. No scenario is persisted.
mod sample;
mod shapes;
use super::{
    advice::Bounds, plan::Goal, search::Candidate, team, timing, Build, Plan, Request, Snapshot,
    Stats, Target,
};
use crate::{gear::set, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

#[derive(Default, Deserialize, Clone)]
#[serde(default, deny_unknown_fields)]
pub struct WishRequest {
    pub request: Request,
    pub excluded: Vec<String>,
    pub alternatives: Vec<Target>,
    pub ancient: bool,
    pub group: Option<String>,
}
#[derive(Serialize, Debug)]
pub struct WishList {
    pub revision: u64,
    pub routes: Vec<Route>,
}
#[derive(Serialize, Debug)]
pub struct Route {
    pub unit: String,
    pub alternative: Option<usize>,
    pub build: Option<Build>,
    pub combat: Option<i32>,
    pub order_gap: Option<i32>,
    pub speed_cap: Option<i32>,
    pub artifacts: [Option<String>; 2],
    pub zero: bool,
    pub trimmed: bool,
    pub note: Option<String>,
    pub choices: Vec<Wish>,
    pub remedies: Vec<Remedy>,
}
#[derive(Serialize, Debug)]
pub struct Remedy {
    pub id: String,
    pub kind: &'static str,
    pub reason: String,
}
#[derive(Serialize, Debug)]
pub struct Wish {
    pub group: &'static str,
    pub slot: usize,
    pub main: i64,
    pub subs: [(i64, i32); 4],
    pub missing: usize,
    pub available: usize,
    pub busy: usize,
    pub below: Vec<String>,
    pub after: Option<Stats>,
    pub combat: Option<i32>,
    pub order_gap: Option<i32>,
    pub met: bool,
    pub gain: f64,
    pub relief: f64,
    pub ideal_gain: f64,
    pub value: f64,
    pub fallback: bool,
}

fn report(
    goals: &[Goal],
    p: &Plan,
    i: usize,
    alternative: Option<usize>,
    filter: Option<u8>,
    ancient: bool,
) -> Route {
    let g = &goals[i];
    let mut busy = p.team.assignment.busy(i);
    busy.extend(team::pins(goals, i));
    let before = p.team.assignment.picks[i].as_ref();
    let bounds = Bounds::current(goals, &p.team, i);
    let order_gap = before.map(|b| bounds.gaps(g, b).iter().sum::<i32>());
    let mut r = Route {
        unit: g.unit.id.clone(),
        alternative,
        build: p.team.builds[i].clone(),
        combat: before.map(|b| timing::combat(g, b)),
        order_gap,
        trimmed: p.previews[i].trimmed,
        speed_cap: p
            .team
            .speeds
            .iter()
            .flatten()
            .filter(|s| s.leo)
            .map(|s| s.combat)
            .min(),
        artifacts: g.artifacts.map(|a| a.map(|g| g.id.clone())),
        zero: g.zero,
        note: None,
        choices: vec![],
        remedies: vec![],
    };
    let mut trials = HashSet::new();
    for n in p
        .advice
        .needs
        .iter()
        .filter(|n| n.unit == r.unit && n.trial)
    {
        trials.insert(&n.id);
        r.remedies.push(Remedy {
            id: n.id.clone(),
            kind: "试升",
            reason: n.reason.clone(),
        });
    }
    let mut purchase = false;
    for n in p.advice.purchases.iter().filter(|n| n.unit == r.unit) {
        r.remedies.push(Remedy {
            id: n.id.clone(),
            kind: "回购",
            reason: format!(
                "蓝水 {} · 整组需 {}，购买前核对在售状态",
                n.price, p.advice.buy_cost
            ),
        });
        purchase |= before.is_none() || g.wanted(n.after) == [0; 8];
    }
    let mut craft = false;
    for n in p
        .advice
        .work
        .iter()
        .filter(|n| n.unit == r.unit && !n.optional)
    {
        r.remedies.push(Remedy {
            id: n.id.clone(),
            kind: "材料",
            reason: format!(
                "材料 #{} · {} → {}～{}，需核对实际结果",
                n.stack, n.before, n.after[0], n.after[1]
            ),
        });
        craft |= order_gap == Some(0) && g.wanted(n.high) == [0; 8];
    }
    let shapes = shapes::find(g, before, &busy, filter);
    let mut stock: BTreeMap<(usize, u8, i64), (usize, usize, Vec<String>)> = BTreeMap::new();
    for (id, item) in g.data.profile.items.iter().enumerate() {
        if !g.can_use(item) {
            continue;
        }
        let Some(k) = super::panel::set_no(&item.group) else {
            continue;
        };
        let key = (item.slot as usize - 1, k, item.main);
        let entry = stock.entry(key).or_default();
        if busy.contains(&id) {
            entry.1 += 1;
        } else if item.level >= g.request.min_level {
            entry.0 += 1;
        } else {
            entry.2.push(item.id.clone());
        }
    }
    for ((slot, k), shape) in shapes {
        for main in sample::mains(g, slot) {
            let Some(x) = sample::example(g, &shape, slot, main, before, &bounds, ancient) else {
                continue;
            };
            let (available, busy, below) = stock.remove(&(slot, k, main)).unwrap_or_default();
            let fallback = purchase
                || (shape.missing == 1 && !trials.is_empty())
                || craft
                || below.iter().any(|id| trials.contains(id))
                || (shape.missing > 0 && !below.is_empty());
            r.choices.push(Wish {
                group: set(k.into()).unwrap(),
                slot: slot + 1,
                main,
                subs: x.subs,
                missing: shape.missing,
                available,
                busy,
                below,
                after: x.stats,
                combat: x.combat,
                order_gap: x.short,
                met: x.met,
                gain: x.gain,
                relief: if before.is_some() { x.relief } else { 0. },
                ideal_gain: if before.is_some() { x.ideal_gain } else { 0. },
                value: x.score,
                fallback,
            });
        }
    }
    if r.choices.is_empty() {
        r.note = Some(
            if before.is_none() {
                if g.target.locks.iter().any(Option::is_some) {
                    "请先检查固定符文、套装或队友占用。自选不能替换固定 ID。"
                } else {
                    "当前范围没有能缩小最少缺件数的选择，请核对活动限制和配装条件。"
                }
            } else {
                "在本次试算范围内，没有值得替换的单件。可保留自选机会。"
            }
            .into(),
        );
    }
    r
}

impl Snapshot {
    pub fn wishes(mut self, input: WishRequest) -> Result<WishList> {
        let q = &input.request;
        if input.excluded.len() > 10000 || input.alternatives.len() > 36 {
            return Err("自选分析的排除或备选方案过多".into());
        }
        let filter = input
            .group
            .as_deref()
            .map(|s| {
                super::panel::set_no(s)
                    .filter(|&n| n != 25)
                    .ok_or("请选择可自选的套装")
            })
            .transpose()?;
        self.blocked.extend(input.excluded);
        let goals = q.goals(&self)?;
        let p = self.plan(q.clone())?;
        let mut routes = (0..goals.len())
            .map(|i| report(&goals, &p, i, None, filter, input.ancient))
            .collect::<Vec<_>>();
        for (index, t) in input.alternatives.into_iter().enumerate() {
            let i = q
                .members
                .iter()
                .position(|m| m.id == t.id)
                .ok_or("备选方案应来自目标队员")?;
            let mut trial = q.clone();
            for (member, b) in trial.members.iter_mut().zip(&p.team.builds) {
                if let Some(b) = b {
                    member.locks = b.ids.clone().map(Some);
                }
            }
            trial.members[i] = t;
            let alt = Some(index);
            let row = match self.plan(trial.clone()) {
                Ok(compared) => report(
                    &trial.goals(&self)?,
                    &compared,
                    i,
                    alt,
                    filter,
                    input.ancient,
                ),
                Err(e) => Route {
                    unit: trial.members[i].id.clone(),
                    alternative: alt,
                    build: None,
                    combat: None,
                    order_gap: None,
                    speed_cap: None,
                    artifacts: Default::default(),
                    zero: false,
                    trimmed: false,
                    note: Some(e),
                    choices: vec![],
                    remedies: vec![],
                },
            };
            routes.push(row);
        }
        Ok(WishList {
            revision: self.revision,
            routes,
        })
    }
}
