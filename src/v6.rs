use std::{thread, time::Duration};

const VENDOR_ID: u16 = 0x1d57;
const PRODUCT_ID: u16 = 0xfa60;
const READY: [u8; 8] = [0xa0, 1, 0, 0, 0, 0, 0, 0];
const PENDING: [u8; 8] = [0xa0, 0, 0, 0, 0, 0, 0, 0];
// The V6 uses two range bits and one auxiliary byte per DPI stage.
#[derive(PartialEq, Eq)]
struct DpiEncoding {
    code: u8,
    auxiliary: u8,
    middle: bool,
    top: bool,
}

fn encode_dpi(dpi: u16) -> Option<DpiEncoding> {
    let (code, auxiliary) = match dpi {
        50..=10000 if dpi % 50 == 0 => (
            if dpi == 300 {
                6
            } else {
                (2 * dpi).div_ceil(85) - 1
            },
            0,
        ),
        10100..=20000 if dpi % 100 == 0 => (dpi.div_ceil(85) - 1, u8::from(dpi <= 12000)),
        20100 => (235, 1),
        20200..=24000 if dpi % 100 == 0 => (((dpi / 200) * 100).div_ceil(85) - 1, 1),
        24100..=25000 if dpi % 100 == 0 => {
            let codes = [189, 190, 191, 191, 192, 194, 194, 195, 196, 199];
            (codes[usize::from((dpi - 24100) / 100)], 0)
        }
        _ => return None,
    };
    Some(DpiEncoding {
        code: u8::try_from(code).ok()?,
        auxiliary,
        middle: (12100..=24000).contains(&dpi),
        top: dpi > 24000,
    })
}

pub struct Protocol;

impl Protocol {
    pub fn checksum(bytes: &[u8]) -> u8 {
        bytes
            .iter()
            .fold(0u8, |sum, value| sum.wrapping_add(*value))
    }
}

#[derive(Clone, Copy)]
pub struct PollingRate {
    hz: u16,
    code: u8,
}

impl PollingRate {
    pub const SUPPORTED_HZ: [u16; 4] = [125, 250, 500, 1000];

    pub fn from_hz(hz: u16) -> Option<Self> {
        let index = Self::SUPPORTED_HZ.iter().position(|&rate| rate == hz)?;
        Some(Self {
            hz,
            code: 8 >> index,
        })
    }

    pub fn hz(self) -> u16 {
        self.hz
    }

    pub fn report(self) -> [u8; 9] {
        [0x06, 0x09, 0x01, self.code, !self.code, 0, 0, 0, 0]
    }
}

#[derive(Clone, Copy, Default)]
pub struct TimingChanges {
    pub key_ms: Option<u16>,
    pub sleep_half_minutes: Option<u8>,
    pub deep_sleep_minutes: Option<u8>,
}

impl TimingChanges {
    pub fn is_empty(self) -> bool {
        self.key_ms.is_none()
            && self.sleep_half_minutes.is_none()
            && self.deep_sleep_minutes.is_none()
    }

    pub fn validate(self) -> Result<(), String> {
        if self
            .key_ms
            .is_some_and(|ms| !(4..=50).contains(&ms) || ms % 2 != 0)
        {
            return Err("Key Response Time: use um número par de 4 a 50 ms.".into());
        }
        if self
            .sleep_half_minutes
            .is_some_and(|value| !matches!(value, 1 | 2 | 10))
        {
            return Err("Sleep: use 0,5, 1 ou 5 min nesta versão.".into());
        }
        if self
            .deep_sleep_minutes
            .is_some_and(|value| !matches!(value, 8 | 9 | 10 | 11 | 19 | 60))
        {
            return Err("Deep Sleep: use 8, 9, 10, 11, 19 ou 60 min nesta versão.".into());
        }
        Ok(())
    }
}

pub struct Profile([u8; 128]);

impl Profile {
    pub fn parse(bytes: [u8; 128]) -> Result<Self, String> {
        if bytes[0] != 0x0a {
            return Err("O V6 retornou um relatório de perfil inválido.".into());
        }
        Ok(Self(bytes))
    }

    pub fn active_stage(&self) -> u8 {
        self.0[26]
    }

    pub fn polling_rate(&self) -> Option<PollingRate> {
        PollingRate::SUPPORTED_HZ
            .into_iter()
            .filter_map(PollingRate::from_hz)
            .find(|rate| self.0[3..5] == [rate.code, !rate.code])
    }

    pub fn confirm_polling(&self, actual: &Self, rate: PollingRate) -> Result<(), String> {
        if actual.0[3..5] != [rate.code, !rate.code] {
            return Err(format!("O V6 não confirmou a taxa de {} Hz.", rate.hz()));
        }
        if actual.0[5..54] != self.0[5..54] {
            return Err("O perfil de DPI mudou durante a aplicação da taxa.".into());
        }
        Ok(())
    }

    pub fn stage_enabled(&self, stage: u8) -> bool {
        (1..=6).contains(&stage) && self.0[7] & (1 << (stage - 1)) != 0
    }

    pub fn dpi(&self, stage: u8) -> Option<u16> {
        let (minimum, maximum) = self.dpi_bounds(stage)?;
        (minimum == maximum).then_some(minimum)
    }

    pub fn dpi_bounds(&self, stage: u8) -> Option<(u16, u16)> {
        if !(1..=6).contains(&stage) {
            return None;
        }
        let index = usize::from(stage - 1);
        let mask = 1 << index;
        let encoding = DpiEncoding {
            code: self.0[10 + index],
            auxiliary: self.0[18 + index],
            middle: self.0[8] & mask != 0,
            top: self.0[9] & mask != 0,
        };
        let mut matches = (50..=10000)
            .step_by(50)
            .chain((10100..=25000).step_by(100))
            .filter(|&dpi| encode_dpi(dpi).as_ref() == Some(&encoding));
        let first = matches.next()?;
        Some((first, matches.next_back().unwrap_or(first)))
    }

    pub fn raw_dpi(&self, stage: u8) -> u8 {
        self.0[9 + usize::from(stage)]
    }

    pub fn activate(&self, stage: u8) -> Result<[u8; 56], String> {
        self.dpi_report(Some(stage), &[])
    }

    pub fn dpi_report(&self, stage: Option<u8>, edits: &[(u8, u16)]) -> Result<[u8; 56], String> {
        self.config_report(stage, edits, None, None)
    }

    pub fn timing(&self) -> (u16, u8, u8) {
        (
            u16::from(self.0[62]) * 2,
            self.0[61],
            (self.0[56] & 0xf0) | (self.0[57] >> 4),
        )
    }

    pub fn timing_report(&self, changes: TimingChanges) -> Result<[u8; 15], String> {
        changes.validate()?;
        if self.0[54] != 0x0f || Protocol::checksum(&self.0[56..63]) != self.0[63] {
            return Err("O checksum da configuração de tempos não confere.".into());
        }
        let mut report = [0; 15];
        report[..3].copy_from_slice(&[0x05, 0x0f, 0x01]);
        report[3..11].copy_from_slice(&self.0[55..63]);
        if let Some(ms) = changes.key_ms {
            report[10] = (ms / 2) as u8;
        }
        if let Some(value) = changes.sleep_half_minutes {
            report[9] = value;
        }
        if let Some(minutes) = changes.deep_sleep_minutes {
            report[4] = (report[4] & 0x0f) | (minutes & 0xf0);
            report[5] = (report[5] & 0x0f) | ((minutes & 0x0f) << 4);
        }
        report[11] = 1;
        report[12] = Protocol::checksum(&report[4..11]);
        Ok(report)
    }

    pub fn angle_snap(&self) -> bool {
        self.0[5] == 1
    }

    pub fn ripple_control(&self) -> bool {
        self.0[6] == 1
    }

    pub fn config_report(
        &self,
        stage: Option<u8>,
        edits: &[(u8, u16)],
        angle: Option<bool>,
        ripple: Option<bool>,
    ) -> Result<[u8; 56], String> {
        if Protocol::checksum(&self.0[5..52]) != self.0[53] {
            return Err("O checksum do perfil não confere. Nenhuma alteração enviada.".into());
        }
        let mut report = [0; 56];
        report[..3].copy_from_slice(&[0x04, 0x38, 0x01]);
        report[3..50].copy_from_slice(&self.0[5..52]);
        if let Some(enabled) = angle {
            report[3] = u8::from(enabled);
        }
        if let Some(enabled) = ripple {
            report[4] = u8::from(enabled);
        }
        if let Some(stage) = stage {
            if !self.stage_enabled(stage) {
                return Err("Esse estágio de DPI está desabilitado.".into());
            }
            report[24] = stage;
        }
        for &(stage, dpi) in edits {
            if !self.stage_enabled(stage) {
                return Err(format!("O estágio {stage} está desabilitado."));
            }
            let index = usize::from(stage - 1);
            let encoded = encode_dpi(dpi).ok_or_else(|| {
                format!("Estágio {stage}: use 50–10.000 em passos de 50, ou 10.100–25.000 em passos de 100 DPI.")
            })?;
            let mask = 1 << index;
            report[6] = (report[6] & !mask) | (u8::from(encoded.middle) << index);
            report[7] = (report[7] & !mask) | (u8::from(encoded.top) << index);
            report[8 + index] = encoded.code;
            report[16 + index] = encoded.auxiliary;
        }
        let checksum: u16 = report[3..50].iter().map(|&byte| u16::from(byte)).sum();
        report[50..52].copy_from_slice(&checksum.to_be_bytes());
        Ok(report)
    }

    pub fn confirm_activation(&self, actual: &Self, stage: u8) -> Result<(), String> {
        let expected = self.activate(stage)?;
        self.confirm_dpi_report(actual, &expected)
    }

    fn confirm_dpi_report(&self, actual: &Self, expected: &[u8; 56]) -> Result<(), String> {
        if actual.0[3..5] != self.0[3..5]
            || actual.0[5..52] != expected[3..50]
            || actual.0[53] != expected[51]
        {
            return Err("O V6 não confirmou a configuração esperada de DPI e sensor.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percentage: u8,
    pub charging: bool,
}

impl Battery {
    pub fn from_report(report: &[u8]) -> Option<Self> {
        let [0x03, 0x24, 0x41, status @ (1 | 3), percentage, ..] = report else {
            return None;
        };
        (*percentage <= 100).then_some(Self {
            percentage: *percentage,
            charging: *status == 3,
        })
    }
}

pub struct BatteryReceiver(hidapi::HidDevice);

impl BatteryReceiver {
    pub fn connect() -> Result<Option<Self>, String> {
        open_collection(0x000a).map(|device| device.map(Self))
    }

    pub fn read(&self) -> Result<Option<Battery>, String> {
        let mut report = [0; 64];
        let count = self
            .0
            .read_timeout(&mut report, 1000)
            .map_err(|error| error.to_string())?;
        Ok(Battery::from_report(&report[..count]))
    }
}

fn open_collection(usage_page: u16) -> Result<Option<hidapi::HidDevice>, String> {
    let api = hidapi::HidApi::new().map_err(|error| error.to_string())?;
    let mut candidates = api.device_list().filter(|item| {
        item.vendor_id() == VENDOR_ID
            && item.product_id() == PRODUCT_ID
            && item.interface_number() == 2
            && item.usage_page() == usage_page
            && item.usage() == 0
    });
    let Some(info) = candidates.next() else {
        return Ok(None);
    };
    if candidates.next().is_some() {
        return Err("Conecte apenas um receptor V6 para este teste.".into());
    }
    api.open_path(info.path())
        .map(Some)
        .map_err(|error| error.to_string())
}

pub struct Mouse(hidapi::HidDevice);

impl Mouse {
    pub fn connect() -> Result<Option<Self>, String> {
        let Some(device) = open_collection(0x000b)? else {
            return Ok(None);
        };
        let mouse = Self(device);
        for (id, length) in [(0x0c, 10), (0x0b, 8)] {
            match length {
                10 => {
                    mouse.query::<10>(id, length, 0)?;
                }
                _ => {
                    mouse.query::<8>(id, length, 0)?;
                }
            }
        }
        Ok(Some(mouse))
    }

    pub fn read_profile(&self) -> Result<Profile, String> {
        Profile::parse(self.query(0x0a, 128, 1)?)
    }

    pub fn apply_config(
        &self,
        stage: Option<u8>,
        edits: &[(u8, u16)],
        angle: Option<bool>,
        ripple: Option<bool>,
    ) -> Result<Profile, String> {
        let before = self.read_profile()?;
        let report = before.config_report(stage, edits, angle, ripple)?;
        if before.0[5..52] == report[3..50] {
            return Ok(before);
        }
        self.send(&report)?;
        thread::sleep(Duration::from_millis(500));
        let after = self.read_profile()?;
        before.confirm_dpi_report(&after, &report)?;
        Ok(after)
    }

    pub fn set_polling(&self, rate: PollingRate) -> Result<Profile, String> {
        let before = self.read_profile()?;
        if before
            .polling_rate()
            .is_some_and(|current| current.hz() == rate.hz())
        {
            return Ok(before);
        }
        self.send(&rate.report())?;
        thread::sleep(Duration::from_millis(500));
        let after = self.read_profile()?;
        before.confirm_polling(&after, rate)?;
        Ok(after)
    }

    pub fn apply_timing(&self, changes: TimingChanges) -> Result<Profile, String> {
        let before = self.read_profile()?;
        let report = before.timing_report(changes)?;
        if before.0[55..63] == report[3..11] {
            return Ok(before);
        }
        self.send(&report)?;
        thread::sleep(Duration::from_millis(500));
        let after = self.read_profile()?;
        if after.0[55..63] != report[3..11] || after.0[63] != report[12] {
            return Err("O V6 não confirmou a configuração de tempos esperada.".into());
        }
        if after.0[3..54] != before.0[3..54] {
            return Err("DPI, sensor ou polling mudou durante a aplicação dos tempos.".into());
        }
        Ok(after)
    }

    fn send(&self, report: &[u8]) -> Result<(), String> {
        self.0
            .send_feature_report(report)
            .map_err(|error| error.to_string())
    }

    fn query<const N: usize>(&self, id: u8, length: u8, selection: u8) -> Result<[u8; N], String> {
        self.wait_for_report(&[0xa0, id, length, 0, selection, 0, 0, 0])?;
        let mut report = [0; N];
        report[0] = id;
        let count = self
            .0
            .get_feature_report(&mut report)
            .map_err(|error| error.to_string())?;
        if count != N || report[0] != id {
            return Err(format!(
                "Resposta inesperada do V6 para o relatório {id:#04x}."
            ));
        }
        Ok(report)
    }

    fn wait_for_report(&self, request: &[u8; 8]) -> Result<(), String> {
        for _ in 0..3 {
            self.send(request)?;
            thread::sleep(Duration::from_millis(500));
            for _ in 0..4 {
                let mut status = [0; 8];
                status[0] = 0xa0;
                let count = self
                    .0
                    .get_feature_report(&mut status)
                    .map_err(|error| error.to_string())?;
                if count == status.len() && status == READY {
                    return Ok(());
                }
                if count != status.len() || status != PENDING {
                    return Err("O V6 retornou um status HID inesperado.".into());
                }
                thread::sleep(Duration::from_millis(200));
            }
        }
        Err("O V6 não respondeu. Mova o mouse para acordá-lo e tente novamente.".into())
    }
}
