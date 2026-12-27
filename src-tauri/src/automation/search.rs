//! The game remembers filters. Only change the controls explicitly selected
//! for this batch. Every click has a postcondition before the next input.
use super::{
    task::Action,
    vision::{Frame, Page},
};
use crate::{gear::Gear, Result};

const SLOTS: [(i32, i32); 6] = [
    (826, 198),
    (886, 231),
    (886, 294),
    (826, 325),
    (766, 294),
    (766, 231),
];
const SETS: [&str; 24] = [
    "全部", "祝福", "守护", "迅速", "刀刃", "激怒", "集中", "忍耐", "猛攻", "绝望", "吸血", "暴走",
    "应报", "意志", "保护", "反击", "覆灭", "斗志", "决心", "发扬", "命中", "韧性", "封印", "无形",
];
const MAIN: [(i64, &str); 12] = [
    (0, "全部"),
    (8, "攻击速度"),
    (1, "体力+"),
    (2, "体力%"),
    (3, "攻击力+"),
    (4, "攻击力%"),
    (5, "防御力+"),
    (6, "防御力%"),
    (9, "暴击率"),
    (10, "暴击伤害"),
    (11, "效果抵抗"),
    (12, "效果命中"),
];
fn main_choice(code: i64) -> Result<(i32, i32, &'static str)> {
    let i = MAIN
        .iter()
        .position(|(k, _)| *k == code)
        .ok_or("未知主属性")?;
    Ok((
        1112 + 246 * (i as i32 % 2),
        248 + 68 * (i as i32 / 2),
        MAIN[i].1,
    ))
}

#[derive(Debug, Default)]
pub struct Search {
    phase: Step,
    lower: bool,
    mask: u8,
    // Next bound in top-to-bottom, min-before-max order.
    bound: usize,
}
#[derive(Debug, Default, Clone, Copy)]
enum Step {
    #[default]
    Start,
    PickSet,
    CheckSet,
    ClearMain,
    Slots(Option<u8>),
    PickMain,
    CheckMain,
    Open,
    Reset,
    Top,
    Rows,
    Type(u16),
    Accept(u16),
    Verify(u16),
    Applied,
}
impl Frame {
    pub fn advanced(&self) -> bool {
        [1468, 1479, 1491]
            .iter()
            .all(|x| (308..315).any(|y| self.pixel(*x, y).0 > 185))
    }
    fn marked(&self, y: usize) -> bool {
        self.pixel(666, y).0 > 194 && self.pixel(989, y).0 > 194
    }
    fn slots(&self) -> Result<u8> {
        let mut bits = 0;
        for (i, &(x, y)) in SLOTS.iter().enumerate() {
            let r = self.pixel((x - 14) as usize, y as usize).0;
            if r > 170 {
                bits |= 1 << i
            } else if r > 95 {
                return Err("位置按钮状态不明".into());
            }
        }
        Ok(bits)
    }
    pub(super) fn number_overlay(&self) -> bool {
        [155, 420, 875, 1120].iter().all(|&x| {
            let (r, g, b) = self.pixel(x, 974);
            r.min(g).min(b) > 240
                && (1013..1025).any(|y| {
                    let (r, g, b) = self.pixel(x, y);
                    b > 170 && g > 110 && b.saturating_sub(r) > 75
                })
        })
    }
    fn number_dialog(&self) -> bool {
        self.region(1212, 948, 1374, 1027)
            .eq_ignore_ascii_case("ok")
            && self
                .region(1380, 948, 1545, 1027)
                .eq_ignore_ascii_case("cancel")
    }
}
impl Search {
    fn click(&mut self, step: Step, x: i32, y: i32) -> Result<Option<Action>> {
        self.phase = step;
        Ok(Some(Action::Click(x, y)))
    }
    fn open(&mut self, f: &Frame) -> Result<Option<Action>> {
        if !f.advanced() {
            if matches!(self.phase, Step::Open) {
                return Err("未找到详细搜索入口".into());
            }
            self.click(Step::Open, 1472, 213)
        } else {
            self.click(Step::Reset, 1479, 310)
        }
    }
    pub fn step(&mut self, f: &Frame, target: &Gear, exact: bool) -> Result<Option<Action>> {
        use Step::*;
        let expected = match self.phase {
            PickSet => Page::Sets,
            ClearMain | PickMain => Page::MainStat,
            Reset | Top | Rows | Verify(_) => Page::Search,
            Type(_) | Accept(_) => Page::Number,
            _ => Page::Grid,
        };
        if f.page() != expected {
            return Err(format!(
                "搜索步骤 {:?} 需要 {expected:?}，当前为 {:?}",
                self.phase,
                f.page()
            ));
        }
        let group = || f.region(768, 80, 907, 141);
        let main = || f.region(1020, 122, 1437, 181);
        let slot = 1u8
            .checked_shl((target.slot - 1) as u32)
            .filter(|n| *n <= 32)
            .ok_or("位置无效")?;
        match self.phase {
            Start if exact => {
                if group() != target.group {
                    return self.click(PickSet, 922, 112);
                }
                self.prepare_slots(f, main(), slot)
            }
            PickSet => {
                let (r, g, b) = f.pixel(420, 800);
                if r.abs_diff(119) > 30 || g.abs_diff(96) > 30 || b.abs_diff(72) > 30 {
                    return Err("请先关闭「选择多个符文」".into());
                }
                let i = SETS
                    .iter()
                    .position(|s| *s == target.group)
                    .ok_or("未知套装")? as i32;
                let (x, y) = (455 + 128 * (i % 6), 335 + 134 * (i / 6));
                if f.region(x - 53, y - 26, x + 53, y + 27) != target.group {
                    return Err("未核实套装按钮".into());
                }
                self.click(CheckSet, x, y)
            }
            CheckSet => {
                if group() != target.group {
                    return Err("套装未切换".into());
                }
                self.prepare_slots(f, main(), slot)
            }
            ClearMain | PickMain => {
                let clear = matches!(self.phase, ClearMain);
                let (x, y, label) = main_choice(if clear { 0 } else { target.main })?;
                if f.region(x - 105, y - 26, x + 105, y + 27) != label {
                    return Err("未核实主属性按钮".into());
                }
                self.click(if clear { Slots(None) } else { CheckMain }, x, y)
            }
            Slots(previous) => {
                if group() != target.group || main() != "全部" {
                    return Err("主属性未重置或套装变化".into());
                }
                self.select_slot(f, slot, previous)
            }
            Applied if !exact => Ok(None),
            CheckMain | Applied => {
                if group() != target.group
                    || f.slots()? != slot
                    || main() != main_choice(target.main)?.2
                {
                    return Err("套装、位置或主属性不符".into());
                }
                if matches!(self.phase, Applied) {
                    Ok(None)
                } else {
                    self.open(f)
                }
            }
            Start | Open => self.open(f),
            Reset => self.click(Top, 1143, 774),
            Top => {
                self.phase = Rows;
                Ok(Some(Action::Scroll(720)))
            }
            Type(n) | Accept(n) => {
                if !f.number_dialog() {
                    return Err("搜索数值输入框不完整".into());
                }
                let value = f.region(5, 938, 1200, 1010);
                if matches!(self.phase, Type(_)) {
                    if !value.is_empty() {
                        return Err("数值框非空，已取消输入".into());
                    }
                    self.phase = Accept(n);
                    Ok(Some(Action::Digits(n)))
                } else {
                    if value != n.to_string() {
                        return Err("数值输入不一致".into());
                    }
                    self.click(Verify(n), 1295, 988)
                }
            }
            Rows | Verify(_) => self.rows(f, target, exact),
        }
    }
    fn prepare_slots(&mut self, f: &Frame, main: String, slot: u8) -> Result<Option<Action>> {
        if main != "全部" {
            return self.click(Step::ClearMain, 1468, 149);
        }
        self.select_slot(f, slot, None)
    }
    fn select_slot(&mut self, f: &Frame, slot: u8, expected: Option<u8>) -> Result<Option<Action>> {
        let current = f.slots()?;
        if expected.is_some_and(|e| e != current) {
            return Err("位置选择未生效".into());
        }
        if current == slot {
            return self.click(Step::PickMain, 1468, 149);
        }
        // Select the desired slot before clearing the others.
        let i = if current & slot == 0 {
            slot
        } else {
            current & !slot
        }
        .trailing_zeros() as usize;
        let (x, y) = SLOTS[i];
        self.click(Step::Slots(Some(current ^ (1 << i))), x, y)
    }
    fn rows(&mut self, f: &Frame, target: &Gear, exact: bool) -> Result<Option<Action>> {
        let (start, order, anchor, bounds) = if self.lower {
            (348, [6, 9, 10, 11, 12, 0], "符文分数", (663, 716))
        } else {
            (324, [8, 1, 2, 3, 4, 5], "攻击速度", (300, 350))
        };
        if !f.region(325, bounds.0, 528, bounds.1).contains(anchor) {
            return Err("副属性列表未对齐，未应用条件".into());
        }
        let (r, g, b) = f.pixel(310, 775);
        if r.abs_diff(130) > 33 || g.abs_diff(105) > 33 || b.abs_diff(82) > 33 {
            return Err("请取消「选项除外」".into());
        }
        let mut wanted = 0;
        for (i, code) in order.iter().enumerate() {
            if f.marked(start + 68 * i) != (self.mask & (1 << i) != 0) {
                return Err("副属性勾选状态不一致".into());
            }
            if target.subs.iter().any(|s| s.code == *code) {
                wanted |= 1 << i
            }
        }
        if wanted != self.mask {
            let i = (wanted ^ self.mask).trailing_zeros() as usize;
            self.mask |= 1 << i;
            return self.click(Step::Rows, 310, (start + 68 * i) as i32);
        }
        if exact {
            while self.bound < 12 {
                let row = self.bound / 2;
                let code = order[row];
                if let Some(s) = target.subs.iter().find(|s| s.code == code) {
                    let value = s.base as u16;
                    if !(1..=2545).contains(&value) || value as f64 != s.base {
                        return Err("副属性数值不适用".into());
                    }
                    let x = if self.bound % 2 == 0 { 708 } else { 1051 };
                    let y = (start + 68 * row) as i32;
                    let text = f.region(x - 72, y - 25, x + 72, y + 25);
                    let read = text.strip_suffix('%').unwrap_or(&text).parse::<u16>().ok();
                    if let Step::Verify(n) = self.phase {
                        if read != Some(n) || n != value {
                            return Err("搜索上下限未生效".into());
                        }
                        self.phase = Step::Rows;
                    }
                    if read != Some(value) {
                        return self.click(Step::Type(value), x, y);
                    }
                }
                self.bound += 1;
            }
        }
        if !self.lower && target.subs.iter().any(|s| !order.contains(&s.code)) {
            self.lower = true;
            self.mask = 0;
            self.bound = 0;
            self.phase = Step::Rows;
            return Ok(Some(Action::Scroll(-720)));
        }
        self.click(Step::Applied, 778, 817)
    }
}
