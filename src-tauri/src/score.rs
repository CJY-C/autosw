use crate::{
    gear::{main_stat, next_target, Gear},
    rolls::{self, Rolls},
    Result,
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) mod grind;
mod high;
mod roles;
pub(crate) mod stock;
pub use grind::Grind;
pub use high::HighStandard;
pub use roles::{Fit, Role, Split, ROLES};

#[derive(Serialize, Deserialize, Clone)]
pub struct Metric {
    pub name: String,
    pub avg: f64,
    pub max: f64,
    pub weight: f64,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Rule {
    pub action: String,
    #[serde(deserialize_with = "crate::gear::read_group")]
    pub group: String,
    pub slot: i64,
    pub quality: i64,
    pub main: i64,
    pub sub: i64,
    pub min: f64,
    pub level: Option<i64>,
}
#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Cutoff {
    #[serde(deserialize_with = "crate::gear::read_group")]
    pub group: String,
    pub slot: i64,
    pub quality: i64,
    pub main: i64,
    pub stat: i64,
    pub raw: bool,
    pub minima: [f64; 4],
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub high_standard: HighStandard,
    #[serde(default)]
    pub cutoffs: Vec<Cutoff>,
    #[serde(default)]
    pub first_cutoff_only: bool,
    pub tier: usize,
    pub metrics: BTreeMap<i64, Metric>,
    pub rules: Vec<Rule>,
}
pub const CUTS: [[f64; 5]; 2] = [[3., 4., 5., 6., 6.5], [5., 6., 6.5, 7., 7.5]];
impl Default for Config {
    fn default() -> Self {
        let mut metrics = BTreeMap::new();
        let mut put = |code: i64, name: &str, avg, max| {
            let weight = match code {
                8 => 1.5,
                218..=220 | 400..=402 | 404..=409 => 1.2,
                _ => 1.,
            };
            metrics.insert(
                code,
                Metric {
                    name: name.into(),
                    avg,
                    max,
                    weight,
                },
            );
        };
        for (c, name, avg, max) in [
            (1, "体力", 255., 375.),
            (2, "体力%", 6.5, 8.),
            (3, "攻击", 15., 20.),
            (4, "攻击%", 6.5, 8.),
            (5, "防御", 15., 20.),
            (6, "防御%", 6.5, 8.),
            (8, "速度", 5., 6.),
            (9, "暴击率%", 5., 6.),
            (10, "暴击伤害%", 5.5, 7.),
            (11, "抵抗%", 6., 8.),
            (12, "命中%", 6., 8.),
            (200, "损血增攻", 11.5, 14.),
            (201, "损血增防", 11.5, 14.),
            (202, "损血增速", 11.5, 14.),
            (204, "攻击强化效果", 4., 5.),
            (205, "防御强化效果", 3., 4.),
            (206, "速度强化效果", 5., 6.),
            (208, "反击增伤", 3., 4.),
            (209, "夹攻增伤", 3., 4.),
            (210, "炸弹增伤", 3., 4.),
            (214, "暴伤减免", 3., 4.),
            (215, "吸血", 6.5, 8.),
            (216, "复活体力", 5., 6.),
            (217, "复活攻击条", 5., 6.),
            (218, "体力附伤", 0.25, 0.3),
            (219, "攻击附伤", 3., 4.),
            (220, "防御附伤", 3., 4.),
            (221, "速度附伤", 32.5, 40.),
            (222, "高血量暴伤", 5., 6.),
            (223, "低血量暴伤", 10., 12.),
            (224, "单体暴伤", 3., 4.),
            (225, "反击及夹攻增伤", 3., 4.),
            (226, "攻防强化效果", 4., 5.),
            (410, "技能 3/4 暴伤", 5., 6.),
            (411, "首次攻击暴伤", 5., 6.),
        ] {
            put(c, name, avg, max)
        }
        for (i, element) in ["火", "水", "风", "光", "暗"].iter().enumerate() {
            put(300 + i as i64, &format!("对{element}增伤"), 4., 5.);
            put(305 + i as i64, &format!("受{element}减伤"), 5., 6.);
        }
        for (start, name, count) in [(400, "暴伤", 4), (404, "治疗", 3), (407, "命中", 3)] {
            for i in 0..count {
                put(start + i, &format!("技能 {} {name}", i + 1), 5., 6.)
            }
        }
        Self {
            high_standard: HighStandard::default(),
            tier: 2,
            metrics,
            rules: vec![],
            cutoffs: vec![],
            first_cutoff_only: false,
        }
    }
}
#[derive(Serialize)]
pub struct Decision {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rta: Option<crate::rta::Need>,
    pub grind: Option<Grind>,
    pub fits: Vec<Fit>,
    pub split: Option<Split>,
    pub assessment: Option<String>,
    pub rolls: Option<Rolls>,
    pub effective_pct: Option<f64>,
    pub action: String,
    pub reasons: Vec<String>,
    pub score: Option<f64>,
    pub parts: Vec<Option<f64>>,
    pub potential: Option<f64>,
    pub target: Option<i64>,
    pub cut: f64,
}
impl Decision {
    pub(crate) fn protect(&mut self, reasons: &[String]) {
        if reasons.is_empty() {
            return;
        }
        if self.action != "保护" {
            self.assessment = Some(std::mem::replace(&mut self.action, "保护".into()));
            self.target = None;
        }
        self.reasons.splice(..0, reasons.iter().cloned());
    }
}
impl Rule {
    pub(crate) fn matches(&self, g: &Gear) -> bool {
        (self.group.is_empty() || self.group == g.group)
            && (self.slot == 0 || (g.kind == "符文" && self.slot == g.slot))
            && (self.quality == 0 || self.quality == g.quality)
            && (self.main == 0 || self.main == g.main)
            && self.level.is_none_or(|l| l == g.level)
            && (self.sub == 0
                || g.subs
                    .iter()
                    .any(|s| s.code == self.sub && s.base + s.grind >= self.min))
    }
}
fn possible(slot: i64, code: i64) -> bool {
    !matches!((slot, code), (1, 5 | 6) | (3, 3 | 4))
}
impl Config {
    pub fn validate(&self) -> Result<()> {
        if self.tier >= 5
            || self.metrics.keys().ne(Self::default().metrics.keys())
            || self.metrics.values().any(|m| {
                m.avg < 0.001 || m.max < m.avg || m.weight < 0. || m.weight > 100. || m.max > 10000.
            })
        {
            return Err("请检查档位、平均值、上限及权重".into());
        }
        self.high_standard.validate(self)?;
        for r in &self.cutoffs {
            let known = |k: i64| k == 0 || (k < 100 && self.metrics.contains_key(&k));
            if !(known(r.stat) || matches!(r.stat, -2 | -1))
                || !known(r.main)
                || !(0..=6).contains(&r.slot)
                || !(0..=5).contains(&r.quality)
                || r.minima.iter().any(|n| {
                    !n.is_finite()
                        || !(0.0..=10000.).contains(n)
                        || (r.stat < 0 && (*n > 4. || n.fract() != 0.))
                })
            {
                return Err("请检查符文各档止损线".into());
            }
        }
        for r in &self.rules {
            if !matches!(r.action.as_str(), "保留" | "忽略" | "强化" | "出售")
                || (r.group.is_empty()
                    && r.slot == 0
                    && r.quality == 0
                    && r.main == 0
                    && r.sub == 0
                    && r.level.is_none())
            {
                return Err("每条规则至少需要一个筛选条件".into());
            }
        }
        Ok(())
    }
    pub(crate) fn below_cutoff(
        &self,
        g: &Gear,
        score: Option<f64>,
        rolls: Option<&Rolls>,
    ) -> Option<(&'static str, String)> {
        if g.kind != "符文" || !(3..=15).contains(&g.level) {
            return None;
        }
        // The +12 substat check remains in force at +13, +14 and +15.
        let stage = (g.level.min(12) / 3) as usize;
        let mut failed = Vec::new();
        let mut uncertain = false;
        let rules = self.cutoffs.iter().enumerate().filter(|(_, r)| {
            r.minima[stage - 1] > 0.
                && (r.group.is_empty() || r.group == g.group)
                && (r.slot == 0 || r.slot == g.slot)
                && (r.main == 0 || r.main == g.main)
                && (r.quality == 0 || r.quality == g.quality)
                && r.stat != g.main
                && !g.innate.is_some_and(|(k, _)| k == r.stat)
                && possible(g.slot, r.stat)
        });
        for (index, rule) in rules {
            let threshold = rule.minima[stage - 1];
            let (name, lo, hi) = match rule.stat {
                -1 | -2 => {
                    let r = rolls?;
                    let (name, [lo, hi]) = if rule.stat == -1 {
                        ("满跳次数", r.maxed)
                    } else {
                        ("最长连跳", r.chain)
                    };
                    (name.to_string(), lo as f64, hi as f64)
                }
                0 => ("综合得分".to_owned(), score?, score?),
                code => {
                    let val = g
                        .subs
                        .iter()
                        .find(|s| s.code == code)
                        .map(|s| s.base + if rule.raw { 0. } else { s.grind })
                        .unwrap_or(0.);
                    let prefix = if rule.raw { "精炼前" } else { "" };
                    (
                        format!("{prefix}{}", self.metrics.get(&code)?.name),
                        val,
                        val,
                    )
                }
            };
            if lo + 1e-9 >= threshold {
                return None;
            }
            let display = if lo != hi {
                format!("{lo}–{hi}")
            } else if rule.stat == 0 {
                format!("{lo:.2}")
            } else {
                lo.to_string()
            };
            let relation = if hi + 1e-9 >= threshold {
                uncertain = true;
                "可能达到"
            } else {
                "低于"
            };
            failed.push(format!(
                "#{} {name} {display} {relation} {threshold}",
                index + 1
            ));
            if self.first_cutoff_only {
                break;
            }
        }
        if failed.is_empty() {
            return None;
        }
        let action = if uncertain { "复核" } else { "出售" };
        Some((
            action,
            format!("+{} 止损 · {}", stage * 3, failed.join("，")),
        ))
    }
    fn ceiling(&self, g: &Gear, score: f64) -> f64 {
        let steps = 4 - (g.level / 3) as usize;
        let reveals = 4usize.saturating_sub(g.subs.len()).min(steps);
        let mut best: f64 = 0.;
        let mut fresh = vec![];
        for (&code, m) in self.metrics.range(..100) {
            let points = m.max / m.avg * m.weight;
            if g.subs.iter().any(|s| s.code == code) {
                best = best.max(points)
            } else if code != g.main
                && !g.innate.is_some_and(|(k, _)| k == code)
                && possible(g.slot, code)
            {
                fresh.push(points)
            }
        }
        // Existing rolls can repeat, newly revealed substats must be distinct.
        fresh.sort_by(|a, b| b.total_cmp(a));
        score + best * (steps - reveals) as f64 + fresh.iter().take(reveals).sum::<f64>()
    }
    pub fn evaluate(&self, g: &Gear) -> Decision {
        self.evaluate_with(g, &[])
    }
    pub(crate) fn evaluate_with(&self, g: &Gear, previous: &[Gear]) -> Decision {
        let rolls = rolls::analyze(g, previous);
        let art = g.kind == "神器";
        let cut = CUTS[art as usize][self.tier];
        let mut reasons = g.warnings.clone();
        let valid_grind = art
            || g.subs.iter().all(|s| {
                s.grind >= 0.
                    && s.grind.fract() == 0.
                    && s.grind <= f64::from(grind::cap(s.code, g.ancient))
            });
        if !valid_grind {
            reasons.push("精炼值超出该属性允许范围，请核对原始数据".into());
        }
        if (art && !(100..=102).contains(&g.main))
            || (!art && (g.main >= 100 || !self.metrics.contains_key(&g.main)))
            || g.innate
                .is_some_and(|(c, v)| !self.metrics.contains_key(&c) || v <= 0.)
        {
            reasons.push("未知主属性或固有属性".into())
        }
        let parts: Vec<_> = g
            .subs
            .iter()
            .map(|s| {
                let m = self
                    .metrics
                    .get(&s.code)
                    .filter(|_| (s.code >= 200) == art && s.base > 0. && s.grind >= 0.)?;
                Some((s.base + s.grind) / m.avg * m.weight)
            })
            .collect();
        let score: Option<f64> = parts.iter().copied().sum();
        if score.is_none() {
            reasons.push("副属性无法计分".into())
        }
        if !art
            && g.stars == 6
            && g.level == 15
            && main_stat(g.main, 15) != Some(g.value)
            && reasons.is_empty()
        {
            reasons.push("主属性与六星 +15 数值不符".into());
        }
        let target = if art { None } else { next_target(g.level) };
        let potential = target
            .filter(|&t| t <= 12)
            .and_then(|_| score.map(|n| self.ceiling(g, n)));
        let effective_pct = rolls
            .as_ref()
            .map(|r| self.high_standard.efficiency(self, g, r));
        if !art && rolls.is_none() && reasons.is_empty() {
            reasons.push("副属性与可用强化档位不符，无法还原跳数".into())
        }
        let fits = rolls
            .as_ref()
            .filter(|_| score.is_some())
            .map(|r| roles::fits(self, g, r))
            .unwrap_or_default();
        let split = rolls.as_ref().and_then(|r| roles::split(self, g, r, &fits));
        let pass = if target.is_some() { "强化" } else { "保留" };
        // Converted lines may no longer reveal their old hits, but today's
        // grind headroom is still known. Keep the action protected.
        let mut grind = score
            .filter(|_| {
                !art && g.stars == 6
                    && (0..=15).contains(&g.level)
                    && valid_grind
                    && g.warnings.is_empty()
            })
            .and_then(|s| Grind::project(self, g, s));
        let action = if !reasons.is_empty() {
            "复核"
        } else if let Some((index, rule)) = self
            .rules
            .iter()
            .enumerate()
            .find(|(_, r)| r.matches(g) && (r.action != "强化" || target.is_some()))
        {
            // Existing keep rules exempt a rune from sale at any level.
            // Only finished runes receive a keep verdict.
            let outcome = match rule.action.as_str() {
                "保留" => pass,
                other => other,
            };
            reasons.push(format!("命中自定义规则 #{} · {outcome}", index + 1));
            outcome
        } else if let Some((action, reason)) = self.below_cutoff(g, score, rolls.as_ref()) {
            reasons.push(reason);
            action
        } else if potential.or(score).is_none_or(|s| s + 1e-9 < cut) {
            reasons.push(match potential {
                Some(n) => format!("至 +12 最高约 {n:.2} 分，低于评分线 {cut}"),
                None => format!("副属性已定型，得分未达评分线 {cut}"),
            });
            "出售"
        } else if let (true, Some(r), Some(pct)) =
            (self.high_standard.enabled, &rolls, effective_pct)
        {
            if let Some(failed) = self.high_standard.check(self, g, r, pct, &mut reasons) {
                let combo = split.as_ref().filter(|_| self.high_standard.use_split);
                if let Some(p) = combo.filter(|p| p.passes) {
                    reasons.clear();
                    reasons.push(p.reason(self));
                    pass
                } else if let Some(why) = grind.as_mut().and_then(|p| p.check(self, g)) {
                    reasons.clear();
                    reasons.push(why);
                    if grind.as_ref().is_some_and(|p| p.required) {
                        reasons.push(grind::NO_STOCK.into());
                    }
                    pass
                } else if let Some(p) = combo.filter(|p| {
                    !p.certain && p.strength + 1e-9 >= f64::from(self.high_standard.split_pct)
                }) {
                    reasons.push(format!("{}，需核对逐档记录", p.reason(self)));
                    "复核"
                } else {
                    if let Some(p) = combo {
                        reasons.push(format!(
                            "{}，要求 {}%",
                            p.reason(self),
                            self.high_standard.split_pct
                        ))
                    }
                    failed
                }
            } else {
                pass
            }
        } else {
            reasons.push(if score.is_some_and(|s| s + 1e-9 >= cut) {
                "当前得分达到评分线".into()
            } else {
                "仍有达标潜力，强化后重新评估".into()
            });
            pass
        };
        if action == "强化" && target == Some(15) {
            reasons.push("副属性已定型，升至 +15 只提升主属性".into());
        }
        let mut decision = Decision {
            rta: None,
            fits,
            split,
            grind,
            assessment: None,
            rolls,
            effective_pct,
            action: action.into(),
            reasons,
            score,
            parts,
            potential,
            target: target.filter(|_| action == "强化"),
            cut,
        };
        if g.kind == "符文" && g.batch_allowed() && decision.action == "强化" {
            if !g.protected.is_empty() {
                decision.reasons.insert(0, "已锁定，仅可跟踪强化".into());
            }
        } else {
            decision.protect(&g.protected);
        }
        decision
    }
}
