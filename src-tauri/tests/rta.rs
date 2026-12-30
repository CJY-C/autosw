use autosw::{
    gear::parse,
    rta::{Request, Snapshot, Target},
    score::Role,
    storage::Store,
};
use std::path::Path;
const DATA: &[u8] = include_bytes!("../../examples/rta-demo.json");
const W: &str = "960117";
fn store() -> Store {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(parse(DATA).unwrap()).unwrap();
    db
}
fn snapshot(db: &Store) -> Snapshot {
    db.rta_snapshot(W, db.report(W, None).unwrap().review.revision)
        .unwrap()
}
fn request() -> Request {
    Request {
        members: vec![Target {
            id: "601".into(),
            role: Role::Lead,
            sets: vec!["迅速".into(), "意志".into()],
            ..Default::default()
        }],
        ..Default::default()
    }
}
#[test]
fn current_and_recommendations_have_real_disjoint_slots_and_all_sets() {
    let db = store();
    let data = snapshot(&db);
    let a = data.plan(request()).unwrap();
    let r = &a.previews[0];
    assert_eq!(r.choices.len(), 3);
    assert!(r.checked > 0);
    let before = db.report(W, None).unwrap();
    let old = &before.roster.members[0].arena;
    assert_eq!(r.choices[2].changes, 0);
    assert_eq!(r.choices[2].panel.stats, old.panel.as_ref().unwrap().stats);
    assert!(r.choices[1].panel.stats[3] > 300);
    assert!(r.choices[1].panel.stats[3] >= r.choices[0].panel.stats[3]);
    for c in &r.choices {
        assert_eq!(c.panel.sets, ["迅速", "意志"]);
        assert_eq!(c.borrowed, 0);
        for (i, id) in c.ids.iter().enumerate() {
            let g = &before.items.iter().find(|x| &x.gear.id == id).unwrap().gear;
            assert_eq!(g.slot as usize, i + 1);
            assert!(g.arena_owner.as_deref().is_none_or(|v| v == "601"));
        }
    }
    let b = data.plan(request()).unwrap();
    assert_eq!(
        serde_json::to_value(a).unwrap(),
        serde_json::to_value(b).unwrap()
    );
}
#[test]
fn floors_before_focus_and_minimal_changes_are_real() {
    let data = snapshot(&store());
    let mut q = request();
    let m = &mut q.members[0];
    m.min[3] = 296;
    m.main = [8, 2, 2];
    m.locks[0] = Some("符文-1041".into());
    let p = data.plan(q.clone()).unwrap();
    for c in &p.previews[0].choices {
        assert_eq!(c.ids[0], "符文-1041");
        assert!(c.panel.stats[3] >= 296);
        assert!(c.changes > 0);
    }
    assert_eq!(p.previews[0].choices.len(), 3);
    q.members[0].min[3] = 400;
    let p = data.plan(q).unwrap();
    let best = &p.previews[0].choices[0];
    assert!(best.missing[3] > 0);
    assert_eq!(best.missing[3] + best.panel.stats[3], 400);
}
#[test]
fn borrowed_locks_and_marked_runes_are_not_silent_fallbacks() {
    let db = store();
    let mut q = request();
    q.members[0].sets.clear();
    q.members[0].locks[0] = Some("符文-1011".into());
    let data = snapshot(&db);
    assert!(data.plan(q.clone()).unwrap().previews[0].choices.is_empty());
    q.borrow = true;
    assert!(data.plan(q.clone()).unwrap().previews[0].choices[0].borrowed > 0);
    db.put(&format!("marks:{W}"), r#"["符文-1011"]"#).unwrap();
    let p = snapshot(&db).plan(q).unwrap();
    assert!(p.previews[0].choices.is_empty());
    assert!(p.previews[0].notes[0].contains("1 号"));
}
#[test]
fn projected_main_does_not_change_substats_or_save_in_inventory() {
    let db = store();
    let data = snapshot(&db);
    let mut q = request();
    q.members[0].sets[1] = "集中".into();
    for (i, k) in q.members[0].locks.iter_mut().enumerate() {
        *k = Some(format!("符文-{}", 1081 + i))
    }
    let a = data.plan(q.clone()).unwrap();
    q.finish = true;
    let b = data.plan(q).unwrap();
    let a = &a.previews[0].choices[0];
    let b = &b.previews[0].choices[0];
    assert_eq!(b.ids, a.ids);
    assert_eq!(b.upgrades, 6);
    assert_eq!(a.upgrades, 0);
    assert_eq!(b.panel.stats[3] - a.panel.stats[3], 11);
    assert_eq!(b.panel.stats[4], a.panel.stats[4]);
    assert!(
        db.report(W, None)
            .unwrap()
            .items
            .iter()
            .find(|r| r.gear.id == "符文-1082")
            .unwrap()
            .gear
            .level
            == 12
    );
}
#[test]
fn invalid_target_stale_inventory_and_illegal_wildcard_are_rejected() {
    let db = store();
    assert!(db.rta_snapshot(W, 0).is_err());
    let data = snapshot(&db);
    for sets in [vec!["迅速", "暴走"], vec!["无形"], vec!["未知"]] {
        let mut q = request();
        q.members[0].sets = sets.into_iter().map(String::from).collect();
        assert!(data.plan(q).is_err());
    }
    let mut q = request();
    q.members[0].main[1] = 8;
    assert!(data.plan(q).is_err());
}
