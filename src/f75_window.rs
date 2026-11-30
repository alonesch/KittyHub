use super::{F75Field, F75Key, F75KeyRow, F75State, KittyHubWindow};
use kittyhub::f75;
use slint::{ComponentHandle, Model, ModelRc, VecModel};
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
const FIELDS: [(&str, &str, &[(&str, &str)]); 11] = [
    (
        "effect",
        "Efeito",
        &[
            ("fixed", "Cor fixa"),
            ("neon", "Neon"),
            ("custom", "Personalizado"),
        ],
    ),
    ("brightness", "Brilho", &[("3", "Baixo"), ("9", "Alto")]),
    ("color", "Cor fixa (RRGGBB)", &[]),
    (
        "neon_speed",
        "Velocidade",
        &[("1", "Lenta"), ("4", "Rápida")],
    ),
    (
        "sleep",
        "Suspender após",
        &[
            ("0", "Nunca"),
            ("1", "1 minuto"),
            ("4", "4 minutos"),
            ("5", "5 minutos"),
        ],
    ),
    (
        "debounce",
        "Filtro de duplo acionamento",
        &[("1", "Estágio 1"), ("2", "Estágio 2")],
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
];

pub fn register(ui: &KittyHubWindow) {
    let panel = ui.global::<F75State>();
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
            let fields = panel.get_fields();
            if let (Some(mut row), Some((_, _, options))) =
                (fields.row_data(index), FIELDS.get(index))
            {
                row.selected = options
                    .iter()
                    .position(|(_, label)| *label == value.as_str())
                    .unwrap_or(0) as i32;
                row.input = options
                    .iter()
                    .find(|(_, label)| *label == value.as_str())
                    .map_or(value.clone(), |(key, _)| (*key).into());
                if index == 2 {
                    panel.set_fixed_preview_color(preview_color(row.input.as_str()));
                }
                fields.set_row_data(index, row);
            }
        }
    });
    let weak = ui.as_weak();
    panel.on_apply(move || {
        if let Some(ui) = weak.upgrade() {
            let panel = ui.global::<F75State>();
            if let Err(error) = apply(
                &ui,
                monitor.clone(),
                Arc::clone(&already_awake),
                &palette.borrow(),
            ) {
                panel.set_status(error.into());
            }
        }
    });
    panel.set_available(true);
}

fn show_fields(ui: &KittyHubWindow, state: serde_json::Value) {
    ui.global::<F75State>()
        .set_fixed_preview_color(preview_color(state["color"].as_str().unwrap_or_default()));
    let fields: Vec<_> = FIELDS
        .iter()
        .map(|(name, label, options)| {
            let value = &state[name];
            F75Field {
                label: (*label).into(),
                options: ModelRc::new(VecModel::from(
                    options
                        .iter()
                        .map(|(_, label)| (*label).into())
                        .collect::<Vec<_>>(),
                )),
                selected: options
                    .iter()
                    .position(|(key, _)| {
                        value.as_str() == Some(*key)
                            || value
                                .as_u64()
                                .is_some_and(|number| key.parse::<u64>() == Ok(number))
                    })
                    .unwrap_or(0) as i32,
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
        if (field == "color" && state["effect"] != "fixed")
            || (field == "neon_speed" && state["effect"] != "neon")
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
    if state["effect"] == "custom" && f75::key_colors(&original) != *palette {
        state["key_colors"] = palette.clone();
        changes.push("key_colors");
    }
    if changes.is_empty() && !initialize {
        return Err("Nenhuma alteração para aplicar nesta configuração.".into());
    }
    already_awake.store(false, Ordering::Relaxed);
    panel.set_busy(true);
    panel.set_status("Verificando o estado do F75…".into());
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let progress = weak.clone();
        let result = f75::run(
            state,
            changes,
            initialize,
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
                    panel.set_status("Ajustes enviados. Configuração local salva.".into());
                }
                Err(error) => {
                    panel.set_has_settings(f75::load().is_some());
                    panel.set_initialize(false);
                    panel.set_status(error.into());
                }
            }
        });
    });
    Ok(())
}
