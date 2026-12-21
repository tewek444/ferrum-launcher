//! Reads display metadata from mod/resource-pack archives.

use serde_json::Value;
use sha1::{Digest, Sha1};
use std::io::Read;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct LocalContentMeta {
    pub title: String,
    pub author: String,
    pub version: String,
    pub icon: Option<PathBuf>,
}

pub fn read_content_meta(file: &Path, icon_dir: &Path) -> LocalContentMeta {
    let mut meta = LocalContentMeta::default();
    let Ok(archive_file) = std::fs::File::open(file) else {
        return meta;
    };
    let Ok(mut archive) = zip::ZipArchive::new(archive_file) else {
        return meta;
    };

    if let Some(text) = read_entry(&mut archive, "fabric.mod.json") {
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            meta.title = json
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            meta.version = json
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned();
            meta.author = json_authors(json.get("authors"));
            if let Some(icon) = json.get("icon") {
                if let Some(path) = icon_entry(icon) {
                    meta.icon = extract_icon(&mut archive, &path, icon_dir);
                }
            }
        }
    } else if let Some(text) = read_entry(&mut archive, "quilt.mod.json") {
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            if let Some(loader) = json.get("quilt_loader") {
                if let Some(metadata) = loader.get("metadata") {
                    meta.title = metadata
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    meta.version = metadata
                        .get("version")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    if let Some(contributors) =
                        metadata.get("contributors").and_then(Value::as_object)
                    {
                        meta.author = contributors
                            .keys()
                            .take(3)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join(", ");
                    }
                    if let Some(icon) = metadata.get("icon") {
                        if let Some(path) = icon_entry(icon) {
                            meta.icon = extract_icon(&mut archive, &path, icon_dir);
                        }
                    }
                }
            }
        }
    } else if let Some(text) = read_entry(&mut archive, "META-INF/neoforge.mods.toml")
        .or_else(|| read_entry(&mut archive, "META-INF/mods.toml"))
    {
        let parsed = parse_forge_toml(&text);
        meta.title = parsed.0;
        meta.version = parsed.1;
        meta.author = parsed.2;
        if let Some(logo) = parsed.3 {
            meta.icon = extract_icon(&mut archive, &logo, icon_dir);
        }
    } else if let Some(text) = read_entry(&mut archive, "mcmod.info") {
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            let array = json
                .as_array()
                .cloned()
                .or_else(|| json.get("modList").and_then(Value::as_array).cloned())
                .unwrap_or_default();
            if let Some(first) = array.first() {
                meta.title = first
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                meta.version = first
                    .get("version")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                meta.author = first
                    .get("authorList")
                    .and_then(Value::as_array)
                    .map(|authors| {
                        authors
                            .iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(", ")
                    })
                    .unwrap_or_default();
                if let Some(logo) = first.get("logoFile").and_then(Value::as_str) {
                    meta.icon = extract_icon(&mut archive, logo, icon_dir);
                }
            }
        }
    }

    if meta.title.contains("${") {
        meta.title.clear();
    }
    if meta.version.contains("${") {
        meta.version.clear();
    }
    if meta.title.trim().is_empty() {
        meta.title = file_stem(file);
    }
    meta.title = meta.title.trim().to_owned();
    meta.author = meta.author.trim().to_owned();
    meta
}

fn file_stem(file: &Path) -> String {
    file.file_stem()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| "Unknown".to_owned())
}

fn read_entry(archive: &mut zip::ZipArchive<std::fs::File>, name: &str) -> Option<String> {
    let mut entry = archive.by_name(name).ok()?;
    if entry.size() > 2 * 1024 * 1024 {
        return None;
    }
    let mut text = String::new();
    entry.read_to_string(&mut text).ok()?;
    Some(text)
}

fn json_authors(value: Option<&Value>) -> String {
    let Some(value) = value else {
        return String::new();
    };
    if let Some(text) = value.as_str() {
        return text.to_owned();
    }
    if let Some(array) = value.as_array() {
        return array
            .iter()
            .filter_map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .or_else(|| item.get("name").and_then(Value::as_str).map(str::to_owned))
            })
            .take(3)
            .collect::<Vec<_>>()
            .join(", ");
    }
    String::new()
}

fn icon_entry(icon: &Value) -> Option<String> {
    if let Some(path) = icon.as_str() {
        return Some(path.to_owned());
    }
    let object = icon.as_object()?;
    object
        .values()
        .filter_map(Value::as_str)
        .next()
        .map(str::to_owned)
}

fn extract_icon(
    archive: &mut zip::ZipArchive<std::fs::File>,
    path: &str,
    icon_dir: &Path,
) -> Option<PathBuf> {
    let path = path.trim().trim_start_matches('/');
    let mut entry = archive.by_name(path).ok()?;
    if entry.size() > 4 * 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    entry.read_to_end(&mut bytes).ok()?;
    let extension = if bytes.starts_with(&[0x89, b'P', b'N', b'G']) {
        "png"
    } else if bytes.starts_with(&[0xFF, 0xD8]) {
        "jpg"
    } else if bytes.len() > 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "webp"
    } else {
        return None;
    };
    let hash = Sha1::digest(&bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let file = icon_dir.join(format!("{hash}.{extension}"));
    if file.exists() {
        return Some(file);
    }
    std::fs::create_dir_all(icon_dir).ok()?;
    std::fs::write(&file, bytes).ok()?;
    Some(file)
}

fn parse_forge_toml(text: &str) -> (String, String, String, Option<String>) {
    let mut title = String::new();
    let mut version = String::new();
    let mut authors = String::new();
    let mut logo = None;
    let mut in_mods = false;
    for line in text.lines() {
        let line = line.trim();
        let section = line.split('#').next().unwrap_or(line).trim();
        if section.starts_with("[[") {
            if in_mods && (!title.is_empty() || !version.is_empty()) {
                break;
            }
            in_mods = section.eq_ignore_ascii_case("[[mods]]");
            continue;
        }
        if !in_mods {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim().to_ascii_lowercase();
        let value = clean_toml_value(value);
        match key.as_str() {
            "displayname" if title.is_empty() => title = value,
            "version" if version.is_empty() => version = value,
            "authors" if authors.is_empty() => authors = value,
            "logofile" if logo.is_none() && !value.is_empty() => logo = Some(value),
            _ => {}
        }
    }
    (title, version, authors, logo)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum JarLoaderKind {
    Fabric,
    Quilt,
    Forge,
    NeoForge,
    ForgeAny,
}

impl JarLoaderKind {
    fn label(self) -> &'static str {
        match self {
            JarLoaderKind::Fabric => "Fabric",
            JarLoaderKind::Quilt => "Quilt",
            JarLoaderKind::Forge => "Forge",
            JarLoaderKind::NeoForge => "NeoForge",
            JarLoaderKind::ForgeAny => "Forge / NeoForge",
        }
    }
}

#[derive(Clone, Debug)]
struct JarProfile {
    kind: JarLoaderKind,
    mc: Vec<String>,
    loader: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModCompatIssue {
    Loader(String),
    Minecraft(String),
    LoaderVersion(String),
}

/// Checks a mod jar against the instance's loader and game version.
/// Returns `None` when the mod is compatible (or declares nothing we can check).
pub fn check_mod_compatible(
    jar: &Path,
    loader: crate::model::Loader,
    mc_version: &str,
    loader_version: &str,
    sinytra_connector: bool,
) -> Option<ModCompatIssue> {
    let profiles = read_jar_profiles(jar);
    if profiles.is_empty() {
        return None;
    }
    let mut mc_mismatch: Option<String> = None;
    let mut loader_version_mismatch: Option<String> = None;
    let mut loader_matched = false;
    let mut required: Vec<&'static str> = Vec::new();
    for profile in &profiles {
        if !loader_matches(profile.kind, loader, mc_version, sinytra_connector) {
            if !required.contains(&profile.kind.label()) {
                required.push(profile.kind.label());
            }
            continue;
        }
        loader_matched = true;
        if !constraints_satisfied(mc_version, &profile.mc) {
            if mc_mismatch.is_none() {
                mc_mismatch = Some(profile.mc.join(" | "));
            }
            continue;
        }
        if !loader_version.is_empty()
            && !version_parts(loader_version).is_empty()
            && !profile.loader.is_empty()
            && same_loader_family(profile.kind, loader)
            && !constraints_satisfied(loader_version, &profile.loader)
        {
            if loader_version_mismatch.is_none() {
                loader_version_mismatch = Some(profile.loader.join(" | "));
            }
            continue;
        }
        return None;
    }
    if loader_matched {
        if let Some(required_mc) = mc_mismatch {
            return Some(ModCompatIssue::Minecraft(required_mc));
        }
        if let Some(required_version) = loader_version_mismatch {
            return Some(ModCompatIssue::LoaderVersion(required_version));
        }
    }
    let label = if required.is_empty() {
        "Forge / NeoForge".to_owned()
    } else {
        required.join(" / ")
    };
    Some(ModCompatIssue::Loader(label))
}

pub fn has_sinytra_connector(instance_dir: &Path) -> bool {
    let mods = instance_dir.join("mods");
    let Ok(entries) = std::fs::read_dir(&mods) else {
        return false;
    };
    entries.flatten().any(|entry| {
        let path = entry.path();
        if !path.is_file() {
            return false;
        }
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if name.ends_with(".disabled") || !name.ends_with(".jar") {
            return false;
        }
        name.contains("sinytra") || name.contains("connector")
    })
}

fn loader_matches(
    kind: JarLoaderKind,
    loader: crate::model::Loader,
    mc_version: &str,
    sinytra_connector: bool,
) -> bool {
    use crate::model::Loader;
    match (kind, loader) {
        (JarLoaderKind::Fabric, Loader::Fabric) | (JarLoaderKind::Fabric, Loader::Quilt) => true,
        (JarLoaderKind::Fabric, Loader::NeoForge) => sinytra_connector,
        (JarLoaderKind::Quilt, Loader::Quilt) => true,
        (JarLoaderKind::Forge, Loader::Forge) => true,
        // NeoForge 1.20.1 is a fork of Forge 47 and runs Forge mods.
        (JarLoaderKind::Forge, Loader::NeoForge) => mc_version.trim() == "1.20.1",
        (JarLoaderKind::NeoForge, Loader::NeoForge) => true,
        (JarLoaderKind::ForgeAny, Loader::Forge) | (JarLoaderKind::ForgeAny, Loader::NeoForge) => {
            true
        }
        _ => false,
    }
}

fn same_loader_family(kind: JarLoaderKind, loader: crate::model::Loader) -> bool {
    use crate::model::Loader;
    matches!(
        (kind, loader),
        (JarLoaderKind::Fabric, Loader::Fabric)
            | (JarLoaderKind::Quilt, Loader::Quilt)
            | (JarLoaderKind::Forge, Loader::Forge)
            | (JarLoaderKind::NeoForge, Loader::NeoForge)
    )
}

fn read_jar_profiles(file: &Path) -> Vec<JarProfile> {
    let Ok(archive_file) = std::fs::File::open(file) else {
        return Vec::new();
    };
    let Ok(mut archive) = zip::ZipArchive::new(archive_file) else {
        return Vec::new();
    };
    let mut profiles = Vec::new();
    if let Some(text) = read_entry(&mut archive, "fabric.mod.json") {
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            let depends = json.get("depends");
            let mc = depends
                .and_then(|value| value.get("minecraft"))
                .map(dep_strings)
                .unwrap_or_default();
            let loader = depends
                .and_then(|value| value.get("fabricloader"))
                .map(dep_strings)
                .unwrap_or_default();
            profiles.push(JarProfile {
                kind: JarLoaderKind::Fabric,
                mc,
                loader,
            });
        }
    }
    if let Some(text) = read_entry(&mut archive, "quilt.mod.json") {
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            let (mc, loader) = quilt_depends(&json);
            profiles.push(JarProfile {
                kind: JarLoaderKind::Quilt,
                mc,
                loader,
            });
        }
    }
    if let Some(text) = read_entry(&mut archive, "META-INF/neoforge.mods.toml") {
        let mut profile = parse_forge_toml_deps(&text);
        profile.kind = JarLoaderKind::NeoForge;
        profiles.push(profile);
    } else if let Some(text) = read_entry(&mut archive, "META-INF/mods.toml") {
        profiles.push(parse_forge_toml_deps(&text));
    }
    if let Some(text) = read_entry(&mut archive, "mcmod.info") {
        if let Ok(json) = serde_json::from_str::<Value>(&text) {
            let mc = legacy_mcmod_mcversion(&json).into_iter().collect();
            profiles.push(JarProfile {
                kind: JarLoaderKind::Forge,
                mc,
                loader: Vec::new(),
            });
        }
    }
    profiles
}

fn dep_strings(value: &Value) -> Vec<String> {
    match value {
        Value::String(text) => vec![text.clone()],
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_owned))
            .collect(),
        _ => Vec::new(),
    }
}

fn quilt_depends(json: &Value) -> (Vec<String>, Vec<String>) {
    let mut mc = Vec::new();
    let mut loader = Vec::new();
    let Some(items) = json
        .get("quilt_loader")
        .and_then(|value| value.get("depends"))
        .and_then(Value::as_array)
    else {
        return (mc, loader);
    };
    for item in items {
        let Some(id) = item.get("id").and_then(Value::as_str) else {
            continue;
        };
        let versions = item
            .get("versions")
            .map(dep_strings)
            .unwrap_or_default();
        match id {
            "minecraft" => mc.extend(versions),
            "quilt_loader" => loader.extend(versions),
            _ => {}
        }
    }
    (mc, loader)
}

fn legacy_mcmod_mcversion(json: &Value) -> Option<String> {
    let array = json
        .as_array()
        .cloned()
        .or_else(|| json.get("modList").and_then(Value::as_array).cloned())
        .unwrap_or_default();
    let first = array.first()?;
    first
        .get("mcversion")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn toml_scalar(value: &str) -> String {
    let value = value.split('#').next().unwrap_or(value).trim();
    value.trim_matches('"').trim_matches('\'').to_owned()
}

fn parse_forge_toml_deps(text: &str) -> JarProfile {
    let mut mc = Vec::new();
    let mut loader = Vec::new();
    let mut sees_forge = false;
    let mut sees_neoforge = false;
    let mut current: Option<(String, String, bool)> = None;
    for raw in text.lines() {
        let line = raw.trim();
        let line = line.split('#').next().unwrap_or("").trim();
        if line.starts_with("[[") {
            flush_forge_dep(
                &mut current,
                &mut mc,
                &mut loader,
                &mut sees_forge,
                &mut sees_neoforge,
            );
            let table = line
                .trim_start_matches("[[")
                .trim_end_matches("]]")
                .trim();
            if table.starts_with("dependencies.") {
                current = Some((String::new(), String::new(), true));
            }
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Some((mod_id, range, required)) = current.as_mut() else {
            continue;
        };
        let value = toml_scalar(value);
        match key.trim() {
            "modId" => *mod_id = value,
            "versionRange" => *range = value,
            "mandatory" => {
                if value.eq_ignore_ascii_case("false") {
                    *required = false;
                }
            }
            "type" => {
                let value = value.to_ascii_lowercase();
                if matches!(value.as_str(), "optional" | "incompatible" | "discouraged") {
                    *required = false;
                } else if value == "required" {
                    *required = true;
                }
            }
            _ => {}
        }
    }
    flush_forge_dep(
        &mut current,
        &mut mc,
        &mut loader,
        &mut sees_forge,
        &mut sees_neoforge,
    );
    let kind = if sees_neoforge {
        JarLoaderKind::NeoForge
    } else if sees_forge {
        JarLoaderKind::Forge
    } else {
        JarLoaderKind::ForgeAny
    };
    JarProfile { kind, mc, loader }
}

fn flush_forge_dep(
    current: &mut Option<(String, String, bool)>,
    mc: &mut Vec<String>,
    loader: &mut Vec<String>,
    sees_forge: &mut bool,
    sees_neoforge: &mut bool,
) {
    let Some((mod_id, range, required)) = current.take() else {
        return;
    };
    if !required {
        return;
    }
    match mod_id.as_str() {
        "minecraft" => mc.push(range),
        "forge" => {
            *sees_forge = true;
            loader.push(range);
        }
        "neoforge" => {
            *sees_neoforge = true;
            loader.push(range);
        }
        _ => {}
    }
}

fn constraints_satisfied(version: &str, constraints: &[String]) -> bool {
    let version = version.trim();
    if version.is_empty() || version_parts(version).is_empty() {
        return true;
    }
    let meaningful: Vec<&String> = constraints
        .iter()
        .filter(|constraint| {
            let text = constraint.trim();
            !text.is_empty() && text != "*"
        })
        .collect();
    if meaningful.is_empty() {
        return true;
    }
    let mut unknown = false;
    for constraint in meaningful {
        for alternative in constraint.split("||") {
            let alternative = alternative.trim();
            if alternative.is_empty() {
                continue;
            }
            match constraint_matches(version, alternative) {
                Some(true) => return true,
                Some(false) => {}
                None => unknown = true,
            }
        }
    }
    // Unparseable constraints should not block the user.
    unknown
}

fn constraint_matches(version: &str, constraint: &str) -> Option<bool> {
    let constraint = constraint.trim();
    if constraint.is_empty() || constraint == "*" {
        return Some(true);
    }
    if constraint.starts_with('[') || constraint.starts_with('(') {
        if let Some(result) = maven_range_matches(version, constraint) {
            return Some(result);
        }
    }
    semver_predicate_matches(version, constraint)
}

fn version_parts(text: &str) -> Vec<i64> {
    let base = text
        .trim()
        .trim_start_matches(['v', 'V'])
        .split(['-', '+'])
        .next()
        .unwrap_or("");
    base.split(|ch: char| !ch.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<i64>().ok())
        .collect()
}

fn cmp_version(a: &str, b: &str) -> std::cmp::Ordering {
    let pa = version_parts(a);
    let pb = version_parts(b);
    let len = pa.len().max(pb.len());
    for index in 0..len {
        let x = pa.get(index).copied().unwrap_or(0);
        let y = pb.get(index).copied().unwrap_or(0);
        if x != y {
            return x.cmp(&y);
        }
    }
    std::cmp::Ordering::Equal
}

fn wildcard_match(version: &str, pattern: &str) -> Option<bool> {
    let parts: Vec<&str> = pattern
        .split('.')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return None;
    }
    let mut count = 0;
    for part in &parts {
        if matches!(*part, "x" | "X" | "*") {
            break;
        }
        count += 1;
    }
    if count == 0 {
        return Some(true);
    }
    let mut expected = Vec::with_capacity(count);
    for part in parts.iter().take(count) {
        expected.push(part.parse::<i64>().ok()?);
    }
    let actual = version_parts(version);
    for (index, value) in expected.iter().enumerate() {
        if actual.get(index).copied().unwrap_or(0) != *value {
            return Some(false);
        }
    }
    Some(true)
}

fn semver_term_matches(version: &str, term: &str) -> Option<bool> {
    let term = term.trim();
    if term.is_empty() || term == "*" {
        return Some(true);
    }
    if let Some(rest) = term.strip_prefix(">=") {
        return Some(cmp_version(version, rest) != std::cmp::Ordering::Less);
    }
    if let Some(rest) = term.strip_prefix("<=") {
        return Some(cmp_version(version, rest) != std::cmp::Ordering::Greater);
    }
    if let Some(rest) = term.strip_prefix('>') {
        return Some(cmp_version(version, rest) == std::cmp::Ordering::Greater);
    }
    if let Some(rest) = term.strip_prefix('<') {
        return Some(cmp_version(version, rest) == std::cmp::Ordering::Less);
    }
    if let Some(rest) = term.strip_prefix('=') {
        return wildcard_match(version, rest);
    }
    if let Some(rest) = term.strip_prefix('~') {
        let base = rest.trim();
        let parts = version_parts(base);
        if parts.is_empty() {
            return None;
        }
        if cmp_version(version, base) == std::cmp::Ordering::Less {
            return Some(false);
        }
        let upper = if parts.len() >= 2 {
            format!("{}.{}", parts[0], parts[1] + 1)
        } else {
            format!("{}", parts[0] + 1)
        };
        return Some(cmp_version(version, &upper) == std::cmp::Ordering::Less);
    }
    if let Some(rest) = term.strip_prefix('^') {
        let base = rest.trim();
        let parts = version_parts(base);
        if parts.is_empty() {
            return None;
        }
        if cmp_version(version, base) == std::cmp::Ordering::Less {
            return Some(false);
        }
        let upper = format!("{}", parts[0] + 1);
        return Some(cmp_version(version, &upper) == std::cmp::Ordering::Less);
    }
    wildcard_match(version, term)
}

fn semver_predicate_matches(version: &str, predicate: &str) -> Option<bool> {
    let mut saw_any = false;
    let mut saw_unknown = false;
    for alternative in predicate.split("||") {
        let terms: Vec<&str> = alternative
            .split(|ch: char| ch.is_whitespace() || ch == ',')
            .filter(|term| !term.is_empty())
            .collect();
        if terms.is_empty() {
            continue;
        }
        saw_any = true;
        let mut ok = true;
        let mut unknown = false;
        for term in terms {
            match semver_term_matches(version, term) {
                Some(true) => {}
                Some(false) => {
                    ok = false;
                    break;
                }
                None => {
                    unknown = true;
                    break;
                }
            }
        }
        if ok && !unknown {
            return Some(true);
        }
        if unknown {
            saw_unknown = true;
        }
    }
    if !saw_any || saw_unknown {
        None
    } else {
        Some(false)
    }
}

fn maven_range_matches(version: &str, range: &str) -> Option<bool> {
    let range = range.trim();
    let bytes = range.as_bytes();
    if bytes.len() < 2 {
        return None;
    }
    let first = bytes[0];
    let last = bytes[bytes.len() - 1];
    if !(first == b'[' || first == b'(') || !(last == b']' || last == b')') {
        return None;
    }
    let inner = &range[1..range.len() - 1];
    if !inner.contains(',') {
        let exact = inner.trim();
        if exact.is_empty() {
            return None;
        }
        return Some(cmp_version(version, exact) == std::cmp::Ordering::Equal);
    }
    let mut pieces = inner.splitn(2, ',');
    let low = pieces.next().unwrap_or("").trim();
    let high = pieces.next().unwrap_or("").trim();
    if !low.is_empty() {
        let ord = cmp_version(version, low);
        if ord == std::cmp::Ordering::Less
            || (ord == std::cmp::Ordering::Equal && first == b'(')
        {
            return Some(false);
        }
    }
    if !high.is_empty() {
        let ord = cmp_version(version, high);
        if ord == std::cmp::Ordering::Greater
            || (ord == std::cmp::Ordering::Equal && last == b')')
        {
            return Some(false);
        }
    }
    Some(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_forge_toml_with_comments() {
        let text = r#"
modLoader="javafml"
[[mods]] #mandatory
modId="degradation"
version="1.0.0" #mandatory
displayName="Degradation" #mandatory
logoFile="icon.png"
authors="Tewek"
"#;
        let parsed = parse_forge_toml(text);
        assert_eq!(parsed.0, "Degradation");
        assert_eq!(parsed.1, "1.0.0");
        assert_eq!(parsed.2, "Tewek");
        assert_eq!(parsed.3.as_deref(), Some("icon.png"));
    }

    #[test]
    fn version_constraints_match() {
        assert_eq!(constraint_matches("1.20.1", ">=1.20.1 <1.21"), Some(true));
        assert_eq!(constraint_matches("1.21", ">=1.20.1 <1.21"), Some(false));
        assert_eq!(constraint_matches("1.20.4", "~1.20.1"), Some(true));
        assert_eq!(constraint_matches("1.21.1", "~1.20.1"), Some(false));
        assert_eq!(constraint_matches("1.20.6", "1.20.x"), Some(true));
        assert_eq!(constraint_matches("1.21", "1.20.x"), Some(false));
        assert_eq!(constraint_matches("1.20.1", "[1.20.1,1.21)"), Some(true));
        assert_eq!(constraint_matches("1.21", "[1.20.1,1.21)"), Some(false));
        assert_eq!(constraint_matches("47.4.29", "[47,)"), Some(true));
        assert_eq!(constraint_matches("47.4.29", "[48,)"), Some(false));
        assert_eq!(constraint_matches("1.20.1", ">=1.20 <1.20.5 || >=1.21"), Some(true));
        assert_eq!(constraint_matches("1.20.6", ">=1.20 <1.20.5 || >=1.21"), Some(false));
    }

    #[test]
    fn forge_toml_dependencies_are_parsed() {
        let text = r#"
[[dependencies.example]]
modId="forge"
mandatory=true
versionRange="[47,)"
ordering="NONE"
side="BOTH"
[[dependencies.example]]
modId="minecraft"
mandatory=true
versionRange="[1.20.1,1.21)"
ordering="NONE"
side="BOTH"
"#;
        let profile = parse_forge_toml_deps(text);
        assert_eq!(profile.kind, JarLoaderKind::Forge);
        assert_eq!(profile.mc, vec!["[1.20.1,1.21)".to_owned()]);
        assert_eq!(profile.loader, vec!["[47,)".to_owned()]);
        assert_eq!(
            check_mod_compatible(
                Path::new("nonexistent.jar"),
                crate::model::Loader::Forge,
                "1.20.1",
                "47.4.29",
                false
            ),
            None
        );
    }

    #[test]
    fn mod_compat_loader_rules() {
        use crate::model::Loader;
        assert_eq!(
            loader_matches(JarLoaderKind::Fabric, Loader::Fabric, "1.21.1", false),
            true
        );
        assert_eq!(
            loader_matches(JarLoaderKind::Fabric, Loader::Quilt, "1.21.1", false),
            true
        );
        assert_eq!(
            loader_matches(JarLoaderKind::Fabric, Loader::NeoForge, "1.21.1", false),
            false
        );
        assert_eq!(
            loader_matches(JarLoaderKind::Fabric, Loader::NeoForge, "1.21.1", true),
            true
        );
        assert_eq!(
            loader_matches(JarLoaderKind::Forge, Loader::NeoForge, "1.20.1", false),
            true
        );
        assert_eq!(
            loader_matches(JarLoaderKind::Forge, Loader::NeoForge, "1.21.1", false),
            false
        );
        assert_eq!(
            loader_matches(JarLoaderKind::NeoForge, Loader::Forge, "1.21.1", false),
            false
        );
    }

    fn write_test_jar(name: &str, entries: &[(&str, &str)]) -> PathBuf {
        use std::io::Write;
        let path = std::env::temp_dir().join(format!(
            "ferrum-compat-{}-{name}.jar",
            std::process::id()
        ));
        let file = std::fs::File::create(&path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Stored);
        for (entry, text) in entries {
            writer.start_file(*entry, options).unwrap();
            writer.write_all(text.as_bytes()).unwrap();
        }
        writer.finish().unwrap();
        path
    }

    #[test]
    fn detects_fabric_mod_issues_and_sinytra_exception() {
        use crate::model::Loader;
        let jar = write_test_jar(
            "fabric",
            &[(
                "fabric.mod.json",
                r#"{"schemaVersion":1,"id":"test","version":"1.0","depends":{"minecraft":"~1.20.1","fabricloader":">=0.15.0"}}"#,
            )],
        );
        assert_eq!(
            check_mod_compatible(&jar, Loader::Fabric, "1.20.1", "0.16.14", false),
            None
        );
        assert_eq!(
            check_mod_compatible(&jar, Loader::Fabric, "1.21.1", "0.16.14", false),
            Some(ModCompatIssue::Minecraft("~1.20.1".to_owned()))
        );
        assert_eq!(
            check_mod_compatible(&jar, Loader::Fabric, "1.20.1", "0.14.0", false),
            Some(ModCompatIssue::LoaderVersion(">=0.15.0".to_owned()))
        );
        assert_eq!(
            check_mod_compatible(&jar, Loader::NeoForge, "1.20.1", "47.1.100", false),
            Some(ModCompatIssue::Loader("Fabric".to_owned()))
        );
        assert_eq!(
            check_mod_compatible(&jar, Loader::NeoForge, "1.20.1", "47.1.100", true),
            None
        );
        let _ = std::fs::remove_file(&jar);
    }

    #[test]
    fn detects_forge_and_multiloader_jars() {
        use crate::model::Loader;
        let forge = write_test_jar(
            "forge",
            &[
                (
                    "META-INF/mods.toml",
                    "[[dependencies.demo]]\nmodId=\"forge\"\nmandatory=true\nversionRange=\"[47,)\"\n[[dependencies.demo]]\nmodId=\"minecraft\"\nmandatory=true\nversionRange=\"[1.20.1,1.21)\"\n",
                ),
            ],
        );
        assert_eq!(
            check_mod_compatible(&forge, Loader::Forge, "1.20.1", "47.4.29", false),
            None
        );
        assert_eq!(
            check_mod_compatible(&forge, Loader::Forge, "1.21.1", "50.1.0", false),
            Some(ModCompatIssue::Minecraft("[1.20.1,1.21)".to_owned()))
        );
        assert_eq!(
            check_mod_compatible(&forge, Loader::Fabric, "1.20.1", "0.16.14", false),
            Some(ModCompatIssue::Loader("Forge".to_owned()))
        );
        let _ = std::fs::remove_file(&forge);

        let multi = write_test_jar(
            "multi",
            &[
                ("fabric.mod.json", r#"{"id":"demo","depends":{"minecraft":">=1.20"}}"#),
                (
                    "META-INF/mods.toml",
                    "[[dependencies.demo]]\nmodId=\"minecraft\"\nmandatory=true\nversionRange=\"[1.20,)\"\n",
                ),
            ],
        );
        assert_eq!(
            check_mod_compatible(&multi, Loader::Forge, "1.20.1", "47.4.29", false),
            None
        );
        assert_eq!(
            check_mod_compatible(&multi, Loader::Fabric, "1.20.1", "0.16.14", false),
            None
        );
        let _ = std::fs::remove_file(&multi);
    }
}

fn clean_toml_value(value: &str) -> String {
    let value = value.split('#').next().unwrap_or(value).trim();
    if value.starts_with('[') && value.ends_with(']') {
        return value
            .trim_start_matches('[')
            .trim_end_matches(']')
            .split(',')
            .map(|part| part.trim().trim_matches('"').trim_matches('\''))
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(", ");
    }
    value.trim_matches('"').trim_matches('\'').to_owned()
}
