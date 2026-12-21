
use crate::model::{Instance, Loader, Paths};
use crate::modrinth::{self, ContentEntry, SearchHit, SearchResponse};
use crate::net::Http;
use serde::{Deserialize, Deserializer};
use std::collections::HashSet;
use std::path::Path;

const API: &str = "https://api.curseforge.com/v1";

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfPagination {
    #[serde(default)]
    total_count: u32,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfSearch {
    #[serde(default)]
    data: Vec<CfMod>,
    #[serde(default)]
    pagination: CfPagination,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfMod {
    #[serde(default)]
    id: u64,
    #[serde(default, deserialize_with = "null_string")]
    name: String,
    #[serde(default, deserialize_with = "null_string")]
    slug: String,
    #[serde(default, deserialize_with = "null_string")]
    summary: String,
    #[serde(default)]
    download_count: u64,
    #[serde(default)]
    favorite_count: u64,
    #[serde(default)]
    logo: Option<CfLogo>,
    #[serde(default)]
    categories: Vec<CfCategory>,
    #[serde(default)]
    authors: Vec<CfAuthor>,
    #[serde(default, deserialize_with = "null_string")]
    date_modified: String,
    #[serde(default, deserialize_with = "null_string")]
    date_created: String,
    #[serde(default, deserialize_with = "null_string")]
    date_released: String,
    #[serde(default, deserialize_with = "null_string")]
    description: String,
    #[serde(default)]
    links: Option<CfLinks>,
    #[serde(default)]
    screenshots: Option<Vec<CfScreenshot>>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfLinks {
    #[serde(default, deserialize_with = "null_string")]
    wiki_url: String,
    #[serde(default, deserialize_with = "null_string")]
    issues_url: String,
    #[serde(default, deserialize_with = "null_string")]
    source_url: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfScreenshot {
    #[serde(default, deserialize_with = "null_string")]
    title: String,
    #[serde(default, deserialize_with = "null_string")]
    description: String,
    #[serde(default, deserialize_with = "null_string")]
    thumbnail_url: String,
    #[serde(default, deserialize_with = "null_string")]
    url: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfLogo {
    #[serde(default, deserialize_with = "null_string")]
    thumbnail_url: String,
    #[serde(default, deserialize_with = "null_string")]
    url: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfCategory {
    #[serde(default)]
    id: u64,
    #[serde(default, deserialize_with = "null_string")]
    name: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
struct CfCategoriesResponse {
    #[serde(default)]
    data: Vec<CfCategory>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfAuthor {
    #[serde(default, deserialize_with = "null_string")]
    name: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
struct CfDescriptionResponse {
    #[serde(default, deserialize_with = "null_string")]
    data: String,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfModResponse {
    #[serde(default)]
    data: CfMod,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfFilesResponse {
    #[serde(default)]
    data: Vec<CfFile>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfFile {
    #[serde(default)]
    id: u64,
    #[serde(default, deserialize_with = "null_string")]
    display_name: String,
    #[serde(default, deserialize_with = "null_string")]
    file_name: String,
    #[serde(default, deserialize_with = "null_string")]
    file_date: String,
    #[serde(default)]
    file_length: u64,
    #[serde(default)]
    download_count: u64,
    #[serde(default)]
    release_type: u32,
    #[serde(default)]
    download_url: Option<String>,
    #[serde(default, deserialize_with = "null_string_list")]
    game_versions: Vec<String>,
    #[serde(default)]
    dependencies: Vec<CfDependency>,
}

#[derive(Deserialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
struct CfDependency {
    #[serde(default)]
    mod_id: u64,
    #[serde(default)]
    relation_type: u32,
}

fn null_string<'de, D>(deserializer: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(deserializer)?.unwrap_or_default())
}

fn null_string_list<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<Vec<String>>::deserialize(deserializer)?.unwrap_or_default())
}

fn headers(key: &str) -> Vec<(&'static str, String)> {
    vec![
        ("x-api-key", key.trim().to_owned()),
        ("Accept", "application/json".to_owned()),
    ]
}

fn friendly(error: String) -> String {
    if error.contains("403") || error.to_lowercase().contains("api key") {
        "CurseForge API key is missing or invalid. Add a valid key in Settings → Resources."
            .to_owned()
    } else {
        error
    }
}

fn get_json<T: for<'de> Deserialize<'de>>(http: &Http, url: &str, key: &str) -> Result<T, String> {
    let owned = headers(key);
    let refs: Vec<(&str, &str)> = owned
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    http.get_json_headers(url, &refs).map_err(friendly)
}

fn class_id(project_type: &str) -> Option<u32> {
    match project_type {
        "mod" => Some(6),
        "datapack" => Some(6945),
        "resourcepack" => Some(12),
        "shader" => Some(6552),
        "modpack" => Some(4471),
        _ => None,
    }
}

pub fn loader_type(loader: Loader) -> Option<u32> {
    match loader {
        Loader::Forge => Some(1),
        Loader::Fabric => Some(4),
        Loader::Quilt => Some(5),
        Loader::NeoForge => Some(6),
        Loader::Vanilla => None,
        Loader::Horizon => None,
    }
}

pub fn supported(project_type: &str) -> bool {
    matches!(project_type, "mod" | "resourcepack" | "shader")
}

#[allow(clippy::too_many_arguments)]
pub fn search(
    http: &Http,
    key: &str,
    query: &str,
    project_type: &str,
    mc: &str,
    loader: Loader,
    sort: u32,
    offset: u32,
    limit: u32,
    category_id: Option<&str>,
) -> Result<SearchResponse, String> {
    if key.trim().is_empty() {
        return Err("CurseForge API key is missing. Add it in Settings → Resources.".to_owned());
    }
    let Some(class_id) = class_id(project_type) else {
        return Err("This content type is not available on CurseForge.".to_owned());
    };
    let mut url = format!(
        "{API}/mods/search?gameId=432&classId={class_id}&index={offset}&pageSize={limit}&sortField={sort}&sortOrder=desc"
    );
    if !query.trim().is_empty() {
        url.push_str(&format!("&searchFilter={}", urlencoding::encode(query)));
    }
    if let Some(category_id) = category_id {
        if let Ok(category_id) = category_id.parse::<u32>() {
            url.push_str(&format!("&categoryId={category_id}"));
        }
    }
    if supported(project_type) {
        url.push_str(&format!("&gameVersion={}", urlencoding::encode(mc)));
        if project_type == "mod" {
            if let Some(loader_type) = loader_type(loader) {
                url.push_str(&format!("&modLoaderType={loader_type}"));
            }
        }
    }
    let response: CfSearch = get_json(http, &url, key)?;
    let hits = response
        .data
        .into_iter()
        .map(|item| {
            let icon = item
                .logo
                .and_then(|logo| (!logo.thumbnail_url.is_empty()).then_some(logo.thumbnail_url));
            SearchHit {
                project_id: format!("cf:{}", item.id),
                slug: item.slug,
                title: item.name,
                description: item.summary,
                project_type: project_type.to_owned(),
                author: item
                    .authors
                    .first()
                    .map(|author| author.name.clone())
                    .unwrap_or_default(),
                downloads: item.download_count,
                follows: item.favorite_count,
                categories: item
                    .categories
                    .into_iter()
                    .map(|category| category.name)
                    .collect(),
                icon_url: icon,
                versions: Vec::new(),
                date_modified: item.date_modified,
                client_side: String::new(),
                server_side: String::new(),
            }
        })
        .collect();
    Ok(SearchResponse {
        hits,
        total_hits: response.pagination.total_count,
    })
}

pub fn categories(
    http: &Http,
    key: &str,
    project_type: &str,
) -> Result<Vec<(String, String)>, String> {
    if key.trim().is_empty() {
        return Err("CurseForge API key is missing.".to_owned());
    }
    let Some(class_id) = class_id(project_type) else {
        return Ok(Vec::new());
    };
    let url = format!("{API}/categories?gameId=432&classId={class_id}");
    let response: CfCategoriesResponse = get_json(http, &url, key)?;
    let mut categories: Vec<(String, String)> = response
        .data
        .into_iter()
        .filter(|category| !category.name.trim().is_empty())
        .map(|category| (category.id.to_string(), category.name))
        .collect();
    categories.sort_by(|a, b| a.1.to_lowercase().cmp(&b.1.to_lowercase()));
    Ok(categories)
}

fn parse_id(project_id: &str) -> u64 {
    project_id
        .strip_prefix("cf:")
        .unwrap_or(project_id)
        .parse()
        .unwrap_or(0)
}

pub fn project(
    http: &Http,
    key: &str,
    project_id: &str,
    project_type: &str,
) -> Result<modrinth::Project, String> {
    let id = parse_id(project_id);
    let url = format!("{API}/mods/{id}");
    let response: CfModResponse = get_json(http, &url, key)?;
    let item = response.data;
    let description_html = get_json::<CfDescriptionResponse>(
        http,
        &format!("{API}/mods/{id}/description"),
        key,
    )
    .map(|response| response.data)
    .unwrap_or_default();
    let body_source = if description_html.trim().is_empty() {
        item.description.as_str()
    } else {
        description_html.as_str()
    };
    let icon = item.logo.and_then(|logo| {
        if !logo.url.trim().is_empty() {
            Some(logo.url)
        } else if !logo.thumbnail_url.trim().is_empty() {
            Some(logo.thumbnail_url)
        } else {
            None
        }
    });
    let gallery = item
        .screenshots
        .unwrap_or_default()
        .into_iter()
        .filter_map(|shot| {
            let url = if !shot.url.trim().is_empty() {
                shot.url
            } else {
                shot.thumbnail_url
            };
            if url.trim().is_empty() {
                return None;
            }
            Some(modrinth::GalleryImage {
                url,
                featured: false,
                title: (!shot.title.trim().is_empty()).then_some(shot.title),
                description: (!shot.description.trim().is_empty()).then_some(shot.description),
            })
        })
        .collect();
    let clean_url = |value: String| {
        let trimmed = value.trim().to_owned();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    };
    let links = item.links.unwrap_or_default();
    let published = if !item.date_released.trim().is_empty() {
        item.date_released
    } else {
        item.date_created
    };
    Ok(modrinth::Project {
        id: project_id.to_owned(),
        title: item.name,
        icon_url: icon,
        project_type: project_type.to_owned(),
        description: plain_text(&item.summary),
        body: html_to_markdown(body_source),
        categories: item.categories.into_iter().map(|c| c.name).collect(),
        downloads: item.download_count,
        followers: item.favorite_count,
        updated: item.date_modified,
        published,
        source_url: clean_url(links.source_url),
        issues_url: clean_url(links.issues_url),
        wiki_url: clean_url(links.wiki_url),
        gallery,
        ..Default::default()
    })
}

pub fn versions(
    http: &Http,
    key: &str,
    project_id: &str,
    mc: &str,
    project_type: &str,
    loader: Loader,
) -> Result<Vec<modrinth::Version>, String> {
    let id = parse_id(project_id);
    let mut url = format!("{API}/mods/{id}/files?index=0&pageSize=50");
    if supported(project_type) {
        url.push_str(&format!("&gameVersion={}", urlencoding::encode(mc)));
        if project_type == "mod" {
            if let Some(loader_type) = loader_type(loader) {
                url.push_str(&format!("&modLoaderType={loader_type}"));
            }
        }
    }
    let response: CfFilesResponse = get_json(http, &url, key)?;
    let fallback_loader = if project_type == "mod" {
        match loader {
            Loader::Forge => Some("forge".to_owned()),
            Loader::NeoForge => Some("neoforge".to_owned()),
            Loader::Fabric => Some("fabric".to_owned()),
            Loader::Quilt => Some("quilt".to_owned()),
            _ => None,
        }
    } else {
        None
    };
    let mut versions: Vec<modrinth::Version> = response
        .data
        .into_iter()
        .map(|file| {
            let url = file.download_url.clone().unwrap_or_default();
            let mut game_versions: Vec<String> = Vec::new();
            let mut loaders: Vec<String> = Vec::new();
            for value in file.game_versions {
                let trimmed = value.trim();
                if trimmed.is_empty() {
                    continue;
                }
                let lower = trimmed.to_lowercase();
                let loader_slug = match lower.as_str() {
                    "forge" | "minecraft forge" => Some("forge"),
                    "neoforge" | "neo forge" => Some("neoforge"),
                    "fabric" => Some("fabric"),
                    "quilt" => Some("quilt"),
                    _ => None,
                };
                if lower == "client" || lower == "server" {
                    continue;
                }
                if let Some(slug) = loader_slug {
                    if !loaders.iter().any(|existing| existing == slug) {
                        loaders.push(slug.to_owned());
                    }
                } else if !game_versions.iter().any(|existing| existing == trimmed) {
                    game_versions.push(trimmed.to_owned());
                }
            }
            if loaders.is_empty() {
                if let Some(loader) = &fallback_loader {
                    loaders.push(loader.clone());
                }
            }
            let version_type = match file.release_type {
                2 => "beta",
                3 => "alpha",
                _ => "release",
            }
            .to_owned();
            modrinth::Version {
                id: format!("cf:{}", file.id),
                project_id: project_id.to_owned(),
                author_id: String::new(),
                name: file.display_name.clone(),
                version_number: file.display_name,
                version_type,
                game_versions,
                loaders,
                files: vec![modrinth::VersionFile {
                    url,
                    filename: file.file_name,
                    primary: true,
                    size: file.file_length,
                    hashes: modrinth::Hashes::default(),
                }],
                dependencies: file
                    .dependencies
                    .into_iter()
                    .filter(|dependency| dependency.relation_type == 3)
                    .map(|dependency| modrinth::Dependency {
                        version_id: None,
                        project_id: Some(format!("cf:{}", dependency.mod_id)),
                        dependency_type: "required".to_owned(),
                    })
                    .collect(),
                date_published: file.file_date,
                downloads: file.download_count,
                changelog: None,
            }
        })
        .collect();
    versions.retain(|version| !version.files.is_empty() && !version.files[0].url.is_empty());
    Ok(versions)
}

/// Convert CurseForge HTML descriptions into lightweight markdown that the
/// project page renderer can display with headings, paragraphs and links.
fn html_to_markdown(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut chars = html.chars().peekable();
    let mut anchor_href: Option<String> = None;
    let mut pre_depth = 0usize;
    while let Some(ch) = chars.next() {
        match ch {
            '<' => {
                let mut tag = String::new();
                while let Some(&next) = chars.peek() {
                    if next == '>' || tag.len() > 512 {
                        break;
                    }
                    tag.push(next);
                    chars.next();
                }
                if chars.peek() == Some(&'>') {
                    chars.next();
                }
                let trimmed = tag.trim();
                let closing = trimmed.starts_with('/');
                let name: String = trimmed
                    .trim_start_matches('/')
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect::<String>()
                    .to_lowercase();
                if name == "br" {
                    out.push('\n');
                    continue;
                }
                if let Some(level) = name
                    .strip_prefix('h')
                    .and_then(|rest| rest.parse::<usize>().ok())
                    .filter(|level| (1..=6).contains(level))
                {
                    if !closing {
                        ensure_newlines(&mut out, 2);
                        for _ in 0..level {
                            out.push('#');
                        }
                        out.push(' ');
                    } else {
                        ensure_newlines(&mut out, 2);
                    }
                    continue;
                }
                match name.as_str() {
                    "p" | "div" | "section" | "article" | "blockquote" => {
                        ensure_newlines(&mut out, 2);
                    }
                    "ul" | "ol" => {
                        ensure_newlines(&mut out, 2);
                    }
                    "li" => {
                        if closing {
                            out.push('\n');
                        } else {
                            ensure_newlines(&mut out, 1);
                            out.push_str("- ");
                        }
                    }
                    "pre" => {
                        if closing {
                            pre_depth = pre_depth.saturating_sub(1);
                            ensure_newlines(&mut out, 2);
                        } else {
                            pre_depth += 1;
                            ensure_newlines(&mut out, 2);
                            out.push_str("```\n");
                        }
                    }
                    "strong" | "b" => out.push_str("**"),
                    "em" | "i" => out.push('*'),
                    "code" => {
                        if pre_depth == 0 {
                            out.push('`');
                        }
                    }
                    "a" => {
                        if closing {
                            if let Some(href) = anchor_href.take() {
                                out.push_str("](");
                                out.push_str(&href);
                                out.push(')');
                            }
                        } else if let Some(href) =
                            crate::modrinth::html_attr(trimmed, "href")
                        {
                            let href = href.trim().to_owned();
                            if href.starts_with("http://") || href.starts_with("https://") {
                                anchor_href = Some(href);
                                out.push('[');
                            }
                        }
                    }
                    "img" => {
                        if !closing {
                            let src = crate::modrinth::html_attr(trimmed, "data-src")
                                .or_else(|| crate::modrinth::html_attr(trimmed, "src"));
                            if let Some(src) = src {
                                let src = src.trim();
                                let src = if src.starts_with("//") {
                                    format!("https:{src}")
                                } else {
                                    src.to_owned()
                                };
                                if src.starts_with("http://") || src.starts_with("https://") {
                                    ensure_newlines(&mut out, 2);
                                    out.push_str("![](");
                                    out.push_str(&src);
                                    out.push_str(")\n\n");
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            '&' => {
                let mut entity = String::new();
                while let Some(&next) = chars.peek() {
                    if next == ';' || entity.len() > 10 {
                        break;
                    }
                    entity.push(next);
                    chars.next();
                }
                if chars.peek() == Some(&';') {
                    chars.next();
                }
                out.push(match entity.as_str() {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    "nbsp" => ' ',
                    _ => ' ',
                });
            }
            '\r' => {}
            '\n' | '\t' => out.push(' '),
            other => out.push(other),
        }
    }
    // Collapse runs of spaces inside lines and more than one blank line.
    let mut cleaned = String::with_capacity(out.len());
    let mut blank_lines = 0usize;
    for raw_line in out.lines() {
        let mut line = String::new();
        let mut last_space = false;
        for ch in raw_line.chars() {
            if ch == ' ' || ch == '\t' {
                if !last_space {
                    line.push(' ');
                }
                last_space = true;
            } else {
                line.push(ch);
                last_space = false;
            }
        }
        let line = line.trim_end().to_owned();
        if line.trim().is_empty() {
            blank_lines += 1;
            if blank_lines > 1 {
                continue;
            }
            cleaned.push('\n');
        } else {
            blank_lines = 0;
            cleaned.push_str(&line);
            cleaned.push('\n');
        }
    }
    cleaned.trim().to_owned()
}

fn ensure_newlines(out: &mut String, count: usize) {
    let trailing = out.chars().rev().take_while(|ch| *ch == '\n').count();
    for _ in trailing..count {
        out.push('\n');
    }
}

pub fn install(
    http: &Http,
    key: &str,
    paths: &Paths,
    inst: &Instance,
    project_id: &str,
    file_id: Option<&str>,
    title: &str,
    icon_url: Option<&str>,
    project_type: &str,
) -> Result<String, String> {
    let mut entries = modrinth::read_entries(paths, inst);
    let mut visited = HashSet::new();
    let installed = install_one(
        http,
        key,
        paths,
        inst,
        project_id,
        file_id,
        title,
        icon_url,
        project_type,
        &mut entries,
        &mut visited,
    )?;
    modrinth::write_entries(paths, inst, &entries)?;
    Ok(installed)
}

#[allow(clippy::too_many_arguments)]
fn install_one(
    http: &Http,
    key: &str,
    paths: &Paths,
    inst: &Instance,
    project_id: &str,
    file_id: Option<&str>,
    title: &str,
    icon_url: Option<&str>,
    project_type: &str,
    entries: &mut Vec<ContentEntry>,
    visited: &mut HashSet<String>,
) -> Result<String, String> {
    let all = versions(http, key, project_id, &inst.mc, project_type, inst.loader)?;
    let version = match file_id {
        Some(file_id) => all
            .into_iter()
            .find(|version| version.id == format!("cf:{file_id}"))
            .ok_or_else(|| "Selected file is no longer available".to_owned())?,
        None => all
            .into_iter()
            .next()
            .ok_or_else(|| "No compatible CurseForge file found".to_owned())?,
    };
    if !visited.insert(version.id.clone()) {
        return Ok(format!("Installed {title}"));
    }
    let file = version
        .files
        .first()
        .ok_or_else(|| format!("{title} has no downloadable file"))?;
    if file.url.is_empty() {
        return Err(format!(
            "{title}: the author disabled third-party downloads, install it from the CurseForge site"
        ));
    }
    let file_name = Path::new(&file.filename)
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "download.jar".to_owned());
    let dir = paths
        .instance_dir(inst)
        .join(modrinth::content_dir(project_type));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join(&file_name);
    http.download(
        &file.url,
        &target,
        None,
        (file.size > 0).then_some(file.size),
        &mut |_| {},
    )?;
    if let Some(index) = entries
        .iter()
        .position(|entry| entry.project_id == project_id)
    {
        let old = entries.remove(index);
        if old.file_name != file_name {
            let _ = std::fs::remove_file(dir.join(old.file_name));
        }
    }
    entries.push(ContentEntry {
        project_id: project_id.to_owned(),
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

    for dependency in &version.dependencies {
        let Some(dependency_id) = &dependency.project_id else {
            continue;
        };
        let info = project(http, key, dependency_id, "mod");
        let dep_title = info
            .as_ref()
            .map(|project| project.title.clone())
            .unwrap_or_else(|_| dependency_id.clone());
        let dep_icon = info.ok().and_then(|project| project.icon_url);
        let _ = install_one(
            http,
            key,
            paths,
            inst,
            dependency_id,
            None,
            &dep_title,
            dep_icon.as_deref(),
            "mod",
            entries,
            visited,
        );
    }
    Ok(format!("Installed {title} {}", version.version_number))
}

fn plain_text(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    let mut in_tag = false;
    let mut chars = html.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if matches!(chars.peek(), Some(' ')) {
                    text.push(' ');
                }
            }
            _ if in_tag => {}
            '&' => {
                let mut entity = String::new();
                while let Some(&next) = chars.peek() {
                    if next == ';' || entity.len() > 10 {
                        break;
                    }
                    entity.push(next);
                    chars.next();
                }
                if chars.peek() == Some(&';') {
                    chars.next();
                }
                text.push(match entity.as_str() {
                    "amp" => '&',
                    "lt" => '<',
                    "gt" => '>',
                    "quot" => '"',
                    "apos" => '\'',
                    "nbsp" => ' ',
                    _ => ' ',
                });
            }
            '\n' | '\r' | '\t' => text.push(' '),
            _ => text.push(ch),
        }
    }
    let mut cleaned = String::with_capacity(text.len());
    let mut last_space = false;
    for ch in text.chars() {
        if ch == ' ' {
            if !last_space {
                cleaned.push(ch);
            }
            last_space = true;
        } else {
            cleaned.push(ch);
            last_space = false;
        }
    }
    cleaned.trim().to_owned()
}
