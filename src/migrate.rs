//! Discovery and migration of profiles from other Minecraft launchers.
//!
//! Only metadata that Ferrum can actually use is imported: game folder
//! contents, per-instance memory/Java overrides and a few global settings.
//! The source launcher is never modified.

use crate::model::{is_valid_username, Data, Instance, Loader, Paths};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Data model
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LauncherKind {
    Prism,
    MultiMc,
    PolyMc,
    CurseForge,
    Modrinth,
    AstralRinth,
    AtLauncher,
    GdLauncher,
    SkLauncher,
    Official,
    TLauncher,
    Hmcl,
    Manual,
}

impl LauncherKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::Prism => "Prism Launcher",
            Self::MultiMc => "MultiMC",
            Self::PolyMc => "PolyMC",
            Self::CurseForge => "CurseForge",
            Self::Modrinth => "Modrinth App",
            Self::AstralRinth => "AstralRinth",
            Self::AtLauncher => "ATLauncher",
            Self::GdLauncher => "GDLauncher",
            Self::SkLauncher => "SKLauncher",
            Self::Official => "Minecraft",
            Self::TLauncher => "TLauncher",
            Self::Hmcl => "HMCL",
            Self::Manual => "Folder",
        }
    }

    pub fn badge(self) -> &'static str {
        match self {
            Self::Prism => "Pr",
            Self::MultiMc => "MM",
            Self::PolyMc => "Po",
            Self::CurseForge => "CF",
            Self::Modrinth => "MR",
            Self::AstralRinth => "AR",
            Self::AtLauncher => "AT",
            Self::GdLauncher => "GD",
            Self::SkLauncher => "SK",
            Self::Official => "MC",
            Self::TLauncher => "TL",
            Self::Hmcl => "HM",
            Self::Manual => "+",
        }
    }
}

#[derive(Clone, Debug)]
pub struct ForeignInstance {
    pub name: String,
    pub icon_path: Option<PathBuf>,
    /// Folder that contains mods/, saves/, config/ and so on.
    pub source: PathBuf,
    pub mc: String,
    pub loader: Loader,
    pub loader_version: String,
    pub memory_mb: Option<u32>,
    pub java_path: Option<String>,
    pub jvm_args: Option<String>,
    pub game_args: Option<String>,
    pub mods: usize,
}

#[derive(Clone, Default, Debug)]
pub struct MigratedSettings {
    pub memory_mb: Option<u32>,
    pub java_path: Option<String>,
    pub accounts: Vec<String>,
    pub lang: Option<String>,
}

impl MigratedSettings {
    /// Language alone is not worth showing a launcher on the migration page.
    pub fn is_meaningful(&self) -> bool {
        self.memory_mb.is_some() || self.java_path.is_some() || !self.accounts.is_empty()
    }
}

#[derive(Clone, Debug)]
pub struct DetectedLauncher {
    pub kind: LauncherKind,
    pub title: &'static str,
    pub root: PathBuf,
    pub instances: Vec<ForeignInstance>,
    pub settings: MigratedSettings,
}

#[derive(Clone, Default, Debug)]
pub struct MigrationReport {
    pub instances: usize,
    pub settings: bool,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
pub enum MigrateEvent {
    Scanning,
    Start {
        instances: usize,
        files: u64,
    },
    Progress {
        instance_index: usize,
        instance_total: usize,
        instance_name: String,
        files_done: u64,
        files_total: u64,
        bytes_done: u64,
        bytes_total: u64,
    },
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

pub fn detect() -> Vec<DetectedLauncher> {
    let mut out = Vec::new();
    let appdata = env_path("APPDATA");
    let home = env_path("USERPROFILE").or_else(|| env_path("HOME"));
    let local = env_path("LOCALAPPDATA");

    if let Some(base) = appdata.as_deref() {
        if let Some(found) = scan_prism_like(
            LauncherKind::Prism,
            &base.join("PrismLauncher"),
            "prismlauncher.cfg",
        ) {
            push_or_merge(&mut out, found);
        }
        for name in ["MultiMC", "MultiMC5"] {
            if let Some(found) =
                scan_prism_like(LauncherKind::MultiMc, &base.join(name), "multimc.cfg")
            {
                push_or_merge(&mut out, found);
            }
        }
        if let Some(found) =
            scan_prism_like(LauncherKind::PolyMc, &base.join("PolyMC"), "polymc.cfg")
        {
            push_or_merge(&mut out, found);
        }
        for name in ["ModrinthApp", "com.modrinth.theseus"] {
            if let Some(found) = scan_modrinth(&base.join(name)) {
                push_or_merge(&mut out, found);
            }
        }
        for name in ["AstralRinthApp", "AstralRinth"] {
            if let Some(found) = scan_astralrinth(&base.join(name)) {
                push_or_merge(&mut out, found);
            }
        }
        if let Some(found) = scan_atlauncher(&base.join("ATLauncher")) {
            push_or_merge(&mut out, found);
        }
        for name in ["gdlauncher_next", "gdlauncher"] {
            if let Some(found) = scan_gdlauncher(&base.join(name)) {
                push_or_merge(&mut out, found);
            }
        }
        if let Some(found) = scan_sklauncher(&base.join(".sklauncher")) {
            push_or_merge(&mut out, found);
        }
        if let Some(found) = scan_official(&base.join(".minecraft")) {
            push_or_merge(&mut out, found);
        }
    }

    if let Some(base) = home.as_deref() {
        for instances in [
            base.join("curseforge").join("minecraft").join("Instances"),
            base.join("Documents")
                .join("curseforge")
                .join("minecraft")
                .join("Instances"),
        ] {
            if let Some(found) = scan_curseforge(&instances) {
                push_or_merge(&mut out, found);
            }
        }
    }

    if let Some(base) = local.as_deref() {
        for name in ["ModrinthApp", "gdlauncher_next"] {
            if let Some(found) = scan_modrinth(&base.join(name)) {
                push_or_merge(&mut out, found);
            }
        }
        for name in ["AstralRinthApp", "AstralRinth"] {
            if let Some(found) = scan_astralrinth(&base.join(name)) {
                push_or_merge(&mut out, found);
            }
        }
    }

    out
}

/// Scan a folder chosen manually: either a launcher data folder or one
/// instance folder with a known metadata file.
pub fn detect_folder(folder: &Path) -> Option<DetectedLauncher> {
    if !folder.is_dir() {
        return None;
    }

    if folder.join("mmc-pack.json").is_file() {
        return manual_instance(folder, parse_prism_instance(folder));
    }
    if folder.join("minecraftinstance.json").is_file() {
        return manual_instance(folder, parse_curseforge_instance(folder));
    }
    if folder.join("profile.json").is_file() {
        return manual_instance(folder, parse_modrinth_instance(folder));
    }
    if folder.join("instance.json").is_file() {
        if let Some(inst) = parse_atlauncher_instance(folder) {
            return manual_instance(folder, Some(inst));
        }
    }
    if folder.join("config.json").is_file() {
        if let Some(inst) = parse_gdlauncher_instance(folder) {
            return manual_instance(folder, Some(inst));
        }
    }
    if folder.join("launcher_profiles.json").is_file() {
        if let Some(found) = scan_official(folder) {
            return Some(found);
        }
    }

    if children_have(folder, "minecraftinstance.json") {
        if let Some(found) = scan_curseforge(folder) {
            return Some(found);
        }
    }
    if children_have(folder, "mmc-pack.json") {
        let instances = scan_children(folder, parse_prism_instance);
        if let Some(found) = launcher_from_instances(LauncherKind::Manual, folder, instances) {
            return Some(found);
        }
    }
    if children_have(folder, "profile.json") {
        let instances = scan_children(folder, parse_modrinth_instance);
        if let Some(found) = launcher_from_instances(LauncherKind::Manual, folder, instances) {
            return Some(found);
        }
    }
    if children_have(folder, "instance.json") {
        let instances = scan_children(folder, parse_atlauncher_instance);
        if let Some(found) = launcher_from_instances(LauncherKind::Manual, folder, instances) {
            return Some(found);
        }
    }
    if children_have(folder, "config.json") {
        let instances = scan_children(folder, parse_gdlauncher_instance);
        if let Some(found) = launcher_from_instances(LauncherKind::Manual, folder, instances) {
            return Some(found);
        }
    }

    if folder.join("instances").is_dir() {
        let candidates = [
            scan_prism_like(LauncherKind::Prism, folder, "prismlauncher.cfg"),
            scan_prism_like(LauncherKind::MultiMc, folder, "multimc.cfg"),
            scan_atlauncher(folder),
            scan_gdlauncher(folder),
        ];
        for found in candidates.into_iter().flatten() {
            if !found.instances.is_empty() {
                return Some(found);
            }
        }
        if let Some(found) = scan_curseforge(&folder.join("instances")) {
            return Some(found);
        }
    }
    if folder.join("profiles").is_dir() {
        if let Some(found) = scan_modrinth(folder) {
            return Some(found);
        }
    }
    if folder.join("minecraft").is_dir() || folder.join(".minecraft").is_dir() {
        return manual_instance(folder, parse_prism_instance(folder));
    }

    None
}

fn manual_instance(folder: &Path, instance: Option<ForeignInstance>) -> Option<DetectedLauncher> {
    let instance = instance?;
    Some(DetectedLauncher {
        kind: LauncherKind::Manual,
        title: LauncherKind::Manual.title(),
        root: folder.to_path_buf(),
        instances: vec![instance],
        settings: MigratedSettings::default(),
    })
}

fn children_have(folder: &Path, file: &str) -> bool {
    std::fs::read_dir(folder)
        .map(|entries| {
            entries.flatten().any(|entry| {
                entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false)
                    && entry.path().join(file).is_file()
            })
        })
        .unwrap_or(false)
}

fn scan_children(
    folder: &Path,
    parser: fn(&Path) -> Option<ForeignInstance>,
) -> Vec<ForeignInstance> {
    let mut instances = Vec::new();
    if let Ok(entries) = std::fs::read_dir(folder) {
        for entry in entries.flatten() {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                if let Some(instance) = parser(&entry.path()) {
                    instances.push(instance);
                }
            }
        }
    }
    instances
}

fn launcher_from_instances(
    kind: LauncherKind,
    root: &Path,
    mut instances: Vec<ForeignInstance>,
) -> Option<DetectedLauncher> {
    if instances.is_empty() {
        return None;
    }
    instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Some(DetectedLauncher {
        kind,
        title: kind.title(),
        root: root.to_path_buf(),
        instances,
        settings: MigratedSettings::default(),
    })
}

fn push_or_merge(out: &mut Vec<DetectedLauncher>, mut found: DetectedLauncher) {
    if found.instances.is_empty() && !found.settings.is_meaningful() {
        return;
    }
    if let Some(existing) = out.iter_mut().find(|item| item.kind == found.kind) {
        existing.instances.append(&mut found.instances);
        merge_settings(&mut existing.settings, found.settings);
        return;
    }
    out.push(found);
}

fn merge_settings(into: &mut MigratedSettings, from: MigratedSettings) {
    if into.memory_mb.is_none() {
        into.memory_mb = from.memory_mb;
    }
    if into.java_path.is_none() {
        into.java_path = from.java_path;
    }
    if into.lang.is_none() {
        into.lang = from.lang;
    }
    for account in from.accounts {
        if !into
            .accounts
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&account))
        {
            into.accounts.push(account);
        }
    }
}

fn env_path(key: &str) -> Option<PathBuf> {
    std::env::var_os(key)
        .map(PathBuf::from)
        .filter(|path| !path.as_os_str().is_empty())
}

// ---------------------------------------------------------------------------
// Prism / MultiMC / PolyMC
// ---------------------------------------------------------------------------

fn scan_prism_like(kind: LauncherKind, root: &Path, cfg_name: &str) -> Option<DetectedLauncher> {
    if !root.is_dir() {
        return None;
    }
    let mut instances = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join("instances")) {
        for entry in entries.flatten() {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                if let Some(instance) = parse_prism_instance(&entry.path()) {
                    instances.push(instance);
                }
            }
        }
    }
    instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let settings = prism_settings(root, cfg_name);
    if instances.is_empty() && !settings.is_meaningful() {
        return None;
    }
    Some(DetectedLauncher {
        kind,
        title: kind.title(),
        root: root.to_path_buf(),
        instances,
        settings,
    })
}

fn parse_prism_instance(folder: &Path) -> Option<ForeignInstance> {
    let pack = read_json(&folder.join("mmc-pack.json"))?;
    let mut mc = String::new();
    let mut loader = Loader::Vanilla;
    let mut loader_version = String::new();
    if let Some(components) = pack.get("components").and_then(Value::as_array) {
        for component in components {
            let uid = component
                .get("uid")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let version = component
                .get("version")
                .and_then(Value::as_str)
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
    }
    if mc.is_empty() {
        return None;
    }

    let cfg = read_flat_cfg(&folder.join("instance.cfg"));
    let folder_name = folder
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported instance".to_owned());
    let name = cfg
        .get("name")
        .filter(|value| !value.trim().is_empty())
        .cloned()
        .unwrap_or(folder_name);
    let memory_mb = if cfg_flag(&cfg, "overridememory") {
        cfg.get("maxmemalloc").and_then(|value| parse_mb(value))
    } else {
        None
    };
    let java_path = cfg.get("javapath").and_then(|value| valid_java(value));
    let jvm_args = if cfg_flag(&cfg, "overridejavaargs") {
        cfg.get("jvmargs")
            .filter(|value| !value.trim().is_empty())
            .cloned()
    } else {
        None
    };
    let source = instance_content(folder);
    Some(ForeignInstance {
        icon_path: None,
        mods: count_mods(&source),
        name,
        source,
        mc,
        loader,
        loader_version,
        memory_mb,
        java_path,
        jvm_args,
        game_args: None,
    })
}

fn prism_settings(root: &Path, cfg_name: &str) -> MigratedSettings {
    let mut settings = MigratedSettings::default();
    if let Some(ini) = read_sectioned_ini(&root.join(cfg_name)) {
        settings.memory_mb = ini
            .get(&("java".to_owned(), "maxmemalloc".to_owned()))
            .and_then(|value| parse_mb(value));
        settings.java_path = ini
            .get(&("java".to_owned(), "javapath".to_owned()))
            .and_then(|value| valid_java(value));
        settings.lang = ini
            .get(&("general".to_owned(), "language".to_owned()))
            .and_then(|value| map_lang(value));
    }
    settings.accounts = prism_accounts(root);
    settings
}

fn prism_accounts(root: &Path) -> Vec<String> {
    let Some(json) = read_json(&root.join("accounts.json")) else {
        return Vec::new();
    };
    let Some(accounts) = json.get("accounts").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for account in accounts {
        let name = account
            .pointer("/profile/name")
            .and_then(Value::as_str)
            .or_else(|| account.get("username").and_then(Value::as_str))
            .or_else(|| account.get("name").and_then(Value::as_str))
            .unwrap_or_default()
            .trim();
        if is_valid_username(name)
            && !names
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(name))
        {
            names.push(name.to_owned());
        }
    }
    names
}

// ---------------------------------------------------------------------------
// CurseForge
// ---------------------------------------------------------------------------

fn scan_curseforge(instances_dir: &Path) -> Option<DetectedLauncher> {
    if !instances_dir.is_dir() {
        return None;
    }
    let mut instances = Vec::new();
    if let Ok(entries) = std::fs::read_dir(instances_dir) {
        for entry in entries.flatten() {
            if !entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                continue;
            }
            if let Some(instance) = parse_curseforge_instance(&entry.path()) {
                instances.push(instance);
            }
        }
    }
    if instances.is_empty() {
        return None;
    }
    instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Some(DetectedLauncher {
        kind: LauncherKind::CurseForge,
        title: LauncherKind::CurseForge.title(),
        root: instances_dir.to_path_buf(),
        instances,
        settings: MigratedSettings::default(),
    })
}

fn parse_curseforge_instance(folder: &Path) -> Option<ForeignInstance> {
    let json = read_json(&folder.join("minecraftinstance.json"))?;
    let base = get_value(&json, "baseModLoader");
    let mc = get_str_any(&json, &["gameVersion", "minecraftVersion"])
        .or_else(|| base.and_then(|value| get_str_any(value, &["mcVersion", "minecraftVersion"])))
        .unwrap_or_default()
        .to_owned();
    if mc.is_empty() {
        return None;
    }
    let (loader, loader_version) = base
        .map(|value| curseforge_loader(value))
        .unwrap_or((Loader::Vanilla, String::new()));
    let folder_name = folder
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported instance".to_owned());
    let name = get_str_any(&json, &["name"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(&folder_name)
        .to_owned();
    let memory_mb =
        get_u64_any(&json, &["allocatedMemory", "memory"]).and_then(|value| clamp_memory(value));
    let java_path = get_str_any(&json, &["javaPath", "javaDir"]).and_then(valid_java);
    Some(ForeignInstance {
        icon_path: None,
        mods: count_mods(folder),
        name,
        source: folder.to_path_buf(),
        mc,
        loader,
        loader_version,
        memory_mb,
        java_path,
        jvm_args: None,
        game_args: None,
    })
}

fn curseforge_loader(base: &Value) -> (Loader, String) {
    let name = get_str_any(base, &["name", "Name"])
        .unwrap_or_default()
        .to_ascii_lowercase();
    let trailing = name
        .rsplit_once('-')
        .map(|(_, value)| value.to_owned())
        .filter(|value| !value.is_empty() && value.chars().any(|c| c.is_ascii_digit()));
    let pick = |keys: &[&str]| -> Option<String> {
        keys.iter()
            .find_map(|key| get_str_any(base, &[key]))
            .filter(|value| !value.trim().is_empty())
            .map(|value| value.to_owned())
    };
    if name.contains("neoforge") {
        (
            Loader::NeoForge,
            pick(&["neoForgeVersion", "neoforgeVersion", "forgeVersion"])
                .or(trailing)
                .unwrap_or_default(),
        )
    } else if name.contains("forge") {
        (
            Loader::Forge,
            pick(&["forgeVersion"]).or(trailing).unwrap_or_default(),
        )
    } else if name.contains("fabric") {
        (
            Loader::Fabric,
            pick(&["fabricLoaderVersion", "fabricVersion"])
                .or(trailing)
                .unwrap_or_default(),
        )
    } else if name.contains("quilt") {
        (
            Loader::Quilt,
            pick(&["quiltLoaderVersion", "quiltVersion"])
                .or(trailing)
                .unwrap_or_default(),
        )
    } else {
        (Loader::Vanilla, String::new())
    }
}

// ---------------------------------------------------------------------------
// Modrinth App
// ---------------------------------------------------------------------------

fn scan_modrinth(root: &Path) -> Option<DetectedLauncher> {
    scan_theseus(LauncherKind::Modrinth, root)
}

fn scan_astralrinth(root: &Path) -> Option<DetectedLauncher> {
    scan_theseus(LauncherKind::AstralRinth, root)
}

/// AstralRinth keeps the total playtime in `instances.submitted_time_played`.
/// Backfill Ferrum instances created before that field was imported, matching
/// them by name. Existing nonzero playtime is never overwritten.
pub fn repair_playtimes(data: &mut Data) {
    let appdata = env_path("APPDATA");
    let local = env_path("LOCALAPPDATA");
    let mut stats: HashMap<String, (u64, Option<u64>)> = HashMap::new();
    for base in [appdata, local].into_iter().flatten() {
        for name in ["AstralRinthApp", "AstralRinth"] {
            let database = base.join(name).join("app.db");
            if !database.is_file() {
                continue;
            }
            let Some(rows) = crate::sqlite_read::query_rows(
                &database,
                "SELECT name, submitted_time_played, recent_time_played, last_played FROM instances",
            ) else {
                continue;
            };
            for row in rows {
                let Some(name) = row_str(&row, &["name"]) else {
                    continue;
                };
                let submitted = row_str(&row, &["submitted_time_played"])
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(0);
                let recent = row_str(&row, &["recent_time_played"])
                    .and_then(|value| value.parse::<u64>().ok())
                    .unwrap_or(0);
                let playtime = submitted.max(recent);
                let last_played =
                    row_str(&row, &["last_played"]).and_then(|value| value.parse::<u64>().ok());
                stats
                    .entry(name.trim().to_lowercase())
                    .or_insert((playtime, last_played));
            }
        }
    }
    if stats.is_empty() {
        return;
    }
    for instance in &mut data.instances {
        let Some(&(playtime, last_played)) = stats.get(&instance.name.trim().to_lowercase()) else {
            continue;
        };
        if instance.playtime == 0 && playtime > 0 {
            instance.playtime = playtime;
        }
        if instance.last_played.is_none() {
            if let Some(last_played) = last_played {
                instance.last_played = Some(last_played);
            }
        }
    }
}

/// Modrinth App and its forks keep `profile.json` in older versions and a
/// SQLite `app.db` in newer ones. Read both and merge by profile folder.
fn scan_theseus(kind: LauncherKind, root: &Path) -> Option<DetectedLauncher> {
    if !root.is_dir() {
        return None;
    }
    let mut instances = Vec::new();
    let profiles = root.join("profiles");
    if profiles.is_dir() {
        if let Ok(entries) = std::fs::read_dir(&profiles) {
            for entry in entries.flatten() {
                if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                    if let Some(instance) = parse_modrinth_instance(&entry.path()) {
                        instances.push(instance);
                    }
                }
            }
        }
    } else if root.join("profile.json").is_file() {
        if let Some(instance) = parse_modrinth_instance(root) {
            instances.push(instance);
        }
    }

    let database = theseus_database(root);
    for instance in database.instances {
        if !instances
            .iter()
            .any(|existing| existing.source == instance.source)
        {
            instances.push(instance);
        }
    }

    let mut settings = modrinth_settings(root);
    if settings.memory_mb.is_none() {
        settings.memory_mb = database.memory_mb;
    }
    if settings.lang.is_none() {
        settings.lang = database.lang;
    }
    if instances.is_empty() && !settings.is_meaningful() {
        return None;
    }
    instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Some(DetectedLauncher {
        kind,
        title: kind.title(),
        root: root.to_path_buf(),
        instances,
        settings,
    })
}

#[derive(Default)]
struct TheseusDatabase {
    instances: Vec<ForeignInstance>,
    memory_mb: Option<u32>,
    lang: Option<String>,
}

fn theseus_database(root: &Path) -> TheseusDatabase {
    let mut result = TheseusDatabase::default();
    let database = root.join("app.db");
    if !database.is_file() {
        return result;
    }

    let settings_row = crate::sqlite_read::query_rows(&database, "SELECT * FROM settings LIMIT 1")
        .and_then(|rows| rows.into_iter().next());
    let mut config_dir = root.to_path_buf();
    if let Some(settings) = &settings_row {
        if let Some(custom) = row_str(settings, &["custom_dir"]) {
            let path = PathBuf::from(custom);
            if path.is_dir() {
                config_dir = path;
            }
        }
        result.memory_mb = row_str(settings, &["mc_memory_max", "memory_max", "max_memory"])
            .and_then(|value| value.parse::<u64>().ok())
            .and_then(clamp_memory);
    }

    let profiles_dir = config_dir.join("profiles");

    // Classic Modrinth App: everything lives in the `profiles` table.
    if let Some(rows) = crate::sqlite_read::query_rows(&database, "SELECT * FROM profiles") {
        for row in rows {
            let Some(path) = row_str(&row, &["path", "id"]) else {
                continue;
            };
            let name = row_str(&row, &["name", "profile_name", "title"])
                .map(str::to_owned)
                .unwrap_or_else(|| path_name(path));
            let Some(folder) = resolve_profile_folder(&profiles_dir, path, &name) else {
                continue;
            };
            let Some(mc) = row_str(
                &row,
                &[
                    "game_version",
                    "minecraft_version",
                    "mc_version",
                    "gameversion",
                ],
            ) else {
                continue;
            };
            let loader = loader_from_str(row_str(&row, &["mod_loader", "loader", "loader_type"]));
            let loader_version =
                row_str(&row, &["mod_loader_version", "loader_version"]).unwrap_or_default();
            let memory_mb = row_str(
                &row,
                &["override_mc_memory_max", "memory_max", "max_memory"],
            )
            .and_then(|value| value.parse::<u64>().ok())
            .and_then(clamp_memory);
            let java_path =
                row_str(&row, &["override_java_path", "java_path"]).and_then(valid_java);

            result.instances.push(ForeignInstance {
                icon_path: row_str(&row, &["icon_path"])
                    .map(PathBuf::from)
                    .filter(|path| path.is_file()),
                mods: count_mods(&folder),
                name,
                source: folder,
                mc: mc.to_owned(),
                loader,
                loader_version: loader_version.to_owned(),
                memory_mb,
                java_path,
                jvm_args: None,
                game_args: None,
            });
        }
    }

    // AstralRinth and newer Modrinth schemas split instance metadata into
    // `instances` + `instance_content_sets` (and keep launch overrides binary).
    if let Some(rows) = crate::sqlite_read::query_rows(&database, "SELECT * FROM instances") {
        let content_rows =
            crate::sqlite_read::query_rows(&database, "SELECT * FROM instance_content_sets")
                .unwrap_or_default();
        let mut content_by_instance: HashMap<String, Vec<HashMap<String, String>>> = HashMap::new();
        for row in content_rows {
            if let Some(id) = row_str(&row, &["instance_id"]) {
                content_by_instance
                    .entry(id.to_owned())
                    .or_default()
                    .push(row);
            }
        }

        let override_rows = crate::sqlite_read::query_rows(
            &database,
            "SELECT instance_id, hex(overrides) AS overrides_hex FROM instance_launch_overrides",
        )
        .unwrap_or_default();
        let mut memory_by_instance: HashMap<String, u32> = HashMap::new();
        for row in override_rows {
            if let (Some(id), Some(hex)) = (
                row_str(&row, &["instance_id"]),
                row_str(&row, &["overrides_hex"]),
            ) {
                if let Some(memory) = override_memory_from_hex(hex) {
                    memory_by_instance.insert(id.to_owned(), memory);
                }
            }
        }

        for row in rows {
            let Some(id) = row_str(&row, &["id"]) else {
                continue;
            };
            let Some(path) = row_str(&row, &["path", "id"]) else {
                continue;
            };
            let name = row_str(&row, &["name", "profile_name", "title"])
                .map(str::to_owned)
                .unwrap_or_else(|| path_name(path));
            let Some(folder) = resolve_profile_folder(&profiles_dir, path, &name) else {
                continue;
            };
            let applied = row_str(&row, &["applied_content_set_id"]);
            let Some(sets) = content_by_instance.get(id) else {
                continue;
            };
            let chosen = sets
                .iter()
                .find(|set| {
                    applied
                        .map(|wanted| row_str(set, &["id"]) == Some(wanted))
                        .unwrap_or(false)
                })
                .or_else(|| {
                    sets.iter().find(|set| {
                        row_str(
                            set,
                            &[
                                "game_version",
                                "minecraft_version",
                                "mc_version",
                                "gameversion",
                            ],
                        )
                        .is_some()
                    })
                });
            let Some(set) = chosen else {
                continue;
            };
            let Some(mc) = row_str(
                set,
                &[
                    "game_version",
                    "minecraft_version",
                    "mc_version",
                    "gameversion",
                ],
            ) else {
                continue;
            };
            let loader = loader_from_str(row_str(set, &["loader", "mod_loader", "loader_type"]));
            let loader_version =
                row_str(set, &["loader_version", "mod_loader_version"]).unwrap_or_default();
            result.instances.push(ForeignInstance {
                icon_path: row_str(&row, &["icon_path"])
                    .map(PathBuf::from)
                    .filter(|path| path.is_file()),
                mods: count_mods(&folder),
                name,
                source: folder,
                mc: mc.to_owned(),
                loader,
                loader_version: loader_version.to_owned(),
                memory_mb: memory_by_instance.get(id).copied(),
                java_path: None,
                jvm_args: None,
                game_args: None,
            });
        }
    }

    if let Some(settings) = &settings_row {
        result.lang = row_str(settings, &["locale", "language"]).and_then(map_lang);
    }
    result
}

fn path_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported instance".to_owned())
}

fn resolve_profile_folder(profiles_dir: &Path, path: &str, name: &str) -> Option<PathBuf> {
    let path = path.trim().trim_matches('"');
    if path.is_empty() {
        return None;
    }
    let stripped = path
        .strip_prefix("profiles/")
        .or_else(|| path.strip_prefix("profiles\\"))
        .unwrap_or(path);
    let mut candidates = Vec::new();
    let direct = Path::new(stripped);
    if direct.is_absolute() {
        candidates.push(direct.to_path_buf());
    }
    candidates.push(profiles_dir.join(stripped));
    candidates.push(profiles_dir.join(path));
    candidates.push(profiles_dir.join(name));
    if let Some(folder) = candidates.into_iter().find(|candidate| candidate.is_dir()) {
        return Some(folder);
    }

    let leaf = direct.file_name()?.to_string_lossy();
    let entries = std::fs::read_dir(profiles_dir).ok()?;
    for entry in entries.flatten() {
        let candidate = entry.file_name().to_string_lossy().to_string();
        if candidate.eq_ignore_ascii_case(&leaf) || candidate.eq_ignore_ascii_case(name) {
            return Some(entry.path());
        }
    }
    None
}

fn override_memory_from_hex(hex: &str) -> Option<u32> {
    let bytes = decode_hex(hex)?;
    let position = find_bytes(&bytes, b"maximum")?;
    let tail = &bytes[position + b"maximum".len()..];
    let start = tail.iter().position(|byte| byte.is_ascii_digit())?;
    let end = tail[start..]
        .iter()
        .position(|byte| !byte.is_ascii_digit())
        .map(|offset| start + offset)
        .unwrap_or(tail.len());
    std::str::from_utf8(&tail[start..end])
        .ok()?
        .parse::<u64>()
        .ok()
        .and_then(clamp_memory)
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    if value.len() % 2 != 0 {
        return None;
    }
    let mut bytes = Vec::with_capacity(value.len() / 2);
    let raw = value.as_bytes();
    for pair in raw.chunks(2) {
        let text = std::str::from_utf8(pair).ok()?;
        bytes.push(u8::from_str_radix(text, 16).ok()?);
    }
    Some(bytes)
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

/// Recover project/title/icon/author metadata for files that came from an
/// AstralRinth installation. Matching is done by file name, so this also works
/// for instances that were migrated before metadata import existed.
pub fn astral_entries_for_instance(instance_dir: &Path) -> Vec<crate::modrinth::ContentEntry> {
    let Some(base) = env_path("APPDATA") else {
        return Vec::new();
    };
    for name in ["AstralRinthApp", "AstralRinth"] {
        let database = base.join(name).join("app.db");
        if !database.is_file() {
            continue;
        }
        let entries = astral_entries_from_db(&database, instance_dir);
        if !entries.is_empty() {
            return entries;
        }
    }
    Vec::new()
}

#[derive(Clone)]
struct AstralContentInfo {
    project_id: String,
    version_id: String,
    project_type: String,
    enabled: bool,
}

fn astral_entries_from_db(
    database: &Path,
    instance_dir: &Path,
) -> Vec<crate::modrinth::ContentEntry> {
    let Some(files) = crate::sqlite_read::query_rows(
        database,
        "SELECT id, file_name, enabled, relative_path FROM instance_files",
    ) else {
        return Vec::new();
    };
    let Some(content) = crate::sqlite_read::query_rows(
        database,
        "SELECT file_id, project_id, version_id, project_type, enabled FROM instance_content_entries",
    ) else {
        return Vec::new();
    };

    let mut by_file_id: HashMap<String, AstralContentInfo> = HashMap::new();
    for row in content {
        let Some(file_id) = row_str(&row, &["file_id"]) else {
            continue;
        };
        let Some(project_id) = row_str(&row, &["project_id"]) else {
            continue;
        };
        by_file_id.insert(
            file_id.to_owned(),
            AstralContentInfo {
                project_id: project_id.to_owned(),
                version_id: row_str(&row, &["version_id"])
                    .unwrap_or_default()
                    .to_owned(),
                project_type: row_str(&row, &["project_type"]).unwrap_or("mod").to_owned(),
                enabled: row_str(&row, &["enabled"])
                    .map(|value| value != "0")
                    .unwrap_or(true),
            },
        );
    }

    let mut by_name: HashMap<String, AstralContentInfo> = HashMap::new();
    for row in files {
        let Some(file_id) = row_str(&row, &["id"]) else {
            continue;
        };
        let Some(file_name) = row_str(&row, &["file_name"]) else {
            continue;
        };
        if let Some(info) = by_file_id.get(file_id) {
            by_name
                .entry(file_name.to_owned())
                .or_insert_with(|| info.clone());
        }
    }
    if by_name.is_empty() {
        return Vec::new();
    }

    let mut cache: HashMap<String, Option<AstralCacheMeta>> = HashMap::new();
    let mut result = Vec::new();
    for (project_type, folder) in [
        ("mod", "mods"),
        ("resourcepack", "resourcepacks"),
        ("shader", "shaderpacks"),
        ("datapack", "datapacks"),
    ] {
        let Ok(read) = std::fs::read_dir(instance_dir.join(folder)) else {
            continue;
        };
        for file in read.flatten() {
            if !file.path().is_file() {
                continue;
            }
            let raw_name = file.file_name().to_string_lossy().to_string();
            let (file_name, enabled) = if let Some(name) = raw_name.strip_suffix(".disabled") {
                (name.to_owned(), false)
            } else {
                (raw_name, true)
            };
            let Some(info) = by_name.get(&file_name) else {
                continue;
            };
            let key = format!("{}\u{1f}{}", info.project_id, info.version_id);
            let meta = cache
                .entry(key)
                .or_insert_with(|| astral_cache_meta(database, &info.project_id, &info.version_id))
                .clone();
            let (title, author, icon_url, version_number, complete) = match meta {
                Some(meta) => {
                    let complete = !meta.title.is_empty()
                        && (!meta.author.is_empty() || !meta.version_number.is_empty());
                    (
                        meta.title,
                        meta.author,
                        meta.icon_url,
                        meta.version_number,
                        complete,
                    )
                }
                None => (String::new(), String::new(), None, String::new(), false),
            };
            let meta_version = if complete && icon_url.is_some() { 2 } else { 0 };
            result.push(crate::modrinth::ContentEntry {
                project_id: info.project_id.clone(),
                version_id: info.version_id.clone(),
                project_type: if info.project_type.is_empty() {
                    project_type.to_owned()
                } else {
                    info.project_type.clone()
                },
                title,
                author,
                icon_url,
                icon_local: None,
                version_number,
                file_name,
                enabled: enabled && info.enabled,
                meta_checked: complete,
                meta_version,
            });
        }
    }
    result
}

#[derive(Clone)]
struct AstralCacheMeta {
    title: String,
    author: String,
    icon_url: Option<String>,
    version_number: String,
}

fn astral_cache_meta(
    database: &Path,
    project_id: &str,
    version_id: &str,
) -> Option<AstralCacheMeta> {
    let project = cache_json(database, "project", project_id)
        .or_else(|| cache_json(database, "project_v3", project_id));
    let version = if version_id.is_empty() {
        None
    } else {
        cache_json(database, "version", version_id)
    };
    if project.is_none() && version.is_none() {
        return None;
    }
    let mut title = project
        .as_ref()
        .and_then(|value| get_str_any(value, &["title", "name"]))
        .unwrap_or_default()
        .to_owned();
    let mut icon_url = project
        .as_ref()
        .and_then(|value| get_str_any(value, &["icon_url"]))
        .map(str::to_owned);
    if icon_url.is_none() {
        icon_url = project
            .as_ref()
            .and_then(|value| get_str_any(value, &["raw_icon_url"]))
            .map(str::to_owned);
    }
    let version_number = version
        .as_ref()
        .and_then(|value| get_str_any(value, &["version_number"]))
        .unwrap_or_default()
        .to_owned();
    if title.is_empty() {
        title = version
            .as_ref()
            .and_then(|value| get_str_any(value, &["name"]))
            .unwrap_or_default()
            .to_owned();
    }
    let mut author = project
        .as_ref()
        .and_then(|value| get_str_any(value, &["team", "team_id"]))
        .and_then(|team| cache_team_name(database, team))
        .unwrap_or_default();
    if author.is_empty() {
        author = version
            .as_ref()
            .and_then(|value| get_str_any(value, &["author_id"]))
            .and_then(|id| cache_user_name(database, id))
            .unwrap_or_default();
    }
    Some(AstralCacheMeta {
        title,
        author,
        icon_url,
        version_number,
    })
}

fn cache_json(database: &Path, data_type: &str, id: &str) -> Option<Value> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let sql = format!(
        "SELECT data FROM cache WHERE data_type='{}' AND id='{}' LIMIT 1",
        data_type, id
    );
    let row = crate::sqlite_read::query_rows(database, &sql)?
        .into_iter()
        .next()?;
    let data = row.get("data")?;
    serde_json::from_str(data).ok()
}

fn cache_user_name(database: &Path, id: &str) -> Option<String> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let sql = format!(
        "SELECT alias, data FROM cache WHERE data_type='user' AND id='{}' LIMIT 1",
        id
    );
    let row = crate::sqlite_read::query_rows(database, &sql)?
        .into_iter()
        .next()?;
    if let Some(alias) = row_str(&row, &["alias"]) {
        return Some(alias.to_owned());
    }
    let json: Value = serde_json::from_str(row.get("data")?).ok()?;
    get_str_any(&json, &["username", "name"]).map(str::to_owned)
}

fn cache_team_name(database: &Path, id: &str) -> Option<String> {
    if !id.chars().all(|c| c.is_ascii_alphanumeric()) {
        return None;
    }
    let sql = format!(
        "SELECT data FROM cache WHERE data_type='team' AND id='{}' LIMIT 1",
        id
    );
    let row = crate::sqlite_read::query_rows(database, &sql)?
        .into_iter()
        .next()?;
    let json: Value = serde_json::from_str(row.get("data")?).ok()?;
    let members = json.as_array()?;
    members.iter().find_map(|member| {
        member
            .pointer("/user/username")
            .and_then(Value::as_str)
            .map(str::to_owned)
    })
}

fn row_str<'a>(row: &'a HashMap<String, String>, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|key| row.get(*key))
        .map(String::as_str)
        .filter(|value| !value.is_empty())
}

fn loader_from_str(value: Option<&str>) -> Loader {
    match value.unwrap_or("vanilla").to_ascii_lowercase().as_str() {
        "forge" => Loader::Forge,
        "neoforge" => Loader::NeoForge,
        "fabric" => Loader::Fabric,
        "quilt" => Loader::Quilt,
        _ => Loader::Vanilla,
    }
}

fn parse_modrinth_instance(folder: &Path) -> Option<ForeignInstance> {
    let json = read_json(&folder.join("profile.json"))?;
    let mc = get_str_any(&json, &["game_version", "gameVersion"])?.to_owned();
    let loader = match get_str_any(&json, &["loader"])
        .unwrap_or("vanilla")
        .to_ascii_lowercase()
        .as_str()
    {
        "forge" => Loader::Forge,
        "fabric" => Loader::Fabric,
        "quilt" => Loader::Quilt,
        "neoforge" => Loader::NeoForge,
        _ => Loader::Vanilla,
    };
    let loader_version = get_str_any(&json, &["loader_version", "loaderVersion"])
        .unwrap_or_default()
        .to_owned();
    let folder_name = folder
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported instance".to_owned());
    let name = get_str_any(&json, &["name"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(&folder_name)
        .to_owned();
    let memory_mb = json
        .get("memory")
        .and_then(|value| get_u64_any(value, &["maximum", "max"]).or_else(|| value.as_u64()))
        .or_else(|| get_u64_any(&json, &["memory_max", "maxMemory"]))
        .and_then(clamp_memory);
    let java_path = get_str_any(&json, &["java_path", "javaPath"]).and_then(valid_java);
    let game_args = json
        .get("extra_launch_args")
        .and_then(Value::as_array)
        .map(|args| {
            args.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|value| !value.trim().is_empty());
    Some(ForeignInstance {
        icon_path: None,
        mods: count_mods(folder),
        name,
        source: folder.to_path_buf(),
        mc,
        loader,
        loader_version,
        memory_mb,
        java_path,
        jvm_args: None,
        game_args,
    })
}

fn modrinth_settings(root: &Path) -> MigratedSettings {
    let mut settings = MigratedSettings::default();
    let Some(json) = read_json(&root.join("settings.json")) else {
        return settings;
    };
    settings.memory_mb = json
        .get("memory")
        .and_then(|value| get_u64_any(value, &["maximum", "max"]))
        .or_else(|| get_u64_any(&json, &["max_memory", "maxMemory"]))
        .and_then(clamp_memory);
    settings.java_path = get_str_any(&json, &["java_path", "javaPath"]).and_then(valid_java);
    settings.lang = get_str_any(&json, &["locale", "language"]).and_then(map_lang);
    settings
}

// ---------------------------------------------------------------------------
// ATLauncher
// ---------------------------------------------------------------------------

fn scan_atlauncher(root: &Path) -> Option<DetectedLauncher> {
    if !root.is_dir() {
        return None;
    }
    let mut instances = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join("instances")) {
        for entry in entries.flatten() {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                if let Some(instance) = parse_atlauncher_instance(&entry.path()) {
                    instances.push(instance);
                }
            }
        }
    }
    let settings = atlauncher_settings(root);
    if instances.is_empty() && !settings.is_meaningful() {
        return None;
    }
    instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Some(DetectedLauncher {
        kind: LauncherKind::AtLauncher,
        title: LauncherKind::AtLauncher.title(),
        root: root.to_path_buf(),
        instances,
        settings,
    })
}

fn parse_atlauncher_instance(folder: &Path) -> Option<ForeignInstance> {
    let json = read_json(&folder.join("instance.json"))?;
    let mc = get_str_any(&json, &["id", "minecraftVersion", "mcVersion"])?.to_owned();
    let launcher = get_value(&json, "launcher");
    let loader_info = launcher.and_then(|value| get_value(value, "loaderVersion"));
    let loader = match loader_info
        .and_then(|value| get_str_any(value, &["type"]))
        .unwrap_or("vanilla")
        .to_ascii_lowercase()
        .as_str()
    {
        "forge" => Loader::Forge,
        "neoforge" => Loader::NeoForge,
        "fabric" => Loader::Fabric,
        "quilt" => Loader::Quilt,
        _ => Loader::Vanilla,
    };
    let loader_version = loader_info
        .and_then(|value| get_str_any(value, &["version"]))
        .unwrap_or_default()
        .to_owned();
    let folder_name = folder
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported instance".to_owned());
    let name = launcher
        .and_then(|value| get_str_any(value, &["name", "pack"]))
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(&folder_name)
        .to_owned();
    Some(ForeignInstance {
        icon_path: None,
        mods: count_mods(folder),
        name,
        source: folder.to_path_buf(),
        mc,
        loader,
        loader_version,
        memory_mb: None,
        java_path: None,
        jvm_args: None,
        game_args: None,
    })
}

fn atlauncher_settings(root: &Path) -> MigratedSettings {
    let mut settings = MigratedSettings::default();
    for name in ["Configs.json", "configs.json"] {
        let Some(json) = read_json(&root.join("configs").join(name)) else {
            continue;
        };
        settings.memory_mb =
            get_u64_any(&json, &["maxMemory", "maximumMemory", "memory"]).and_then(clamp_memory);
        settings.java_path = get_str_any(&json, &["javaPath", "java_path"]).and_then(valid_java);
        settings.lang = get_str_any(&json, &["language", "locale"]).and_then(map_lang);
        break;
    }
    settings
}

// ---------------------------------------------------------------------------
// GDLauncher
// ---------------------------------------------------------------------------

fn scan_gdlauncher(root: &Path) -> Option<DetectedLauncher> {
    if !root.is_dir() {
        return None;
    }
    let mut instances = Vec::new();
    if let Ok(entries) = std::fs::read_dir(root.join("instances")) {
        for entry in entries.flatten() {
            if entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false) {
                if let Some(instance) = parse_gdlauncher_instance(&entry.path()) {
                    instances.push(instance);
                }
            }
        }
    }
    if instances.is_empty() {
        return None;
    }
    instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    let mut settings = MigratedSettings::default();
    if let Some(json) = read_json(&root.join("config.json")) {
        settings.memory_mb =
            get_u64_any(&json, &["maxMemory", "maximumMemory"]).and_then(clamp_memory);
        settings.java_path = get_str_any(&json, &["javaPath", "java_path"]).and_then(valid_java);
    }
    Some(DetectedLauncher {
        kind: LauncherKind::GdLauncher,
        title: LauncherKind::GdLauncher.title(),
        root: root.to_path_buf(),
        instances,
        settings,
    })
}

fn parse_gdlauncher_instance(folder: &Path) -> Option<ForeignInstance> {
    let json = read_json(&folder.join("config.json"))?;
    let loader = get_value(&json, "loader").or_else(|| get_value(&json, "instance"));
    let mc = loader
        .and_then(|value| get_str_any(value, &["mcVersion", "mc_version", "gameVersion"]))
        .or_else(|| get_str_any(&json, &["mcVersion", "gameVersion"]))?
        .to_owned();
    let loader_type = loader
        .and_then(|value| get_str_any(value, &["loaderType", "loader_type", "type"]))
        .unwrap_or("vanilla")
        .to_ascii_lowercase();
    let loader_kind = match loader_type.as_str() {
        "forge" => Loader::Forge,
        "neoforge" => Loader::NeoForge,
        "fabric" => Loader::Fabric,
        "quilt" => Loader::Quilt,
        _ => Loader::Vanilla,
    };
    let loader_version = loader
        .and_then(|value| get_str_any(value, &["loaderVersion", "loader_version", "version"]))
        .unwrap_or_default()
        .to_owned();
    let folder_name = folder
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported instance".to_owned());
    let name = loader
        .and_then(|value| get_str_any(value, &["sourceName", "source_name"]))
        .or_else(|| get_str_any(&json, &["name"]))
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(&folder_name)
        .to_owned();
    Some(ForeignInstance {
        icon_path: None,
        mods: count_mods(folder),
        name,
        source: folder.to_path_buf(),
        mc,
        loader: loader_kind,
        loader_version,
        memory_mb: None,
        java_path: None,
        jvm_args: None,
        game_args: None,
    })
}

// ---------------------------------------------------------------------------
// Official Minecraft launcher
// ---------------------------------------------------------------------------

fn scan_official(root: &Path) -> Option<DetectedLauncher> {
    if !root.is_dir() || !official_has_data(root) {
        return None;
    }
    let kind = dotminecraft_kind(root);
    let profiles = read_json(&root.join("launcher_profiles.json")).or_else(|| {
        if kind == LauncherKind::TLauncher {
            read_json(&root.join("TLauncherProfiles.json"))
        } else {
            None
        }
    });
    let profile = profiles.as_ref().and_then(selected_profile);
    let version_id = profile
        .and_then(|value| get_str_any(value, &["lastVersionId"]))
        .map(|value| value.to_owned())
        .or_else(|| latest_release_version(root))
        .unwrap_or_default();
    let (mc, loader, loader_version) = parse_version_id(&version_id)?;

    let profile_name = profile
        .and_then(|value| get_str_any(value, &["name"]))
        .unwrap_or_default()
        .trim()
        .to_owned();
    let default_label = profile_name.is_empty()
        || profile_name.eq_ignore_ascii_case("latest release")
        || profile_name.eq_ignore_ascii_case("latest snapshot");
    let name = if default_label {
        format!("Minecraft {mc}")
    } else {
        profile_name
    };

    let java_args = profile
        .and_then(|value| get_str_any(value, &["javaArgs"]))
        .map(|value| value.to_owned());
    let memory_mb = java_args.as_deref().and_then(memory_from_args);
    let jvm_args = java_args
        .as_deref()
        .map(strip_memory_args)
        .filter(|value| !value.trim().is_empty());
    let java_path = profile
        .and_then(|value| get_str_any(value, &["javaDir"]))
        .and_then(valid_java);

    let mut accounts = official_accounts(root);
    let mut extra_settings = match kind {
        LauncherKind::TLauncher => tlauncher_settings(root),
        LauncherKind::Hmcl => hmcl_settings(root),
        _ => MigratedSettings::default(),
    };
    for account in extra_settings.accounts.drain(..) {
        if !accounts
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&account))
        {
            accounts.push(account);
        }
    }
    let memory_mb = extra_settings.memory_mb.or(memory_mb);
    let java_path = extra_settings.java_path.or(java_path);
    let settings = MigratedSettings {
        memory_mb,
        java_path: java_path.clone(),
        accounts,
        lang: extra_settings.lang,
    };
    let instance = ForeignInstance {
        icon_path: None,
        mods: count_mods(root),
        name,
        source: root.to_path_buf(),
        mc,
        loader,
        loader_version,
        memory_mb,
        java_path,
        jvm_args,
        game_args: None,
    };
    Some(DetectedLauncher {
        kind,
        title: kind.title(),
        root: root.to_path_buf(),
        instances: vec![instance],
        settings,
    })
}

fn dotminecraft_kind(root: &Path) -> LauncherKind {
    if root.join("TLauncherProfiles.json").is_file()
        || root.join("TlauncherProfiles.json").is_file()
    {
        return LauncherKind::TLauncher;
    }
    if let Some(base) = root.parent() {
        if base.join(".sklauncher").is_dir()
            || base.join("sklauncher").is_dir()
            || root.join("sklauncher").is_dir()
        {
            return LauncherKind::SkLauncher;
        }
        if base.join(".hmcl").is_dir() {
            return LauncherKind::Hmcl;
        }
    }
    LauncherKind::Official
}

fn official_has_data(root: &Path) -> bool {
    if root.join("launcher_profiles.json").is_file()
        || root.join("TLauncherProfiles.json").is_file()
        || root.join("TlauncherProfiles.json").is_file()
        || root.join("options.txt").is_file()
    {
        return true;
    }
    ["mods", "saves", "resourcepacks", "shaderpacks", "config"]
        .iter()
        .any(|name| dir_has_entries(&root.join(name)))
}

fn tlauncher_settings(root: &Path) -> MigratedSettings {
    let mut settings = MigratedSettings {
        accounts: tlauncher_accounts(root),
        ..MigratedSettings::default()
    };
    let Some(base) = root.parent() else {
        return settings;
    };
    for folder in [".tlauncher", "TLauncher", "Tlauncher", "tlauncher"] {
        let path = base.join(folder).join("launcher-2.0.properties");
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let value = value.trim();
            if settings.memory_mb.is_none()
                && key.contains("memory")
                && (key.contains("ram") || key.contains("max"))
            {
                settings.memory_mb = parse_mb(value);
            }
            if settings.java_path.is_none() && key.contains("java") && key.contains("path") {
                settings.java_path = valid_java(value);
            }
        }
        break;
    }
    settings
}

fn tlauncher_accounts(root: &Path) -> Vec<String> {
    let Some(json) = read_json(&root.join("TLauncherProfiles.json"))
        .or_else(|| read_json(&root.join("TlauncherProfiles.json")))
    else {
        return Vec::new();
    };
    let Some(accounts) = json
        .get("authenticationDatabase")
        .and_then(Value::as_object)
    else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for account in accounts.values() {
        let name = account
            .get("displayName")
            .and_then(Value::as_str)
            .or_else(|| account.get("username").and_then(Value::as_str))
            .unwrap_or_default()
            .trim();
        if is_valid_username(name)
            && !names
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(name))
        {
            names.push(name.to_owned());
        }
    }
    names
}

fn hmcl_settings(root: &Path) -> MigratedSettings {
    let mut settings = MigratedSettings::default();
    let Some(base) = root.parent() else {
        return settings;
    };
    let hmcl = base.join(".hmcl");
    if let Some(json) = read_json(&hmcl.join("config.json")) {
        settings.memory_mb =
            get_u64_any(&json, &["maxMemory", "memory", "xmx"]).and_then(clamp_memory);
        settings.java_path =
            get_str_any(&json, &["javaPath", "java", "java_path"]).and_then(valid_java);
        settings.lang = get_str_any(&json, &["language", "locale"]).and_then(map_lang);
    }
    if let Some(json) = read_json(&hmcl.join("accounts.json")) {
        if let Some(accounts) = json.get("accounts").and_then(Value::as_array) {
            for account in accounts {
                let name = account
                    .get("username")
                    .and_then(Value::as_str)
                    .or_else(|| account.get("name").and_then(Value::as_str))
                    .unwrap_or_default()
                    .trim();
                if is_valid_username(name)
                    && !settings
                        .accounts
                        .iter()
                        .any(|existing| existing.eq_ignore_ascii_case(name))
                {
                    settings.accounts.push(name.to_owned());
                }
            }
        }
    }
    settings
}

fn scan_sklauncher(root: &Path) -> Option<DetectedLauncher> {
    if !root.is_dir() {
        return None;
    }
    let mut instances = scan_children(&root.join("instances"), parse_sklauncher_instance);
    if instances.is_empty() {
        return None;
    }
    instances.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Some(DetectedLauncher {
        kind: LauncherKind::SkLauncher,
        title: LauncherKind::SkLauncher.title(),
        root: root.to_path_buf(),
        instances,
        settings: MigratedSettings::default(),
    })
}

fn parse_sklauncher_instance(folder: &Path) -> Option<ForeignInstance> {
    let json = read_json(&folder.join("instance.json"))
        .or_else(|| read_json(&folder.join("config.json")))?;
    let mc = get_str_any(
        &json,
        &["minecraftVersion", "mcVersion", "gameVersion", "version"],
    )
    .filter(|value| looks_like_mc(value))?
    .to_owned();
    let loader_value = get_value(&json, "loader");
    let loader_name = loader_value
        .and_then(Value::as_str)
        .or_else(|| get_str_any(&json, &["loaderType", "modLoader"]))
        .or_else(|| {
            loader_value.and_then(|value| get_str_any(value, &["type", "loaderType", "name"]))
        })
        .unwrap_or("vanilla");
    let loader = loader_from_str(Some(loader_name));
    let loader_version = get_str_any(&json, &["loaderVersion", "modLoaderVersion"])
        .or_else(|| {
            loader_value.and_then(|value| get_str_any(value, &["version", "loaderVersion"]))
        })
        .unwrap_or_default()
        .to_owned();
    let folder_name = folder
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Imported instance".to_owned());
    let name = get_str_any(&json, &["name", "instanceName"])
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(&folder_name)
        .to_owned();
    let source = instance_content(folder);
    let memory_mb =
        get_u64_any(&json, &["maxMemory", "memory", "memoryMax"]).and_then(clamp_memory);
    let java_path = get_str_any(&json, &["javaPath", "java_path"]).and_then(valid_java);
    Some(ForeignInstance {
        icon_path: None,
        mods: count_mods(&source),
        name,
        source,
        mc,
        loader,
        loader_version,
        memory_mb,
        java_path,
        jvm_args: None,
        game_args: None,
    })
}

fn selected_profile(profiles: &Value) -> Option<&Value> {
    let object = profiles.get("profiles")?.as_object()?;
    if let Some(selected) = profiles.get("selectedProfile").and_then(Value::as_str) {
        if let Some(profile) = object.get(selected) {
            return Some(profile);
        }
    }
    object.values().max_by_key(|profile| {
        profile
            .get("lastUsed")
            .and_then(Value::as_str)
            .unwrap_or("")
    })
}

fn latest_release_version(root: &Path) -> Option<String> {
    let mut best: Option<(String, String)> = None;
    let entries = std::fs::read_dir(root.join("versions")).ok()?;
    for entry in entries.flatten() {
        let id = entry.file_name().to_string_lossy().to_string();
        let json = match read_json(&entry.path().join(format!("{id}.json"))) {
            Some(value) => value,
            None => continue,
        };
        if json.get("type").and_then(Value::as_str) != Some("release") {
            continue;
        }
        let released = json
            .get("releaseTime")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_owned();
        if best
            .as_ref()
            .map(|(_, time)| released > *time)
            .unwrap_or(true)
        {
            best = Some((id, released));
        }
    }
    best.map(|(id, _)| id)
}

fn parse_version_id(raw: &str) -> Option<(String, Loader, String)> {
    let id = raw.trim();
    if id.is_empty() || id.to_ascii_lowercase().starts_with("latest") {
        return None;
    }
    let tokens: Vec<&str> = id.split('-').filter(|token| !token.is_empty()).collect();
    if tokens.is_empty() {
        return None;
    }

    for (marker, loader) in [("fabric", Loader::Fabric), ("quilt", Loader::Quilt)] {
        if let Some(position) = tokens
            .iter()
            .position(|token| token.eq_ignore_ascii_case(marker))
        {
            let mc = tokens.last()?.to_string();
            if !looks_like_mc(&mc) {
                return None;
            }
            let mut start = position + 1;
            if tokens
                .get(start)
                .map(|token| token.eq_ignore_ascii_case("loader"))
                .unwrap_or(false)
            {
                start += 1;
            }
            if start >= tokens.len() - 1 {
                return Some((mc, loader, String::new()));
            }
            let version = tokens[start..tokens.len() - 1].join("-");
            return Some((mc, loader, version));
        }
    }

    if let Some(position) = tokens.iter().position(|token| {
        token.eq_ignore_ascii_case("neoforge") || token.eq_ignore_ascii_case("forge")
    }) {
        let loader = if tokens[position].eq_ignore_ascii_case("neoforge") {
            Loader::NeoForge
        } else {
            Loader::Forge
        };
        let before = tokens[..position].join("-");
        let after = tokens[position + 1..].join("-");
        if looks_like_mc(&before) {
            return Some((before, loader, after));
        }
        if looks_like_mc(&after) {
            let mut parts = after.splitn(2, '-');
            let mc = parts.next().unwrap_or_default().to_string();
            let version = parts.next().unwrap_or_default().to_string();
            return Some((mc, loader, version));
        }
        return None;
    }

    if looks_like_mc(id) {
        return Some((id.to_owned(), Loader::Vanilla, String::new()));
    }
    None
}

fn official_accounts(root: &Path) -> Vec<String> {
    let Some(json) = read_json(&root.join("launcher_accounts.json")) else {
        return Vec::new();
    };
    let Some(accounts) = json.get("accounts").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    for account in accounts.values() {
        let name = account
            .get("username")
            .and_then(Value::as_str)
            .or_else(|| {
                account
                    .pointer("/minecraftProfile/name")
                    .and_then(Value::as_str)
            })
            .unwrap_or_default()
            .trim();
        if is_valid_username(name)
            && !names
                .iter()
                .any(|existing: &String| existing.eq_ignore_ascii_case(name))
        {
            names.push(name.to_owned());
        }
    }
    names
}

// ---------------------------------------------------------------------------
// Migration
// ---------------------------------------------------------------------------

struct FileEntry {
    rel: PathBuf,
    size: u64,
}

pub fn apply(
    launcher: &DetectedLauncher,
    include_settings: bool,
    selected: &[bool],
    fresh: bool,
    paths: &Paths,
    data: &mut Data,
    mut emit: impl FnMut(MigrateEvent),
) -> Result<MigrationReport, String> {
    let chosen: Vec<&ForeignInstance> = launcher
        .instances
        .iter()
        .enumerate()
        .filter(|(index, _)| selected.get(*index).copied().unwrap_or(false))
        .map(|(_, instance)| instance)
        .collect();

    if fresh && !chosen.is_empty() {
        // Data::load() creates a default Forge instance for new users. When we
        // are importing real instances that placeholder would only be noise.
        data.instances.clear();
    }

    let mut report = MigrationReport::default();

    if include_settings {
        let settings = &launcher.settings;
        if let Some(memory) = settings.memory_mb {
            if (512..=262_144).contains(&memory) {
                data.memory_mb = memory;
                report.settings = true;
            }
        }
        if let Some(java) = settings.java_path.as_deref().and_then(valid_java) {
            data.java_path = Some(java);
            report.settings = true;
        }
        let mut imported_accounts = Vec::new();
        for account in &settings.accounts {
            if is_valid_username(account)
                && !data
                    .accounts
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(account))
            {
                data.accounts.push(account.clone());
                imported_accounts.push(account.clone());
                report.settings = true;
            }
        }
        if fresh {
            if let Some(account) = imported_accounts
                .first()
                .or_else(|| settings.accounts.first())
            {
                if data
                    .accounts
                    .iter()
                    .any(|existing| existing.eq_ignore_ascii_case(account))
                {
                    data.account = account.clone();
                }
            }
        }
    }

    if chosen.is_empty() {
        if data.instances.is_empty() {
            data.ensure_default_instance();
        }
        repair_playtimes(data);
        data.save(paths)?;
        return Ok(report);
    }

    emit(MigrateEvent::Scanning);
    let mut plans: Vec<(&ForeignInstance, Vec<FileEntry>)> = Vec::new();
    let mut total_files = 0u64;
    let mut total_bytes = 0u64;
    for instance in &chosen {
        let mut files = Vec::new();
        collect_files(
            &instance.source,
            Path::new(""),
            &mut files,
            &mut report.warnings,
        );
        total_files += files.len() as u64;
        total_bytes += files.iter().map(|file| file.size).sum::<u64>();
        plans.push((instance, files));
    }
    emit(MigrateEvent::Start {
        instances: plans.len(),
        files: total_files,
    });

    let mut files_done = 0u64;
    let mut bytes_done = 0u64;
    let mut created_targets = Vec::new();

    for (index, (foreign, files)) in plans.iter().enumerate() {
        let mut instance = Instance::new(
            foreign.name.clone(),
            foreign.mc.clone(),
            foreign.loader,
            foreign.loader_version.clone(),
        );
        instance.id = unique_instance_id(paths, data);
        instance.dir = crate::model::unique_folder_name(
            paths,
            data,
            &instance.id,
            None,
            &instance.name,
            None,
            None,
        );
        instance.memory_mb = foreign.memory_mb;
        instance.java_path = foreign.java_path.clone();
        instance.jvm_args = foreign.jvm_args.clone();
        instance.game_args = foreign.game_args.clone();

        let target = paths.instance_dir(&instance);
        let partial = paths
            .instances
            .join(format!("{}.partial", instance.folder_name()));
        let _ = std::fs::remove_dir_all(&partial);
        if let Err(error) = std::fs::create_dir_all(&partial) {
            report
                .warnings
                .push(format!("{}: cannot create folder: {error}", foreign.name));
            continue;
        }

        for file in files {
            let source = foreign.source.join(&file.rel);
            let destination = partial.join(&file.rel);
            if let Some(parent) = destination.parent() {
                if let Err(error) = std::fs::create_dir_all(parent) {
                    report.warnings.push(format!(
                        "{}: {}: {error}",
                        foreign.name,
                        file.rel.display()
                    ));
                    continue;
                }
            }
            match std::fs::copy(&source, &destination) {
                Ok(_) => {
                    files_done += 1;
                    bytes_done += file.size;
                    emit(MigrateEvent::Progress {
                        instance_index: index + 1,
                        instance_total: plans.len(),
                        instance_name: foreign.name.clone(),
                        files_done,
                        files_total: total_files,
                        bytes_done,
                        bytes_total: total_bytes,
                    });
                }
                Err(error) => {
                    report.warnings.push(format!(
                        "{}: {}: {error}",
                        foreign.name,
                        file.rel.display()
                    ));
                }
            }
        }

        if target.exists() {
            let _ = std::fs::remove_dir_all(&target);
        }
        match std::fs::rename(&partial, &target) {
            Ok(()) => {
                let source_icon = foreign
                    .icon_path
                    .clone()
                    .or_else(|| find_instance_icon(&foreign.source));
                if let Some(source_icon) = source_icon {
                    let destination_icon =
                        if let Ok(relative) = source_icon.strip_prefix(&foreign.source) {
                            target.join(relative)
                        } else {
                            let extension = source_icon
                                .extension()
                                .and_then(|value| value.to_str())
                                .unwrap_or("png");
                            let destination = target.join(format!("icon.{extension}"));
                            let _ = std::fs::copy(&source_icon, &destination);
                            destination
                        };
                    if destination_icon.is_file() {
                        instance.icon_path = Some(destination_icon.display().to_string());
                    }
                }
                let content = astral_entries_for_instance(&target);
                if !content.is_empty() {
                    let _ = crate::modrinth::write_entries(paths, &instance, &content);
                }
                created_targets.push(target);
                data.instances.push(instance);
                report.instances += 1;
            }
            Err(error) => {
                report
                    .warnings
                    .push(format!("{}: cannot finish folder: {error}", foreign.name));
                let _ = std::fs::remove_dir_all(&partial);
            }
        }
    }

    if data.instances.is_empty() {
        data.ensure_default_instance();
    }
    repair_playtimes(data);
    if let Err(error) = data.save(paths) {
        for target in created_targets {
            let _ = std::fs::remove_dir_all(target);
        }
        return Err(error);
    }
    Ok(report)
}

fn find_instance_icon(folder: &Path) -> Option<PathBuf> {
    for name in [
        "icon.png",
        "icon.jpg",
        "icon.jpeg",
        "icon.webp",
        "profile.png",
    ] {
        let path = folder.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    None
}

fn unique_instance_id(paths: &Paths, data: &Data) -> String {
    loop {
        let id = crate::model::new_id();
        if !data.instances.iter().any(|instance| instance.id == id)
            && !paths.instances.join(&id).exists()
        {
            return id;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn collect_files(
    root: &Path,
    relative: &Path,
    out: &mut Vec<FileEntry>,
    warnings: &mut Vec<String>,
) {
    let directory = root.join(relative);
    let entries = match std::fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) => {
            if relative.as_os_str().is_empty() {
                warnings.push(format!("{}: {error}", directory.display()));
            }
            return;
        }
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let file_type = match entry.file_type() {
            Ok(file_type) => file_type,
            Err(_) => continue,
        };
        if file_type.is_dir() {
            if skip_dir(&name) {
                continue;
            }
            collect_files(root, &relative.join(&name), out, warnings);
        } else if file_type.is_file() {
            if skip_file(&name, relative.as_os_str().is_empty()) {
                continue;
            }
            let size = entry.metadata().map(|metadata| metadata.len()).unwrap_or(0);
            out.push(FileEntry {
                rel: relative.join(&name),
                size,
            });
        }
    }
}

fn skip_dir(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "logs"
            | "crash-reports"
            | "debug"
            | "natives"
            | "libraries"
            | "versions"
            | "assets"
            | "runtime"
            | "jre"
            | "java"
            | "cache"
            | ".cache"
            | "temp"
            | "tmp"
            | "downloads"
            | ".git"
            | "staging"
            | "sklauncher"
            | ".mixin.out"
            | ".fabric"
            | ".forge"
    )
}

fn skip_file(name: &str, at_root: bool) -> bool {
    let lower = name.to_ascii_lowercase();
    if matches!(
        lower.as_str(),
        "minecraftinstance.json"
            | "instance.json"
            | "profile.json"
            | "manifest.json"
            | "mmc-pack.json"
            | "instance.cfg"
            | "launcher_profiles.json"
            | "launcher_accounts.json"
            | "usercache.json"
            | "usernamecache.json"
            | "thumbs.db"
            | ".ds_store"
            | ".curseclient"
    ) {
        return true;
    }
    if at_root && lower == "config.json" {
        return true;
    }
    lower.starts_with("launcher_log") && lower.ends_with(".txt")
}

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

fn read_json(path: &Path) -> Option<Value> {
    let text = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn get_value<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value
        .as_object()?
        .iter()
        .find(|(candidate, _)| candidate.eq_ignore_ascii_case(key))
        .map(|(_, value)| value)
}

fn get_str_any<'a>(value: &'a Value, keys: &[&str]) -> Option<&'a str> {
    keys.iter()
        .find_map(|key| get_value(value, key).and_then(Value::as_str))
        .filter(|value| !value.is_empty())
}

fn get_u64_any(value: &Value, keys: &[&str]) -> Option<u64> {
    keys.iter().find_map(|key| {
        get_value(value, key).and_then(|value| {
            value.as_u64().or_else(|| {
                value
                    .as_str()
                    .and_then(|text| text.trim().parse::<u64>().ok())
            })
        })
    })
}

fn parse_mb(value: &str) -> Option<u32> {
    let value = value.trim().trim_matches('"');
    if value.is_empty() {
        return None;
    }
    let mut multiplier = 1u64;
    let mut number = value.to_owned();
    let lower = value.to_ascii_lowercase();
    if lower.ends_with('g') || lower.ends_with("gb") {
        multiplier = 1024;
        number = lower
            .trim_end_matches("gb")
            .trim_end_matches('g')
            .to_owned();
    } else if lower.ends_with('m') || lower.ends_with("mb") {
        number = lower
            .trim_end_matches("mb")
            .trim_end_matches('m')
            .to_owned();
    }
    let parsed = number.trim().parse::<u64>().ok()?;
    let mut mb = parsed.saturating_mul(multiplier);
    if multiplier == 1 && parsed < 512 {
        // Some configs store gigabytes as a small bare number.
        mb = parsed.saturating_mul(1024);
    }
    clamp_memory(mb)
}

fn clamp_memory(mb: u64) -> Option<u32> {
    if (512..=262_144).contains(&mb) {
        Some(mb as u32)
    } else {
        None
    }
}

fn valid_java(value: &str) -> Option<String> {
    let value = value.trim().trim_matches('"');
    if value.is_empty() {
        return None;
    }
    let path = Path::new(value);
    if path.is_file() {
        Some(value.to_owned())
    } else {
        None
    }
}

fn map_lang(value: &str) -> Option<String> {
    let lower = value.trim().to_ascii_lowercase();
    if lower.starts_with("ru") {
        Some("ru".to_owned())
    } else if lower.starts_with("en") {
        Some("en".to_owned())
    } else {
        None
    }
}

fn count_mods(folder: &Path) -> usize {
    std::fs::read_dir(folder.join("mods"))
        .map(|entries| {
            entries
                .flatten()
                .filter(|entry| entry.path().is_file())
                .count()
        })
        .unwrap_or(0)
}

fn instance_content(folder: &Path) -> PathBuf {
    for name in ["minecraft", ".minecraft"] {
        let candidate = folder.join(name);
        if candidate.is_dir() {
            return candidate;
        }
    }
    folder.to_path_buf()
}

fn read_flat_cfg(path: &Path) -> HashMap<String, String> {
    let mut map = HashMap::new();
    let Ok(text) = std::fs::read_to_string(path) else {
        return map;
    };
    let text = text.trim_start_matches('\u{feff}');
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('[') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            map.insert(key.trim().to_ascii_lowercase(), value.trim().to_owned());
        }
    }
    map
}

fn cfg_flag(map: &HashMap<String, String>, key: &str) -> bool {
    map.get(key)
        .map(|value| {
            let value = value.trim().to_ascii_lowercase();
            value == "true" || value == "1" || value == "yes"
        })
        .unwrap_or(false)
}

fn read_sectioned_ini(path: &Path) -> Option<HashMap<(String, String), String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let text = text.trim_start_matches('\u{feff}');
    let mut section = String::new();
    let mut map = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with(';') {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_ascii_lowercase();
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            map.insert(
                (section.clone(), key.trim().to_ascii_lowercase()),
                value.trim().trim_matches('"').to_owned(),
            );
        }
    }
    Some(map)
}

fn memory_from_args(args: &str) -> Option<u32> {
    for token in args.split_whitespace() {
        let lower = token.to_ascii_lowercase();
        if let Some(value) = lower.strip_prefix("-xmx") {
            if let Some(mb) = parse_mb(value) {
                return Some(mb);
            }
        }
    }
    None
}

fn strip_memory_args(args: &str) -> String {
    args.split_whitespace()
        .filter(|token| {
            let lower = token.to_ascii_lowercase();
            !lower.starts_with("-xmx") && !lower.starts_with("-xms")
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn looks_like_mc(value: &str) -> bool {
    let value = value.trim();
    if value.is_empty() || value.contains(' ') || value.to_ascii_lowercase().starts_with("latest") {
        return false;
    }
    let Some(first) = value.chars().next() else {
        return false;
    };
    first.is_ascii_digit()
        || ((first == 'a' || first == 'b') && value.contains('.'))
        || (value.len() > 4 && value.chars().nth(2).map(|c| c == 'w').unwrap_or(false))
}

fn dir_has_entries(path: &Path) -> bool {
    std::fs::read_dir(path)
        .map(|mut entries| entries.next().is_some())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Temp(PathBuf);

    impl Temp {
        fn new(name: &str) -> Self {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|value| value.as_nanos())
                .unwrap_or(0);
            let path = std::env::temp_dir().join(format!("ferrum-migrate-{name}-{nanos}"));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn reads_prism_instance() {
        let temp = Temp::new("prism");
        let folder = temp.path().join("Test Pack");
        std::fs::create_dir_all(folder.join("minecraft").join("mods")).unwrap();
        std::fs::write(
            folder.join("mmc-pack.json"),
            r#"{"components":[
                {"uid":"net.minecraft","version":"1.20.1"},
                {"uid":"net.minecraftforge","version":"47.2.0"}
            ]}"#,
        )
        .unwrap();
        std::fs::write(
            folder.join("instance.cfg"),
            "name=Test Pack\nOverrideMemory=true\nMaxMemAlloc=6144\nOverrideJavaArgs=true\nJvmArgs=-XX:+UseG1GC\n",
        )
        .unwrap();
        std::fs::write(folder.join("minecraft").join("mods").join("a.jar"), "x").unwrap();

        let instance = parse_prism_instance(&folder).expect("prism instance");
        assert_eq!(instance.name, "Test Pack");
        assert_eq!(instance.mc, "1.20.1");
        assert_eq!(instance.loader, Loader::Forge);
        assert_eq!(instance.loader_version, "47.2.0");
        assert_eq!(instance.memory_mb, Some(6144));
        assert_eq!(instance.jvm_args.as_deref(), Some("-XX:+UseG1GC"));
        assert_eq!(instance.mods, 1);
        assert_eq!(instance.source, folder.join("minecraft"));
    }

    #[test]
    fn reads_curseforge_instance() {
        let temp = Temp::new("curseforge");
        let folder = temp.path().join("Pack");
        std::fs::create_dir_all(folder.join("mods")).unwrap();
        std::fs::write(
            folder.join("minecraftinstance.json"),
            r#"{
                "name":"CF Pack",
                "gameVersion":"1.20.1",
                "allocatedMemory":4096,
                "baseModLoader":{"name":"fabric-0.15.11","mcVersion":"1.20.1"}
            }"#,
        )
        .unwrap();

        let instance = parse_curseforge_instance(&folder).expect("curseforge instance");
        assert_eq!(instance.name, "CF Pack");
        assert_eq!(instance.loader, Loader::Fabric);
        assert_eq!(instance.loader_version, "0.15.11");
        assert_eq!(instance.memory_mb, Some(4096));
    }

    #[test]
    fn reads_atlauncher_instance() {
        let temp = Temp::new("atlauncher");
        let folder = temp.path().join("Pack");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("instance.json"),
            r#"{
                "id":"1.20.1",
                "launcher":{
                    "name":"AT Pack",
                    "pack":"at-pack",
                    "version":"1.0",
                    "loaderVersion":{"type":"Forge","version":"47.2.0"}
                }
            }"#,
        )
        .unwrap();

        let instance = parse_atlauncher_instance(&folder).expect("atlauncher instance");
        assert_eq!(instance.name, "AT Pack");
        assert_eq!(instance.loader, Loader::Forge);
        assert_eq!(instance.loader_version, "47.2.0");
    }

    #[test]
    fn reads_gdlauncher_instance() {
        let temp = Temp::new("gdlauncher");
        let folder = temp.path().join("Pack");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("config.json"),
            r#"{
                "loader":{
                    "loaderType":"fabric",
                    "loaderVersion":"0.15.11",
                    "mcVersion":"1.20.1",
                    "sourceName":"GD Pack"
                }
            }"#,
        )
        .unwrap();

        let instance = parse_gdlauncher_instance(&folder).expect("gdlauncher instance");
        assert_eq!(instance.name, "GD Pack");
        assert_eq!(instance.loader, Loader::Fabric);
        assert_eq!(instance.loader_version, "0.15.11");
    }

    #[test]
    fn reads_modrinth_profile() {
        let temp = Temp::new("modrinth");
        let folder = temp.path().join("Pack");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("profile.json"),
            r#"{
                "name":"MR Pack",
                "game_version":"1.20.1",
                "loader":"neoforge",
                "loader_version":"21.1.1",
                "memory":{"maximum":6144}
            }"#,
        )
        .unwrap();

        let instance = parse_modrinth_instance(&folder).expect("modrinth instance");
        assert_eq!(instance.name, "MR Pack");
        assert_eq!(instance.loader, Loader::NeoForge);
        assert_eq!(instance.loader_version, "21.1.1");
        assert_eq!(instance.memory_mb, Some(6144));
    }

    #[test]
    fn parses_official_version_ids() {
        assert_eq!(
            parse_version_id("1.20.1-forge-47.2.0"),
            Some(("1.20.1".to_owned(), Loader::Forge, "47.2.0".to_owned()))
        );
        assert_eq!(
            parse_version_id("fabric-loader-0.15.11-1.20.1"),
            Some(("1.20.1".to_owned(), Loader::Fabric, "0.15.11".to_owned()))
        );
        assert_eq!(
            parse_version_id("1.20.1-neoforge-21.1.1"),
            Some(("1.20.1".to_owned(), Loader::NeoForge, "21.1.1".to_owned()))
        );
        assert_eq!(
            parse_version_id("1.20.1"),
            Some(("1.20.1".to_owned(), Loader::Vanilla, String::new()))
        );
        assert_eq!(parse_version_id("latest-release"), None);
    }

    #[test]
    fn reads_sklauncher_instance() {
        let temp = Temp::new("sklauncher");
        let folder = temp.path().join("Pack");
        std::fs::create_dir_all(folder.join("mods")).unwrap();
        std::fs::write(
            folder.join("instance.json"),
            r#"{
                "name":"SK Pack",
                "minecraftVersion":"1.20.1",
                "loader":"fabric",
                "loaderVersion":"0.15.11",
                "maxMemory":4096
            }"#,
        )
        .unwrap();

        let instance = parse_sklauncher_instance(&folder).expect("sklauncher instance");
        assert_eq!(instance.name, "SK Pack");
        assert_eq!(instance.loader, Loader::Fabric);
        assert_eq!(instance.loader_version, "0.15.11");
        assert_eq!(instance.memory_mb, Some(4096));
    }

    #[test]
    fn detects_tlauncher_and_hmcl_markers() {
        let temp = Temp::new("pirate");
        let dotminecraft = temp.path().join(".minecraft");
        std::fs::create_dir_all(&dotminecraft).unwrap();
        std::fs::write(dotminecraft.join("TLauncherProfiles.json"), "{}").unwrap();
        assert_eq!(dotminecraft_kind(&dotminecraft), LauncherKind::TLauncher);

        std::fs::remove_file(dotminecraft.join("TLauncherProfiles.json")).unwrap();
        std::fs::create_dir_all(temp.path().join(".hmcl")).unwrap();
        assert_eq!(dotminecraft_kind(&dotminecraft), LauncherKind::Hmcl);
    }

    #[test]
    fn reads_tlauncher_settings() {
        let temp = Temp::new("tlauncher-settings");
        let dotminecraft = temp.path().join(".minecraft");
        std::fs::create_dir_all(&dotminecraft).unwrap();
        std::fs::create_dir_all(temp.path().join(".tlauncher")).unwrap();
        std::fs::write(
            dotminecraft.join("TLauncherProfiles.json"),
            r#"{"authenticationDatabase":{"id":{"displayName":"Steve"}}}"#,
        )
        .unwrap();
        std::fs::write(
            temp.path()
                .join(".tlauncher")
                .join("launcher-2.0.properties"),
            "minecraft.memory.ram3=6144\n",
        )
        .unwrap();

        let settings = tlauncher_settings(&dotminecraft);
        assert_eq!(settings.memory_mb, Some(6144));
        assert_eq!(settings.accounts, vec!["Steve".to_owned()]);
    }

    #[test]
    fn reads_astralrinth_memory_override() {
        let hex = "cc3f676d656d6f7279cc0e776d6178696d756d533136333834";
        assert_eq!(override_memory_from_hex(hex), Some(16384));
        assert_eq!(override_memory_from_hex("00ff"), None);
    }

    #[test]
    fn resolves_profile_folder_case_insensitively() {
        let temp = Temp::new("profile-path");
        let profiles = temp.path().join("profiles");
        std::fs::create_dir_all(profiles.join("My Pack")).unwrap();
        let folder = resolve_profile_folder(&profiles, "my pack", "My Pack").expect("folder");
        assert_eq!(
            folder.canonicalize().unwrap(),
            profiles.join("My Pack").canonicalize().unwrap()
        );
    }

    #[test]
    fn reads_config_with_bom() {
        let temp = Temp::new("bom");
        let path = temp.path().join("prismlauncher.cfg");
        std::fs::write(
            &path,
            "\u{feff}[Java]\nMaxMemAlloc=8192\n[General]\nLanguage=ru\n",
        )
        .unwrap();
        let ini = read_sectioned_ini(&path).expect("ini");
        assert_eq!(
            ini.get(&("java".to_owned(), "maxmemalloc".to_owned()))
                .map(String::as_str),
            Some("8192")
        );
        assert_eq!(
            ini.get(&("general".to_owned(), "language".to_owned()))
                .map(String::as_str),
            Some("ru")
        );
    }
}
