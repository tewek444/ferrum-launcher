
use crate::model::{Instance, Loader, Paths};
use crate::net::Http;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};

const API: &str = "https://api.modrinth.com/v2";

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SearchHit {
    pub project_id: String,
    #[serde(default)]
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub follows: u64,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub versions: Vec<String>,
    #[serde(default)]
    pub date_modified: String,
    #[serde(default)]
    pub client_side: String,
    #[serde(default)]
    pub server_side: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct SearchResponse {
    #[serde(default)]
    pub hits: Vec<SearchHit>,
    #[serde(default)]
    pub total_hits: u32,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Version {
    pub id: String,
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub author_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub version_number: String,
    #[serde(default)]
    pub version_type: String,
    #[serde(default)]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub files: Vec<VersionFile>,
    #[serde(default)]
    pub dependencies: Vec<Dependency>,
    #[serde(default)]
    pub date_published: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub changelog: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct VersionFile {
    pub url: String,
    pub filename: String,
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub hashes: Hashes,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Hashes {
    #[serde(default)]
    pub sha1: Option<String>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Dependency {
    #[serde(default)]
    pub version_id: Option<String>,
    #[serde(default)]
    pub project_id: Option<String>,
    #[serde(default)]
    pub dependency_type: String,
}

#[derive(Deserialize, Clone, Debug)]
struct User {
    #[serde(default)]
    username: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct License {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct GalleryImage {
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub featured: bool,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
pub struct Project {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub project_type: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub followers: u64,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub published: String,
    #[serde(default)]
    pub license: Option<License>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub issues_url: Option<String>,
    #[serde(default)]
    pub wiki_url: Option<String>,
    #[serde(default)]
    pub discord_url: Option<String>,
    #[serde(default)]
    pub gallery: Vec<GalleryImage>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ContentEntry {
    pub project_id: String,
    pub version_id: String,
    pub project_type: String,
    pub title: String,
    #[serde(default)]
    pub author: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub icon_local: Option<String>,
    #[serde(default)]
    pub version_number: String,
    pub file_name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub meta_checked: bool,
    #[serde(default)]
    pub meta_version: u32,
}

fn default_true() -> bool {
    true
}

pub fn modrinth_loader(loader: Loader) -> Option<&'static str> {
    match loader {
        Loader::Vanilla => None,
        Loader::Forge => Some("forge"),
        Loader::NeoForge => Some("neoforge"),
        Loader::Fabric => Some("fabric"),
        Loader::Quilt => Some("quilt"),
        Loader::Horizon => None,
    }
}

pub fn content_dir(project_type: &str) -> &'static str {
    match project_type {
        "resourcepack" => "resourcepacks",
        "shader" => "shaderpacks",
        "datapack" => "datapacks",
        _ => "mods",
    }
}

/// Decide where a file dropped onto the content table should be copied.
/// Returns the target folder relative to the instance directory.
pub fn classify_dropped_file(path: &Path) -> Option<&'static str> {
    let file_name = path.file_name()?.to_string_lossy().to_lowercase();
    let ext = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "jar" | "hmod" => Some("mods"),
        "litematic" | "schem" | "schematic" | "nbt" => Some("schematics"),
        "zip" => {
            let mut has_shaders = false;
            let mut has_assets = false;
            let mut has_data = false;
            let mut has_pack_meta = false;
            if let Ok(file) = std::fs::File::open(path) {
                if let Ok(mut archive) = zip::ZipArchive::new(file) {
                    for index in 0..archive.len().min(600) {
                        let Ok(entry) = archive.by_index(index) else {
                            continue;
                        };
                        let name = entry.name().trim_start_matches("./").to_lowercase();
                        if name.starts_with("shaders/")
                            || name == "shaders"
                            || name.contains("/shaders/")
                        {
                            has_shaders = true;
                        } else if name.starts_with("assets/") {
                            has_assets = true;
                        } else if name.starts_with("data/") {
                            has_data = true;
                        } else if name == "pack.mcmeta" || name.ends_with("/pack.mcmeta") {
                            has_pack_meta = true;
                        }
                    }
                }
            }
            if has_shaders {
                Some("shaderpacks")
            } else if has_data && !has_assets {
                Some("datapacks")
            } else if has_assets || has_pack_meta {
                Some("resourcepacks")
            } else if file_name.ends_with(".zip") {
                Some("resourcepacks")
            } else {
                None
            }
        }
        _ => None,
    }
}

pub fn entries_path(paths: &Paths, inst: &Instance) -> PathBuf {
    paths.instance_dir(inst).join(".ferrum-content.json")
}

/// Make sure every file in the instance content folders has an entry with a
/// readable name/author. Existing Modrinth/CurseForge metadata is preserved.
pub fn ensure_content_entries(paths: &Paths, inst: &Instance) -> Vec<ContentEntry> {
    let instance_dir = paths.instance_dir(inst);
    let mut entries = read_entries(paths, inst);
    let mut changed = false;
    let horizon = inst.loader.is_horizon();
    let horizon_enabled = if horizon {
        crate::horizon_mods::enabled_ids(&instance_dir)
    } else {
        Default::default()
    };

    let folders: &[(&str, &str)] = if horizon {
        &[
            ("mod", "horizon-mods"),
            ("resourcepack", "resourcepacks"),
            ("shader", "shaderpacks"),
        ]
    } else {
        &[
            ("mod", "mods"),
            ("resourcepack", "resourcepacks"),
            ("shader", "shaderpacks"),
            ("datapack", "datapacks"),
        ]
    };

    for (project_type, folder) in folders.iter().copied() {
        let directory = instance_dir.join(folder);
        let Ok(read) = std::fs::read_dir(&directory) else {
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
                (raw_name.clone(), true)
            };
            if !content_file_allowed(project_type, &file_name) {
                continue;
            }
            let horizon_id = if horizon {
                std::path::Path::new(&file_name)
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().to_string())
                    .and_then(|stem| stem.split('-').next().map(str::to_owned))
                    .filter(|id| !id.is_empty())
            } else {
                None
            };
            let enabled = match &horizon_id {
                Some(id) => horizon_enabled.contains(id),
                None => enabled,
            };
            let project_id = match &horizon_id {
                Some(id) => format!("hz:{id}"),
                None => format!("local:{file_name}"),
            };
            if let Some(entry) = entries
                .iter_mut()
                .find(|entry| entry.file_name == file_name)
            {
                if horizon && entry.project_id != project_id {
                    entry.project_id = project_id;
                    changed = true;
                }
                if entry.enabled != enabled {
                    entry.enabled = enabled;
                    changed = true;
                }
                if entry.title.is_empty() {
                    entry.title = display_name_from_file(&file_name);
                    changed = true;
                }
            } else {
                entries.push(ContentEntry {
                    project_id,
                    version_id: String::new(),
                    project_type: project_type.to_owned(),
                    title: display_name_from_file(&file_name),
                    author: String::new(),
                    icon_url: None,
                    icon_local: None,
                    version_number: String::new(),
                    file_name,
                    enabled,
                    meta_checked: false,
                    meta_version: 0,
                });
                changed = true;
            }
        }
    }

    let before = entries.len();
    entries.retain(|entry| {
        if !content_file_allowed(&entry.project_type, &entry.file_name) {
            return false;
        }
        let folder = if horizon && entry.project_type == "mod" {
            "horizon-mods"
        } else {
            content_dir(&entry.project_type)
        };
        let directory = instance_dir.join(folder);
        directory.join(&entry.file_name).exists()
            || directory
                .join(format!("{}.disabled", entry.file_name))
                .exists()
    });
    if entries.len() != before {
        changed = true;
    }

    if changed {
        let _ = write_entries(paths, inst, &entries);
    }
    entries
}

/// Extract image URLs from markdown or simple HTML bodies so they can be
/// downloaded and shown inline on the project page.
pub fn markdown_image_urls(source: &str) -> Vec<String> {
    let mut urls: Vec<String> = Vec::new();
    let mut push = |raw: &str, urls: &mut Vec<String>| {
        let url = raw
            .trim()
            .trim_matches('"')
            .trim_matches('\'')
            .replace("&amp;", "&");
        if (url.starts_with("http://") || url.starts_with("https://"))
            && !urls.iter().any(|existing| existing == &url)
        {
            urls.push(url);
        }
    };
    let bytes = source.as_bytes();
    let mut i = 0usize;
    while i + 1 < bytes.len() {
        if bytes[i] == b'!' && bytes[i + 1] == b'[' {
            if let Some(close) = source[i + 2..].find(']') {
                let after = i + 2 + close + 1;
                if source[after..].starts_with('(') {
                    if let Some(end) = source[after + 1..].find(')') {
                        let inner = &source[after + 1..after + 1 + end];
                        let url = inner.split_whitespace().next().unwrap_or("");
                        push(url, &mut urls);
                        i = after + 1 + end + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    let lower = source.to_lowercase();
    let mut search = 0usize;
    while search < lower.len() {
        let Some(pos) = lower[search..].find("<img") else {
            break;
        };
        let start = search + pos;
        let end = lower[start..]
            .find('>')
            .map(|offset| start + offset)
            .unwrap_or(source.len());
        let tag = &source[start..end];
        if let Some(src) = html_attr(tag, "data-src").or_else(|| html_attr(tag, "src")) {
            push(&src, &mut urls);
        }
        search = (end + 1).min(lower.len());
    }
    urls
}

pub fn html_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_lowercase();
    let needle = format!("{}=", name.to_lowercase());
    let mut search = 0usize;
    while let Some(pos) = lower[search..].find(&needle) {
        let abs = search + pos;
        let boundary_ok = abs == 0
            || matches!(
                lower.as_bytes()[abs - 1],
                b' ' | b'\t' | b'\n' | b'\r'
            );
        if boundary_ok {
            let rest = tag[abs + needle.len()..].trim_start();
            let quote = rest.chars().next()?;
            let value = if quote == '"' || quote == '\'' {
                rest[1..].split(quote).next().unwrap_or("")
            } else {
                rest.split_whitespace().next().unwrap_or("")
            };
            return Some(value.replace("&amp;", "&"));
        }
        search = abs + needle.len();
        if search >= lower.len() {
            break;
        }
    }
    None
}

/// Runs in a background thread: reads AstralRinth metadata and mod jars,
/// updates the entries file and lets the UI pick it up on the next repaint.
pub fn enrich_content_entries(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    mut entries: Vec<ContentEntry>,
) -> Vec<ContentEntry> {
    let instance_dir = paths.instance_dir(inst);
    let icon_dir = instance_dir.join(".ferrum-icons");
    for entry in entries
        .iter_mut()
        .filter(|entry| !entry.meta_checked || entry.meta_version < 3)
    {
        let directory = instance_dir.join(content_dir(&entry.project_type));
        let path = if directory.join(&entry.file_name).exists() {
            directory.join(&entry.file_name)
        } else {
            directory.join(format!("{}.disabled", entry.file_name))
        };
        if !path.exists() {
            continue;
        }
        let meta = crate::content_meta::read_content_meta(&path, &icon_dir);
        let placeholder = entry.title.is_empty()
            || entry.project_id.starts_with("local:")
            || entry.title == display_name_from_file(&entry.file_name);
        if placeholder && !meta.title.is_empty() {
            entry.title = meta.title;
        }
        if entry.author.is_empty() {
            entry.author = meta.author;
        }
        if entry.version_number.is_empty() {
            entry.version_number = meta.version;
        }
        if entry.icon_url.is_none() && entry.icon_local.is_none() {
            entry.icon_local = meta.icon.map(|path| path.display().to_string());
        }
        entry.meta_checked = true;
    }

    enrich_from_modrinth(http, &instance_dir, &mut entries);

    for entry in &mut entries {
        entry.meta_version = 3;
    }

    // Merge only metadata into the current file so a toggle/delete made while
    // the background job was running is not reverted.
    let mut current = read_entries(paths, inst);
    if current.is_empty() {
        return current;
    }
    let enriched: std::collections::HashMap<String, ContentEntry> = entries
        .into_iter()
        .map(|entry| (entry.file_name.clone(), entry))
        .collect();
    for entry in &mut current {
        let Some(fresh) = enriched.get(&entry.file_name) else {
            continue;
        };
        entry.project_id = fresh.project_id.clone();
        entry.version_id = fresh.version_id.clone();
        entry.project_type = fresh.project_type.clone();
        entry.title = fresh.title.clone();
        entry.author = fresh.author.clone();
        entry.icon_url = fresh.icon_url.clone();
        entry.icon_local = fresh.icon_local.clone();
        entry.version_number = fresh.version_number.clone();
        entry.meta_checked = fresh.meta_checked;
        entry.meta_version = fresh.meta_version;
    }
    let _ = write_entries(paths, inst, &current);
    current
}

fn enrich_from_modrinth(http: &Http, instance_dir: &Path, entries: &mut [ContentEntry]) {
    let mut hashes = Vec::new();
    let mut hash_index: HashMap<String, usize> = HashMap::new();
    for (index, entry) in entries.iter().enumerate() {
        if !entry.project_id.is_empty() && !entry.project_id.starts_with("local:") {
            continue;
        }
        let directory = instance_dir.join(content_dir(&entry.project_type));
        let path = if directory.join(&entry.file_name).exists() {
            directory.join(&entry.file_name)
        } else {
            directory.join(format!("{}.disabled", entry.file_name))
        };
        if !path.is_file() {
            continue;
        }
        if let Some(hash) = crate::net::sha1_file(&path) {
            hash_index.insert(hash.clone(), index);
            hashes.push(hash);
        }
    }
    if !hashes.is_empty() {
        let mut versions: HashMap<String, Version> = HashMap::new();
        for chunk in hashes.chunks(80) {
            let body = serde_json::json!({
                "hashes": chunk,
                "algorithm": "sha1",
            })
            .to_string();
            if let Ok(found) =
                http.post_json::<HashMap<String, Version>>(&format!("{API}/version_files"), &body)
            {
                versions.extend(found);
            }
        }

        if !versions.is_empty() {
            let mut project_ids: Vec<String> = versions
                .values()
                .map(|version| version.project_id.clone())
                .filter(|id| !id.is_empty())
                .collect();
            project_ids.sort();
            project_ids.dedup();
            let mut projects: HashMap<String, Project> = HashMap::new();
            for chunk in project_ids.chunks(40) {
                let ids = serde_json::to_string(chunk).unwrap_or_default();
                let url = format!("{API}/projects?ids={}", urlencoding::encode(&ids));
                if let Ok(found) = http.get_json::<Vec<Project>>(&url) {
                    for project in found {
                        projects.insert(project.id.clone(), project);
                    }
                }
            }

            for (hash, version) in versions {
                let Some(index) = hash_index.get(&hash).copied() else {
                    continue;
                };
                let entry = &mut entries[index];
                entry.project_id = version.project_id.clone();
                entry.version_id = version.id.clone();
                if !version.version_number.is_empty() {
                    entry.version_number = version.version_number.clone();
                }
                if let Some(project) = projects.get(&version.project_id) {
                    if !project.title.is_empty() {
                        entry.title = project.title.clone();
                    }
                    if project.icon_url.is_some() {
                        entry.icon_url = project.icon_url.clone();
                    }
                    if !project.project_type.is_empty() {
                        entry.project_type = project.project_type.clone();
                    }
                }
                entry.meta_checked = true;
            }
        }
    }

    // Resource packs and shaders often have no author in their local metadata.
    // Ask Modrinth for the version publisher and use that name.
    let targets: Vec<(usize, String)> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            entry.author.is_empty()
                && !entry.version_id.is_empty()
                && !entry.version_id.starts_with("cf:")
                && !entry.project_id.starts_with("local:")
        })
        .map(|(index, entry)| (index, entry.version_id.clone()))
        .collect();
    if targets.is_empty() {
        return;
    }
    let mut users: HashMap<String, String> = HashMap::new();
    for (index, version_id) in targets {
        let Ok(version) = http.get_json::<Version>(&format!("{API}/version/{version_id}")) else {
            continue;
        };
        if version.author_id.is_empty() {
            continue;
        }
        let username = if let Some(name) = users.get(&version.author_id) {
            name.clone()
        } else {
            let Ok(user) = http.get_json::<User>(&format!("{API}/user/{}", version.author_id))
            else {
                continue;
            };
            if user.username.is_empty() {
                continue;
            }
            users.insert(version.author_id.clone(), user.username.clone());
            user.username
        };
        entries[index].author = username;
    }
}

fn content_file_allowed(project_type: &str, file_name: &str) -> bool {
    let name = file_name.to_ascii_lowercase();
    match project_type {
        "mod" => name.ends_with(".jar") || name.ends_with(".hmod"),
        "shader" | "resourcepack" => name.ends_with(".zip"),
        "datapack" => name.ends_with(".zip") || name.ends_with(".jar"),
        _ => true,
    }
}

fn display_name_from_file(file_name: &str) -> String {
    let stem = file_name
        .strip_suffix(".jar")
        .or_else(|| file_name.strip_suffix(".zip"))
        .or_else(|| file_name.strip_suffix(".hmod"))
        .unwrap_or(file_name);
    stem.replace('_', " ")
}

pub fn read_entries(paths: &Paths, inst: &Instance) -> Vec<ContentEntry> {
    std::fs::read_to_string(entries_path(paths, inst))
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<ContentEntry>>(&text).ok())
        .unwrap_or_default()
}

pub fn write_entries(
    paths: &Paths,
    inst: &Instance,
    entries: &[ContentEntry],
) -> Result<(), String> {
    let path = entries_path(paths, inst);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(entries).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

fn query_array(value: &str) -> String {
    urlencoding::encode(&serde_json::to_string(&[value]).unwrap_or_default()).to_string()
}

pub fn search(
    http: &Http,
    query: &str,
    project_type: &str,
    mc: &str,
    loader: Option<&str>,
) -> Result<SearchResponse, String> {
    search_filtered(
        http,
        query,
        project_type,
        mc,
        loader,
        None,
        SearchSort::Relevance,
        0,
        20,
    )
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SearchSort {
    Relevance,
    Downloads,
    Newest,
    Updated,
}

impl SearchSort {
    pub fn index(self) -> &'static str {
        match self {
            SearchSort::Relevance => "relevance",
            SearchSort::Downloads => "downloads",
            SearchSort::Newest => "newest",
            SearchSort::Updated => "updated",
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn search_filtered(
    http: &Http,
    query: &str,
    project_type: &str,
    mc: &str,
    loader: Option<&str>,
    category: Option<&str>,
    sort: SearchSort,
    offset: u32,
    limit: u32,
) -> Result<SearchResponse, String> {
    let mut facets = vec![format!("project_type:{project_type}")];
    if project_type == "mod" || project_type == "datapack" {
        facets.push(format!("versions:{mc}"));
    }
    if project_type == "mod" {
        if let Some(loader) = loader {
            facets.push(format!("categories:{loader}"));
        }
    }
    if let Some(category) = category {
        if !category.trim().is_empty() {
            facets.push(format!("categories:{category}"));
        }
    }
    let facets_json = serde_json::to_string(
        &facets
            .iter()
            .map(|facet| vec![facet.clone()])
            .collect::<Vec<_>>(),
    )
    .map_err(|e| e.to_string())?;
    let url = format!(
        "{API}/search?query={}&facets={}&index={}&offset={}&limit={limit}",
        urlencoding::encode(query),
        urlencoding::encode(&facets_json),
        sort.index(),
        offset
    );
    http.get_json(&url)
}

pub fn project(http: &Http, id: &str) -> Result<Project, String> {
    http.get_json(&format!("{API}/project/{id}"))
}

pub fn version(http: &Http, id: &str) -> Result<Version, String> {
    http.get_json(&format!("{API}/version/{id}"))
}

pub fn versions_all(http: &Http, project_id: &str) -> Result<Vec<Version>, String> {
    http.get_json(&format!("{API}/project/{project_id}/version"))
}

pub fn versions_by_ids(http: &Http, ids: &[String]) -> Result<Vec<Version>, String> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let list = serde_json::to_string(ids).map_err(|e| e.to_string())?;
    let url = format!("{API}/versions?ids={}", urlencoding::encode(&list));
    http.get_json(&url)
}

/// Restore Modrinth project ids that were lost while rescanning the content
/// folder: the Modrinth version id is still kept, so its project can be found.
pub fn heal_project_ids(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    version_ids: &[String],
) -> Result<usize, String> {
    let versions = versions_by_ids(http, version_ids)?;
    let by_version: HashMap<String, String> = versions
        .into_iter()
        .filter(|version| !version.project_id.is_empty())
        .map(|version| (version.id, version.project_id))
        .collect();
    if by_version.is_empty() {
        return Ok(0);
    }
    let mut entries = read_entries(paths, inst);
    let mut healed = 0;
    for entry in &mut entries {
        if !entry.project_id.starts_with("local:") || entry.version_id.is_empty() {
            continue;
        }
        let Some(project_id) = by_version.get(&entry.version_id) else {
            continue;
        };
        entry.project_id = project_id.clone();
        healed += 1;
    }
    if healed > 0 {
        write_entries(paths, inst, &entries)?;
    }
    Ok(healed)
}

pub fn versions(
    http: &Http,
    project_id: &str,
    mc: &str,
    loader: Option<&str>,
    project_type: &str,
) -> Result<Vec<Version>, String> {
    let mut params = Vec::new();
    if project_type == "mod" || project_type == "datapack" {
        params.push(format!("game_versions={}", query_array(mc)));
    }
    if project_type == "mod" {
        if let Some(loader) = loader {
            params.push(format!("loaders={}", query_array(loader)));
        }
    }
    let url = if params.is_empty() {
        format!("{API}/project/{project_id}/version")
    } else {
        format!("{API}/project/{project_id}/version?{}", params.join("&"))
    };
    http.get_json(&url)
}

pub fn latest_version(
    http: &Http,
    project_id: &str,
    mc: &str,
    loader: Option<&str>,
    project_type: &str,
) -> Result<Version, String> {
    versions(http, project_id, mc, loader, project_type)?
        .into_iter()
        .next()
        .ok_or_else(|| "No compatible version found on Modrinth".to_owned())
}

fn primary_file(version: &Version) -> Option<&VersionFile> {
    version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
}

fn safe_file_name(name: &str) -> String {
    Path::new(name)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "download.jar".to_owned())
}

pub fn install_project(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    project_id: &str,
    title: &str,
    icon_url: Option<&str>,
    project_type: &str,
    mc: &str,
    loader: Option<&str>,
) -> Result<String, String> {
    let version = latest_version(http, project_id, mc, loader, project_type)?;
    install_project_version(
        http,
        paths,
        inst,
        project_id,
        &version.id,
        title,
        icon_url,
        project_type,
        loader,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn install_project_version(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    _project_id: &str,
    version_id: &str,
    title: &str,
    icon_url: Option<&str>,
    project_type: &str,
    loader: Option<&str>,
) -> Result<String, String> {
    let mut entries = read_entries(paths, inst);
    let mut visited = HashSet::new();
    let version = version(http, version_id)?;
    install_version(
        http,
        paths,
        inst,
        &version,
        project_type,
        title,
        icon_url,
        loader,
        &mut entries,
        &mut visited,
    )?;
    write_entries(paths, inst, &entries)?;
    Ok(format!("Installed {title} {}", version.version_number))
}

#[allow(clippy::too_many_arguments)]
fn install_version(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    version: &Version,
    project_type: &str,
    title: &str,
    icon_url: Option<&str>,
    loader: Option<&str>,
    entries: &mut Vec<ContentEntry>,
    visited: &mut HashSet<String>,
) -> Result<(), String> {
    if !visited.insert(version.id.clone()) {
        return Ok(());
    }
    let Some(file) = primary_file(version) else {
        return Err(format!("{} has no downloadable file", version.name));
    };
    let file_name = safe_file_name(&file.filename);
    let target_dir = paths.instance_dir(inst).join(content_dir(project_type));
    std::fs::create_dir_all(&target_dir).map_err(|e| format!("create content dir: {e}"))?;
    let target = target_dir.join(&file_name);
    http.download(
        &file.url,
        &target,
        file.hashes.sha1.as_deref(),
        if file.size > 0 { Some(file.size) } else { None },
        &mut |_| {},
    )?;

    // Replace an older version of the same project, if present.
    if let Some(old_index) = entries
        .iter()
        .position(|entry| entry.project_id == version.project_id)
    {
        let old = entries.remove(old_index);
        if old.file_name != file_name {
            let _ = std::fs::remove_file(target_dir.join(old.file_name));
        }
    }
    entries.push(ContentEntry {
        project_id: if version.project_id.is_empty() {
            String::new()
        } else {
            version.project_id.clone()
        },
        version_id: version.id.clone(),
        project_type: project_type.to_owned(),
        title: title.to_owned(),
        author: String::new(),
        icon_url: icon_url.map(str::to_owned),
        icon_local: None,
        version_number: version.version_number.clone(),
        file_name,
        enabled: true,
        meta_checked: false,
        meta_version: 0,
    });

    let mut queue: VecDeque<Dependency> = version.dependencies.iter().cloned().collect();
    while let Some(dependency) = queue.pop_front() {
        if dependency.dependency_type != "required" {
            continue;
        }
        let dependency_version = if let Some(version_id) = dependency.version_id.clone() {
            http.get_json::<Version>(&format!("{API}/version/{version_id}"))
        } else if let Some(project_id) = dependency.project_id.clone() {
            let info = project(http, &project_id)?;
            latest_version(
                http,
                &project_id,
                &inst.mc,
                if info.project_type == "mod" {
                    loader
                } else {
                    None
                },
                &info.project_type,
            )
        } else {
            continue;
        };
        let Ok(dependency_version) = dependency_version else {
            continue;
        };
        let info = project(http, &dependency_version.project_id).ok();
        let dep_title = info
            .as_ref()
            .map(|p| p.title.clone())
            .unwrap_or_else(|| dependency_version.name.clone());
        let dep_icon = info.as_ref().and_then(|p| p.icon_url.clone());
        install_version(
            http,
            paths,
            inst,
            &dependency_version,
            "mod",
            &dep_title,
            dep_icon.as_deref(),
            loader,
            entries,
            visited,
        )?;
        queue.extend(dependency_version.dependencies);
    }
    Ok(())
}




fn content_folder(inst: &Instance, project_type: &str) -> &'static str {
    if inst.loader.is_horizon() && project_type == "mod" {
        "horizon-mods"
    } else {
        content_dir(project_type)
    }
}

pub fn set_enabled(
    paths: &Paths,
    inst: &Instance,
    project_id: &str,
    enabled: bool,
) -> Result<(), String> {
    let mut entries = read_entries(paths, inst);
    let Some(entry) = entries
        .iter_mut()
        .find(|entry| entry.project_id == project_id)
    else {
        return Ok(());
    };
    if inst.loader.is_horizon() && entry.project_type == "mod" {
        let id = project_id
            .strip_prefix("hz:")
            .map(str::to_owned)
            .unwrap_or_else(|| {
                entry
                    .file_name
                    .split('-')
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            });
        crate::horizon_mods::set_enabled(&paths.instance_dir(inst), &id, enabled)?;
        entry.enabled = enabled;
        return write_entries(paths, inst, &entries);
    }
    let dir = paths
        .instance_dir(inst)
        .join(content_dir(&entry.project_type));
    let active = dir.join(&entry.file_name);
    let disabled = dir.join(format!("{}.disabled", entry.file_name));
    if enabled {
        if disabled.exists() {
            std::fs::rename(&disabled, &active).map_err(|e| e.to_string())?;
        }
    } else if active.exists() {
        std::fs::rename(&active, &disabled).map_err(|e| e.to_string())?;
    }
    entry.enabled = enabled;
    write_entries(paths, inst, &entries)
}





pub fn delete_entry(paths: &Paths, inst: &Instance, project_id: &str) -> Result<(), String> {
    let mut entries = read_entries(paths, inst);
    if let Some(index) = entries
        .iter()
        .position(|entry| entry.project_id == project_id)
    {
        let entry = entries.remove(index);
        let dir = paths
            .instance_dir(inst)
            .join(content_folder(inst, &entry.project_type));
        let _ = std::fs::remove_file(dir.join(&entry.file_name));
        let _ = std::fs::remove_file(dir.join(format!("{}.disabled", entry.file_name)));
        write_entries(paths, inst, &entries)?;
    }
    Ok(())
}
