use crate::mc::HORIZON_MC;
use crate::model::{sanitize, Instance, Paths};
use crate::net::Http;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const INDEX_URL: &str = "https://horizon-rust.github.io/horizon-mods/index.json";

#[derive(Deserialize, Clone, Debug)]
pub struct HorizonIndex {
    #[serde(default)]
    pub schema: u32,
    #[serde(default)]
    pub projects: Vec<HorizonProject>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct HorizonProject {
    pub id: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub versions: Vec<HorizonVersion>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct HorizonVersion {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub game: String,
    #[serde(default)]
    pub published: String,
    #[serde(default)]
    pub file: Option<HorizonFile>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct HorizonFile {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub sha256: String,
}

impl HorizonProject {
    pub fn latest(&self) -> Option<&HorizonVersion> {
        self.versions
            .iter()
            .find(|version| {
                version.file.is_some()
                    && (version.game == HORIZON_MC || version.game.is_empty())
            })
    }

    pub fn unsupported_reason(&self) -> Option<&'static str> {
        match self.kind.as_str() {
            "mod" | "resourcepack" | "shader" | "shaderpack" => None,
            "native-mod" => Some("Native mods need Horizon's launcher to build them"),
            "modpack" => Some("Modpacks are not supported yet"),
            "datapack" => Some("Data packs are installed per world"),
            _ => Some("This content is not supported yet"),
        }
    }
}

pub fn project_id_prefix(id: &str) -> String {
    format!("hz:{id}")
}

pub fn parse_project_id(project_id: &str) -> Option<&str> {
    project_id.strip_prefix("hz:")
}

fn kind_project_type(project: &HorizonProject) -> Option<&'static str> {
    match project.kind.as_str() {
        "mod" => Some("mod"),
        "resourcepack" => Some("resourcepack"),
        "shader" | "shaderpack" => Some("shader"),
        _ => None,
    }
}

fn hit(project: &HorizonProject) -> crate::modrinth::SearchHit {
    let latest = project.latest();
    crate::modrinth::SearchHit {
        project_id: project_id_prefix(&project.id),
        slug: project.id.clone(),
        title: project.name.clone(),
        description: project.summary.clone(),
        project_type: kind_project_type(project).unwrap_or("mod").to_owned(),
        author: String::new(),
        downloads: project.downloads,
        follows: 0,
        categories: Vec::new(),
        icon_url: project.icon.clone(),
        versions: latest
            .map(|version| vec![version.version.clone()])
            .unwrap_or_default(),
        date_modified: latest
            .map(|version| version.published.clone())
            .unwrap_or_default(),
        client_side: String::new(),
        server_side: String::new(),
    }
}

pub fn search(
    index: &HorizonIndex,
    project_type: &str,
    query: &str,
    sort: crate::app::CatalogSort,
    offset: usize,
    limit: usize,
) -> (Vec<crate::modrinth::SearchHit>, u32) {
    let query = query.trim().to_lowercase();
    let mut projects: Vec<&HorizonProject> = index
        .projects
        .iter()
        .filter(|project| project.latest().is_some())
        .filter(|project| kind_project_type(project) == Some(project_type))
        .filter(|project| {
            query.is_empty()
                || project.name.to_lowercase().contains(&query)
                || project.summary.to_lowercase().contains(&query)
        })
        .collect();
    use crate::app::CatalogSort;
    match sort {
        CatalogSort::Downloads => projects.sort_by(|a, b| b.downloads.cmp(&a.downloads)),
        CatalogSort::Newest | CatalogSort::Updated => projects.sort_by(|a, b| {
            let a = a.latest().map(|v| v.published.as_str()).unwrap_or("");
            let b = b.latest().map(|v| v.published.as_str()).unwrap_or("");
            b.cmp(a)
        }),
        CatalogSort::Relevance => {
            projects.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        }
    }
    let total = projects.len() as u32;
    let hits = projects
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(hit)
        .collect();
    (hits, total)
}

pub fn project_view(
    index: &HorizonIndex,
    id: &str,
) -> Option<(crate::modrinth::Project, Vec<crate::modrinth::Version>)> {
    let project = index.projects.iter().find(|project| project.id == id)?;
    let kind = kind_project_type(project)?;
    let base = hit(project);
    let view = crate::modrinth::Project {
        id: base.project_id.clone(),
        title: project.name.clone(),
        icon_url: project.icon.clone(),
        project_type: kind.to_owned(),
        description: project.summary.clone(),
        body: project.summary.clone(),
        categories: Vec::new(),
        downloads: project.downloads,
        ..Default::default()
    };
    let versions = project
        .versions
        .iter()
        .filter(|version| {
            version.file.is_some() && (version.game == HORIZON_MC || version.game.is_empty())
        })
        .map(|version| {
            let file = version.file.as_ref().expect("filtered");
            crate::modrinth::Version {
                id: format!("hz:{}:{}", project.id, version.version),
                project_id: base.project_id.clone(),
                author_id: String::new(),
                name: version.version.clone(),
                version_number: version.version.clone(),
                version_type: "release".to_owned(),
                game_versions: vec![HORIZON_MC.to_owned()],
                loaders: vec!["horizon".to_owned()],
                files: vec![crate::modrinth::VersionFile {
                    url: file.url.clone(),
                    filename: file.name.clone(),
                    primary: true,
                    size: file.size,
                    hashes: Default::default(),
                }],
                dependencies: Vec::new(),
                date_published: version.published.clone(),
                downloads: 0,
                changelog: None,
            }
        })
        .collect();
    Some((view, versions))
}

pub fn fetch(http: &Http) -> Result<HorizonIndex, String> {
    let index: HorizonIndex = http.get_json(INDEX_URL)?;
    if index.schema > 1 {
        return Err("Horizon mod index is newer than this launcher".to_owned());
    }
    Ok(index)
}

pub fn enabled_ids(inst_dir: &Path) -> HashSet<String> {
    let mut ids = HashSet::new();
    let Ok(text) = std::fs::read_to_string(inst_dir.join("horizon-mods.txt")) else {
        return ids;
    };
    for line in text.lines() {
        let line = line.trim();
        let Some(rest) = line.strip_prefix("mod.") else {
            continue;
        };
        let Some((id, value)) = rest.split_once(':') else {
            continue;
        };
        if value.trim().eq_ignore_ascii_case("true") {
            ids.insert(id.trim().to_owned());
        }
    }
    ids
}

pub fn is_project_installed(inst_dir: &Path, id: &str) -> bool {
    let id = id.to_lowercase();
    let prefix = format!("{id}-");
    for folder in ["horizon-mods", "resourcepacks", "shaderpacks"] {
        let dir = inst_dir.join(folder);
        let Ok(read) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in read.flatten() {
            let name = entry.file_name().to_string_lossy().to_lowercase();
            let stem = Path::new(&name)
                .file_stem()
                .map(|stem| stem.to_string_lossy().to_string())
                .unwrap_or(name.clone());
            if stem == id || stem.starts_with(&prefix) {
                return true;
            }
        }
    }
    false
}

pub fn mods_dir(inst_dir: &Path) -> PathBuf {
    inst_dir.join("horizon-mods")
}

pub fn set_enabled(inst_dir: &Path, id: &str, enabled: bool) -> Result<(), String> {
    let path = inst_dir.join("horizon-mods.txt");
    let existing = std::fs::read_to_string(&path).unwrap_or_default();
    let key = format!("mod.{id}:");
    let mut lines: Vec<String> = existing
        .lines()
        .filter(|line| !line.trim_start().starts_with(&key))
        .map(str::to_owned)
        .collect();
    if enabled {
        lines.push(format!("mod.{id}:true"));
    }
    std::fs::create_dir_all(inst_dir).map_err(|e| format!("create instance dir: {e}"))?;
    let mut text = lines.join("\n");
    if !text.is_empty() {
        text.push('\n');
    }
    std::fs::write(&path, text).map_err(|e| format!("write horizon-mods.txt: {e}"))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 128 * 1024];
    loop {
        use std::io::Read as _;
        let n = file.read(&mut buf).map_err(|e| format!("read {}: {e}", path.display()))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(crate::net::hex(&hasher.finalize()))
}

pub fn install(
    http: &Http,
    paths: &Paths,
    inst: &Instance,
    project: &HorizonProject,
    wanted_version: Option<&str>,
) -> Result<String, String> {
    if let Some(reason) = project.unsupported_reason() {
        return Err(reason.to_owned());
    }
    let version = match wanted_version {
        Some(wanted) => project
            .versions
            .iter()
            .find(|version| version.version == wanted)
            .or_else(|| project.latest()),
        None => project.latest(),
    }
    .ok_or_else(|| format!("{} has no build for Minecraft {HORIZON_MC}", project.name))?;
    let file = version
        .file
        .as_ref()
        .ok_or_else(|| "Mod version has no file".to_owned())?;
    if file.url.is_empty() || file.sha256.is_empty() {
        return Err("Mod file is missing its URL or checksum".to_owned());
    }
    let inst_dir = paths.instance_dir(inst);
    let dir = match project.kind.as_str() {
        "mod" => mods_dir(&inst_dir),
        "resourcepack" => inst_dir.join("resourcepacks"),
        "shader" | "shaderpack" => inst_dir.join("shaderpacks"),
        _ => return Err("This content cannot be installed".to_owned()),
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let name = sanitize(&file.name);
    let dest = dir.join(&name);
    let temp = dir.join(format!(".ferrum-{name}.part"));
    let _ = std::fs::remove_file(&temp);
    let expected = if file.size > 0 { Some(file.size) } else { None };
    http.download(&file.url, &temp, None, expected, &mut |_| {})?;
    let got = sha256_file(&temp)?;
    if !got.eq_ignore_ascii_case(file.sha256.trim()) {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("{name}: checksum mismatch"));
    }
    let _ = std::fs::remove_file(&dest);
    std::fs::rename(&temp, &dest).map_err(|e| format!("move {name}: {e}"))?;
    if project.kind == "mod" {
        set_enabled(&inst_dir, &project.id, true)?;
    }
    Ok(project.name.clone())
}
