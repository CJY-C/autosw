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

#[derive(Clone, Copy, Default, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SpeedMode {
    #[default]
    Auto,
    Normal,
    Floor,
    Zero,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Target {
    pub id: String,
    pub title: String,
    pub role: Role,
    pub speed: SpeedMode,
    pub weights: Option<[f64; 8]>,
    pub sets: Vec<String>,
    pub main: [i64; 3],
    // Bind the physical rune ID, not "whatever is in this slot next time".
    pub locks: [Option<String>; 6],
    /// None keeps the equipped RTA artifact in that slot.
    pub artifacts: [Option<String>; 2],
    pub min: Stats,
    pub ideal: Stats,
    pub focus: usize,
    pub boost: f64,
}
impl Default for Target {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            role: Role::Support,
            speed: SpeedMode::Auto,
            weights: None,
            sets: vec![],
            main: [0; 3],
            locks: Default::default(),
            artifacts: Default::default(),
            min: [0; 8],
            ideal: [0; 8],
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
    pub tower_half: bool,
    pub tower_auto: bool,
    pub arena: bool,
    pub leader_element: i64,
    pub order: Vec<String>,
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
            tower_half: false,
            tower_auto: false,
            arena: false,
            leader_element: 0,
            order: vec![],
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
    pub artifacts: [Option<String>; 2],
    pub panel: Panel,
    pub changes: u8,
    pub borrowed: u8,
    pub upgrades: u8,
    pub score: f64,
    pub missing: Stats,
    pub ideal_missing: Stats,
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
        if self.title.chars().count() > 32 {
            return Err("方案名称最多 32 字".into());
        }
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
        if self
            .weights
            .is_some_and(|w| w.iter().any(|v| !(0.0..=5.0).contains(v)))
        {
            return Err("配装属性权重应在 0 至 5 之间".into());
        }
        if self
            .ideal
            .iter()
            .zip(self.min)
            .any(|(&n, m)| n > 0 && n < m)
        {
            return Err("理想值应不低于最低线，可留空不设目标".into());
        }
        if !(0.0..=100.0).contains(&self.boost)
            || self.focus >= 8
            || self
                .min
                .iter()
                .zip(self.ideal)
                .zip([2_000_000, 100000, 100000, 2000, 100, 1000, 100, 100])
                .any(|((&x, y), n)| x < 0 || x > n || y < 0 || y > n)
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
    pub artifacts: [Option<&'a Gear>; 2],
    pub required: [u8; 26],
    pub scale: [f64; 8],
    pub weights: [f64; 8],
    pub present: [Option<String>; 6],
    pub zero: bool,
    pub focus: usize,
    pub order: Vec<usize>,
    pub tower_tenths: i32,
    pub leader: i32,
    pub spacing: i32,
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
        let mut artifacts = [None; 2];
        for (i, id) in target.artifacts.iter().enumerate() {
            let slot = i as i64 + 1;
            artifacts[i] = if let Some(id) = id {
                let expected = if i == 0 {
                    ["", "水", "火", "风", "光", "暗"]
                        .get(unit.attribute as usize)
                        .copied()
                } else {
                    ["", "攻击型", "防御型", "体力型", "辅助型"]
                        .get(unit.style as usize)
                        .copied()
                };
                let art = data
                    .profile
                    .items
                    .iter()
                    .find(|g| {
                        &g.id == id
                            && g.kind == "神器"
                            && g.slot == slot
                            && expected == Some(g.group.as_str())
                            && g.level == 15
                            && matches!((g.main, g.value), (100, 1500.) | (101 | 102, 100.))
                            && !data.blocked.contains(id)
                            && g.warnings
                                .iter()
                                .all(|s| s == "锁定状态未知" || s == "缺少完整 RTA 装备信息")
                            && (g.arena_owner.is_some()
                                || !g.protected.iter().any(|p| p == "RTA 装备"))
                            && (request.borrow
                                || g.arena_owner.as_ref().is_none_or(|x| x == &unit.id))
                    })
                    .ok_or_else(|| {
                        format!(
                            "{} 的 {} 不可用，请检查神器属性、类型、占用与标记",
                            unit.name, id
                        )
                    })?;
                Some(art)
            } else {
                worn.iter()
                    .copied()
                    .find(|g| g.kind == "神器" && g.slot == slot)
            };
        }
        let fixed = Bonus::fixed(unit, &artifacts.into_iter().flatten().collect::<Vec<_>>());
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
        let zero =
            target.speed == SpeedMode::Zero || (target.speed == SpeedMode::Auto && unit.is_leo());
        if zero
            && (target.main[0] == 8
                || required[3] > 0
                || target.min[3].max(target.ideal[3]) > base[3])
        {
            return Err(format!(
                "{} 的速度 +0 与迅速套、2 号速度或速度目标冲突，请调整条件或手动改用常规配速",
                unit.name
            ));
        }
        let mut weights = target
            .weights
            .unwrap_or_else(|| super::gaps::CODES.map(|c| target.role.weight(c)));
        let constrained = zero || target.speed == SpeedMode::Floor;
        if constrained {
            weights[3] = 0.;
        }
        // Old saved targets used speed as the default tie-break even on Leo.
        let focus = if constrained && target.focus == 3 {
            0
        } else {
            target.focus
        };
        let order = super::timing::order(data, request);
        let spacing = if unit.is_leo() { 0 } else { request.spacing };
        let tower_tenths = match (request.tower_auto, data.profile.roster.speed_tower.as_ref()) {
            (true, Some(t)) => t.tenths,
            (true, None) => 0,
            _ => request.tower * 10 + if request.tower_half { 5 } else { 0 },
        };
        let leader = if request.leader_element == 0 || request.leader_element == unit.attribute {
            request.leader
        } else {
            0
        };
        Ok(Self {
            data,
            request,
            target,
            unit,
            base,
            fixed,
            artifacts,
            required,
            scale,
            weights,
            zero,
            focus,
            order,
            tower_tenths,
            leader,
            spacing,
            present: current.runes,
        })
    }
    pub fn set_value(&self, name: &str) -> f64 {
        if name == "迅速" && (self.zero || self.target.speed == SpeedMode::Floor) {
            0.
        } else {
            self.target.role.set_value(name)
        }
    }
    pub fn speed_allowed(&self, r: &Gear) -> bool {
        !self.zero
            || (r.main != 8
                && r.innate.is_none_or(|(code, _)| code != 8)
                && r.subs.iter().all(|s| s.code != 8))
    }
    pub fn gear(&self, index: usize) -> &Gear {
        &self.data.profile.items[index]
    }
    pub fn missing(&self, stats: Stats) -> Stats {
        std::array::from_fn(|i| (self.target.min[i] - stats[i]).max(0))
    }
    pub fn ideal_missing(&self, stats: Stats) -> Stats {
        std::array::from_fn(|i| (self.target.ideal[i] - stats[i]).max(0))
    }
    pub fn wanted(&self, stats: Stats) -> Stats {
        std::array::from_fn(|i| (self.target.ideal[i].max(self.target.min[i]) - stats[i]).max(0))
    }
    // Compare shortfalls in equivalent high rolls. A zero role weight
    // should not erase a player's explicitly entered soft target.
    pub fn distance(&self, stats: Stats) -> f64 {
        self.ideal_missing(stats)
            .into_iter()
            .enumerate()
            .map(|(i, n)| {
                f64::from(n) / self.scale[i]
                    * if self.weights[i] > 0. {
                        self.weights[i]
                    } else {
                        1.
                    }
            })
            .sum()
    }
    pub fn build(&self, c: &Candidate) -> Build {
        Build {
            ids: c.ids.map(|i| self.gear(i).id.clone()),
            artifacts: self.artifacts.map(|a| a.map(|g| g.id.clone())),
            panel: Panel {
                stats: c.stats,
                sets: panel::names(&c.active),
            },
            changes: c.changes,
            borrowed: c.borrowed,
            upgrades: c.upgrades,
            score: (c.score * 100.).round() / 100.,
            missing: self.missing(c.stats),
            ideal_missing: self.ideal_missing(c.stats),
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
            || (self.tower == 15 && self.tower_half)
            || !(0..=5).contains(&self.leader_element)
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
        if !self.order.is_empty()
            && (self.order.len() != units.len() || self.order.iter().any(|id| !units.remove(id)))
        {
            return Err("出手顺序必须恰好包含每位队员一次".into());
        }
        let goals = self
            .members
            .iter()
            .map(|t| Goal::new(data, self, t))
            .collect::<Result<Vec<_>>>()?;
        let mut used = HashSet::new();
        for g in &goals {
            for art in g.artifacts.into_iter().flatten() {
                if !used.insert(&art.id) {
                    return Err(format!("{} 被队员重复使用，请更换其中一件神器", art.id));
                }
            }
        }
        Ok(goals)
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
