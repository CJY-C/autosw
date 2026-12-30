use autosw::{gear::parse, review::millis, storage::Store};
use serde_json::{json, Value};
use std::{path::Path, time::SystemTime};
const DEMO: &[u8] = include_bytes!("../../examples/rta-demo.json");
const ACCOUNT: &str = "960117";
fn fixture() -> Value {
    serde_json::from_slice(DEMO).unwrap()
}
fn db(data: Value) -> Store {
    let s = Store::open(Path::new(":memory:")).unwrap();
    s.save(parse(data.to_string().as_bytes()).unwrap()).unwrap();
    s
}
#[test]
fn separate_realms_and_sum_rune_grind_swift_artifact_and_relic() {
    let s = db(fixture());
    let r = s.report(ACCOUNT, None).unwrap();
    assert_eq!(r.roster.members.len(), 4);
    assert_eq!(r.items.len(), 80);
    assert_eq!(r.roster.info.mana, Some(10_000_000));
    assert!(r.roster.info.runes_known && r.roster.info.artifacts_known);
    let u = &r.roster.members[0];
    assert_eq!(u.unit.id, "601");
    assert_eq!(u.unit.name, "水精灵王");
    assert_eq!(u.unit.skills[1], [200, 4]);
    assert!(u.unit.favorite);
    assert!(!r.roster.members[3].unit.favorite);
    assert_eq!(u.normal.runes[0].as_deref(), Some("符文-1031"));
    assert_eq!(u.arena.runes[0].as_deref(), Some("符文-1001"));
    assert_eq!(u.arena.artifacts.len(), 2);
    let sheet = u.arena.panel.as_ref().unwrap();
    assert_eq!(sheet.sets, ["迅速", "意志"]);
    assert_eq!(sheet.stats[3], 103 + 26 + 42 + 5 * 10);
    assert_eq!(
        sheet.stats[0],
        10500 + 105 * (63 * 2 + 4 * 14 + 8) + 2448 + 1500
    );
    assert_eq!(
        r.roster.members[1].arena.panel.as_ref().unwrap().stats[3],
        102 + 42 + 5 * 10 + 4 * 3
    );
    assert!(r
        .items
        .iter()
        .filter(|r| r.gear.kind == "符文")
        .all(|r| r.decision.rolls.is_some()));
}
#[test]
fn wildcard_requires_one_unambiguous_incomplete_set() {
    let mut f = fixture();
    f["runes"][0]["set_id"] = json!(25);
    let sets = |f: Value| {
        db(f).report(ACCOUNT, None).unwrap().roster.members[0]
            .arena
            .panel
            .as_ref()
            .unwrap()
            .sets
            .clone()
    };
    assert_eq!(sets(f.clone()), ["迅速", "意志"]);
    f["runes"][5]["set_id"] = json!(4);
    assert!(sets(f).is_empty());
}
#[test]
fn duplicate_craft_and_unit_ids_are_not_assigned_twice_and_old_favorites_work() {
    let mut f = fixture();
    f["favorite_unit_list"] = Value::Null;
    f["world_arena_favorite_unit_id_list"] = json!([["604"]]);
    f["unit_list"][0]["unit_id"] = json!(602);
    f["unit_list"][2]["accuracy"] = Value::Null;
    f["rune_craft_item_list"][0]["craft_item_id"] = json!(7001);
    f["rune_craft_item_list"][2]["craft_type_id"] = json!(30905);
    f["world_arena_artifact_equip_list"] = Value::Null;
    let v = db(f).report(ACCOUNT, None).unwrap().roster;
    assert_eq!(v.info.skipped_crafts, 3);
    assert_eq!(v.info.skipped_units, 2);
    assert_eq!(v.members.len(), 2);
    assert!(v.members[0].unit.favorite);
    assert!(v.members[1].arena.panel.is_none());
    assert!(!v.info.artifacts_known);
}
#[test]
fn ancient_and_universal_are_disjoint_and_consumption_deduplicates() {
    let s = db(fixture());
    let r = s.report(ACCOUNT, None).unwrap();
    let c = &r.roster.info.crafts;
    assert_eq!(c.len(), 15);
    assert!(c[8].gem && c[9].universal && c[10].ancient);
    assert_eq!(c[7].range, [4, 6]);
    assert_eq!(c[6].range, [4, 5]);
    assert_eq!(c[10].range, [9, 15]);
    let g = |id: &str| &r.items.iter().find(|x| x.gear.id == id).unwrap().gear;
    assert!(c[7].fits(g("符文-1061")));
    assert!(!c[6].fits(g("符文-1061")));
    assert!(c[6].fits(g("符文-1062")));
    assert!(!c[7].fits(g("符文-1062")));
    let t = millis(SystemTime::now()) + 10;
    let mut rune = fixture()["runes"][0].clone();
    rune["sec_eff"][0][3] = json!(5);
    let event = json!({"wizard_id":ACCOUNT,"timestamp":t,"action":"amplify_rune","rune":rune,"craft_id":"7000"});
    assert!(s.import_event(&event, t).unwrap().1);
    assert!(!s.import_event(&event, t + 1).unwrap().1);
    let r = s.report(ACCOUNT, None).unwrap();
    assert_eq!(r.roster.info.used, 1);
    assert_eq!(r.roster.info.crafts[0].amount, 1);
    assert_eq!(
        r.roster.members[0].arena.panel.as_ref().unwrap().stats[3],
        226
    );
}
#[test]
fn old_snapshot_and_incomplete_rta_are_distinguishable_from_empty() {
    let mut old = serde_json::to_value(parse(DEMO).unwrap()).unwrap();
    old.as_object_mut().unwrap().remove("roster");
    let p: autosw::gear::Profile = serde_json::from_value(old).unwrap();
    assert!(p.roster.units.is_empty() && !p.roster.crafts_known);
    let mut f = fixture();
    f["world_arena_rune_equip_list"][0]["occupied_id"] = Value::Null;
    let v = db(f).report(ACCOUNT, None).unwrap().roster;
    assert!(!v.info.runes_known);
    assert_eq!(v.members[0].arena.runes[0], None);
}

#[test]
fn identical_grinds_pair_across_plugins_but_cost_one_each_for_repeated_attempts() {
    for live_first in [true, false] {
        let s = db(fixture());
        let t = millis(SystemTime::now()) + 10;
        let mut rune = fixture()["runes"][0].clone();
        rune["sec_eff"][0][3] = json!(5);
        let mut inputs = Vec::new();
        for attempt in 0..2 {
            for live in [live_first, !live_first] {
                let modified = t + attempt * 300 + inputs.len() as u64;
                let mut e = json!({"wizard_id":ACCOUNT,"timestamp":modified,"action":"amplify_rune","rune":rune,"craft_id":"7000"});
                if live {
                    e["type"] = json!("raw");
                    e["timestamp"] = json!(modified + 137);
                    e["craft_id"] = json!(7000);
                    e["rune"]["sec_eff"][0]
                        .as_array_mut()
                        .unwrap()
                        .push(json!(0));
                }
                s.import_event(&e, modified).unwrap();
                inputs.push((e, modified));
                let r = s.report(ACCOUNT, None).unwrap().roster.info;
                assert_eq!(u64::from(r.used), attempt + 1);
                assert!(!r.crafts_uncertain);
            }
        }
        for (event, time) in inputs {
            assert!(!s.import_event(&event, time).unwrap().1);
        }
        let r = s.report(ACCOUNT, None).unwrap().roster.info;
        assert_eq!(r.used, 2);
        assert!(!r.crafts_uncertain);
        assert!(!r.crafts.iter().any(|c| c.id == "7000"));
    }
}
#[test]
fn missing_quantity_suspends_inventory_until_next_profile() {
    let s = db(fixture());
    let t = millis(SystemTime::now()) + 1;
    let sale = json!({"wizard_id":ACCOUNT,"action":"sell_craft","craft_id_list":[7000]});
    assert!(s.import_event(&sale, t).unwrap().1);
    let r = s.report(ACCOUNT, None).unwrap().roster.info;
    assert!(r.crafts_uncertain);
    assert_eq!(r.used, 0);
    assert_eq!(r.crafts[0].amount, 2);
}

#[test]
fn replaying_a_long_live_directory_never_recharges_old_stones() {
    let mut f = fixture();
    f["rune_craft_item_list"][0]["amount"] = json!(50);
    let s = db(f.clone());
    let t = millis(SystemTime::now()) + 1;
    let event =
        json!({"wizard_id":ACCOUNT,"action":"amplify_rune","rune":f["runes"][0],"craft_id":7000});
    for pass in 0..2 {
        for i in 0..40 {
            assert_eq!(s.import_event(&event, t + i * 400).unwrap().1, pass == 0);
        }
    }
    let r = s.report(ACCOUNT, None).unwrap().roster.info;
    assert_eq!(r.used, 40);
    assert_eq!(r.crafts[0].amount, 10);
    assert!(!r.crafts_uncertain);
}
