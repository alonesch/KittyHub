use kittyhub::v6::{Profile, Protocol};

#[test]
fn changing_active_stage_preserves_dpi_and_recomputes_checksum() {
    let original = profile_bytes();
    let profile = Profile::parse(original).unwrap();
    assert_eq!(profile.active_stage(), 2);
    assert_eq!(profile.dpi(4), Some(3000));
    let report = profile.activate(3).unwrap();
    assert_eq!(&report[..3], &[0x04, 0x38, 0x01]);
    assert_eq!(&report[8..14], &original[10..16]);
    assert_eq!(report[24], 3);
    assert_eq!(report[51], original[53].wrapping_add(1));
    assert_eq!(&report[3..24], &original[5..26]);
    assert_eq!(&report[25..50], &original[27..52]);
}

#[test]
fn refusing_disabled_stage_and_corrupt_profile() {
    let mut original = profile_bytes();
    original[7] &= !4;
    original[53] = Protocol::checksum(&original[5..52]);
    assert!(Profile::parse(original).unwrap().activate(3).is_err());
    original[53] ^= 1;
    assert!(Profile::parse(original).unwrap().activate(2).is_err());
}

#[test]
fn confirmation_requires_other_settings_to_match() {
    let original = profile_bytes();
    let before = Profile::parse(original).unwrap();
    let mut changed = original;
    changed[26] = 3;
    changed[53] = Protocol::checksum(&changed[5..52]);
    assert!(
        before
            .confirm_activation(&Profile::parse(changed).unwrap(), 3)
            .is_ok()
    );
    changed[10] = 0x13;
    changed[53] = Protocol::checksum(&changed[5..52]);
    assert!(
        before
            .confirm_activation(&Profile::parse(changed).unwrap(), 3)
            .is_err()
    );
}

fn profile_bytes() -> [u8; 128] {
    let mut bytes = [0; 128];
    bytes[..16].copy_from_slice(&[
        0x0a, 0x80, 1, 1, 0xfe, 0, 0, 0x3f, 0, 0x20, 0x12, 0x26, 0x38, 0x46, 0xbc, 0xc7,
    ]);
    bytes[26] = 2;
    bytes[53] = Protocol::checksum(&bytes[5..52]);
    bytes
}

#[test]
fn polling_reports_match_captured_packets() {
    use kittyhub::v6::PollingRate;
    for (hz, expected) in [
        (125, [6, 9, 1, 8, 0xf7, 0, 0, 0, 0]),
        (250, [6, 9, 1, 4, 0xfb, 0, 0, 0, 0]),
        (500, [6, 9, 1, 2, 0xfd, 0, 0, 0, 0]),
        (1000, [6, 9, 1, 1, 0xfe, 0, 0, 0, 0]),
    ] {
        let rate = PollingRate::from_hz(hz).unwrap();
        assert_eq!(rate.report(), expected);
    }
    assert!(PollingRate::from_hz(750).is_none());
}

#[test]
fn polling_confirmation_preserves_dpi_and_rejects_wrong_rate() {
    use kittyhub::v6::PollingRate;
    let original = profile_bytes();
    let before = Profile::parse(original).unwrap();
    let rate = PollingRate::from_hz(500).unwrap();
    assert_eq!(before.polling_rate().unwrap().hz(), 1000);
    assert!(before.confirm_polling(&before, rate).is_err());
    let mut changed = original;
    changed[3..5].copy_from_slice(&[2, 0xfd]);
    assert!(
        before
            .confirm_polling(&Profile::parse(changed).unwrap(), rate)
            .is_ok()
    );
    changed[10] = 0x13;
    assert!(
        before
            .confirm_polling(&Profile::parse(changed).unwrap(), rate)
            .is_err()
    );
}

#[test]
fn a_single_dpi_report_can_edit_values_and_select_a_stage() {
    let original = profile_bytes();
    let profile = Profile::parse(original).unwrap();
    let report = profile.dpi_report(Some(3), &[(1, 850), (4, 3200)]).unwrap();
    assert_eq!(report[8], 0x13);
    assert_eq!(report[11], 0x4b);
    assert_eq!(report[24], 3);
    assert_eq!(report[13], original[15]);
    let sum: u16 = report[3..50].iter().map(|&byte| u16::from(byte)).sum();
    assert_eq!(report[50..52], sum.to_be_bytes());
}

#[test]
fn captures_distinguish_12000_from_24000() {
    let raw = profile_bytes();
    let profile = Profile::parse(raw).unwrap();
    for (dpi, code, auxiliary, middle, top) in [
        (50, 1, 0, 0, 0),
        (100, 2, 0, 0, 0),
        (10000, 0xeb, 0, 0, 0),
        (12000, 0x8d, 1, 0, 0),
        (24000, 0x8d, 1, 0x20, 0),
        (25000, 0xc7, 0, 0, 0x20),
    ] {
        let packet = profile.dpi_report(None, &[(6, dpi)]).unwrap();
        assert_eq!(
            (packet[13], packet[21], packet[6], packet[7]),
            (code, auxiliary, middle, top)
        );
        let mut readback = raw;
        readback[5..52].copy_from_slice(&packet[3..50]);
        assert_eq!(Profile::parse(readback).unwrap().dpi(6), Some(dpi));
    }
    assert!(profile.dpi_report(None, &[(6, 12050)]).is_err());
    assert!(profile.dpi_report(None, &[(6, 25100)]).is_err());
}

#[test]
fn indistinguishable_dpi_values_are_reported_as_a_range() {
    let original = profile_bytes();
    let profile = Profile::parse(original).unwrap();
    let packet = profile.dpi_report(None, &[(6, 20200)]).unwrap();
    assert_eq!(profile.dpi_report(None, &[(6, 20300)]).unwrap(), packet);
    let mut readback = original;
    readback[5..52].copy_from_slice(&packet[3..50]);
    assert_eq!(
        Profile::parse(readback).unwrap().dpi_bounds(6),
        Some((20200, 20300))
    );
}

#[test]
fn sensor_changes_share_the_dpi_report_and_preserve_unedited_fields() {
    let original = profile_bytes();
    let profile = Profile::parse(original).unwrap();
    let report = profile
        .config_report(Some(3), &[(1, 850)], Some(true), Some(true))
        .unwrap();
    let unchanged = profile.dpi_report(Some(3), &[(1, 850)]).unwrap();
    assert_eq!(&report[3..5], &[1, 1]);
    assert_eq!(&report[5..50], &unchanged[5..50]);
    assert_eq!(report[51], unchanged[51].wrapping_add(2));

    let mut readback = original;
    readback[5..52].copy_from_slice(&report[3..50]);
    let profile = Profile::parse(readback).unwrap();
    assert!(profile.angle_snap());
    assert!(profile.ripple_control());
}

#[test]
fn v6_timing_report_preserves_other_power_and_light_bits() {
    use kittyhub::v6::TimingChanges;
    let mut raw = profile_bytes();
    raw[54..64].copy_from_slice(&[0x0f, 0, 0x06, 0xa8, 0, 0xff, 0, 2, 3, 0xb2]);
    let profile = Profile::parse(raw).unwrap();
    assert_eq!(profile.timing(), (6, 2, 10));
    let changes = TimingChanges {
        key_ms: Some(20),
        sleep_half_minutes: None,
        deep_sleep_minutes: Some(19),
    };
    let report = profile.timing_report(changes).unwrap();
    assert_eq!(
        report,
        [5, 15, 1, 0, 0x16, 0x38, 0, 0xff, 0, 2, 10, 1, 0x59, 0, 0]
    );
    assert!(
        profile
            .timing_report(TimingChanges {
                key_ms: Some(5),
                ..Default::default()
            })
            .is_err()
    );
}

#[test]
fn battery_decodes_dock_events_from_capture() {
    use kittyhub::v6::Battery;
    for (report, expected) in [
        (
            [3, 0x24, 0x41, 1, 0x5b],
            Battery {
                percentage: 91,
                charging: false,
            },
        ),
        (
            [3, 0x24, 0x41, 3, 0x5b],
            Battery {
                percentage: 91,
                charging: true,
            },
        ),
        (
            [3, 0x24, 0x41, 1, 0x5e],
            Battery {
                percentage: 94,
                charging: false,
            },
        ),
    ] {
        assert_eq!(Battery::from_report(&report), Some(expected));
    }
    assert!(Battery::from_report(&[3, 0x24, 0x50, 0, 4]).is_none());
    assert!(Battery::from_report(&[3, 0x24, 0x41, 1, 101]).is_none());
    assert!(Battery::from_report(&[3, 0x24, 0x41, 3]).is_none());
}
