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

pub const EFFECTS: &[(&str, &str, u8)] = &[
    ("fixed", "Cor fixa", 0x01),
    ("respire", "Respire", 0x02),
    ("rainbow", "Rainbow", 0x03),
    ("flash_away", "Flash_away", 0x04),
    ("raindrops", "Raindrops", 0x05),
    ("ripples_shining", "Ripples_shining", 0x07),
    ("stars_twinkle", "Stars_twinkle", 0x08),
    ("retro_snake", "Retro_snake", 0x0a),
    ("neon", "Neon", 0x0b),
    ("reaction", "Reaction", 0x0c),
    ("sine_wave", "Sine_wave", 0x0d),
    ("rotating_windmill", "Rotating windmill", 0x0f),
    ("colorful_waterfall", "Colorful waterfall", 0x10),
    ("blossoming", "Blossoming", 0x11),
    ("custom", "Personalizado", 0x15),
    ("off", "Desligado", 0x00),
];

// ID do efeito, índice no lote BASELINE e byte das opções de cor.
pub const COLOURFUL_FIELDS: &[(u8, usize, usize)] = &[
    (0x01, 5, 8),
    (0x02, 5, 10),
    (0x04, 5, 14),
    (0x05, 5, 16),
    (0x07, 6, 6),
    (0x08, 6, 8),
    (0x0a, 6, 12),
    (0x0b, 6, 14),
    (0x0c, 6, 16),
    (0x0d, 6, 18),
];

const SPEED_FIELDS: &[(u8, usize, usize)] = &[
    (0x02, 5, 10),
    (0x03, 5, 12),
    (0x04, 5, 14),
    (0x05, 5, 16),
    (0x07, 6, 6),
    (0x08, 6, 8),
    (0x0a, 6, 12),
    (0x0b, 6, 14),
    (0x0c, 6, 16),
    (0x0d, 6, 18),
    (0x0f, 7, 8),
    (0x10, 7, 10),
];

pub fn supports_speed(effect: &str) -> bool {
    EFFECTS
        .iter()
        .any(|&(key, _, code)| key == effect && SPEED_FIELDS.iter().any(|&(id, _, _)| id == code))
}

pub fn supports_colourful(effect: &str) -> bool {
    EFFECTS.iter().any(|&(key, _, code)| {
        key == effect && COLOURFUL_FIELDS.iter().any(|&(id, _, _)| id == code)
    })
}

pub const KEYS: &[&str] = &["original", "F8", "F9", "PLAY", "CLICK", "DESKTOP", "COPY"];
pub const LAYERS: &[&str] = &["f9", "fn1_f9", "fn2_f9", "tap_f9"];

pub const REMAP_SLOTS: usize = 90;
pub const F9_SLOT: usize = 60;

fn key_slot(slot: usize) -> bool {
    KEY_ROWS
        .iter()
        .flat_map(|row| row.iter())
        .any(|&(key, _)| key == slot)
}

pub type RemapAction = (&'static str, &'static str, [u8; 4]);
pub const REMAP_GROUPS: &[(&str, &[RemapAction])] = &[
    ("Teclado", &[]),
    (
        "Mouse",
        &[
            ("CLICK", "Clique esquerdo", [0x01, 0x01, 0x01, 0x00]),
            ("MOUSE_RIGHT", "Clique direito", [0x01, 0x02, 0x01, 0x00]),
            ("MOUSE_MIDDLE", "Clique do meio", [0x01, 0x03, 0x01, 0x00]),
            ("SCROLL_UP", "Rolar para cima", [0x01, 0x05, 0x01, 0x00]),
            ("SCROLL_DOWN", "Rolar para baixo", [0x01, 0x04, 0x01, 0x00]),
        ],
    ),
    (
        "Multimídia",
        &[
            ("PLAY", "Reproduzir / pausar", [0x02, 0x00, 0x00, 0xcd]),
            ("MEDIA_MUTE", "Silenciar", [0x02, 0x00, 0x00, 0xe2]),
            ("MEDIA_STOP", "Parar", [0x02, 0x00, 0x00, 0xb7]),
            ("MEDIA_PREV", "Faixa anterior", [0x02, 0x00, 0x00, 0xb6]),
            ("MEDIA_NEXT", "Próxima faixa", [0x02, 0x00, 0x00, 0xb5]),
            ("VOLUME_UP", "Aumentar volume", [0x02, 0x00, 0x00, 0xe9]),
            ("VOLUME_DOWN", "Diminuir volume", [0x02, 0x00, 0x00, 0xea]),
            ("BROWSER_HOME", "Página inicial", [0x02, 0x00, 0x02, 0x23]),
            ("CALCULATOR", "Calculadora", [0x02, 0x00, 0x01, 0x92]),
            ("MAIL", "E-mail", [0x02, 0x00, 0x01, 0x8a]),
            ("MY_COMPUTER", "Meu computador", [0x02, 0x00, 0x01, 0x94]),
            ("FAVORITES", "Favoritos", [0x02, 0x00, 0x02, 0x2a]),
            (
                "DISPLAY_BRIGHTNESS_UP",
                "Aumentar brilho da tela",
                [0x02, 0x00, 0x00, 0x6f],
            ),
            (
                "DISPLAY_BRIGHTNESS_DOWN",
                "Diminuir brilho da tela",
                [0x02, 0x00, 0x00, 0x70],
            ),
        ],
    ),
    (
        "Comandos",
        &[
            (
                "CLOSE_WINDOW",
                "Fechar janela (Alt+F4)",
                [0x00, 0x04, 0x3d, 0x00],
            ),
            (
                "LOCK_SESSION",
                "Bloquear sessão (Win+L)",
                [0x00, 0x08, 0x0f, 0x00],
            ),
            ("RUN_DIALOG", "Executar (Win+R)", [0x00, 0x08, 0x15, 0x00]),
            ("ZOOM_IN", "Ampliar (Ctrl+=)", [0x00, 0x01, 0x2e, 0x00]),
            ("ZOOM_OUT", "Reduzir (Ctrl+-)", [0x00, 0x01, 0x2d, 0x00]),
            (
                "DESKTOP",
                "Mostrar área de trabalho",
                [0x00, 0x08, 0x07, 0x00],
            ),
            ("SECURITY_SCREEN", "Ctrl+Alt+Del", [0x00, 0x05, 0x4c, 0x00]),
            ("UNDO", "Desfazer (Ctrl+Z)", [0x00, 0x01, 0x1d, 0x00]),
            ("SAVE", "Salvar (Ctrl+S)", [0x00, 0x01, 0x16, 0x00]),
            ("DISABLED", "Desativar tecla", [0x00, 0x00, 0x00, 0x00]),
            (
                "LOCK_WINDOWS",
                "Bloquear tecla Windows",
                [0x07, 0x00, 0x00, 0x01],
            ),
            (
                "LOCK_KEYBOARD",
                "Bloquear teclado",
                [0x07, 0x00, 0x00, 0x02],
            ),
            ("RESET", "Reset (F75)", [0x07, 0x00, 0x00, 0x04]),
        ],
    ),
    (
        "Combinações",
        &[("COPY", "Ctrl+C", [0x00, 0x01, 0x00, 0x06])],
    ),
];

fn physical_key_action(slot: usize) -> Option<[u8; 4]> {
    key_slot(slot).then(|| {
        std::array::from_fn(|index| {
            let offset = slot * 4 + index;
            DEFAULT_KEYMAP[offset / 14][5 + offset % 14]
        })
    })
}

pub fn combo_target(slot: usize) -> bool {
    matches!(physical_key_action(slot), Some([0, 0, 0, 1..=255]))
}

pub fn combo_parts(action: &str) -> Option<(u8, usize)> {
    let (mask, slot) = action.strip_prefix("combo:")?.split_once(':')?;
    let mask = mask.parse::<u8>().ok()?;
    let slot = slot.parse::<usize>().ok()?;
    ((1..=15).contains(&mask) && combo_target(slot)).then_some((mask, slot))
}

fn key_action(action: &str) -> Option<[u8; 4]> {
    if let Some((mask, slot)) = combo_parts(action) {
        let mut key = physical_key_action(slot)?;
        key[1] = mask;
        return Some(key);
    }
    if let Some(slot) = action.strip_prefix("key:") {
        return physical_key_action(slot.parse().ok()?);
    }
    match action {
        "F8" => physical_key_action(54),
        "F9" => physical_key_action(F9_SLOT),
        _ => REMAP_GROUPS
            .iter()
            .flat_map(|(_, group)| group.iter())
            .find_map(|&(key, _, bytes)| (key == action).then_some(bytes)),
    }
}

fn valid_remaps(remaps: &Value) -> bool {
    remaps.as_object().is_some_and(|layers| {
        layers.iter().all(|(layer, keys)| {
            LAYERS.contains(&layer.as_str())
                && keys.as_object().is_some_and(|keys| {
                    keys.iter().all(|(slot, action)| {
                        slot.parse::<usize>().is_ok_and(key_slot)
                            && action
                                .as_str()
                                .is_some_and(|action| key_action(action).is_some())
                    })
                })
        })
    })
}

pub fn defaults() -> Value {
    json!({
        "brightness": 3, "sleep": 5, "debounce": 2, "tap": 0,
        "effect": "fixed", "colourful": 0, "neon_speed": 4, "color": "FF0000",
        "f9": "F9", "fn1_f9": "original", "fn2_f9": "original", "tap_f9": "original",
        "f9_rgb": "000000", "f10_red": 0,
    })
}

pub fn field_value(field: &str, input: &str) -> Result<Value, String> {
    let input = input.trim();
    let choices: &[u8] = match field {
        "colourful" => &[0, 1],
        "brightness" => &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9],
        "sleep" => &[0, 1, 2, 3, 4, 5, 10, 15, 20],
        "debounce" => &[1, 2, 3, 4, 5],
        "tap" => {
            return match input.parse::<u8>() {
                Ok(value @ (0 | 10..=127)) => Ok(json!(value)),
                _ => Err("Escolha Desligado ou um valor de 10 a 127.".into()),
            };
        }
        "neon_speed" => &[0, 1, 2, 3, 4],
        "f10_red" => &[0, 255],
        "effect" if EFFECTS.iter().any(|&(key, _, _)| key == input) => {
            return Ok(json!(input));
        }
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
    if state
        .get("remaps")
        .is_some_and(|remaps| !valid_remaps(remaps))
    {
        return Err("Mapa local de teclas inválido.".into());
    }
    let effect = state["effect"].as_str().unwrap();
    let uses_colour_palette = supports_colourful(effect);
    if changed.contains(&"color") && !uses_colour_palette {
        return Err("Este efeito não permite escolher uma cor única.".into());
    }
    let effect_code = EFFECTS
        .iter()
        .find(|&&(key, _, _)| key == effect)
        .map(|&(_, _, code)| code)
        .ok_or("Efeito de iluminação inválido.")?;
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
                "colourful",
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
        reports.extend_from_slice(if !uses_colour_palette || !palette {
            &BASELINE[..11]
        } else {
            &BASELINE
        });
        reports[1][8] = number("debounce") - 1;
        reports[1][14] = u8::from(custom);
        reports[1][15] = effect_code;
        reports[2][13] = number("tap");
        reports[2][15] = number("sleep") * 2;
        if custom {
            reports[5][7] = number("brightness");
        } else if effect_code != 0 {
            // Each effect uses a brightness byte followed by a speed/colour byte.
            let offset = usize::from(effect_code) * 2;
            reports[5 + offset / 14][5 + offset % 14] = number("brightness");
        }
        if let Some(&(_, report, byte)) = SPEED_FIELDS
            .iter()
            .find(|&&(code, _, _)| code == effect_code)
        {
            reports[report][byte] = (reports[report][byte] & 0x0f) | (number("neon_speed") << 4);
        }
        if let Some(&(_, report, byte)) = COLOURFUL_FIELDS
            .iter()
            .find(|&&(code, _, _)| code == effect_code)
        {
            let colour_mode = if state["colourful"].as_u64() == Some(1) {
                0x07
            } else {
                0
            };
            reports[report][byte] = (reports[report][byte] & 0xf0) | colour_mode;
        }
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
        } else if palette && uses_colour_palette {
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
        if let Some(action) = state[layer].as_str().and_then(key_action) {
            keymap[0x11][7..11].copy_from_slice(&action);
        }
        if let Some(keys) = state["remaps"][layer].as_object() {
            for (slot, action) in keys {
                let slot = slot
                    .parse::<usize>()
                    .ok()
                    .filter(|&slot| key_slot(slot))
                    .ok_or("Tecla de remapeamento inválida.")?;
                let action = action
                    .as_str()
                    .and_then(key_action)
                    .ok_or("Ação de remapeamento inválida.")?;
                for (index, byte) in action.into_iter().enumerate() {
                    let offset = slot * 4 + index;
                    keymap[offset / 14][5 + offset % 14] = byte;
                }
            }
        }
        reports.extend_from_slice(&keymap);
    }
    reports.iter_mut().for_each(checksum);
    Ok(reports)
}

pub fn factory_reset() -> Result<(Value, Vec<Report>), String> {
    let mut state = defaults();
    let mut reports = build_reports(&state, LAYERS, false)?;
    let mut settings = BASELINE;
    settings[1][15] = 0x0b; // Neon Stream
    settings[5][8] = 0x47;
    settings.iter_mut().for_each(checksum);
    reports.extend_from_slice(&settings);

    state["effect"] = "neon".into();
    state["brightness"] = 9.into();
    state["colourful"] = 1.into();
    Ok((state, reports))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    Unknown,
    Sleeping,
    Awake,
}

fn event_payload(report: &[u8]) -> Option<&Report> {
    let report: &Report = report.get(..20)?.try_into().ok()?;
    let mut checked = *report;
    checksum(&mut checked);
    (checked == *report).then_some(report)
}

pub fn battery_event(report: &[u8]) -> Option<u8> {
    match *event_payload(report)? {
        [0x13, 0x0a, 1, 0, 4, 5, percent @ 0..=100, ..] => Some(percent),
        _ => None,
    }
}

pub fn power_event(report: &[u8]) -> Option<Power> {
    let [0x13, 0x0a, 1, 0, 4, 2, status, ..] = *event_payload(report)? else {
        return None;
    };
    match status {
        0 => Some(Power::Sleeping),
        1 => Some(Power::Awake),
        _ => None,
    }
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
type PowerSnapshot = Option<(std::ffi::CString, Power)>;

#[cfg(any(target_os = "windows", target_os = "linux"))]
#[derive(Clone, Default)]
pub struct PowerMonitor(std::sync::Arc<std::sync::Mutex<PowerSnapshot>>);

#[cfg(any(target_os = "windows", target_os = "linux"))]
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

    pub fn responded(&self, api: &hidapi::HidApi) -> Result<bool, String> {
        use std::time::{Duration, Instant};

        let has_receiver = api
            .device_list()
            .any(|device| device.vendor_id() == 0x3554 && device.product_id() == 0xfa09);
        if !has_receiver {
            return Ok(false);
        }
        let (info, length) = configuration_collection(api)?;
        if self.power(info.path()) == Power::Awake {
            return Ok(true);
        }
        let device = info.open_device(api).map_err(|error| error.to_string())?;
        let mut query = [0; 20];
        query[..3].copy_from_slice(&[0x13, 0x05, 1]);
        checksum(&mut query);
        #[cfg(target_os = "windows")]
        {
            let output = windows::open(info.path(), true)?;
            let mut buffer = vec![0; length];
            buffer[..query.len()].copy_from_slice(&query);
            windows::send(&output, &buffer).map_err(|error| error.to_string())?;
        }
        #[cfg(target_os = "linux")]
        {
            if device.write(&query).map_err(|error| error.to_string())? != length {
                return Err("Consulta de bateria enviada parcialmente.".into());
            }
        }

        let deadline = Instant::now() + Duration::from_millis(450);
        let mut response = [0; 256];
        while let Some(remaining) = deadline.checked_duration_since(Instant::now()) {
            let count = device
                .read_timeout(&mut response, remaining.as_millis().max(1) as i32)
                .map_err(|error| error.to_string())?;
            if count == 0 {
                break;
            }
            if battery_event(&response[..count]).is_some() {
                let mut state = self.0.lock().unwrap();
                if let Some((path, power)) = state.as_mut()
                    && path.as_c_str() == info.path()
                {
                    *power = Power::Awake;
                }
                return Ok(true);
            }
        }
        Ok(self.power(info.path()) == Power::Awake)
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

#[cfg(target_os = "linux")]
fn configuration_collection(api: &hidapi::HidApi) -> Result<(&hidapi::DeviceInfo, usize), String> {
    let mut interfaces = api.device_list().filter(|device| {
        device.vendor_id() == 0x3554
            && device.product_id() == 0xfa09
            && device.interface_number() == 1
            && device.usage_page() == 0xff02
            && device.usage() == 2
    });
    let info = interfaces
        .next()
        .ok_or("Conecte o dongle de 2,4 GHz do F75.")?;
    if interfaces.next().is_some() {
        return Err("Conecte apenas um dongle F75 por vez.".into());
    }
    Ok((info, std::mem::size_of::<Report>()))
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
pub fn run(
    state: Value,
    reports: Vec<Report>,
    monitor: PowerMonitor,
    already_awake: &std::sync::atomic::AtomicBool,
    on_wait: impl Fn(Power),
    on_ready: impl FnOnce(),
) -> Result<Value, String> {
    use std::{
        sync::atomic::Ordering,
        time::{Duration, Instant},
    };
    let path = state_path()?;
    let api = hidapi::HidApi::new().map_err(|error| error.to_string())?;
    let (info, length) = configuration_collection(&api)?;
    #[cfg(target_os = "windows")]
    let output = windows::open(info.path(), true)?;
    #[cfg(target_os = "linux")]
    let output = info.open_device(&api).map_err(|error| error.to_string())?;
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
        #[cfg(target_os = "windows")]
        let sent = windows::send(&output, &buffer).map_err(|error| error.to_string());
        #[cfg(target_os = "linux")]
        let sent = output
            .write(&buffer)
            .map_err(|error| error.to_string())
            .and_then(|count| {
                if count == buffer.len() {
                    Ok(())
                } else {
                    Err("Relatório enviado parcialmente.".into())
                }
            });
        sent.map_err(|error| {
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

#[cfg(any(target_os = "windows", target_os = "linux"))]
fn state_path() -> Result<std::path::PathBuf, String> {
    #[cfg(target_os = "windows")]
    let local: std::path::PathBuf = std::env::var_os("LOCALAPPDATA")
        .ok_or("LOCALAPPDATA indisponível.")?
        .into();
    #[cfg(target_os = "linux")]
    let local = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|value| !value.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| {
            std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
        })
        .ok_or("Diretório de configuração indisponível.")?;
    Ok(local.join("KittyHub").join("f75-settings.json"))
}

#[cfg(any(target_os = "windows", target_os = "linux"))]
pub fn load() -> Option<Value> {
    let path = state_path().ok()?;
    if path.with_extension("pending").exists() {
        return None;
    }
    let saved: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    let mut state = defaults();
    if saved.get("colourful").is_none() {
        if let Some(level) = saved["fixed_colourful"].as_u64() {
            state["colourful"] = field_value("colourful", &level.to_string()).ok()?;
        }
    }
    for (field, value) in saved.as_object()? {
        if field == "remaps" {
            if !valid_remaps(value) {
                return None;
            }
            state[field] = value.clone();
        } else if field == "key_colors" {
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
    if state["effect"] == "neon" {
        if let Some(level) = saved["neon_brightness"].as_u64() {
            state["brightness"] = field_value("brightness", &level.to_string()).ok()?;
        }
    }
    Some(state)
}

#[cfg(target_os = "windows")]
pub(crate) mod windows {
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
