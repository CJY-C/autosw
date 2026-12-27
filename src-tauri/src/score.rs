use crate::{gear::Gear, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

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
#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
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
            tier: 2,
            metrics,
            rules: vec![],
        }
    }
}
#[derive(Serialize)]
pub struct Decision {
    pub action: String,
    pub reasons: Vec<String>,
    pub score: Option<f64>,
    pub parts: Vec<Option<f64>>,
    pub potential: Option<f64>,
    pub target: Option<i64>,
    pub cut: f64,
}
impl Rule {
    fn matches(&self, g: &Gear) -> bool {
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
    pub fn evaluate(&self, g: &Gear) -> Decision {
        let art = g.kind == "神器";
        let cut = CUTS[art as usize][self.tier];
        let mut reasons = g.protected.clone();
        reasons.extend(g.warnings.clone());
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
        let target = (!art && (0..12).contains(&g.level)).then(|| (g.level / 3 + 1) * 3);
        // Optimistic upper bound. Newly revealed stats may also roll on later steps.
        let potential = target.and_then(|_| {
            let best = self
                .metrics
                .iter()
                .filter(|(code, _)| {
                    **code < 100
                        && **code != g.main
                        && !g.innate.is_some_and(|(c, _)| c == **code)
                        && (g.subs.len() < 4 || g.subs.iter().any(|s| s.code == **code))
                })
                .map(|(_, m)| m.max / m.avg * m.weight)
                .fold(0., f64::max);
            Some(score? + (4 - g.level / 3) as f64 * best)
        });
        let action = if !g.protected.is_empty() {
            "保护"
        } else if !reasons.is_empty() {
            "复核"
        } else if let Some((index, rule)) = self
            .rules
            .iter()
            .enumerate()
            .find(|(_, r)| r.matches(g) && (r.action != "强化" || target.is_some()))
        {
            reasons.push(format!("命中自定义规则 #{}", index + 1));
            rule.action.as_str()
        } else if score.is_some_and(|s| s + 1e-9 >= cut) {
            reasons.push("当前得分达到保留线".into());
            "保留"
        } else if potential.is_some_and(|s| s + 1e-9 >= cut) {
            reasons.push("仍有达标潜力，强化后重新评估".into());
            "强化"
        } else {
            reasons.push("当前得分及强化潜力均低于保留线".into());
            "出售"
        };
        Decision {
            action: action.into(),
            reasons,
            score,
            parts,
            potential,
            target,
            cut,
        }
    }
}
