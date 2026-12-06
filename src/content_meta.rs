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
