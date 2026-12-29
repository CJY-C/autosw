use crate::Result;
use serde::{Deserialize, Serialize};

// Coordinates are in units of 1/1036 of client height. The inventory is
// right-aligned and the power-up modal is centred.
pub const H: usize = 1036;
pub const W: usize = 1554;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Word {
    pub x: i32,
    pub y: i32,
    pub text: String,
}
pub struct Frame {
    pub rgb: Vec<u8>,
    pub words: Vec<Word>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub enum Page {
    Grid,
    Detail,
    Upgrade,
    Unknown,
}
impl Frame {
    pub fn normalized(
        pixels: &[u8],
        w: usize,
        h: usize,
        channels: usize,
        bgr: bool,
    ) -> Result<Self> {
        if !(3..=4).contains(&channels)
            || h < 680
            || w < 1020
            || w > 8192
            || h > 8192
            || pixels.len() != w * h * channels
            || (w as f64 / h as f64 - 1.5).abs() > 0.012
        {
            return Err("需要 3:2 游戏客户区，建议 1920×1280 或 1536×1024".into());
        }
        let mut rgb = Vec::with_capacity(W * H * 3);
        for y in 0..H {
            for x in 0..W {
                let i = ((y * h / H) * w + x * w / W) * channels;
                if bgr {
                    rgb.extend([pixels[i + 2], pixels[i + 1], pixels[i]])
                } else {
                    rgb.extend(&pixels[i..i + 3])
                }
            }
        }
        Ok(Self { rgb, words: vec![] })
    }
    pub fn region(&self, l: i32, t: i32, r: i32, b: i32) -> String {
        let mut words: Vec<_> = self
            .words
            .iter()
            .filter(|w| w.x >= l && w.x < r && w.y >= t && w.y < b)
            .collect();
        words.sort_by_key(|w| w.x);
        words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<String>()
            .replace([' ', '　'], "")
            .replace('％', "%")
            .replace('＋', "+")
            .replace('，', ",")
            .replace('（', "(")
            .replace('）', ")")
    }
    pub fn pixel(&self, x: usize, y: usize) -> (u8, u8, u8) {
        let i = (y * W + x) * 3;
        (self.rgb[i], self.rgb[i + 1], self.rgb[i + 2])
    }
    pub fn gold(&self, x: usize, y: usize) -> bool {
        let (r, g, b) = self.pixel(x, y);
        r > 145 && g > 90 && (r as i32 - b as i32) > 48
    }
    pub fn page(&self) -> Page {
        if self.region(640, 112, 900, 194).contains("符文强化")
            && self.region(377, 656, 601, 718).contains("强化费用")
            && self.region(463, 736, 694, 815) == "强化"
            && self.region(673, 848, 879, 938) == "关闭"
        {
            return Page::Upgrade;
        }
        if self.region(981, 5, 1440, 75).contains("符文(")
            && self.region(1345, 267, 1548, 337) == "强化"
            && self.region(1345, 341, 1548, 416) == "出售"
            && self.gold(1367, 292)
            && self.gold(1505, 370)
        {
            return Page::Detail;
        }
        if self.region(985, 8, 1224, 78) == "符文管理"
            && self.region(953, 80, 1130, 133).contains("主属性")
            && self.region(953, 183, 1130, 239).contains("副属性")
            && self.gold(1064, 412)
        {
            return Page::Grid;
        }
        Page::Unknown
    }
}

use crate::gear::Gear;
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Reading {
    pub title: String,
    pub level: i64,
    pub main: (i64, i64),
    pub lines: Vec<(i64, i64)>,
}
fn amount(s: &str) -> Option<u64> {
    let groups: Vec<_> = s.split(',').collect();
    if groups.len() > 1 && (groups[0].len() > 3 || groups.iter().skip(1).any(|g| g.len() != 3)) {
        return None;
    }
    if groups
        .iter()
        .any(|g| g.is_empty() || !g.bytes().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    groups
        .concat()
        .parse::<u64>()
        .ok()
        .filter(|n| *n > 0 && *n <= 9_999_999_999)
}
fn stat(s: &str) -> Option<(i64, i64)> {
    let (label, value) = s.split_once('+')?;
    let pct = value.ends_with('%');
    let code = match (label, pct) {
        ("体力", false) => 1,
        ("体力", true) => 2,
        ("攻击力", false) => 3,
        ("攻击力", true) => 4,
        ("防御力", false) => 5,
        ("防御力", true) => 6,
        ("速度" | "攻击速度", false) => 8,
        ("暴击率", true) => 9,
        ("暴击伤害", true) => 10,
        ("效果抵抗", true) => 11,
        ("效果命中", true) => 12,
        _ => return None,
    };
    Some((
        code,
        amount(value.strip_suffix('%').unwrap_or(value))? as i64,
    ))
}
impl Reading {
    fn named(&self, g: &Gear) -> bool {
        let name = format!("{}符文({})", g.group, g.slot);
        self.title == name
            || g.ancient
                && ["远古", "古代"]
                    .iter()
                    .any(|prefix| self.title.strip_prefix(prefix) == Some(name.as_str()))
    }
    pub fn matches(&self, g: &Gear) -> bool {
        if g.kind != "符文"
            || !self.named(g)
            || self.level != g.level
            || self.main != (g.main, g.value as i64)
        {
            return false;
        }
        let mut stats: Vec<_> = g
            .innate
            .iter()
            .map(|(k, v)| (*k, *v as i64))
            .chain(g.subs.iter().map(|s| (s.code, (s.base + s.grind) as i64)))
            .collect();
        stats.sort();
        stats == self.lines
    }
    pub fn upgraded(&self, g: &Gear, target: i64) -> Option<Gear> {
        if !self.named(g)
            || self.level != target
            || self.main.0 != g.main
            || self.main.1 <= g.value as i64
        {
            return None;
        }
        let mut next = g.clone();
        next.level = target;
        next.value = self.main.1 as f64;
        let mut changes = 0;
        for &(code, value) in &self.lines {
            if let Some(s) = next.subs.iter_mut().find(|s| s.code == code) {
                let delta = value as f64 - s.base - s.grind;
                if delta < 0. {
                    return None;
                }
                if delta > 0. {
                    changes += 1;
                    s.base += delta
                }
            } else if !g
                .innate
                .is_some_and(|(k, v)| k == code && v as i64 == value)
            {
                if next.subs.len() >= 4 {
                    return None;
                }
                changes += 1;
                next.subs.push(crate::gear::Stat {
                    code,
                    base: value as f64,
                    grind: 0.,
                    converted: false,
                })
            }
        }
        (changes == 1 && self.matches(&next)).then_some(next)
    }
}
impl Frame {
    pub fn reading(&self) -> Option<Reading> {
        let modal = match self.page() {
            Page::Upgrade => true,
            Page::Detail => false,
            _ => return None,
        };
        self.read_attributes(modal)
    }
    fn read_attributes(&self, modal: bool) -> Option<Reading> {
        let name = if modal {
            self.region(270, 383, 866, 451)
        } else {
            self.region(996, 6, 1440, 77)
        };
        let (level, rest) = if let Some(s) = name.strip_prefix('+') {
            let n = s.bytes().take_while(u8::is_ascii_digit).count();
            (amount(&s[..n])? as i64, &s[n..])
        } else {
            (0, name.as_str())
        };
        let title = rest.rsplit('的').next()?.to_owned();
        let main = stat(&if modal {
            self.region(884, 360, 1139, 407)
        } else {
            self.region(1035, 87, 1336, 134)
        })?;
        let mut lines = Vec::new();
        let mut push = |s: String| -> Option<()> {
            if !s.is_empty() {
                lines.push(stat(&s)?)
            }
            Some(())
        };
        if modal {
            for y in [432, 472, 512, 552, 592] {
                push(self.region(876, y - 20, 1145, y + 20))?
            }
        } else {
            push(self.region(1035, 134, 1336, 180))?;
            for y in [215, 249, 283, 317] {
                push(self.region(893, y - 17, 1336, y + 17))?
            }
        }
        lines.sort();
        if lines.windows(2).any(|w| w[0].0 == w[1].0) {
            return None;
        }
        Some(Reading {
            title,
            level,
            main,
            lines,
        })
    }
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ReviewQuote {
    pub count: u64,
    pub goal: i64,
    pub cost: u64,
}
impl Frame {
    pub fn review_quote(&self) -> Option<ReviewQuote> {
        if !self.region(564, 175, 992, 255).contains("强化")
            || !self.region(570, 672, 754, 748).contains("强化费用")
            || self.region(804, 777, 1033, 870) != "取消"
        {
            return None;
        }
        let selected = self.region(550, 290, 1002, 336);
        let digits = selected
            .strip_prefix("已选符文数量")?
            .trim_start_matches([':', '：'])
            .strip_suffix('个')?;
        let count = amount(digits)?;
        let goal = amount(self.region(701, 408, 851, 485).strip_prefix('+')?)? as i64;
        let cost = amount(&self.region(780, 673, 985, 752))?;
        (count <= 30 && (1..=15).contains(&goal)).then_some(ReviewQuote { count, goal, cost })
    }
    pub fn review_status(&self) -> String {
        if let Some(q) = self.review_quote() {
            return format!(
                "游戏已选 {} 枚 → +{} · 费用 {} 蓝水",
                q.count, q.goal, q.cost
            );
        }
        if self.region(564, 175, 992, 255).contains("强化属性") {
            return "批量确认中，未读全数量、目标档位或费用".into();
        }
        if self.region(485, 24, 1060, 117).contains("强化") {
            return "批量强化中，等结果显示后点开符文查看属性".into();
        }
        if self.page() == Page::Grid {
            return "符文管理中，点开详情可核对属性".into();
        }
        "正在等符文详情或批量结果".into()
    }
    /// The upgrade and sell buttons in a selected batch are dimmed. Never
    /// rely on their tint to identify a selected detail pane.
    pub fn review_detail(&self) -> Option<Reading> {
        self.reading().or_else(|| {
            if !self.region(981, 5, 1440, 75).contains("符文(")
                || self.region(1345, 267, 1548, 337) != "强化"
                || self.region(1345, 341, 1548, 416) != "出售"
                || self.region(564, 175, 992, 255).contains("强化属性")
            {
                return None;
            }
            self.read_attributes(false)
        })
    }
    pub fn batch_reading(&self) -> Option<Reading> {
        if !self.region(485, 24, 1060, 117).contains("强化")
            || !["取消", "关闭", "确认", "确定", "完成"]
                .iter()
                .any(|s| self.region(1020, 846, 1470, 990).contains(s))
        {
            return None;
        }
        let name = self.region(110, 250, 742, 346);
        let name = name.strip_prefix('+')?;
        let n = name.bytes().take_while(u8::is_ascii_digit).count();
        let level = amount(&name[..n])? as i64;
        let title = name[n..].rsplit('的').next()?.to_owned();
        if !title.contains("符文(") || !title.ends_with(')') || !(1..=15).contains(&level) {
            return None;
        }
        let main = stat(&self.region(211, 347, 538, 409))?;
        let mut lines = vec![];
        let innate = self.region(211, 409, 538, 461);
        if !innate.is_empty() {
            lines.push(stat(&innate)?);
        }
        for y in [510, 555, 600, 645] {
            let value = self.region(65, y - 22, 674, y + 22);
            if !value.is_empty() {
                let base = value.split(['(', '▲', '↑', '△']).next()?;
                lines.push(stat(base)?);
            }
        }
        lines.sort();
        if lines.is_empty() || lines.windows(2).any(|w| w[0].0 == w[1].0) {
            return None;
        }
        Some(Reading {
            title,
            level,
            main,
            lines,
        })
    }
}
