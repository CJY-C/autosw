//! Role fit explains who can use a rune. A split route uses only raw
//! substat totals and complete, jointly feasible hit allocations.
use super::{Config, Gear, Rolls};
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq, Eq, Hash, Ord, PartialOrd)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    Lead,
    Control,
    Support,
    Attack,
    Defense,
    Bruiser,
}
pub const ROLES: [Role; 6] = [
    Role::Lead,
    Role::Control,
    Role::Support,
    Role::Attack,
    Role::Defense,
    Role::Bruiser,
];
impl Role {
    pub fn name(self) -> &'static str {
        match self {
            Self::Lead => "抢速",
            Self::Control => "控制",
            Self::Support => "耐久辅助",
            Self::Attack => "攻击输出",
            Self::Defense => "防御输出",
            Self::Bruiser => "体力输出",
        }
    }
    /// Relative utility per roll. IDs 1/3/5 are the flat forms.
    pub fn weight(self, code: i64) -> f64 {
        let [hp, atk, def, spd, cr, cd, res, acc] = match self {
            Self::Lead => [4, 2, 3, 15, 1, 1, 2, 7],
            Self::Control => [7, 1, 5, 11, 1, 1, 2, 10],
            Self::Support => [10, 1, 9, 9, 0, 0, 7, 3],
            Self::Attack => [3, 10, 2, 8, 10, 9, 1, 2],
            Self::Defense => [5, 0, 10, 8, 9, 8, 2, 2],
            Self::Bruiser => [10, 3, 5, 8, 9, 8, 3, 2],
        };
        f64::from(match code {
            1 | 2 => hp,
            3 | 4 => atk,
            5 | 6 => def,
            8 => spd,
            9 => cr,
            10 => cd,
            11 => res,
            12 => acc,
            _ => 0,
        }) / 10.
    }
    fn key(self, code: i64) -> bool {
        match self {
            Self::Lead => code == 8,
            Self::Control => matches!(code, 8 | 12),
            Self::Support => matches!(code, 2 | 6),
            Self::Attack => matches!(code, 4 | 9 | 10),
            Self::Defense => code == 6,
            Self::Bruiser => code == 2,
        }
    }
    fn useful(self, code: i64) -> bool {
        match self {
            Self::Lead => matches!(code, 8 | 2 | 6 | 12),
            Self::Control => matches!(code, 8 | 2 | 6 | 12),
            Self::Support => matches!(code, 2 | 6 | 8 | 11),
            Self::Attack => matches!(code, 4 | 9 | 10 | 8),
            Self::Defense => matches!(code, 6 | 9 | 10 | 8),
            Self::Bruiser => matches!(code, 2 | 9 | 10 | 8 | 6),
        }
    }
    pub fn set_value(self, set: &str) -> f64 {
        match (self, set) {
            (Self::Lead, "迅速")
            | (Self::Attack, "激怒" | "猛攻" | "刀刃")
            | (Self::Control, "绝望" | "迅速")
            | (Self::Support, "应报" | "忍耐" | "保护")
            | (Self::Defense, "守护" | "反击")
            | (Self::Bruiser, "吸血" | "覆灭") => 1.,
            (_, "意志" | "暴走" | "无形") => 0.95,
            (_, "迅速" | "反击" | "封印") => 0.75,
            _ => 0.45,
        }
    }
}
#[derive(Serialize, Debug)]
pub struct Fit {
    pub role: Role,
    pub points: u8,
}
#[derive(Serialize, Debug)]
pub struct Split {
    pub role: Role,
    pub pattern: String,
    pub stats: Vec<i64>,
    pub strength: f64,
    pub certain: bool,
    pub passes: bool,
}
pub(super) fn fits(cfg: &Config, g: &Gear, r: &Rolls) -> Vec<Fit> {
    let mut fits = Vec::with_capacity(6);
    for role in ROLES {
        let main = if g.slot % 2 == 1 {
            1.
        } else if matches!(g.main, 1 | 3 | 5) {
            0.1
        } else {
            role.weight(g.main).min(1.)
        };
        let mut useful = 0.;
        let mut units = 0.;
        for (s, l) in g.subs.iter().zip(&r.lines) {
            let value = s.base / f64::from(l.cap);
            let m = &cfg.metrics[&s.code];
            let w = if matches!(s.code, 1 | 3 | 5) {
                0.35
            } else {
                1.
            };
            useful += value * (role.weight(s.code) * m.weight * w).min(1.);
            units += value;
        }
        let fit = useful / units.max(1.);
        let power = (units / (4. + f64::from(r.hits))).min(1.);
        let points = 100. * (0.20 * main + 0.10 * role.set_value(&g.group) + 0.70 * fit * power);
        fits.push(Fit {
            role,
            points: points.round().min(100.) as u8,
        })
    }
    fits.sort_by_key(|f| std::cmp::Reverse(f.points));
    fits
}

pub(super) fn split(cfg: &Config, g: &Gear, r: &Rolls, fits: &[Fit]) -> Option<Split> {
    let h = &cfg.high_standard;
    if r.hits + r.remaining < 2 || g.subs.len() < 2 {
        return None;
    }
    let mut best = None::<Split>;
    let mut count_ok = 0;
    for counts in &r.allocations {
        let required =
            counts.iter().enumerate().fold(
                0usize,
                |mask, (i, n)| if *n > 0 { mask | (1 << i) } else { mask },
            );
        let mut valid = false;
        let mut pick = None::<Split>;
        // At +0 and +3 a second line can still be targeted. At later
        // milestones count only lines hit, never a spare high initial value.
        for mask in 1usize..1 << g.subs.len() {
            if mask & required != required
                || mask.count_ones() < 2
                || (r.hits >= 2 && mask != required)
                || (r.hits < 2 && mask.count_ones() != 2)
            {
                continue;
            }
            let selected = |i: usize| mask & (1 << i) != 0;
            let chosen = || g.subs.iter().enumerate().filter(|(i, _)| selected(*i));
            if !chosen().all(|(_, s)| {
                h.counts(cfg, s.code)
                    || (s.code == 12 && h.combo_accuracy && cfg.metrics[&12].weight > 0.)
            }) {
                continue;
            }
            let Some(fit) = fits.iter().find(|f| {
                h.roles.contains(&f.role)
                    && chosen().all(|(_, s)| f.role.useful(s.code))
                    && chosen().any(|(_, s)| f.role.key(s.code))
                    && (g.slot % 2 == 1
                        || (!matches!(g.main, 1 | 3 | 5) && f.role.weight(g.main) >= 0.5))
                    && (f.role != Role::Control || chosen().any(|(_, s)| s.code == 12))
                    && (f.role != Role::Lead || chosen().any(|(_, s)| s.code == 8))
            }) else {
                continue;
            };
            let mut total = 0.;
            let mut limit = 0.;
            for (i, s) in chosen() {
                let cap = f64::from(r.lines[i].cap);
                total += s.base / cap;
                limit += f64::from(crate::rolls::initial_cap(s.code, g.ancient)?) / cap
                    + f64::from(counts[i]);
            }
            let strength = 100. * total / limit;
            if pick.as_ref().is_some_and(|s| s.strength >= strength) {
                continue;
            }
            let mut distribution: Vec<_> = counts.iter().filter(|n| **n != 0).copied().collect();
            distribution.sort_by(|a, b| b.cmp(a));
            let pattern = if r.hits < 2 {
                "试升".to_string()
            } else {
                distribution
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join("+")
            };
            valid = strength + 1e-9 >= f64::from(h.split_pct);
            pick = Some(Split {
                strength,
                role: fit.role,
                stats: chosen().map(|(_, s)| s.code).collect(),
                certain: true,
                passes: valid,
                pattern,
            });
        }
        if valid {
            count_ok += 1
        }
        if let Some(v) = pick {
            if best.as_ref().is_none_or(|b| b.strength < v.strength) {
                best = Some(v)
            }
        }
    }
    if let Some(s) = best.as_mut() {
        s.certain = r.allocations.len() == 1;
        s.passes = count_ok == r.allocations.len();
        if !s.certain {
            s.pattern = "分布待定".into();
        }
    }
    best
}
impl Split {
    pub fn reason(&self, cfg: &Config) -> String {
        let names = self
            .stats
            .iter()
            .map(|k| cfg.metrics[k].name.as_str())
            .collect::<Vec<_>>()
            .join("、");
        format!(
            "{} · {} {} · {}强度 {:.1}%",
            self.role.name(),
            names,
            self.pattern,
            if self.certain { "" } else { "可能最高" },
            self.strength
        )
    }
}
