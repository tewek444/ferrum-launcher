use crate::i18n::tr;
use crate::mc::{self, InstallMsg, JavaInfo};
use crate::model::{
    is_valid_username, now_secs, Data, DefaultOptionsMode, Instance, InstanceTabs, Loader, Paths,
};
pub use crate::model::InstanceTab;
use crate::net::Http;
use crate::theme;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Home,
    Library,
    Instance,
    Create,
    Settings,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ContentFilter {
    bits: u8,
}

impl Default for ContentFilter {
    fn default() -> Self {
        Self::ALL
    }
}

impl ContentFilter {
    pub const MODS: u8 = 1;
    pub const SHADERS: u8 = 2;
    pub const RESOURCE_PACKS: u8 = 4;
    pub const ENABLED: u8 = 8;
    pub const DISABLED: u8 = 16;
    const TYPES: u8 = Self::MODS | Self::SHADERS | Self::RESOURCE_PACKS;
    const STATES: u8 = Self::ENABLED | Self::DISABLED;
    pub const ALL: Self = Self { bits: 0 };

    pub fn is_all(self) -> bool {
        self.bits == 0
    }

    pub fn has(self, bit: u8) -> bool {
        self.bits & bit != 0
    }

    pub fn toggle(&mut self, bit: u8) {
        self.bits ^= bit;
    }

    pub fn bits(self) -> u8 {
        self.bits
    }

    pub fn from_bits(bits: u8) -> Self {
        Self {
            bits: bits & (Self::TYPES | Self::STATES),
        }
    }

    pub fn matches(self, entry: &crate::modrinth::ContentEntry) -> bool {
        let types = self.bits & Self::TYPES;
        let type_ok = if types == 0 {
            true
        } else {
            match entry.project_type.as_str() {
                "mod" | "" => types & Self::MODS != 0,
                "shader" => types & Self::SHADERS != 0,
                "resourcepack" => types & Self::RESOURCE_PACKS != 0,
                _ => types == Self::TYPES,
            }
        };
        let states = self.bits & Self::STATES;
        let state_ok = if states == 0 {
            true
        } else if entry.enabled {
            states & Self::ENABLED != 0
        } else {
            states & Self::DISABLED != 0
        };
        type_ok && state_ok
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ContentSort {
    #[default]
    NameAsc,
    NameDesc,
    Newest,
    Oldest,
}

impl ContentSort {
    pub fn code(self) -> &'static str {
        match self {
            ContentSort::NameAsc => "name_asc",
            ContentSort::NameDesc => "name_desc",
            ContentSort::Newest => "newest",
            ContentSort::Oldest => "oldest",
        }
    }

    pub fn from_code(code: &str) -> Self {
        Self::from_code_or(code, ContentSort::NameAsc)
    }

    pub fn from_code_or(code: &str, fallback: Self) -> Self {
        match code {
            "name_asc" => ContentSort::NameAsc,
            "name_desc" => ContentSort::NameDesc,
            "newest" => ContentSort::Newest,
            "oldest" => ContentSort::Oldest,
            _ => fallback,
        }
    }
}

#[derive(Clone)]
pub struct ScreenshotItem {
    pub path: String,
    pub name: String,
    pub modified: u64,
    pub size: u64,
}

pub struct ScreenshotsCache {
    pub instance_id: String,
    pub dir: String,
    pub files: Vec<ScreenshotItem>,
    pub last_scan: Instant,
    pub signature: u64,
}

#[derive(Clone)]
pub struct ScreenshotDeleteRequest {
    pub path: String,
    pub name: String,
}

#[derive(Clone)]
pub struct ImageViewerState {
    pub path: String,
    pub name: String,
    pub zoom: f32,
    pub offset: egui::Vec2,
}

#[derive(Clone)]
pub struct DropPendingMod {
    pub source: std::path::PathBuf,
    pub target: std::path::PathBuf,
    pub name: String,
    pub reason: String,
}

#[derive(Clone)]
pub struct DropConfirmState {
    pub files: Vec<DropPendingMod>,
}

#[derive(Clone)]
pub struct ContentVersionPicker {
    pub instance_id: String,
    pub project_id: String,
    pub title: String,
    pub project_type: String,
    pub icon_url: Option<String>,
    pub current_version_id: String,
    pub versions: Vec<crate::modrinth::Version>,
    pub loading: bool,
    pub error: Option<String>,
    pub seq: u64,
    pub instance_mc: String,
    pub instance_loader: Option<String>,
    pub selected_version_id: String,
    pub version_search: String,
    pub show_incompatible: bool,
}

impl ContentVersionPicker {
    pub fn compatible(&self, version: &crate::modrinth::Version) -> bool {
        if self.project_type != "mod" {
            return true;
        }
        let mc_ok = version.game_versions.is_empty()
            || version
                .game_versions
                .iter()
                .any(|mc| mc.eq_ignore_ascii_case(&self.instance_mc));
        let loader_ok = self
            .instance_loader
            .as_deref()
            .map(|loader| {
                version.loaders.is_empty()
                    || version
                        .loaders
                        .iter()
                        .any(|item| item.eq_ignore_ascii_case(loader))
            })
            .unwrap_or(true);
        mc_ok && loader_ok
    }
}

#[derive(Clone)]
pub struct ContentMenuState {
    pub instance_id: String,
    pub key: String,
    pub entry: crate::modrinth::ContentEntry,
    pub anchor: egui::Rect,
    pub bounds: egui::Rect,
}

#[derive(Clone)]
pub struct ContentTitleSelection {
    pub instance_id: String,
    pub key: String,
    pub title: String,
    pub anchor: usize,
    pub focus: usize,
    pub rect: egui::Rect,
}

impl ContentTitleSelection {
    pub fn range(&self) -> (usize, usize) {
        if self.anchor <= self.focus {
            (self.anchor, self.focus)
        } else {
            (self.focus, self.anchor)
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let (start, end) = self.range();
        if start >= end {
            return None;
        }
        let text: String = self.title.chars().skip(start).take(end - start).collect();
        (!text.is_empty()).then_some(text)
    }
}

pub struct ContentCache {
    pub instance_id: String,
    pub entries: Vec<crate::modrinth::ContentEntry>,
    pub keys: HashSet<String>,
    pub key_index: HashMap<String, usize>,
}
pub struct ContentVisibleCache {
    pub instance_id: String,
    pub filter: ContentFilter,
    pub sort: ContentSort,
    pub query: String,
    pub indices: Vec<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CreateStep {
    Choose,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum VersionMode {
    Stable,
    Latest,
    Other,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    Appearance,
    Language,
    Defaults,
    Java,
    Resources,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    Idle,
    Checking,
    UpToDate,
    Available { version: String, url: String },
    Failed,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeChoice {
    Oled,
    Light,
    System,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CatalogSource {
    Modrinth,
    CurseForge,
    Horizon,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CatalogSort {
    Relevance,
    Downloads,
    Newest,
    Updated,
}

impl CatalogSort {
    pub fn label(self) -> &'static str {
        match self {
            CatalogSort::Relevance => "Relevance",
            CatalogSort::Downloads => "Downloads",
            CatalogSort::Newest => "Newest",
            CatalogSort::Updated => "Updated",
        }
    }
}

pub struct CreateForm {
    pub name: String,
    pub mc: String,
    pub loader: Loader,
    pub loader_version: String,
    pub version_mode: VersionMode,
    pub icon_path: Option<String>,
    pub icon_picker: bool,
    pub error: Option<String>,
    pub mc_touched: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileSort {
    Name,
    Modified,
    Size,
}

#[derive(Clone, Debug)]
pub struct FileItem {
    pub name: String,
    pub is_dir: bool,
    pub size: u64,
    pub modified: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum InstanceSettingsTab {
    General,
    Launch,
    Hooks,
    Tabs,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
struct PersistedJob {
    instance_id: String,
    launch_after: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CatalogProjectTab {
    Description,
    Gallery,
    Versions,
}

#[derive(Clone)]
pub struct CatalogState {
    pub instance_id: String,
    pub project_type: String,
    pub query: String,
    pub results: Vec<crate::modrinth::SearchHit>,
    pub total_hits: u32,
    pub loading: bool,
    pub error: Option<String>,
    pub seq: u64,
    pub source: CatalogSource,
    pub sort: CatalogSort,
    pub category: Option<String>,
    pub page: u32,
    pub icon_paths: HashMap<String, String>,
    pub categories: Vec<(String, String)>,
    pub categories_for: Option<(CatalogSource, String)>,
    pub categories_seq: u64,
    pub project: Option<CatalogProjectView>,
    pub project_tab: CatalogProjectTab,
    pub project_versions_limit: usize,
    pub project_version_type: Option<String>,
    pub project_changelog: Option<String>,
    /// Set when the user edits the query; the search fires after a short pause.
    pub query_edit_at: Option<Instant>,
}

#[derive(Clone)]
pub struct CatalogProjectView {
    pub hit: crate::modrinth::SearchHit,
    pub project: Option<crate::modrinth::Project>,
    pub versions: Vec<crate::modrinth::Version>,
    pub loading: bool,
    pub error: Option<String>,
}

#[derive(Clone)]
pub struct ContentDeleteRequest {
    pub instance_id: String,
    pub entries: Vec<crate::modrinth::ContentEntry>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ContentJobPhase {
    Running,
    Queued,
}

struct ContentJob {
    key: String,
    project_key: String,
    run: Box<dyn FnOnce() -> Result<String, String> + Send>,
}

struct ContentActive {
    key: String,
    project_key: String,
}

pub struct InstanceSettingsDraft {
    pub id: String,
    pub tab: InstanceSettingsTab,
    pub name: String,
    pub icon_path: Option<String>,
    pub memory_override: bool,
    pub memory_mb: u32,
    pub java_override: bool,
    pub java_path: String,
    pub jvm_args: String,
    pub game_args: String,
    pub env_vars: String,
    pub resolution_override: bool,
    pub width: String,
    pub height: String,
    pub fullscreen: bool,
    pub disable_logs: bool,
    pub hook_pre: String,
    pub hook_wrapper: String,
    pub hook_post: String,
    pub tabs: Option<InstanceTabs>,
    pub confirm_delete: bool,
}

impl Default for CreateForm {
    fn default() -> Self {
        Self {
            name: String::new(),
            mc: "1.21.11".to_owned(),
            loader: Loader::Fabric,
            loader_version: String::new(),
            version_mode: VersionMode::Stable,
            icon_path: None,
            icon_picker: false,
            error: None,
            mc_touched: false,
        }
    }
}

pub struct InstallUi {
    pub instance_id: String,
    pub phase: String,
    pub current: u64,
    pub total: u64,
    pub error: Option<String>,
    pub done: bool,
    pub launch_after: bool,
    pub done_at: Option<Instant>,
}

impl InstallUi {
    fn new(inst: &Instance, launch_after: bool) -> Self {
        Self {
            instance_id: inst.id.clone(),
            phase: "Preparing".to_owned(),
            current: 0,
            total: 0,
            error: None,
            done: false,
            launch_after,
            done_at: None,
        }
    }
}

const GAME_SESSION_FILE: &str = "game-session.json";

#[derive(Serialize, Deserialize)]
struct GameSessionState {
    instance_id: String,
    pid: u32,
    started_unix: u64,
}

fn game_session_path(paths: &Paths, inst: &Instance) -> std::path::PathBuf {
    paths.instance_dir(inst).join(GAME_SESSION_FILE)
}

pub struct RunningGame {
    pub instance_id: String,
    pub pid: u32,
    pub child: Option<Child>,
    pub started: Instant,
    pub session_path: std::path::PathBuf,
}

impl RunningGame {
    pub fn exited(&mut self) -> bool {
        if let Some(child) = &mut self.child {
            match child.try_wait() {
                Ok(Some(_)) => true,
                Ok(None) => false,
                Err(_) => true,
            }
        } else {
            !crate::win::process_alive(self.pid)
        }
    }
}

pub enum Event {
    InstallPhase {
        id: String,
        phase: String,
    },
    InstallProgress {
        id: String,
        current: u64,
        total: u64,
    },
    InstallDone {
        id: String,
        version: String,
    },
    InstallError {
        id: String,
        message: String,
    },
    Versions(Vec<String>),
    LoaderVersions {
        loader: Loader,
        mc: String,
        result: Result<Vec<String>, String>,
    },
    CatalogResults {
        seq: u64,
        result: Result<crate::modrinth::SearchResponse, String>,
    },
    CatalogProject {
        project_id: String,
        result: Result<(crate::modrinth::Project, Vec<crate::modrinth::Version>), String>,
    },
    CatalogCategories {
        seq: u64,
        result: Result<Vec<(String, String)>, String>,
    },
    CatalogIcon {
        url: String,
        path: String,
    },
    ContentDone {
        result: Result<String, String>,
    },
    ContentIcon {
        url: String,
        path: String,
    },
    ContentMeta {
        instance_id: String,
    },
    ContentVersions {
        seq: u64,
        result: Result<Vec<crate::modrinth::Version>, String>,
    },
    HorizonIndex(Result<crate::horizon_mods::HorizonIndex, String>),
    GameLaunched {
        id: String,
        seq: u64,
        world: bool,
        outcome: LaunchOutcome,
    },
    UpdateCheck {
        result: Result<(String, String), String>,
    },
    ScreenshotThumb {
        key: String,
        image: Option<egui::ColorImage>,
    },
    ViewerImage {
        path: String,
        image: Option<egui::ColorImage>,
    },
}

#[derive(Deserialize)]
struct GithubRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    html_url: String,
}

fn version_is_newer(latest: &str, current: &str) -> bool {
    let parse = |text: &str| -> Vec<u64> {
        text.trim()
            .trim_start_matches(['v', 'V'])
            .split(|ch: char| !ch.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse::<u64>().ok())
            .collect()
    };
    let latest = parse(latest);
    let current = parse(current);
    if latest.is_empty() {
        return false;
    }
    let len = latest.len().max(current.len());
    for index in 0..len {
        let a = latest.get(index).copied().unwrap_or(0);
        let b = current.get(index).copied().unwrap_or(0);
        if a != b {
            return a > b;
        }
    }
    false
}

pub enum LaunchOutcome {
    Started(std::process::Child),
    NeedsInstall,
    Failed(String),
}

pub struct App {
    pub data: Data,
    pub paths: Paths,
    pub http: Arc<Http>,
    pub page: Page,
    pub previous_page: Option<Page>,
    pub selected: Option<String>,
    pub tab: InstanceTab,
    pub account_editing: bool,
    pub account_buf: String,
    pub account_menu: bool,
    pub language_search: String,
    pub account_modal: bool,
    pub create: CreateForm,
    pub create_step: CreateStep,
    pub settings_tab: SettingsTab,
    pub theme_choice: ThemeChoice,
    pub pending_theme: Option<ThemeChoice>,
    pub advanced_rendering: bool,
    pub os_version: String,
    pub update_status: UpdateStatus,
    pub java_list: Vec<JavaInfo>,
    pub mc_versions: Vec<String>,
    pub loader_versions: Vec<String>,
    pub loader_versions_for: Option<(Loader, String)>,
    pub instance_draft: Option<InstanceSettingsDraft>,
    pub files_path: String,
    pub files_selected: Option<String>,
    pub files_search: String,
    pub files_sort: FileSort,
    pub files_sort_desc: bool,
    pub files_cache: Option<(String, Vec<FileItem>, Instant)>,
    pub files_new_folder: Option<String>,
    pub files_rename: Option<(String, String)>,
    pub files_delete: Option<String>,
    pub textures: HashMap<String, egui::TextureHandle>,
    pub world_delete_confirm: Option<(String, String)>,
    pub catalog: Option<CatalogState>,
    pub catalog_sort_open: bool,
    content_queue: VecDeque<ContentJob>,
    content_active: Option<ContentActive>,
    pub installs: Vec<InstallUi>,
    pub running: Option<RunningGame>,
    pub launching: Option<String>,
    pub launch_seq: u64,
    pub server: Option<crate::server::RunningServer>,
    pub server_settings_open: bool,
    pub server_stats_open: bool,
    pub server_settings_draft: Option<(String, crate::server::ServerConfig)>,
    pub server_stop_at: Option<Instant>,
    pub server_command: String,
    pub server_disk: Option<(String, u64, u64, Instant)>,
    pub address_copied_at: Option<Instant>,
    pub server_logs_cache: Option<(String, Vec<String>)>,
    pub logs_fab_open: bool,
    pub logs_clear: Option<(String, u64)>,
    pub logs_scroll_bottom: bool,
    pub java: Option<JavaInfo>,
    pub mod_search: String,
    pub content_filter: ContentFilter,
    pub content_sort: ContentSort,
    pub content_sort_open: bool,
    pub content_selected: HashSet<String>,
    pub content_icons: HashMap<String, String>,
    pub content_icons_pending: HashSet<String>,
    pub content_meta_pending: HashSet<String>,
    pub content_version_picker: Option<ContentVersionPicker>,
    pub horizon_index: Option<crate::horizon_mods::HorizonIndex>,
    pub horizon_index_loading: bool,
    pub horizon_index_error: Option<String>,
    pub content_menu: Option<ContentMenuState>,
    pub content_title_selection: Option<ContentTitleSelection>,
    pub content_delete: Option<ContentDeleteRequest>,
    pub content_cache: Option<Arc<ContentCache>>,
    pub content_signature: Option<(String, u64, Instant)>,
    pub content_heal_tried: HashSet<String>,
    pub content_visible_cache: Option<Arc<ContentVisibleCache>>,
    pub content_table_rect: Option<egui::Rect>,
    pub drop_confirm: Option<DropConfirmState>,
    pub screenshots: Option<ScreenshotsCache>,
    pub screenshot_pending: HashSet<String>,
    pub screenshot_failed: HashMap<String, Instant>,
    pub screenshot_search: String,
    pub screenshot_sort: ContentSort,
    pub screenshot_sort_open: bool,
    pub screenshot_menu: Option<String>,
    pub screenshot_delete: Option<ScreenshotDeleteRequest>,
    pub image_viewer: Option<ImageViewerState>,
    pub tx: Sender<Event>,
    pub rx: Receiver<Event>,
    pub titlebar_dark: bool,
    pub window_centered: bool,
    pub instance_view_epoch: u64,
    pub instance_scroll_reset: bool,
    pub tray_restore: Arc<AtomicBool>,
    pub tray_quit: Arc<AtomicBool>,
    #[cfg(windows)]
    pub tray: Option<tray_icon::TrayIcon>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let paths = Paths::detect();
        let mut data = Data::load(&paths);
        crate::migrate::repair_playtimes(&mut data);
        crate::model::sync_instance_folders(&mut data, &paths);
        crate::i18n::set_lang(crate::i18n::lang_from_code(&data.lang));
        let theme_choice = match data.theme.as_str() {
            "light" => ThemeChoice::Light,
            "system" => ThemeChoice::System,
            _ => ThemeChoice::Oled,
        };
        theme::set_mode(match theme_choice {
            ThemeChoice::Light => theme::Mode::Light,
            ThemeChoice::System => theme::Mode::System,
            ThemeChoice::Oled => theme::Mode::Oled,
        });
        if theme_choice == ThemeChoice::Oled {
            data.theme = "dark".to_owned();
        }
        theme::install_fonts(&cc.egui_ctx);
        theme::install_style(&cc.egui_ctx);

        let _ = data.save(&paths);
        let account_buf = data.account.clone();
        let http = Arc::new(Http::new());
        let (tx, rx) = mpsc::channel();
        let java = mc::detect_java(17, data.java_path.as_deref());

        let mut page = Page::Home;
        let mut selected = None;
        let mut previous_page = None;
        let mut create_step = CreateStep::Choose;
        match std::env::var("FERRUM_PAGE").as_deref() {
            Ok("create") => {
                page = Page::Create;
                previous_page = Some(Page::Home);
            }
            Ok("create-custom") => {
                page = Page::Create;
                previous_page = Some(Page::Home);
                create_step = CreateStep::Custom;
            }
            Ok("settings") => {
                page = Page::Settings;
                previous_page = Some(Page::Home);
            }
            Ok("instance") => {
                if let Some(inst) = data.instances.first() {
                    page = Page::Instance;
                    selected = Some(inst.id.clone());
                }
            }
            Ok("library") => page = Page::Library,
            _ => {}
        }
        let tab = match std::env::var("FERRUM_TAB").as_deref() {
            Ok("files") => InstanceTab::Files,
            Ok("screenshots") => InstanceTab::Screenshots,
            Ok("worlds") => InstanceTab::Worlds,
            Ok("server") => InstanceTab::Server,
            Ok("logs") => InstanceTab::Logs,
            _ => InstanceTab::Content,
        };
        let content_sort = ContentSort::from_code(&data.content_sort);
        let content_filter = ContentFilter::from_bits(data.content_filter);
        let screenshot_sort = ContentSort::from_code_or(&data.screenshot_sort, ContentSort::Newest);
        let java_list = mc::detect_all_java();
        let mc_versions = vec![
            "1.21.11".to_owned(),
            "1.21.8".to_owned(),
            "1.21.4".to_owned(),
            "1.21.1".to_owned(),
            "1.20.1".to_owned(),
            "1.16.5".to_owned(),
            "1.12.2".to_owned(),
            "1.8.9".to_owned(),
        ];

        {
            let http = http.clone();
            let tx = tx.clone();
            std::thread::spawn(move || {
                if let Ok(versions) = mc::manifest_versions(&http) {
                    let _ = tx.send(Event::Versions(versions));
                }
            });
        }

        let mut app = Self {
            data,
            paths,
            http,
            page,
            previous_page,
            selected,
            tab,
            account_editing: false,
            account_buf,
            account_menu: false,
            language_search: String::new(),
            account_modal: false,
            create: CreateForm::default(),
            create_step,
            settings_tab: SettingsTab::Appearance,
            theme_choice,
            pending_theme: None,
            advanced_rendering: true,
            os_version: detect_os_version(),
            update_status: UpdateStatus::Idle,
            java_list,
            mc_versions,
            loader_versions: Vec::new(),
            loader_versions_for: None,
            instance_draft: None,
            files_path: String::new(),
            files_selected: None,
            files_search: String::new(),
            files_sort: FileSort::Name,
            files_sort_desc: false,
            files_cache: None,
            files_new_folder: None,
            files_rename: None,
            files_delete: None,
            textures: HashMap::new(),
            world_delete_confirm: None,
            catalog: None,
            catalog_sort_open: false,
            content_queue: VecDeque::new(),
            content_active: None,
            installs: Vec::new(),
            running: None,
            launching: None,
            launch_seq: 0,
            server: None,
            server_settings_open: false,
            server_stats_open: false,
            server_settings_draft: None,
            server_stop_at: None,
            server_command: String::new(),
            server_disk: None,
            address_copied_at: None,
            server_logs_cache: None,
            logs_fab_open: false,
            logs_clear: None,
            logs_scroll_bottom: false,
            java,
            mod_search: String::new(),
            content_filter,
            content_sort,
            content_sort_open: false,
            content_selected: HashSet::new(),
            content_title_selection: None,
            content_icons: HashMap::new(),
            content_icons_pending: HashSet::new(),
            content_meta_pending: HashSet::new(),
            content_version_picker: None,
            horizon_index: None,
            horizon_index_loading: false,
            horizon_index_error: None,
            content_menu: None,
            content_delete: None,
            content_cache: None,
            content_signature: None,
            content_heal_tried: HashSet::new(),
            content_visible_cache: None,
            content_table_rect: None,
            drop_confirm: None,
            screenshots: None,
            screenshot_pending: HashSet::new(),
            screenshot_failed: HashMap::new(),
            screenshot_search: String::new(),
            screenshot_sort,
            screenshot_sort_open: false,
            screenshot_menu: None,
            screenshot_delete: None,
            image_viewer: None,
            tx,
            rx,
            titlebar_dark: false,
            window_centered: false,
            instance_view_epoch: 0,
            instance_scroll_reset: false,
            tray_restore: Arc::new(AtomicBool::new(false)),
            tray_quit: Arc::new(AtomicBool::new(false)),
            #[cfg(windows)]
            tray: None,
        };
        app.resume_jobs();
        app.reattach_server();
        app.reattach_game();
        app.check_updates(&cc.egui_ctx);
        app
    }

    pub fn check_updates(&mut self, ctx: &egui::Context) {
        if self.update_status == UpdateStatus::Checking {
            return;
        }
        self.update_status = UpdateStatus::Checking;
        let http = self.http.clone();
        let tx = self.tx.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let result = http
                .get_json_headers::<GithubRelease>(
                    "https://api.github.com/repos/tewek444/ferrum-launcher/releases/latest",
                    &[
                        ("User-Agent", "FerrumLauncher"),
                        ("Accept", "application/vnd.github+json"),
                    ],
                )
                .map(|release| (release.tag_name, release.html_url));
            let _ = tx.send(Event::UpdateCheck { result });
            ctx.request_repaint();
        });
    }

    fn reattach_server(&mut self) {
        if self.server.is_some() {
            return;
        }
        for inst in self.data.instances.clone() {
            if let Some(server) = crate::server::attach(&inst, &self.paths) {
                self.server = Some(server);
                self.server_stop_at = None;
                break;
            }
        }
    }

    fn reattach_game(&mut self) {
        if self.running.is_some() {
            return;
        }
        for inst in self.data.instances.clone() {
            let path = game_session_path(&self.paths, &inst);
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let Ok(state) = serde_json::from_str::<GameSessionState>(&text) else {
                let _ = std::fs::remove_file(&path);
                continue;
            };
            if state.instance_id != inst.id {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            let alive = crate::win::process_start_unix(state.pid)
                .map(|created| created.abs_diff(state.started_unix) <= 5)
                .unwrap_or(false);
            if !alive {
                let _ = std::fs::remove_file(&path);
                continue;
            }
            let elapsed = now_secs().saturating_sub(state.started_unix);
            let started = Instant::now()
                .checked_sub(Duration::from_secs(elapsed))
                .unwrap_or_else(Instant::now);
            self.running = Some(RunningGame {
                instance_id: inst.id.clone(),
                pid: state.pid,
                child: None,
                started,
                session_path: path,
            });
            break;
        }
    }

    pub fn selected_instance(&self) -> Option<Instance> {
        self.selected
            .as_deref()
            .and_then(|id| self.data.instance(id))
            .cloned()
    }

    fn reset_instance_view(&mut self) {
        self.instance_view_epoch = self.instance_view_epoch.wrapping_add(1);
        self.instance_scroll_reset = false;
        self.catalog = None;
        self.catalog_sort_open = false;
        self.content_selected.clear();
        self.content_menu = None;
        self.content_version_picker = None;
        self.content_delete = None;
        self.content_sort_open = false;
        self.instance_draft = None;
        self.files_path.clear();
        self.files_selected = None;
        self.files_search.clear();
        self.files_sort = FileSort::Name;
        self.files_sort_desc = false;
        self.files_cache = None;
        self.files_new_folder = None;
        self.files_rename = None;
        self.files_delete = None;
        self.server_settings_open = false;
        self.server_stats_open = false;
        self.server_settings_draft = None;
        self.world_delete_confirm = None;
        self.logs_fab_open = false;
        self.logs_clear = None;
        self.logs_scroll_bottom = false;
        self.mod_search.clear();
        self.content_table_rect = None;
        self.screenshots = None;
        self.screenshot_menu = None;
        self.screenshot_delete = None;
        self.screenshot_search.clear();
        self.screenshot_sort_open = false;
        self.image_viewer = None;
        self.invalidate_content_cache();
    }

    pub fn open_instance(&mut self, id: &str) {
        self.previous_page = None;
        self.selected = Some(id.to_owned());
        self.page = Page::Instance;
        self.tab = InstanceTab::Content;
        self.account_menu = false;
        self.reset_instance_view();
    }

    pub fn ensure_content_cache(&mut self, inst: &Instance) {
        let cached_signature = self
            .content_signature
            .as_ref()
            .filter(|(id, _, _)| id == &inst.id)
            .map(|(_, signature, _)| *signature);
        let fresh = self
            .content_signature
            .as_ref()
            .map(|(id, _, at)| {
                id == &inst.id && at.elapsed() < Duration::from_millis(800)
            })
            .unwrap_or(false);
        let signature = if fresh {
            cached_signature.unwrap_or_default()
        } else {
            let signature = content_signature(inst, &self.paths);
            self.content_signature =
                Some((inst.id.clone(), signature, Instant::now()));
            signature
        };
        let valid = self
            .content_cache
            .as_ref()
            .map(|cache| {
                cache.instance_id == inst.id && cached_signature == Some(signature)
            })
            .unwrap_or(false);
        if valid {
            return;
        }
        let entries = crate::modrinth::ensure_content_entries(&self.paths, inst);
        let mut entries = entries;
        if inst.loader.is_horizon() {
            self.ensure_horizon_index();
            if let Some(index) = self.horizon_index.as_ref() {
                for entry in entries.iter_mut() {
                    let Some(id) = entry.project_id.strip_prefix("hz:") else {
                        continue;
                    };
                    let Some(project) = index.projects.iter().find(|project| project.id == id)
                    else {
                        continue;
                    };
                    entry.title = project.name.clone();
                    entry.icon_url = project.icon.clone();
                    entry.author = "Horizon".to_owned();
                    if let Some(version) = project.latest() {
                        entry.version_number = version.version.clone();
                    }
                }
            }
        } else if !self.content_heal_tried.contains(&inst.id) {
            let version_ids: Vec<String> = entries
                .iter()
                .filter(|entry| {
                    entry.project_id.starts_with("local:") && !entry.version_id.is_empty()
                })
                .map(|entry| entry.version_id.clone())
                .collect();
            if !version_ids.is_empty() {
                self.content_heal_tried.insert(inst.id.clone());
                let http = self.http.clone();
                let paths = self.paths.clone();
                let inst = inst.clone();
                let tx = self.tx.clone();
                std::thread::spawn(move || {
                    let _ = crate::modrinth::heal_project_ids(&http, &paths, &inst, &version_ids);
                    let _ = tx.send(Event::ContentMeta {
                        instance_id: inst.id.clone(),
                    });
                });
            }
        }
        let mut keys = HashSet::with_capacity(entries.len());
        let mut key_index = HashMap::with_capacity(entries.len());
        for (index, entry) in entries.iter().enumerate() {
            let key = format!("{}:{}", entry.project_type, entry.file_name);
            keys.insert(key.clone());
            key_index.insert(key, index);
        }
        self.content_cache = Some(Arc::new(ContentCache {
            instance_id: inst.id.clone(),
            entries,
            keys,
            key_index,
        }));
        self.content_visible_cache = None;
    }

    pub fn invalidate_content_cache(&mut self) {
        self.content_cache = None;
        self.content_signature = None;
        self.content_visible_cache = None;
    }

    pub fn go_home(&mut self) {
        self.previous_page = None;
        self.page = Page::Home;
        self.selected = None;
        self.create.icon_picker = false;
        self.create.error = None;
        self.account_menu = false;
        self.catalog = None;
        self.catalog_sort_open = false;
        self.content_selected.clear();
        self.content_menu = None;
        self.content_sort_open = false;
        self.content_version_picker = None;
        self.content_delete = None;
        self.content_table_rect = None;
        self.drop_confirm = None;
        self.screenshots = None;
        self.screenshot_menu = None;
        self.screenshot_delete = None;
        self.screenshot_search.clear();
        self.screenshot_sort_open = false;
        self.image_viewer = None;
        self.instance_draft = None;
        self.files_path.clear();
        self.files_selected = None;
        self.files_search.clear();
        self.files_sort = FileSort::Name;
        self.files_sort_desc = false;
        self.files_cache = None;
        self.files_new_folder = None;
        self.files_rename = None;
        self.files_delete = None;
        self.server_settings_open = false;
        self.server_stats_open = false;
        self.server_settings_draft = None;
        self.world_delete_confirm = None;
        self.logs_fab_open = false;
        self.logs_clear = None;
        self.logs_scroll_bottom = false;
        self.invalidate_content_cache();
    }

    pub fn open_create(&mut self) {
        if self.page != Page::Create {
            self.previous_page = Some(if self.page == Page::Settings {
                self.previous_page.unwrap_or(Page::Home)
            } else {
                self.page
            });
        }
        self.page = Page::Create;
        self.catalog = None;
        self.create_step = CreateStep::Choose;
        self.create.icon_picker = false;
        self.create.icon_path = None;
        self.create.name.clear();
        self.create.loader = Loader::Fabric;
        self.create.version_mode = VersionMode::Stable;
        self.create.loader_version.clear();
        self.create.error = None;
        self.account_menu = false;
        self.fetch_loader_versions();
    }

    pub fn texture_for(&mut self, ctx: &egui::Context, path: &str) -> Option<egui::TextureId> {
        if let Some(texture) = self.textures.get(path) {
            return Some(texture.id());
        }
        let image = image::ImageReader::open(path)
            .ok()?
            .with_guessed_format()
            .ok()?
            .decode()
            .ok()?
            .to_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        let color = egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw());
        let texture = ctx.load_texture(
            format!("ferrum-icon:{path}"),
            color,
            egui::TextureOptions::LINEAR,
        );
        let id = texture.id();
        self.textures.insert(path.to_owned(), texture);
        Some(id)
    }

    fn spawn_image_job(&mut self, key: String, path: String, max_width: Option<u32>, viewer: bool) {
        self.screenshot_pending.insert(key.clone());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let image = decode_color_image(&path, max_width);
            let _ = tx.send(if viewer {
                Event::ViewerImage { path, image }
            } else {
                Event::ScreenshotThumb { key, image }
            });
        });
    }

    pub fn ensure_screenshots(&mut self, inst: &Instance) {
        let dir = self.paths.instance_dir(inst).join("screenshots");
        let dir_text = dir.display().to_string();
        let need_scan = match &self.screenshots {
            Some(cache) => {
                cache.instance_id != inst.id
                    || cache.dir != dir_text
                    || cache.last_scan.elapsed() >= Duration::from_millis(350)
            }
            None => true,
        };
        if !need_scan {
            return;
        }
        let mut files = Vec::new();
        let mut signature: u64 = 0xcbf2_9ce4_8422_2325;
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() {
                    continue;
                }
                let ext = path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.to_ascii_lowercase())
                    .unwrap_or_default();
                if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
                    continue;
                }
                let meta = entry.metadata().ok();
                let modified = meta
                    .as_ref()
                    .and_then(|meta| meta.modified().ok())
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0);
                let size = meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                for byte in name
                    .bytes()
                    .chain(modified.to_le_bytes())
                    .chain(size.to_le_bytes())
                {
                    signature = (signature ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
                }
                files.push(ScreenshotItem {
                    path: path.display().to_string(),
                    name,
                    modified,
                    size,
                });
            }
        }
        files.sort_by(|a, b| b.modified.cmp(&a.modified).then(a.name.cmp(&b.name)));
        let instance_changed = self
            .screenshots
            .as_ref()
            .map(|cache| cache.instance_id != inst.id)
            .unwrap_or(true);
        let signature_changed = self
            .screenshots
            .as_ref()
            .map(|cache| cache.signature != signature)
            .unwrap_or(true);
        if instance_changed || signature_changed {
            self.screenshot_failed.clear();
            if let Some(menu) = self.screenshot_menu.clone() {
                if !files.iter().any(|file| file.path == menu) {
                    self.screenshot_menu = None;
                }
            }
            if let Some(delete) = self.screenshot_delete.clone() {
                if !files.iter().any(|file| file.path == delete.path) {
                    self.screenshot_delete = None;
                }
            }
            if let Some(viewer) = self.image_viewer.clone() {
                if !files.iter().any(|file| file.path == viewer.path) {
                    self.image_viewer = None;
                }
            }
        }
        self.screenshots = Some(ScreenshotsCache {
            instance_id: inst.id.clone(),
            dir: dir_text,
            files,
            last_scan: Instant::now(),
            signature,
        });
    }

    pub fn screenshot_thumb(&mut self, path: &str, max_width: u32) -> Option<egui::TextureId> {
        let key = format!("thumb:{max_width}:{path}");
        if let Some(texture) = self.textures.get(&key) {
            return Some(texture.id());
        }
        if let Some(failed_at) = self.screenshot_failed.get(&key) {
            if failed_at.elapsed() < Duration::from_millis(1500) {
                return None;
            }
            self.screenshot_failed.remove(&key);
        }
        if !self.screenshot_pending.contains(&key) && self.screenshot_pending.len() < 6 {
            self.spawn_image_job(key, path.to_owned(), Some(max_width), false);
        }
        None
    }

    pub fn viewer_texture(&mut self, path: &str) -> Option<egui::TextureId> {
        let key = format!("full:{path}");
        if let Some(texture) = self.textures.get(&key) {
            return Some(texture.id());
        }
        if let Some(failed_at) = self.screenshot_failed.get(&key) {
            if failed_at.elapsed() < Duration::from_millis(1500) {
                return None;
            }
            self.screenshot_failed.remove(&key);
        }
        if !self.screenshot_pending.contains(&key) && self.screenshot_pending.len() < 6 {
            self.spawn_image_job(key, path.to_owned(), Some(4096), true);
        }
        None
    }

    pub fn delete_screenshot_file(&mut self, path: &str) -> bool {
        let ok = std::fs::remove_file(path).is_ok() || !std::path::Path::new(path).exists();
        if !ok {
            return false;
        }
        let suffixes = [format!(":{path}")];
        let full_key = format!("full:{path}");
        self.textures.retain(|key, _| {
            key != &full_key
                && !(key.starts_with("thumb:") && suffixes.iter().any(|suffix| key.ends_with(suffix)))
        });
        if let Some(cache) = self.screenshots.as_mut() {
            cache.files.retain(|item| item.path != path);
        }
        if self
            .image_viewer
            .as_ref()
            .map(|viewer| viewer.path == path)
            .unwrap_or(false)
        {
            self.image_viewer = None;
        }
        if self.screenshot_menu.as_deref() == Some(path) {
            self.screenshot_menu = None;
        }
        self.screenshot_failed.remove(&full_key);
        self.screenshot_failed
            .retain(|key, _| !(key.starts_with("thumb:") && key.ends_with(&suffixes[0])));
        true
    }

    pub fn copy_screenshot_image(&self, _ctx: &egui::Context, path: &str) {
        #[cfg(windows)]
        {
            let path = path.to_owned();
            std::thread::spawn(move || {
                let Some(image) = decode_color_image(&path, None) else {
                    return;
                };
                let width = image.size[0] as u32;
                let height = image.size[1] as u32;
                let mut rgba = Vec::with_capacity(image.pixels.len() * 4);
                for pixel in &image.pixels {
                    rgba.extend_from_slice(&pixel.to_array());
                }
                let _ = crate::win::clipboard_set_image(width, height, &rgba);
            });
        }
        #[cfg(not(windows))]
        {
            _ctx.copy_text(path.to_owned());
        }
    }

    pub fn icon_texture_for(&mut self, ctx: &egui::Context, url: &str) -> Option<egui::TextureId> {
        let path = self.content_icons.get(url).cloned().or_else(|| {
            cached_icon_path(&self.paths, url).map(|path| path.display().to_string())
        })?;
        self.texture_for(ctx, &path)
    }

    pub fn texture_size(&self, id: egui::TextureId) -> Option<egui::Vec2> {
        self.textures
            .values()
            .find(|texture| texture.id() == id)
            .map(|texture| texture.size_vec2())
    }

    pub fn ensure_content_icons(&mut self, entries: &[crate::modrinth::ContentEntry]) {
        let mut urls = Vec::new();
        for entry in entries {
            let Some(url) = entry.icon_url.as_deref() else {
                continue;
            };
            if entry.icon_local.is_some()
                || self.content_icons.contains_key(url)
                || self.content_icons_pending.contains(url)
            {
                continue;
            }
            if !urls.iter().any(|existing| existing == url) {
                urls.push(url.to_owned());
            }
        }
        if urls.is_empty() {
            return;
        }
        self.queue_content_icons(urls);
    }

    fn queue_content_icons(&mut self, urls: Vec<String>) {
        for url in &urls {
            self.content_icons_pending.insert(url.clone());
        }
        let http = self.http.clone();
        let paths = self.paths.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            for url in urls {
                let path = download_icon(&http, &paths, &url).unwrap_or_default();
                let _ = tx.send(Event::ContentIcon { url, path });
            }
        });
    }

    pub fn ensure_horizon_index(&mut self) {
        if self.horizon_index.is_some() || self.horizon_index_loading {
            return;
        }
        self.horizon_index_loading = true;
        self.horizon_index_error = None;
        let http = self.http.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = crate::horizon_mods::fetch(&http);
            let _ = tx.send(Event::HorizonIndex(result));
        });
    }

    pub fn ensure_content_metadata(
        &mut self,
        inst: &Instance,
        entries: &[crate::modrinth::ContentEntry],
    ) {
        if !entries
            .iter()
            .any(|entry| !entry.meta_checked || entry.meta_version < 3)
        {
            return;
        }
        if !self.content_meta_pending.insert(inst.id.clone()) {
            return;
        }
        let paths = self.paths.clone();
        let inst = inst.clone();
        let entries = entries.to_vec();
        let tx = self.tx.clone();
        let http = self.http.clone();
        std::thread::spawn(move || {
            let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                crate::modrinth::enrich_content_entries(&http, &paths, &inst, entries);
            }));
            let _ = tx.send(Event::ContentMeta {
                instance_id: inst.id.clone(),
            });
        });
    }

    pub fn pick_icon(&mut self, for_create: bool) {
        let picked = rfd::FileDialog::new()
            .add_filter("Images", &["png", "jpg", "jpeg", "webp"])
            .set_title("Choose instance icon")
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        let path = path.display().to_string();
        if for_create {
            self.create.icon_path = Some(path);
            self.create.icon_picker = false;
        } else if let Some(draft) = &mut self.instance_draft {
            draft.icon_path = Some(path);
        }
    }

    pub fn open_instance_settings(&mut self, id: &str) {
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        self.instance_draft = Some(InstanceSettingsDraft {
            id: id.to_owned(),
            tab: InstanceSettingsTab::General,
            name: inst.name.clone(),
            icon_path: inst.icon_path.clone(),
            memory_override: inst.memory_mb.is_some(),
            memory_mb: inst.memory_mb.unwrap_or(self.data.memory_mb),
            java_override: inst.java_path.is_some(),
            java_path: inst.java_path.clone().unwrap_or_default(),
            jvm_args: inst.jvm_args.clone().unwrap_or_default(),
            game_args: inst.game_args.clone().unwrap_or_default(),
            env_vars: inst.env_vars.clone().unwrap_or_default(),
            resolution_override: inst.resolution.is_some(),
            width: inst
                .resolution
                .map(|r| r[0].to_string())
                .unwrap_or_default(),
            height: inst
                .resolution
                .map(|r| r[1].to_string())
                .unwrap_or_default(),
            fullscreen: inst.fullscreen.unwrap_or(false),
            disable_logs: inst.disable_logs,
            hook_pre: inst.hook_pre_launch.clone().unwrap_or_default(),
            hook_wrapper: inst.hook_wrapper.clone().unwrap_or_default(),
            hook_post: inst.hook_post_exit.clone().unwrap_or_default(),
            tabs: inst.tabs.clone(),
            confirm_delete: false,
        });
    }

    pub fn effective_tabs(&self, inst: &Instance) -> InstanceTabs {
        let mut tabs = inst
            .tabs
            .clone()
            .unwrap_or_else(|| self.data.default_tabs.clone());
        tabs.normalize();
        tabs
    }

    pub fn visible_instance_tabs(&self, inst: &Instance) -> Vec<InstanceTab> {
        self.effective_tabs(inst).visible_tabs()
    }

    pub fn save_instance_settings(&mut self) {
        let Some(draft) = self.instance_draft.take() else {
            return;
        };
        let name = draft.name.trim().to_owned();
        if name.is_empty() {
            self.instance_draft = Some(draft);
            
            return;
        }
        let (width, height) = if draft.resolution_override {
            let width = draft.width.trim().parse::<u32>().ok();
            let height = draft.height.trim().parse::<u32>().ok();
            match (width, height) {
                (Some(w), Some(h)) if w >= 320 && h >= 240 => (Some(w), Some(h)),
                _ => (None, None),
            }
        } else {
            (None, None)
        };
        let resolution = match (width, height) {
            (Some(w), Some(h)) => Some([w, h]),
            _ => None,
        };
        if let Some(inst) = self.data.instance_mut(&draft.id) {
            inst.name = name;
            inst.icon_path = draft.icon_path;
            inst.memory_mb = if draft.memory_override {
                Some(draft.memory_mb.max(1024))
            } else {
                None
            };
            inst.java_path = if draft.java_override {
                non_empty(draft.java_path)
            } else {
                None
            };
            inst.jvm_args = non_empty(draft.jvm_args);
            inst.game_args = non_empty(draft.game_args);
            inst.env_vars = non_empty(draft.env_vars);
            inst.resolution = resolution;
            inst.fullscreen = if draft.fullscreen { Some(true) } else { None };
            inst.disable_logs = draft.disable_logs;
            inst.hook_pre_launch = non_empty(draft.hook_pre);
            inst.hook_wrapper = non_empty(draft.hook_wrapper);
            inst.hook_post_exit = non_empty(draft.hook_post);
            inst.tabs = draft.tabs.map(|mut tabs| {
                tabs.normalize();
                tabs
            });
        }
        if self.install_for(&draft.id).is_none() {
            let old_folder = self
                .data
                .instance(&draft.id)
                .map(|inst| inst.folder_name().to_owned());
            crate::model::sync_instance_folders(&mut self.data, &self.paths);
            let new_folder = self
                .data
                .instance(&draft.id)
                .map(|inst| inst.folder_name().to_owned());
            if let (Some(old_folder), Some(new_folder)) = (old_folder, new_folder) {
                if old_folder != new_folder {
                    let old_path = self.paths.instances.join(&old_folder);
                    let new_path = self.paths.instances.join(&new_folder);
                    if !old_path.exists() && new_path.exists() {
                        if let Some(running) = self.running.as_mut() {
                            if running.instance_id == draft.id {
                                if let Ok(relative) = running.session_path.strip_prefix(&old_path)
                                {
                                    running.session_path = new_path.join(relative);
                                }
                            }
                        }
                    }
                    self.invalidate_content_cache();
                    self.files_cache = None;
                    self.screenshots = None;
                    self.screenshot_menu = None;
                    self.screenshot_delete = None;
                    self.image_viewer = None;
                }
            }
        }
        if let Some(inst) = self.data.instance(&draft.id) {
            if !self.visible_instance_tabs(inst).contains(&self.tab) {
                self.tab = InstanceTab::Content;
            }
        }
        self.save();
        
    }

    pub fn duplicate_instance(&mut self, id: &str) {
        let Some(source) = self.data.instance(id).cloned() else {
            return;
        };
        let mut copy = source.clone();
        copy.id = crate::model::new_id();
        copy.name = format!("{} (copy)", source.name);
        copy.dir = crate::model::unique_folder_name(
            &self.paths,
            &self.data,
            &copy.id,
            None,
            &copy.name,
            None,
            None,
        );
        copy.created = now_secs();
        copy.last_played = None;
        copy.playtime = 0;
        copy.server_uptime = 0;
        copy.server_sessions = 0;
        copy.server_last_started = None;
        let new_id = copy.id.clone();
        let source_dir = self.paths.instance_dir(&source);
        let target_dir = self.paths.instance_dir(&copy);
        if source_dir.exists() && copy_dir(&source_dir, &target_dir).is_err() {
            return;
        }
        if let Some(icon) = &copy.icon_path {
            if let Ok(relative) = std::path::Path::new(icon).strip_prefix(&source_dir) {
                copy.icon_path = Some(target_dir.join(relative).display().to_string());
            }
        }
        crate::model::rewrite_content_icon_paths(&target_dir, &source_dir, &target_dir);
        self.data.instances.push(copy);
        self.save();
        self.instance_draft = None;
        self.open_instance(&new_id);
        
    }

    pub fn delete_instance(&mut self, id: &str) {
        if self
            .running
            .as_ref()
            .map(|r| r.instance_id == id)
            .unwrap_or(false)
        {
            self.stop_game();
        }
        let dir = self
            .data
            .instance(id)
            .map(|inst| self.paths.instance_dir(inst))
            .unwrap_or_else(|| self.paths.instances.join(id));
        self.data.instances.retain(|i| i.id != id);
        self.save();
        let _ = std::fs::remove_dir_all(&dir);
        if self.selected.as_deref() == Some(id) {
            self.selected = None;
            self.page = Page::Home;
        }
        self.instance_draft = None;
        
    }

    pub fn open_settings(&mut self) {
        if self.page != Page::Settings {
            self.previous_page = Some(if self.page == Page::Create {
                self.previous_page.unwrap_or(Page::Home)
            } else {
                self.page
            });
        }
        self.page = Page::Settings;
        self.catalog = None;
        self.settings_tab = SettingsTab::Appearance;
        self.create.icon_picker = false;
        self.create.error = None;
        self.account_buf = self.data.account.clone();
        self.account_menu = false;
    }

    pub fn close_modal(&mut self) {
        self.page = self.previous_page.take().unwrap_or(Page::Home);
        self.create.icon_picker = false;
        self.create.error = None;
    }

    pub fn set_loader(&mut self, loader: Loader) {
        self.create.loader = loader;
        if loader.is_horizon() {
            self.create.mc = mc::HORIZON_MC.to_owned();
            self.create.mc_touched = true;
        }
        self.create.version_mode = if loader == Loader::Fabric {
            VersionMode::Stable
        } else {
            VersionMode::Latest
        };
        self.create.loader_version.clear();
        self.create.error = None;
        self.fetch_loader_versions();
    }

    pub fn save(&self) {
        let _ = self.data.save(&self.paths);
    }

    pub fn minimize_window(&mut self, ctx: &egui::Context) {
        #[cfg(windows)]
        {
            if self.data.minimize_to_tray {
                self.ensure_tray(ctx);
                if let Some(tray) = &self.tray {
                    let _ = tray.set_visible(true);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
                    return;
                }
            }
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
    }

    pub fn hide_tray(&mut self) {
        #[cfg(windows)]
        if let Some(tray) = &self.tray {
            let _ = tray.set_visible(false);
        }
    }

    #[cfg(windows)]
    fn ensure_tray(&mut self, ctx: &egui::Context) {
        if self.tray.is_some() {
            return;
        }
        let data = theme::make_icon();
        let Ok(icon) = tray_icon::Icon::from_rgba(data.rgba, data.width, data.height) else {
            return;
        };
        let open = tray_icon::menu::MenuItem::new(tr("Open"), true, None);
        let close = tray_icon::menu::MenuItem::new(tr("Close"), true, None);
        let menu = tray_icon::menu::Menu::new();
        let _ = menu.append(&open);
        let _ = menu.append(&close);
        let Ok(tray) = tray_icon::TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("Ferrum Launcher")
            .with_icon(icon)
            .build()
        else {
            return;
        };

        let restore = self.tray_restore.clone();
        let click_ctx = ctx.clone();
        tray_icon::TrayIconEvent::set_event_handler(Some(move |event| {
            let activate = matches!(
                event,
                tray_icon::TrayIconEvent::Click {
                    button: tray_icon::MouseButton::Left,
                    ..
                } | tray_icon::TrayIconEvent::DoubleClick {
                    button: tray_icon::MouseButton::Left,
                    ..
                }
            );
            if activate {
                restore.store(true, Ordering::Relaxed);
                crate::win::focus_existing_window();
                click_ctx.request_repaint();
            }
        }));

        let open_id = open.id().clone();
        let close_id = close.id().clone();
        let restore = self.tray_restore.clone();
        let quit = self.tray_quit.clone();
        let menu_ctx = ctx.clone();
        tray_icon::menu::MenuEvent::set_event_handler(Some(Arc::new(
            move |event: tray_icon::menu::MenuEvent| {
                if event.id == open_id {
                    restore.store(true, Ordering::Relaxed);
                    crate::win::focus_existing_window();
                    menu_ctx.request_repaint();
                } else if event.id == close_id {
                    quit.store(true, Ordering::Relaxed);
                    menu_ctx.request_repaint();
                }
            },
        )));

        self.tray = Some(tray);
    }

    pub fn set_language(&mut self, lang: crate::i18n::Lang, ctx: &egui::Context) {
        if crate::i18n::lang() == lang {
            return;
        }
        crate::i18n::set_lang(lang);
        self.data.lang = crate::i18n::lang_code().to_owned();
        self.save();
        // CJK fallback faces are ordered by the active language so shared
        // characters use the right regional glyph shapes.
        crate::theme::install_fonts(ctx);
        ctx.request_repaint();
    }

    pub fn set_theme(&mut self, choice: ThemeChoice, ctx: &egui::Context) {
        self.theme_choice = choice;
        self.pending_theme = Some(choice);
        self.data.theme = match choice {
            ThemeChoice::Oled => "dark",
            ThemeChoice::Light => "light",
            ThemeChoice::System => "system",
        }
        .to_owned();
        self.save();
        ctx.request_repaint();
    }

    pub fn change_data_dir(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Choose Ferrum Launcher data folder")
            .pick_folder()
        else {
            return;
        };
        let _ = crate::model::set_data_dir(&folder);
    }

    pub fn restart_launcher(&mut self) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = std::process::Command::new(exe).spawn();
            std::process::exit(0);
        }
    }

    pub fn rescan_java(&mut self) {
        self.java = mc::detect_java(17, self.data.java_path.as_deref());
        self.java_list = mc::detect_all_java();
    }

    pub fn select_java(&mut self, path: &std::path::Path) {
        self.data.java_path = Some(path.display().to_string());
        self.save();
        self.rescan_java();
        
    }

    pub fn save_account(&mut self) {
        let name = self.account_buf.trim().to_owned();
        if !is_valid_username(&name) {
            
            return;
        }
        if !self.data.accounts.iter().any(|account| account == &name) {
            self.data.accounts.push(name.clone());
        }
        self.data.account = name;
        self.account_editing = false;
        self.account_modal = false;
        self.account_menu = false;
        self.save();
        
    }

    pub fn switch_account(&mut self, name: &str) {
        if !self.data.accounts.iter().any(|account| account == name) {
            return;
        }
        self.data.account = name.to_owned();
        self.account_menu = false;
        self.save();
    }

    pub fn delete_account(&mut self, name: &str) {
        if self.data.accounts.len() <= 1 {
            return;
        }
        self.data.accounts.retain(|account| account != name);
        if self.data.account == name {
            if let Some(next) = self.data.accounts.first().cloned() {
                self.data.account = next;
            }
        }
        self.save();
    }

    fn apply_default_options(&self, inst: &Instance) {
        let text = match self.data.default_options_mode {
            DefaultOptionsMode::File => self
                .data
                .default_options_path
                .as_ref()
                .and_then(|path| std::fs::read_to_string(path).ok()),
            DefaultOptionsMode::Instance => self
                .data
                .default_options_instance
                .as_ref()
                .and_then(|id| self.data.instance(id))
                .and_then(|source| {
                    std::fs::read_to_string(
                        self.paths.instance_dir(source).join("options.txt"),
                    )
                    .ok()
                }),
            DefaultOptionsMode::None => None,
        };
        if let Some(text) = text {
            let dir = self.paths.instance_dir(inst);
            if std::fs::create_dir_all(&dir).is_ok() {
                let _ = std::fs::write(dir.join("options.txt"), text);
            }
        }
    }

    pub fn create_name_hint(&self) -> String {
        let mc = self.create.mc.trim();
        if mc.is_empty() {
            return String::new();
        }
        if self.create.loader == Loader::Vanilla {
            mc.to_owned()
        } else {
            format!("{mc} {}", self.create.loader.name())
        }
    }

    pub fn create_instance(&mut self) {
        self.create.error = None;
        let mut name = self.create.name.trim().to_owned();
        if name.is_empty() {
            name = self.create_name_hint();
        }
        if name.is_empty() {
            self.create.error = Some(tr("Give the instance a name").to_owned());
            return;
        }
        if name.chars().count() > 48 {
            self.create.error = Some(tr("Instance name is too long").to_owned());
            return;
        }
        let loader_version = match self.create.loader {
            Loader::Vanilla | Loader::Horizon => String::new(),
            _ => match self.create.version_mode {
                VersionMode::Stable => "stable".to_owned(),
                VersionMode::Latest => "latest".to_owned(),
                VersionMode::Other => {
                    let value = self.create.loader_version.trim().to_owned();
                    if value.is_empty() {
                        self.create.error =
                            Some("Enter a loader version or pick Latest".to_owned());
                        return;
                    }
                    value
                }
            },
        };
        let mut inst = Instance::new(
            name,
            if self.create.loader.is_horizon() {
                mc::HORIZON_MC.to_owned()
            } else {
                self.create.mc.clone()
            },
            self.create.loader,
            loader_version,
        );
        inst.dir = crate::model::unique_folder_name(
            &self.paths,
            &self.data,
            &inst.id,
            None,
            &inst.name,
            None,
            None,
        );
        inst.icon_path = self.create.icon_path.clone();
        self.apply_default_options(&inst);
        let id = inst.id.clone();
        self.data.instances.push(inst);
        self.save();
        self.previous_page = None;
        self.selected = Some(id.clone());
        self.page = Page::Instance;
        self.tab = InstanceTab::Content;
        self.reset_instance_view();
        
        self.start_install(&id, false);
    }

    pub fn on_mc_changed(&mut self) {
        self.create.mc_touched = true;
        self.create.version_mode = if self.create.loader == Loader::Fabric {
            VersionMode::Stable
        } else {
            VersionMode::Latest
        };
        self.create.loader_version.clear();
        self.create.error = None;
        self.fetch_loader_versions();
    }

    pub fn fetch_loader_versions(&mut self) {
        let loader = self.create.loader;
        if loader == Loader::Vanilla || loader.is_horizon() {
            return;
        }
        let mc = self.create.mc.clone();
        if self
            .loader_versions_for
            .as_ref()
            .map(|(cached_loader, cached_mc)| *cached_loader == loader && cached_mc == &mc)
            .unwrap_or(false)
            && !self.loader_versions.is_empty()
        {
            return;
        }
        self.loader_versions_for = Some((loader, mc.clone()));
        self.loader_versions.clear();
        let http = self.http.clone();
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = mc::loader_versions(&http, loader, &mc);
            let _ = tx.send(Event::LoaderVersions { loader, mc, result });
        });
    }


    pub fn open_catalog(&mut self, id: &str) {
        let Some(inst) = self.data.instance(id) else {
            return;
        };
        let source = if inst.loader.is_horizon() {
            CatalogSource::Horizon
        } else {
            CatalogSource::Modrinth
        };
        self.catalog_sort_open = false;
        self.catalog = Some(CatalogState {
            instance_id: id.to_owned(),
            project_type: "mod".to_owned(),
            query: String::new(),
            results: Vec::new(),
            total_hits: 0,
            loading: false,
            error: None,
            seq: 0,
            source,
            sort: CatalogSort::Relevance,
            category: None,
            page: 0,
            icon_paths: HashMap::new(),
            categories: Vec::new(),
            categories_for: None,
            categories_seq: 0,
            project: None,
            project_tab: CatalogProjectTab::Description,
            project_versions_limit: 20,
            project_version_type: None,
            project_changelog: None,
            query_edit_at: None,
        });
        self.catalog_search();
    }

    pub fn catalog_search(&mut self) {
        let Some(catalog) = self.catalog.as_mut() else {
            return;
        };
        catalog.seq += 1;
        catalog.loading = true;
        catalog.error = None;
        catalog.query_edit_at = None;
        let seq = catalog.seq;
        let query = catalog.query.clone();
        let project_type = catalog.project_type.clone();
        let instance_id = catalog.instance_id.clone();
        let source = catalog.source;
        let sort = catalog.sort;
        let category = catalog.category.clone();
        let page = catalog.page;
        let Some(inst) = self.data.instance(&instance_id).cloned() else {
            return;
        };
        if source == CatalogSource::Horizon {
            if self.horizon_index.is_none() {
                self.ensure_horizon_index();
                return;
            }
            let index = self.horizon_index.clone().expect("checked");
            let (hits, total) = crate::horizon_mods::search(
                &index,
                &project_type,
                &query,
                sort,
                (page as usize) * 20,
                20,
            );
            let response = crate::modrinth::SearchResponse {
                hits,
                total_hits: total,
            };
            let _ = self.tx.send(Event::CatalogResults {
                seq,
                result: Ok(response),
            });
            return;
        }
        let http = self.http.clone();
        let tx = self.tx.clone();
        let key = self.data.curseforge_api_key.clone();
        if source == CatalogSource::CurseForge {
            let needs = self
                .catalog
                .as_ref()
                .map(|catalog| {
                    catalog.categories_for.as_ref()
                        != Some(&(CatalogSource::CurseForge, project_type.clone()))
                })
                .unwrap_or(false);
            if needs {
                if let Some(catalog) = self.catalog.as_mut() {
                    catalog.categories_for =
                        Some((CatalogSource::CurseForge, project_type.clone()));
                    catalog.categories_seq += 1;
                    let cat_seq = catalog.categories_seq;
                    let http = self.http.clone();
                    let tx = self.tx.clone();
                    let key = self.data.curseforge_api_key.clone();
                    let project_type = project_type.clone();
                    std::thread::spawn(move || {
                        let result = crate::curseforge::categories(&http, &key, &project_type);
                        let _ = tx.send(Event::CatalogCategories {
                            seq: cat_seq,
                            result,
                        });
                    });
                }
            }
        }
        std::thread::spawn(move || {
            let result = match source {
                CatalogSource::Modrinth => {
                    let loader = crate::modrinth::modrinth_loader(inst.loader);
                    crate::modrinth::search_filtered(
                        &http,
                        &query,
                        &project_type,
                        &inst.mc,
                        loader,
                        category.as_deref(),
                        match sort {
                            CatalogSort::Relevance => crate::modrinth::SearchSort::Relevance,
                            CatalogSort::Downloads => crate::modrinth::SearchSort::Downloads,
                            CatalogSort::Newest => crate::modrinth::SearchSort::Newest,
                            CatalogSort::Updated => crate::modrinth::SearchSort::Updated,
                        },
                        page * 20,
                        20,
                    )
                }
                CatalogSource::CurseForge => crate::curseforge::search(
                    &http,
                    &key,
                    &query,
                    &project_type,
                    &inst.mc,
                    inst.loader,
                    match sort {
                        CatalogSort::Downloads => 6,
                        CatalogSort::Updated | CatalogSort::Newest => 3,
                        CatalogSort::Relevance => 2,
                    },
                    page * 20,
                    20,
                    category.as_deref(),
                ),
                CatalogSource::Horizon => unreachable!(),
            };
            let _ = tx.send(Event::CatalogResults { seq, result });
        });
    }

    pub fn open_catalog_project(&mut self, hit: crate::modrinth::SearchHit) {
        self.catalog_sort_open = false;
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        let instance_id = catalog.instance_id.clone();
        let project_type = catalog.project_type.clone();
        let Some(inst) = self.data.instance(&instance_id).cloned() else {
            return;
        };
        if let Some(catalog) = self.catalog.as_mut() {
            catalog.project_tab = CatalogProjectTab::Description;
            catalog.project_versions_limit = 20;
            catalog.project_version_type = None;
            catalog.project_changelog = None;
        }
        self.instance_scroll_reset = true;
        let project_id = hit.project_id.clone();
        if let Some(id) = crate::horizon_mods::parse_project_id(&project_id) {
            let view = self
                .horizon_index
                .as_ref()
                .and_then(|index| crate::horizon_mods::project_view(index, id));
            if let Some(catalog) = self.catalog.as_mut() {
                match view {
                    Some((project, versions)) => {
                        catalog.project = Some(CatalogProjectView {
                            hit: hit.clone(),
                            project: Some(project),
                            versions,
                            loading: false,
                            error: None,
                        });
                    }
                    None => {
                        catalog.project = Some(CatalogProjectView {
                            hit: hit.clone(),
                            project: None,
                            versions: Vec::new(),
                            loading: false,
                            error: Some("Horizon project is not in the index".to_owned()),
                        });
                    }
                }
            }
            return;
        }
        if let Some(catalog) = self.catalog.as_mut() {
            catalog.project = Some(CatalogProjectView {
                hit: hit.clone(),
                project: None,
                versions: Vec::new(),
                loading: true,
                error: None,
            });
        }
        let http = self.http.clone();
        let tx = self.tx.clone();
        let key = self.data.curseforge_api_key.clone();
        std::thread::spawn(move || {
            let result = if project_id.starts_with("cf:") {
                crate::curseforge::project(&http, &key, &project_id, &project_type).and_then(
                    |project| {
                        crate::curseforge::versions(
                            &http,
                            &key,
                            &project_id,
                            &inst.mc,
                            &project_type,
                            inst.loader,
                        )
                        .map(|versions| (project, versions))
                    },
                )
            } else {
                crate::modrinth::project(&http, &project_id).and_then(|project| {
                    crate::modrinth::versions(
                        &http,
                        &project_id,
                        &inst.mc,
                        crate::modrinth::modrinth_loader(inst.loader),
                        &project.project_type,
                    )
                    .map(|versions| (project, versions))
                })
            };
            let _ = tx.send(Event::CatalogProject { project_id, result });
        });
    }

    pub fn open_content_project(&mut self, id: &str, entry: &crate::modrinth::ContentEntry) {
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        let _ = inst;
        let project_type = if entry.project_type.is_empty() {
            "mod".to_owned()
        } else {
            entry.project_type.clone()
        };
        let needs_catalog = self
            .catalog
            .as_ref()
            .map(|catalog| catalog.instance_id != id || catalog.project_type != project_type)
            .unwrap_or(true);
        if needs_catalog {
            self.catalog = Some(CatalogState {
                instance_id: id.to_owned(),
                project_type: project_type.clone(),
                query: String::new(),
                results: Vec::new(),
                total_hits: 0,
                loading: false,
                error: None,
                seq: 0,
                source: CatalogSource::Modrinth,
                sort: CatalogSort::Relevance,
                category: None,
                page: 0,
                icon_paths: HashMap::new(),
                categories: Vec::new(),
                categories_for: None,
                categories_seq: 0,
                project: None,
                project_tab: CatalogProjectTab::Description,
                project_versions_limit: 20,
                project_version_type: None,
                project_changelog: None,
                query_edit_at: None,
            });
        }
        let hit = crate::modrinth::SearchHit {
            project_id: entry.project_id.clone(),
            slug: String::new(),
            title: entry.title.clone(),
            description: String::new(),
            project_type: entry.project_type.clone(),
            author: entry.author.clone(),
            downloads: 0,
            follows: 0,
            categories: Vec::new(),
            icon_url: entry.icon_url.clone(),
            versions: Vec::new(),
            date_modified: String::new(),
            client_side: String::new(),
            server_side: String::new(),
        };
        self.open_catalog_project(hit);
    }

    pub fn content_job_phase(&self, key: &str) -> Option<ContentJobPhase> {
        if let Some(active) = &self.content_active {
            if active.key == key || active.project_key == key {
                return Some(ContentJobPhase::Running);
            }
        }
        if self
            .content_queue
            .iter()
            .any(|job| job.key == key || job.project_key == key)
        {
            Some(ContentJobPhase::Queued)
        } else {
            None
        }
    }

    fn enqueue_content_job(
        &mut self,
        key: String,
        project_key: String,
        run: Box<dyn FnOnce() -> Result<String, String> + Send>,
    ) {
        if self.content_job_phase(&project_key).is_some() {
            return;
        }
        self.content_queue.push_back(ContentJob {
            key,
            project_key,
            run,
        });
        self.start_next_content_job();
    }

    fn start_next_content_job(&mut self) {
        if self.content_active.is_some() {
            return;
        }
        let Some(job) = self.content_queue.pop_front() else {
            return;
        };
        self.content_active = Some(ContentActive {
            key: job.key,
            project_key: job.project_key,
        });
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let result = (job.run)();
            let _ = tx.send(Event::ContentDone { result });
        });
    }

    fn install_horizon(
        &mut self,
        key: String,
        project_key: String,
        project_id: &str,
        version: Option<String>,
    ) {
        if self.content_job_phase(&project_key).is_some() {
            return;
        }
        let Some(instance_id) = self.catalog.as_ref().map(|c| c.instance_id.clone()) else {
            return;
        };
        let Some(inst) = self.data.instance(&instance_id).cloned() else {
            return;
        };
        let Some(project) = self
            .horizon_index
            .as_ref()
            .and_then(|index| index.projects.iter().find(|project| project.id == project_id))
            .cloned()
        else {
            return;
        };
        let http = self.http.clone();
        let paths = self.paths.clone();
        self.enqueue_content_job(
            key,
            project_key,
            Box::new(move || {
                crate::horizon_mods::install(
                    &http,
                    &paths,
                    &inst,
                    &project,
                    version.as_deref(),
                )
            }),
        );
    }

    pub fn install_catalog_project(&mut self, hit: crate::modrinth::SearchHit) {
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        let instance_id = catalog.instance_id.clone();
        let project_type = catalog.project_type.clone();
        let Some(inst) = self.data.instance(&instance_id).cloned() else {
            return;
        };
        if let Some(id) = crate::horizon_mods::parse_project_id(&hit.project_id) {
            let key = hit.project_id.clone();
            self.install_horizon(key.clone(), key, id, None);
            return;
        }
        if self.content_job_phase(&hit.project_id).is_some() {
            return;
        }
        let loader = crate::modrinth::modrinth_loader(inst.loader).map(str::to_owned);
        let title = hit.title.clone();
        let key = self.data.curseforge_api_key.clone();
        let is_cf = hit.project_id.starts_with("cf:");
        let project_id = hit.project_id.clone();
        let icon = hit.icon_url.clone();
        let http = self.http.clone();
        let paths = self.paths.clone();
        self.enqueue_content_job(
            project_id.clone(),
            project_id.clone(),
            Box::new(move || {
                if is_cf {
                    crate::curseforge::install(
                        &http,
                        &key,
                        &paths,
                        &inst,
                        &project_id,
                        None,
                        &title,
                        icon.as_deref(),
                        &project_type,
                    )
                } else {
                    crate::modrinth::install_project(
                        &http,
                        &paths,
                        &inst,
                        &project_id,
                        &title,
                        icon.as_deref(),
                        &project_type,
                        &inst.mc,
                        loader.as_deref(),
                    )
                }
            }),
        );
    }

    pub fn install_catalog_version(&mut self, version_id: &str) {
        let Some(catalog) = self.catalog.as_ref() else {
            return;
        };
        let Some(view) = catalog.project.as_ref() else {
            return;
        };
        let Some(inst) = self.data.instance(&catalog.instance_id).cloned() else {
            return;
        };
        if let Some(rest) = version_id.strip_prefix("hz:") {
            let (project_id, version) = rest
                .split_once(':')
                .map(|(project, version)| (project, Some(version.to_owned())))
                .unwrap_or((rest, None));
            let project_key = view.hit.project_id.clone();
            self.install_horizon(
                version_id.to_owned(),
                project_key,
                project_id,
                version,
            );
            return;
        }
        if self.content_job_phase(version_id).is_some() {
            return;
        }
        let project_type = catalog.project_type.clone();
        let title = view.hit.title.clone();
        let icon = view.hit.icon_url.clone();
        let project_id = view.hit.project_id.clone();
        let version_id_owned = version_id.to_owned();
        let version_id = version_id.to_owned();
        let key = self.data.curseforge_api_key.clone();
        let is_cf = version_id.starts_with("cf:");
        let http = self.http.clone();
        let paths = self.paths.clone();
        self.enqueue_content_job(
            version_id_owned,
            project_id.clone(),
            Box::new(move || {
                if is_cf {
                    let file_id = version_id.strip_prefix("cf:").unwrap_or(&version_id);
                    crate::curseforge::install(
                        &http,
                        &key,
                        &paths,
                        &inst,
                        &project_id,
                        Some(file_id),
                        &title,
                        icon.as_deref(),
                        &project_type,
                    )
                } else {
                    crate::modrinth::install_project_version(
                        &http,
                        &paths,
                        &inst,
                        &project_id,
                        &version_id,
                        &title,
                        icon.as_deref(),
                        &project_type,
                        crate::modrinth::modrinth_loader(inst.loader),
                    )
                }
            }),
        );
    }

    pub fn import_prism_instance(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Select a Prism / MultiMC instance folder")
            .pick_folder()
        else {
            return;
        };
        let pack_path = folder.join("mmc-pack.json");
        if !pack_path.exists() {
            
            return;
        }
        let Ok(text) = std::fs::read_to_string(&pack_path) else {
            
            return;
        };
        let Ok(pack) = serde_json::from_str::<serde_json::Value>(&text) else {
            
            return;
        };
        let components = pack
            .get("components")
            .and_then(|value| value.as_array())
            .cloned()
            .unwrap_or_default();
        let mut mc = String::new();
        let mut loader = Loader::Vanilla;
        let mut loader_version = String::new();
        for component in components {
            let uid = component
                .get("uid")
                .and_then(|value| value.as_str())
                .unwrap_or_default();
            let version = component
                .get("version")
                .and_then(|value| value.as_str())
                .unwrap_or_default()
                .to_owned();
            match uid {
                "net.minecraft" => mc = version,
                "net.minecraftforge" => {
                    loader = Loader::Forge;
                    loader_version = version;
                }
                "net.neoforged" | "net.neoforged.loader" => {
                    loader = Loader::NeoForge;
                    loader_version = version;
                }
                "net.fabricmc.fabric-loader" => {
                    loader = Loader::Fabric;
                    loader_version = version;
                }
                "org.quiltmc.quilt-loader" => {
                    loader = Loader::Quilt;
                    loader_version = version;
                }
                _ => {}
            }
        }
        if mc.is_empty() {
            
            return;
        }
        let mut name = folder
            .file_name()
            .map(|value| value.to_string_lossy().to_string())
            .unwrap_or_else(|| "Imported instance".to_owned());
        if let Ok(cfg) = std::fs::read_to_string(folder.join("instance.cfg")) {
            if let Some(line) = cfg
                .lines()
                .find(|line| line.trim_start().starts_with("name="))
            {
                let value = line
                    .split_once('=')
                    .map(|(_, value)| value.trim())
                    .unwrap_or("");
                if !value.is_empty() {
                    name = value.to_owned();
                }
            }
        }
        let inst = Instance::new(name, mc, loader, loader_version);
        let source = if folder.join("minecraft").is_dir() {
            folder.join("minecraft")
        } else if folder.join(".minecraft").is_dir() {
            folder.join(".minecraft")
        } else {
            folder.clone()
        };
        let target = self.paths.instance_dir(&inst);
        if copy_dir(&source, &target).is_err() {
            return;
        }
        let id = inst.id.clone();
        self.data.instances.push(inst);
        self.save();
        self.previous_page = None;
        self.selected = Some(id.clone());
        self.page = Page::Instance;
        self.tab = InstanceTab::Content;
        self.reset_instance_view();
        
    }

    pub fn open_modpack_catalog(&mut self) {
        let Some(instance) = self.data.instances.first().cloned() else {
            
            return;
        };
        self.page = Page::Home;
        self.previous_page = None;
        self.create_step = CreateStep::Choose;
        self.open_catalog(&instance.id);
        if let Some(catalog) = self.catalog.as_mut() {
            catalog.project_type = "modpack".to_owned();
            catalog.results.clear();
        }
        self.catalog_search();
    }



    pub fn open_content_version_picker(&mut self, id: &str, entry: &crate::modrinth::ContentEntry) {
        if entry.project_id.is_empty() || entry.project_id.starts_with("local:") {
            
            return;
        }
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        let seq = self
            .content_version_picker
            .as_ref()
            .map(|picker| picker.seq + 1)
            .unwrap_or(1);
        self.content_version_picker = Some(ContentVersionPicker {
            instance_id: id.to_owned(),
            project_id: entry.project_id.clone(),
            title: entry.title.clone(),
            project_type: entry.project_type.clone(),
            icon_url: entry.icon_url.clone(),
            current_version_id: entry.version_id.clone(),
            versions: Vec::new(),
            loading: true,
            error: None,
            seq,
            instance_mc: inst.mc.clone(),
            instance_loader: crate::modrinth::modrinth_loader(inst.loader).map(str::to_owned),
            selected_version_id: entry.version_id.clone(),
            version_search: String::new(),
            show_incompatible: false,
        });
        let http = self.http.clone();
        let tx = self.tx.clone();
        let project_id = entry.project_id.clone();
        std::thread::spawn(move || {
            let result = crate::modrinth::versions_all(&http, &project_id);
            let _ = tx.send(Event::ContentVersions { seq, result });
        });
    }

    pub fn install_content_version(&mut self, version: crate::modrinth::Version) {
        let Some(picker) = self.content_version_picker.clone() else {
            return;
        };
        let Some(inst) = self.data.instance(&picker.instance_id).cloned() else {
            return;
        };
        if inst.loader.is_horizon() {
            
            return;
        }
        let key = format!("switch:{}", picker.project_id);
        if self.content_job_phase(&key).is_some() {
            return;
        }
        self.content_version_picker = None;
        let loader = crate::modrinth::modrinth_loader(inst.loader).map(str::to_owned);
        let http = self.http.clone();
        let paths = self.paths.clone();
        self.enqueue_content_job(
            key,
            picker.project_id.clone(),
            Box::new(move || {
                crate::modrinth::install_project_version(
                    &http,
                    &paths,
                    &inst,
                    &picker.project_id,
                    &version.id,
                    &picker.title,
                    picker.icon_url.as_deref(),
                    &picker.project_type,
                    loader.as_deref(),
                )
            }),
        );
    }


    pub fn toggle_content_entry(&mut self, id: &str, project_id: &str, enabled: bool) {
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        if crate::modrinth::set_enabled(&self.paths, &inst, project_id, enabled).is_ok() {
            self.invalidate_content_cache();
        }
    }

    pub fn request_content_delete(
        &mut self,
        instance_id: &str,
        entries: Vec<crate::modrinth::ContentEntry>,
    ) {
        if entries.is_empty() {
            return;
        }
        self.content_delete = Some(ContentDeleteRequest {
            instance_id: instance_id.to_owned(),
            entries,
        });
    }

    pub fn cancel_content_delete(&mut self) {
        self.content_delete = None;
    }

    pub fn confirm_content_delete(&mut self) {
        let Some(request) = self.content_delete.take() else {
            return;
        };
        let Some(instance) = self.data.instance(&request.instance_id).cloned() else {
            return;
        };
        let mut failed = 0;
        for entry in &request.entries {
            if crate::modrinth::delete_entry(&self.paths, &instance, &entry.project_id).is_err() {
                failed += 1;
            }
            let key = format!("{}:{}", entry.project_type, entry.file_name);
            self.content_selected.remove(&key);
        }
        self.invalidate_content_cache();
        if failed > 0 {
            
        } else {
            
        }
    }

    pub fn install_for(&self, id: &str) -> Option<&InstallUi> {
        self.installs
            .iter()
            .find(|install| install.instance_id == id)
    }


    fn jobs_path(&self) -> std::path::PathBuf {
        self.paths.root.join("jobs.json")
    }

    fn save_jobs(&self) {
        let jobs: Vec<PersistedJob> = self
            .installs
            .iter()
            .filter(|install| !install.done && install.error.is_none())
            .map(|install| PersistedJob {
                instance_id: install.instance_id.clone(),
                launch_after: install.launch_after,
            })
            .collect();
        let path = self.jobs_path();
        if jobs.is_empty() {
            let _ = std::fs::remove_file(path);
        } else {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if let Ok(text) = serde_json::to_string_pretty(&jobs) {
                let _ = std::fs::write(path, text);
            }
        }
    }

    fn resume_jobs(&mut self) {
        let Ok(text) = std::fs::read_to_string(self.jobs_path()) else {
            return;
        };
        let jobs: Vec<PersistedJob> = serde_json::from_str(&text).unwrap_or_default();
        for job in jobs {
            if self.data.instance(&job.instance_id).is_some()
                && self.install_for(&job.instance_id).is_none()
                && self.installs.len() < 3
            {
                self.start_install(&job.instance_id, job.launch_after);
            }
        }
        self.save_jobs();
    }

    pub fn start_install(&mut self, id: &str, launch_after: bool) {
        self.start_install_job(id, launch_after, false);
    }

    pub fn start_reinstall(&mut self, id: &str) {
        self.start_install_job(id, false, true);
    }

    fn start_install_job(&mut self, id: &str, launch_after: bool, reinstall: bool) {
        if self.install_for(id).is_some() {
            return;
        }
        if self.installs.len() >= 3 {
            return;
        }
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };

        self.installs.push(InstallUi::new(&inst, launch_after));
        self.save_jobs();
        let http = self.http.clone();
        let paths = self.paths.clone();
        let java_override = inst
            .java_path
            .clone()
            .or_else(|| self.data.java_path.clone());
        let tx = Arc::new(Mutex::new(self.tx.clone()));
        let instance_id = inst.id.clone();

        std::thread::spawn(move || {
            let emit = {
                let tx = tx.clone();
                let id = instance_id.clone();
                move |msg: InstallMsg| {
                    let event = match msg {
                        InstallMsg::Phase(phase) => Event::InstallPhase {
                            id: id.clone(),
                            phase,
                        },
                        InstallMsg::Progress { current, total } => Event::InstallProgress {
                            id: id.clone(),
                            current,
                            total,
                        },
                    };
                    if let Ok(tx) = tx.lock() {
                        let _ = tx.send(event);
                    }
                }
            };

            let result = if reinstall {
                mc::reinstall(&http, &paths, &inst, java_override.as_deref(), &emit)
            } else {
                mc::install(&http, &paths, &inst, java_override.as_deref(), &emit)
            };
            let tx = tx.lock().unwrap();
            match result {
                Ok(version) => {
                    let _ = tx.send(Event::InstallDone {
                        id: inst.id.clone(),
                        version,
                    });
                }
                Err(message) => {
                    let _ = tx.send(Event::InstallError {
                        id: inst.id.clone(),
                        message,
                    });
                }
            }
        });
    }

    pub fn start_server(&mut self, id: &str) {
        if self.server.is_some() {
            
            return;
        }
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        let config = crate::server::ServerConfig::load(&self.paths, &inst);
        if let Ok(server) = crate::server::start(&inst, &self.paths, &config) {
            if let Some(instance) = self.data.instance_mut(id) {
                instance.server_sessions = instance.server_sessions.saturating_add(1);
                instance.server_last_started = Some(now_secs());
            }
            self.save();
            self.server = Some(server);
            self.server_stop_at = None;
        }
    }

    pub fn stop_server(&mut self) {
        if let Some(server) = &mut self.server {
            server.request_stop();
            self.server_stop_at = Some(Instant::now());
            
        }
    }

    pub fn send_server_command(&mut self, command: &str) {
        if let Some(server) = &mut self.server {
            server.send_command(command);
        }
    }

    pub fn kill_server(&mut self) {
        if let Some(server) = &mut self.server {
            server.kill();
            self.server_stop_at = None;
            
        }
    }

    pub fn open_server_settings(&mut self, id: &str) {
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        let config = crate::server::ServerConfig::load(&self.paths, &inst);
        self.server_settings_draft = Some((id.to_owned(), config));
        self.server_settings_open = true;
    }

    pub fn save_server_config(&mut self, id: &str, config: crate::server::ServerConfig) {
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        if config.save(&self.paths, &inst).is_ok() {
            self.server_settings_open = false;
            self.server_settings_draft = None;
            self.server_disk = None;
        }
    }

    pub fn start_game(&mut self, id: &str) {
        self.start_game_inner(id, &[]);
    }

    pub fn files_dir(&self, inst: &Instance) -> std::path::PathBuf {
        let base = self.paths.instance_dir(inst);
        if self.files_path.is_empty() {
            base
        } else {
            base.join(&self.files_path)
        }
    }

    pub fn ensure_files(&mut self, inst: &Instance) {
        let fresh = self
            .files_cache
            .as_ref()
            .map(|(path, _, at)| path == &self.files_path && at.elapsed().as_millis() < 1500)
            .unwrap_or(false);
        if fresh {
            return;
        }
        let dir = self.files_dir(inst);
        let mut items = Vec::new();
        if let Ok(read) = std::fs::read_dir(&dir) {
            for entry in read.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with('.') {
                    continue;
                }
                let Ok(meta) = entry.metadata() else {
                    continue;
                };
                let modified = meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0);
                items.push(FileItem {
                    name,
                    is_dir: meta.is_dir(),
                    size: if meta.is_file() { meta.len() } else { 0 },
                    modified,
                });
            }
        }
        let sort = self.files_sort;
        let desc = self.files_sort_desc;
        items.sort_by(|a, b| {
            let folders = b.is_dir.cmp(&a.is_dir);
            if folders != std::cmp::Ordering::Equal {
                return folders;
            }
            let order = match sort {
                FileSort::Name => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                FileSort::Modified => a.modified.cmp(&b.modified),
                FileSort::Size => a.size.cmp(&b.size),
            };
            if desc {
                order.reverse()
            } else {
                order
            }
        });
        self.files_cache = Some((self.files_path.clone(), items, Instant::now()));
    }

    pub fn files_reload(&mut self) {
        self.files_cache = None;
    }

    pub fn files_navigate_to(&mut self, path: &str) {
        self.files_path = path.trim_matches('/').to_owned();
        self.files_selected = None;
        self.files_search.clear();
        self.files_cache = None;
    }

    pub fn files_enter(&mut self, name: &str) {
        self.files_path = if self.files_path.is_empty() {
            name.to_owned()
        } else {
            format!("{}/{}", self.files_path, name)
        };
        self.files_selected = None;
        self.files_search.clear();
        self.files_cache = None;
    }

    pub fn files_up(&mut self) {
        if self.files_path.is_empty() {
            return;
        }
        self.files_path = match self.files_path.rsplit_once('/') {
            Some((parent, _)) => parent.to_owned(),
            None => String::new(),
        };
        self.files_selected = None;
        self.files_cache = None;
    }

    pub fn files_create_folder(&mut self, inst: &Instance, name: &str) -> Result<(), String> {
        let name = valid_file_name(name)?;
        let path = self.files_dir(inst).join(&name);
        if path.exists() {
            return Err(tr("A file or folder with this name already exists").to_owned());
        }
        std::fs::create_dir_all(&path).map_err(|error| error.to_string())?;
        self.files_cache = None;
        Ok(())
    }

    pub fn files_rename_entry(
        &mut self,
        inst: &Instance,
        from: &str,
        to: &str,
    ) -> Result<(), String> {
        let new_name = valid_file_name(to)?;
        let dir = self.files_dir(inst);
        let source = dir.join(from);
        let target = dir.join(&new_name);
        if !source.exists() {
            return Err(tr("The file no longer exists").to_owned());
        }
        if target.exists() {
            return Err(tr("A file or folder with this name already exists").to_owned());
        }
        std::fs::rename(&source, &target).map_err(|error| error.to_string())?;
        self.files_selected = Some(new_name);
        self.files_cache = None;
        Ok(())
    }

    pub fn files_delete_entry(&mut self, inst: &Instance, relative: &str) -> Result<(), String> {
        let path = self.files_dir(inst).join(relative);
        let result = if path.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        result.map_err(|error| error.to_string())?;
        self.files_selected = None;
        self.files_cache = None;
        Ok(())
    }

    pub fn play_world(&mut self, id: &str, world: &str) {
        self.start_game_inner(
            id,
            &["--quickPlaySingleplayer".to_owned(), world.to_owned()],
        );
    }

    pub fn delete_world(&mut self, id: &str, world: &str) {
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        let dir = self.paths.instance_dir(&inst).join("saves").join(world);
        if dir.exists() {
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    fn start_game_inner(&mut self, id: &str, extra_game_args: &[String]) {
        if self.running.is_some() || self.launching.is_some() {
            
            return;
        }
        let Some(inst) = self.data.instance(id).cloned() else {
            return;
        };
        if !mc::is_installed(&inst, &self.paths) {
            if extra_game_args.is_empty() {
                self.start_install(id, true);
            } else {
                
            }
            return;
        }

        self.launch_seq = self.launch_seq.wrapping_add(1);
        let seq = self.launch_seq;
        self.launching = Some(id.to_owned());

        let tx = self.tx.clone();
        let paths = self.paths.clone();
        let account = self.data.account.clone();
        let memory = self.data.memory_mb;
        let java_override = self.data.java_path.clone();
        let extra = extra_game_args.to_vec();
        let world = !extra.is_empty();
        let instance_id = id.to_owned();
        std::thread::spawn(move || {
            let outcome = if inst.loader == Loader::Horizon {
                match mc::launch_horizon(&inst, &paths, &extra) {
                    Ok(child) => LaunchOutcome::Started(child),
                    Err(error) => LaunchOutcome::Failed(error),
                }
            } else {
                let required = mc::required_java_for(&paths, &inst.mc);
                let override_path = inst.java_path.as_deref().or(java_override.as_deref());
                match mc::detect_java(required, override_path) {
                    None => LaunchOutcome::NeedsInstall,
                    Some(java) => match mc::launch_with_java(
                        &inst, &paths, &account, memory, &java, &extra,
                    ) {
                        Ok(child) => LaunchOutcome::Started(child),
                        Err(error) => LaunchOutcome::Failed(error),
                    },
                }
            };
            let _ = tx.send(Event::GameLaunched {
                id: instance_id,
                seq,
                world,
                outcome,
            });
        });
    }

    pub fn stop_game(&mut self) {
        if self.launching.is_some() {
            self.launching = None;
            self.launch_seq = self.launch_seq.wrapping_add(1);
            
            return;
        }
        let Some(mut running) = self.running.take() else {
            return;
        };
        if let Some(mut child) = running.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        } else {
            let _ = crate::win::terminate_process(running.pid);
            for _ in 0..40 {
                if !crate::win::process_alive(running.pid) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        let _ = std::fs::remove_file(&running.session_path);
        let elapsed = running.started.elapsed().as_secs();
        let instance = self.data.instance(&running.instance_id).cloned();
        if let Some(instance) = self.data.instance_mut(&running.instance_id) {
            instance.playtime += elapsed;
            instance.last_played = Some(now_secs());
        }
        self.save();
        if let Some(instance) = instance {
            mc::run_post_exit_hook(&instance, &self.paths);
        }
    }

    fn finish_running(&mut self, instance_id: &str, elapsed: u64) {
        let instance = self.data.instance(instance_id).cloned();
        if let Some(instance) = self.data.instance_mut(instance_id) {
            instance.playtime += elapsed;
            instance.last_played = Some(now_secs());
        }
        self.save();
        if let Some(instance) = instance {
            mc::run_post_exit_hook(&instance, &self.paths);
        }
    }

    fn poll_events(&mut self, ctx: &egui::Context) {
        let mut any = false;
        let mut to_launch: Option<String> = None;
        while let Ok(event) = self.rx.try_recv() {
            any = true;
            match event {
                Event::InstallPhase { id, phase } => {
                    if let Some(install) = self
                        .installs
                        .iter_mut()
                        .find(|install| install.instance_id == id)
                    {
                        install.phase = phase;
                        install.current = 0;
                        install.total = 0;
                    }
                }
                Event::InstallProgress { id, current, total } => {
                    if let Some(install) = self
                        .installs
                        .iter_mut()
                        .find(|install| install.instance_id == id)
                    {
                        install.current = current;
                        install.total = total;
                    }
                }
                Event::InstallDone { id, version } => {
                    let launch_after = if let Some(install) = self
                        .installs
                        .iter_mut()
                        .find(|install| install.instance_id == id)
                    {
                        install.done = true;
                        install.phase = tr("Installed").to_owned();
                        install.current = 1;
                        install.total = 1;
                        install.done_at = Some(Instant::now());
                        install.launch_after
                    } else {
                        false
                    };
                    if let Some(inst) = self.data.instance_mut(&id) {
                        if inst.loader == Loader::Horizon {
                            inst.loader_version = "Nightly".to_owned();
                        }
                        let actual = match inst.loader {
                            Loader::Forge => version
                                .split_once("-forge-")
                                .map(|(_, value)| value.to_owned()),
                            Loader::NeoForge => version
                                .strip_prefix("neoforge-")
                                .or_else(|| version.split_once("-forge-").map(|(_, value)| value))
                                .map(|v| v.to_owned()),
                            Loader::Fabric => version
                                .strip_prefix("fabric-loader-")
                                .and_then(|rest| rest.rsplit_once('-'))
                                .map(|(value, _)| value.to_owned()),
                            Loader::Quilt => version
                                .strip_prefix("quilt-loader-")
                                .and_then(|rest| rest.rsplit_once('-'))
                                .map(|(value, _)| value.to_owned()),
                            Loader::Vanilla => None,
                            Loader::Horizon => None,
                        };
                        if let Some(actual) = actual {
                            if !actual.is_empty()
                                && (inst.loader_version.is_empty()
                                    || matches!(
                                        inst.loader_version.as_str(),
                                        "stable" | "latest" | "recommended"
                                    ))
                            {
                                inst.loader_version = actual;
                            }
                        }
                    }
                    self.save();
                    self.save_jobs();
                    if launch_after {
                        to_launch = Some(id);
                    }
                }
                Event::Versions(versions) => {
                    if !versions.is_empty() {
                        if !self.create.mc_touched || self.create.mc.is_empty() {
                            self.create.mc = versions[0].clone();
                            self.fetch_loader_versions();
                        }
                        self.mc_versions = versions;
                    }
                }
                Event::LoaderVersions { loader, mc, result } => {
                    if self.create.loader == loader && self.create.mc == mc {
                        self.loader_versions = result.unwrap_or_default();
                    }
                }
                Event::CatalogResults { seq, result } => {
                    if let Some(catalog) = self.catalog.as_mut() {
                        if catalog.seq == seq {
                            catalog.loading = false;
                            match result {
                                Ok(response) => {
                                    catalog.results = response.hits;
                                    catalog.total_hits = response.total_hits;
                                    let urls: Vec<String> = catalog
                                        .results
                                        .iter()
                                        .filter_map(|hit| hit.icon_url.clone())
                                        .filter(|url| !catalog.icon_paths.contains_key(url))
                                        .collect();
                                    if !urls.is_empty() {
                                        let http = self.http.clone();
                                        let paths = self.paths.clone();
                                        let tx = self.tx.clone();
                                        std::thread::spawn(move || {
                                            for url in urls {
                                                if let Some(path) =
                                                    download_icon(&http, &paths, &url)
                                                {
                                                    let _ =
                                                        tx.send(Event::CatalogIcon { url, path });
                                                }
                                            }
                                        });
                                    }
                                }
                                Err(error) => catalog.error = Some(error),
                            }
                        }
                    }
                }
                Event::CatalogProject { project_id, result } => {
                    if let Some(catalog) = self.catalog.as_mut() {
                        let Some(view) = catalog.project.as_mut() else {
                            continue;
                        };
                        if view.hit.project_id != project_id {
                            continue;
                        }
                        view.loading = false;
                        let mut gallery_urls: Vec<String> = Vec::new();
                        match result {
                            Ok((project, versions)) => {
                                gallery_urls.extend(
                                    project
                                        .gallery
                                        .iter()
                                        .filter(|image| !image.url.is_empty())
                                        .map(|image| image.url.clone()),
                                );
                                if let Some(icon) = project.icon_url.clone() {
                                    gallery_urls.push(icon);
                                }
                                gallery_urls.extend(crate::modrinth::markdown_image_urls(
                                    &project.body,
                                ));
                                for version in &versions {
                                    if let Some(changelog) = version.changelog.as_deref() {
                                        gallery_urls.extend(crate::modrinth::markdown_image_urls(
                                            changelog,
                                        ));
                                    }
                                }
                                view.project = Some(project);
                                view.versions = versions;
                            }
                            Err(error) => view.error = Some(error),
                        }
                        if !gallery_urls.is_empty() {
                            let mut unique: Vec<String> = Vec::new();
                            for url in gallery_urls {
                                if unique.len() >= 40 {
                                    break;
                                }
                                if !unique.iter().any(|existing| existing == &url) {
                                    unique.push(url);
                                }
                            }
                            let http = self.http.clone();
                            let paths = self.paths.clone();
                            let tx = self.tx.clone();
                            std::thread::spawn(move || {
                                for url in unique {
                                    if let Some(path) = download_icon(&http, &paths, &url) {
                                        let _ = tx.send(Event::CatalogIcon { url, path });
                                    }
                                }
                            });
                        }
                    }
                }
                Event::CatalogCategories { seq, result } => {
                    if let Some(catalog) = self.catalog.as_mut() {
                        if catalog.categories_seq == seq {
                            match result {
                                Ok(categories) => {
                                    catalog.categories = categories;
                                    if let Some(category) = catalog.category.clone() {
                                        if !catalog.categories.iter().any(|(id, _)| id == &category)
                                        {
                                            catalog.category = None;
                                        }
                                    }
                                }
                                Err(_) => catalog.categories.clear(),
                            }
                            catalog.categories_for =
                                Some((catalog.source, catalog.project_type.clone()));
                        }
                    }
                }
                Event::CatalogIcon { url, path } => {
                    if let Some(catalog) = self.catalog.as_mut() {
                        catalog.icon_paths.insert(url, path);
                    }
                }
                Event::ContentIcon { url, path } => {
                    self.content_icons_pending.remove(&url);
                    if !path.is_empty() {
                        self.content_icons.insert(url, path);
                    }
                }
                Event::ScreenshotThumb { key, image } => {
                    self.screenshot_pending.remove(&key);
                    if let Some(image) = image {
                        let texture = ctx.load_texture(
                            format!("ferrum-{key}"),
                            image,
                            egui::TextureOptions::LINEAR,
                        );
                        self.textures.insert(key, texture);
                    } else {
                        self.screenshot_failed.insert(key, Instant::now());
                    }
                }
                Event::ViewerImage { path, image } => {
                    let key = format!("full:{path}");
                    self.screenshot_pending.remove(&key);
                    if let Some(image) = image {
                        let texture = ctx.load_texture(
                            format!("ferrum-{key}"),
                            image,
                            egui::TextureOptions::LINEAR,
                        );
                        self.textures.insert(key, texture);
                    } else {
                        self.screenshot_failed.insert(key, Instant::now());
                    }
                }
                Event::ContentMeta { instance_id } => {
                    self.content_meta_pending.remove(&instance_id);
                    self.invalidate_content_cache();
                }
                Event::ContentVersions { seq, result } => {
                    if let Some(picker) = self.content_version_picker.as_mut() {
                        if picker.seq == seq {
                            picker.loading = false;
                            match result {
                                Ok(versions) => {
                                    if picker.selected_version_id.is_empty() {
                                        picker.selected_version_id = versions
                                            .iter()
                                            .find(|version| picker.compatible(version))
                                            .map(|version| version.id.clone())
                                            .unwrap_or_default();
                                    }
                                    picker.versions = versions;
                                }
                                Err(error) => picker.error = Some(error),
                            }
                        }
                    }
                }
                Event::HorizonIndex(result) => {
                    self.horizon_index_loading = false;
                    match result {
                        Ok(index) => {
                            self.horizon_index_error = None;
                            self.horizon_index = Some(index);
                            self.invalidate_content_cache();
                            if self
                                .catalog
                                .as_ref()
                                .map(|catalog| catalog.source == CatalogSource::Horizon)
                                .unwrap_or(false)
                            {
                                self.catalog_search();
                            }
                        }
                        Err(error) => {
                            if let Some(catalog) = self.catalog.as_mut() {
                                if catalog.source == CatalogSource::Horizon {
                                    catalog.loading = false;
                                    catalog.error = Some(error.clone());
                                }
                            }
                            self.horizon_index_error = Some(error);
                        }
                    }
                }
                Event::GameLaunched {
                    id,
                    seq,
                    world,
                    outcome,
                } => {
                    if self.launching.as_deref() == Some(id.as_str()) && seq == self.launch_seq {
                        self.launching = None;
                        match outcome {
                            LaunchOutcome::Started(child) => {
                                if let Some(instance) = self.data.instance_mut(&id) {
                                    instance.last_played = Some(now_secs());
                                }
                                self.save();
                                let pid = child.id();
                                let started_unix = crate::win::process_start_unix(pid)
                                    .unwrap_or_else(now_secs);
                                let session_path = self
                                    .data
                                    .instance(&id)
                                    .map(|inst| game_session_path(&self.paths, inst))
                                    .unwrap_or_else(|| {
                                        self.paths.instances.join(&id).join(GAME_SESSION_FILE)
                                    });
                                let state = GameSessionState {
                                    instance_id: id.clone(),
                                    pid,
                                    started_unix,
                                };
                                if let Ok(text) = serde_json::to_string(&state) {
                                    let _ = std::fs::write(&session_path, text);
                                }
                                let elapsed = now_secs().saturating_sub(started_unix);
                                let started = Instant::now()
                                    .checked_sub(Duration::from_secs(elapsed))
                                    .unwrap_or_else(Instant::now);
                                self.running = Some(RunningGame {
                                    instance_id: id,
                                    pid,
                                    child: Some(child),
                                    started,
                                    session_path,
                                });
                            }
                            LaunchOutcome::NeedsInstall => {
                                if !world {
                                    self.start_install(&id, true);
                                }
                            }
                            LaunchOutcome::Failed(error) => {
                                log_error(&self.paths.root, &format!("launch {id}: {error}"));
                            }
                        }
                    } else if let LaunchOutcome::Started(mut child) = outcome {
                        // Launch was canceled while the process was starting.
                        let _ = child.kill();
                        let _ = child.wait();
                    }
                }
                Event::ContentDone { result, .. } => {
                    self.invalidate_content_cache();
                    self.content_active = None;
                    if let Err(error) = result {
                        log_error(&self.paths.root, &format!("content install: {error}"));
                    }
                    self.start_next_content_job();
                }
                Event::InstallError { id, message } => {
                    if let Some(install) = self
                        .installs
                        .iter_mut()
                        .find(|install| install.instance_id == id)
                    {
                        install.error = Some(message.clone());
                        install.phase = "Installation failed".to_owned();
                    }
                    self.save_jobs();
                    log_error(&self.paths.root, &format!("install {id}: {message}"));
                    
                }
                Event::UpdateCheck { result } => match result {
                    Ok((tag, url)) => {
                        let latest = tag.trim().trim_start_matches(['v', 'V']).to_owned();
                        if latest.is_empty() {
                            self.update_status = UpdateStatus::Failed;
                        } else if version_is_newer(&latest, env!("CARGO_PKG_VERSION")) {
                            self.update_status = UpdateStatus::Available {
                                version: latest,
                                url,
                            };
                        } else {
                            self.update_status = UpdateStatus::UpToDate;
                        }
                    }
                    Err(_) => self.update_status = UpdateStatus::Failed,
                },
            }
        }

        if let Some(id) = to_launch {
            self.start_game(&id);
        }

        if any {
            ctx.request_repaint();
        }

        // Auto-hide successful install toasts; errors stay until closed.
        let before = self.installs.len();
        self.installs.retain(|install| {
            !(install.done
                && install.error.is_none()
                && install
                    .done_at
                    .map(|done_at| done_at.elapsed() > Duration::from_secs(6))
                    .unwrap_or(false))
        });
        if self.installs.len() != before {
            self.save_jobs();
        }

        // Check the game process.
        let mut exited = None;
        if let Some(running) = &mut self.running {
            if running.exited() {
                exited = Some((
                    running.instance_id.clone(),
                    running.started.elapsed().as_secs(),
                    running.session_path.clone(),
                ));
            }
        }
        if let Some((id, elapsed, session_path)) = exited {
            self.running = None;
            let _ = std::fs::remove_file(&session_path);
            self.finish_running(&id, elapsed);
        }

        // Check the local server process.
        let mut server_exited = None;
        let mut last_server_logs = Vec::new();
        if let Some(server) = &mut self.server {
            if server.exited() {
                last_server_logs = server.output(600);
                server_exited = Some((
                    server.instance_id.clone(),
                    server.started.elapsed().as_secs(),
                ));
            }
        }
        if let Some((id, elapsed)) = server_exited {
            self.server = None;
            self.server_stop_at = None;
            self.server_logs_cache = Some((id.clone(), last_server_logs));
            if let Some(instance) = self.data.instance_mut(&id) {
                instance.server_uptime = instance.server_uptime.saturating_add(elapsed);
            }
            self.save();
        }
        if let Some(server) = &mut self.server {
            server.sample();
        }
    }
}

fn non_empty(value: String) -> Option<String> {
    let value = value.trim();
    if value.is_empty() {
        None
    } else {
        Some(value.to_owned())
    }
}

fn valid_file_name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(tr("The name cannot be empty").to_owned());
    }
    if name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Err(tr("The name contains invalid characters").to_owned());
    }
    Ok(name.to_owned())
}

fn icon_hash(url: &str) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in url.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn cached_icon_path(paths: &Paths, url: &str) -> Option<std::path::PathBuf> {
    let hash = icon_hash(url);
    let dir = paths.root.join("cache").join("icons");
    for extension in ["png", "jpg", "webp", "gif"] {
        let cached = dir.join(format!("{hash:016x}.{extension}"));
        if cached.exists() {
            return Some(cached);
        }
    }
    None
}

fn content_signature(inst: &Instance, paths: &Paths) -> u64 {    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    let instance_dir = paths.instance_dir(inst);
    let folders: &[&str] = if inst.loader.is_horizon() {
        &["horizon-mods", "resourcepacks", "shaderpacks"]
    } else {
        &["mods", "resourcepacks", "shaderpacks", "datapacks"]
    };
    for folder in folders {
        folder.hash(&mut hasher);
        let Ok(read) = std::fs::read_dir(instance_dir.join(folder)) else {
            continue;
        };
        let mut items: Vec<(String, u64, u64)> = read
            .flatten()
            .map(|entry| {
                let name = entry.file_name().to_string_lossy().to_string();
                let meta = entry.metadata().ok();
                let len = meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
                let modified = meta
                    .and_then(|meta| meta.modified().ok())
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|duration| duration.as_secs())
                    .unwrap_or(0);
                (name, len, modified)
            })
            .collect();
        items.sort();
        items.hash(&mut hasher);
    }
    if inst.loader.is_horizon() {
        if let Ok(text) = std::fs::read_to_string(instance_dir.join("horizon-mods.txt")) {
            text.hash(&mut hasher);
        }
    }
    hasher.finish()
}

fn download_icon(http: &Http, paths: &Paths, url: &str) -> Option<String> {
    if let Some(cached) = cached_icon_path(paths, url) {
        return Some(cached.display().to_string());
    }
    let hash = icon_hash(url);
    let dir = paths.root.join("cache").join("icons");
    std::fs::create_dir_all(&dir).ok()?;
    let bytes = http.get_bytes(url).ok()?;
    if bytes.is_empty() {
        return None;
    }
    let extension = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else if bytes.starts_with(b"GIF8") {
        "gif"
    } else {
        "png"
    };
    let path = dir.join(format!("{hash:016x}.{extension}"));
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, bytes).ok()?;
    std::fs::rename(&tmp, &path).ok()?;
    Some(path.display().to_string())
}

fn copy_dir(source: &std::path::Path, target: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        let path = entry.path();
        let destination = target.join(entry.file_name());
        if path.is_dir() {
            copy_dir(&path, &destination)?;
        } else if path.is_file() {
            std::fs::copy(&path, &destination)?;
        }
    }
    Ok(())
}

fn detect_os_version() -> String {
    #[cfg(windows)]
    {
        let mut command = std::process::Command::new("cmd");
        command.args(["/C", "ver"]);
        crate::win::hide_console(&mut command);
        if let Ok(output) = command.output() {
            let text = String::from_utf8_lossy(&output.stdout);
            if let Some(start) = text.find("Version ") {
                if let Some(end) = text[start..].find(']') {
                    return format!("Windows {}", &text[start + 8..start + end]);
                }
            }
        }
        "Windows".to_owned()
    }
    #[cfg(not(windows))]
    {
        std::env::consts::OS.to_owned()
    }
}

fn log_error(root: &std::path::Path, message: &str) {
    use std::io::Write;
    let path = root.join("launcher.log");
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
    {
        let _ = writeln!(file, "[{}] {message}", now_secs());
    }
}

#[cfg(windows)]
fn set_title_bar_theme(light: bool) -> bool {
    use std::ffi::c_void;
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "user32")]
    extern "system" {
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
    }
    #[link(name = "dwmapi")]
    extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: *mut c_void,
            attribute: u32,
            value: *const c_void,
            size: u32,
        ) -> i32;
    }

    let title: Vec<u16> = std::ffi::OsStr::new("Ferrum Launcher")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
        if hwnd.is_null() {
            return false;
        }
        let dark: i32 = if light { 0 } else { 1 };
        // 20 = DWMWA_USE_IMMERSIVE_DARK_MODE (Win10 2004+); 19 on older builds.
        let _ = DwmSetWindowAttribute(hwnd, 20, &dark as *const i32 as *const c_void, 4);
        let _ = DwmSetWindowAttribute(hwnd, 19, &dark as *const i32 as *const c_void, 4);
        // Win11: caption + border (COLORREF is 0x00BBGGRR).
        let (caption, border): (u32, u32) = if light {
            (0x00f8_f5f4, 0x00e0_e2ea)
        } else {
            (0x0011_1113, 0x000d_0a0a)
        };
        let _ = DwmSetWindowAttribute(hwnd, 35, &caption as *const u32 as *const c_void, 4);
        let _ = DwmSetWindowAttribute(hwnd, 34, &border as *const u32 as *const c_void, 4);
    }
    true
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if !self.window_centered {
            if let Some(command) = egui::ViewportCommand::center_on_screen(ctx) {
                ctx.send_viewport_cmd(command);
                self.window_centered = true;
            }
        }
        if self.tray_restore.swap(false, Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if self.tray_quit.swap(false, Ordering::Relaxed) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        let theme_changed = self.pending_theme.is_some();
        if let Some(choice) = self.pending_theme.take() {
            theme::set_mode(match choice {
                ThemeChoice::Oled => theme::Mode::Oled,
                ThemeChoice::Light => theme::Mode::Light,
                ThemeChoice::System => theme::Mode::System,
            });
            theme::install_style(ctx);
            #[cfg(windows)]
            {
                self.titlebar_dark = set_title_bar_theme(theme::is_light());
            }
            ctx.request_repaint();
        }
        if !self.content_icons_pending.is_empty()
            || !self.content_meta_pending.is_empty()
            || !self.screenshot_pending.is_empty()
            || self
                .content_version_picker
                .as_ref()
                .map(|picker| picker.loading)
                .unwrap_or(false)
        {
            ctx.request_repaint_after(Duration::from_millis(200));
        }
        if let Some(viewer) = &self.image_viewer {
            if !self.textures.contains_key(&format!("full:{}", viewer.path)) {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        if self.running.is_some() {
            // Keep the live playtime on the instance page ticking.
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        if !self.titlebar_dark {
            #[cfg(windows)]
            {
                self.titlebar_dark = set_title_bar_theme(theme::is_light());
            }
            #[cfg(not(windows))]
            {
                self.titlebar_dark = true;
            }
        }
        if matches!(self.page, Page::Create | Page::Settings)
            && ctx.input(|i| i.key_pressed(egui::Key::Escape))
        {
            self.close_modal();
        }
        self.poll_events(ctx);
        crate::ui::draw(self, ctx);
        if theme_changed {
            ctx.request_repaint();
        }
        if !self.installs.is_empty()
            || self.running.is_some()
            || self.server.is_some()
            || matches!(self.update_status, UpdateStatus::Checking)
        {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }
}

fn decode_color_image(path: &str, max_size: Option<u32>) -> Option<egui::ColorImage> {
    let decoded = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?
        .decode()
        .ok()?;
    let image = match max_size {
        Some(max) if decoded.width() > max || decoded.height() > max => {
            decoded.thumbnail(max, max)
        }
        _ => decoded,
    };
    let rgba = image.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

#[cfg(test)]
mod tests {
    use super::version_is_newer;

    #[test]
    fn content_preferences_round_trip() {
        use super::{ContentFilter, ContentSort};
        for sort in [
            ContentSort::NameAsc,
            ContentSort::NameDesc,
            ContentSort::Newest,
            ContentSort::Oldest,
        ] {
            assert_eq!(ContentSort::from_code(sort.code()), sort);
        }
        assert_eq!(
            ContentSort::from_code_or("", ContentSort::Newest),
            ContentSort::Newest
        );
        let mut filter = ContentFilter::ALL;
        filter.toggle(ContentFilter::MODS);
        filter.toggle(ContentFilter::ENABLED);
        let restored = ContentFilter::from_bits(filter.bits());
        assert!(restored.has(ContentFilter::MODS));
        assert!(restored.has(ContentFilter::ENABLED));
        assert!(!restored.has(ContentFilter::SHADERS));
        assert!(!restored.is_all());
    }

    #[test]
    fn update_version_comparison() {
        assert!(version_is_newer("0.8.85", "0.8.84"));
        assert!(version_is_newer("v0.9.0", "0.8.84"));
        assert!(version_is_newer("1.0", "0.9.9"));
        assert!(!version_is_newer("0.8.84", "0.8.84"));
        assert!(!version_is_newer("v0.3.0", "0.8.84"));
        assert!(!version_is_newer("", "0.8.84"));
    }
}
