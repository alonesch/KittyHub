use serde_json::{Value, json};

#[path = "f75_reports.rs"]
mod reports;
use reports::{BASELINE, CUSTOM_LIGHTS, DEFAULT_KEYMAP, FN1_KEYMAP};

type Report = [u8; 20];

// The RGB planes use the same slot ordering as the Default key map.
pub const KEY_ROWS: &[&[(usize, &str)]] = &[
    &[
        (0, "Esc"),
        (12, "F1"),
        (18, "F2"),
        (24, "F3"),
        (30, "F4"),
        (36, "F5"),
        (42, "F6"),
        (48, "F7"),
        (54, "F8"),
        (60, "F9"),
        (66, "F10"),
        (72, "F11"),
        (78, "F12"),
    ],
    &[
        (1, "`"),
        (7, "1"),
        (13, "2"),
        (19, "3"),
        (25, "4"),
        (31, "5"),
        (37, "6"),
        (43, "7"),
        (49, "8"),
        (55, "9"),
        (61, "0"),
        (67, "-"),
        (73, "="),
        (79, "Backspace"),
        (85, "Del"),
    ],
    &[
        (2, "Tab"),
        (8, "Q"),
        (14, "W"),
        (20, "E"),
        (26, "R"),
        (32, "T"),
        (38, "Y"),
        (44, "U"),
        (50, "I"),
        (56, "O"),
        (62, "P"),
        (68, "["),
        (74, "]"),
        (80, "\\"),
        (86, "PgUp"),
    ],
    &[
        (3, "Caps"),
        (9, "A"),
        (15, "S"),
        (21, "D"),
        (27, "F"),
        (33, "G"),
        (39, "H"),
        (45, "J"),
        (51, "K"),
        (57, "L"),
        (63, ";"),
        (69, "'"),
        (81, "Enter"),
        (87, "PgDn"),
    ],
    &[
        (4, "Shift"),
        (10, "Z"),
        (16, "X"),
        (22, "C"),
        (28, "V"),
        (34, "B"),
        (40, "N"),
        (46, "M"),
        (52, ","),
        (58, "."),
        (64, "/"),
        (70, "Shift dir."),
        (82, "↑"),
        (88, "End"),
    ],
    &[
        (5, "Ctrl"),
        (11, "Win"),
        (17, "Alt"),
        (35, "Espaço"),
        (53, "Fn"),
        (59, "Ctrl dir."),
        (77, "←"),
        (83, "↓"),
        (89, "→"),
    ],
];

pub fn key_colors(state: &Value) -> Value {
    if let Some(colors) = state.get("key_colors") {
        return colors.clone();
    }
    let f10 = if state["f10_red"] == 255 {
        "FF0000"
    } else {
        "000000"
    };
    json!({ "60": state["f9_rgb"], "66": f10 })
}

fn valid_palette(palette: &Value) -> bool {
    palette.as_object().is_some_and(|colors| {
        colors.iter().all(|(slot, color)| {
            slot.parse::<usize>().is_ok_and(|slot| {
                KEY_ROWS
                    .iter()
                    .flat_map(|row| row.iter())
                    .any(|(key, _)| *key == slot)
            }) && color
                .as_str()
                .is_some_and(|color| field_value("f9_rgb", color).is_ok())
        })
    })
}

pub const KEYS: &[&str] = &["original", "F8", "F9", "PLAY", "CLICK", "DESKTOP", "COPY"];
const LAYERS: &[&str] = &["f9", "fn1_f9", "fn2_f9", "tap_f9"];

pub fn defaults() -> Value {
    json!({
        "brightness": 3, "sleep": 5, "debounce": 2, "tap": 0,
        "effect": "fixed", "neon_speed": 4, "color": "FF0000",
        "f9": "F9", "fn1_f9": "original", "fn2_f9": "original", "tap_f9": "original",
        "f9_rgb": "000000", "f10_red": 0,
    })
}

pub fn field_value(field: &str, input: &str) -> Result<Value, String> {
    let input = input.trim();
    let choices: &[u8] = match field {
        "brightness" => &[3, 9],
        "sleep" => &[0, 1, 4, 5],
        "debounce" => &[1, 2],
        "tap" => &[0, 125, 126, 127],
        "neon_speed" => &[1, 4],
        "f10_red" => &[0, 255],
        "effect" if ["fixed", "neon", "custom"].contains(&input) => return Ok(json!(input)),
        "color" | "f9_rgb" => {
            let input = input.strip_prefix('#').unwrap_or(input);
            if input.len() == 6 && input.bytes().all(|byte| byte.is_ascii_hexdigit()) {
                return Ok(json!(input.to_ascii_uppercase()));
            }
            return Err("Use seis dígitos RGB, como FF0000.".into());
        }
        field if LAYERS.contains(&field) && KEYS.contains(&input) => return Ok(json!(input)),
        _ => &[],
    };
    if let Ok(value) = input.parse::<u8>() {
        if choices.contains(&value) {
            return Ok(json!(value));
        }
    }
    Err("Escolha um dos valores indicados.".into())
}

fn checksum(report: &mut Report) {
    report[19] = report[..19]
        .iter()
        .fold(0u8, |sum, byte| sum.wrapping_add(*byte));
}

fn rgb(value: &Value) -> [u8; 3] {
    let value = value.as_str().unwrap().trim().trim_start_matches('#');
    [0, 2, 4].map(|index| u8::from_str_radix(&value[index..index + 2], 16).unwrap())
}

pub fn build_reports(
    state: &Value,
    changed: &[&str],
    initialize: bool,
) -> Result<Vec<Report>, String> {
    let effect = state["effect"].as_str().unwrap();
    if changed.contains(&"color") && effect != "fixed" {
        return Err("A cor fixa requer o efeito fixed.".into());
    }
    let custom = effect == "custom";
    if changed
        .iter()
        .any(|field| ["f9_rgb", "f10_red", "key_colors"].contains(field))
        && !custom
    {
        return Err("O RGB por tecla requer o efeito custom.".into());
    }
    let palette = initialize
        || changed.iter().any(|field| {
            [
                "brightness",
                "color",
                "effect",
                "f9_rgb",
                "f10_red",
                "key_colors",
            ]
            .contains(field)
        });
    let mut reports = Vec::new();
    let number = |field: &str| state[field].as_u64().unwrap() as u8;
    if palette || changed.iter().any(|field| !LAYERS.contains(field)) {
        reports.extend_from_slice(if custom || !palette {
            &BASELINE[..11]
        } else {
            &BASELINE
        });
        reports[1][8] = number("debounce") - 1;
        reports[1][14] = u8::from(custom);
        reports[1][15] = match effect {
            "neon" => 0x0b,
            "custom" => 0x15,
            _ => 1,
        };
        reports[2][13] = number("tap");
        reports[2][15] = number("sleep") * 2;
        reports[5][7] = number("brightness");
        reports[6][14] = (reports[6][14] & 0x0f) | (number("neon_speed") << 4);
        if palette && custom {
            reports.extend_from_slice(&CUSTOM_LIGHTS);
            let colors = key_colors(state);
            if !valid_palette(&colors) {
                return Err("Paleta de teclas inválida.".into());
            }
            for (slot, color) in colors.as_object().unwrap() {
                let slot = slot.parse::<usize>().unwrap();
                for (plane, channel) in rgb(color).into_iter().enumerate() {
                    let offset = plane * 126 + slot;
                    reports[11 + offset / 14][5 + offset % 14] = channel;
                }
            }
        } else if palette {
            reports[12][12..15].copy_from_slice(&rgb(&state["color"]));
        }
    }
    for (index, layer) in LAYERS.iter().enumerate() {
        if !changed.contains(layer) && !(initialize && index == 0) {
            continue;
        }
        let mut keymap = if index == 1 {
            FN1_KEYMAP
        } else {
            DEFAULT_KEYMAP
        };
        if index >= 2 {
            for report in &mut keymap {
                report[4] |= (index as u8) << 4;
                if report[3] != 0x24 {
                    report[5..19].fill(0);
                }
            }
        }
        let action = match state[layer].as_str().unwrap() {
            "F8" => [0, 0, 0, 0x41],
            "F9" => [0, 0, 0, 0x42],
            "PLAY" => [2, 0, 0, 0xcd],
            "CLICK" => [1, 1, 1, 0],
            "DESKTOP" => [0, 8, 7, 0],
            "COPY" => [0, 1, 0, 6],
            _ => keymap[0x11][7..11].try_into().unwrap(),
        };
        keymap[0x11][7..11].copy_from_slice(&action);
        reports.extend_from_slice(&keymap);
    }
    reports.iter_mut().for_each(checksum);
    Ok(reports)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Unknown,
    Sleeping,
    Awake,
}

pub fn power_event(report: &[u8]) -> Option<Power> {
    let report: &Report = report.get(..20)?.try_into().ok()?;
    let [0x13, 0x0a, 1, 0, 4, 2, status, ..] = *report else {
        return None;
    };
    let mut checked = *report;
    checksum(&mut checked);
    if checked != *report {
        return None;
    }
    match status {
        0 => Some(Power::Sleeping),
        1 => Some(Power::Awake),
        _ => None,
    }
}

#[cfg(target_os = "windows")]
type PowerSnapshot = Option<(std::ffi::CString, Power)>;

#[cfg(target_os = "windows")]
#[derive(Clone, Default)]
pub struct PowerMonitor(std::sync::Arc<std::sync::Mutex<PowerSnapshot>>);

#[cfg(target_os = "windows")]
impl PowerMonitor {
    pub fn start() -> Self {
        use std::time::Duration;
        let monitor = Self::default();
        let state = std::sync::Arc::downgrade(&monitor.0);
        std::thread::spawn(move || {
            while let Some(shared) = state.upgrade() {
                if let Ok(api) = hidapi::HidApi::new() {
                    if let Ok((info, _)) = configuration_collection(&api) {
                        if let Ok(device) = info.open_device(&api) {
                            let path = info.path().to_owned();
                            *shared.lock().unwrap() = Some((path.clone(), Power::Unknown));
                            let mut report = [0; 256];
                            while std::sync::Arc::strong_count(&shared) > 1 {
                                let Ok(length) = device.read_timeout(&mut report, 200) else {
                                    break;
                                };
                                if let Some(power) = power_event(&report[..length]) {
                                    *shared.lock().unwrap() = Some((path.clone(), power));
                                }
                            }
                        }
                    }
                }
                *shared.lock().unwrap() = None;
                drop(shared);
                std::thread::sleep(Duration::from_secs(1));
            }
        });
        monitor
    }

    fn power(&self, path: &std::ffi::CStr) -> Power {
        self.0
            .lock()
            .unwrap()
            .as_ref()
            .filter(|(device, _)| device.as_c_str() == path)
            .map_or(Power::Unknown, |(_, power)| *power)
    }
}

#[cfg(target_os = "windows")]
fn configuration_collection(api: &hidapi::HidApi) -> Result<(&hidapi::DeviceInfo, usize), String> {
    let mut selected = None;
    for info in api.device_list().filter(|device| {
        device.vendor_id() == 0x3554
            && device.product_id() == 0xfa09
            && device
                .path()
                .to_string_lossy()
                .to_ascii_lowercase()
                .contains("&mi_01")
    }) {
        if let Some(length) = windows::output_length(info.path()) {
            if selected.replace((info, length)).is_some() {
                return Err("Conecte apenas um dongle F75 por vez.".into());
            }
        }
    }
    selected.ok_or_else(|| "Conecte o dongle de 2,4 GHz do F75.".into())
}

#[cfg(target_os = "windows")]
pub fn run(
    state: Value,
    changed: Vec<&'static str>,
    initialize: bool,
    monitor: PowerMonitor,
    already_awake: &std::sync::atomic::AtomicBool,
    on_wait: impl Fn(Power),
    on_ready: impl FnOnce(),
) -> Result<Value, String> {
    use std::{
        sync::atomic::Ordering,
        time::{Duration, Instant},
    };
    let reports = build_reports(&state, &changed, initialize)?;
    let path = state_path()?;
    let api = hidapi::HidApi::new().map_err(|error| error.to_string())?;
    let (info, length) = configuration_collection(&api)?;
    let output = windows::open(info.path(), true)?;
    let mut buffer = vec![0; length];
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut previous = None;
    loop {
        let power = monitor.power(info.path());
        if power == Power::Awake
            || (power == Power::Unknown && already_awake.load(Ordering::Relaxed))
        {
            break;
        }
        if previous != Some(power) {
            on_wait(power);
            previous = Some(power);
        }
        if Instant::now() >= deadline {
            return Err("Tempo esgotado. Nenhum ajuste foi enviado.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    on_ready();
    // An interrupted write can leave the old local configuration inaccurate.
    let pending = path.with_extension("pending");
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|error| error.to_string())?;
    std::fs::write(&pending, state.to_string()).map_err(|error| error.to_string())?;
    std::thread::sleep(Duration::from_millis(150));
    for (index, report) in reports.iter().enumerate() {
        buffer[..report.len()].copy_from_slice(report);
        windows::send(&output, &buffer).map_err(|error| {
            format!(
                "Relatório {}/{} falhou. Revise a configuração antes de reaplicar: {error}",
                index + 1,
                reports.len()
            )
        })?;
        let delay = if index == 0
            || report.starts_with(&[0x13, 0x44])
            || report.starts_with(&[0x13, 1, 0x25, 0])
        {
            150
        } else {
            25
        };
        std::thread::sleep(Duration::from_millis(delay));
    }
    std::fs::rename(&pending, path)
        .map_err(|error| format!("Ajustes enviados, mas o estado local não foi salvo: {error}"))?;
    Ok(state)
}

#[cfg(target_os = "windows")]
fn state_path() -> Result<std::path::PathBuf, String> {
    let local = std::env::var_os("LOCALAPPDATA").ok_or("LOCALAPPDATA indisponível.")?;
    Ok(std::path::PathBuf::from(local)
        .join("KittyHub")
        .join("f75-settings.json"))
}

#[cfg(target_os = "windows")]
pub fn load() -> Option<Value> {
    let path = state_path().ok()?;
    if path.with_extension("pending").exists() {
        return None;
    }
    let saved: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let mut state = defaults();
    for (field, value) in saved.as_object()? {
        if field == "key_colors" {
            if !valid_palette(value) {
                return None;
            }
            state[field] = value.clone();
        } else if state.get(field).is_some() {
            let input = value
                .as_str()
                .map(str::to_owned)
                .unwrap_or_else(|| value.to_string());
            state[field] = field_value(field, &input).ok()?;
        }
    }
    Some(state)
}

#[cfg(target_os = "windows")]
mod windows {
    use std::{
        ffi::CStr,
        io,
        os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{
        Devices::HumanInterfaceDevice::{
            HIDP_CAPS, HidD_FreePreparsedData, HidD_GetPreparsedData, HidD_SetOutputReport,
            HidP_GetCaps, HidP_InitializeReportForID, HidP_Output,
        },
        Foundation::{GENERIC_READ, GENERIC_WRITE, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{CreateFileW, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING},
    };

    pub fn open(path: &CStr, write: bool) -> Result<OwnedHandle, String> {
        let path: Vec<_> = path.to_string_lossy().encode_utf16().chain([0]).collect();
        let access = if write {
            GENERIC_READ | GENERIC_WRITE
        } else {
            0
        };
        // CreateFileW consumes a NUL-terminated path. OwnedHandle closes the result.
        let handle = unsafe {
            CreateFileW(
                path.as_ptr(),
                access,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                0,
                null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error().to_string());
        }
        Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
    }

    pub fn output_length(path: &CStr) -> Option<usize> {
        const HIDP_STATUS_SUCCESS: i32 = 0x0011_0000;
        let handle = open(path, false).ok()?;
        let mut data = 0;
        // The preparsed descriptor is owned by Windows until explicitly freed.
        unsafe {
            if !HidD_GetPreparsedData(handle.as_raw_handle(), &mut data) {
                return None;
            }
            let mut caps = HIDP_CAPS::default();
            let length = if HidP_GetCaps(data, &mut caps) == HIDP_STATUS_SUCCESS
                && caps.OutputReportByteLength >= 20
            {
                let mut buffer = vec![0; usize::from(caps.OutputReportByteLength)];
                (HidP_InitializeReportForID(
                    HidP_Output,
                    0x13,
                    data,
                    buffer.as_mut_ptr(),
                    buffer.len() as u32,
                ) == HIDP_STATUS_SUCCESS)
                    .then_some(buffer.len())
            } else {
                None
            };
            HidD_FreePreparsedData(data);
            length
        }
    }

    pub fn send(handle: &OwnedHandle, report: &[u8]) -> io::Result<()> {
        // The caller pads the buffer to the descriptor's output report size.
        if unsafe {
            HidD_SetOutputReport(
                handle.as_raw_handle(),
                report.as_ptr().cast(),
                report.len() as u32,
            )
        } {
            Ok(())
        } else {
            Err(io::Error::last_os_error())
        }
    }
}
