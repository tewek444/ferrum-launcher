//! Custom installer UI and installation worker.
//!
//! `FerrumSetup.exe` is the same binary as the launcher: when the executable
//! name contains "setup" (or `--setup` is passed) this wizard runs instead of
//! the launcher. On install it copies itself to the target folder as
//! `FerrumLauncher.exe`, so no separate payload is needed.

use crate::i18n::Lang;
use crate::migrate::{self, DetectedLauncher, LauncherKind, MigratedSettings};
use crate::model::{format_bytes, Data, Loader, Paths};
use crate::theme;
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, Frame, Label, Layout, Margin, RichText, Rounding,
    ScrollArea, Sense, Stroke, Ui,
};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

pub fn requested() -> bool {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args
        .iter()
        .any(|arg| matches!(arg.as_str(), "--setup" | "--installer" | "--install"))
    {
        return true;
    }
    if args.iter().any(|arg| {
        matches!(
            arg.as_str(),
            "--test" | "--java" | "--catalog" | "--install-mod"
        )
    }) {
        return false;
    }
    std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_stem()
                .map(|stem| stem.to_string_lossy().to_ascii_lowercase())
        })
        .map(|name| name.contains("setup") || name.contains("installer"))
        .unwrap_or(false)
}

pub fn run() -> eframe::Result<()> {
    let lang = system_lang();
    crate::i18n::set_lang(lang);
    theme::set_mode(theme::Mode::System);

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([820.0, 600.0])
            .with_min_inner_size([760.0, 560.0])
            .with_resizable(false)
            .with_title("Ferrum Launcher Setup")
            .with_icon(theme::make_icon())
            .with_app_id("ferrum-setup"),
        vsync: true,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Ferrum Launcher Setup",
        options,
        Box::new(|cc| {
            theme::install_fonts(&cc.egui_ctx);
            theme::install_style(&cc.egui_ctx);
            Ok(Box::new(SetupApp::new()))
        }),
    )
}

#[cfg(windows)]
fn system_lang() -> Lang {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    let id = unsafe { GetUserDefaultUILanguage() };
    if id & 0x3ff == 0x19 {
        Lang::Ru
    } else {
        Lang::En
    }
}

#[cfg(not(windows))]
fn system_lang() -> Lang {
    let locale = std::env::var("LANG")
        .unwrap_or_default()
        .to_ascii_lowercase();
    if locale.starts_with("ru") {
        Lang::Ru
    } else {
        Lang::En
    }
}

// ---------------------------------------------------------------------------
// State
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Welcome,
    Source,
    Content,
    Progress,
}

impl Step {
    fn index(self) -> usize {
        match self {
            Self::Welcome => 0,
            Self::Source => 1,
            Self::Content => 2,
            Self::Progress => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    CopyLauncher,
    Shortcuts,
    Scanning,
    Copying,
    Finalizing,
}

#[derive(Clone)]
enum InstallState {
    Idle,
    Running {
        stage: Stage,
        fraction: f32,
        detail: String,
    },
    Done(InstallReport),
    Failed(String),
}

#[derive(Clone)]
struct InstallReport {
    install_dir: PathBuf,
    imported_instances: usize,
    settings_imported: bool,
    warnings: Vec<String>,
}

enum InstallEvent {
    Stage(Stage),
    Migrate(migrate::MigrateEvent),
    Finished(Result<InstallReport, String>),
}

struct InstallPlan {
    install_dir: PathBuf,
    desktop_shortcut: bool,
    source: Option<DetectedLauncher>,
    include_settings: bool,
    selected: Vec<bool>,
    lang: Lang,
}

struct SetupApp {
    lang: Lang,
    step: Step,
    install_dir: String,
    desktop_shortcut: bool,
    launch_after: bool,
    scanning: bool,
    scan_rx: Option<Receiver<Vec<DetectedLauncher>>>,
    launchers: Vec<DetectedLauncher>,
    selected_launcher: Option<usize>,
    include_settings: bool,
    include_instances: bool,
    checked: Vec<bool>,
    install_rx: Option<Receiver<InstallEvent>>,
    install_state: InstallState,
    manual_error: Option<String>,
}

impl SetupApp {
    fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(migrate::detect());
        });
        Self {
            lang: system_lang(),
            step: Step::Welcome,
            install_dir: default_install_dir().display().to_string(),
            desktop_shortcut: true,
            launch_after: true,
            scanning: true,
            scan_rx: Some(rx),
            launchers: Vec::new(),
            selected_launcher: None,
            include_settings: false,
            include_instances: false,
            checked: Vec::new(),
            install_rx: None,
            install_state: InstallState::Idle,
            manual_error: None,
        }
    }

    fn tr(&self, en: &'static str, ru: &'static str) -> &'static str {
        match self.lang {
            Lang::Ru => ru,
            Lang::En => en,
        }
    }

    // -- background work ----------------------------------------------------

    fn poll_scan(&mut self) {
        let Some(rx) = &self.scan_rx else {
            return;
        };
        match rx.try_recv() {
            Ok(launchers) => {
                self.launchers = launchers;
                self.scanning = false;
                self.scan_rx = None;
            }
            Err(TryRecvError::Empty) => {}
            Err(TryRecvError::Disconnected) => {
                self.scanning = false;
                self.scan_rx = None;
            }
        }
    }

    fn poll_install(&mut self) {
        let Some(rx) = self.install_rx.take() else {
            return;
        };
        let mut pending = Vec::new();
        let mut finished = false;
        loop {
            match rx.try_recv() {
                Ok(InstallEvent::Stage(stage)) => {
                    if let InstallState::Running {
                        stage: current,
                        fraction,
                        detail,
                    } = &mut self.install_state
                    {
                        *current = stage;
                        *fraction = fraction.max(stage_fraction(stage));
                        if stage != Stage::Copying {
                            detail.clear();
                        }
                    }
                }
                Ok(InstallEvent::Migrate(event)) => pending.push(event),
                Ok(InstallEvent::Finished(result)) => {
                    self.install_state = match result {
                        Ok(report) => InstallState::Done(report),
                        Err(error) => InstallState::Failed(error),
                    };
                    finished = true;
                    break;
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    if matches!(self.install_state, InstallState::Running { .. }) {
                        self.install_state =
                            InstallState::Failed("The installer stopped unexpectedly.".to_owned());
                    }
                    finished = true;
                    break;
                }
            }
        }
        for event in pending {
            self.apply_migrate_event(event);
        }
        if !finished {
            self.install_rx = Some(rx);
        }
    }

    fn apply_migrate_event(&mut self, event: migrate::MigrateEvent) {
        match event {
            migrate::MigrateEvent::Scanning => {
                let detail_text = self.tr("Counting files…", "Считаем файлы…").to_owned();
                if let InstallState::Running {
                    stage,
                    fraction,
                    detail,
                } = &mut self.install_state
                {
                    *stage = Stage::Scanning;
                    *fraction = fraction.max(0.20);
                    *detail = detail_text;
                }
            }
            migrate::MigrateEvent::Start {
                instances, files, ..
            } => {
                let detail_text = format!(
                    "{}: {} · {}: {}",
                    self.tr("Instances", "Инстансов"),
                    instances,
                    self.tr("files", "файлов"),
                    files
                );
                if let InstallState::Running {
                    stage,
                    fraction,
                    detail,
                } = &mut self.install_state
                {
                    *stage = Stage::Copying;
                    *fraction = fraction.max(0.22);
                    *detail = detail_text;
                }
            }
            migrate::MigrateEvent::Progress {
                instance_index,
                instance_total,
                instance_name,
                files_done,
                files_total,
                bytes_done,
                bytes_total,
            } => {
                let ratio = if files_total > 0 {
                    files_done as f32 / files_total as f32
                } else if bytes_total > 0 {
                    bytes_done as f32 / bytes_total as f32
                } else {
                    0.0
                };
                let progress = if files_total > 0 {
                    format!(
                        "{files_done} / {files_total} {}",
                        self.tr("files", "файлов")
                    )
                } else {
                    format!(
                        "{} / {}",
                        format_bytes(bytes_done),
                        format_bytes(bytes_total)
                    )
                };
                let detail_text = format!(
                    "{} {} {} {}: {} · {}",
                    self.tr("Instance", "Инстанс"),
                    instance_index,
                    self.tr("of", "из"),
                    instance_total,
                    instance_name,
                    progress
                );
                if let InstallState::Running {
                    stage,
                    fraction,
                    detail,
                } = &mut self.install_state
                {
                    *stage = Stage::Copying;
                    *fraction = fraction.max(0.22 + 0.70 * ratio.clamp(0.0, 1.0));
                    *detail = detail_text;
                }
            }
        }
    }

    fn start_install(&mut self) {
        if matches!(self.install_state, InstallState::Running { .. }) {
            return;
        }
        let install_dir = PathBuf::from(self.install_dir.trim());
        if install_dir.as_os_str().is_empty() {
            return;
        }
        let source = self
            .selected_launcher
            .and_then(|index| self.launchers.get(index))
            .cloned();
        let plan = InstallPlan {
            install_dir,
            desktop_shortcut: self.desktop_shortcut,
            source,
            include_settings: self.include_settings,
            selected: self.checked.clone(),
            lang: self.lang,
        };
        self.step = Step::Progress;
        self.install_state = InstallState::Running {
            stage: Stage::CopyLauncher,
            fraction: 0.0,
            detail: String::new(),
        };
        let (tx, rx) = mpsc::channel();
        self.install_rx = Some(rx);
        std::thread::spawn(move || install_worker(plan, tx));
    }

    fn select_launcher(&mut self, index: usize) {
        if self.selected_launcher == Some(index) {
            if let Some(launcher) = self.launchers.get(index) {
                if self.checked.len() == launcher.instances.len() {
                    return;
                }
            }
        }
        self.manual_error = None;
        self.selected_launcher = Some(index);
        if let Some(launcher) = self.launchers.get(index) {
            self.checked = vec![true; launcher.instances.len()];
            self.include_settings = launcher.settings.is_meaningful();
            self.include_instances = !launcher.instances.is_empty();
        }
    }

    fn choose_folder_manually(&mut self) {
        let folder = rfd::FileDialog::new()
            .set_title(self.tr(
                "Select a launcher or instance folder",
                "Выберите папку лаунчера или инстанса",
            ))
            .pick_folder();
        let Some(folder) = folder else {
            return;
        };
        match migrate::detect_folder(&folder) {
            Some(launcher) => {
                let index = self.launchers.len();
                self.launchers.push(launcher);
                self.select_launcher(index);
                self.manual_error = None;
            }
            None => {
                self.manual_error = Some(
                    self.tr(
                        "No known launcher data was found in this folder.",
                        "В этой папке не найдены данные известного лаунчера.",
                    )
                    .to_owned(),
                );
            }
        }
    }

    // -- chrome -------------------------------------------------------------

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if matches!(self.install_state, InstallState::Running { .. })
            && ctx.input(|input| input.viewport().close_requested())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        self.poll_scan();
        self.poll_install();

        self.rail(ctx);
        self.footer(ctx);
        self.content(ctx);

        if matches!(self.install_state, InstallState::Running { .. }) {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    fn rail(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("setup_rail")
            .exact_width(224.0)
            .resizable(false)
            .frame(
                Frame::none()
                    .fill(theme::sidebar())
                    .inner_margin(Margin::same(0.0)),
            )
            .show(ctx, |ui| {
                ui.add_space(26.0);
                ui.vertical_centered(|ui| {
                    let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
                    paint_logo(ui.painter(), rect);
                    ui.add_space(10.0);
                    ui.label(
                        RichText::new("Ferrum")
                            .font(theme::bold_font(21.0))
                            .color(theme::text()),
                    );
                    ui.label(
                        RichText::new("Launcher")
                            .font(theme::regular_font(12.5))
                            .color(theme::muted()),
                    );
                    ui.add_space(2.0);
                    ui.label(
                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .font(theme::regular_font(11.0))
                            .color(theme::dim()),
                    );
                });

                ui.add_space(30.0);
                ui.horizontal(|ui| {
                    ui.add_space(18.0);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        let titles = match self.lang {
                            Lang::Ru => ["Установка", "Перенос", "Данные", "Готово"],
                            Lang::En => ["Install", "Migration", "Data", "Done"],
                        };
                        let active = self.step.index();
                        for (index, title) in titles.iter().enumerate() {
                            step_row(ui, index + 1, title, index, active);
                        }
                    });
                });

                ui.with_layout(Layout::bottom_up(Align::LEFT), |ui| {
                    ui.add_space(22.0);
                    ui.horizontal(|ui| {
                        ui.add_space(22.0);
                        if lang_button(ui, "RU", self.lang == Lang::Ru).clicked() {
                            self.lang = Lang::Ru;
                        }
                        ui.label(
                            RichText::new("/")
                                .color(theme::dim())
                                .font(theme::regular_font(11.0)),
                        );
                        if lang_button(ui, "EN", self.lang == Lang::En).clicked() {
                            self.lang = Lang::En;
                        }
                    });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        ui.add_space(22.0);
                        ui.label(
                            RichText::new(self.tr(
                                "Original launchers are not modified",
                                "Другие лаунчеры не изменяются",
                            ))
                            .font(theme::regular_font(10.5))
                            .color(theme::dim()),
                        );
                    });
                });
            });
    }

    fn footer(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("setup_footer")
            .exact_height(74.0)
            .frame(Frame::none().fill(theme::bg()).inner_margin(Margin {
                left: 30.0,
                right: 30.0,
                top: 0.0,
                bottom: 18.0,
            }))
            .show(ctx, |ui| {
                let line = ui.max_rect();
                ui.painter().hline(
                    line.x_range(),
                    line.top(),
                    Stroke::new(1.0, theme::border_soft()),
                );
                ui.add_space(18.0);

                ui.horizontal(|ui| {
                    let can_go_back = matches!(self.step, Step::Source | Step::Content)
                        || matches!(self.install_state, InstallState::Failed(_));
                    if can_go_back {
                        if secondary_button(ui, self.tr("Back", "Назад"), true, 96.0).clicked()
                        {
                            self.step = match self.step {
                                Step::Content => Step::Source,
                                Step::Progress => Step::Content,
                                _ => Step::Welcome,
                            };
                            if matches!(self.install_state, InstallState::Failed(_)) {
                                self.install_state = InstallState::Idle;
                            }
                        }
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| match self.step {
                        Step::Welcome => {
                            if accent_button(ui, self.tr("Continue", "Далее"), true, 120.0)
                                .clicked()
                            {
                                self.step = Step::Source;
                            }
                        }
                        Step::Source => {
                            let ready = self.selected_launcher.is_some();
                            if accent_button(ui, self.tr("Continue", "Далее"), ready, 120.0)
                                .clicked()
                            {
                                self.step = Step::Content;
                            }
                            ui.add_space(8.0);
                            if secondary_button(ui, self.tr("Skip", "Пропустить"), true, 112.0)
                                .clicked()
                            {
                                self.selected_launcher = None;
                                self.start_install();
                            }
                        }
                        Step::Content => {
                            if accent_button(ui, self.tr("Install", "Установить"), true, 132.0)
                                .clicked()
                            {
                                self.start_install();
                            }
                        }
                        Step::Progress => match &self.install_state {
                            InstallState::Running { .. } => {
                                ui.label(
                                    RichText::new(self.tr(
                                        "Please keep this window open",
                                        "Не закрывайте это окно",
                                    ))
                                    .font(theme::regular_font(12.0))
                                    .color(theme::dim()),
                                );
                            }
                            InstallState::Done(_) => {
                                if accent_button(ui, self.tr("Finish", "Готово"), true, 120.0)
                                    .clicked()
                                {
                                    if self.launch_after {
                                        let exe = PathBuf::from(self.install_dir.trim())
                                            .join("FerrumLauncher.exe");
                                        let _ = std::process::Command::new(exe).spawn();
                                    }
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                            InstallState::Failed(_) => {
                                if accent_button(ui, self.tr("Retry", "Повторить"), true, 120.0)
                                    .clicked()
                                {
                                    self.start_install();
                                }
                                ui.add_space(8.0);
                                if secondary_button(ui, self.tr("Close", "Закрыть"), true, 96.0)
                                    .clicked()
                                {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                            InstallState::Idle => {}
                        },
                    });
                });
            });
    }

    fn content(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(
                Frame::none()
                    .fill(theme::bg())
                    .inner_margin(Margin::symmetric(30.0, 24.0)),
            )
            .show(ctx, |ui| match self.step {
                Step::Welcome => self.welcome_page(ui),
                Step::Source => self.source_page(ui),
                Step::Content => self.content_page(ui),
                Step::Progress => self.progress_page(ui),
            });
    }

    // -- pages --------------------------------------------------------------

    fn welcome_page(&mut self, ui: &mut Ui) {
        page_title(
            ui,
            self.tr("Install Ferrum Launcher", "Установка Ferrum Launcher"),
            self.tr(
                "A lightweight Minecraft launcher written in Rust.",
                "Лёгкий лаунчер Minecraft на Rust.",
            ),
        );

        ui.label(
            RichText::new(self.tr("Install folder", "Папка установки"))
                .font(theme::semi_font(12.0))
                .color(theme::muted()),
        );
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            let width = (ui.available_width() - 116.0).max(220.0);
            ui.add_sized(
                [width, 36.0],
                egui::TextEdit::singleline(&mut self.install_dir)
                    .font(theme::regular_font(13.0))
                    .hint_text("C:\\Users\\…\\Ferrum"),
            );
            if secondary_button(ui, self.tr("Browse…", "Обзор…"), true, 104.0).clicked() {
                if let Some(folder) = rfd::FileDialog::new()
                    .set_title(self.tr("Choose install folder", "Выберите папку установки"))
                    .pick_folder()
                {
                    self.install_dir = folder.display().to_string();
                }
            }
        });
        ui.add_space(14.0);
        let desktop_label = self.tr(
            "Create a desktop shortcut",
            "Создать ярлык на рабочем столе",
        );
        ui.checkbox(
            &mut self.desktop_shortcut,
            RichText::new(desktop_label)
                .font(theme::regular_font(13.0))
                .color(theme::text()),
        );

        if Path::new(self.install_dir.trim())
            .join("FerrumLauncher.exe")
            .exists()
        {
            ui.add_space(2.0);
            ui.label(
                RichText::new(self.tr(
                    "Ferrum Launcher is already installed here — this will be an update.",
                    "Ferrum Launcher уже установлен сюда — это будет обновление.",
                ))
                .font(theme::regular_font(11.5))
                .color(theme::accent()),
            );
        }

        ui.add_space(24.0);
        info_card(
            ui,
            self.tr(
                "Your instances, worlds and settings live separately in %APPDATA%\\FerrumLauncher. Uninstalling the launcher does not delete them.",
                "Инстансы, миры и настройки хранятся отдельно в %APPDATA%\\FerrumLauncher. Удаление лаунчера их не затрагивает.",
            ),
        );
    }

    fn source_page(&mut self, ui: &mut Ui) {
        page_title(
            ui,
            self.tr("Data migration", "Перенос данных"),
            self.tr(
                "Choose where to copy settings and instances from, or skip this step.",
                "Выберите лаунчер для переноса или пропустите этот шаг.",
            ),
        );

        if self.scanning {
            ui.add_space(36.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Spinner::new().size(28.0).color(theme::accent()));
                ui.add_space(10.0);
                ui.label(
                    RichText::new(self.tr(
                        "Looking for installed launchers…",
                        "Ищем установленные лаунчеры…",
                    ))
                    .font(theme::regular_font(13.0))
                    .color(theme::muted()),
                );
            });
            return;
        }

        if self.launchers.is_empty() {
            ui.add_space(14.0);
            Frame::none()
                .fill(theme::card())
                .stroke(Stroke::new(1.0, theme::border_soft()))
                .rounding(Rounding::same(12.0))
                .inner_margin(Margin::symmetric(20.0, 18.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(self.tr(
                            "No other launchers found",
                            "Другие лаунчеры не найдены",
                        ))
                        .font(theme::semi_font(15.0))
                        .color(theme::text()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(self.tr(
                            "You can skip migration, or point the installer to a launcher folder manually.",
                            "Перенос можно пропустить или указать папку лаунчера вручную.",
                        ))
                        .font(theme::regular_font(12.5))
                        .color(theme::muted()),
                    );
                });
        } else {
            let max_height = (ui.available_height() - 86.0).max(150.0);
            ScrollArea::vertical()
                .id_salt("launcher_list")
                .max_height(max_height)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 8.0;
                    let mut clicked = None;
                    for (index, launcher) in self.launchers.iter().enumerate() {
                        let selected = self.selected_launcher == Some(index);
                        let count = if launcher.instances.is_empty() {
                            self.tr("Settings only", "Только настройки").to_owned()
                        } else {
                            format!(
                                "{} {}",
                                launcher.instances.len(),
                                plural_instances(self.lang, launcher.instances.len())
                            )
                        };
                        if launcher_card(ui, launcher, selected, &count).clicked() {
                            clicked = Some(index);
                        }
                    }
                    if let Some(index) = clicked {
                        self.select_launcher(index);
                    }
                });
        }

        ui.add_space(8.0);
        if ui
            .add(
                egui::Button::new(
                    RichText::new(self.tr("Choose a folder manually…", "Указать папку вручную…"))
                        .font(theme::regular_font(12.5))
                        .color(theme::accent()),
                )
                .frame(false),
            )
            .clicked()
        {
            self.choose_folder_manually();
        }
        if let Some(error) = &self.manual_error {
            ui.add_space(2.0);
            ui.label(
                RichText::new(error)
                    .font(theme::regular_font(11.5))
                    .color(theme::red()),
            );
        }
    }

    fn content_page(&mut self, ui: &mut Ui) {
        let Some(index) = self.selected_launcher else {
            self.step = Step::Source;
            return;
        };
        let Some(launcher) = self.launchers.get(index).cloned() else {
            self.step = Step::Source;
            return;
        };

        page_title(
            ui,
            self.tr("What to migrate", "Что перенести"),
            self.tr(
                "Selected data will be copied into Ferrum. The original launcher stays untouched.",
                "Выбранные данные будут скопированы в Ferrum. Исходный лаунчер не изменится.",
            ),
        );

        ui.horizontal(|ui| {
            ui.label(
                RichText::new(launcher.title)
                    .font(theme::semi_font(13.0))
                    .color(theme::text()),
            );
            let path_text = launcher.root.display().to_string();
            ui.add(
                Label::new(
                    RichText::new(path_text.clone())
                        .font(theme::regular_font(11.5))
                        .color(theme::dim()),
                )
                .truncate(),
            )
            .on_hover_text(path_text);
        });
        ui.add_space(14.0);

        let settings_available = launcher.settings.is_meaningful();
        let settings_summary = settings_summary(self.lang, &launcher.settings);
        settings_card(
            ui,
            &settings_summary,
            settings_available,
            &mut self.include_settings,
            self.lang,
        );

        ui.add_space(12.0);
        let total = launcher.instances.len();
        if self.checked.len() != total {
            self.checked.resize(total, true);
        }
        let selected_count = self.checked.iter().filter(|checked| **checked).count();
        ui.horizontal(|ui| {
            if checkbox_control(ui, &mut self.include_instances, total > 0).clicked() && total > 0 {
                // checked by the widget itself
            }
            ui.label(
                RichText::new(self.tr("Instances", "Инстансы"))
                    .font(theme::semi_font(14.0))
                    .color(theme::text()),
            );
            ui.add_space(4.0);
            ui.label(
                RichText::new(format!(
                    "{} {} {} {}",
                    self.tr("Selected", "Выбрано"),
                    selected_count,
                    self.tr("of", "из"),
                    total
                ))
                .font(theme::regular_font(11.5))
                .color(theme::muted()),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if text_button(
                    ui,
                    self.tr("None", "Ничего"),
                    self.include_instances && total > 0,
                )
                .clicked()
                {
                    self.include_instances = true;
                    for checked in &mut self.checked {
                        *checked = false;
                    }
                }
                if text_button(
                    ui,
                    self.tr("All", "Все"),
                    self.include_instances && total > 0,
                )
                .clicked()
                {
                    self.include_instances = true;
                    for checked in &mut self.checked {
                        *checked = true;
                    }
                }
            });
        });
        ui.add_space(6.0);

        if total == 0 {
            Frame::none()
                .fill(theme::card())
                .stroke(Stroke::new(1.0, theme::border_soft()))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::symmetric(16.0, 14.0))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(self.tr(
                            "This launcher has no instances.",
                            "В этом лаунчере нет инстансов.",
                        ))
                        .font(theme::regular_font(12.5))
                        .color(theme::muted()),
                    );
                });
        } else {
            Frame::none()
                .fill(theme::card())
                .stroke(Stroke::new(1.0, theme::border_soft()))
                .rounding(Rounding::same(11.0))
                .inner_margin(Margin::same(6.0))
                .show(ui, |ui| {
                    ScrollArea::vertical()
                        .id_salt("instance_choices")
                        .max_height(196.0)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.spacing_mut().item_spacing.y = 1.0;
                            for (instance, checked) in
                                launcher.instances.iter().zip(self.checked.iter_mut())
                            {
                                instance_row(
                                    ui,
                                    instance,
                                    checked,
                                    self.include_instances,
                                    self.lang,
                                );
                            }
                        });
                });
        }

        ui.add_space(10.0);
        if !self.include_settings && !self.include_instances {
            ui.label(
                RichText::new(self.tr(
                    "Nothing selected — only the launcher will be installed.",
                    "Ничего не выбрано — будет установлен только лаунчер.",
                ))
                .font(theme::regular_font(11.5))
                .color(theme::yellow()),
            );
        }
    }

    fn progress_page(&mut self, ui: &mut Ui) {
        match self.install_state.clone() {
            InstallState::Running {
                stage,
                fraction,
                detail,
            } => {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    ui.add(egui::Spinner::new().size(38.0).color(theme::accent()));
                    ui.add_space(14.0);
                    ui.label(
                        RichText::new(self.tr("Installing…", "Установка…"))
                            .font(theme::bold_font(25.0))
                            .color(theme::text()),
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new(stage_label(self.lang, stage))
                            .font(theme::semi_font(14.0))
                            .color(theme::accent()),
                    );
                    if !detail.is_empty() {
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new(detail)
                                .font(theme::regular_font(12.0))
                                .color(theme::muted()),
                        );
                    }
                });
                ui.add_space(30.0);
                progress_bar(ui, fraction);
            }
            InstallState::Done(report) => {
                ui.add_space(10.0);
                ui.vertical_centered(|ui| {
                    paint_big_check(ui, true);
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(self.tr("Done", "Готово"))
                            .font(theme::bold_font(26.0))
                            .color(theme::text()),
                    );
                    ui.add_space(4.0);
                    ui.add(
                        Label::new(
                            RichText::new(format!(
                                "{} {}",
                                self.tr("Installed to", "Установлено в"),
                                report.install_dir.display()
                            ))
                            .font(theme::regular_font(12.5))
                            .color(theme::muted()),
                        )
                        .wrap(),
                    );
                });
                ui.add_space(22.0);

                Frame::none()
                    .fill(theme::card())
                    .stroke(Stroke::new(1.0, theme::border_soft()))
                    .rounding(Rounding::same(11.0))
                    .inner_margin(Margin::symmetric(18.0, 14.0))
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        if report.imported_instances > 0 {
                            summary_line(
                                ui,
                                &format!(
                                    "{}: {}",
                                    self.tr("Instances migrated", "Перенесено инстансов"),
                                    report.imported_instances
                                ),
                            );
                        }
                        if report.settings_imported {
                            summary_line(
                                ui,
                                self.tr(
                                    "Settings and accounts migrated",
                                    "Настройки и аккаунты перенесены",
                                ),
                            );
                        }
                        if report.imported_instances == 0 && !report.settings_imported {
                            summary_line(
                                ui,
                                self.tr("Migration was skipped", "Перенос был пропущен"),
                            );
                        }
                        if !report.warnings.is_empty() {
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new(format!(
                                    "{} {}",
                                    self.tr("Warnings:", "Предупреждений:"),
                                    report.warnings.len()
                                ))
                                .font(theme::regular_font(11.0))
                                .color(theme::yellow()),
                            );
                            for warning in report.warnings.iter().take(2) {
                                ui.label(
                                    RichText::new(warning)
                                        .font(theme::regular_font(10.5))
                                        .color(theme::dim()),
                                );
                            }
                        }
                    });

                ui.add_space(14.0);
                let launch_label = self.tr("Launch Ferrum Launcher", "Запустить Ferrum Launcher");
                ui.checkbox(
                    &mut self.launch_after,
                    RichText::new(launch_label)
                        .font(theme::regular_font(13.0))
                        .color(theme::text()),
                );
            }
            InstallState::Failed(error) => {
                ui.add_space(16.0);
                ui.vertical_centered(|ui| {
                    paint_big_check(ui, false);
                    ui.add_space(12.0);
                    ui.label(
                        RichText::new(
                            self.tr("Installation did not finish", "Установка не завершилась"),
                        )
                        .font(theme::bold_font(24.0))
                        .color(theme::text()),
                    );
                });
                ui.add_space(20.0);
                Frame::none()
                    .fill(theme::card())
                    .stroke(Stroke::new(1.0, theme::red().gamma_multiply(0.45)))
                    .rounding(Rounding::same(11.0))
                    .inner_margin(Margin::symmetric(18.0, 14.0))
                    .show(ui, |ui| {
                        ui.label(
                            RichText::new(error)
                                .font(theme::regular_font(12.0))
                                .color(theme::red()),
                        );
                        ui.add_space(6.0);
                        ui.label(
                            RichText::new(self.tr(
                                "Close the launcher if it is running and try again.",
                                "Закройте лаунчер, если он запущен, и попробуйте снова.",
                            ))
                            .font(theme::regular_font(11.5))
                            .color(theme::muted()),
                        );
                    });
            }
            InstallState::Idle => {}
        }
    }
}

impl eframe::App for SetupApp {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        SetupApp::update(self, ctx, frame);
    }
}

// ---------------------------------------------------------------------------
// Installation worker
// ---------------------------------------------------------------------------

fn install_worker(plan: InstallPlan, tx: Sender<InstallEvent>) {
    let result = perform_install(&plan, &tx);
    let _ = tx.send(InstallEvent::Finished(result));
}

/// Windows keeps the running launcher's image locked, so replacing it fails
/// with a sharing violation. Close the old process and retry automatically.
fn install_launcher(current: &Path, target: &Path) -> Result<(), String> {
    match std::fs::copy(current, target) {
        Ok(_) => return Ok(()),
        Err(first_error) => {
            if !matches!(first_error.raw_os_error(), Some(5) | Some(32)) {
                return Err(format!(
                    "Cannot copy FerrumLauncher.exe to {}: {first_error}",
                    target.display()
                ));
            }
            close_running_launcher(false);
            std::thread::sleep(Duration::from_millis(1200));
            if std::fs::copy(current, target).is_ok() {
                return Ok(());
            }
            close_running_launcher(true);
            std::thread::sleep(Duration::from_millis(600));
            std::fs::copy(current, target).map(|_| ()).map_err(|error| {
                format!(
                    "Cannot copy FerrumLauncher.exe to {}: {error} (first attempt: {first_error})",
                    target.display()
                )
            })
        }
    }
}

fn close_running_launcher(force: bool) {
    #[cfg(windows)]
    {
        let mut command = std::process::Command::new("taskkill");
        command
            .arg("/IM")
            .arg("FerrumLauncher.exe")
            .arg("/FI")
            .arg(format!("PID ne {}", std::process::id()));
        if force {
            command.arg("/F");
        }
        crate::win::hide_console(&mut command);
        let _ = command.status();
    }
    #[cfg(not(windows))]
    {
        let _ = force;
    }
}

fn perform_install(plan: &InstallPlan, tx: &Sender<InstallEvent>) -> Result<InstallReport, String> {
    let _ = tx.send(InstallEvent::Stage(Stage::CopyLauncher));
    std::fs::create_dir_all(&plan.install_dir)
        .map_err(|error| format!("Cannot create {}: {error}", plan.install_dir.display()))?;

    let current = std::env::current_exe()
        .map_err(|error| format!("Cannot locate the installer executable: {error}"))?;
    let target = plan.install_dir.join("FerrumLauncher.exe");
    if !same_file(&current, &target) {
        install_launcher(&current, &target)?;
    }

    let mut warnings = Vec::new();
    let uninstaller = plan.install_dir.join("uninstall.vbs");
    if let Err(error) = write_uninstaller(&uninstaller, plan.lang) {
        warnings.push(error);
    }

    let _ = tx.send(InstallEvent::Stage(Stage::Shortcuts));
    if let Err(error) = create_shortcuts(
        &plan.install_dir,
        &target,
        &uninstaller,
        plan.desktop_shortcut,
    ) {
        warnings.push(error);
    }

    let mut report = InstallReport {
        install_dir: plan.install_dir.clone(),
        imported_instances: 0,
        settings_imported: false,
        warnings,
    };

    let paths = Paths::detect();
    if plan.source.is_some() || !paths.state_file().exists() {
        let fresh = !paths.state_file().exists();
        let mut data = Data::load(&paths);
        if fresh {
            data.lang = match plan.lang {
                Lang::Ru => "ru".to_owned(),
                Lang::En => "en".to_owned(),
            };
        }
        if let Some(source) = &plan.source {
            let sink = |event: migrate::MigrateEvent| {
                let _ = tx.send(InstallEvent::Migrate(event));
            };
            let migration = migrate::apply(
                source,
                plan.include_settings,
                &plan.selected,
                fresh,
                &paths,
                &mut data,
                sink,
            )?;
            report.imported_instances = migration.instances;
            report.settings_imported = migration.settings;
            report.warnings.extend(migration.warnings);
        } else {
            // Fresh install without migration: remember the installer language.
            data.save(&paths)?;
        }
    }

    let _ = tx.send(InstallEvent::Stage(Stage::Finalizing));
    Ok(report)
}

fn same_file(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

fn write_uninstaller(path: &Path, lang: Lang) -> Result<(), String> {
    let (confirm, kept, removed) = match lang {
        Lang::Ru => (
            "Удалить Ferrum Launcher?",
            "Инстансы, миры и скачанные файлы останутся в %APPDATA%\\FerrumLauncher.",
            "Ferrum Launcher удалён.",
        ),
        Lang::En => (
            "Remove Ferrum Launcher?",
            "Instances, worlds and downloaded files will stay in %APPDATA%\\FerrumLauncher.",
            "Ferrum Launcher was removed.",
        ),
    };
    let script = format!(
        r#"Option Explicit
Dim fso, shell, installDir, silent, arg

Set fso = CreateObject("Scripting.FileSystemObject")
Set shell = CreateObject("WScript.Shell")

silent = False
For Each arg In WScript.Arguments
    If LCase(arg) = "--silent" Then silent = True
Next

installDir = fso.GetParentFolderName(WScript.ScriptFullName)

If Not silent Then
    If MsgBox("{confirm}" & vbCrLf & vbCrLf & "{kept}", vbYesNo + vbQuestion, "Ferrum Launcher") <> vbYes Then
        WScript.Quit 0
    End If
End If

On Error Resume Next
fso.DeleteFile shell.SpecialFolders("Desktop") & "\Ferrum Launcher.lnk", True
fso.DeleteFile shell.SpecialFolders("Programs") & "\Ferrum Launcher.lnk", True
fso.DeleteFile shell.SpecialFolders("Programs") & "\Uninstall Ferrum Launcher.lnk", True
shell.RegDelete "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FerrumLauncher\"
On Error GoTo 0

shell.Run "cmd.exe /C ping 127.0.0.1 -n 3 >nul & rmdir /S /Q """ & installDir & """", 0, False

If Not silent Then
    MsgBox "{removed}", 64, "Ferrum Launcher"
End If
"#
    );
    write_vbs(path, &script).map_err(|error| {
        format!(
            "Cannot write the uninstaller to {}: {error}",
            path.display()
        )
    })
}

/// Windows Script Host reads ANSI files unless they start with a UTF-16 BOM.
/// Write Unicode scripts so Russian messages survive in MsgBox calls.
fn write_vbs(path: &Path, script: &str) -> std::io::Result<()> {
    let mut bytes = vec![0xff, 0xfe];
    for unit in script.encode_utf16() {
        bytes.extend_from_slice(&unit.to_le_bytes());
    }
    std::fs::write(path, bytes)
}

#[cfg(windows)]
fn create_shortcuts(
    install_dir: &Path,
    exe: &Path,
    uninstaller: &Path,
    desktop: bool,
) -> Result<(), String> {
    if std::env::var_os("FERRUM_SETUP_SKIP_SHELL").is_some() {
        return Ok(());
    }
    const SCRIPT: &str = r#"Option Explicit
Dim shell, fso, exePath, installDir, uninstallPath, desktopFlag, version, key, sc

Set shell = CreateObject("WScript.Shell")
Set fso = CreateObject("Scripting.FileSystemObject")

exePath = WScript.Arguments(0)
installDir = WScript.Arguments(1)
uninstallPath = WScript.Arguments(2)
desktopFlag = WScript.Arguments(3)
version = WScript.Arguments(4)

MakeShortcut shell.SpecialFolders("Programs") & "\Ferrum Launcher.lnk"
If desktopFlag = "1" Then
    MakeShortcut shell.SpecialFolders("Desktop") & "\Ferrum Launcher.lnk"
End If

If fso.FileExists(uninstallPath) Then
    Set sc = shell.CreateShortcut(shell.SpecialFolders("Programs") & "\Uninstall Ferrum Launcher.lnk")
    sc.TargetPath = "wscript.exe"
    sc.Arguments = """" & uninstallPath & """"
    sc.WorkingDirectory = installDir
    sc.IconLocation = exePath & ",0"
    sc.Description = "Uninstall Ferrum Launcher"
    sc.Save
End If

key = "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\FerrumLauncher\"
shell.RegWrite key & "DisplayName", "Ferrum Launcher", "REG_SZ"
shell.RegWrite key & "DisplayVersion", version, "REG_SZ"
shell.RegWrite key & "Publisher", "Ferrum", "REG_SZ"
shell.RegWrite key & "InstallLocation", installDir, "REG_SZ"
shell.RegWrite key & "DisplayIcon", exePath & ",0", "REG_SZ"
shell.RegWrite key & "UninstallString", "wscript.exe """ & uninstallPath & """", "REG_SZ"
shell.RegWrite key & "QuietUninstallString", "wscript.exe """ & uninstallPath & """ --silent", "REG_SZ"
shell.RegWrite key & "NoModify", 1, "REG_DWORD"
shell.RegWrite key & "NoRepair", 1, "REG_DWORD"

Sub MakeShortcut(path)
    Dim shortcut
    Set shortcut = shell.CreateShortcut(path)
    shortcut.TargetPath = exePath
    shortcut.WorkingDirectory = installDir
    shortcut.IconLocation = exePath & ",0"
    shortcut.Description = "Ferrum Launcher"
    shortcut.Save
End Sub
"#;
    let script_path =
        std::env::temp_dir().join(format!("ferrum-shortcuts-{}.vbs", std::process::id()));
    write_vbs(&script_path, SCRIPT)
        .map_err(|error| format!("Cannot create shortcut script: {error}"))?;
    let status = std::process::Command::new("wscript.exe")
        .args(["//B", "//NoLogo"])
        .arg(&script_path)
        .arg(exe)
        .arg(install_dir)
        .arg(uninstaller)
        .arg(if desktop { "1" } else { "0" })
        .arg(env!("CARGO_PKG_VERSION"))
        .status();
    let _ = std::fs::remove_file(&script_path);
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(status) => Err(format!("Shortcut script failed with {status}")),
        Err(error) => Err(format!("Cannot create shortcuts: {error}")),
    }
}

#[cfg(not(windows))]
fn create_shortcuts(
    _install_dir: &Path,
    _exe: &Path,
    _uninstaller: &Path,
    _desktop: bool,
) -> Result<(), String> {
    Err("Shortcuts are only supported on Windows.".to_owned())
}

// ---------------------------------------------------------------------------
// Painting helpers
// ---------------------------------------------------------------------------

fn paint_logo(painter: &egui::Painter, rect: egui::Rect) {
    let center = rect.center();
    let radius = rect.width() * 0.5 - 1.0;
    painter.circle_stroke(center, radius, Stroke::new(2.2, theme::accent()));
    painter.circle_filled(center, radius - 5.0, Color32::from_rgb(18, 34, 26));
    painter.text(
        center,
        Align2::CENTER_CENTER,
        "F",
        theme::bold_font(rect.width() * 0.42),
        theme::text(),
    );
}

fn step_row(ui: &mut Ui, number: usize, title: &str, index: usize, active: usize) {
    let (rect, _) = ui.allocate_exact_size(vec2(186.0, 38.0), Sense::hover());
    let done = index < active;
    let current = index == active;
    if current {
        ui.painter()
            .rect_filled(rect, Rounding::same(9.0), theme::card());
    }
    let center = pos2(rect.left() + 18.0, rect.center().y);
    if current || done {
        ui.painter().circle_filled(
            center,
            11.0,
            if current {
                theme::accent()
            } else {
                theme::accent_dark()
            },
        );
    } else {
        ui.painter().circle_filled(center, 11.0, theme::card());
        ui.painter()
            .circle_stroke(center, 11.0, Stroke::new(1.0, theme::border()));
    }
    if done {
        ui.painter().line_segment(
            [
                pos2(center.x - 4.0, center.y),
                pos2(center.x - 1.0, center.y + 3.0),
            ],
            Stroke::new(1.8, theme::accent()),
        );
        ui.painter().line_segment(
            [
                pos2(center.x - 1.0, center.y + 3.0),
                pos2(center.x + 4.5, center.y - 3.5),
            ],
            Stroke::new(1.8, theme::accent()),
        );
    } else {
        ui.painter().text(
            center,
            Align2::CENTER_CENTER,
            number.to_string(),
            theme::semi_font(10.5),
            if current {
                theme::on_accent()
            } else {
                theme::muted()
            },
        );
    }
    ui.painter().text(
        pos2(rect.left() + 38.0, rect.center().y),
        Align2::LEFT_CENTER,
        title,
        if current {
            theme::semi_font(13.0)
        } else {
            theme::regular_font(13.0)
        },
        if current {
            theme::text()
        } else if done {
            theme::muted()
        } else {
            theme::dim()
        },
    );
}

fn page_title(ui: &mut Ui, title: &str, subtitle: &str) {
    ui.label(
        RichText::new(title)
            .font(theme::bold_font(27.0))
            .color(theme::text()),
    );
    ui.add_space(5.0);
    ui.label(
        RichText::new(subtitle)
            .font(theme::regular_font(13.5))
            .color(theme::muted()),
    );
    ui.add_space(22.0);
}

fn info_card(ui: &mut Ui, text: &str) {
    Frame::none()
        .fill(theme::card())
        .stroke(Stroke::new(1.0, theme::border_soft()))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                ui.painter()
                    .circle_filled(rect.center(), 8.5, theme::accent_dark());
                ui.painter().text(
                    rect.center(),
                    Align2::CENTER_CENTER,
                    "i",
                    theme::bold_font(10.5),
                    theme::accent(),
                );
                ui.add_space(4.0);
                ui.add(
                    Label::new(
                        RichText::new(text)
                            .font(theme::regular_font(12.0))
                            .color(theme::muted()),
                    )
                    .wrap(),
                );
            });
        });
}

fn launcher_card(
    ui: &mut Ui,
    launcher: &DetectedLauncher,
    selected: bool,
    count_label: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 66.0), Sense::click());
    let hovered = response.hovered();
    let painter = ui.painter();
    let fill = if selected {
        theme::card_active()
    } else if hovered {
        theme::card_hover()
    } else {
        theme::card()
    };
    painter.rect_filled(rect, Rounding::same(11.0), fill);
    painter.rect_stroke(
        rect,
        Rounding::same(11.0),
        Stroke::new(
            if selected { 1.6 } else { 1.0 },
            if selected {
                theme::accent()
            } else {
                theme::border_soft()
            },
        ),
    );

    let icon = egui::Rect::from_min_size(
        pos2(rect.left() + 14.0, rect.center().y - 19.0),
        vec2(38.0, 38.0),
    );
    painter.rect_filled(icon, Rounding::same(9.0), launcher_color(launcher.kind));
    painter.text(
        icon.center(),
        Align2::CENTER_CENTER,
        launcher.kind.badge(),
        theme::bold_font(12.0),
        Color32::WHITE,
    );

    let text_left = icon.right() + 13.0;
    let title_clip = egui::Rect::from_min_max(
        pos2(text_left, rect.top() + 8.0),
        pos2(rect.right() - 118.0, rect.top() + 30.0),
    );
    painter.with_clip_rect(title_clip).text(
        pos2(text_left, rect.top() + 20.0),
        Align2::LEFT_CENTER,
        launcher.title,
        theme::semi_font(14.5),
        theme::text(),
    );
    let path_clip = egui::Rect::from_min_max(
        pos2(text_left, rect.top() + 32.0),
        pos2(rect.right() - 118.0, rect.bottom() - 6.0),
    );
    painter.with_clip_rect(path_clip).text(
        pos2(text_left, rect.top() + 39.0),
        Align2::LEFT_CENTER,
        launcher.root.display().to_string(),
        theme::regular_font(11.0),
        theme::muted(),
    );
    painter.text(
        pos2(rect.right() - 16.0, rect.center().y),
        Align2::RIGHT_CENTER,
        count_label,
        theme::regular_font(11.5),
        if launcher.instances.is_empty() {
            theme::dim()
        } else {
            theme::muted()
        },
    );
    if selected {
        painter.circle_filled(
            pos2(rect.right() - 16.0, rect.top() + 13.0),
            3.5,
            theme::accent(),
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn settings_card(
    ui: &mut Ui,
    summary: &str,
    available: bool,
    checked: &mut bool,
    lang: Lang,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 68.0), Sense::click());
    let enabled = available;
    let hovered = response.hovered() && enabled;
    let painter = ui.painter();
    let fill = if *checked && enabled {
        theme::card_active()
    } else if hovered {
        theme::card_hover()
    } else {
        theme::card()
    };
    painter.rect_filled(rect, Rounding::same(11.0), fill);
    painter.rect_stroke(
        rect,
        Rounding::same(11.0),
        Stroke::new(
            if *checked && enabled { 1.6 } else { 1.0 },
            if *checked && enabled {
                theme::accent()
            } else {
                theme::border_soft()
            },
        ),
    );

    let check_center = pos2(rect.left() + 26.0, rect.center().y);
    paint_checkbox(painter, check_center, *checked, enabled);

    painter.text(
        pos2(rect.left() + 48.0, rect.top() + 22.0),
        Align2::LEFT_CENTER,
        match lang {
            Lang::Ru => "Настройки",
            Lang::En => "Settings",
        },
        theme::semi_font(14.0),
        if enabled { theme::text() } else { theme::dim() },
    );
    let summary_clip = egui::Rect::from_min_max(
        pos2(rect.left() + 48.0, rect.top() + 36.0),
        pos2(rect.right() - 16.0, rect.bottom() - 6.0),
    );
    painter.with_clip_rect(summary_clip).text(
        pos2(rect.left() + 48.0, rect.top() + 43.0),
        Align2::LEFT_CENTER,
        summary,
        theme::regular_font(11.5),
        if enabled {
            theme::muted()
        } else {
            theme::dim()
        },
    );

    if enabled && response.clicked() {
        *checked = !*checked;
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn instance_row(
    ui: &mut Ui,
    instance: &migrate::ForeignInstance,
    checked: &mut bool,
    enabled: bool,
    lang: Lang,
) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 37.0), Sense::click());
    let hovered = response.hovered() && enabled;
    if hovered {
        ui.painter()
            .rect_filled(rect, Rounding::same(7.0), theme::card_hover());
    }
    paint_checkbox(
        ui.painter(),
        pos2(rect.left() + 16.0, rect.center().y),
        *checked,
        enabled,
    );

    let loader = if instance.loader == Loader::Vanilla {
        "Vanilla".to_owned()
    } else if instance.loader_version.is_empty() {
        instance.loader.name().to_owned()
    } else {
        format!("{} {}", instance.loader.name(), instance.loader_version)
    };
    let meta = if lang == Lang::Ru {
        format!("{} · {} · модов: {}", instance.mc, loader, instance.mods)
    } else {
        format!("{} · {} · {} mods", instance.mc, loader, instance.mods)
    };
    let meta_galley = ui.painter().layout_no_wrap(
        meta,
        theme::regular_font(10.5),
        if enabled {
            theme::muted()
        } else {
            theme::dim()
        },
    );
    let meta_left = rect.right() - meta_galley.size().x - 12.0;
    ui.painter().galley(
        pos2(meta_left, rect.center().y - meta_galley.size().y / 2.0),
        meta_galley,
        theme::muted(),
    );

    let name_clip = egui::Rect::from_min_max(
        pos2(rect.left() + 32.0, rect.top()),
        pos2(meta_left - 10.0, rect.bottom()),
    );
    ui.painter().with_clip_rect(name_clip).text(
        pos2(rect.left() + 32.0, rect.center().y),
        Align2::LEFT_CENTER,
        &instance.name,
        theme::regular_font(12.5),
        if enabled { theme::text() } else { theme::dim() },
    );

    if enabled && response.clicked() {
        *checked = !*checked;
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}

fn checkbox_control(ui: &mut Ui, checked: &mut bool, enabled: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(vec2(20.0, 20.0), Sense::click());
    paint_checkbox(ui.painter(), rect.center(), *checked, enabled);
    if enabled && response.clicked() {
        *checked = !*checked;
    }
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn paint_checkbox(painter: &egui::Painter, center: egui::Pos2, checked: bool, enabled: bool) {
    let rect = egui::Rect::from_center_size(center, vec2(18.0, 18.0));
    if checked {
        painter.rect_filled(
            rect,
            Rounding::same(5.0),
            if enabled {
                theme::accent()
            } else {
                theme::accent_dark()
            },
        );
        let color = if enabled {
            theme::on_accent()
        } else {
            theme::accent().gamma_multiply(0.65)
        };
        painter.line_segment(
            [
                pos2(rect.left() + 4.2, rect.center().y + 0.2),
                pos2(rect.center().x - 0.8, rect.bottom() - 4.8),
            ],
            Stroke::new(1.9, color),
        );
        painter.line_segment(
            [
                pos2(rect.center().x - 0.8, rect.bottom() - 4.8),
                pos2(rect.right() - 3.8, rect.top() + 4.6),
            ],
            Stroke::new(1.9, color),
        );
    } else {
        painter.rect_filled(rect, Rounding::same(5.0), theme::card());
        painter.rect_stroke(
            rect,
            Rounding::same(5.0),
            Stroke::new(
                1.2,
                if enabled {
                    theme::border()
                } else {
                    theme::border_soft()
                },
            ),
        );
    }
}

fn progress_bar(ui: &mut Ui, fraction: f32) {
    let width = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(vec2(width, 8.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(4.0), theme::card());
    let filled = egui::Rect::from_min_size(
        rect.min,
        vec2(rect.width() * fraction.clamp(0.0, 1.0), rect.height()),
    );
    ui.painter()
        .rect_filled(filled, Rounding::same(4.0), theme::accent());
}

fn paint_big_check(ui: &mut Ui, success: bool) {
    ui.vertical_centered(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(54.0, 54.0), Sense::hover());
        let color = if success {
            theme::accent()
        } else {
            theme::red()
        };
        ui.painter()
            .circle_filled(rect.center(), 26.0, color.gamma_multiply(0.16));
        if success {
            ui.painter().line_segment(
                [
                    pos2(rect.left() + 15.0, rect.center().y),
                    pos2(rect.center().x - 2.0, rect.bottom() - 16.0),
                ],
                Stroke::new(3.0, color),
            );
            ui.painter().line_segment(
                [
                    pos2(rect.center().x - 2.0, rect.bottom() - 16.0),
                    pos2(rect.right() - 13.0, rect.top() + 17.0),
                ],
                Stroke::new(3.0, color),
            );
        } else {
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                "!",
                theme::bold_font(28.0),
                color,
            );
        }
    });
}

fn summary_line(ui: &mut Ui, text: &str) {
    ui.label(
        RichText::new(text)
            .font(theme::regular_font(12.5))
            .color(theme::text()),
    );
    ui.add_space(3.0);
}

fn stage_label(lang: Lang, stage: Stage) -> &'static str {
    match (lang, stage) {
        (Lang::Ru, Stage::CopyLauncher) => "Копирование лаунчера",
        (Lang::Ru, Stage::Shortcuts) => "Создание ярлыков",
        (Lang::Ru, Stage::Scanning) => "Подготовка файлов",
        (Lang::Ru, Stage::Copying) => "Перенос инстансов",
        (Lang::Ru, Stage::Finalizing) => "Завершение",
        (Lang::En, Stage::CopyLauncher) => "Copying the launcher",
        (Lang::En, Stage::Shortcuts) => "Creating shortcuts",
        (Lang::En, Stage::Scanning) => "Preparing files",
        (Lang::En, Stage::Copying) => "Migrating instances",
        (Lang::En, Stage::Finalizing) => "Finishing up",
    }
}

fn stage_fraction(stage: Stage) -> f32 {
    match stage {
        Stage::CopyLauncher => 0.06,
        Stage::Shortcuts => 0.14,
        Stage::Scanning => 0.20,
        Stage::Copying => 0.22,
        Stage::Finalizing => 0.95,
    }
}

fn accent_button(ui: &mut Ui, label: &str, enabled: bool, width: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, 38.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    if enabled {
        painter.rect_filled(
            rect,
            Rounding::same(9.0),
            if hovered {
                theme::accent_hover()
            } else {
                theme::accent()
            },
        );
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::semi_font(14.0),
            theme::on_accent(),
        );
    } else {
        painter.rect_stroke(rect, Rounding::same(9.0), Stroke::new(1.0, theme::border()));
        painter.text(
            rect.center(),
            Align2::CENTER_CENTER,
            label,
            theme::regular_font(13.5),
            theme::dim(),
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn secondary_button(ui: &mut Ui, label: &str, enabled: bool, width: f32) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, 38.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    let hovered = enabled && response.hovered();
    let painter = ui.painter();
    if hovered {
        painter.rect_filled(rect, Rounding::same(9.0), theme::card_hover());
    }
    painter.rect_stroke(
        rect,
        Rounding::same(9.0),
        Stroke::new(
            1.0,
            if enabled {
                theme::border()
            } else {
                theme::border_soft()
            },
        ),
    );
    painter.text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        theme::regular_font(13.5),
        if enabled { theme::text() } else { theme::dim() },
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response
}

fn text_button(ui: &mut Ui, label: &str, enabled: bool) -> egui::Response {
    let button = egui::Button::new(RichText::new(label).font(theme::regular_font(11.5)).color(
        if enabled {
            theme::accent()
        } else {
            theme::dim()
        },
    ))
    .frame(false);
    ui.add_enabled_ui(enabled, |ui| ui.add(button)).inner
}

fn lang_button(ui: &mut Ui, label: &str, active: bool) -> egui::Response {
    let button = egui::Button::new(RichText::new(label).font(theme::semi_font(11.5)).color(
        if active {
            theme::accent()
        } else {
            theme::muted()
        },
    ))
    .frame(false);
    ui.add(button)
}

fn launcher_color(kind: LauncherKind) -> Color32 {
    match kind {
        LauncherKind::Prism => Color32::from_rgb(121, 92, 196),
        LauncherKind::MultiMc => Color32::from_rgb(70, 130, 180),
        LauncherKind::PolyMc => Color32::from_rgb(226, 126, 58),
        LauncherKind::CurseForge => Color32::from_rgb(235, 80, 45),
        LauncherKind::Modrinth => Color32::from_rgb(27, 217, 106),
        LauncherKind::AstralRinth => Color32::from_rgb(163, 84, 236),
        LauncherKind::AtLauncher => Color32::from_rgb(34, 160, 150),
        LauncherKind::GdLauncher => Color32::from_rgb(120, 88, 200),
        LauncherKind::SkLauncher => Color32::from_rgb(42, 150, 125),
        LauncherKind::Official => Color32::from_rgb(84, 160, 84),
        LauncherKind::TLauncher => Color32::from_rgb(56, 132, 220),
        LauncherKind::Hmcl => Color32::from_rgb(60, 160, 185),
        LauncherKind::Manual => Color32::from_rgb(90, 98, 112),
    }
}

fn settings_summary(lang: Lang, settings: &MigratedSettings) -> String {
    if !settings.is_meaningful() {
        return match lang {
            Lang::Ru => "Не найдено у этого лаунчера".to_owned(),
            Lang::En => "Nothing found in this launcher".to_owned(),
        };
    }
    let mut parts = Vec::new();
    if let Some(memory) = settings.memory_mb {
        parts.push(format!(
            "{} {}",
            match lang {
                Lang::Ru => "Память",
                Lang::En => "Memory",
            },
            format_memory(lang, memory)
        ));
    }
    if let Some(java) = &settings.java_path {
        let name = Path::new(java)
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| java.clone());
        parts.push(format!("Java: {name}"));
    }
    if !settings.accounts.is_empty() {
        let names = settings
            .accounts
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<_>>()
            .join(", ");
        let suffix = if settings.accounts.len() > 3 {
            "…"
        } else {
            ""
        };
        parts.push(format!(
            "{}: {names}{suffix}",
            match lang {
                Lang::Ru => "Аккаунты",
                Lang::En => "Accounts",
            }
        ));
    }
    parts.join(" · ")
}

fn format_memory(lang: Lang, mb: u32) -> String {
    let (gb, mib) = match lang {
        Lang::Ru => ("ГБ", "МБ"),
        Lang::En => ("GB", "MB"),
    };
    if mb % 1024 == 0 && mb >= 1024 {
        format!("{} {gb}", mb / 1024)
    } else {
        format!("{mb} {mib}")
    }
}

fn plural_instances(lang: Lang, count: usize) -> &'static str {
    match lang {
        Lang::Ru => {
            let tail = count % 100;
            if (11..=14).contains(&tail) {
                "инстансов"
            } else {
                match count % 10 {
                    1 => "инстанс",
                    2..=4 => "инстанса",
                    _ => "инстансов",
                }
            }
        }
        Lang::En => {
            if count == 1 {
                "instance"
            } else {
                "instances"
            }
        }
    }
}

fn default_install_dir() -> PathBuf {
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("Programs").join("Ferrum");
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        return PathBuf::from(home).join("Ferrum");
    }
    PathBuf::from("Ferrum")
}
