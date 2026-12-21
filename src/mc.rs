
use crate::model::{offline_uuid, Instance, Loader, Paths};
use crate::net::Http;
use serde::Deserialize;
use sha1::{Digest, Sha1};
use std::collections::{HashMap, HashSet};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const FORGE_PROMOS_URL: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net";
const FABRIC_META: &str = "https://meta.fabricmc.net";
const MAX_PARALLEL: usize = 8;

#[derive(Clone, Debug)]
pub enum InstallMsg {
    Phase(String),
    Progress { current: u64, total: u64 },
}

// ---------------------------------------------------------------------------
// JSON model
// ---------------------------------------------------------------------------

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct VersionJson {
    pub id: String,
    #[serde(rename = "type", default)]
    pub version_type: Option<String>,
    #[serde(default)]
    pub main_class: Option<String>,
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndex>,
    #[serde(default)]
    pub downloads: Option<VersionDownloads>,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    pub arguments: Option<Arguments>,
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    #[serde(default)]
    pub java_version: Option<JavaVersion>,
    #[serde(default)]
    pub logging: Option<Logging>,
    #[serde(default)]
    pub inherits_from: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<Artifact>,
    #[serde(default)]
    pub server: Option<Artifact>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndex {
    pub id: String,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Artifact {
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub sha1: Option<String>,
    #[serde(default)]
    pub size: Option<u64>,
    #[serde(default)]
    pub include_in_classpath: Option<bool>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, Artifact>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Rule {
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub os: Option<OsRule>,
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct OsRule {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub arch: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum Argument {
    Plain(String),
    Conditional {
        #[serde(default)]
        rules: Vec<Rule>,
        value: ArgValue,
    },
}

#[derive(Deserialize, Clone, Debug)]
#[serde(untagged)]
pub enum ArgValue {
    One(String),
    Many(Vec<String>),
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersion {
    #[serde(default)]
    pub major_version: u32,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Logging {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct LoggingClient {
    #[serde(default)]
    pub argument: String,
    #[serde(default)]
    pub file: LoggingFile,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct LoggingFile {
    #[serde(default)]
    pub id: String,
    #[serde(flatten)]
    pub artifact: Artifact,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Manifest {
    pub versions: Vec<ManifestEntry>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ManifestEntry {
    pub id: String,
    pub url: String,
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(rename = "releaseTime", default)]
    pub release_time: String,
}

#[derive(Deserialize, Clone, Debug)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
}

#[derive(Deserialize, Clone, Debug)]
struct AdoptiumBinary {
    package: AdoptiumPackage,
}

#[derive(Deserialize, Clone, Debug)]
struct AdoptiumPackage {
    link: String,
    name: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize, Clone, Debug)]
pub struct AssetIndexFile {
    #[serde(default)]
    pub objects: HashMap<String, AssetObject>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct AssetObject {
    pub hash: String,
    pub size: u64,
}

// ---------------------------------------------------------------------------
// Version merging
// ---------------------------------------------------------------------------

#[derive(Clone, Debug, Default)]
pub struct MergedVersion {
    pub id: String,
    pub root_mc: String,
    pub main_class: String,
    pub version_type: String,
    pub assets_id: String,
    pub asset_index: Option<AssetIndex>,
    pub client: Option<Artifact>,
    pub libraries: Vec<Library>,
    pub jvm: Vec<Argument>,
    pub game: Vec<Argument>,
    pub minecraft_arguments: Option<String>,
    pub java_major: u32,
    pub logging: Option<Logging>,
}

pub fn read_version_json(paths: &Paths, id: &str) -> Result<VersionJson, String> {
    let path = paths.version_json(id);
    let text = std::fs::read_to_string(&path)
        .map_err(|e| format!("version {id}: {}: {e}", path.display()))?;
    serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("version {id}: invalid JSON: {e}"))
}

pub fn merge_version(paths: &Paths, id: &str) -> Result<MergedVersion, String> {
    let mut chain: Vec<VersionJson> = Vec::new();
    let mut current = id.to_owned();
    loop {
        let version = read_version_json(paths, &current)?;
        let parent = version.inherits_from.clone().filter(|p| !p.is_empty());
        chain.push(version);
        match parent {
            Some(parent) => current = parent,
            None => break,
        }
        if chain.len() > 8 {
            return Err(format!("version inheritance loop at {id}"));
        }
    }

    let root_mc = chain
        .last()
        .map(|v| v.id.clone())
        .unwrap_or_else(|| id.to_owned());
    let mut merged = MergedVersion {
        id: chain
            .first()
            .map(|v| v.id.clone())
            .unwrap_or_else(|| id.to_owned()),
        root_mc,
        java_major: 21,
        ..Default::default()
    };

    // Apply from root to child; each child prepends its arguments/libraries.
    for version in chain.into_iter().rev() {
        let jvm = version
            .arguments
            .as_ref()
            .map(|a| a.jvm.clone())
            .unwrap_or_default();
        let game = version
            .arguments
            .as_ref()
            .map(|a| a.game.clone())
            .unwrap_or_default();
        if !jvm.is_empty() {
            let mut args = jvm;
            args.extend(std::mem::take(&mut merged.jvm));
            merged.jvm = args;
        }
        if !game.is_empty() {
            let mut args = game;
            args.extend(std::mem::take(&mut merged.game));
            merged.game = args;
        }

        if !version.libraries.is_empty() {
            let existing: HashSet<String> =
                merged.libraries.iter().map(|l| l.name.clone()).collect();
            let mut libs: Vec<Library> = version
                .libraries
                .into_iter()
                .filter(|l| !existing.contains(&l.name))
                .collect();
            libs.extend(std::mem::take(&mut merged.libraries));
            merged.libraries = libs;
        }

        if let Some(mc) = version.main_class {
            merged.main_class = mc;
        }
        if let Some(kind) = version.version_type {
            merged.version_type = kind;
        }
        if let Some(assets) = version.assets {
            merged.assets_id = assets;
        }
        if let Some(index) = version.asset_index {
            merged.asset_index = Some(index);
        }
        if let Some(downloads) = version.downloads {
            if downloads.client.is_some() {
                merged.client = downloads.client;
            }
        }
        if let Some(java) = version.java_version {
            if java.major_version > 0 {
                merged.java_major = java.major_version;
            }
        }
        if let Some(logging) = version.logging {
            merged.logging = Some(logging);
        }
        if let Some(args) = version.minecraft_arguments {
            merged.minecraft_arguments = Some(args);
        }
    }

    if merged.main_class.is_empty() {
        return Err(format!("version {id} has no main class"));
    }
    Ok(merged)
}

// ---------------------------------------------------------------------------
// Rules / libraries
// ---------------------------------------------------------------------------

pub fn rules_allow(rules: &[Rule]) -> bool {
    if rules.is_empty() {
        return true;
    }
    let mut allowed = false;
    for rule in rules {
        if rule_matches(rule) {
            allowed = rule.action == "allow";
        }
    }
    allowed
}

fn rule_matches(rule: &Rule) -> bool {
    if let Some(os) = &rule.os {
        if let Some(name) = &os.name {
            if name != "windows" {
                return false;
            }
        }
        if let Some(arch) = &os.arch {
            if arch != "x86_64" {
                return false;
            }
        }
        // We run on Windows 10/11; os.version rules target specific builds and
        // can be ignored safely for the versions this launcher supports.
    }
    if let Some(features) = &rule.features {
        // None of the optional launch features are enabled.
        for required in features.values() {
            if *required {
                return false;
            }
        }
    }
    true
}

fn native_key(lib: &Library) -> Option<String> {
    let natives = lib.natives.as_ref()?;
    let raw = natives
        .get("windows")
        .or_else(|| natives.get("windows-${arch}"))?;
    Some(raw.replace("${arch}", "64"))
}

fn maven_path(name: &str) -> Option<String> {
    let (coords, ext) = match name.split_once('@') {
        Some((c, e)) => (c, e),
        None => (name, "jar"),
    };
    let parts: Vec<&str> = coords.split(':').collect();
    if parts.len() < 3 {
        return None;
    }
    let group = parts[0].replace('.', "/");
    let artifact = parts[1];
    let version = parts[2];
    let classifier = parts.get(3).copied();
    let file = match classifier {
        Some(c) => format!("{artifact}-{version}-{c}.{ext}"),
        None => format!("{artifact}-{version}.{ext}"),
    };
    Some(format!("{group}/{artifact}/{version}/{file}"))
}

fn artifact_path(artifact: &Artifact, lib: &Library) -> Option<String> {
    if let Some(path) = &artifact.path {
        if !path.is_empty() {
            return Some(path.clone());
        }
    }
    maven_path(&lib.name)
}

fn artifact_url(artifact: &Artifact, lib: &Library, relative: &str) -> Option<String> {
    if let Some(url) = &artifact.url {
        if !url.is_empty() {
            return Some(url.clone());
        }
    }
    lib.url
        .as_ref()
        .map(|base| format!("{}{}", ensure_slash(base), relative))
}

fn ensure_slash(s: &str) -> String {
    if s.ends_with('/') {
        s.to_owned()
    } else {
        format!("{s}/")
    }
}

#[derive(Clone, Debug)]
struct DlTask {
    url: String,
    dest: PathBuf,
    sha1: Option<String>,
    size: u64,
}

fn file_ok(path: &Path, size: u64) -> bool {
    match std::fs::metadata(path) {
        Ok(meta) => meta.is_file() && (size == 0 || meta.len() == size),
        Err(_) => false,
    }
}

fn library_tasks(version: &VersionJson, paths: &Paths) -> Vec<DlTask> {
    library_tasks_at(version, &paths.libraries)
}

fn library_tasks_at(version: &VersionJson, libraries: &Path) -> Vec<DlTask> {
    library_tasks_from(&version.libraries, libraries)
}

fn library_tasks_from(libraries: &[Library], libraries_dir: &Path) -> Vec<DlTask> {
    let mut tasks: Vec<DlTask> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    for lib in libraries {
        if !rules_allow(&lib.rules) {
            continue;
        }
        let mut push = |art: &Artifact, lib: &Library| {
            let Some(relative) = artifact_path(art, lib) else {
                return;
            };
            let Some(url) = artifact_url(art, lib, &relative) else {
                return;
            };
            let dest = libraries_dir.join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
            if !seen.insert(dest.clone()) {
                return;
            }
            tasks.push(DlTask {
                url,
                dest,
                sha1: art.sha1.clone(),
                size: art.size.unwrap_or(0),
            });
        };

        if let Some(downloads) = &lib.downloads {
            if let Some(artifact) = &downloads.artifact {
                push(artifact, lib);
            }
            if let Some(key) = native_key(lib) {
                if let Some(classifiers) = &downloads.classifiers {
                    if let Some(artifact) = classifiers.get(&key) {
                        push(artifact, lib);
                    }
                }
            }
        } else if lib.url.is_some() {
            // Fabric-style maven library without expanded downloads.
            let art = Artifact {
                sha1: lib.sha1.clone(),
                size: lib.size,
                ..Default::default()
            };
            push(&art, lib);
        }
    }
    tasks
}

fn asset_tasks(paths: &Paths, index: &AssetIndexFile) -> Vec<DlTask> {
    asset_tasks_at(&paths.assets, index)
}

fn asset_tasks_at(assets: &Path, index: &AssetIndexFile) -> Vec<DlTask> {
    let mut tasks = Vec::with_capacity(index.objects.len());
    let mut seen = HashSet::new();
    for object in index.objects.values() {
        if object.hash.len() < 4 || !seen.insert(object.hash.clone()) {
            continue;
        }
        let prefix = &object.hash[..2];
        let dest = assets.join("objects").join(prefix).join(&object.hash);
        tasks.push(DlTask {
            url: format!(
                "https://resources.download.minecraft.net/{prefix}/{}",
                object.hash
            ),
            dest,
            sha1: Some(object.hash.clone()),
            size: object.size,
        });
    }
    tasks
}

// ---------------------------------------------------------------------------
// Downloads
// ---------------------------------------------------------------------------

fn task_intact(task: &DlTask) -> bool {
    if !task.dest.is_file() {
        return false;
    }
    if let Some(expected) = task.sha1.as_deref().filter(|sha1| !sha1.is_empty()) {
        file_sha1(&task.dest)
            .map(|got| got.eq_ignore_ascii_case(expected))
            .unwrap_or(false)
    } else {
        file_ok(&task.dest, task.size)
    }
}

fn download_tasks<F>(http: &Http, tasks: Vec<DlTask>, label: &str, emit: &F) -> Result<(), String>
where
    F: Fn(InstallMsg) + Sync,
{
    let missing: Vec<DlTask> = tasks
        .into_iter()
        .filter(|t| !file_ok(&t.dest, t.size))
        .collect();
    run_download_tasks(http, missing, label, emit)
}

fn verify_or_repair_tasks<F>(
    http: &Http,
    tasks: Vec<DlTask>,
    label: &str,
    emit: &F,
) -> Result<(), String>
where
    F: Fn(InstallMsg) + Sync,
{
    let broken: Vec<DlTask> = tasks
        .into_iter()
        .filter(|t| !task_intact(t))
        .collect();
    run_download_tasks(http, broken, label, emit)
}

fn run_download_tasks<F>(
    http: &Http,
    missing: Vec<DlTask>,
    label: &str,
    emit: &F,
) -> Result<(), String>
where
    F: Fn(InstallMsg) + Sync,
{
    emit(InstallMsg::Phase(label.to_owned()));
    if missing.is_empty() {
        return Ok(());
    }

    let total: u64 = missing.iter().map(|t| t.size).sum();
    emit(InstallMsg::Progress { current: 0, total });

    let done = AtomicU64::new(0);
    let next = AtomicUsize::new(0);
    let errors: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let workers = MAX_PARALLEL.min(missing.len()).max(1);

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= missing.len() {
                    break;
                }
                let task = &missing[index];
                if task.url.trim().is_empty() {
                    errors
                        .lock()
                        .unwrap()
                        .push(format!("no download URL for {}", task.dest.display()));
                    continue;
                }
                let mut previous = 0u64;
                let mut last_emit = Instant::now();
                let expected_size = if task.size > 0 { Some(task.size) } else { None };
                let result = http.download(
                    &task.url,
                    &task.dest,
                    task.sha1.as_deref(),
                    expected_size,
                    &mut |n| {
                        let delta = n.saturating_sub(previous);
                        previous = n;
                        let current = (done.fetch_add(delta, Ordering::Relaxed) + delta).min(total);
                        if last_emit.elapsed() >= Duration::from_millis(120) {
                            last_emit = Instant::now();
                            emit(InstallMsg::Progress { current, total });
                        }
                    },
                );
                if let Err(error) = result {
                    errors.lock().unwrap().push(error);
                }
            });
        }
    });

    let errors = errors.into_inner().unwrap_or_default();
    if !errors.is_empty() {
        let shown: Vec<&String> = errors.iter().take(6).collect();
        return Err(format!(
            "{} file(s) failed to download:\n{}",
            errors.len(),
            shown
                .iter()
                .map(|s| format!("  • {s}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    emit(InstallMsg::Progress {
        current: total,
        total,
    });
    Ok(())
}

// ---------------------------------------------------------------------------
// Vanilla installation
// ---------------------------------------------------------------------------

fn find_manifest_entry(http: &Http, mc: &str) -> Result<ManifestEntry, String> {
    let manifest: Manifest = http.get_json(MANIFEST_URL)?;
    manifest
        .versions
        .into_iter()
        .find(|v| v.id == mc)
        .ok_or_else(|| format!("Minecraft {mc} not found in Mojang version manifest"))
}

fn load_or_fetch_version(http: &Http, paths: &Paths, mc: &str) -> Result<VersionJson, String> {
    let path = paths.version_json(mc);
    if path.exists() {
        if let Ok(version) = read_version_json(paths, mc) {
            return Ok(version);
        }
    }
    let entry = find_manifest_entry(http, mc)?;
    let text = http.get_text(&entry.url)?;
    let version: VersionJson =
        serde_json::from_str(&text).map_err(|e| format!("Minecraft {mc} JSON: {e}"))?;
    std::fs::create_dir_all(paths.version_dir(mc))
        .map_err(|e| format!("create version dir: {e}"))?;
    std::fs::write(&path, text).map_err(|e| format!("write {}: {e}", path.display()))?;
    Ok(version)
}

fn ensure_vanilla<F>(http: &Http, paths: &Paths, mc: &str, emit: &F) -> Result<VersionJson, String>
where
    F: Fn(InstallMsg) + Sync,
{
    emit(InstallMsg::Phase(format!(
        "Resolving Minecraft {mc} (Mojang)"
    )));
    let version = load_or_fetch_version(http, paths, mc)?;

    // Client jar
    if let Some(client) = &version.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        let dest = paths.client_jar(mc);
        let size = client.size.unwrap_or(0);
        if !file_ok(&dest, size) {
            let url = client
                .url
                .clone()
                .ok_or_else(|| "Minecraft client jar has no URL".to_owned())?;
            emit(InstallMsg::Phase("Downloading Minecraft client".to_owned()));
            download_tasks(
                http,
                vec![DlTask {
                    url,
                    dest,
                    sha1: client.sha1.clone(),
                    size,
                }],
                "Downloading Minecraft client",
                emit,
            )?;
        }
    }

    // Logging config
    if let Some(logging) = &version.logging {
        if let Some(client) = &logging.client {
            if !client.file.id.is_empty() {
                if let Some(url) = client.file.artifact.url.clone() {
                    let dest = paths.log_config(&client.file.id);
                    let size = client.file.artifact.size.unwrap_or(0);
                    if !file_ok(&dest, size) {
                        download_tasks(
                            http,
                            vec![DlTask {
                                url,
                                dest,
                                sha1: client.file.artifact.sha1.clone(),
                                size,
                            }],
                            "Downloading log configuration",
                            emit,
                        )?;
                    }
                }
            }
        }
    }

    // Libraries
    let libs = library_tasks(&version, paths);
    download_tasks(http, libs, "Downloading libraries", emit)?;

    // Assets
    let index_meta = version
        .asset_index
        .clone()
        .ok_or_else(|| "Minecraft version has no asset index".to_owned())?;
    let index_path = paths
        .assets
        .join("indexes")
        .join(format!("{}.json", index_meta.id));
    if !file_ok(&index_path, index_meta.size.unwrap_or(0)) {
        let url = index_meta
            .url
            .clone()
            .ok_or_else(|| "Asset index has no URL".to_owned())?;
        download_tasks(
            http,
            vec![DlTask {
                url,
                dest: index_path.clone(),
                sha1: index_meta.sha1.clone(),
                size: index_meta.size.unwrap_or(0),
            }],
            "Downloading asset index",
            emit,
        )?;
    }
    let index_text =
        std::fs::read_to_string(&index_path).map_err(|e| format!("read asset index: {e}"))?;
    let index: AssetIndexFile =
        serde_json::from_str(&index_text).map_err(|e| format!("asset index JSON: {e}"))?;
    let assets = asset_tasks(paths, &index);
    download_tasks(http, assets, "Downloading assets", emit)?;

    Ok(version)
}

// Re-downloads the vanilla manifest, then checks every dependency against its
// SHA-1 (client jar, logging config, libraries, asset index and assets) and
// replaces anything that is missing or corrupted.
fn ensure_vanilla_repair<F>(
    http: &Http,
    paths: &Paths,
    mc: &str,
    emit: &F,
) -> Result<VersionJson, String>
where
    F: Fn(InstallMsg) + Sync,
{
    emit(InstallMsg::Phase(format!(
        "Verifying Minecraft {mc} (Mojang)"
    )));
    let version = match find_manifest_entry(http, mc)
        .and_then(|entry| http.get_text(&entry.url))
    {
        Ok(text) => {
            let version: VersionJson =
                serde_json::from_str(&text).map_err(|e| format!("Minecraft {mc} JSON: {e}"))?;
            std::fs::create_dir_all(paths.version_dir(mc))
                .map_err(|e| format!("create version dir: {e}"))?;
            std::fs::write(paths.version_json(mc), &text)
                .map_err(|e| format!("write Minecraft {mc} JSON: {e}"))?;
            version
        }
        Err(manifest_error) => match read_version_json(paths, mc) {
            Ok(version) => version,
            Err(_) => return Err(manifest_error),
        },
    };

    if let Some(client) = &version.downloads.as_ref().and_then(|d| d.client.as_ref()) {
        if let Some(url) = client.url.clone().filter(|url| !url.is_empty()) {
            verify_or_repair_tasks(
                http,
                vec![DlTask {
                    url,
                    dest: paths.client_jar(mc),
                    sha1: client.sha1.clone(),
                    size: client.size.unwrap_or(0),
                }],
                "Verifying Minecraft client",
                emit,
            )?;
        }
    }

    if let Some(client) = &version.logging.as_ref().and_then(|l| l.client.as_ref()) {
        if !client.file.id.is_empty() {
            if let Some(url) = client.file.artifact.url.clone().filter(|url| !url.is_empty()) {
                verify_or_repair_tasks(
                    http,
                    vec![DlTask {
                        url,
                        dest: paths.log_config(&client.file.id),
                        sha1: client.file.artifact.sha1.clone(),
                        size: client.file.artifact.size.unwrap_or(0),
                    }],
                    "Verifying log configuration",
                    emit,
                )?;
            }
        }
    }

    verify_or_repair_tasks(
        http,
        library_tasks(&version, paths),
        "Verifying Minecraft libraries",
        emit,
    )?;

    let index_meta = version
        .asset_index
        .clone()
        .ok_or_else(|| "Minecraft version has no asset index".to_owned())?;
    let index_path = paths
        .assets
        .join("indexes")
        .join(format!("{}.json", index_meta.id));
    if let Some(url) = index_meta.url.clone().filter(|url| !url.is_empty()) {
        verify_or_repair_tasks(
            http,
            vec![DlTask {
                url,
                dest: index_path.clone(),
                sha1: index_meta.sha1.clone(),
                size: index_meta.size.unwrap_or(0),
            }],
            "Verifying asset index",
            emit,
        )?;
    }
    let index_text =
        std::fs::read_to_string(&index_path).map_err(|e| format!("read asset index: {e}"))?;
    let index: AssetIndexFile =
        serde_json::from_str(&index_text).map_err(|e| format!("asset index JSON: {e}"))?;
    verify_or_repair_tasks(
        http,
        asset_tasks(paths, &index),
        "Verifying assets",
        emit,
    )?;

    Ok(version)
}

// ---------------------------------------------------------------------------
// Fabric
// ---------------------------------------------------------------------------

#[derive(Deserialize, Clone, Debug)]
struct FabricLoaderListEntry {
    loader: FabricLoaderInfo,
}

#[derive(Deserialize, Clone, Debug)]
struct FabricLoaderInfo {
    version: String,
    #[serde(default)]
    stable: bool,
}

fn resolve_fabric_loader(http: &Http, mc: &str, requested: &str) -> Result<String, String> {
    let requested = requested.trim();
    if !requested.is_empty() && requested != "latest" && requested != "stable" {
        return Ok(requested.to_owned());
    }
    let url = format!("{FABRIC_META}/v2/versions/loader/{mc}");
    let list: Vec<FabricLoaderListEntry> = http.get_json(&url)?;
    let chosen = if requested == "latest" {
        list.first()
    } else {
        list.iter()
            .find(|e| e.loader.stable)
            .or_else(|| list.first())
    };
    chosen
        .map(|e| e.loader.version.clone())
        .ok_or_else(|| format!("No Fabric loader found for Minecraft {mc}"))
}

fn install_fabric<F>(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    emit: &F,
) -> Result<String, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let loader = resolve_fabric_loader(http, &inst.mc, &inst.loader_version)?;
    emit(InstallMsg::Phase(format!(
        "Installing Fabric {loader} for {}",
        inst.mc
    )));
    let url = format!(
        "{FABRIC_META}/v2/versions/loader/{}/{}/profile/json",
        inst.mc, loader
    );
    let text = http.get_text(&url)?;
    let profile: VersionJson =
        serde_json::from_str(&text).map_err(|e| format!("Fabric profile JSON: {e}"))?;
    let id = profile.id.clone();
    let path = paths.version_json(&id);
    std::fs::create_dir_all(paths.version_dir(&id))
        .map_err(|e| format!("create Fabric version dir: {e}"))?;
    std::fs::write(&path, &text).map_err(|e| format!("write Fabric profile: {e}"))?;

    let libs = library_tasks(&profile, paths);
    download_tasks(http, libs, "Downloading Fabric libraries", emit)?;
    Ok(id)
}

// ---------------------------------------------------------------------------
// Forge
// ---------------------------------------------------------------------------

#[derive(Deserialize)]
struct ForgePromotions {
    #[serde(default)]
    promos: HashMap<String, String>,
}

fn resolve_forge_loader(http: &Http, mc: &str, requested: &str) -> Result<String, String> {
    let requested = requested.trim();
    if !requested.is_empty()
        && requested != "latest"
        && requested != "stable"
        && requested != "recommended"
    {
        return Ok(requested.to_owned());
    }
    let promos: ForgePromotions = http.get_json(FORGE_PROMOS_URL)?;
    let preferred = if requested == "latest" {
        format!("{mc}-latest")
    } else {
        format!("{mc}-recommended")
    };
    let fallback = if requested == "latest" {
        format!("{mc}-recommended")
    } else {
        format!("{mc}-latest")
    };
    promos
        .promos
        .get(&preferred)
        .or_else(|| promos.promos.get(&fallback))
        .cloned()
        .ok_or_else(|| format!("No Forge build found for Minecraft {mc}"))
}

fn proxy_jvm_args(proxy: Option<&str>) -> Vec<String> {
    let Some(proxy) = proxy else {
        return Vec::new();
    };
    let rest = proxy
        .strip_prefix("http://")
        .or_else(|| proxy.strip_prefix("https://"))
        .unwrap_or(proxy);
    let Some((host, port)) = rest.rsplit_once(':') else {
        return Vec::new();
    };
    let Ok(port) = port.parse::<u16>() else {
        return Vec::new();
    };
    vec![
        format!("-Dhttp.proxyHost={host}"),
        format!("-Dhttp.proxyPort={port}"),
        format!("-Dhttps.proxyHost={host}"),
        format!("-Dhttps.proxyPort={port}"),
    ]
}

fn install_forge<F>(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    java: &JavaInfo,
    force: bool,
    emit: &F,
) -> Result<String, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let loader = resolve_forge_loader(http, &inst.mc, &inst.loader_version)?;
    let full = format!("{}-{}", inst.mc, loader);
    let id = format!("{}-forge-{}", inst.mc, loader);
    let version_path = paths.version_json(&id);
    if !force && version_path.exists() {
        emit(InstallMsg::Phase("Forge is already installed".to_owned()));
        return Ok(id);
    }

    emit(InstallMsg::Phase(format!(
        "Downloading Forge {loader} installer"
    )));
    let installer_url =
        format!("{FORGE_MAVEN}/net/minecraftforge/forge/{full}/forge-{full}-installer.jar");
    let installer_dir = paths.meta.join("installers");
    std::fs::create_dir_all(&installer_dir).map_err(|e| format!("create installers dir: {e}"))?;
    let installer = installer_dir.join(format!("forge-{full}-installer.jar"));
    if force {
        let _ = std::fs::remove_file(&version_path);
        let _ = std::fs::remove_file(
            paths
                .version_dir(&id)
                .join(format!("{id}.jar")),
        );
        let _ = std::fs::remove_file(&installer);
    }
    if !installer.exists() {
        download_tasks(
            http,
            vec![DlTask {
                url: installer_url,
                dest: installer.clone(),
                sha1: None,
                size: 0,
            }],
            "Downloading Forge installer",
            emit,
        )?;
    }

    emit(InstallMsg::Phase(
        "Installing Forge (this can take a few minutes)".to_owned(),
    ));
    // The official Forge installer refuses to run in a directory that has no
    // launcher profile. A minimal file is enough.
    let profiles = paths.meta.join("launcher_profiles.json");
    if !profiles.exists() {
        let _ = std::fs::write(&profiles, r#"{"profiles":{},"settings":{},"version":3}"#);
    }
    let mut cmd = Command::new(&java.path);
    for arg in proxy_jvm_args(http.proxy.as_deref()) {
        cmd.arg(arg);
    }
    cmd.arg("-jar")
        .arg(&installer)
        .arg("--installClient")
        .arg(&paths.meta)
        .current_dir(&paths.meta)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let output = cmd
        .output()
        .map_err(|e| format!("run Forge installer: {e}"))?;
    if !output.status.success() {
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let tail: String = text
            .lines()
            .rev()
            .take(25)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect::<Vec<_>>()
            .join("\n");
        return Err(format!(
            "Forge installer failed ({}):\n{tail}",
            output.status
        ));
    }

    if !version_path.exists() {
        // Some installers create a slightly different folder name; find it.
        if let Ok(entries) = std::fs::read_dir(&paths.versions) {
            let found = entries.flatten().find_map(|entry| {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.starts_with(&format!("{}-forge-", inst.mc)) {
                    Some(name)
                } else {
                    None
                }
            });
            if let Some(found) = found {
                return Ok(found);
            }
        }
        return Err(format!(
            "Forge installer finished, but {} was not created",
            version_path.display()
        ));
    }
    Ok(id)
}

// ---------------------------------------------------------------------------
// NeoForge
// ---------------------------------------------------------------------------

fn neoforge_prefix(mc: &str) -> String {
    if mc == "1.20.1" {
        "47.1.".to_owned()
    } else if let Some(rest) = mc.strip_prefix("1.") {
        format!("{rest}.")
    } else {
        format!("{mc}.")
    }
}

fn version_key(version: &str) -> Vec<u32> {
    version
        .split('.')
        .map(|part| part.parse::<u32>().unwrap_or(0))
        .collect()
}

fn neoforge_metadata_url(mc: &str) -> &'static str {
    if mc == "1.20.1" {
        "https://maven.neoforged.net/releases/net/neoforged/forge/maven-metadata.xml"
    } else {
        "https://maven.neoforged.net/releases/net/neoforged/neoforge/maven-metadata.xml"
    }
}

fn neoforge_installer_url(mc: &str, loader: &str) -> String {
    if mc == "1.20.1" {
        format!(
            "https://maven.neoforged.net/releases/net/neoforged/forge/{mc}-{loader}/forge-{mc}-{loader}-installer.jar"
        )
    } else {
        format!(
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/{loader}/neoforge-{loader}-installer.jar"
        )
    }
}

fn resolve_neoforge_loader(http: &Http, mc: &str, requested: &str) -> Result<String, String> {
    let mut requested = requested.trim().to_owned();
    if !requested.is_empty() && requested != "stable" && requested != "latest" {
        if mc == "1.20.1" {
            requested = requested
                .strip_prefix("1.20.1-")
                .unwrap_or(&requested)
                .to_owned();
        }
        return Ok(requested);
    }
    let legacy = mc == "1.20.1";
    let prefix = if legacy {
        format!("{mc}-")
    } else {
        neoforge_prefix(mc)
    };
    let xml = http.get_text(neoforge_metadata_url(mc))?;
    let mut versions = Vec::new();
    let mut rest = xml.as_str();
    while let Some(start) = rest.find("<version>") {
        rest = &rest[start + "<version>".len()..];
        let Some(end) = rest.find("</version>") else {
            break;
        };
        versions.push(rest[..end].trim().to_owned());
        rest = &rest[end + "</version>".len()..];
    }
    versions.retain(|version| version.starts_with(&prefix));
    versions.sort_by_key(|version| version_key(version));
    let latest = versions
        .pop()
        .ok_or_else(|| format!("No NeoForge build found for Minecraft {mc} (prefix {prefix})"))?;
    Ok(if legacy {
        latest
            .strip_prefix(&format!("{mc}-"))
            .unwrap_or(&latest)
            .to_owned()
    } else {
        latest
    })
}

fn install_neoforge<F>(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    java: &JavaInfo,
    force: bool,
    emit: &F,
) -> Result<String, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let loader = resolve_neoforge_loader(http, &inst.mc, &inst.loader_version)?;
    let legacy = inst.mc == "1.20.1";
    let expected_id = if legacy {
        format!("{}-forge-{loader}", inst.mc)
    } else {
        format!("neoforge-{loader}")
    };
    if !force && paths.version_json(&expected_id).exists() {
        emit(InstallMsg::Phase(
            "NeoForge is already installed".to_owned(),
        ));
        return Ok(expected_id);
    }
    if !force {
        if let Ok(entries) = std::fs::read_dir(&paths.versions) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                let matches = if legacy {
                    name == expected_id
                } else {
                    name.contains(&format!("neoforge-{loader}"))
                };
                if matches && paths.version_json(&name).exists() {
                    emit(InstallMsg::Phase(
                        "NeoForge is already installed".to_owned(),
                    ));
                    return Ok(name);
                }
            }
        }
    }
    emit(InstallMsg::Phase(format!(
        "Downloading NeoForge {loader} installer"
    )));
    let url = neoforge_installer_url(&inst.mc, &loader);
    let installer_dir = paths.meta.join("installers");
    std::fs::create_dir_all(&installer_dir).map_err(|e| format!("create installers dir: {e}"))?;
    let installer = installer_dir.join(if inst.mc == "1.20.1" {
        format!("forge-{}-{loader}-installer.jar", inst.mc)
    } else {
        format!("neoforge-{loader}-installer.jar")
    });
    if force {
        let _ = std::fs::remove_file(paths.version_json(&expected_id));
        let _ = std::fs::remove_file(
            paths
                .version_dir(&expected_id)
                .join(format!("{expected_id}.jar")),
        );
        let _ = std::fs::remove_file(&installer);
    }
    if !installer.exists() {
        download_tasks(
            http,
            vec![DlTask {
                url,
                dest: installer.clone(),
                sha1: None,
                size: 0,
            }],
            "Downloading NeoForge installer",
            emit,
        )?;
    }

    let profiles = paths.meta.join("launcher_profiles.json");
    if !profiles.exists() {
        let _ = std::fs::write(&profiles, r#"{"profiles":{},"settings":{},"version":3}"#);
    }

    emit(InstallMsg::Phase(
        "Installing NeoForge (this can take a few minutes)".to_owned(),
    ));
    let mut cmd = Command::new(&java.path);
    for arg in proxy_jvm_args(http.proxy.as_deref()) {
        cmd.arg(arg);
    }
    cmd.arg("-jar")
        .arg(&installer)
        .arg("--installClient")
        .arg(&paths.meta)
        .current_dir(&paths.meta)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let output = cmd
        .output()
        .map_err(|e| format!("run NeoForge installer: {e}"))?;
    if !output.status.success() {
        let text = format!(
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
        let tail: Vec<&str> = text.lines().rev().take(25).collect();
        let tail = tail.into_iter().rev().collect::<Vec<_>>().join("\n");
        return Err(format!(
            "NeoForge installer failed ({}):\n{tail}",
            output.status
        ));
    }

    let mut found = None;
    if let Ok(entries) = std::fs::read_dir(&paths.versions) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let matches = if legacy {
                name == expected_id
            } else {
                name.contains(&format!("neoforge-{loader}"))
            };
            if matches && paths.version_json(&name).exists() {
                found = Some(name);
                break;
            }
        }
    }
    found.ok_or_else(|| {
        format!("NeoForge installer finished, but no version for {loader} was created")
    })
}

// ---------------------------------------------------------------------------
// Quilt
// ---------------------------------------------------------------------------

#[derive(Deserialize, Clone, Debug)]
struct QuiltLoaderListEntry {
    loader: QuiltLoaderInfo,
}

#[derive(Deserialize, Clone, Debug)]
struct QuiltLoaderInfo {
    version: String,
}

fn resolve_quilt_loader(http: &Http, mc: &str, requested: &str) -> Result<String, String> {
    let requested = requested.trim();
    if !requested.is_empty() && requested != "stable" && requested != "latest" {
        return Ok(requested.to_owned());
    }
    let url = format!("https://meta.quiltmc.org/v3/versions/loader/{mc}");
    let list: Vec<QuiltLoaderListEntry> = http.get_json(&url)?;
    let stable = list.iter().find(|entry| {
        let version = entry.loader.version.to_ascii_lowercase();
        !version.contains("beta") && !version.contains("alpha") && !version.contains("rc")
    });
    let chosen = if requested == "latest" {
        list.first()
    } else {
        stable.or_else(|| list.first())
    };
    chosen
        .map(|entry| entry.loader.version.clone())
        .ok_or_else(|| format!("No Quilt loader found for Minecraft {mc}"))
}

fn install_quilt<F>(http: &Http, paths: &Paths, inst: &Instance, emit: &F) -> Result<String, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let loader = resolve_quilt_loader(http, &inst.mc, &inst.loader_version)?;
    emit(InstallMsg::Phase(format!(
        "Installing Quilt {loader} for {}",
        inst.mc
    )));
    let url = format!(
        "https://meta.quiltmc.org/v3/versions/loader/{}/{}/profile/json",
        inst.mc, loader
    );
    let text = http.get_text(&url)?;
    let profile: VersionJson =
        serde_json::from_str(&text).map_err(|e| format!("Quilt profile JSON: {e}"))?;
    let id = profile.id.clone();
    let path = paths.version_json(&id);
    std::fs::create_dir_all(paths.version_dir(&id))
        .map_err(|e| format!("create Quilt version dir: {e}"))?;
    std::fs::write(&path, &text).map_err(|e| format!("write Quilt profile: {e}"))?;
    let libs = library_tasks(&profile, paths);
    download_tasks(http, libs, "Downloading Quilt libraries", emit)?;
    Ok(id)
}

// ---------------------------------------------------------------------------
// Java
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct JavaInfo {
    pub path: PathBuf,
    pub major: u32,
    pub version: String,
}

pub fn manifest_versions(http: &Http) -> Result<Vec<String>, String> {
    let manifest: Manifest = http.get_json(MANIFEST_URL)?;
    let mut versions: Vec<ManifestEntry> = manifest
        .versions
        .into_iter()
        .filter(|v| v.kind == "release")
        .collect();
    // The manifest is normally newest-first, but sort explicitly so the
    // dropdown always starts with the latest stable version.
    versions.sort_by(|a, b| b.release_time.cmp(&a.release_time));
    Ok(versions.into_iter().map(|v| v.id).collect())
}

fn xml_versions(xml: &str) -> Vec<String> {
    let mut versions = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<version>") {
        rest = &rest[start + "<version>".len()..];
        let Some(end) = rest.find("</version>") else {
            break;
        };
        versions.push(rest[..end].trim().to_owned());
        rest = &rest[end + "</version>".len()..];
    }
    versions
}

pub fn loader_versions(http: &Http, loader: Loader, mc: &str) -> Result<Vec<String>, String> {
    match loader {
        Loader::Vanilla => Ok(Vec::new()),
        Loader::Fabric => {
            let list: Vec<FabricLoaderListEntry> =
                http.get_json(&format!("{FABRIC_META}/v2/versions/loader/{mc}"))?;
            Ok(list.into_iter().map(|entry| entry.loader.version).collect())
        }
        Loader::Quilt => {
            let list: Vec<QuiltLoaderListEntry> =
                http.get_json(&format!("https://meta.quiltmc.org/v3/versions/loader/{mc}"))?;
            Ok(list.into_iter().map(|entry| entry.loader.version).collect())
        }
        Loader::Forge => {
            let xml = http.get_text(
                "https://maven.minecraftforge.net/net/minecraftforge/forge/maven-metadata.xml",
            )?;
            let prefix = format!("{mc}-");
            let mut versions: Vec<String> = xml_versions(&xml)
                .into_iter()
                .filter(|version| version.starts_with(&prefix))
                .map(|version| version[prefix.len()..].to_owned())
                .collect();
            versions.reverse();
            Ok(versions)
        }
        Loader::NeoForge => {
            let xml = http.get_text(neoforge_metadata_url(mc))?;
            let prefix = if mc == "1.20.1" {
                format!("{mc}-")
            } else {
                neoforge_prefix(mc)
            };
            let mut versions: Vec<String> = xml_versions(&xml)
                .into_iter()
                .filter(|version| version.starts_with(&prefix))
                .map(|version| {
                    if mc == "1.20.1" {
                        version[prefix.len()..].to_owned()
                    } else {
                        version
                    }
                })
                .collect();
            versions.reverse();
            Ok(versions)
        }
        Loader::Horizon => Ok(Vec::new()),
    }
}

pub fn required_java(mc: &str) -> u32 {
    let mut parts = mc.split('.');
    let major: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(1);
    if major >= 26 {
        return 25;
    }
    let minor: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    let patch: u32 = parts.next().and_then(|p| p.parse().ok()).unwrap_or(0);
    if major == 1 {
        if minor <= 16 {
            8
        } else if minor == 17 {
            17
        } else if minor < 20 || (minor == 20 && patch <= 4) {
            17
        } else {
            21
        }
    } else {
        21
    }
}

fn parse_java_major(version: &str) -> Option<u32> {
    let mut parts = version.split('.');
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

fn probe_java(path: &Path) -> Option<JavaInfo> {
    if !path.is_file() {
        return None;
    }
    let mut command = Command::new(path);
    command.arg("-version");
    crate::win::hide_console(&mut command);
    let output = command.output().ok()?;
    let text = format!(
        "{}\n{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    let start = text.find('"')? + 1;
    let rest = &text[start..];
    let end = rest.find('"')?;
    let version = rest[..end].to_owned();
    let major = parse_java_major(&version)?;
    Some(JavaInfo {
        path: path.to_path_buf(),
        major,
        version,
    })
}

fn java_binary_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

fn java_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let exe = java_binary_name();
    let push_children = |base: PathBuf, candidates: &mut Vec<PathBuf>| {
        if let Ok(entries) = std::fs::read_dir(base) {
            for entry in entries.flatten() {
                let java = entry.path().join("bin").join(exe);
                if java.is_file() {
                    candidates.push(java);
                }
            }
        }
    };

    if let Ok(home) = std::env::var("JAVA_HOME") {
        candidates.push(PathBuf::from(home).join("bin").join(exe));
    }
    if let Ok(root) = std::env::var("FERRUM_DATA") {
        push_children(
            PathBuf::from(root).join("meta").join("java_versions"),
            &mut candidates,
        );
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(appdata) = std::env::var("APPDATA") {
            push_children(
                PathBuf::from(&appdata)
                    .join("AstralRinthApp")
                    .join("meta")
                    .join("java_versions"),
                &mut candidates,
            );
            push_children(
                PathBuf::from(&appdata).join("PrismLauncher").join("java"),
                &mut candidates,
            );
            push_children(
                PathBuf::from(&appdata)
                    .join("FerrumLauncher")
                    .join("meta")
                    .join("java_versions"),
                &mut candidates,
            );
        }
        for base in [
            r"C:\Program Files\Java",
            r"C:\Program Files\Eclipse Adoptium",
            r"C:\Program Files\Zulu",
            r"C:\Program Files\Amazon Corretto",
            r"C:\Program Files\Microsoft",
            r"C:\Program Files\BellSoft",
            r"C:\Program Files\Semeru",
        ] {
            push_children(PathBuf::from(base), &mut candidates);
        }
        if let Ok(local) = std::env::var("LOCALAPPDATA") {
            push_children(
                PathBuf::from(&local)
                    .join("Programs")
                    .join("Eclipse Adoptium"),
                &mut candidates,
            );
        }
        if let Ok(user) = std::env::var("USERPROFILE") {
            push_children(PathBuf::from(&user).join(".jdks"), &mut candidates);
        }
    }

    #[cfg(target_os = "linux")]
    {
        let data_dir = crate::model::default_data_dir();
        push_children(data_dir.join("meta").join("java_versions"), &mut candidates);
        if let Ok(home) = std::env::var("HOME") {
            push_children(
                PathBuf::from(&home)
                    .join(".local")
                    .join("share")
                    .join("PrismLauncher")
                    .join("java"),
                &mut candidates,
            );
            push_children(PathBuf::from(&home).join(".jdks"), &mut candidates);
            push_children(
                PathBuf::from(&home)
                    .join(".sdkman")
                    .join("candidates")
                    .join("java"),
                &mut candidates,
            );
        }
        for base in [
            "/usr/lib/jvm",
            "/usr/lib64/jvm",
            "/usr/java",
            "/opt/java",
            "/opt/jdk",
        ] {
            push_children(PathBuf::from(base), &mut candidates);
        }
    }

    if let Ok(path_var) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path_var) {
            let java = dir.join(exe);
            if java.is_file() {
                candidates.push(java);
            }
        }
    }

    let mut seen = HashSet::new();
    candidates.retain(|c| {
        let key = std::fs::canonicalize(c).unwrap_or_else(|_| c.clone());
        seen.insert(key)
    });
    candidates
}

pub fn detect_all_java() -> Vec<JavaInfo> {
    let mut infos: Vec<JavaInfo> = Vec::new();
    for candidate in java_candidates() {
        if let Some(info) = probe_java(&candidate) {
            if !infos
                .iter()
                .any(|i| i.path == info.path && i.version == info.version)
            {
                infos.push(info);
            }
        }
    }
    infos.sort_by(|a, b| b.major.cmp(&a.major).then(a.version.cmp(&b.version)));
    infos
}

pub fn detect_java(required: u32, override_path: Option<&str>) -> Option<JavaInfo> {
    let mut infos: Vec<JavaInfo> = Vec::new();
    if let Some(path) = override_path {
        if let Some(info) = probe_java(Path::new(path)) {
            if info.major >= required {
                return Some(info);
            }
        }
    }
    for candidate in java_candidates() {
        if let Some(info) = probe_java(&candidate) {
            if info.major >= required {
                infos.push(info);
            }
        }
    }
    infos.sort_by_key(|i| i.major);
    if let Some(exact) = infos.iter().find(|i| i.major == required) {
        return Some(exact.clone());
    }
    infos.into_iter().next()
}

fn find_java_exe(root: &Path) -> Option<PathBuf> {
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    let direct = [
        root.join("bin").join(exe),
        root.join("Contents").join("Home").join("bin").join(exe),
        root.join("jre").join("bin").join(exe),
    ];
    for candidate in direct {
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if let Some(found) = find_java_exe(&path) {
                    return Some(found);
                }
            }
        }
    }
    None
}

fn extract_tar_gz(archive_path: &Path, destination: &Path) -> Result<(), String> {
    use flate2::read::GzDecoder;
    use std::path::Component;
    use tar::Archive;

    let file = std::fs::File::open(archive_path)
        .map_err(|e| format!("open {}: {e}", archive_path.display()))?;
    let decoder = GzDecoder::new(file);
    let mut archive = Archive::new(decoder);
    std::fs::create_dir_all(destination).map_err(|e| format!("create Java dir: {e}"))?;
    let entries = archive
        .entries()
        .map_err(|e| format!("read {}: {e}", archive_path.display()))?;
    for entry in entries {
        let mut entry = entry.map_err(|e| format!("tar entry: {e}"))?;
        let path = entry
            .path()
            .map_err(|e| format!("tar path: {e}"))?
            .to_path_buf();
        if path.is_absolute()
            || path
                .components()
                .any(|component| matches!(component, Component::ParentDir))
        {
            continue;
        }
        let out = destination.join(path);
        if entry.header().entry_type().is_dir() {
            let _ = std::fs::create_dir_all(&out);
            continue;
        }
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        entry
            .unpack(&out)
            .map_err(|e| format!("extract {}: {e}", out.display()))?;
    }
    Ok(())
}

fn extract_zip(zip_path: &Path, destination: &Path) -> Result<(), String> {
    let file =
        std::fs::File::open(zip_path).map_err(|e| format!("open {}: {e}", zip_path.display()))?;
    let mut archive =
        zip::ZipArchive::new(file).map_err(|e| format!("read {}: {e}", zip_path.display()))?;
    std::fs::create_dir_all(destination).map_err(|e| format!("create Java dir: {e}"))?;
    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|e| format!("zip entry {index}: {e}"))?;
        let Some(relative) = entry.enclosed_name() else {
            continue;
        };
        let out = destination.join(relative);
        if entry.is_dir() {
            let _ = std::fs::create_dir_all(&out);
            continue;
        }
        if let Some(parent) = out.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut file =
            std::fs::File::create(&out).map_err(|e| format!("create {}: {e}", out.display()))?;
        std::io::copy(&mut entry, &mut file)
            .map_err(|e| format!("extract {}: {e}", out.display()))?;
    }
    Ok(())
}

/// Java major required by the version manifest, when it is available.
fn manifest_java_major(http: &Http, paths: &Paths, mc: &str) -> Option<u32> {
    load_or_fetch_version(http, paths, mc)
        .ok()
        .and_then(|version| version.java_version)
        .map(|java| java.major_version)
        .filter(|major| *major > 0)
}

fn installed_java_major(paths: &Paths, mc: &str) -> Option<u32> {
    read_version_json(paths, mc)
        .ok()
        .and_then(|version| version.java_version)
        .map(|java| java.major_version)
        .filter(|major| *major > 0)
}

/// Java major from the installed manifest, with the version heuristic as fallback.
pub fn required_java_for(paths: &Paths, mc: &str) -> u32 {
    installed_java_major(paths, mc).unwrap_or_else(|| required_java(mc))
}

/// Finds a usable Java runtime, downloading an Adoptium JRE when needed.
pub fn ensure_java_runtime<F>(
    http: &Http,
    paths: &Paths,
    required: u32,
    override_path: Option<&str>,
    emit: &F,
) -> Result<JavaInfo, String>
where
    F: Fn(InstallMsg) + Sync,
{
    if std::env::var("FERRUM_FORCE_JAVA").is_err() {
        if let Some(info) = detect_java(required, override_path) {
            return Ok(info);
        }
    }

    emit(InstallMsg::Phase(format!("Downloading Java {required}")));
    let os = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "x86_64") {
        "x64"
    } else if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86"
    };
    let url = format!(
        "https://api.adoptium.net/v3/assets/latest/{required}/hotspot?architecture={arch}&image_type=jre&os={os}&vendor=eclipse"
    );
    let assets: Vec<AdoptiumAsset> = http.get_json(&url)?;
    let asset = assets
        .into_iter()
        .next()
        .ok_or_else(|| format!("Adoptium has no JRE {required} for {os}/{arch}"))?;
    let package = asset.binary.package;
    let java_dir = paths.meta.join("java_versions");
    std::fs::create_dir_all(&java_dir).map_err(|e| format!("create Java dir: {e}"))?;
    let archive_path = java_dir.join(&package.name);
    let folder_name = package
        .name
        .trim_end_matches(".zip")
        .trim_end_matches(".tar.gz")
        .trim_end_matches(".tgz")
        .to_owned();
    let extract_dir = java_dir.join(&folder_name);

    if find_java_exe(&extract_dir).is_none() {
        if !file_ok(&archive_path, package.size) {
            let total = package.size;
            emit(InstallMsg::Progress { current: 0, total });
            http.download(
                &package.link,
                &archive_path,
                None,
                if total > 0 { Some(total) } else { None },
                &mut |current| {
                    let current = current.min(total.max(current));
                    emit(InstallMsg::Progress { current, total });
                },
            )?;
        }
        emit(InstallMsg::Phase("Extracting Java".to_owned()));
        if package.name.ends_with(".zip") {
            extract_zip(&archive_path, &extract_dir)?;
        } else {
            extract_tar_gz(&archive_path, &extract_dir)?;
        }
    }

    let exe = find_java_exe(&extract_dir).ok_or_else(|| {
        "Java archive extracted, but the java executable was not found".to_owned()
    })?;
    probe_java(&exe).ok_or_else(|| "Downloaded Java runtime could not be started".to_owned())
}

// ---------------------------------------------------------------------------
// Install entry point
// ---------------------------------------------------------------------------

pub fn install<F>(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    java_override: Option<&str>,
    emit: &F,
) -> Result<String, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let required = manifest_java_major(http, paths, &inst.mc)
        .unwrap_or_else(|| required_java(&inst.mc));
    emit(InstallMsg::Phase(format!("Preparing Java {required}+")));
    let java = ensure_java_runtime(http, paths, required, java_override, emit)?;

    if inst.loader == Loader::Horizon {
        return install_horizon(http, paths, inst, &java, emit);
    }

    ensure_vanilla(http, paths, &inst.mc, emit)?;

    let version_id = match inst.loader {
        Loader::Vanilla => inst.mc.clone(),
        Loader::Fabric => install_fabric(http, paths, inst, emit)?,
        Loader::Forge => install_forge(http, paths, inst, &java, false, emit)?,
        Loader::NeoForge => install_neoforge(http, paths, inst, &java, false, emit)?,
        Loader::Quilt => install_quilt(http, paths, inst, emit)?,
        Loader::Horizon => unreachable!(),
    };

    // Verify the merged version and that every classpath entry exists.
    let merged = merge_version(paths, &version_id)?;
    classpath(&merged, paths)?;

    ensure_version_client_jar(paths, &version_id, &inst.mc)?;

    let instance_dir = paths.instance_dir(inst);
    std::fs::create_dir_all(&instance_dir).map_err(|e| format!("create instance dir: {e}"))?;
    std::fs::create_dir_all(instance_dir.join("mods")).ok();
    std::fs::create_dir_all(instance_dir.join("saves")).ok();
    std::fs::write(paths.marker(inst), &version_id)
        .map_err(|e| format!("write install marker: {e}"))?;

    emit(InstallMsg::Phase("Installation complete".to_owned()));
    Ok(version_id)
}

/// Reinstalls the Minecraft dependencies of an instance and verifies every
/// dependency against its checksum, replacing missing or corrupted files.
pub fn reinstall<F>(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    java_override: Option<&str>,
    emit: &F,
) -> Result<String, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let required = manifest_java_major(http, paths, &inst.mc)
        .unwrap_or_else(|| required_java(&inst.mc));
    emit(InstallMsg::Phase(format!("Preparing Java {required}+")));
    let java = ensure_java_runtime(http, paths, required, java_override, emit)?;

    if inst.loader == Loader::Horizon {
        return install_horizon(http, paths, inst, &java, emit);
    }

    let vanilla = ensure_vanilla_repair(http, paths, &inst.mc, emit)?;

    let version_id = match inst.loader {
        Loader::Vanilla => inst.mc.clone(),
        Loader::Fabric => install_fabric(http, paths, inst, emit)?,
        Loader::Forge => install_forge(http, paths, inst, &java, true, emit)?,
        Loader::NeoForge => install_neoforge(http, paths, inst, &java, true, emit)?,
        Loader::Quilt => install_quilt(http, paths, inst, emit)?,
        Loader::Horizon => unreachable!(),
    };

    let merged = merge_version(paths, &version_id)?;
    verify_or_repair_tasks(
        http,
        library_tasks_from(&merged.libraries, &paths.libraries),
        "Verifying loader libraries",
        emit,
    )?;
    verify_merged_library_files(paths, &merged)?;
    classpath(&merged, paths)?;

    let expected_client_sha1 = vanilla
        .downloads
        .as_ref()
        .and_then(|d| d.client.as_ref())
        .and_then(|c| c.sha1.as_deref());
    verify_version_client_jar(paths, &version_id, &inst.mc, expected_client_sha1)?;

    let instance_dir = paths.instance_dir(inst);
    std::fs::create_dir_all(&instance_dir).map_err(|e| format!("create instance dir: {e}"))?;
    std::fs::create_dir_all(instance_dir.join("mods")).ok();
    std::fs::create_dir_all(instance_dir.join("saves")).ok();
    std::fs::write(paths.marker(inst), &version_id)
        .map_err(|e| format!("write install marker: {e}"))?;

    emit(InstallMsg::Phase("Reinstall complete".to_owned()));
    Ok(version_id)
}

// Checks libraries that have no downloadable URL (for example installer-built
// artifacts): they must at least exist on disk.
fn verify_merged_library_files(paths: &Paths, merged: &MergedVersion) -> Result<(), String> {
    for lib in &merged.libraries {
        if !rules_allow(&lib.rules) {
            continue;
        }
        let relative = if let Some(downloads) = &lib.downloads {
            match &downloads.artifact {
                Some(artifact) => artifact_path(artifact, lib),
                None => None,
            }
        } else if lib.url.is_some() {
            maven_path(&lib.name)
        } else {
            None
        };
        let Some(relative) = relative else {
            continue;
        };
        let Some(downloads) = &lib.downloads else {
            continue;
        };
        let Some(artifact) = &downloads.artifact else {
            continue;
        };
        if artifact_url(artifact, lib, &relative).is_some() {
            continue;
        }
        let path = paths
            .libraries
            .join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !path.is_file() {
            return Err(format!(
                "missing library {} — reinstall the instance",
                path.display()
            ));
        }
    }
    Ok(())
}

fn verify_version_client_jar(
    paths: &Paths,
    version_id: &str,
    mc: &str,
    expected_sha1: Option<&str>,
) -> Result<(), String> {
    let dest = paths
        .version_dir(version_id)
        .join(format!("{version_id}.jar"));
    if let Some(expected) = expected_sha1.filter(|sha1| !sha1.is_empty()) {
        let intact = dest.is_file()
            && file_sha1(&dest)
                .map(|got| got.eq_ignore_ascii_case(expected))
                .unwrap_or(false);
        if intact {
            return Ok(());
        }
        let _ = std::fs::remove_file(&dest);
    }
    ensure_version_client_jar(paths, version_id, mc)
}

// ---------------------------------------------------------------------------
// Horizon (Minecraft 26.3 rewritten in Rust)
// ---------------------------------------------------------------------------

pub const HORIZON_MC: &str = "26.3";
const HORIZON_ZIP_URL: &str =
    "https://github.com/horizon-rust/horizon/releases/download/nightly/horizon-windows-x64.zip";
const HORIZON_MARKER: &str = "horizon";

fn horizon_root(paths: &Paths) -> PathBuf {
    paths.meta.join("horizon")
}

fn horizon_game_dir(paths: &Paths) -> PathBuf {
    horizon_root(paths).join("horizon-windows-x64")
}

pub fn horizon_client_exe(paths: &Paths) -> PathBuf {
    horizon_game_dir(paths).join("horizon-client.exe")
}

pub fn horizon_prepared_dir(paths: &Paths) -> PathBuf {
    horizon_root(paths).join("prepared")
}

fn ensure_horizon_build<F>(http: &Http, paths: &Paths, emit: &F) -> Result<PathBuf, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let game = horizon_game_dir(paths);
    if game.join("horizon-client.exe").is_file() && game.join("horizon-prepare.exe").is_file() {
        return Ok(game);
    }
    let root = horizon_root(paths);
    std::fs::create_dir_all(&root).map_err(|e| format!("create Horizon dir: {e}"))?;
    let archive = root.join("horizon-windows-x64.zip");
    emit(InstallMsg::Phase("Downloading Horizon".to_owned()));
    let size = 79_890_647u64;
    http.download(HORIZON_ZIP_URL, &archive, None, None, &mut |current| {
        emit(InstallMsg::Progress {
            current: current.min(size),
            total: size,
        });
    })?;
    emit(InstallMsg::Phase("Extracting Horizon".to_owned()));
    extract_zip(&archive, &root)?;
    if !game.join("horizon-client.exe").is_file() {
        return Err("Horizon archive has no horizon-client.exe".to_owned());
    }
    let _ = std::fs::remove_file(&archive);
    Ok(game)
}

fn ensure_horizon_server_jar<F>(
    http: &Http,
    paths: &Paths,
    mc: &str,
    emit: &F,
) -> Result<PathBuf, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let version = load_or_fetch_version(http, paths, mc)?;
    let server = version
        .downloads
        .as_ref()
        .and_then(|d| d.server.as_ref())
        .ok_or_else(|| format!("Minecraft {mc} manifest has no server jar"))?;
    let dest = horizon_root(paths).join(format!("server-{mc}.jar"));
    let size = server.size.unwrap_or(0);
    if !file_ok(&dest, size) {
        let url = server
            .url
            .clone()
            .ok_or_else(|| "Minecraft server jar has no URL".to_owned())?;
        emit(InstallMsg::Phase("Downloading Minecraft server jar".to_owned()));
        let expected = if size > 0 { Some(size) } else { None };
        http.download(&url, &dest, server.sha1.as_deref(), expected, &mut |current| {
            emit(InstallMsg::Progress {
                current,
                total: size.max(current),
            });
        })?;
    }
    Ok(dest)
}

fn file_sha1(path: &Path) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Some(crate::net::hex(&hasher.finalize()))
}

fn horizon_lock_sha1(build: &Path) -> Option<String> {
    let text = std::fs::read_to_string(build.join("research-lock.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    value
        .get("minecraft")?
        .get("manifest_sha1")?
        .as_str()
        .map(str::to_owned)
}

struct HorizonInputs {
    version_json: PathBuf,
    client_jar: PathBuf,
    assets_dir: PathBuf,
}

fn ensure_horizon_assets_link(paths: &Paths) -> Result<PathBuf, String> {
    let assets = horizon_root(paths).join("assets");
    std::fs::create_dir_all(assets.join("indexes"))
        .map_err(|e| format!("create Horizon assets dir: {e}"))?;
    let link = assets.join("objects");
    if !link.exists() {
        let status = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(&link)
            .arg(paths.assets.join("objects"))
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map_err(|e| format!("link Horizon asset store: {e}"))?;
        if !status.success() {
            return Err("Could not link Horizon's asset store".to_owned());
        }
    }
    Ok(assets)
}

fn ensure_horizon_inputs<F>(
    http: &Http,
    paths: &Paths,
    build: &Path,
    mc: &str,
    emit: &F,
) -> Result<HorizonInputs, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let sha1 = horizon_lock_sha1(build).ok_or_else(|| {
        "Horizon build has no pinned Minecraft manifest in research-lock.json".to_owned()
    })?;
    let root = horizon_root(paths);
    std::fs::create_dir_all(&root).map_err(|e| format!("create Horizon dir: {e}"))?;
    let version_json = root.join(format!("{mc}-pinned.json"));
    if file_sha1(&version_json).as_deref() != Some(sha1.as_str()) {
        emit(InstallMsg::Phase("Downloading pinned Minecraft manifest".to_owned()));
        let url = format!("https://piston-meta.mojang.com/v1/packages/{sha1}/{mc}.json");
        http.download(&url, &version_json, Some(&sha1), None, &mut |_| {})?;
    }
    let text = std::fs::read_to_string(&version_json)
        .map_err(|e| format!("read pinned manifest: {e}"))?;
    let version: VersionJson = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("pinned manifest JSON: {e}"))?;

    let client_jar = if version
        .downloads
        .as_ref()
        .and_then(|d| d.client.as_ref())
        .and_then(|c| c.sha1.as_deref())
        .map(|want| file_sha1(&paths.client_jar(mc)).as_deref() == Some(want))
        .unwrap_or(false)
    {
        paths.client_jar(mc)
    } else {
        let client = version
            .downloads
            .as_ref()
            .and_then(|d| d.client.as_ref())
            .ok_or_else(|| "Pinned Minecraft manifest has no client jar".to_owned())?;
        let dest = root.join(format!("{mc}-client.jar"));
        let size = client.size.unwrap_or(0);
        if !file_ok(&dest, size) {
            let url = client
                .url
                .clone()
                .ok_or_else(|| "Pinned client jar has no URL".to_owned())?;
            emit(InstallMsg::Phase("Downloading pinned Minecraft client".to_owned()));
            http.download(&url, &dest, client.sha1.as_deref(), None, &mut |_| {})?;
        }
        dest
    };

    let assets_dir = ensure_horizon_assets_link(paths)?;
    let index_meta = version
        .asset_index
        .clone()
        .ok_or_else(|| "Pinned manifest has no asset index".to_owned())?;
    let index_path = assets_dir.join("indexes").join(format!("{}.json", index_meta.id));
    if !file_ok(&index_path, index_meta.size.unwrap_or(0)) {
        let url = index_meta
            .url
            .clone()
            .ok_or_else(|| "Pinned asset index has no URL".to_owned())?;
        emit(InstallMsg::Phase("Downloading pinned asset index".to_owned()));
        http.download(&url, &index_path, index_meta.sha1.as_deref(), None, &mut |_| {})?;
    }
    let index_text =
        std::fs::read_to_string(&index_path).map_err(|e| format!("read asset index: {e}"))?;
    let index: AssetIndexFile =
        serde_json::from_str(&index_text).map_err(|e| format!("asset index JSON: {e}"))?;
    download_tasks(http, asset_tasks(paths, &index), "Downloading assets", emit)?;
    download_tasks(
        http,
        library_tasks_at(&version, &paths.libraries),
        "Downloading Horizon libraries",
        emit,
    )?;

    Ok(HorizonInputs {
        version_json,
        client_jar,
        assets_dir,
    })
}

fn install_horizon<F>(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    java: &JavaInfo,
    emit: &F,
) -> Result<String, String>
where
    F: Fn(InstallMsg) + Sync,
{
    let game = ensure_horizon_build(http, paths, emit)?;
    let inputs = ensure_horizon_inputs(http, paths, &game, &inst.mc, emit)?;
    let server_jar = ensure_horizon_server_jar(http, paths, &inst.mc, emit)?;
    let prepared = horizon_prepared_dir(paths);
    let prepare_exe = game.join("horizon-prepare.exe");

    let mut check = Command::new(&prepare_exe);
    check
        .arg("--check")
        .arg("--output")
        .arg(&prepared)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::win::hide_console(&mut check);
    let already_prepared = check.status().map(|status| status.success()).unwrap_or(false);

    if !already_prepared {
    let mut command = Command::new(&prepare_exe);
    command
        .arg("--prepare")
        .arg("--output")
        .arg(&prepared)
        .arg("--complete")
        .arg("--progress")
        .arg("json")
        .arg("--version-json")
        .arg(&inputs.version_json)
        .arg("--client-jar")
        .arg(&inputs.client_jar)
        .arg("--libraries-dir")
        .arg(&paths.libraries)
        .arg("--assets-dir")
        .arg(&inputs.assets_dir)
        .arg("--server-jar")
        .arg(&server_jar);
    if let Some(home) = java.path.parent().and_then(Path::parent) {
        command.arg("--java-home").arg(home);
    }
    command
        .current_dir(&game)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::win::hide_console(&mut command);

    emit(InstallMsg::Phase("Preparing Horizon resources".to_owned()));
    let mut child = command
        .spawn()
        .map_err(|e| format!("start horizon-prepare: {e}"))?;
    let stderr = child.stderr.take();
    let stderr_reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(stderr) = stderr {
            let _ = BufReader::new(stderr).read_to_string(&mut text);
        }
        text
    });
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            let Ok(value) = serde_json::from_str::<serde_json::Value>(&line) else {
                continue;
            };
            if let Some(fraction) = value.get("fraction").and_then(|f| f.as_f64()) {
                emit(InstallMsg::Progress {
                    current: (fraction.clamp(0.0, 1.0) * 1000.0) as u64,
                    total: 1000,
                });
            }
        }
    }
    let status = child
        .wait()
        .map_err(|e| format!("wait for horizon-prepare: {e}"))?;
    let stderr_text = stderr_reader.join().unwrap_or_default();
    if !status.success() {
        let detail = stderr_text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .last()
            .unwrap_or("horizon-prepare failed");
        return Err(format!("Horizon prepare failed: {detail}"));
    }
    }

    let instance_dir = paths.instance_dir(inst);
    std::fs::create_dir_all(&instance_dir).map_err(|e| format!("create instance dir: {e}"))?;
    std::fs::create_dir_all(instance_dir.join("saves")).ok();
    std::fs::create_dir_all(instance_dir.join("resourcepacks")).ok();
    std::fs::write(paths.marker(inst), HORIZON_MARKER)
        .map_err(|e| format!("write install marker: {e}"))?;
    emit(InstallMsg::Phase("Installation complete".to_owned()));
    Ok(HORIZON_MARKER.to_owned())
}

pub fn launch_horizon(
    inst: &Instance,
    paths: &Paths,
    extra_game_args: &[String],
) -> Result<Child, String> {
    let exe = horizon_client_exe(paths);
    if !exe.is_file() {
        return Err("Horizon is not installed yet".to_owned());
    }
    let instance_dir = paths.instance_dir(inst);
    std::fs::create_dir_all(&instance_dir).map_err(|e| format!("create instance dir: {e}"))?;
    let mut command = Command::new(&exe);
    command
        .arg("--resources")
        .arg(horizon_prepared_dir(paths))
        .arg("--game-dir")
        .arg(&instance_dir)
        .arg("--home")
        .arg(&instance_dir)
        .arg("--developer-single-player");
    if let Some([width, height]) = inst.resolution {
        if width >= 320 && height >= 240 {
            command.arg("--width").arg(width.to_string());
            command.arg("--height").arg(height.to_string());
        }
    }
    if inst.fullscreen == Some(true) {
        command.arg("--fullscreen");
    }
    for arg in extra_game_args {
        command.arg(arg);
    }
    command
        .current_dir(&instance_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::win::hide_console(&mut command);
    command
        .spawn()
        .map_err(|e| format!("start Horizon: {e}"))
}

pub fn installed_version(inst: &Instance, paths: &Paths) -> Option<String> {    let text = std::fs::read_to_string(paths.marker(inst)).ok()?;
    let id = text.trim().to_owned();
    if id.is_empty() {
        None
    } else {
        Some(id)
    }
}

pub fn is_installed(inst: &Instance, paths: &Paths) -> bool {
    let Some(id) = installed_version(inst, paths) else {
        return false;
    };
    if inst.loader == Loader::Horizon {
        return id == HORIZON_MARKER
            && horizon_client_exe(paths).is_file()
            && horizon_prepared_dir(paths).is_dir();
    }
    paths.version_json(&id).exists() && paths.client_jar(&inst.mc).exists()
}

// ---------------------------------------------------------------------------
// Launch
// ---------------------------------------------------------------------------

fn ensure_version_client_jar(paths: &Paths, version_id: &str, mc: &str) -> Result<(), String> {
    let dest = paths
        .version_dir(version_id)
        .join(format!("{version_id}.jar"));
    if dest.exists() {
        return Ok(());
    }
    let source = paths.client_jar(mc);
    if !source.exists() {
        return Err(format!(
            "missing vanilla client jar {} — reinstall the instance",
            source.display()
        ));
    }
    std::fs::create_dir_all(paths.version_dir(version_id))
        .map_err(|e| format!("create version dir: {e}"))?;
    std::fs::copy(&source, &dest).map_err(|e| {
        format!(
            "copy client jar {} -> {}: {e}",
            source.display(),
            dest.display()
        )
    })?;
    Ok(())
}

fn classpath(merged: &MergedVersion, paths: &Paths) -> Result<Vec<PathBuf>, String> {
    let mut entries: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();
    for lib in &merged.libraries {
        if !rules_allow(&lib.rules) {
            continue;
        }
        if lib.include_in_classpath == Some(false) {
            continue;
        }
        let relative = if let Some(downloads) = &lib.downloads {
            match &downloads.artifact {
                Some(artifact) => artifact_path(artifact, lib),
                None => None,
            }
        } else if lib.url.is_some() {
            // Fabric-style maven library (no expanded downloads object).
            maven_path(&lib.name)
        } else {
            None
        };
        let Some(relative) = relative else {
            continue;
        };
        let path = paths
            .libraries
            .join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !seen.insert(path.clone()) {
            continue;
        }
        if !path.exists() {
            return Err(format!(
                "missing library {} — reinstall the instance",
                path.display()
            ));
        }
        entries.push(path);
    }
    let version_client = paths
        .version_dir(&merged.id)
        .join(format!("{}.jar", merged.id));
    let client = if version_client.exists() {
        version_client
    } else {
        paths.client_jar(&merged.root_mc)
    };
    if !client.exists() {
        return Err(format!(
            "missing Minecraft client jar {} — reinstall the instance",
            client.display()
        ));
    }
    entries.push(client);
    Ok(entries)
}

fn extract_natives(merged: &MergedVersion, paths: &Paths) -> Result<PathBuf, String> {
    let dir = paths.natives_dir(&merged.id);
    std::fs::create_dir_all(&dir).map_err(|e| format!("create natives dir: {e}"))?;
    for lib in &merged.libraries {
        if !rules_allow(&lib.rules) {
            continue;
        }
        let Some(downloads) = &lib.downloads else {
            continue;
        };
        let Some(key) = native_key(lib) else {
            continue;
        };
        let Some(artifact) = downloads.classifiers.as_ref().and_then(|c| c.get(&key)) else {
            continue;
        };
        let Some(relative) = artifact_path(artifact, lib) else {
            continue;
        };
        let jar_path = paths
            .libraries
            .join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
        if !jar_path.is_file() {
            continue;
        }
        let file = std::fs::File::open(&jar_path)
            .map_err(|e| format!("open native jar {}: {e}", jar_path.display()))?;
        let mut archive = zip::ZipArchive::new(file)
            .map_err(|e| format!("read native jar {}: {e}", jar_path.display()))?;
        for i in 0..archive.len() {
            let mut entry = match archive.by_index(i) {
                Ok(entry) => entry,
                Err(_) => continue,
            };
            if entry.is_dir() {
                continue;
            }
            let Some(name) = entry.enclosed_name() else {
                continue;
            };
            let out_path = dir.join(name);
            if let Some(parent) = out_path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut out = std::fs::File::create(&out_path)
                .map_err(|e| format!("create {}: {e}", out_path.display()))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| format!("extract {}: {e}", out_path.display()))?;
        }
    }
    Ok(dir)
}

struct LaunchContext {
    account: String,
    uuid: String,
    game_dir: PathBuf,
    assets_dir: PathBuf,
    assets_index: String,
    natives_dir: PathBuf,
    classpath: String,
    launcher_name: String,
    launcher_version: String,
    version_name: String,
    version_type: String,
    library_dir: PathBuf,
    log_config: Option<PathBuf>,
}

fn replace_placeholders(text: &str, ctx: &LaunchContext) -> String {
    let log_config = ctx
        .log_config
        .as_ref()
        .map(|p| p.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut out = text.to_owned();
    for (key, value) in [
        ("${auth_player_name}", ctx.account.as_str()),
        ("${version_name}", ctx.version_name.as_str()),
        ("${game_directory}", ctx.game_dir.to_string_lossy().as_ref()),
        ("${assets_root}", ctx.assets_dir.to_string_lossy().as_ref()),
        ("${assets_index_name}", ctx.assets_index.as_str()),
        ("${auth_uuid}", ctx.uuid.as_str()),
        ("${auth_access_token}", "0"),
        ("${clientid}", ""),
        ("${auth_xuid}", ""),
        ("${user_type}", "legacy"),
        ("${version_type}", ctx.version_type.as_str()),
        (
            "${natives_directory}",
            ctx.natives_dir.to_string_lossy().as_ref(),
        ),
        ("${launcher_name}", ctx.launcher_name.as_str()),
        ("${launcher_version}", ctx.launcher_version.as_str()),
        ("${classpath}", ctx.classpath.as_str()),
        ("${classpath_separator}", ";"),
        (
            "${library_directory}",
            ctx.library_dir.to_string_lossy().as_ref(),
        ),
        ("${resolution_width}", "854"),
        ("${resolution_height}", "480"),
        ("${quickPlayPath}", ""),
        ("${quickPlaySingleplayer}", ""),
        ("${quickPlayMultiplayer}", ""),
        ("${quickPlayRealms}", ""),
        ("${path}", log_config.as_str()),
    ] {
        out = out.replace(key, value);
    }
    out
}

fn flatten_args(args: &[Argument], out: &mut Vec<String>) {
    for arg in args {
        match arg {
            Argument::Plain(value) => out.push(value.clone()),
            Argument::Conditional { rules, value } => {
                if rules_allow(rules) {
                    match value {
                        ArgValue::One(value) => out.push(value.clone()),
                        ArgValue::Many(values) => out.extend(values.iter().cloned()),
                    }
                }
            }
        }
    }
}

pub fn build_launch_command(
    inst: &Instance,
    paths: &Paths,
    account: &str,
    memory_mb: u32,
    java: &JavaInfo,
    extra_game_args: &[String],
) -> Result<Command, String> {
    let version_id =
        installed_version(inst, paths).ok_or_else(|| "Instance is not installed yet".to_owned())?;
    ensure_version_client_jar(paths, &version_id, &inst.mc)?;
    let merged = merge_version(paths, &version_id)?;
    let cp = classpath(&merged, paths)?;
    let natives = extract_natives(&merged, paths)?;
    let classpath_str = cp
        .iter()
        .map(|p| p.to_string_lossy().to_string())
        .collect::<Vec<_>>()
        .join(";");

    let game_dir = paths.instance_dir(inst);
    std::fs::create_dir_all(&game_dir).map_err(|e| format!("create game dir: {e}"))?;
    std::fs::create_dir_all(game_dir.join("logs")).ok();

    let log_config = merged
        .logging
        .as_ref()
        .and_then(|l| l.client.as_ref())
        .and_then(|c| {
            let p = paths.log_config(&c.file.id);
            if p.exists() {
                Some(p)
            } else {
                None
            }
        });

    let ctx = LaunchContext {
        account: account.to_owned(),
        uuid: offline_uuid(account),
        game_dir: game_dir.clone(),
        assets_dir: paths.assets.clone(),
        assets_index: merged.assets_id.clone(),
        natives_dir: natives,
        classpath: classpath_str,
        launcher_name: "FerrumLauncher".to_owned(),
        launcher_version: env!("CARGO_PKG_VERSION").to_owned(),
        version_name: merged.id.clone(),
        version_type: if merged.version_type.is_empty() {
            "release".to_owned()
        } else {
            merged.version_type.clone()
        },
        library_dir: paths.libraries.clone(),
        log_config,
    };

    let memory_mb = inst.memory_mb.unwrap_or(memory_mb).max(1024);
    let mut jvm: Vec<String> = Vec::new();
    jvm.push(format!("-Xmx{}M", memory_mb));
    jvm.push(format!("-Xms{}M", (memory_mb / 2).clamp(512, 2048)));
    flatten_args(&merged.jvm, &mut jvm);
    if let Some(extra) = &inst.jvm_args {
        jvm.extend(split_args(extra));
    }
    if !inst.disable_logs {
        if let Some(logging) = &merged.logging {
            if let Some(client) = &logging.client {
                if !client.argument.is_empty() {
                    jvm.push(replace_placeholders(&client.argument, &ctx));
                }
            }
        }
    }
    jvm.push(format!("-Dminecraft.launcher.brand={}", ctx.launcher_name));
    jvm.push(format!(
        "-Dminecraft.launcher.version={}",
        ctx.launcher_version
    ));

    let mut game: Vec<String> = Vec::new();
    if !merged.game.is_empty() {
        flatten_args(&merged.game, &mut game);
    } else if let Some(args) = &merged.minecraft_arguments {
        game.extend(args.split_whitespace().map(str::to_owned));
    }
    if let Some(extra) = &inst.game_args {
        game.extend(split_args(extra));
    }
    game.extend(extra_game_args.iter().cloned());
    if let Some([width, height]) = inst.resolution {
        if width >= 320 && height >= 240 {
            game.push("--width".to_owned());
            game.push(width.to_string());
            game.push("--height".to_owned());
            game.push(height.to_string());
        }
    }
    if inst.fullscreen == Some(true) {
        game.push("--fullscreen".to_owned());
    }

    let mut cmd = Command::new(&java.path);
    for arg in jvm {
        cmd.arg(replace_placeholders(&arg, &ctx));
    }
    cmd.arg(merged.main_class);
    for arg in game {
        cmd.arg(replace_placeholders(&arg, &ctx));
    }
    cmd.current_dir(&game_dir);
    Ok(cmd)
}

pub fn launch(
    inst: &Instance,
    paths: &Paths,
    account: &str,
    memory_mb: u32,
    java_override: Option<&str>,
) -> Result<Child, String> {
    launch_with_args(inst, paths, account, memory_mb, java_override, &[])
}

pub fn launch_with_args(
    inst: &Instance,
    paths: &Paths,
    account: &str,
    memory_mb: u32,
    java_override: Option<&str>,
    extra_game_args: &[String],
) -> Result<Child, String> {
    let required = installed_java_major(paths, &inst.mc)
        .unwrap_or_else(|| required_java(&inst.mc));
    let java_override = inst.java_path.as_deref().or(java_override);
    let java = detect_java(required, java_override).ok_or_else(|| {
        format!("Java {required}+ not found. Install Java or set the path in Settings.")
    })?;
    launch_with_java(inst, paths, account, memory_mb, &java, extra_game_args)
}

pub fn launch_with_java(
    inst: &Instance,
    paths: &Paths,
    account: &str,
    memory_mb: u32,
    java: &JavaInfo,
    extra_game_args: &[String],
) -> Result<Child, String> {
    if let Some(hook) = inst
        .hook_pre_launch
        .as_deref()
        .map(str::trim)
        .filter(|hook| !hook.is_empty())
    {
        let status = shell_command(hook)
            .current_dir(paths.instance_dir(inst))
            .status()
            .map_err(|e| format!("pre-launch hook: {e}"))?;
        if !status.success() {
            return Err(format!("pre-launch hook failed: {status}"));
        }
    }

    let mut cmd = build_launch_command(inst, paths, account, memory_mb, &java, extra_game_args)?;

    if let Some(wrapper) = inst
        .hook_wrapper
        .as_deref()
        .map(str::trim)
        .filter(|wrapper| !wrapper.is_empty())
    {
        let parts = split_args(wrapper);
        if let Some(program) = parts.first() {
            let mut wrapped = Command::new(program);
            wrapped.args(&parts[1..]);
            wrapped.arg(cmd.get_program());
            wrapped.args(cmd.get_args());
            wrapped.current_dir(paths.instance_dir(inst));
            cmd = wrapped;
        }
    }
    if let Some(env) = &inst.env_vars {
        for line in env.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some((key, value)) = line.split_once('=') {
                if !key.trim().is_empty() {
                    cmd.env(key.trim(), value.trim());
                }
            }
        }
    }

    if inst.disable_logs {
        cmd.stdout(Stdio::null());
        cmd.stderr(Stdio::null());
    } else {
        let log_dir = paths.instance_logs(inst);
        std::fs::create_dir_all(&log_dir).map_err(|e| format!("create logs dir: {e}"))?;
        let log_path = log_dir.join("ferrum-launch.log");
        let log = std::fs::File::create(&log_path)
            .map_err(|e| format!("create {}: {e}", log_path.display()))?;
        let err = log
            .try_clone()
            .map_err(|e| format!("clone log file: {e}"))?;
        cmd.stdout(Stdio::from(log));
        cmd.stderr(Stdio::from(err));
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    cmd.spawn().map_err(|e| format!("start Minecraft: {e}"))
}

fn split_args(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in input.chars() {
        if escaped {
            current.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            continue;
        }
        if let Some(q) = quote {
            if ch == q {
                quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        } else if ch.is_whitespace() {
            if !current.is_empty() {
                args.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        args.push(current);
    }
    args
}

fn shell_command(command: &str) -> Command {
    #[cfg(windows)]
    {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", command]);
        crate::win::hide_console(&mut cmd);
        cmd
    }
    #[cfg(not(windows))]
    {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", command]);
        cmd
    }
}

pub fn run_post_exit_hook(inst: &Instance, paths: &Paths) {
    if let Some(hook) = inst
        .hook_post_exit
        .as_deref()
        .map(str::trim)
        .filter(|hook| !hook.is_empty())
    {
        let _ = shell_command(hook)
            .current_dir(paths.instance_dir(inst))
            .spawn();
    }
}

// ---------------------------------------------------------------------------
// Misc helpers used by the UI
// ---------------------------------------------------------------------------

pub fn scan_mods(inst: &Instance, paths: &Paths) -> Vec<(String, bool)> {
    let dir = paths.instance_dir(inst).join("mods");
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            if name.ends_with(".jar.disabled") {
                out.push((name.trim_end_matches(".disabled").to_owned(), false));
            } else if name.ends_with(".jar") {
                out.push((name, true));
            }
        }
    }
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    out
}


pub fn tail_log(inst: &Instance, paths: &Paths, max_lines: usize) -> String {
    let path = paths.instance_dir(inst).join("logs").join("latest.log");
    let Ok(file) = std::fs::File::open(&path) else {
        return "No log file yet. Launch the game first.".to_owned();
    };
    let reader = BufReader::new(file);
    let mut lines: Vec<String> = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        lines.push(line);
        if lines.len() > max_lines {
            lines.remove(0);
        }
    }
    lines.join("\n")
}

pub fn log_len(inst: &Instance, paths: &Paths) -> Option<u64> {
    let path = paths.instance_dir(inst).join("logs").join("latest.log");
    std::fs::metadata(path).ok().map(|meta| meta.len())
}

pub fn tail_log_from(
    inst: &Instance,
    paths: &Paths,
    max_lines: usize,
    from: u64,
) -> String {
    let path = paths.instance_dir(inst).join("logs").join("latest.log");
    let Ok(mut file) = std::fs::File::open(&path) else {
        return "No log file yet. Launch the game first.".to_owned();
    };
    let len = file.metadata().map(|meta| meta.len()).unwrap_or(0);
    let start = if len < from { 0 } else { from };
    if start > 0 && file.seek(SeekFrom::Start(start)).is_err() {
        return String::new();
    }
    let reader = BufReader::new(file);
    let mut lines: Vec<String> = Vec::new();
    for line in reader.lines().map_while(Result::ok) {
        lines.push(line);
        if lines.len() > max_lines {
            lines.remove(0);
        }
    }
    lines.join("\n")
}

pub fn world_list(inst: &Instance, paths: &Paths) -> Vec<String> {
    let dir = paths.instance_dir(inst).join("saves");
    let mut out = Vec::new();
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            if entry.path().is_dir() {
                out.push(entry.file_name().to_string_lossy().to_string());
            }
        }
    }
    out.sort();
    out
}




// Suppress unused import warning for Read used by zip copy signature.
#[allow(unused)]
fn _use_read<R: Read>(_r: R) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repair_detects_corrupted_files_by_sha1() {
        let dir = std::env::temp_dir().join(format!("ferrum-repair-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("lib.jar");
        std::fs::write(&file, b"intact payload").unwrap();
        let good = file_sha1(&file).unwrap();
        let task = DlTask {
            url: String::new(),
            dest: file.clone(),
            sha1: Some(good.clone()),
            size: b"intact payload".len() as u64,
        };
        assert!(task_intact(&task));
        std::fs::write(&file, b"corrupted!!!!!").unwrap();
        assert!(!task_intact(&task));
        std::fs::write(&file, b"intact payload").unwrap();
        assert!(task_intact(&task));
        let wrong = DlTask {
            sha1: Some("0000000000000000000000000000000000000000".to_owned()),
            ..task.clone()
        };
        assert!(!task_intact(&wrong));
        std::fs::remove_file(&file).unwrap();
        assert!(!task_intact(&task));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
