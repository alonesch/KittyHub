use kittyhub::discovery::{Device, Discovery};

#[test]
fn wait_detect_acknowledge_and_reconnect() {
    let mut discovery = Discovery::default();
    discovery.update([], true);
    assert_eq!(discovery.pending(), None);

    discovery.update([(0x1d57, 0xfa60), (0x1d57, 0xfa60)], true);
    assert!(discovery.contains(Device::V6));
    assert_eq!(discovery.pending(), Some(Device::V6));
    discovery.acknowledge(Device::V6);
    assert_eq!(discovery.pending(), None);

    discovery.update([], true);
    assert!(!discovery.contains(Device::V6));
    discovery.update([(0x1d57, 0xfa60)], true);
    assert!(discovery.contains(Device::V6));
    assert_eq!(discovery.pending(), None);
}

#[test]
fn simultaneous_connections_are_presented_one_at_a_time() {
    let mut discovery = Discovery::default();
    discovery.update([(0x3554, 0xfa09), (0x1d57, 0xfa60)], true);
    assert_eq!(discovery.pending(), Some(Device::V6));
    discovery.acknowledge(Device::V6);
    assert_eq!(discovery.pending(), Some(Device::F75));

    discovery.update([(0x1d57, 0xfa60)], true);
    assert_eq!(discovery.pending(), None);
    discovery.update([(0x3554, 0xfa09)], true);
    assert_eq!(discovery.pending(), Some(Device::F75));
}

#[test]
fn unsupported_devices_and_transports_do_not_create_cards() {
    let mut discovery = Discovery::default();
    discovery.update(
        [(0x3554, 0xfa09), (0x1d57, 0x0000), (0x3554, 0x0000)],
        false,
    );
    assert!(!discovery.contains(Device::V6));
    assert!(!discovery.contains(Device::F75));
    assert_eq!(discovery.pending(), None);
}
