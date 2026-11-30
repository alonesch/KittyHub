use super::{
    F75Field, F75Key, F75KeyRow, F75PreviewSample, F75RemapGroup, F75State, KittyHubWindow,
};
use kittyhub::f75;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::{
    cell::RefCell,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

const ACTIONS: &[(&str, &str)] = &[
    ("original", "Original"),
    ("F8", "Enviar F8"),
    ("F9", "Enviar F9"),
    ("PLAY", "Reproduzir / pausar"),
    ("CLICK", "Clique esquerdo"),
    ("DESKTOP", "Mostrar área de trabalho"),
    ("COPY", "Copiar"),
];
const FIELDS: [(&str, &str, &[(&str, &str)]); 12] = [
    (
        "effect",
        "Efeito",
        &[
            ("fixed", "Cor fixa"),
            ("neon", "Neon"),
            ("custom", "Personalizado"),
        ],
    ),
    (
        "brightness",
        "Brilho",
        &[
            ("0", "0"),
            ("1", "1"),
            ("2", "2"),
            ("3", "3"),
            ("4", "4"),
            ("5", "5"),
            ("6", "6"),
            ("7", "7"),
            ("8", "8"),
            ("9", "9"),
        ],
    ),
    ("color", "Cor única (RRGGBB)", &[]),
    (
        "neon_speed",
        "Velocidade",
        &[("0", "0"), ("1", "1"), ("2", "2"), ("3", "3"), ("4", "4")],
    ),
    (
        "sleep",
        "Suspender após",
        &[
            ("0", "Nunca"),
            ("1", "1 minuto"),
            ("2", "2 minutos"),
            ("3", "3 minutos"),
            ("4", "4 minutos"),
            ("5", "5 minutos"),
            ("10", "10 minutos"),
            ("15", "15 minutos"),
            ("20", "20 minutos"),
        ],
    ),
    (
        "debounce",
        "Filtro de duplo acionamento",
        &[
            ("1", "Estágio 1"),
            ("2", "Estágio 2"),
            ("3", "Estágio 3"),
            ("4", "Estágio 4"),
            ("5", "Estágio 5"),
        ],
    ),
    (
        "tap",
        "Sensibilidade do Tap",
        &[
            ("0", "Desligado"),
            ("125", "125"),
            ("126", "126"),
            ("127", "127"),
        ],
    ),
    ("f9", "F9 · Camada padrão", ACTIONS),
    ("fn1_f9", "F9 · Camada FN1", ACTIONS),
    ("fn2_f9", "F9 · Camada FN2", ACTIONS),
    ("tap_f9", "F9 · Camada Tap", ACTIONS),
    ("colourful", "Multicolorido", &[]),
];

fn remap_group_actions(index: usize) -> impl Iterator<Item = (String, SharedString)> {
    (index == 0)
        .then_some(("original".into(), "Original".into()))
        .into_iter()
        .chain(
            f75::KEY_ROWS
                .iter()
                .filter(move |_| index == 0)
                .flat_map(|row| row.iter())
                .map(|&(slot, label)| (format!("key:{slot}"), label.into())),
        )
        .chain(
            f75::REMAP_GROUPS[index]
                .1
                .iter()
                .map(|&(key, label, _)| (key.into(), label.into())),
        )
}

fn remap_actions() -> impl Iterator<Item = (String, SharedString)> {
    (0..f75::REMAP_GROUPS.len()).flat_map(remap_group_actions)
}

const COMBO_INDEX_START: usize = 1024;

fn combo_keys() -> impl Iterator<Item = (usize, &'static str)> {
    f75::KEY_ROWS
        .iter()
        .flat_map(|row| row.iter().copied())
        .filter(|&(slot, _)| f75::combo_target(slot))
}

fn typed_combo_key(input: &str) -> Option<usize> {
    let input = if input == " " {
        "Espaço"
    } else {
        input.trim()
    };
    let input = input.to_lowercase();
    combo_keys().find_map(|(slot, label)| (label.to_lowercase() == input).then_some(slot))
}

fn combo_index(mask: u8, slot: usize) -> usize {
    COMBO_INDEX_START + usize::from(mask) * f75::REMAP_SLOTS + slot
}

fn combo_at(index: usize) -> Option<(u8, usize)> {
    let index = index.checked_sub(COMBO_INDEX_START)?;
    let mask = u8::try_from(index / f75::REMAP_SLOTS).ok()?;
    let slot = index % f75::REMAP_SLOTS;
    ((1..=15).contains(&mask) && f75::combo_target(slot)).then_some((mask, slot))
}

fn show_remap_choices(state: &mut serde_json::Value) {
    for layer in f75::LAYERS {
        if !state["remaps"][layer].is_object() {
            state["remaps"][layer] = serde_json::json!({});
        }
        let slot = f75::F9_SLOT.to_string();
        if state["remaps"][layer].get(&slot).is_some() {
            continue;
        }
        let action = match state[layer].as_str() {
            Some("F8") => "key:54",
            Some("F9") => "key:60",
            Some(action) if action != "original" => action,
            _ => continue,
        };
        state["remaps"][layer][slot] = action.into();
    }
}

fn show_remaps(panel: &F75State<'_>, state: &serde_json::Value) {
    let actions: Vec<_> = remap_actions().collect();
    let mut selected = vec![0; f75::REMAP_SLOTS * f75::LAYERS.len()];
    for (index, layer) in f75::LAYERS.iter().enumerate() {
        let rows = &mut selected[index * f75::REMAP_SLOTS..][..f75::REMAP_SLOTS];
        for &(slot, _) in f75::KEY_ROWS.iter().flat_map(|row| row.iter()) {
            let action = state["remaps"][layer][slot.to_string()]
                .as_str()
                .or_else(|| {
                    (slot == f75::F9_SLOT)
                        .then(|| state[layer].as_str())
                        .flatten()
                });
            let action = match action {
                Some("F8") => Some("key:54"),
                Some("F9") => Some("key:60"),
                other => other,
            };
            rows[slot] = actions
                .iter()
                .position(|(key, _)| Some(key.as_str()) == action)
                .or_else(|| {
                    let (mask, slot) = f75::combo_parts(action?)?;
                    Some(combo_index(mask, slot))
                })
                .unwrap_or_default() as i32;
        }
    }
    let mut first = 0;
    let groups = f75::REMAP_GROUPS
        .iter()
        .enumerate()
        .map(|(index, &(label, _))| {
            let labels = remap_group_actions(index)
                .map(|(_, label)| label)
                .collect::<Vec<_>>();
            let group = F75RemapGroup {
                label: label.into(),
                first,
                actions: ModelRc::new(VecModel::from(labels)),
            };
            first += group.actions.row_count() as i32;
            group
        })
        .collect::<Vec<_>>();
    panel.set_remap_groups(ModelRc::new(VecModel::from(groups)));
    panel.set_remap_actions(ModelRc::new(VecModel::from(
        actions
            .into_iter()
            .map(|(_, label)| label)
            .collect::<Vec<_>>(),
    )));
    panel.set_saved_remap_values(ModelRc::new(VecModel::from(selected.clone())));
    panel.set_remap_values(ModelRc::new(VecModel::from(selected)));
}

fn field_options(field: &str, options: &[(&str, &str)]) -> Vec<(SharedString, SharedString)> {
    if field == "effect" {
        return f75::EFFECTS
            .iter()
            .map(|&(key, label, _)| (key.into(), label.into()))
            .collect();
    }
    if field == "tap" {
        return std::iter::once(("0".into(), "Desligado".into()))
            .chain((10..=127).map(|level| {
                let value = SharedString::from(level.to_string());
                (value.clone(), value)
            }))
            .collect();
    }
    options
        .iter()
        .map(|&(key, label)| (key.into(), label.into()))
        .collect()
}

pub fn register(ui: &KittyHubWindow) -> f75::PowerMonitor {
    let panel = ui.global::<F75State>();
    {
        panel.on_valid_combo_key(|key| typed_combo_key(key.as_str()).is_some());
        panel.on_combo_label(|selected| {
            let Some((mask, slot)) = combo_at(selected as usize) else {
                return SharedString::default();
            };
            let mut names: Vec<_> = ["Ctrl", "Shift", "Alt", "Win"]
                .into_iter()
                .enumerate()
                .filter_map(|(bit, label)| (mask & (1 << bit) != 0).then_some(label))
                .collect();
            if let Some((_, label)) = combo_keys().find(|&(key, _)| key == slot) {
                names.push(label);
            }
            names.join("+").into()
        });
        let weak = ui.as_weak();
        panel.on_compose_remap(move |row, key, mask| {
            if let Some(ui) = weak.upgrade()
                && let Ok(mask) = u8::try_from(mask)
                && mask <= 15
                && let Some(slot) = typed_combo_key(key.as_str())
            {
                let action = if mask == 0 {
                    let key = format!("key:{slot}");
                    remap_actions().position(|(id, _)| id == key)
                } else {
                    Some(combo_index(mask, slot))
                };
                if let Some(action) = action {
                    ui.global::<F75State>()
                        .invoke_edit_remap(row, action as i32);
                }
            }
        });
    }
    panel.on_supports_colourful(|effect| f75::supports_colourful(effect.as_str()));
    panel.on_preview_light(preview_light);
    panel.on_supports_speed(|effect| f75::supports_speed(effect.as_str()));
    panel.on_color_parts(|value| {
        let color = preview_color(value.as_str());
        ModelRc::new(VecModel::from(
            [color.red(), color.green(), color.blue()]
                .into_iter()
                .map(|v| SharedString::from(v.to_string()))
                .collect::<Vec<_>>(),
        ))
    });
    panel.on_rgb_hex(|r, g, b| {
        format!(
            "{:02X}{:02X}{:02X}",
            r.clamp(0, 255),
            g.clamp(0, 255),
            b.clamp(0, 255)
        )
        .into()
    });
    panel.on_picker_hex(|hue, saturation, value| {
        let color = slint::Color::from_hsva(hue, saturation, value, 1.0);
        format!(
            "{:02X}{:02X}{:02X}",
            color.red(),
            color.green(),
            color.blue()
        )
        .into()
    });
    let weak = ui.as_weak();
    panel.on_edit_remap(move |row, action| {
        if let Some(ui) = weak.upgrade() {
            let panel = ui.global::<F75State>();
            if !panel.get_busy()
                && row >= 0
                && action >= 0
                && (row as usize) < panel.get_remap_values().row_count()
                && ((action as usize) < panel.get_remap_actions().row_count()
                    || combo_at(action as usize).is_some())
            {
                panel.get_remap_values().set_row_data(row as usize, action);
            }
        }
    });
    let monitor = f75::PowerMonitor::start();
    let already_awake = Arc::new(AtomicBool::new(false));
    let awake_button = Arc::clone(&already_awake);
    panel.on_already_awake(move || awake_button.store(true, Ordering::Relaxed));
    let saved = f75::load();
    panel.set_has_settings(saved.is_some());
    let state = saved.unwrap_or_else(f75::defaults);
    let palette = Rc::new(RefCell::new(f75::key_colors(&state)));
    show_fields(ui, state);
    show_palette(ui, &palette.borrow());
    let weak = ui.as_weak();
    let colors = Rc::clone(&palette);
    panel.on_select_key(move |slot| {
        if let Some(ui) = weak.upgrade() {
            let panel = ui.global::<F75State>();
            panel.set_selected_key(slot);
            show_selected_key(&ui, &colors.borrow());
        }
    });
    let weak = ui.as_weak();
    let colors = Rc::clone(&palette);
    panel.on_color_keys(move |all, input| {
        if let Some(ui) = weak.upgrade() {
            let panel = ui.global::<F75State>();
            let Ok(value) = f75::field_value("f9_rgb", input.as_str()) else {
                panel.set_status("Use seis dígitos RGB, como FF0000.".into());
                return;
            };
            let mut colors = colors.borrow_mut();
            if all {
                for (slot, _) in f75::KEY_ROWS.iter().flat_map(|row| row.iter()) {
                    colors[slot.to_string()] = value.clone();
                }
            } else {
                colors[panel.get_selected_key().to_string()] = value;
            }
            show_palette(&ui, &colors);
            panel.set_status("Paleta editada. Clique em Aplicar para enviar ao teclado.".into());
        }
    });
    if panel.get_has_settings() {
        panel.set_status("Configuração local salva. Ajuste os campos e clique em Aplicar.".into());
    } else {
        panel.set_status(
            "Sem configuração local. Confira os valores antes de aplicar a base inicial.".into(),
        );
    }
    let weak = ui.as_weak();
    panel.on_edit(move |index, value| {
        if let Some(ui) = weak.upgrade() {
            let panel = ui.global::<F75State>();
            let index = index as usize;
            let value = match (index, value.as_str()) {
                (1, "Baixo") => "3".into(),
                (1, "Alto") => "9".into(),
                _ => value,
            };
            let fields = panel.get_fields();
            if let (Some(mut row), Some((field, _, options))) =
                (fields.row_data(index), FIELDS.get(index))
            {
                let options = field_options(field, options);
                row.selected = options
                    .iter()
                    .position(|(_, label)| label == &value)
                    .unwrap_or(0) as i32;
                row.input = options
                    .iter()
                    .find(|(_, label)| label == &value)
                    .map_or(value, |(key, _)| key.clone());
                if index == 2 {
                    panel.set_fixed_preview_color(preview_color(row.input.as_str()));
                }
                fields.set_row_data(index, row);
            }
        }
    });
    {
        let weak = ui.as_weak();
        let colors = Rc::clone(&palette);
        panel.on_reset_palette(move || {
            if let Some(ui) = weak.upgrade() {
                let mut colors = colors.borrow_mut();
                *colors = f75::key_colors(&f75::defaults());
                show_palette(&ui, &colors);
            }
        });

        let weak = ui.as_weak();
        let monitor = monitor.clone();
        let already_awake = Arc::clone(&already_awake);
        panel.on_factory_reset(move || {
            if let Some(ui) = weak.upgrade() {
                let panel = ui.global::<F75State>();
                if panel.get_busy() {
                    return;
                }
                match f75::factory_reset() {
                    Ok((state, reports)) => send_settings(
                        &ui,
                        monitor.clone(),
                        Arc::clone(&already_awake),
                        state,
                        reports,
                        true,
                    ),
                    Err(error) => panel.set_status(error.into()),
                }
            }
        });
    }
    let weak = ui.as_weak();
    let apply_monitor = monitor.clone();
    panel.on_apply(move || {
        if let Some(ui) = weak.upgrade() {
            let panel = ui.global::<F75State>();
            if let Err(error) = apply(
                &ui,
                apply_monitor.clone(),
                Arc::clone(&already_awake),
                &palette.borrow(),
            ) {
                panel.set_status(error.into());
            }
        }
    });
    panel.set_available(true);
    monitor
}

fn show_fields(ui: &KittyHubWindow, state: serde_json::Value) {
    show_remaps(&ui.global::<F75State>(), &state);
    ui.global::<F75State>()
        .set_fixed_preview_color(preview_color(state["color"].as_str().unwrap_or_default()));
    let fields: Vec<_> = FIELDS
        .iter()
        .map(|(name, label, options)| {
            let value = &state[name];
            let options = field_options(name, options);
            F75Field {
                label: (*label).into(),
                options: ModelRc::new(VecModel::from(
                    options
                        .iter()
                        .map(|(_, label)| label.clone())
                        .collect::<Vec<_>>(),
                )),
                selected: options
                    .iter()
                    .position(|(key, _)| {
                        value.as_str() == Some(key.as_str())
                            || value
                                .as_u64()
                                .is_some_and(|number| key.parse::<u64>() == Ok(number))
                    })
                    .map_or(-1, |index| index as i32),
                input: value
                    .as_str()
                    .map(str::to_owned)
                    .unwrap_or_else(|| value.to_string())
                    .into(),
            }
        })
        .collect();
    ui.global::<F75State>()
        .set_fields(ModelRc::from(Rc::new(VecModel::from(fields))));
}

fn palette_color(palette: &serde_json::Value, slot: i32) -> &str {
    palette[slot.to_string()].as_str().unwrap_or("000000")
}

fn preview_light(sample: F75PreviewSample) -> slint::Color {
    let row = sample.row as f32;
    let col = sample.column as f32;
    let effect = sample.effect.as_str();
    let period = if effect == "blossoming" {
        1450.0
    } else {
        1900.0 - sample.speed.clamp(0.0, 4.0) * 300.0
    };
    let phase = sample.tick / period;
    let x = (col - 7.0) / 2.2;
    let y = row - 2.5;
    let radius = x.hypot(y);
    let angle = y.atan2(x);
    let base_hue = col * 17.0 + row * 24.0 + phase * 95.0;
    let (intensity, hue) = match effect {
        "respire" => (0.12 + 0.88 * (0.5 - 0.5 * (phase * 1.9).cos()), base_hue),
        "flash_away" => (
            (1.0 - (col - phase * 15.0 + row * 0.65).rem_euclid(20.0) / 3.2).max(0.03),
            base_hue,
        ),
        "raindrops" => {
            let trail = (phase * 5.0 + col * 2.41 - row).rem_euclid(8.0);
            ((1.0 - trail / 2.8).max(0.025), 185.0 + col * 8.0)
        }
        "stars_twinkle" => {
            let spark =
                (phase * 1.3 + (sample.position as f32 * 73.19).sin() * 7.0).rem_euclid(1.0);
            (
                0.035 + 0.965 * (1.0 - (spark - 0.12).abs() / 0.14).max(0.0).powi(2),
                base_hue,
            )
        }
        "retro_snake" => {
            let row_keys = f75::KEY_ROWS
                .get(sample.row as usize)
                .map_or(0, |keys| keys.len()) as f32;
            let route = if sample.row % 2 == 0 {
                sample.position as f32
            } else {
                sample.position as f32 - 2.0 * col + row_keys - 1.0
            };
            let tail = (phase * 15.0 + 25.0 - route).rem_euclid(80.0);
            (
                if tail < 9.0 { 1.0 - tail / 10.0 } else { 0.035 },
                112.0 + tail * 13.0,
            )
        }
        "neon" => (
            0.38 + 0.62 * (0.5 + 0.5 * (col * 0.43 - phase * 3.4).cos()),
            214.0 + 75.0 * (col * 0.31 - phase * 2.2).sin(),
        ),
        "reaction" => {
            let amount = if sample.row == sample.pulse_row && sample.column == sample.pulse_column {
                (1.0 - sample.age / 850.0).max(0.035)
            } else {
                0.035
            };
            (amount, base_hue)
        }
        "ripples_shining" => {
            let distance =
                ((col - sample.pulse_column as f32) / 1.6).hypot(row - sample.pulse_row as f32);
            let amount = if sample.pulse_row >= 0 && sample.age < 1050.0 {
                ((1.0 - (distance - sample.age / 125.0).abs() / 1.25).max(0.0)
                    * (1.0 - sample.age / 1100.0))
                    .max(0.035)
            } else {
                0.035
            };
            (amount, base_hue)
        }
        "sine_wave" => {
            let wave = 2.5 + 2.15 * (col * 0.51 - phase * 3.0).sin();
            (
                0.06 + 0.94 * (1.0 - (row - wave).abs() / 1.65).max(0.0),
                base_hue,
            )
        }
        "rotating_windmill" => {
            let rotor = angle - phase * 2.5;
            (
                0.1 + 0.9 * (rotor * 4.0).cos().max(0.0).powi(3),
                48.0 + 150.0 * (rotor / std::f32::consts::TAU).rem_euclid(1.0),
            )
        }
        "colorful_waterfall" => (
            0.24 + 0.76 * (0.5 + 0.5 * (row * 1.42 - phase * 4.0).sin()),
            row * 55.0 - phase * 200.0 + 190.0,
        ),
        "blossoming" => {
            let petals = 0.74 + 0.26 * (angle * 5.0).cos();
            let growth = (phase * 0.58 + 0.32).rem_euclid(1.0) * 6.5;
            (
                0.09 + 0.91 * (1.0 - (radius - growth * petals).abs() / 1.65).max(0.0),
                318.0 + radius * 15.0,
            )
        }
        "fixed" => (1.0, col * 17.0 + row * 24.0),
        _ => (1.0, base_hue),
    };
    let color = if sample.colourful || !f75::supports_colourful(effect) {
        slint::Color::from_hsva(hue.rem_euclid(360.0), 0.70, 0.84, 1.0)
    } else {
        sample.color_value
    };
    let scale = (sample.brightness / 9.0 * intensity).clamp(0.0, 1.0);
    slint::Color::from_rgb_u8(
        (f32::from(color.red()) * scale) as u8,
        (f32::from(color.green()) * scale) as u8,
        (f32::from(color.blue()) * scale) as u8,
    )
}

fn preview_color(input: &str) -> slint::Color {
    let input = input.trim().trim_start_matches('#');
    let rgb = if input.len() == 6 {
        u32::from_str_radix(input, 16).unwrap_or_default()
    } else {
        0
    };
    slint::Color::from_rgb_u8((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

fn show_selected_key(ui: &KittyHubWindow, palette: &serde_json::Value) {
    let panel = ui.global::<F75State>();
    let slot = panel.get_selected_key();
    let label = f75::KEY_ROWS
        .iter()
        .flat_map(|row| row.iter())
        .find_map(|&(key, label)| (key as i32 == slot).then_some(label));
    let color = palette_color(palette, slot);
    panel.set_selected_key_label(label.unwrap_or_default().into());
    panel.set_selected_preview_color(preview_color(color));
    panel.set_key_color(color.into());
}

fn show_palette(ui: &KittyHubWindow, palette: &serde_json::Value) {
    let rows: Vec<_> = f75::KEY_ROWS
        .iter()
        .map(|row| {
            let keys: Vec<_> = row
                .iter()
                .map(|(slot, label)| F75Key {
                    slot: *slot as i32,
                    label: (*label).into(),
                    color: preview_color(palette_color(palette, *slot as i32)),
                })
                .collect();
            F75KeyRow {
                keys: ModelRc::new(VecModel::from(keys)),
            }
        })
        .collect();
    ui.global::<F75State>()
        .set_key_rows(ModelRc::new(VecModel::from(rows)));
    show_selected_key(ui, palette);
}

fn apply(
    ui: &KittyHubWindow,
    monitor: f75::PowerMonitor,
    already_awake: Arc<AtomicBool>,
    palette: &serde_json::Value,
) -> Result<(), String> {
    let panel = ui.global::<F75State>();
    if panel.get_busy() {
        return Ok(());
    }
    let saved = f75::load();
    if saved.is_none() && !panel.get_initialize() {
        panel.set_has_settings(false);
        return Err(
            "Sem configuração local válida. Confira os campos e confirme a base inicial.".into(),
        );
    }
    let initialize = saved.is_none();
    let original = saved.unwrap_or_else(f75::defaults);
    let mut state = original.clone();
    let mut changes = Vec::new();
    for ((field, label, _), row) in FIELDS.into_iter().zip(panel.get_fields().iter()) {
        if f75::LAYERS.contains(&field) {
            continue;
        }
        let effect = state["effect"].as_str().unwrap_or_default();
        if (field == "brightness" && effect == "off")
            || (field == "color" && !f75::supports_colourful(effect))
            || (field == "neon_speed" && !f75::supports_speed(effect))
        {
            continue;
        }
        let value = f75::field_value(field, row.input.as_str())
            .map_err(|error| format!("{label}: {error}"))?;
        if state[field] != value {
            state[field] = value;
            changes.push(field);
        }
    }
    {
        let actions: Vec<_> = remap_actions().collect();
        let model = panel.get_remap_values();
        let mut previous = original.clone();
        show_remap_choices(&mut previous);
        for (layer_index, &layer) in f75::LAYERS.iter().enumerate() {
            let mut keys = serde_json::Map::new();
            for &(slot, _) in f75::KEY_ROWS.iter().flat_map(|row| row.iter()) {
                let row = layer_index * f75::REMAP_SLOTS + slot;
                let selected = model.row_data(row).unwrap_or_default() as usize;
                if let Some((mask, target)) = combo_at(selected) {
                    keys.insert(slot.to_string(), format!("combo:{mask}:{target}").into());
                } else if let Some((action, _)) = actions.get(selected) {
                    if action != "original" {
                        keys.insert(slot.to_string(), action.as_str().into());
                    }
                }
            }
            let keys = serde_json::Value::Object(keys);
            if previous["remaps"][layer] != keys {
                state["remaps"][layer] = keys;
                state[layer] = "original".into();
                changes.push(layer);
            }
        }
    }
    if state["effect"] == "custom" && f75::key_colors(&original) != *palette {
        state["key_colors"] = palette.clone();
        changes.push("key_colors");
    }
    if changes.is_empty() && !initialize {
        return Err("Nenhuma alteração para aplicar nesta configuração.".into());
    }
    let reports = f75::build_reports(&state, &changes, initialize)?;
    send_settings(ui, monitor, already_awake, state, reports, false);
    Ok(())
}

fn send_settings(
    ui: &KittyHubWindow,
    monitor: f75::PowerMonitor,
    already_awake: Arc<AtomicBool>,
    state: serde_json::Value,
    reports: Vec<[u8; 20]>,
    factory_reset: bool,
) {
    let panel = ui.global::<F75State>();
    already_awake.store(false, Ordering::Relaxed);
    panel.set_busy(true);
    panel.set_status("Verificando o estado do F75…".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let progress = weak.clone();
        let result = f75::run(
            state,
            reports,
            monitor,
            &already_awake,
            |power| {
                let _ = progress.upgrade_in_event_loop(move |ui| {
                    let panel = ui.global::<F75State>();
                    panel.set_can_confirm_awake(power == f75::Power::Unknown);
                    panel.set_status(if power == f75::Power::Sleeping {
                        "Ajustes pendentes. Serão enviados quando você voltar a usar o F75.".into()
                    } else {
                        "Aguardando atividade do F75. Se ele já estiver acordado, confirme abaixo."
                            .into()
                    });
                });
            },
            || {
                let _ = progress.upgrade_in_event_loop(|ui| {
                    let panel = ui.global::<F75State>();
                    panel.set_can_confirm_awake(false);
                    panel.set_status("Enviando ajustes ao F75…".into());
                });
            },
        );
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let panel = ui.global::<F75State>();
            panel.set_busy(false);
            panel.set_can_confirm_awake(false);
            match result {
                Ok(state) => {
                    show_fields(&ui, state);
                    panel.set_has_settings(true);
                    panel.set_initialize(false);
                    if factory_reset {
                        panel.invoke_reset_palette();
                        panel.set_status(
                            "Padrões de fábrica enviados. Configuração local atualizada.".into(),
                        );
                    } else {
                        panel.set_status("Ajustes enviados. Configuração local salva.".into());
                    }
                }
                Err(error) => {
                    panel.set_has_settings(f75::load().is_some());
                    panel.set_initialize(false);
                    panel.set_status(error.into());
                }
            }
        });
    });
}
