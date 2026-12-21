use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Loader {
    #[default]
    Vanilla,
    Forge,
    NeoForge,
    Fabric,
    Quilt,
    Horizon,
}

impl Loader {
    pub fn name(self) -> &'static str {
        match self {
            Loader::Vanilla => "Vanilla",
            Loader::Forge => "Forge",
            Loader::NeoForge => "NeoForge",
            Loader::Fabric => "Fabric",
            Loader::Quilt => "Quilt",
            Loader::Horizon => "Horizon",
        }
    }

    pub fn all() -> [Loader; 6] {
        [
            Loader::Vanilla,
            Loader::Fabric,
            Loader::NeoForge,
            Loader::Forge,
            Loader::Quilt,
            Loader::Horizon,
        ]
    }

    pub fn is_horizon(self) -> bool {
        matches!(self, Loader::Horizon)
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum InstanceTab {
    Content,
    Files,
    Screenshots,
    Worlds,
    Logs,
    Server,
}

impl InstanceTab {
    pub const ALL: [InstanceTab; 6] = [
        InstanceTab::Content,
        InstanceTab::Files,
        InstanceTab::Screenshots,
        InstanceTab::Worlds,
        InstanceTab::Logs,
        InstanceTab::Server,
    ];

    pub fn index(self) -> usize {
        match self {
            InstanceTab::Content => 0,
            InstanceTab::Files => 1,
            InstanceTab::Screenshots => 2,
            InstanceTab::Worlds => 3,
            InstanceTab::Logs => 4,
            InstanceTab::Server => 5,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct InstanceTabs {
    #[serde(default = "default_tab_order")]
    pub order: Vec<InstanceTab>,
    #[serde(default = "default_true")]
    pub show_files: bool,
    #[serde(default = "default_true")]
    pub show_screenshots: bool,
    #[serde(default = "default_true")]
    pub show_worlds: bool,
    #[serde(default = "default_true")]
    pub show_logs: bool,
    #[serde(default)]
    pub show_server: bool,
}

fn default_tab_order() -> Vec<InstanceTab> {
    InstanceTab::ALL.to_vec()
}

impl Default for InstanceTabs {
    fn default() -> Self {
        Self {
            order: default_tab_order(),
            show_files: true,
            show_screenshots: true,
            show_worlds: true,
            show_logs: true,
            show_server: false,
        }
    }
}

impl InstanceTabs {
    pub fn normalize(&mut self) {
        let mut seen: Vec<InstanceTab> = Vec::with_capacity(InstanceTab::ALL.len());
        let mut order: Vec<InstanceTab> = Vec::with_capacity(InstanceTab::ALL.len());
        for tab in self.order.drain(..) {
            if !seen.contains(&tab) {
                seen.push(tab);
                order.push(tab);
            }
        }
        for tab in InstanceTab::ALL {
            if !seen.contains(&tab) {
                seen.push(tab);
                order.push(tab);
            }
        }
        self.order = order;
    }

    pub fn is_visible(&self, tab: InstanceTab) -> bool {
        match tab {
            InstanceTab::Content => true,
            InstanceTab::Files => self.show_files,
            InstanceTab::Screenshots => self.show_screenshots,
            InstanceTab::Worlds => self.show_worlds,
            InstanceTab::Logs => self.show_logs,
            InstanceTab::Server => self.show_server,
        }
    }

    pub fn visible_tabs(&self) -> Vec<InstanceTab> {
        let mut copy = self.clone();
        copy.normalize();
        let order = std::mem::take(&mut copy.order);
        order
            .into_iter()
            .filter(|tab| copy.is_visible(*tab))
            .collect()
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Instance {
    pub id: String,
    pub name: String,
    #[serde(default = "default_mc")]
    pub mc: String,
    #[serde(default)]
    pub loader: Loader,
    #[serde(default)]
    pub loader_version: String,
    #[serde(default)]
    pub created: u64,
    #[serde(default)]
    pub last_played: Option<u64>,
    #[serde(default)]
    pub playtime: u64,
    #[serde(default)]
    pub server_uptime: u64,
    #[serde(default)]
    pub server_sessions: u64,
    #[serde(default)]
    pub server_last_started: Option<u64>,
    #[serde(default)]
    pub icon_path: Option<String>,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub memory_mb: Option<u32>,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default)]
    pub jvm_args: Option<String>,
    #[serde(default)]
    pub game_args: Option<String>,
    #[serde(default)]
    pub env_vars: Option<String>,
    #[serde(default)]
    pub resolution: Option<[u32; 2]>,
    #[serde(default)]
    pub fullscreen: Option<bool>,
    #[serde(default)]
    pub hook_pre_launch: Option<String>,
    #[serde(default)]
    pub hook_wrapper: Option<String>,
    #[serde(default)]
    pub hook_post_exit: Option<String>,
    #[serde(default)]
    pub disable_logs: bool,
    #[serde(default)]
    pub tabs: Option<InstanceTabs>,
}

fn default_mc() -> String {
    "1.20.1".to_owned()
}

impl Instance {
    pub fn new(
        name: impl Into<String>,
        mc: impl Into<String>,
        loader: Loader,
        loader_version: impl Into<String>,
    ) -> Self {
        Self {
            id: new_id(),
            name: name.into(),
            mc: mc.into(),
            loader,
            loader_version: loader_version.into(),
            created: now_secs(),
            last_played: None,
            playtime: 0,
            server_uptime: 0,
            server_sessions: 0,
            server_last_started: None,
            icon_path: None,
            group: None,
            memory_mb: None,
            java_path: None,
            jvm_args: None,
            game_args: None,
            env_vars: None,
            resolution: None,
            fullscreen: None,
            hook_pre_launch: None,
            hook_wrapper: None,
            hook_post_exit: None,
            disable_logs: false,
            tabs: None,
        }
    }

    pub fn meta_line(&self) -> String {
        match self.loader {
            Loader::Vanilla => format!("Minecraft {}", self.mc),
            Loader::Forge => format!("Forge {} • {}", self.loader_version, self.mc),
            Loader::NeoForge => format!("NeoForge {} • {}", self.loader_version, self.mc),
            Loader::Fabric => format!("Fabric {} • {}", self.loader_version, self.mc),
            Loader::Quilt => format!("Quilt {} • {}", self.loader_version, self.mc),
            Loader::Horizon => format!("Horizon • Minecraft {}", self.mc),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DefaultOptionsMode {
    #[default]
    None,
    File,
    Instance,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Data {
    #[serde(default = "default_account")]
    pub account: String,
    #[serde(default)]
    pub accounts: Vec<String>,
    #[serde(default)]
    pub instances: Vec<Instance>,
    #[serde(default)]
    pub default_options_mode: DefaultOptionsMode,
    #[serde(default)]
    pub default_options_path: Option<String>,
    #[serde(default)]
    pub default_options_instance: Option<String>,
    #[serde(default = "default_memory")]
    pub memory_mb: u32,
    #[serde(default)]
    pub java_path: Option<String>,
    #[serde(default = "default_theme")]
    pub theme: String,
    #[serde(default = "default_lang")]
    pub lang: String,
    #[serde(default)]
    pub curseforge_api_key: String,
    #[serde(default)]
    pub minimize_to_tray: bool,
    #[serde(default)]
    pub default_tabs: InstanceTabs,
    #[serde(default)]
    pub content_sort: String,
    #[serde(default)]
    pub content_filter: u8,
    #[serde(default)]
    pub screenshot_sort: String,
}

fn default_lang() -> String {
    "en".to_owned()
}

fn default_true() -> bool {
    true
}

fn default_theme() -> String {
    "dark".to_owned()
}

fn default_memory() -> u32 {
    4096
}

fn default_account() -> String {
    let user = std::env::var("USERNAME")
        .or_else(|_| std::env::var("USER"))
        .unwrap_or_else(|_| "Player".to_owned());
    let clean: String = user
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_')
        .take(16)
        .collect();
    if clean.len() >= 3 {
        clean
    } else {
        "Player".to_owned()
    }
}

impl Default for Data {
    fn default() -> Self {
        let account = default_account();
        Self {
            accounts: vec![account.clone()],
            account,
            instances: Vec::new(),
            default_options_mode: DefaultOptionsMode::None,
            default_options_path: None,
            default_options_instance: None,
            memory_mb: default_memory(),
            java_path: None,
            theme: default_theme(),
            lang: default_lang(),
            curseforge_api_key: String::new(),
            minimize_to_tray: false,
            default_tabs: InstanceTabs::default(),
            content_sort: String::new(),
            content_filter: 0,
            screenshot_sort: String::new(),
        }
    }
}

impl Data {
    pub fn ensure_default_instance(&mut self) {
        if self.instances.is_empty() {
            self.instances.push(Instance::new(
                "Forge 1.20.1",
                "1.20.1",
                Loader::Forge,
                "47.4.29",
            ));
        }
    }

    pub fn load(paths: &Paths) -> Self {
        let file = paths.state_file();
        let mut data: Data = std::fs::read_to_string(&file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        if data.accounts.is_empty() && !data.account.trim().is_empty() {
            data.accounts.push(data.account.clone());
        }
        data.default_tabs.normalize();
        for inst in &mut data.instances {
            if let Some(tabs) = &mut inst.tabs {
                tabs.normalize();
            }
        }
        if !file.exists() {
            data.ensure_default_instance();
        }
        data
    }

    pub fn save(&self, paths: &Paths) -> Result<(), String> {
        std::fs::create_dir_all(&paths.root).map_err(|e| e.to_string())?;
        let file = paths.state_file();
        let tmp = file.with_extension("json.tmp");
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(&tmp, json).map_err(|e| e.to_string())?;
        let _ = std::fs::remove_file(&file);
        std::fs::rename(&tmp, &file).map_err(|e| e.to_string())
    }

    pub fn instance(&self, id: &str) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }

    pub fn instance_mut(&mut self, id: &str) -> Option<&mut Instance> {
        self.instances.iter_mut().find(|i| i.id == id)
    }
}

#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
    pub meta: PathBuf,
    pub versions: PathBuf,
    pub libraries: PathBuf,
    pub assets: PathBuf,
    pub instances: PathBuf,
}

pub fn default_data_dir() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("FerrumLauncher");
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(data) = std::env::var("XDG_DATA_HOME") {
            if !data.trim().is_empty() {
                return PathBuf::from(data).join("FerrumLauncher");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("FerrumLauncher");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("FerrumLauncher");
        }
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.to_path_buf()))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("FerrumData")
}

impl Paths {
    pub fn detect() -> Self {
        let default_root = default_data_dir();
        let root = if let Ok(dir) = std::env::var("FERRUM_DATA") {
            PathBuf::from(dir)
        } else {
            let pointer = default_root.join("data_path.txt");
            let configured = std::fs::read_to_string(&pointer)
                .ok()
                .map(|value| value.trim().to_owned())
                .filter(|value| !value.is_empty())
                .map(PathBuf::from);
            configured.unwrap_or_else(|| default_root.clone())
        };
        let meta = root.join("meta");
        let paths = Self {
            versions: meta.join("versions"),
            libraries: meta.join("libraries"),
            assets: meta.join("assets"),
            instances: root.join("instances"),
            meta,
            root,
        };
        let _ = std::fs::create_dir_all(&paths.instances);
        let _ = std::fs::create_dir_all(&paths.versions);
        let _ = std::fs::create_dir_all(&paths.libraries);
        let _ = std::fs::create_dir_all(paths.assets.join("indexes"));
        let _ = std::fs::create_dir_all(paths.assets.join("objects"));
        let _ = std::fs::create_dir_all(paths.meta.join("log_configs"));
        let _ = std::fs::create_dir_all(paths.meta.join("natives"));
        paths
    }

    pub fn state_file(&self) -> PathBuf {
        self.root.join("state.json")
    }

    pub fn instance_dir(&self, inst: &Instance) -> PathBuf {
        self.instances.join(&inst.id)
    }

    pub fn version_dir(&self, id: &str) -> PathBuf {
        self.versions.join(id)
    }

    pub fn version_json(&self, id: &str) -> PathBuf {
        self.version_dir(id).join(format!("{id}.json"))
    }

    pub fn client_jar(&self, mc: &str) -> PathBuf {
        self.version_dir(mc).join(format!("{mc}.jar"))
    }

    pub fn marker(&self, inst: &Instance) -> PathBuf {
        self.instance_dir(inst).join(".ferrum-installed")
    }

    pub fn natives_dir(&self, id: &str) -> PathBuf {
        self.meta.join("natives").join(sanitize(id))
    }

    pub fn log_config(&self, id: &str) -> PathBuf {
        self.meta.join("log_configs").join(id)
    }

    pub fn instance_logs(&self, inst: &Instance) -> PathBuf {
        self.instance_dir(inst).join("logs")
    }
}

pub fn set_data_dir(path: &Path) -> Result<(), String> {
    let default_root = default_data_dir();
    std::fs::create_dir_all(&default_root).map_err(|e| e.to_string())?;
    std::fs::write(
        default_root.join("data_path.txt"),
        path.display().to_string(),
    )
    .map_err(|e| e.to_string())
}

pub fn sanitize(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

pub fn new_id() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{:x}", nanos)
}

pub fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (month as i64 + 9) % 12;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Parses an RFC 3339 timestamp (`2024-01-31T12:34:56Z`) into unix seconds.
pub fn parse_rfc3339_secs(value: &str) -> Option<u64> {
    let year: i64 = value.get(0..4)?.parse().ok()?;
    let month: u32 = value.get(5..7)?.parse().ok()?;
    let day: u32 = value.get(8..10)?.parse().ok()?;
    let hour: i64 = value.get(11..13)?.parse().ok()?;
    let minute: i64 = value.get(14..16)?.parse().ok()?;
    let second: i64 = value.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let secs = days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second;
    u64::try_from(secs).ok()
}

pub fn format_relative(ts: u64) -> String {
    use crate::i18n::tr;
    let now = now_secs();
    if ts > now {
        return tr("just now").to_owned();
    }
    let d = now - ts;
    if d < 60 {
        tr("just now").to_owned()
    } else if d < 3600 {
        format!("{} {}", d / 60, tr("m ago"))
    } else if d < 86_400 {
        format!("{} {}", d / 3600, tr("h ago"))
    } else if d < 86_400 * 30 {
        format!("{} {}", d / 86_400, tr("d ago"))
    } else if d < 86_400 * 365 {
        format!("{} {}", d / (86_400 * 30), tr("mo ago"))
    } else {
        format!("{} {}", d / (86_400 * 365), tr("y ago"))
    }
}

pub fn format_playtime(secs: u64) -> String {
    use crate::i18n::tr;
    if secs < 60 {
        return format!("0 {}", tr("minutes"));
    }
    if secs < 3600 {
        return format!("{} {}", secs / 60, tr("minutes"));
    }
    let hours = secs as f64 / 3600.0;
    if hours < 10.0 {
        format!("{hours:.1} {}", tr("hours"))
    } else {
        format!("{} {}", hours.floor() as u64, tr("hours"))
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.1} GiB", b / GIB)
    } else {
        format!("{:.1} MiB", b / MIB)
    }
}

pub fn offline_uuid(name: &str) -> String {
    let digest = md5::compute(format!("OfflinePlayer:{name}").as_bytes());
    let mut b = digest.0;
    b[6] = (b[6] & 0x0f) | 0x30;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

pub fn is_valid_username(name: &str) -> bool {
    (3..=16).contains(&name.chars().count())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn open_folder(path: &Path) {
    let _ = std::fs::create_dir_all(path);
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

pub fn open_path(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe").arg(path).spawn();
    }
    #[cfg(not(windows))]
    {
        let _ = std::process::Command::new("xdg-open").arg(path).spawn();
    }
}

pub fn reveal_path(path: &Path) {
    #[cfg(windows)]
    {
        let _ = std::process::Command::new("explorer.exe")
            .arg(format!("/select,{}", path.display()))
            .spawn();
    }
    #[cfg(not(windows))]
    {
        if let Some(parent) = path.parent() {
            open_folder(parent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rfc3339_timestamps() {
        assert_eq!(parse_rfc3339_secs("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_rfc3339_secs("2024-01-01T00:00:00Z"),
            Some(1_704_067_200)
        );
        assert_eq!(
            parse_rfc3339_secs("2024-06-15T12:34:56Z"),
            Some(1_718_454_896)
        );
        assert_eq!(parse_rfc3339_secs("garbage"), None);
    }

    #[test]
    fn instance_tabs_defaults_and_normalize() {
        let default = InstanceTabs::default();
        assert_eq!(default.order, InstanceTab::ALL.to_vec());
        assert!(default.show_files);
        assert!(default.show_screenshots);
        assert!(default.show_worlds);
        assert!(default.show_logs);
        assert!(!default.show_server);
        assert_eq!(
            default.visible_tabs(),
            vec![
                InstanceTab::Content,
                InstanceTab::Files,
                InstanceTab::Screenshots,
                InstanceTab::Worlds,
                InstanceTab::Logs,
            ]
        );

        let mut custom = InstanceTabs {
            order: vec![InstanceTab::Server, InstanceTab::Logs, InstanceTab::Server],
            show_server: true,
            show_screenshots: false,
            ..InstanceTabs::default()
        };
        custom.normalize();
        assert_eq!(
            custom.order,
            vec![
                InstanceTab::Server,
                InstanceTab::Logs,
                InstanceTab::Content,
                InstanceTab::Files,
                InstanceTab::Screenshots,
                InstanceTab::Worlds,
            ]
        );
        assert!(custom.visible_tabs().contains(&InstanceTab::Server));
        assert!(!custom.visible_tabs().contains(&InstanceTab::Screenshots));
        let encoded = serde_json::to_string(&custom).unwrap();
        let decoded: InstanceTabs = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, custom);

        let legacy: Instance =
            serde_json::from_str(r#"{"id":"x","name":"Legacy"}"#).unwrap();
        assert!(legacy.tabs.is_none());
        assert!(!legacy.disable_logs);
    }
}
