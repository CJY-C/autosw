use crate::{storage::err, Result};
use base64::prelude::*;
use serde::{Deserialize, Serialize};
use std::io::Cursor;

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
    Sets,
    MainStat,
    Number,
    Search,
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
    pub fn png(&self, stride: usize) -> Result<Vec<u8>> {
        let mut data = vec![];
        let mut out = vec![];
        for row in self.rgb.chunks_exact(W * 3).step_by(stride) {
            for p in row.chunks_exact(3).step_by(stride) {
                data.extend_from_slice(p)
            }
        }
        let mut e = png::Encoder::new(
            Cursor::new(&mut out),
            W.div_ceil(stride) as u32,
            H.div_ceil(stride) as u32,
        );
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header()
            .map_err(err)?
            .write_image_data(&data)
            .map_err(err)?;
        Ok(out)
    }
    pub fn preview(&self) -> Result<String> {
        Ok(format!(
            "data:image/png;base64,{}",
            BASE64_STANDARD.encode(self.png(2)?)
        ))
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
        if self.region(624, 187, 924, 252) == "副属性详细搜索"
            && self.region(1040, 738, 1240, 806) == "重置"
            && self.region(665, 784, 887, 852) == "确认"
            && self.gold(667, 804)
        {
            if self.number_overlay() {
                return Page::Number;
            }
            return Page::Search;
        }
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
        if self.region(447, 775, 676, 832).contains("选择多个符文")
            && self.region(398, 308, 508, 368) == "全部"
            && self.region(1040, 696, 1155, 760) == "无形"
        {
            return Page::Sets;
        }
        if self.gold(970, 346)
            && self.gold(986, 191)
            && self.region(1000, 218, 1220, 277) == "全部"
            && self.region(1250, 558, 1475, 621) == "效果命中"
        {
            return Page::MainStat;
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
    pub fn matches(&self, g: &Gear) -> bool {
        if g.kind != "符文"
            || self.title != format!("{}符文({})", g.group, g.slot)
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
        if self.title != format!("{}符文({})", g.group, g.slot)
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
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Quote {
    pub rune: Reading,
    pub goal: i64,
    pub cost: u64,
    pub balance: u64,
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
    pub fn quote(&self) -> Option<Quote> {
        // Blue Mana Stone icons must be present at both the cost and balance.
        if !self.mana_icon(531, 650, 641, 722) || !self.mana_icon(1000, 730, 1190, 801) {
            return None;
        }
        if self.page() != Page::Upgrade {
            return None;
        }
        let goal = self.region(510, 477, 640, 543);
        Some(Quote {
            rune: self.reading()?,
            goal: amount(goal.strip_prefix('+')?)? as i64,
            cost: amount(&self.region(611, 658, 810, 717))?,
            balance: amount(&self.region(1091, 737, 1287, 806))?,
        })
    }
    pub fn inventory_count(&self) -> Option<usize> {
        self.counts().map(|(_, total)| total)
    }
    fn counts(&self) -> Option<(usize, usize)> {
        let s = self.region(1298, 421, 1454, 477);
        let (a, b) = s.split_once('/')?;
        let visible = if a == "0" { 0 } else { amount(a)? as usize };
        let total = amount(b)? as usize;
        (visible <= total).then_some((visible, total))
    }
    // Find the repeated bands of six star icons. A partial row is never clicked.
    pub fn cells(&self) -> Vec<(i32, i32)> {
        let mut cells = vec![];
        if self.page() != Page::Grid {
            return cells;
        }
        for col in 0..8 {
            let x = 744 + col * 102;
            let mut start = None;
            for y in 484..997 {
                let mut hits = 0;
                for u in x - 41..x + 41 {
                    let (r, g, b) = self.pixel(u, y);
                    if r > 195 && ((g > 148 && b < 137) || (b > 149 && g < 158)) {
                        hits += 1
                    }
                }
                if hits >= 28 {
                    start.get_or_insert(y);
                } else if let Some(top) = start.take() {
                    if (4..=16).contains(&(y - top)) && top <= 939 {
                        let center = (top + y) / 2 + 31;
                        // A star row must have a dark outline and a gold/brown rune below.
                        if (x - 32..x + 33)
                            .filter(|&u| self.pixel(u, center).0 < 164)
                            .count()
                            >= 15
                        {
                            cells.push((x as i32, center as i32));
                            discard_duplicate(&mut cells);
                        }
                    }
                }
            }
        }
        // The orange edge of an empty cell can look like a line of stars.
        // Short lists never scroll. Validate both the row centre and the
        // item index against the filtered count. Long lists may be between
        // rows while scrolling, so infer their vertical offset by consensus.
        let aligned = |y: i32, anchor: i32| {
            let phase = (2 * (y - anchor)).rem_euclid(205);
            phase.min(205 - phase) <= 12
        };
        if let Some((n, _)) = self.counts().filter(|(n, _)| *n <= 40) {
            cells.retain(|&(x, y)| {
                let row = (2 * (y - 533) + 102).div_euclid(205);
                let column = (x - 744) / 102;
                aligned(y, 533) && row >= 0 && row * 8 + column < n as i32
            });
        } else if let Some((_, anchor)) = cells
            .iter()
            .copied()
            .max_by_key(|&(_, anchor)| cells.iter().filter(|(_, y)| aligned(*y, anchor)).count())
        {
            cells.retain(|&(_, y)| aligned(y, anchor));
        }
        cells.sort_by_key(|&(x, y)| (y / 15, x));
        cells
    }
    pub fn grid_key(&self) -> Vec<u8> {
        (497..982)
            .step_by(12)
            .flat_map(|y| (712..1504).step_by(12).map(move |x| self.pixel(x, y).0))
            .collect()
    }
}
fn discard_duplicate(cells: &mut Vec<(i32, i32)>) {
    let n = cells.len();
    if n >= 2 && cells[n - 2].0 == cells[n - 1].0 && cells[n - 1].1 - cells[n - 2].1 < 82 {
        cells.pop();
    }
}

impl Frame {
    pub fn candidate(&self, (x, y): (i32, i32), zero_only: bool) -> bool {
        let mut brown = 0;
        let mut white = 0;
        for dy in 19..39 {
            for dx in 18..38 {
                let (r, g, b) = self.pixel((x + dx) as usize, (y + dy) as usize);
                if r > g && g > b && r > 90 && r as i32 - b as i32 > 40 {
                    brown += 1;
                }
                let (r, g, b) = self.pixel((x - dx) as usize, (y + dy) as usize);
                if r > 186 && g > 186 && b > 186 {
                    white += 1;
                }
            }
        }
        brown >= 340 && (!zero_only || white < 15)
    }
    fn mana_icon(&self, l: usize, t: usize, r: usize, b: usize) -> bool {
        (t..b)
            .step_by(2)
            .flat_map(|y| (l..r).step_by(2).map(move |x| self.pixel(x, y)))
            .filter(|&(r, g, b)| b > 150 && b.saturating_sub(r) > 80 && g > 55)
            .take(30)
            .count()
            == 30
    }
    pub fn balance(&self) -> Option<u64> {
        if !self.mana_icon(1000, 730, 1190, 801) {
            return None;
        }
        let value = self.region(1091, 737, 1287, 806);
        if value == "0" {
            Some(0)
        } else {
            amount(&value)
        }
    }
    pub fn quality(&self) -> Option<i64> {
        match self.region(1360, 77, 1540, 129).as_str() {
            "传说" => Some(5),
            "英雄" => Some(4),
            "稀有" => Some(3),
            "魔法" => Some(2),
            "普通" => Some(1),
            _ => None,
        }
    }
}
impl Frame {
    pub fn same_destination(&self, fresh: &Frame, x: i32, y: i32) -> bool {
        let mut changed = 0;
        for j in y - 24..y + 24 {
            for i in x - 30..x + 30 {
                let (a, b, c) = self.pixel(i as usize, j as usize);
                let (d, e, f) = fresh.pixel(i as usize, j as usize);
                if a.abs_diff(d).max(b.abs_diff(e)).max(c.abs_diff(f)) > 30 {
                    changed += 1
                }
            }
        }
        changed < 110
            && (y != 770
                || (260..1300).step_by(5).all(|i| {
                    (380..805)
                        .step_by(5)
                        .filter(|&j| self.pixel(i, j).0.abs_diff(fresh.pixel(i, j).0) > 48)
                        .count()
                        < 5
                }))
    }
}

impl Frame {
    pub fn summary(&self) -> String {
        match self.page() {
            Page::Sets => "套装选择".into(),
            Page::MainStat => "主属性选择".into(),
            Page::Number => "副属性数值输入".into(),
            Page::Search => "副属性详细搜索".into(),
            Page::Unknown => "未知界面 · 请检查简体中文 OCR、窗口比例及弹窗遮挡".into(),
            Page::Grid => format!(
                "符文管理 · 可见 {} 格 · 仓库 {}",
                self.cells().len(),
                self.inventory_count()
                    .map(|n| n.to_string())
                    .unwrap_or("未识别".into())
            ),
            Page::Detail | Page::Upgrade => {
                let Some(reading) = self.reading() else {
                    return "详情不完整，无法识别全部属性".into();
                };
                let name = format!(
                    "{} +{} · {} 项属性",
                    reading.title,
                    reading.level,
                    reading.lines.len()
                );
                if self.page() == Page::Detail {
                    return name;
                }
                self.quote()
                    .map(|q| {
                        format!(
                            "{name} → +{} · 费用 {} · 余额 {}",
                            q.goal, q.cost, q.balance
                        )
                    })
                    .unwrap_or(format!("{name} · 报价未识别"))
            }
        }
    }
}

// Isolated from the pages used for input. A result popup can be inspected
// without ever turning its controls into click targets.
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
    /// classify them as interactive buttons for the input controller.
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
