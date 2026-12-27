//! Optional in-game detailed search. The game remembers filters, so this
//! path is entered only with explicit consent to replace sub-stat filters.
use super::{
    task::Action,
    vision::{Frame, Page},
};
use crate::{gear::Gear, Result};

#[derive(Debug, Default)]
pub struct Search {
    phase: Step,
}
#[derive(Debug, Default)]
enum Step {
    #[default]
    Start,
    Open,
    Reset,
    Top,
    Rows {
        lower: bool,
        mask: u8,
    },
    Applied,
}
impl Frame {
    pub fn advanced(&self) -> bool {
        [1468, 1479, 1491]
            .iter()
            .all(|x| (308..315).any(|y| self.pixel(*x, y).0 > 185))
    }
    fn marked(&self, y: usize) -> bool {
        // A selected row enables both number fields, changing dark brown to cream.
        self.pixel(666, y).0 > 194 && self.pixel(989, y).0 > 194
    }
}
impl Search {
    pub fn step(&mut self, f: &Frame, target: &Gear) -> Result<Option<Action>> {
        use Step::*;
        let page = f.page();
        if matches!(self.phase, Start | Open | Applied) {
            if page != Page::Grid {
                return Err("需要符文管理页面".into());
            }
            if matches!(self.phase, Applied) {
                return Ok(None);
            }
            if !f.advanced() {
                if matches!(self.phase, Open) {
                    return Err("未找到详细搜索入口".into());
                }
                self.phase = Open;
                return Ok(Some(Action::Click(1472, 213)));
            }
            self.phase = Reset;
            return Ok(Some(Action::Click(1479, 310)));
        }
        if page != Page::Search {
            return Err("副属性详细搜索弹窗未匹配".into());
        }
        match self.phase {
            Reset => {
                self.phase = Top;
                Ok(Some(Action::Click(1143, 774)))
            }
            Top => {
                self.phase = Rows {
                    lower: false,
                    mask: 0,
                };
                Ok(Some(Action::Scroll(720)))
            }
            Rows { lower, mask } => {
                let (start, order, anchor) = if lower {
                    (348, [6, 9, 10, 11, 12, 0], "符文分数")
                } else {
                    (324, [8, 1, 2, 3, 4, 5], "攻击速度")
                };
                let bounds = if lower { (663, 716) } else { (300, 350) };
                if !f.region(325, bounds.0, 528, bounds.1).contains(anchor) {
                    return Err("副属性列表未对齐，未应用条件".into());
                }
                let (r, g, b) = f.pixel(310, 775);
                if r.abs_diff(130) > 33 || g.abs_diff(105) > 33 || b.abs_diff(82) > 33 {
                    return Err("请取消「选项除外」".into());
                }
                let mut wanted = 0u8;
                for (i, code) in order.iter().enumerate() {
                    let y = start + 68 * i;
                    if f.marked(y) != (mask & (1 << i) != 0) {
                        return Err("副属性勾选状态不一致".into());
                    }
                    if target.subs.iter().any(|s| s.code == *code) {
                        wanted |= 1 << i
                    }
                }
                if wanted != mask {
                    let i = (wanted ^ mask).trailing_zeros() as usize;
                    self.phase = Rows {
                        lower,
                        mask: mask | 1 << i,
                    };
                    return Ok(Some(Action::Click(310, (start + 68 * i) as i32)));
                }
                if !lower && target.subs.iter().any(|s| !order.contains(&s.code)) {
                    self.phase = Rows {
                        lower: true,
                        mask: 0,
                    };
                    return Ok(Some(Action::Scroll(-720)));
                }
                self.phase = Applied;
                Ok(Some(Action::Click(778, 817)))
            }
            _ => Err("未知搜索步骤".into()),
        }
    }
}
