use hidapi::{HidApi, HidDevice};
use std::time::{Duration, Instant};

pub struct Status {
    pub name: String,
    pub dpi: u16,
    pub battery: Option<u8>,
    pub polling_hz: Option<u16>,
    pub polling_options: Vec<u16>,
    pub onboard: Option<bool>,
    pub stages: [u16; 5],
    pub firmware: Vec<String>,
}

pub fn validate_dpi(dpi: u16) -> Result<u16, String> {
    if (200..=12000).contains(&dpi) && dpi % 50 == 0 {
        Ok(dpi)
    } else {
        Err("Escolha um DPI de 200 a 12.000, em passos de 50.".into())
    }
}

pub struct Mouse {
    device: HidDevice,
    #[cfg(target_os = "windows")]
    short_path: Option<std::ffi::CString>,
    slot: u8,
    name: String,
    dpi_feature: u8,
}

impl Mouse {
    pub fn connect(api: &HidApi) -> Result<Option<Self>, String> {
        let collection = |info: &hidapi::DeviceInfo, usage| {
            info.vendor_id() == 0x046d
                && info.product_id() == 0xc53f
                && info.interface_number() == 2
                && info.usage_page() == 0xff00
                && info.usage() == usage
        };
        let collections = api.device_list().filter(|info| collection(info, 2));
        #[cfg(target_os = "windows")]
        let short_path = {
            let mut short = api.device_list().filter(|info| collection(info, 1));
            let first = short.next();
            if short.next().is_none()
                && api.device_list().filter(|info| collection(info, 2)).count() == 1
            {
                first.map(|info| info.path().to_owned())
            } else {
                None
            }
        };
        for info in collections {
            let device = info.open_device(api).map_err(|error| error.to_string())?;
            let mut mouse = Self {
                device,
                #[cfg(target_os = "windows")]
                short_path: short_path.clone(),
                slot: 1,
                name: String::new(),
                dpi_feature: 0,
            };
            let Ok(name) = mouse.read_name() else {
                continue;
            };
            if name == "G304 Lightspeed Wireless Gaming Mouse" {
                mouse.name = name;
                mouse.dpi_feature = mouse.feature(0x2201)?;
                return Ok(Some(mouse));
            }
        }
        Ok(None)
    }

    fn query(&self, index: u8, function: u8, params: &[u8]) -> Result<[u8; 16], String> {
        self.exchange(index, function, params, false)
    }

    fn exchange(
        &self,
        index: u8,
        function: u8,
        params: &[u8],
        short: bool,
    ) -> Result<[u8; 16], String> {
        let mut report = [0; 20];
        let address = (function << 4) | 9;
        report[..4].copy_from_slice(&[if short { 0x10 } else { 0x11 }, self.slot, index, address]);
        report[4..4 + params.len()].copy_from_slice(params);
        let output = &report[..if short { 7 } else { 20 }];
        #[cfg(target_os = "windows")]
        if short {
            use crate::f75::windows;
            let path = self.short_path.as_deref().ok_or(
                "Coleção HID curta do G304 indisponível. Use apenas um receptor Logitech compatível.",
            )?;
            let handle = windows::open(path, true)?;
            windows::send(&handle, output)
                .map_err(|error| format!("Envio do relatório curto do G304: {error}"))?;
        } else {
            self.device
                .write(output)
                .map_err(|error| error.to_string())?;
        }
        #[cfg(not(target_os = "windows"))]
        self.device
            .write(output)
            .map_err(|error| error.to_string())?;
        let until = Instant::now() + Duration::from_millis(300);
        let mut response = [0; 64];
        while let Some(remaining) = until.checked_duration_since(Instant::now()) {
            let length = self
                .device
                .read_timeout(&mut response, remaining.as_millis().max(1) as i32)
                .map_err(|error| error.to_string())?;
            if length == 0 {
                break;
            }
            if length >= 6 && response[1..5] == [self.slot, 0xff, index, address] {
                return Err(format!("Erro HID++ 0x{:02x}.", response[5]));
            }
            let payload = match (response[0], length) {
                (0x10, 7..) => 3,
                (0x11, 20..) => 16,
                _ => continue,
            };
            if response[1..4] == report[1..4] {
                let mut result = [0; 16];
                result[..payload].copy_from_slice(&response[4..4 + payload]);
                return Ok(result);
            }
        }
        Err("O G304 não respondeu à consulta HID++.".into())
    }

    fn feature(&self, id: u16) -> Result<u8, String> {
        let index = self.query(0, 0, &id.to_be_bytes())?[0];
        if index == 0 {
            return Err(format!("Recurso HID++ 0x{id:04x} indisponível."));
        }
        Ok(index)
    }

    fn read_name(&self) -> Result<String, String> {
        let index = self.feature(0x0005)?;
        let length = self.query(index, 0, &[])?[0];
        let mut name = Vec::with_capacity(length as usize);
        while name.len() < length as usize {
            let part = self.query(index, 1, &[name.len() as u8])?;
            name.extend_from_slice(&part[..(length as usize - name.len()).min(part.len())]);
        }
        String::from_utf8(name).map_err(|error| error.to_string())
    }

    fn dpi(&self) -> Result<u16, String> {
        let response = self.query(self.dpi_feature, 2, &[0])?;
        Ok(u16::from_be_bytes([response[1], response[2]]))
    }

    pub fn set_dpi(&self, dpi: u16) -> Result<(), String> {
        let [high, low] = validate_dpi(dpi)?.to_be_bytes();
        self.query(self.dpi_feature, 3, &[0, high, low])?;
        if self.dpi()? != dpi {
            return Err("O G304 não confirmou o DPI solicitado.".into());
        }
        Ok(())
    }

    fn set_mode(&self, profiles: u8, mode: u8) -> Result<(), String> {
        if self.query(profiles, 2, &[])?[0] != mode {
            self.exchange(profiles, 1, &[mode], true)?;
        }
        if self.query(profiles, 2, &[])?[0] != mode {
            return Err("O G304 não confirmou o modo selecionado.".into());
        }
        Ok(())
    }

    pub fn apply(
        &self,
        dpi: Option<u16>,
        hz: Option<u16>,
        onboard: bool,
        stages: &[(usize, u16)],
    ) -> Result<(), String> {
        if (onboard && dpi.is_some()) || (!onboard && !stages.is_empty()) {
            return Err("Selecione o modo correspondente ao ajuste de DPI.".into());
        }
        if let Some(dpi) = dpi {
            validate_dpi(dpi)?;
        }
        let profiles = self.feature(0x8100)?;
        let polling = hz
            .map(|hz| {
                let index = self.feature(0x8060)?;
                let options = self.query(index, 0, &[])?[0];
                let period = [1u8, 2, 4, 8]
                    .into_iter()
                    .find(|&period| {
                        1000 / u16::from(period) == hz && options & (1 << (period - 1)) != 0
                    })
                    .ok_or("Taxa de polling indisponível no G304.")?;
                Ok::<_, String>((index, period))
            })
            .transpose()?;

        if onboard {
            if (polling.is_some() || !stages.is_empty())
                && self.save_slot(profiles, polling.map(|(_, period)| period), stages)?
            {
                self.set_mode(profiles, 2)?;
            }
            self.set_mode(profiles, 1)?;
        } else {
            self.set_mode(profiles, 2)?;
            if let Some((index, period)) = polling {
                self.exchange(index, 2, &[period], true)?;
            }
            if let Some(dpi) = dpi {
                self.set_dpi(dpi)?;
            }
        }
        if let Some((index, period)) = polling
            && self.query(index, 1, &[])?[0] != period
        {
            return Err("O G304 não confirmou a taxa ativa solicitada.".into());
        }
        Ok(())
    }

    fn read_slot(&self, profiles: u8) -> Result<[u8; 255], String> {
        let mut slot = [0; 255];
        for offset in (0..255).step_by(16) {
            let offset = offset.min(239);
            let [high, low] = (offset as u16).to_be_bytes();
            let chunk = self.query(profiles, 5, &[0, 1, high, low])?;
            slot[offset..offset + 16].copy_from_slice(&chunk);
        }
        Ok(slot)
    }

    fn verify_slot_layout(&self, profiles: u8) -> Result<(), String> {
        let info = self.query(profiles, 0, &[])?;
        let directory = self.query(profiles, 5, &[0, 0, 0, 0])?;
        if info[1] != 3 || info[3] != 1 || info[7..9] != [0, 255] || directory[..3] != [0, 1, 1] {
            return Err("Formato de memória integrada diferente do G304 validado.".into());
        }
        Ok(())
    }

    fn save_slot(
        &self,
        profiles: u8,
        period: Option<u8>,
        stages: &[(usize, u16)],
    ) -> Result<bool, String> {
        self.verify_slot_layout(profiles)?;
        let original = self.read_slot(profiles)?;
        let mut updated = original;
        if let Some(period) = period {
            updated = with_profile_polling(updated, period)?;
        }
        for &(index, dpi) in stages {
            updated = with_profile_stage(updated, index, dpi)?;
        }
        if updated == original {
            return Ok(false);
        }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|error| error.to_string())?
            .as_nanos();
        let backup = std::env::temp_dir().join(format!("kittyhub-g304-slot1-{stamp}.bin"));
        std::fs::write(&backup, original)
            .map_err(|error| format!("Falha ao salvar a cópia do Slot 1: {error}"))?;
        let write = (|| {
            self.query(profiles, 6, &[0, 1, 0, 0, 0, 255])?;
            for block in updated.chunks(16) {
                let mut payload = [0xff; 16];
                payload[..block.len()].copy_from_slice(block);
                self.query(profiles, 7, &payload)?;
            }
            self.exchange(profiles, 8, &[], true)?;
            if self.read_slot(profiles)? != updated {
                return Err("A releitura do Slot 1 divergiu da gravação.".into());
            }
            Ok::<(), String>(())
        })();
        write.map_err(|error| format!("{error} Cópia anterior em {}.", backup.display()))?;
        Ok(true)
    }

    pub fn read(&self) -> Result<Status, String> {
        let dpi = self.dpi()?;
        let battery = self
            .feature(0x1000)
            .and_then(|index| self.query(index, 0, &[]))
            .ok()
            .map(|response| response[0])
            .filter(|value| *value <= 100);
        let polling_hz = self
            .feature(0x8060)
            .and_then(|index| self.query(index, 1, &[]))
            .ok()
            .and_then(|response| 1000u16.checked_div(u16::from(response[0])));
        let onboard = self
            .feature(0x8100)
            .and_then(|index| self.query(index, 2, &[]))
            .ok()
            .and_then(|reply| match reply[0] {
                1 => Some(true),
                2 => Some(false),
                _ => None,
            });
        let stages = self
            .feature(0x8100)
            .and_then(|index| {
                self.verify_slot_layout(index)?;
                let slot = self.read_slot(index)?;
                verify_profile_crc(&slot)?;
                Ok(std::array::from_fn(|stage| {
                    let offset = 3 + stage * 2;
                    u16::from_le_bytes([slot[offset], slot[offset + 1]])
                }))
            })
            .unwrap_or_default();
        let polling_options = self
            .feature(0x8060)
            .and_then(|index| self.query(index, 0, &[]))
            .ok()
            .filter(|_| self.feature(0x8100).is_ok())
            .map_or_else(Vec::new, |response| {
                [1u8, 2, 4, 8]
                    .into_iter()
                    .filter(|&period| response[0] & (1 << (period - 1)) != 0)
                    .map(|period| 1000 / u16::from(period))
                    .collect()
            });
        let mut firmware = Vec::new();
        if let Ok(index) = self.feature(0x0003)
            && let Ok(info) = self.query(index, 0, &[])
        {
            for entity in 0..info[0].min(8) {
                if let Ok(entry) = self.query(index, 1, &[entity])
                    && entry[1..4].iter().all(u8::is_ascii_graphic)
                {
                    firmware.push(format!(
                        "{} {:02X}.{:02X}.{:04X}",
                        String::from_utf8_lossy(&entry[1..4]),
                        entry[4],
                        entry[5],
                        u16::from_be_bytes([entry[6], entry[7]])
                    ));
                }
            }
        }
        Ok(Status {
            name: self.name.clone(),
            dpi,
            battery,
            polling_hz,
            polling_options,
            onboard,
            stages,
            firmware,
        })
    }
}

fn profile_crc(bytes: &[u8]) -> u16 {
    let mut crc = 0xffffu16;
    for &byte in bytes {
        crc ^= u16::from(byte) << 8;
        for _ in 0..8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
        }
    }
    crc
}

pub fn with_profile_polling(mut profile: [u8; 255], period: u8) -> Result<[u8; 255], String> {
    if !matches!(period, 1 | 2 | 4 | 8) {
        return Err("Intervalo de polling inválido.".into());
    }
    verify_profile_crc(&profile)?;
    profile[0] = period;
    update_profile_crc(&mut profile);
    Ok(profile)
}

pub fn with_profile_stage(
    mut profile: [u8; 255],
    index: usize,
    dpi: u16,
) -> Result<[u8; 255], String> {
    let value = validate_dpi(dpi)?;
    verify_profile_crc(&profile)?;
    if index >= 5 {
        return Err("Estágio de DPI inválido.".into());
    }
    let offset = 3 + index * 2;
    let current = u16::from_le_bytes([profile[offset], profile[offset + 1]]);
    if validate_dpi(current).is_err() {
        return Err("O estágio selecionado não está configurado no Slot 1.".into());
    }
    profile[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
    update_profile_crc(&mut profile);
    Ok(profile)
}

fn verify_profile_crc(profile: &[u8; 255]) -> Result<(), String> {
    if profile[253..] != profile_crc(&profile[..253]).to_be_bytes() {
        return Err("Checksum inválido no Slot 1. Gravação cancelada.".into());
    }
    Ok(())
}

fn update_profile_crc(profile: &mut [u8; 255]) {
    let checksum = profile_crc(&profile[..253]).to_be_bytes();
    profile[253..].copy_from_slice(&checksum);
}
