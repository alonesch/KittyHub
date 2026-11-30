#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Device {
    V6,
    F75,
}

impl Device {
    fn bit(self) -> u8 {
        match self {
            Self::V6 => 1,
            Self::F75 => 2,
        }
    }
}

#[derive(Default)]
pub struct Discovery {
    present: u8,
    acknowledged: u8,
    pending: Option<Device>,
}

impl Discovery {
    pub fn update(&mut self, devices: impl IntoIterator<Item = (u16, u16)>, supports_f75: bool) {
        self.present = 0;
        for ids in devices {
            match ids {
                (0x1d57, 0xfa60) => self.present |= Device::V6.bit(),
                (0x3554, 0xfa09) if supports_f75 => self.present |= Device::F75.bit(),
                _ => {}
            }
        }
        self.update_pending();
    }

    pub fn contains(&self, device: Device) -> bool {
        self.present & device.bit() != 0
    }

    pub fn pending(&self) -> Option<Device> {
        self.pending
    }

    pub fn acknowledge(&mut self, device: Device) {
        if self.pending == Some(device) {
            self.acknowledged |= device.bit();
            self.update_pending();
        }
    }

    fn update_pending(&mut self) {
        let available = self.present & !self.acknowledged;
        if self
            .pending
            .is_some_and(|device| available & device.bit() != 0)
        {
            return;
        }
        self.pending = [Device::V6, Device::F75]
            .into_iter()
            .find(|device| available & device.bit() != 0);
    }
}
