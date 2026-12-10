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
    pub versions: Vec<HorizonVersion>,
}

#[derive(Deserialize, Clone, Debug)]
pub struct HorizonVersion {
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub game: String,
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
    pub fn kind_label(&self) -> &'static str {
        match self.kind.as_str() {
            "mod" => "Mod",
            "native-mod" => "Native mod",
            "resourcepack" => "Resource pack",
            "shader" | "shaderpack" => "Shader pack",
            "modpack" => "Modpack",
            "datapack" => "Data pack",
            _ => "Content",
        }
    }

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

pub fn fetch(http: &Http) -> Result<HorizonIndex, String> {
    let index: HorizonIndex = http.get_json(INDEX_URL)?;
    if index.schema > 1 {
        return Err("Horizon mod index is newer than this launcher".to_owned());
    }
    Ok(index)
}

pub fn mods_dir(inst_dir: &Path) -> PathBuf {
    inst_dir.join("horizon-mods")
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

pub fn is_file_installed(inst_dir: &Path, project: &HorizonProject) -> bool {
    let Some(version) = project.latest() else {
        return false;
    };
    let Some(file) = version.file.as_ref() else {
        return false;
    };
    let name = sanitize(&file.name);
    match project.kind.as_str() {
        "mod" => mods_dir(inst_dir).join(&name).is_file(),
        "resourcepack" => inst_dir.join("resourcepacks").join(&name).is_file(),
        "shader" | "shaderpack" => inst_dir.join("shaderpacks").join(&name).is_file(),
        _ => false,
    }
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
) -> Result<String, String> {
    if let Some(reason) = project.unsupported_reason() {
        return Err(reason.to_owned());
    }
    let version = project
        .latest()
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
