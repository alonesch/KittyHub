use kittyhub::f75::{Power, power_event};

#[test]
fn recognizes_sleep_and_wake_from_the_dongle() {
    let mut report = [0; 20];
    report[..6].copy_from_slice(&[0x13, 0x0a, 1, 0, 4, 2]);
    report[19] = 0x24;
    assert_eq!(power_event(&report), Some(Power::Sleeping));
    report[6] = 1;
    assert_eq!(power_event(&report), None);
    report[19] = 0x25;
    assert_eq!(power_event(&report), Some(Power::Awake));
    report[5] = 7;
    report[19] = 0x2a;
    assert_eq!(power_event(&report), None);
}

#[test]
fn rgb_uses_separate_planes_for_each_key_and_preserves_legacy_colors() {
    let mut state = kittyhub::f75::defaults();
    state["effect"] = "custom".into();
    state["f9_rgb"] = "123456".into();
    state["f10_red"] = 255.into();
    let reports = kittyhub::f75::build_reports(&state, &["effect"], false).unwrap();
    assert_eq!(
        [reports[15][9], reports[24][9], reports[33][9]],
        [0x12, 0x34, 0x56]
    );
    assert_eq!(reports[15][15], 255);
    state["key_colors"] = serde_json::json!({"0": "112233", "89": "AABBCC"});
    let reports = kittyhub::f75::build_reports(&state, &["key_colors"], false).unwrap();
    assert_eq!(
        [reports[11][5], reports[20][5], reports[29][5]],
        [0x11, 0x22, 0x33]
    );
    assert_eq!(
        [reports[17][10], reports[26][10], reports[35][10]],
        [0xaa, 0xbb, 0xcc]
    );
    assert_eq!(reports[15][9], 0);
    assert!(
        reports
            .iter()
            .all(|report| report[19] == report[..19].iter().copied().fold(0u8, u8::wrapping_add))
    );
    state["key_colors"]["126"] = "FFFFFF".into();
    assert!(kittyhub::f75::build_reports(&state, &["key_colors"], false).is_err());
}
