use autosw::screen::vision::*;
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

#[test]
fn reads_a_single_rune_only_with_consistent_fields() {
    let mut f = detail();
    let r = f.review_detail().unwrap();
    assert_eq!(r.title, "迅速符文(6)");
    assert_eq!(r.main, (4, 17));
    assert_eq!(r.lines, [(2, 6), (8, 10)]);
    f.words[5].text = "体力+8%".into();
    assert!(f.review_detail().is_none());
}
#[test]
fn skips_wrong_window_shapes() {
    assert!(Frame::normalized(&[], 1554, 1036, 4, true).is_err());
    assert!(Frame::normalized(&vec![0; 1280 * 720 * 3], 1280, 720, 3, false).is_err());
}
