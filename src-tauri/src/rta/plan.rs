use super::{
    panel::{self, pieces, set_no, Bonus},
    search::Candidate,
    Panel, Stats, Unit,
};
use crate::{
    gear::{Gear, Profile},
    score::Role,
    storage::Store,
    Result,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Target {
    pub id: String,
    pub role: Role,
    pub sets: Vec<String>,
    pub main: [i64; 3],
    // Bind the physical rune ID, not "whatever is in this slot next time".
    pub locks: [Option<String>; 6],
    pub min: Stats,
    pub focus: usize,
    pub boost: f64,
}
impl Default for Target {
    fn default() -> Self {
        Self {
            id: String::new(),
            role: Role::Support,
            sets: vec![],
            main: [0; 3],
            locks: Default::default(),
            min: [0; 8],
            focus: 3,
            boost: 0.,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Request {
    pub members: Vec<Target>,
    pub min_level: i64,
    pub borrow: bool,
    pub finish: bool,
    pub leader: i32,
    pub tower: i32,
    pub spacing: i32,
    pub variant: usize,
    pub budget: Option<u64>,
}
impl Default for Request {
    fn default() -> Self {
        Self {
            members: vec![],
            min_level: 12,
            borrow: false,
            finish: false,
            leader: 0,
            tower: 15,
            spacing: 0,
            variant: 0,
            budget: None,
        }
    }
}

#[derive(Clone)]
pub struct Snapshot {
    pub(super) listed: Vec<super::Offer>,
    pub(super) revision: u64,
    pub(super) profile: Profile,
    pub(super) blocked: HashSet<String>,
}

impl Store {
    pub fn rta_snapshot(&self, account: &str, revision: u64) -> Result<Snapshot> {
        let (profile, book, marks) = self.inventory(account)?;
        if book.revision() != revision {
            return Err("仓库已更新，请重新计算配装".into());
        }
        Ok(Snapshot::new(profile, &book, &marks))
    }
}

#[derive(Serialize, Debug, Clone)]
pub struct Build {
    pub ids: [String; 6],
    pub panel: Panel,
    pub changes: u8,
    pub borrowed: u8,
    pub upgrades: u8,
    pub score: f64,
    pub missing: Stats,
}
#[derive(Serialize, Debug)]
pub struct Preview {
    pub id: String,
    pub counts: [usize; 6],
    pub checked: usize,
    pub trimmed: bool,
    pub notes: Vec<String>,
    pub choices: Vec<Build>,
}

#[derive(Serialize, Debug)]
pub struct Plan {
    pub revision: u64,
    pub previews: Vec<Preview>,
    pub team: super::team::Team,
    pub advice: super::Advice,
}

pub(super) fn main_allowed(slot: i64, c: i64) -> bool {
    match slot {
        1 => c == 3,
        3 => c == 5,
        5 => c == 1,
        2 => matches!(c, 1..=6 | 8),
        4 => matches!(c, 1..=6 | 9 | 10),
        6 => matches!(c, 1..=6 | 11 | 12),
        _ => false,
    }
}
impl Target {
    pub(super) fn required(&self) -> Result<[u8; 26]> {
        let mut required = [0; 26];
        if self.sets.len() > 3 {
            return Err("每只魔灵最多选三套".into());
        }
        let mut total = 0;
        for name in &self.sets {
            let n = set_no(name)
                .filter(|n| *n != 25)
                .ok_or("请选择可成套的套装")?;
            let count = pieces(n);
            required[n as usize] += count;
            total += count;
        }
        if total > 6 {
            return Err(format!("已选套装共需 {total} 枚，超过六个号位"));
        }
        if !(0.0..=100.0).contains(&self.boost)
            || self.focus >= 8
            || self
                .min
                .iter()
                .zip([2_000_000, 100000, 100000, 2000, 100, 1000, 100, 100])
                .any(|(x, n)| *x < 0 || *x > n)
        {
            return Err("目标面板数值超出范围".into());
        }
        for (i, &m) in self.main.iter().enumerate() {
            if m != 0 && !main_allowed((2 * i + 2) as i64, m) {
                return Err(format!("{} 号位主属性无效", 2 * i + 2));
            }
        }
        Ok(required)
    }
    pub(super) fn matches_slot(&self, g: &Gear) -> bool {
        let slot = g.slot as usize;
        let main = if slot % 2 == 0 {
            self.main[slot / 2 - 1]
        } else {
            0
        };
        (main == 0 || main == g.main) && self.locks[slot - 1].as_ref().is_none_or(|id| id == &g.id)
    }
}

pub(super) struct Goal<'a> {
    pub data: &'a Snapshot,
    pub request: &'a Request,
    pub target: &'a Target,
    pub unit: &'a Unit,
    pub base: Stats,
    pub fixed: Bonus,
    pub required: [u8; 26],
    pub scale: [f64; 8],
    pub weights: [f64; 8],
    pub present: [Option<String>; 6],
}
impl<'a> Goal<'a> {
    pub fn new(data: &'a Snapshot, request: &'a Request, target: &'a Target) -> Result<Self> {
        let required = target.required()?;
        let unit = data
            .profile
            .roster
            .units
            .iter()
            .find(|u| u.id == target.id)
            .ok_or("所选魔灵已不在档案，请重选")?;
        let base = unit
            .base
            .ok_or_else(|| format!("{} 缺少基础属性", unit.name))?;
        let worn: Vec<_> = data
            .profile
            .items
            .iter()
            .filter(|g| g.arena_owner.as_ref() == Some(&unit.id))
            .collect();
        let current = panel::equipped(unit, &worn);
        if current.conflict {
            return Err(format!("{} 的 RTA 装备冲突，请同步最新整仓", unit.name));
        }
        let arts = worn
            .into_iter()
            .filter(|g| g.kind == "神器")
            .collect::<Vec<_>>();
        let fixed = Bonus::fixed(unit, &arts);
        let scale = [
            base[0] as f64 * 0.08,
            base[1] as f64 * 0.08,
            base[2] as f64 * 0.08,
            6.,
            6.,
            7.,
            8.,
            8.,
        ];
        let weights = [2, 4, 6, 8, 9, 10, 11, 12].map(|c| target.role.weight(c));
        Ok(Self {
            data,
            request,
            target,
            unit,
            base,
            fixed,
            required,
            scale,
            weights,
            present: current.runes,
        })
    }
    pub fn gear(&self, index: usize) -> &Gear {
        &self.data.profile.items[index]
    }
    pub fn missing(&self, stats: Stats) -> Stats {
        std::array::from_fn(|i| (self.target.min[i] - stats[i]).max(0))
    }
    pub fn build(&self, c: &Candidate) -> Build {
        Build {
            ids: c.ids.map(|i| self.gear(i).id.clone()),
            panel: Panel {
                stats: c.stats,
                sets: panel::names(&c.active),
            },
            changes: c.changes,
            borrowed: c.borrowed,
            upgrades: c.upgrades,
            score: (c.score * 100.).round() / 100.,
            missing: self.missing(c.stats),
        }
    }
}

impl Request {
    pub(super) fn goals<'a>(&'a self, data: &'a Snapshot) -> Result<Vec<Goal<'a>>> {
        if !(1..=super::team::MAX).contains(&self.members.len()) {
            return Err("请选择 1 至 6 只魔灵".into());
        }
        if !matches!(self.min_level, 0 | 3 | 6 | 9 | 12 | 15)
            || !(0..=100).contains(&self.leader)
            || !(0..=15).contains(&self.tower)
            || !(0..=100).contains(&self.spacing)
            || self.variant > 2
            || self.budget.is_some_and(|n| n > 9_007_199_254_740_991)
        {
            return Err("最低强化度或出手顺序设置无效".into());
        }
        let mut units = HashSet::new();
        let mut reserved = HashSet::new();
        for t in &self.members {
            if !units.insert(&t.id) {
                return Err("同一个魔灵实例无法加入两次".into());
            }
            for id in t.locks.iter().flatten() {
                if !reserved.insert(id) {
                    return Err(format!("{id} 被重复固定，请先解除其中一处"));
                }
            }
        }
        self.members
            .iter()
            .map(|t| Goal::new(data, self, t))
            .collect()
    }
}

impl Snapshot {
    pub(crate) fn new(profile: Profile, book: &crate::review::Book, marks: &[String]) -> Self {
        let blocked = marks.iter().chain(book.contested()).cloned().collect();
        Self {
            revision: book.revision(),
            profile,
            blocked,
            listed: book.offers(),
        }
    }
    pub fn plan(&self, request: Request) -> Result<Plan> {
        let goals = request.goals(self)?;
        let pools = super::team::search_all(&goals);
        let previews = goals
            .iter()
            .zip(&pools)
            .map(|(goal, p)| p.preview(goal))
            .collect();
        let team = super::team::assign(&goals, &pools);
        let advice = super::advice::analyze(&goals, &team);
        Ok(Plan {
            advice,
            revision: self.revision,
            previews,
            team,
        })
    }
}
