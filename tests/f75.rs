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

#[test]
fn all_lighting_modes_use_the_shared_brightness_setting() {
    use kittyhub::f75::{build_reports, defaults, field_value};

    let mut state = defaults();
    assert_eq!(state["brightness"], 3);
    for (effect, index, offset) in [
        ("fixed", 5, 7),
        ("custom", 5, 7),
        ("respire", 5, 9),
        ("rainbow", 5, 11),
        ("flash_away", 5, 13),
        ("raindrops", 5, 15),
        ("ripples_shining", 6, 5),
        ("stars_twinkle", 6, 7),
        ("retro_snake", 6, 11),
        ("neon", 6, 13),
        ("reaction", 6, 15),
        ("sine_wave", 6, 17),
        ("rotating_windmill", 7, 7),
        ("colorful_waterfall", 7, 9),
        ("blossoming", 7, 11),
    ] {
        state["effect"] = effect.into();
        for level in 0..=9u8 {
            state["brightness"] = field_value("brightness", &level.to_string()).unwrap();
            let reports = build_reports(&state, &["brightness"], false).unwrap();
            let report = reports[index];
            assert_eq!(&report[..5], &[0x13, 0x04, 0x0a, (index - 1) as u8, 0x0e]);
            assert_eq!(report[offset], level);
            assert_eq!(
                report[19],
                report[..19].iter().copied().fold(0, u8::wrapping_add)
            );
        }
    }
    state["effect"] = "off".into();
    let off = build_reports(&state, &["effect"], false).unwrap();
    state["brightness"] = 0.into();
    assert_eq!(build_reports(&state, &["effect"], false).unwrap(), off);
    assert!(field_value("brightness", "10").is_err());
    assert!(field_value("brightness", "-1").is_err());
}

#[test]
fn whole_minute_sleep_options_match_the_captured_reports() {
    use kittyhub::f75::{build_reports, defaults, field_value};

    let mut state = defaults();
    for (minutes, encoded) in [
        (0, 0),
        (1, 2),
        (2, 4),
        (3, 6),
        (4, 8),
        (5, 10),
        (10, 20),
        (15, 30),
        (20, 40),
    ] {
        state["sleep"] = field_value("sleep", &minutes.to_string()).unwrap();
        let reports = build_reports(&state, &["sleep"], false).unwrap();
        assert_eq!(&reports[2][..5], &[0x13, 0x04, 0x0a, 0x01, 0x0e]);
        assert_eq!(reports[2][15], encoded);
    }
    assert!(field_value("sleep", "1.5").is_err());
    assert!(field_value("sleep", "21").is_err());
}

#[test]
fn debounce_stages_match_the_captured_reports() {
    use kittyhub::f75::{build_reports, defaults, field_value};

    let mut state = defaults();
    for (stage, encoded) in [(1, 0), (2, 1), (3, 2), (4, 3), (5, 4)] {
        state["debounce"] = field_value("debounce", &stage.to_string()).unwrap();
        let reports = build_reports(&state, &["debounce"], false).unwrap();
        assert_eq!(&reports[1][..5], &[0x13, 0x04, 0x0a, 0x00, 0x0e]);
        assert_eq!(reports[1][8], encoded);
    }
    assert!(field_value("debounce", "0").is_err());
    assert!(field_value("debounce", "6").is_err());
}

#[test]
fn tap_uses_off_or_the_full_sensitivity_range() {
    use kittyhub::f75::{build_reports, defaults, field_value};

    let mut state = defaults();
    for level in std::iter::once(0).chain(10..=127u8) {
        state["tap"] = field_value("tap", &level.to_string()).unwrap();
        let reports = build_reports(&state, &["tap"], false).unwrap();
        assert_eq!(&reports[2][..5], &[0x13, 0x04, 0x0a, 0x01, 0x0e]);
        assert_eq!(reports[2][13], level);
    }
    for invalid in ["-1", "1", "9", "128"] {
        assert!(field_value("tap", invalid).is_err());
    }
}

#[test]
fn captured_effects_select_the_expected_mode() {
    use kittyhub::f75::{build_reports, defaults, field_value};

    let mut state = defaults();
    for (effect, code) in [
        ("fixed", 0x01),
        ("respire", 0x02),
        ("rainbow", 0x03),
        ("flash_away", 0x04),
        ("raindrops", 0x05),
        ("ripples_shining", 0x07),
        ("stars_twinkle", 0x08),
        ("retro_snake", 0x0a),
        ("neon", 0x0b),
        ("reaction", 0x0c),
        ("sine_wave", 0x0d),
        ("rotating_windmill", 0x0f),
        ("colorful_waterfall", 0x10),
        ("blossoming", 0x11),
        ("custom", 0x15),
        ("off", 0x00),
    ] {
        state["effect"] = field_value("effect", effect).unwrap();
        let reports = build_reports(&state, &["effect"], false).unwrap();
        assert_eq!(reports[1][14..16], [u8::from(effect == "custom"), code]);
        if !matches!(effect, "fixed" | "neon" | "custom") {
            let expected_len = if kittyhub::f75::supports_colourful(effect) {
                48
            } else {
                11
            };
            assert_eq!(reports.len(), expected_len);
            assert_eq!(reports[5][7], 9);
            assert_eq!(reports[6][13], 9);
        }
    }
}

#[test]
fn colourful_toggles_only_the_captured_mode_bits() {
    use kittyhub::f75::{build_reports, defaults, field_value};

    let mut state = defaults();
    assert_eq!(state["colourful"], 0);
    for (effect, report, byte) in [
        ("fixed", 5, 8),
        ("respire", 5, 10),
        ("flash_away", 5, 14),
        ("raindrops", 5, 16),
        ("ripples_shining", 6, 6),
        ("stars_twinkle", 6, 8),
        ("retro_snake", 6, 12),
        ("neon", 6, 14),
        ("reaction", 6, 16),
        ("sine_wave", 6, 18),
    ] {
        state["effect"] = effect.into();
        state["colourful"] = field_value("colourful", "0").unwrap();
        let single = build_reports(&state, &["colourful"], false).unwrap();
        state["colourful"] = field_value("colourful", "1").unwrap();
        let multi = build_reports(&state, &["colourful"], false).unwrap();
        assert_eq!(single[report][byte], 0x40);
        assert_eq!(multi[report][byte], 0x47);
        let mut expected = single;
        expected[report][byte] = 0x47;
        expected[report][19] = expected[report][19].wrapping_add(7);
        assert_eq!(multi, expected);
    }
}

#[test]
fn compatible_effects_send_the_shared_monocolor_palette() {
    use kittyhub::f75::{build_reports, defaults, field_value};

    let mut state = defaults();
    state["color"] = field_value("color", "12AB56").unwrap();
    for effect in [
        "fixed",
        "respire",
        "flash_away",
        "raindrops",
        "ripples_shining",
        "stars_twinkle",
        "retro_snake",
        "neon",
        "reaction",
        "sine_wave",
    ] {
        state["effect"] = effect.into();
        let reports = build_reports(&state, &["color"], false).unwrap();
        assert_eq!(&reports[12][..5], &[0x13, 0x09, 0x25, 0x01, 0x0e]);
        assert_eq!(&reports[12][12..15], &[0x12, 0xab, 0x56]);
        assert_eq!(
            reports[12][19],
            reports[12][..19].iter().copied().fold(0, u8::wrapping_add)
        );
    }

    for effect in ["rainbow", "custom", "off"] {
        state["effect"] = effect.into();
        assert!(build_reports(&state, &["color"], false).is_err());
    }
}

#[test]
fn neon_speed_matches_all_five_captured_steps() {
    use kittyhub::f75::{build_reports, defaults, field_value};

    let mut state = defaults();
    state["effect"] = "neon".into();
    state["colourful"] = 1.into();
    for (level, expected) in [(0, 0x07), (1, 0x17), (2, 0x27), (3, 0x37), (4, 0x47)] {
        state["neon_speed"] = field_value("neon_speed", &level.to_string()).unwrap();
        let reports = build_reports(&state, &["neon_speed"], false).unwrap();
        assert_eq!(&reports[6][..5], &[0x13, 0x04, 0x0a, 0x05, 0x0e]);
        assert_eq!(reports[6][14], expected);
    }
    assert!(field_value("neon_speed", "-1").is_err());
    assert!(field_value("neon_speed", "5").is_err());
}

#[test]
fn speed_extremes_match_the_captured_effect_fields() {
    use kittyhub::f75::{build_reports, defaults, supports_speed};

    let mut state = defaults();
    state["colourful"] = 1.into();
    for (effect, report, byte) in [
        ("respire", 5, 10),
        ("rainbow", 5, 12),
        ("flash_away", 5, 14),
        ("raindrops", 5, 16),
        ("ripples_shining", 6, 6),
        ("stars_twinkle", 6, 8),
        ("retro_snake", 6, 12),
        ("reaction", 6, 16),
        ("sine_wave", 6, 18),
        ("rotating_windmill", 7, 8),
        ("colorful_waterfall", 7, 10),
    ] {
        assert!(supports_speed(effect));
        state["effect"] = effect.into();
        state["neon_speed"] = 0.into();
        let mut expected = build_reports(&state, &["neon_speed"], false).unwrap();
        assert_eq!(expected[report][byte], 0x07);
        state["neon_speed"] = 4.into();
        let fast = build_reports(&state, &["neon_speed"], false).unwrap();
        expected[report][byte] = 0x47;
        expected[report][19] = expected[report][19].wrapping_add(0x40);
        assert_eq!(fast, expected);
    }
    for effect in ["fixed", "custom", "off", "blossoming"] {
        assert!(!supports_speed(effect));
    }
}

#[test]
fn factory_reset_replays_the_captured_device_defaults() {
    let (state, reports) = kittyhub::f75::factory_reset().unwrap();
    assert_eq!(reports.len(), 196);
    for (layer, start) in [0, 37, 74, 111].into_iter().enumerate() {
        assert_eq!(&reports[start][..4], &[0x13, 0x01, 0x25, 0]);
        assert_eq!(reports[start][4] >> 4, layer as u8);
    }
    // FNV-1a over the outgoing payloads of aula-f75-factory-reset.pcap.
    let checksum = reports
        .iter()
        .flatten()
        .fold(0xcbf29ce484222325u64, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        });
    assert_eq!(checksum, 0xc2cced3d19ba76d5);
    assert_eq!(state["effect"], "neon");
    assert_eq!(state["brightness"], 9);
    assert_eq!(state["colourful"], 1);
}

#[test]
fn remaps_across_keymap_blocks_preserve_neighbors_and_restore_one_key() {
    use kittyhub::f75::{LAYERS, build_reports, defaults};
    use serde_json::json;

    let mut state = defaults();
    let original = build_reports(&state, &["f9"], false).unwrap();
    state["remaps"] = json!({"f9": {"9": "key:34", "89": "key:77", "19": "PLAY", "53": "key:42"}});
    let reports = build_reports(&state, &["f9"], false).unwrap();
    assert_eq!(&reports[2][13..17], &[0, 0, 0, 5]);
    assert_eq!(reports[25][14], 0x50);
    assert_eq!(&reports[15][7..11], &[0, 0, 0, 0x3f]);
    assert_eq!(&reports[5][11..15], &[2, 0, 0, 0xcd]);
    state["remaps"]["f9"].as_object_mut().unwrap().remove("9");
    let restored = build_reports(&state, &["f9"], false).unwrap();
    assert_eq!(restored[2], original[2]);
    assert_eq!(restored[25], reports[25]);
    for (index, layer) in LAYERS.iter().enumerate().skip(1) {
        state["remaps"][layer] = json!({"9": "key:34"});
        let reports = build_reports(&state, &[*layer], false).unwrap();
        assert_eq!(reports.len(), 37);
        assert_eq!(reports[0][4] >> 4, index as u8);
        assert_eq!(&reports[2][13..17], &[0, 0, 0, 5]);
    }
}

#[test]
fn remap_catalog_reproduces_all_four_captured_maps() {
    use kittyhub::f75::{REMAP_GROUPS, build_reports, defaults};
    use serde_json::{Map, Value, json};

    let mut state = defaults();
    for (group, slots, hash) in [
        (1, &[8, 14, 20, 26, 32][..], 0x2f8c67c62d01c835),
        (
            2,
            &[8, 14, 20, 26, 32, 38, 44, 9, 15, 21, 27, 33, 39, 45][..],
            0xb617dbf437181b3f,
        ),
        (
            3,
            &[8, 14, 20, 26, 32, 38, 44, 9, 15, 21, 27, 33, 39][..],
            0x236ee4457eaec0ff,
        ),
    ] {
        let actions = REMAP_GROUPS[group].1;
        assert_eq!(slots.len(), actions.len());
        let keys = slots
            .iter()
            .zip(actions)
            .map(|(slot, (id, _, _))| (slot.to_string(), Value::from(*id)))
            .collect::<Map<_, _>>();
        state["remaps"] = json!({"f9": keys});
        assert_eq!(remap_report_hash(&state), hash);
    }

    state["remaps"] = json!({"f9": {
        "8": "combo:2:34",
        "14": "combo:4:30",
        "20": "combo:3:9",
        "26": "combo:3:34",
    }});
    assert_eq!(remap_report_hash(&state), 0xb0903f4ec2117945);
    state["remaps"] = json!({"f9": {"34": "combo:8:57"}});
    let reports = build_reports(&state, &["f9"], false).unwrap();
    assert_eq!(&reports[9][15..19], &[0, 8, 0, 0x0f]);
    for invalid in ["combo:0:34", "combo:16:34", "combo:3:53"] {
        state["remaps"]["f9"]["8"] = invalid.into();
        assert!(build_reports(&state, &["f9"], false).is_err());
    }
}

fn remap_report_hash(state: &serde_json::Value) -> u64 {
    kittyhub::f75::build_reports(state, &["f9"], false)
        .unwrap()
        .iter()
        .flatten()
        .fold(0xcbf29ce484222325, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(0x100000001b3)
        })
}

#[test]
fn accepts_only_valid_f75_battery_reports_as_evidence_of_response() {
    use kittyhub::f75::battery_event;

    let report = [
        0x13, 0x0a, 1, 0, 4, 5, 100, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x8c,
    ];
    assert_eq!(battery_event(&report), Some(100));
    assert_eq!(battery_event(&report[..19]), None);
    let mut corrupt = report;
    corrupt[19] ^= 1;
    assert_eq!(battery_event(&corrupt), None);
    let ack = [
        0x13, 5, 1, 0, 0x0a, 3, 0, 0, 0, 0, 0xcd, 1, 0, 0, 0, 0, 0, 0, 0, 0xf4,
    ];
    assert_eq!(battery_event(&ack), None);
}
