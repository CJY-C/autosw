use autosw::{
    automation::{task::*, vision::*},
    gear::parse,
    storage::{Report, Store},
};
use std::path::Path;
const DEMO: &[u8] = include_bytes!("../../examples/demo.json");
fn db() -> (Store, String) {
    let db = Store::open(Path::new(":memory:")).unwrap();
    let (id, _) = db.save(parse(DEMO).unwrap()).unwrap();
    (db, id)
}
fn report() -> Report {
    let (db, id) = db();
    db.report(&id, None).unwrap()
}
fn frame(entries: &[(i32, i32, &str)]) -> Frame {
    Frame {
        rgb: vec![0; W * H * 3],
        words: entries
            .iter()
            .map(|&(x, y, s)| Word {
                x,
                y,
                text: s.into(),
            })
            .collect(),
    }
}
fn gold(f: &mut Frame, x: usize, y: usize) {
    let i = 3 * (x + y * W);
    f.rgb[i..i + 3].copy_from_slice(&[240, 191, 90])
}
fn grid() -> Frame {
    let mut f = frame(&[
        (1100, 41, "符文管理"),
        (1020, 100, "主属性"),
        (1020, 207, "副属性"),
        (1372, 450, "6/6"),
    ]);
    gold(&mut f, 1064, 412);
    for y in 500..508 {
        for x in 710..770 {
            gold(&mut f, x, y)
        }
    }
    for y in 554..574 {
        for x in 762..782 {
            gold(&mut f, x, y)
        }
    }
    f
}
fn detail() -> Frame {
    let mut f = frame(&[
        (1200, 45, "+3 迅速符文（6）"),
        (1440, 305, "强化"),
        (1440, 380, "出售"),
        (1440, 99, "稀有"),
        (1150, 107, "攻击力 +17%"),
        (950, 215, "攻击速度+10"),
        (950, 249, "体力+6%"),
    ]);
    gold(&mut f, 1367, 292);
    gold(&mut f, 1505, 370);
    f
}
fn modal(goal: &str, cost: &str) -> Frame {
    let mut f = frame(&[
        (775, 157, "符文强化"),
        (480, 690, "强化费用"),
        (567, 771, "强化"),
        (770, 890, "关闭"),
        (566, 420, "+3迅速符文(6)"),
        (577, 510, goal),
        (691, 688, cost),
        (1200, 770, "127,291,122"),
        (1010, 383, "攻击力+17%"),
        (1050, 432, "攻击速度+10"),
        (1050, 472, "体力+6%"),
    ]);
    for y in [686, 765] {
        for dy in 0..16 {
            for dx in 0..16 {
                let x = if y == 686 { 589 } else { 1077 };
                let i = ((y + dy) * W + x + dx) * 3;
                f.rgb[i..i + 3].copy_from_slice(&[0, 120, 230]);
            }
        }
    }
    f
}
fn ready(dry: bool) -> Task {
    let mut t = Task::new(report(), &["符文-2".into()], 180000, dry).unwrap();
    let grid = grid();
    assert_eq!(t.step(&grid), Ok(Action::Scroll(360)));
    assert_eq!(t.step(&grid), Ok(Action::Click(744, 535)));
    assert_eq!(t.step(&detail()), Ok(Action::Click(1444, 302)));
    assert_eq!(t.step(&modal("+4", "5,000")), Ok(Action::Click(480, 607)));
    t
}
#[test]
fn rehearsal_does_not_pay() {
    let mut t = ready(true);
    let q = modal("+6", "180,000");
    assert_eq!(t.step(&q), Ok(Action::Wait));
    assert_eq!(t.step(&q), Ok(Action::Click(777, 893)));
    assert_eq!(t.step(&detail()), Ok(Action::Click(1512, 40)));
    assert_eq!(t.step(&grid()), Ok(Action::Finish));
    assert_eq!(t.spent, 180000);
}
#[test]
fn exactly_one_payment_and_reassessment() {
    let mut t = ready(false);
    let mut q = modal("+6", "180,000");
    assert_eq!(t.step(&q), Ok(Action::Wait));
    assert!(matches!(t.step(&q), Ok(Action::Pay(_))));
    assert_eq!(t.step(&q), Ok(Action::Wait));
    for (k, v) in [
        (4, "+6迅速符文(6)"),
        (7, "127,111,122"),
        (8, "攻击力+27%"),
        (9, "攻击速度+15"),
    ] {
        q.words[k].text = v.into()
    }
    assert_eq!(t.step(&q), Ok(Action::Wait));
    assert!(matches!(t.step(&q),Ok(Action::Record(g)) if g.level==6&&g.subs[0].base==15.));
    assert!(t.step(&q).is_err());
}
#[test]
fn reject_unstable_or_wrong_quotes() {
    for (goal, cost) in [
        ("+6", "180,001"),
        ("+15", "1"),
        ("+6", "180.000"),
        ("+6", "1,00"),
        ("+6", "0"),
    ] {
        assert!(ready(false).step(&modal(goal, cost)).is_err());
    }
    let mut t = ready(false);
    t.step(&modal("+6", "120")).unwrap();
    assert!(t.step(&modal("+6", "121")).is_err());
    assert!(ready(false).step(&frame(&[])).is_err());
}
#[test]
fn thirty_identities_and_ambiguous_protected_copy() {
    let mut r = report();
    let mut g = r
        .items
        .iter()
        .find(|g| g.gear.id == "符文-2")
        .unwrap()
        .gear
        .clone();
    r.items.clear();
    for i in 1..=30 {
        g.id = format!("符文-{i}");
        g.subs[0].base = (i % 6 + 4) as f64;
        g.subs[1].base = (i / 6 + 5) as f64;
        r.items.push(autosw::storage::Row {
            decision: r.config.evaluate(&g),
            gear: g.clone(),
        });
    }
    for i in 1..=30 {
        let mut f = detail();
        f.words[5].text = format!("攻击速度+{}", i % 6 + 4);
        f.words[6].text = format!("体力+{}%", i / 6 + 5);
        assert_eq!(
            unique(&f.reading().unwrap(), &r).unwrap().id,
            format!("符文-{i}")
        );
    }
    g.id = "符文-31".into();
    g.protected.push("已装备".into());
    r.items.push(autosw::storage::Row {
        decision: r.config.evaluate(&g),
        gear: g,
    });
    let mut f = detail();
    f.words[5].text = "攻击速度+4".into();
    f.words[6].text = "体力+10%".into();
    assert!(unique(&f.reading().unwrap(), &r).is_none());
}
#[test]
fn pending_survives_and_reconciles() {
    let (db, id) = db();
    let a = Attempt {
        id: "符文-2".into(),
        snapshot: db.snapshot(&id).unwrap(),
        time: 0,
        before: 3,
        target: 6,
        cost: 100,
        balance: 200,
        observed: None,
        verdict: String::new(),
        reconciliation: String::new(),
    };
    db.reserve(&id, a.clone()).unwrap();
    assert!(db.reserve(&id, a.clone()).is_err());
    let mut p = parse(DEMO).unwrap();
    let g = p.items.iter_mut().find(|g| g.id == a.id).unwrap();
    g.level = 6;
    g.subs[0].base += 5.;
    db.record(&id, &a.id, g.clone(), "保留".into()).unwrap();
    db.save(p).unwrap();
    assert_eq!(
        db.audit(&id, &db.report(&id, None).unwrap()).unwrap()[0].reconciliation,
        "已核对"
    );
    assert!(db.reserve(&id, a).is_err());
}
#[test]
fn minimum_balance_and_currency_are_mandatory() {
    let mut t = ready(false);
    t.floor = 127_111_123;
    assert!(t.step(&modal("+6", "180,000")).is_err());
    let mut q = modal("+6", "180,000");
    q.rgb.fill(0);
    assert!(ready(false).step(&q).is_err());
}
#[test]
fn search_applies_checked_stats_only_before_scanning() {
    let mut t = Task::new(report(), &["符文-2".into()], 10000, true).unwrap();
    t.advanced = true;
    let mut g = grid();
    assert_eq!(t.step(&g), Ok(Action::Click(1472, 213)));
    for x in [1468, 1479, 1491] {
        gold(&mut g, x, 311)
    }
    assert_eq!(t.step(&g), Ok(Action::Click(1479, 310)));
    let mut filter = frame(&[
        (760, 220, "副属性详细搜索"),
        (1144, 775, "重置"),
        (777, 818, "确认"),
        (389, 326, "攻击速度"),
    ]);
    gold(&mut filter, 667, 804);
    let i = (775 * W + 310) * 3;
    filter.rgb[i..i + 3].copy_from_slice(&[130, 105, 82]);
    assert_eq!(t.step(&filter), Ok(Action::Click(1143, 774)));
    assert_eq!(t.step(&filter), Ok(Action::Scroll(720)));
    for y in [324, 460] {
        assert_eq!(t.step(&filter), Ok(Action::Click(310, y)));
        for x in [666, 989] {
            gold(&mut filter, x, y as usize)
        }
    }
    assert_eq!(t.step(&filter), Ok(Action::Click(778, 817)));
    assert_eq!(t.step(&g), Ok(Action::Scroll(360)));
}

#[test]
fn three_runes_across_scrolls_respect_shared_budget() {
    let mut r = report();
    let original = r
        .items
        .iter()
        .find(|g| g.gear.id == "符文-2")
        .unwrap()
        .gear
        .clone();
    for i in [1, 2] {
        let mut g = original.clone();
        g.id = format!("符文-{}", 6 + i);
        g.subs[0].base -= i as f64;
        r.items.push(autosw::storage::Row {
            decision: r.config.evaluate(&g),
            gear: g,
        });
    }
    let ids = vec!["符文-2".into(), "符文-7".into(), "符文-8".into()];
    let mut t = Task::new(r, &ids, 540000, false).unwrap();
    let mut page = grid();
    page.words[3].text = "8/8".into();
    assert_eq!(t.step(&page), Ok(Action::Scroll(360)));
    for i in 0..3 {
        if i > 0 {
            assert_eq!(t.step(&page), Ok(Action::Scroll(-120)));
            for y in 600..810 {
                for x in 850..1100 {
                    page.rgb[(y * W + x) * 3] = if i == 1 { 140 } else { 0 };
                }
            }
        }
        assert_eq!(t.step(&page), Ok(Action::Click(744, 535)));
        let mut d = detail();
        d.words[5].text = format!("攻击速度+{}", 10 - i);
        assert_eq!(t.step(&d), Ok(Action::Click(1444, 302)));
        let mut q = modal("+4", "5,000");
        q.words[7].text = (127291122 - i * 180000).to_string();
        q.words[9].text = d.words[5].text.clone();
        assert_eq!(t.step(&q), Ok(Action::Click(480, 607)));
        q.words[5].text = "+6".into();
        q.words[6].text = "180,000".into();
        assert_eq!(t.step(&q), Ok(Action::Wait));
        assert!(matches!(t.step(&q), Ok(Action::Pay(_))));
        q.words[4].text = "+6迅速符文(6)".into();
        q.words[7].text = (127291122 - (i + 1) * 180000).to_string();
        q.words[8].text = "攻击力+27%".into();
        q.words[9].text = format!("攻击速度+{}", 15 - i);
        assert_eq!(t.step(&q), Ok(Action::Wait));
        assert!(matches!(t.step(&q), Ok(Action::Record(_))));
        assert_eq!(t.step(&d), Ok(Action::Click(1512, 40)));
    }
    assert_eq!(t.step(&page), Ok(Action::Finish));
    assert_eq!(t.spent, 540000);
    assert_eq!(t.done, ids);
}

#[test]
fn short_filtered_grid_ignores_gold_edges_and_empty_tail() {
    let mut f = grid();
    f.words[3].text = "29/4550".into();
    for row in 0..4 {
        for col in 0..8 {
            let top = 500 + row * 102 + if col > 5 && row == 3 { 36 } else { 0 };
            for y in top..top + 8 {
                for x in 710 + col * 102..770 + col * 102 {
                    gold(&mut f, x, y)
                }
            }
        }
    }
    assert_eq!(f.inventory_count(), Some(4550));
    assert_eq!(f.cells().len(), 29);
}
