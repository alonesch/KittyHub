use kittyhub::g304::validate_dpi;

#[test]
fn rejects_dpi_outside_the_g304_sensor_steps() {
    for dpi in [200, 1650, 12000] {
        assert_eq!(validate_dpi(dpi), Ok(dpi));
    }
    for dpi in [0, 199, 1625, 12001] {
        assert!(validate_dpi(dpi).is_err());
    }
}

#[test]
fn changes_only_polling_and_crc_in_an_intact_slot() {
    use kittyhub::g304::with_profile_polling;

    let mut original = [0; 255];
    original[0] = 1;
    original[253..].copy_from_slice(&[0x93, 0xbf]);

    let updated = with_profile_polling(original, 4).unwrap();
    assert_eq!(updated[0], 4);
    assert_eq!(updated[1..253], original[1..253]);
    assert_eq!(updated[253..], [0xdd, 0x04]);
    assert_eq!(with_profile_polling(updated, 4).unwrap(), updated);
    assert!(with_profile_polling(original, 3).is_err());

    original[32] ^= 1;
    assert!(with_profile_polling(original, 4).is_err());
}

#[test]
fn changes_only_the_selected_dpi_stage_and_checksum() {
    use kittyhub::g304::with_profile_stage;

    let mut original = [0; 255];
    original[..13].copy_from_slice(&[8, 0, 0, 0x90, 1, 0x20, 3, 0x40, 6, 0xe4, 0x0c, 0, 0]);
    original[253..].copy_from_slice(&[0x3f, 0x9a]);
    let updated = with_profile_stage(original, 3, 3200).unwrap();
    assert_eq!(&updated[..9], &original[..9]);
    assert_eq!(&updated[9..11], &3200u16.to_le_bytes());
    assert_eq!(&updated[11..253], &original[11..253]);
    assert!(with_profile_stage(original, 4, 3200).is_err());
    assert!(with_profile_stage(original, 3, 3225).is_err());
}
