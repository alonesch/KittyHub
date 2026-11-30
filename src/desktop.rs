use kittyhub::discovery::{Device, Discovery};
use kittyhub::v6::{BatteryReceiver, Mouse, PollingRate, Profile, TimingChanges};
use slint::{
    ComponentHandle, LogicalSize, Model, ModelRc, Timer, TimerMode, VecModel,
    winit_030::WinitWindowAccessor,
};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

slint::include_modules!();
#[cfg(any(target_os = "windows", target_os = "linux"))]
#[path = "f75_window.rs"]
mod f75_window;

const DISCONNECTED: &str = "Conecte o dongle de 2,4 GHz do V6.";

#[derive(Default)]
struct Changes {
    stage: Option<u8>,
    dpi: Vec<(u8, u16)>,
    polling: Option<PollingRate>,
    angle: Option<bool>,
    ripple: Option<bool>,
    timing: TimingChanges,
}

impl Changes {
    fn from_window(ui: &KittyHubWindow) -> Result<Self, String> {
        let stage = ui.get_selected_stage();
        let polling = ui.get_selected_polling();
        let mut dpi = Vec::new();
        for row in ui
            .get_stages()
            .iter()
            .filter(|row| row.input != row.original)
        {
            let value =
                row.input.trim().parse::<u16>().map_err(|_| {
                    format!("Digite um número de DPI para o estágio {}.", row.number)
                })?;
            dpi.push((row.number as u8, value));
        }
        let angle = ui.get_selected_angle();
        let ripple = ui.get_selected_ripple();
        let key = ui.get_input_key();
        let sleep = ui.get_input_sleep();
        let deep = ui.get_input_deep_sleep();
        let timing = TimingChanges {
            key_ms: (key != ui.get_current_key())
                .then(|| {
                    key.trim()
                        .parse()
                        .map_err(|_| "Digite um tempo de resposta em ms.".to_owned())
                })
                .transpose()?,
            sleep_half_minutes: (sleep != ui.get_current_sleep())
                .then(|| match sleep.trim() {
                    "0,5" | "0.5" => Ok(1),
                    "1" => Ok(2),
                    "5" => Ok(10),
                    _ => Err("Sleep: use 0,5, 1 ou 5 min nesta versão.".to_owned()),
                })
                .transpose()?,
            deep_sleep_minutes: (deep != ui.get_current_deep_sleep())
                .then(|| {
                    deep.trim()
                        .parse()
                        .map_err(|_| "Digite um tempo de Deep Sleep em minutos.".to_owned())
                })
                .transpose()?,
        };
        timing.validate()?;
        Ok(Self {
            timing,
            angle: (angle != ui.get_current_angle()).then_some(angle),
            ripple: (ripple != ui.get_current_ripple()).then_some(ripple),
            stage: (stage != ui.get_active_stage()).then_some(stage as u8),
            dpi,
            polling: if polling != ui.get_current_polling() {
                u16::try_from(polling).ok().and_then(PollingRate::from_hz)
            } else {
                None
            },
        })
    }

    fn apply(self, mouse: &Mouse) -> Result<Profile, String> {
        let mut confirmed = None;
        if self.stage.is_some()
            || !self.dpi.is_empty()
            || self.angle.is_some()
            || self.ripple.is_some()
        {
            confirmed = Some(mouse.apply_config(self.stage, &self.dpi, self.angle, self.ripple)?);
        }
        if let Some(rate) = self.polling {
            confirmed = Some(mouse.set_polling(rate)?);
        }
        if !self.timing.is_empty() {
            confirmed = Some(mouse.apply_timing(self.timing)?);
        }
        match confirmed {
            Some(profile) => Ok(profile),
            None => mouse.read_profile(),
        }
    }
}

fn register_preferences(ui: &KittyHubWindow) {
    let config = if cfg!(target_os = "windows") {
        std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from)
    } else {
        std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| {
                std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config"))
            })
    };
    let Some(path) = config.map(|dir| dir.join("KittyHub").join("help-enabled")) else {
        return;
    };
    let settings = ui.global::<AppUi>();
    settings.set_show_help(std::fs::read_to_string(&path).is_ok_and(|value| value == "true"));
    settings.on_save_help(move |enabled| {
        if let Some(dir) = path.parent() {
            if let Err(error) = std::fs::create_dir_all(dir)
                .and_then(|()| std::fs::write(&path, enabled.to_string()))
            {
                eprintln!("Falha ao salvar preferência de ajuda: {error}");
            }
        }
    });
}

pub fn run(bench: bool) -> Result<(), slint::PlatformError> {
    let ui = KittyHubWindow::new()?;
    ui.set_bench(bench);
    if !bench {
        register_preferences(&ui);
    }
    ui.on_close_window(|| {
        let _ = slint::quit_event_loop();
    });
    let weak = ui.as_weak();
    ui.on_minimize_window(move || {
        if let Some(ui) = weak.upgrade() {
            ui.window().set_minimized(true);
        }
    });
    let weak = ui.as_weak();
    ui.on_maximize_window(move || {
        if let Some(ui) = weak.upgrade() {
            let window = ui.window();
            window.set_maximized(!window.is_maximized());
        }
    });
    let spinner = Timer::default();
    if !bench {
        let weak = ui.as_weak();
        let started = Instant::now();
        spinner.start(TimerMode::Repeated, Duration::from_millis(33), move || {
            if let Some(ui) = weak.upgrade()
                && !ui.get_v6_present()
                && !ui.get_f75_present()
                && !ui.get_g304_present()
                && !ui.window().is_minimized()
            {
                ui.set_scan_angle((started.elapsed().as_secs_f32() * 200.0) % 360.0);
            }
        });
    }
    let discovery_timer = Timer::default();
    if !bench {
        let state = Rc::new(RefCell::new(Discovery::default()));
        poll_devices(&ui, &mut state.borrow_mut());
        let weak = ui.as_weak();
        discovery_timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            if let Some(ui) = weak.upgrade() {
                let was_present = ui.get_v6_present();
                poll_devices(&ui, &mut state.borrow_mut());
                if !was_present && ui.get_v6_present() {
                    request(&ui, None);
                }
            }
        });
    }
    #[cfg(any(target_os = "windows", target_os = "linux"))]
    let f75_monitor = f75_window::register(&ui);
    let apply_worker = register_device_scan(&ui, move |api| {
        #[cfg(any(target_os = "windows", target_os = "linux"))]
        return f75_monitor.responded(api);
        #[cfg(not(any(target_os = "windows", target_os = "linux")))]
        {
            let _ = api;
            Ok(false)
        }
    });
    ui.set_polling_options(ModelRc::from(Rc::new(VecModel::from(
        PollingRate::SUPPORTED_HZ.map(i32::from).to_vec(),
    ))));
    let weak = ui.as_weak();
    ui.on_refresh(move || {
        if let Some(ui) = weak.upgrade()
            && (!bench || (!ui.get_g304_busy() && !ui.get_bench_scanning()))
        {
            request(&ui, None);
        }
    });
    let weak = ui.as_weak();
    ui.on_choose_dpi(move |row, value| {
        if let Some(ui) = weak.upgrade() {
            let model = ui.get_stages();
            if let Ok(index) = usize::try_from(row) {
                if let Some(mut stage) = model.row_data(index) {
                    stage.input = value;
                    model.set_row_data(index, stage);
                    ui.set_dpi_edited(model.iter().any(|stage| stage.input != stage.original));
                }
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_apply_changes(move || {
        if let Some(ui) = weak.upgrade()
            && (!bench || (!ui.get_g304_busy() && !ui.get_bench_scanning()))
        {
            match Changes::from_window(&ui) {
                Ok(changes) => request(&ui, Some(changes)),
                Err(error) => ui.set_status(error.into()),
            }
        }
    });

    let reconnect = Timer::default();
    let weak = ui.as_weak();
    reconnect.start(TimerMode::Repeated, Duration::from_secs(3), move || {
        if let Some(ui) = weak.upgrade() {
            if !bench && ui.get_status() == DISCONNECTED {
                request(&ui, None);
            }
        }
    });
    if bench {
        watch_battery(&ui);
        let result = ui.run();
        if let Some(worker) = apply_worker.borrow_mut().take() {
            let _ = worker.join();
        }
        return result;
    }
    request(&ui, None);
    watch_battery(&ui);

    ui.window().set_size(LogicalSize::new(1200.0, 740.0));
    ui.show()?;
    let weak = ui.as_weak();
    let _ = slint::spawn_local(async move {
        let Some(ui) = weak.upgrade() else { return };
        let Ok(window) = ui.window().winit_window().await else {
            return;
        };
        let Some(monitor) = window
            .current_monitor()
            .or_else(|| window.primary_monitor())
        else {
            return;
        };
        let display = monitor.size().to_logical::<f32>(monitor.scale_factor());
        ui.window().set_size(LogicalSize::new(
            (display.width * 0.90).clamp(640.0, 1200.0),
            (display.height * 0.88).clamp(420.0, 740.0),
        ));
    });
    let result = slint::run_event_loop();
    if let Some(worker) = apply_worker.borrow_mut().take() {
        let _ = worker.join();
    }
    result
}

struct G304Changes {
    dpi: Option<u16>,
    hz: Option<u16>,
    onboard: bool,
    stages: Vec<(usize, u16)>,
}

fn register_device_scan(
    ui: &KittyHubWindow,
    f75_responded: impl Fn(&hidapi::HidApi) -> Result<bool, String> + Clone + Send + 'static,
) -> Rc<RefCell<Option<std::thread::JoinHandle<()>>>> {
    let weak = ui.as_weak();
    let weak_scan = weak.clone();
    let manual_probe = f75_responded.clone();
    ui.on_bench_scan(move || {
        if let Some(ui) = weak_scan.upgrade()
            && can_scan_bench(&ui)
        {
            scan_bench(&ui, None, manual_probe.clone());
        }
    });
    let worker = Rc::new(RefCell::new(None::<std::thread::JoinHandle<()>>));
    let apply_worker = worker.clone();
    let apply_probe = f75_responded.clone();
    ui.on_g304_apply(move |input, rate, onboard, stage_index| {
        let Some(ui) = weak.upgrade() else { return };
        if !can_scan_bench(&ui) {
            return;
        }
        let edit_dpi = if onboard {
            stage_index >= 0
        } else {
            input.trim() != ui.get_g304_dpi().to_string()
        };
        let value = if edit_dpi {
            let Some(dpi) = input
                .trim()
                .parse::<u16>()
                .ok()
                .and_then(|dpi| kittyhub::g304::validate_dpi(dpi).ok())
            else {
                ui.set_g304_message("Escolha um DPI de 200 a 12.000, em passos de 50.".into());
                return;
            };
            Some(dpi)
        } else {
            None
        };
        let stages = if !onboard {
            Vec::new()
        } else if ui.get_bench() {
            value
                .map(|dpi| (stage_index as usize, dpi))
                .into_iter()
                .collect()
        } else {
            ui.get_g304_public_stages()
                .iter()
                .filter(|stage| stage.dpi != stage.original)
                .map(|stage| (stage.index as usize, stage.dpi as u16))
                .collect()
        };
        let dpi = value.filter(|_| !onboard);
        let hz = u16::try_from(rate).ok().filter(|&rate| rate != 0);
        if let Some(previous) = apply_worker.borrow_mut().take() {
            let _ = previous.join();
        }
        ui.set_g304_message("Aplicando ajustes…".into());
        *apply_worker.borrow_mut() = Some(scan_bench(
            &ui,
            Some(G304Changes {
                dpi,
                hz,
                onboard,
                stages,
            }),
            apply_probe.clone(),
        ));
    });
    let weak = ui.as_weak();
    ui.on_g304_choose_stage(move |row, dpi| {
        if let Some(ui) = weak.upgrade() {
            let model = ui.get_g304_public_stages();
            if let Some(mut stage) = model.row_data(row as usize) {
                stage.dpi = dpi;
                model.set_row_data(row as usize, stage);
                ui.set_g304_stages_edited(model.iter().any(|stage| stage.dpi != stage.original));
            }
        }
    });
    if ui.get_bench() {
        scan_bench(ui, None, f75_responded);
    }
    worker
}

fn can_scan_bench(ui: &KittyHubWindow) -> bool {
    !ui.get_bench_scanning()
        && !ui.get_g304_busy()
        && !ui.get_busy()
        && !ui.global::<F75State>().get_busy()
}

fn scan_bench(
    ui: &KittyHubWindow,
    changes: Option<G304Changes>,
    f75_responded: impl FnOnce(&hidapi::HidApi) -> Result<bool, String> + Send + 'static,
) -> std::thread::JoinHandle<()> {
    ui.set_g304_busy(changes.is_some());
    ui.set_bench_scanning(true);
    let weak = ui.as_weak();
    let bench = ui.get_bench();
    // The completion runs on the event loop. The UI busy flag is also used to
    // serialize scans and writes, so no device request can queue behind another.
    std::thread::spawn(move || {
        let applying = changes.is_some();
        let result = hidapi::HidApi::new().map(|api| {
            let (status, message) = match kittyhub::g304::Mouse::connect(&api) {
                Ok(Some(mouse)) => {
                    let message = changes.map(|changes| {
                        match mouse.apply(changes.dpi, changes.hz, changes.onboard, &changes.stages)
                        {
                            Ok(())
                                if changes.onboard
                                    && (!changes.stages.is_empty() || changes.hz.is_some()) =>
                            {
                                "Ajustes confirmados no Slot 1.".into()
                            }
                            Ok(()) => "Ajustes confirmados pelo G304.".into(),
                            Err(error) => error,
                        }
                    });
                    match mouse.read() {
                        Ok(status) => (Some(status), message),
                        Err(error) => (None, Some(error)),
                    }
                }
                Ok(None) => (None, applying.then(|| "O G304 foi desconectado.".into())),
                Err(error) => (None, Some(format!("Receptor Logitech: {error}"))),
            };
            let other_devices = (bench && !applying).then(|| {
                let v6 = Mouse::connect()
                    .ok()
                    .flatten()
                    .and_then(|mouse| mouse.read_profile().ok());
                (v6, f75_responded(&api))
            });
            (other_devices, status, message)
        });
        let _ = weak.upgrade_in_event_loop(move |ui| {
            ui.set_g304_busy(false);
            let Ok((other_devices, status, message)) = result else {
                ui.set_g304_message("Falha ao enumerar dispositivos HID.".into());
                ui.set_bench_scanning(false);
                return;
            };
            if let Some((v6, f75)) = other_devices {
                let was_v6 = ui.get_v6_present();
                ui.set_v6_present(v6.is_some());
                if let Some(profile) = v6 {
                    if !was_v6 {
                        show_profile(&ui, Some(profile));
                        ui.set_status("V6 conectado via dongle.".into());
                    }
                } else if was_v6 {
                    show_profile(&ui, None);
                }
                match f75 {
                    Ok(present) => {
                        ui.set_f75_present(present);
                        ui.set_bench_f75_message("".into());
                    }
                    Err(error) => {
                        ui.set_f75_present(false);
                        ui.set_bench_f75_message(format!("F75: {error}").into());
                    }
                }
            }
            let was_g304 = ui.get_g304_present();
            if !applying && (bench || !was_g304 || !ui.get_g304_receiver()) {
                ui.set_g304_present(status.is_some() && (bench || ui.get_g304_receiver()));
            }
            if let Some(status) = status {
                ui.set_g304_name(status.name.into());
                ui.set_g304_dpi(i32::from(status.dpi));
                ui.set_g304_battery(status.battery.map_or(-1, i32::from));
                ui.set_g304_polling(status.polling_hz.map_or(0, i32::from));
                ui.set_g304_host_dpi(i32::from(status.dpi));
                ui.set_g304_has_125(status.polling_options.contains(&125));
                ui.set_g304_has_250(status.polling_options.contains(&250));
                ui.set_g304_has_500(status.polling_options.contains(&500));
                ui.set_g304_has_1000(status.polling_options.contains(&1000));
                let rates = status.polling_options.into_iter().map(i32::from);
                if !ui.get_g304_rates().iter().eq(rates.clone()) {
                    ui.set_g304_rates(ModelRc::from(Rc::new(VecModel::from(
                        rates.collect::<Vec<_>>(),
                    ))));
                }
                ui.set_g304_mode_known(status.onboard.is_some());
                if let Some(onboard) = status.onboard {
                    ui.set_g304_onboard(onboard);
                    ui.set_g304_current_onboard(onboard);
                }
                ui.set_g304_stages(ModelRc::from(Rc::new(VecModel::from(
                    status.stages.map(i32::from).to_vec(),
                ))));
                let mut rows: Vec<_> = status
                    .stages
                    .into_iter()
                    .enumerate()
                    .filter(|&(_, dpi)| kittyhub::g304::validate_dpi(dpi).is_ok())
                    .map(|(index, dpi)| G304StageRow {
                        index: index as i32,
                        dpi: i32::from(dpi),
                        original: i32::from(dpi),
                    })
                    .collect();
                rows.sort_by_key(|stage| stage.dpi);
                ui.set_g304_public_stages(ModelRc::from(Rc::new(VecModel::from(rows))));
                ui.set_g304_stages_edited(false);
                ui.set_g304_selected_stage(-1);
                ui.set_g304_selected_rate(0);
                ui.set_g304_firmware(status.firmware.join(" · ").into());
                if !bench || !was_g304 || applying {
                    ui.set_g304_input(status.dpi.to_string().into());
                }
            }
            if let Some(message) = message {
                ui.set_g304_message(message.into());
            } else if !was_g304 || !ui.get_g304_present() {
                ui.set_g304_message("".into());
            }
            ui.set_bench_scanning(false);
        });
    })
}

fn poll_devices(ui: &KittyHubWindow, state: &mut Discovery) {
    let Ok(api) = hidapi::HidApi::new() else {
        return;
    };
    state.update(
        api.device_list()
            .map(|info| (info.vendor_id(), info.product_id())),
        cfg!(any(target_os = "windows", target_os = "linux")),
    );
    ui.set_v6_present(state.contains(Device::V6));
    ui.set_f75_present(state.contains(Device::F75));
    let receiver = api
        .device_list()
        .any(|info| (info.vendor_id(), info.product_id()) == (0x046d, 0xc53f));
    ui.set_g304_receiver(receiver);
    if !receiver {
        ui.set_g304_present(false);
    } else if !ui.get_g304_present() {
        ui.invoke_bench_scan();
    }
}

fn watch_battery(ui: &KittyHubWindow) {
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let mut receiver = None;
        let mut last = None;
        let mut displayed = String::new();
        loop {
            if receiver.is_none() {
                receiver = BatteryReceiver::connect().ok().flatten();
            }
            if let Some(device) = &receiver {
                match device.read() {
                    Ok(Some(battery)) => last = Some((battery, Instant::now())),
                    Ok(None) => {}
                    Err(_) => {
                        receiver = None;
                        last = None;
                    }
                }
            }
            let label = match last {
                Some((battery, seen)) if receiver.is_some() && battery.charging => {
                    if seen.elapsed() <= Duration::from_secs(8) {
                        format!("Bateria: {}% · carregando", battery.percentage)
                    } else if battery.percentage == 100 {
                        "Bateria: 100% · totalmente carregado".to_owned()
                    } else {
                        format!("Bateria: {}%", battery.percentage)
                    }
                }
                Some((battery, _)) => format!("Bateria: {}%", battery.percentage),
                None => "Bateria: aguardando leitura".to_owned(),
            };
            if displayed != label {
                displayed = label.clone();
                if weak
                    .upgrade_in_event_loop(move |ui| {
                        ui.set_battery_value(
                            label.strip_prefix("Bateria: ").unwrap_or(&label).into(),
                        );
                        ui.set_battery_status(label.into());
                    })
                    .is_err()
                {
                    break;
                }
            }
            if receiver.is_none() {
                std::thread::sleep(Duration::from_secs(3));
            }
        }
    });
}

fn request(ui: &KittyHubWindow, changes: Option<Changes>) {
    if ui.get_busy() {
        return;
    }
    ui.set_busy(true);
    let applying = changes.is_some();
    ui.set_status(
        if applying {
            "Aplicando alterações…"
        } else {
            "Lendo o V6…"
        }
        .into(),
    );
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let (profile, status) = match Mouse::connect() {
            Ok(Some(mouse)) => {
                let result = match changes {
                    Some(changes) => changes.apply(&mouse),
                    None => mouse.read_profile(),
                };
                match result {
                    Ok(profile) => (
                        Some(profile),
                        if applying {
                            "Alterações confirmadas pelo V6.".to_owned()
                        } else {
                            "V6 conectado via dongle.".to_owned()
                        },
                    ),
                    Err(error) if applying => {
                        let current = mouse.read_profile().ok();
                        let status = if current.is_some() {
                            format!("{error} A tela mostra o que ficou aplicado.")
                        } else {
                            format!("{error} Use Atualizar para conferir o estado atual.")
                        };
                        (current, status)
                    }
                    Err(error) => (None, error),
                }
            }
            Ok(None) => (None, DISCONNECTED.to_owned()),
            Err(error) => (None, error),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            show_profile(&ui, profile);
            ui.set_status(status.into());
            ui.set_busy(false);
        });
    });
}

fn show_profile(ui: &KittyHubWindow, profile: Option<Profile>) {
    let mut rows = Vec::new();
    let mut active = 0;
    let mut polling = 0;
    let (key, sleep, deep) = profile.as_ref().map_or((0, 0, 0), Profile::timing);
    let sleep_label = if sleep % 2 == 0 {
        (sleep / 2).to_string()
    } else {
        format!("{},5", sleep / 2)
    };
    ui.set_current_key(key.to_string().into());
    ui.set_input_key(key.to_string().into());
    ui.set_current_sleep(sleep_label.clone().into());
    ui.set_input_sleep(sleep_label.into());
    ui.set_current_deep_sleep(deep.to_string().into());
    ui.set_input_deep_sleep(deep.to_string().into());
    let angle = profile.as_ref().is_some_and(Profile::angle_snap);
    let ripple = profile.as_ref().is_some_and(Profile::ripple_control);
    if let Some(ref profile) = profile {
        active = i32::from(profile.active_stage());
        polling = profile
            .polling_rate()
            .map_or(0, |rate| i32::from(rate.hz()));
        for stage in 1..=6 {
            let current = profile.dpi(stage);
            let input = current.map_or_else(String::new, |dpi| dpi.to_string());
            let hint = match profile.dpi_bounds(stage) {
                Some((first, last)) => format!("{first}–{last} DPI"),
                None => format!("Código 0x{:02X}", profile.raw_dpi(stage)),
            };
            let marker = if i32::from(stage) == active {
                " · ativo"
            } else {
                ""
            };
            rows.push(StageRow {
                number: i32::from(stage),
                enabled: profile.stage_enabled(stage),
                label: format!("Estágio {stage}{marker}").into(),
                input: input.clone().into(),
                original: input.into(),
                hint: hint.into(),
                slider_dpi: i32::from(profile.dpi_bounds(stage).map_or(50, |bounds| bounds.0)),
            });
        }
    }
    if !ui.get_bench() {
        rows.sort_by_key(|stage| (!stage.enabled, stage.slider_dpi));
    }
    ui.set_stages(ModelRc::from(Rc::new(VecModel::from(rows))));
    let active_dpi = profile.as_ref().and_then(|p| p.dpi(active as u8));
    ui.set_active_dpi(
        active_dpi
            .map(|dpi| dpi.to_string())
            .unwrap_or_default()
            .into(),
    );
    ui.set_active_stage(active);
    ui.set_selected_stage(active);
    ui.set_current_polling(polling);
    ui.set_selected_polling(polling);
    ui.set_dpi_edited(false);
    ui.set_current_angle(angle);
    ui.set_selected_angle(angle);
    ui.set_current_ripple(ripple);
    ui.set_selected_ripple(ripple);
}
