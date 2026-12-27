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
    frame(&[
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
    ])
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
