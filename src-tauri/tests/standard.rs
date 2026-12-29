use autosw::{
    gear::{Gear, Profile, Stat},
    score::{Config, Cutoff, Rule},
    storage::Store,
};
use std::path::Path;

fn rune(level: i64, lines: &[(i64, i64)]) -> Gear {
    Gear {
        id: "符文-1".into(),
        kind: "符文".into(),
        group: "暴走".into(),
        slot: 6,
        stars: 6,
        quality: 5,
        level,
        ancient: false,
        main: 4,
        value: if level == 15 {
            63.
        } else {
            (11 + 3 * level) as f64
        },
        innate: None,
        subs: lines
            .iter()
            .map(|&(code, n)| Stat {
                code,
                base: n as f64,
                grind: 0.,
                converted: false,
            })
            .collect(),
        protected: vec![],
        warnings: vec![],
    }
}
fn profile(gear: Gear) -> Profile {
    Profile {
        account: "101".into(),
        name: "测试".into(),
        items: vec![gear],
    }
}

#[test]
fn normal_runes_have_no_intermediate_keep_and_no_new_potential_after_twelve() {
    for high in [false, true] {
        let mut cfg = Config::default();
        cfg.high_standard.enabled = high;
        for level in 0..=15 {
            let speed = 6 + 6 * (level.min(12) / 3);
            let g = rune(level, &[(8, speed), (2, 5), (9, 4), (6, 5)]);
            let d = cfg.evaluate(&g);
            assert_eq!(
                d.action,
                if level == 15 { "保留" } else { "强化" },
                "+{level} {:?}",
                d.reasons
            );
            assert_eq!(d.target, (level < 15).then_some(3 * (level / 3 + 1)));
            assert_eq!(d.potential.is_some(), level < 12);
            let r = d.rolls.unwrap();
            assert_eq!(r.hits, level.min(12) as u8 / 3);
            assert_eq!(r.hits + r.remaining, 4);
        }
    }
}

#[test]
fn speed_gate_counts_remaining_hits_not_new_lines_grinds_or_innates() {
    let mut cfg = Config::default();
    let g = rune(3, &[(8, 10), (2, 5), (9, 4), (6, 5)]);
    assert_eq!(cfg.evaluate(&g).action, "强化");
    let mut rare = g.clone();
    rare.subs.truncate(2);
    rare.quality = 3;
    rare.subs[0].grind = 5.;
    assert_eq!(cfg.evaluate(&rare).action, "出售");
    cfg.high_standard.speed = [5, 10, 15, 16, 16];
    assert_eq!(cfg.evaluate(&rare).action, "强化");
    rare.subs[0].base = 9.;
    assert_eq!(cfg.evaluate(&rare).action, "出售");
    let mut no_speed = rune(0, &[(1, 200), (2, 5), (11, 4), (6, 5)]);
    no_speed.innate = Some((8, 6.));
    assert_eq!(cfg.evaluate(&no_speed).action, "出售");
    cfg.metrics.get_mut(&8).unwrap().weight = 0.;
    assert_eq!(cfg.evaluate(&g).action, "出售");
}

#[test]
fn quality_and_streak_have_to_match_the_same_effective_line() {
    let mut cfg = Config::default();
    let hp = |v| rune(9, &[(2, v), (9, 6), (6, 8), (11, 4)]);
    // Both have three HP hits. A high initial DEF line cannot rescue poor HP rolls.
    assert_eq!(cfg.evaluate(&hp(28)).action, "出售");
    assert_eq!(cfg.evaluate(&hp(29)).action, "强化");
    // The same 29% with a fourth hit is only 29 / 40. It must not
    // inherit the 29 / 32 ratio of the triple.
    let below = rune(12, &[(2, 29), (11, 4), (6, 5), (1, 200)]);
    assert_eq!(cfg.evaluate(&below).action, "出售");
    cfg.high_standard.quality_pct = 100;
    assert_eq!(cfg.evaluate(&hp(29)).action, "出售");
    assert_eq!(cfg.evaluate(&hp(32)).action, "强化");
    let res = rune(12, &[(11, 40), (9, 4), (6, 5), (1, 200)]);
    assert_eq!(cfg.evaluate(&res).action, "出售");
    cfg.high_standard.effective.push(11);
    assert_eq!(cfg.evaluate(&res).action, "强化");
    cfg.high_standard.chain = 4;
    assert_eq!(cfg.evaluate(&res).action, "强化");
}

#[test]
fn unknown_triplet_order_is_not_a_sale_or_a_confirmed_streak() {
    let cfg = Config::default();
    let piece = |l, hp, cr| rune(l, &[(2, hp), (9, cr), (11, 4), (1, 200)]);
    let final_rune = piece(12, 32, 10);
    assert_eq!(cfg.evaluate(&final_rune).action, "复核");
    for (levels, action) in [
        ([(16, 4), (24, 4), (32, 4)], "强化"),
        ([(16, 4), (16, 10), (24, 10)], "出售"),
    ] {
        let db = Store::open(Path::new(":memory:")).unwrap();
        db.save(profile(piece(0, 8, 4))).unwrap();
        for (i, (hp, cr)) in levels.into_iter().enumerate() {
            db.save(profile(piece((i as i64 + 1) * 3, hp, cr))).unwrap();
        }
        db.save(profile(final_rune.clone())).unwrap();
        assert_eq!(
            db.report("101", None).unwrap().items[0].decision.action,
            action
        );
        db.save(profile(piece(15, 32, 10))).unwrap();
        let r = db.report("101", None).unwrap();
        assert_eq!(
            r.items[0].decision.action,
            if action == "强化" {
                "保留"
            } else {
                "出售"
            }
        );
    }
}

#[test]
fn no_speed_balanced_rolls_can_qualify_without_a_streak() {
    let mut cfg = Config::default();
    let mut g = rune(12, &[(2, 14), (6, 14), (9, 11), (10, 12)]);
    let d = cfg.evaluate(&g);
    assert_eq!(d.action, "强化");
    assert!(d.reasons[0].contains("多属性"));
    assert_eq!(d.rolls.unwrap().chain, [1, 1]);
    let pct = d.effective_pct.unwrap();
    assert!((88.0..89.).contains(&pct));
    cfg.high_standard.efficiency_pct = 89;
    g.subs[0].grind = 10.;
    assert_eq!(cfg.evaluate(&g).action, "出售");
    assert_eq!(cfg.evaluate(&g).effective_pct, Some(pct));
    cfg.high_standard.enabled = false;
    assert_eq!(cfg.evaluate(&g).action, "强化");
}

#[test]
fn final_cutoff_is_shared_and_custom_keep_is_an_upgrade_until_fifteen() {
    let mut cfg = Config::default();
    cfg.cutoffs.push(Cutoff {
        stat: 8,
        raw: true,
        minima: [0., 0., 0., 25.],
        ..Default::default()
    });
    for level in 12..=15 {
        let mut g = rune(level, &[(8, 24), (2, 10), (9, 4), (6, 5)]);
        assert_eq!(cfg.evaluate(&g).action, "出售");
        let mut custom = cfg.clone();
        custom.rules.push(Rule {
            main: 4,
            action: "保留".into(),
            ..Default::default()
        });
        assert_eq!(
            custom.evaluate(&g).action,
            if level == 15 { "保留" } else { "强化" }
        );
        g.protected.push("已锁定".into());
        assert_eq!(custom.evaluate(&g).action, "保护");
    }
}

#[test]
fn migration_preview_and_opt_out_keep_account_settings() {
    let db = Store::open(Path::new(":memory:")).unwrap();
    db.save(profile(rune(12, &[(8, 16), (2, 13), (9, 10), (6, 6)])))
        .unwrap();
    let mut legacy = Config::default();
    legacy.tier = 4;
    legacy.metrics.get_mut(&8).unwrap().weight = 2.;
    legacy.rules.push(Rule {
        slot: 1,
        action: "保留".into(),
        ..Default::default()
    });
    legacy.cutoffs.push(Cutoff {
        stat: 8,
        minima: [0., 0., 0., 10.],
        ..Default::default()
    });
    let mut value = serde_json::to_value(legacy).unwrap();
    value.as_object_mut().unwrap().remove("high_standard");
    db.put("config:101", &value.to_string()).unwrap();
    let r = db.report("101", None).unwrap();
    assert!(r.config.high_standard.enabled);
    assert_eq!(r.config.tier, 4);
    assert_eq!(r.config.metrics[&8].weight, 2.);
    assert_eq!(r.config.rules.len(), 1);
    assert_eq!(r.config.cutoffs.len(), 1);
    assert_eq!(r.items[0].decision.action, "出售");
    let mut edit = r.config;
    edit.high_standard.efficiency_pct = 80;
    let preview = db.preview_rules("101", edit.clone()).unwrap();
    assert_eq!(preview.revision, r.review.revision);
    assert_eq!((preview.high.finish, preview.basic.finish), (1, 1));
    assert_eq!(db.get("config:101").unwrap().unwrap(), value.to_string());
    db.put("marks:101", r#"["符文-1"]"#).unwrap();
    let marked = db.preview_rules("101", edit.clone()).unwrap();
    assert_eq!((marked.high.excluded, marked.basic.excluded), (1, 1));
    db.put("marks:101", "[]").unwrap();
    edit.high_standard.enabled = false;
    db.report("101", Some(edit)).unwrap();
    let r = db.report("101", None).unwrap();
    assert!(!r.config.high_standard.enabled);
    assert_eq!(r.items[0].decision.action, "强化");
    let mut invalid = r.config;
    invalid.high_standard.enabled = true;
    invalid.high_standard.speed[1] = 1;
    assert!(db.report("101", Some(invalid.clone())).is_err());
    invalid.high_standard.speed[1] = 10;
    invalid.high_standard.effective.clear();
    assert!(db.preview_rules("101", invalid).is_err());
    assert!(!db.report("101", None).unwrap().config.high_standard.enabled);
}
