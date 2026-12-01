#![allow(dead_code)]

use crate::model::{Instance, Loader, Paths};
use crate::net::Http;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};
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
    pub icon_url: Option<String>,
    #[serde(default)]
    pub versions: Vec<String>,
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
    pub name: String,
    #[serde(default)]
    pub version_number: String,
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
pub struct Project {
    pub id: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub slug: String,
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
    pub issues_url: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    #[serde(default)]
    pub wiki_url: Option<String>,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub published: String,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub game_versions: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ContentEntry {
    pub project_id: String,
    pub version_id: String,
    pub project_type: String,
    pub title: String,
    #[serde(default)]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub version_number: String,
    pub file_name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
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

pub fn entries_path(paths: &Paths, inst: &Instance) -> PathBuf {
    paths.instance_dir(inst).join(".ferrum-content.json")
}

pub fn read_entries(paths: &Paths, inst: &Instance) -> Vec<ContentEntry> {
    std::fs::read_to_string(entries_path(paths, inst))
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<ContentEntry>>(&text).ok())
        .unwrap_or_default()
}

pub fn write_entries(paths: &Paths, inst: &Instance, entries: &[ContentEntry]) -> Result<(), String> {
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
    let mut facets = vec![
        format!("project_type:{project_type}"),
        format!("versions:{mc}"),
    ];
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

pub fn versions(
    http: &Http,
    project_id: &str,
    mc: &str,
    loader: Option<&str>,
    project_type: &str,
) -> Result<Vec<Version>, String> {
    let mut url = format!(
        "{API}/project/{project_id}/version?game_versions={}",
        query_array(mc)
    );
    if project_type == "mod" {
        if let Some(loader) = loader {
            url.push_str(&format!("&loaders={}", query_array(loader)));
        }
    }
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
        icon_url: icon_url.map(str::to_owned),
        version_number: version.version_number.clone(),
        file_name,
        enabled: true,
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
                if info.project_type == "mod" { loader } else { None },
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

pub fn latest_for_entry(
    http: &Http,
    inst: &Instance,
    entry: &ContentEntry,
    loader: Option<&str>,
) -> Result<Version, String> {
    latest_version(http, &entry.project_id, &inst.mc, loader, &entry.project_type)
}

pub fn update_all(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    loader: Option<&str>,
) -> Result<usize, String> {
    let mut entries = read_entries(paths, inst);
    let mut updated = 0;
    for entry in entries.clone() {
        let Ok(latest) = latest_for_entry(http, inst, &entry, loader) else {
            continue;
        };
        if latest.id == entry.version_id {
            continue;
        }
        let Some(file) = primary_file(&latest) else {
            continue;
        };
        let file_name = safe_file_name(&file.filename);
        let target_dir = paths.instance_dir(inst).join(content_dir(&entry.project_type));
        std::fs::create_dir_all(&target_dir).ok();
        let target = target_dir.join(&file_name);
        http.download(
            &file.url,
            &target,
            file.hashes.sha1.as_deref(),
            if file.size > 0 { Some(file.size) } else { None },
            &mut |_| {},
        )?;
        if let Some(current) = entries.iter_mut().find(|item| item.project_id == entry.project_id)
        {
            if current.file_name != file_name {
                let _ = std::fs::remove_file(target_dir.join(&current.file_name));
            }
            current.version_id = latest.id;
            current.version_number = latest.version_number;
            current.file_name = file_name;
            current.enabled = true;
        }
        updated += 1;
    }
    write_entries(paths, inst, &entries)?;
    Ok(updated)
}

pub fn set_enabled(
    paths: &Paths,
    inst: &Instance,
    project_id: &str,
    enabled: bool,
) -> Result<(), String> {
    let mut entries = read_entries(paths, inst);
    let Some(entry) = entries.iter_mut().find(|entry| entry.project_id == project_id) else {
        return Ok(());
    };
    let dir = paths.instance_dir(inst).join(content_dir(&entry.project_type));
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

#[derive(Deserialize, Clone, Debug, Default)]
struct MrpackIndex {
    #[serde(default)]
    name: String,
    #[serde(default)]
    files: Vec<MrpackFile>,
    #[serde(default)]
    dependencies: std::collections::HashMap<String, String>,
}

#[derive(Deserialize, Clone, Debug, Default)]
struct MrpackFile {
    #[serde(default)]
    path: String,
    #[serde(default)]
    downloads: Vec<String>,
    #[serde(default)]
    hashes: std::collections::HashMap<String, String>,
    #[serde(default)]
    file_size: u64,
    #[serde(default)]
    env: std::collections::HashMap<String, String>,
}

fn safe_relative(path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    if path.is_absolute() {
        return None;
    }
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::Normal(part) => out.push(part),
            std::path::Component::CurDir => {}
            _ => return None,
        }
    }
    Some(out)
}

pub fn install_modpack_files(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    version: &Version,
) -> Result<String, String> {
    let file = primary_file(version).ok_or_else(|| "Modpack has no file".to_owned())?;
    let pack_dir = paths.meta.join("modpacks");
    std::fs::create_dir_all(&pack_dir).map_err(|e| e.to_string())?;
    let pack_path = pack_dir.join(format!(
        "{}-{}",
        version.id,
        safe_file_name(&file.filename)
    ));
    http.download(
        &file.url,
        &pack_path,
        file.hashes.sha1.as_deref(),
        if file.size > 0 { Some(file.size) } else { None },
        &mut |_| {},
    )?;

    let instance_dir = paths.instance_dir(inst);
    std::fs::create_dir_all(&instance_dir).map_err(|e| e.to_string())?;
    let archive_file = std::fs::File::open(&pack_path).map_err(|e| e.to_string())?;
    let mut archive = zip::ZipArchive::new(archive_file).map_err(|e| e.to_string())?;
    let mut index: Option<MrpackIndex> = None;
    let mut overrides: Vec<(String, usize)> = Vec::new();
    for index_value in 0..archive.len() {
        let entry = archive
            .by_index(index_value)
            .map_err(|e| e.to_string())?;
        let name = entry.name().to_owned();
        if name.ends_with("modrinth.index.json") {
            let mut text = String::new();
            let mut entry = entry;
            use std::io::Read;
            entry.read_to_string(&mut text).map_err(|e| e.to_string())?;
            index = serde_json::from_str(&text).ok();
        } else if name.starts_with("overrides/") || name.starts_with("client-overrides/") {
            overrides.push((name, index_value));
        }
    }
    let index = index.ok_or_else(|| "Invalid modpack: no modrinth.index.json".to_owned())?;

    for (name, index_value) in overrides {
        let mut entry = archive.by_index(index_value).map_err(|e| e.to_string())?;
        if entry.is_dir() {
            continue;
        }
        let relative = name
            .strip_prefix("overrides/")
            .or_else(|| name.strip_prefix("client-overrides/"))
            .unwrap_or(&name);
        let Some(relative) = safe_relative(relative) else {
            continue;
        };
        let target = instance_dir.join(relative);
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut out = std::fs::File::create(&target).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut out).map_err(|e| e.to_string())?;
    }

    let mut downloaded = 0usize;
    for file in &index.files {
        if file
            .env
            .get("client")
            .map(|value| value == "unsupported")
            .unwrap_or(false)
        {
            continue;
        }
        let Some(relative) = safe_relative(&file.path) else {
            continue;
        };
        let Some(url) = file.downloads.first() else {
            continue;
        };
        let target = instance_dir.join(relative);
        if let Some(parent) = target.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let sha1 = file.hashes.get("sha1").map(String::as_str);
        http.download(
            url,
            &target,
            sha1,
            if file.file_size > 0 {
                Some(file.file_size)
            } else {
                None
            },
            &mut |_| {},
        )?;
        downloaded += 1;
    }

    Ok(format!(
        "Modpack files installed ({} files) — starting loader installation",
        downloaded
    ))
}

pub fn delete_entry(paths: &Paths, inst: &Instance, project_id: &str) -> Result<(), String> {
    let mut entries = read_entries(paths, inst);
    if let Some(index) = entries.iter().position(|entry| entry.project_id == project_id) {
        let entry = entries.remove(index);
        let dir = paths.instance_dir(inst).join(content_dir(&entry.project_type));
        let _ = std::fs::remove_file(dir.join(&entry.file_name));
        let _ = std::fs::remove_file(dir.join(format!("{}.disabled", entry.file_name)));
        write_entries(paths, inst, &entries)?;
    }
    Ok(())
}
