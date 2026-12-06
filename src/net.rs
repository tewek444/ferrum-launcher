use serde::de::DeserializeOwned;
use sha1::{Digest, Sha1};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;
use ureq::{Agent, AgentBuilder};

pub struct Http {
    agents: Vec<Agent>,
    pub proxy: Option<String>,
}

impl Http {
    pub fn new() -> Self {
        let proxy = detect_proxy();
        let mut agents = Vec::new();
        if let Some(p) = &proxy {
            if let Ok(agent) = build_agent(Some(p)) {
                agents.push(agent);
            }
        }
        if let Ok(agent) = build_agent(None) {
            agents.push(agent);
        }
        Self { agents, proxy }
    }

    pub fn get_text(&self, url: &str) -> Result<String, String> {
        let mut last = String::from("no HTTP client");
        for agent in &self.agents {
            for attempt in 0..2 {
                match agent.get(url).call() {
                    Ok(resp) => match resp.into_string() {
                        Ok(text) => return Ok(text),
                        Err(e) => last = format!("{url}: read error: {e}"),
                    },
                    Err(e) => {
                        last = format!("{url}: {e}");
                        if attempt == 0 {
                            std::thread::sleep(Duration::from_millis(400));
                        }
                    }
                }
            }
        }
        Err(last)
    }

    pub fn get_json<T: DeserializeOwned>(&self, url: &str) -> Result<T, String> {
        let text = self.get_text(url)?;
        serde_json::from_str(&text).map_err(|e| format!("{url}: invalid JSON: {e}"))
    }

    pub fn get_text_headers(&self, url: &str, headers: &[(&str, &str)]) -> Result<String, String> {
        let mut last = String::from("no HTTP client");
        for agent in &self.agents {
            for attempt in 0..2 {
                let mut request = agent.get(url);
                for (name, value) in headers {
                    request = request.set(name, value);
                }
                match request.call() {
                    Ok(resp) => match resp.into_string() {
                        Ok(text) => return Ok(text),
                        Err(e) => last = format!("{url}: read error: {e}"),
                    },
                    Err(e) => {
                        last = format!("{url}: {e}");
                        if attempt == 0 {
                            std::thread::sleep(Duration::from_millis(400));
                        }
                    }
                }
            }
        }
        Err(last)
    }

    pub fn get_json_headers<T: DeserializeOwned>(
        &self,
        url: &str,
        headers: &[(&str, &str)],
    ) -> Result<T, String> {
        let text = self.get_text_headers(url, headers)?;
        serde_json::from_str(&text).map_err(|e| format!("{url}: invalid JSON: {e}"))
    }

    pub fn post_json<T: DeserializeOwned>(&self, url: &str, body: &str) -> Result<T, String> {
        let mut last = String::from("no HTTP client");
        for agent in &self.agents {
            for attempt in 0..2 {
                match agent
                    .post(url)
                    .set("Content-Type", "application/json")
                    .send_string(body)
                {
                    Ok(response) => match response.into_string() {
                        Ok(text) => {
                            return serde_json::from_str(&text)
                                .map_err(|error| format!("{url}: invalid JSON: {error}"));
                        }
                        Err(error) => last = format!("{url}: read error: {error}"),
                    },
                    Err(error) => {
                        last = format!("{url}: {error}");
                        if attempt == 0 {
                            std::thread::sleep(Duration::from_millis(400));
                        }
                    }
                }
            }
        }
        Err(last)
    }

    pub fn get_bytes(&self, url: &str) -> Result<Vec<u8>, String> {
        let mut last = String::from("no HTTP client");
        for agent in &self.agents {
            for attempt in 0..2 {
                match agent.get(url).call() {
                    Ok(resp) => {
                        let mut reader = resp.into_reader();
                        let mut bytes = Vec::new();
                        match reader.read_to_end(&mut bytes) {
                            Ok(_) => return Ok(bytes),
                            Err(e) => last = format!("{url}: read error: {e}"),
                        }
                    }
                    Err(e) => {
                        last = format!("{url}: {e}");
                        if attempt == 0 {
                            std::thread::sleep(Duration::from_millis(300));
                        }
                    }
                }
            }
        }
        Err(last)
    }

    /// Downloads `url` into `dest`, optionally checking SHA-1 and size.
    /// The callback receives the number of bytes downloaded so far.
    pub fn download(
        &self,
        url: &str,
        dest: &Path,
        expected_sha1: Option<&str>,
        expected_size: Option<u64>,
        progress: &mut dyn FnMut(u64),
    ) -> Result<(), String> {
        let mut last = String::from("no HTTP client");
        for agent in &self.agents {
            for attempt in 0..3 {
                match download_once(agent, url, dest, expected_sha1, expected_size, progress) {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        last = e;
                        if attempt < 2 {
                            std::thread::sleep(Duration::from_millis(300 * (attempt + 1) as u64));
                        }
                    }
                }
            }
        }
        Err(format!("{url}: {last}"))
    }
}

fn build_agent(proxy: Option<&str>) -> Result<Agent, ureq::Error> {
    let mut builder = AgentBuilder::new()
        .user_agent("FerrumLauncher/0.1 (pure Rust Minecraft launcher)")
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(120));
    if let Some(proxy) = proxy {
        builder = builder.proxy(ureq::Proxy::new(proxy)?);
    }
    Ok(builder.build())
}

fn download_once(
    agent: &Agent,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
    expected_size: Option<u64>,
    progress: &mut dyn FnMut(u64),
) -> Result<(), String> {
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
    }
    let part: PathBuf = dest.with_extension("ferrum-part");
    let _ = std::fs::remove_file(&part);

    let resp = agent.get(url).call().map_err(|e| e.to_string())?;
    let mut reader = resp.into_reader();
    let mut file =
        std::fs::File::create(&part).map_err(|e| format!("create {}: {e}", part.display()))?;
    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 128 * 1024];
    let mut total = 0u64;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("read {url}: {e}"))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        file.write_all(&buf[..n])
            .map_err(|e| format!("write {}: {e}", part.display()))?;
        total += n as u64;
        progress(total);
    }
    file.flush().ok();
    drop(file);

    if let Some(size) = expected_size {
        if total != size {
            let _ = std::fs::remove_file(&part);
            return Err(format!("size mismatch: got {total}, expected {size}"));
        }
    }
    if let Some(expected) = expected_sha1 {
        let got = hex(&hasher.finalize());
        if !got.eq_ignore_ascii_case(expected) {
            let _ = std::fs::remove_file(&part);
            return Err(format!("sha1 mismatch: got {got}, expected {expected}"));
        }
    }

    let _ = std::fs::remove_file(dest);
    std::fs::rename(&part, dest).map_err(|e| format!("rename to {}: {e}", dest.display()))?;
    Ok(())
}

pub fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        use std::fmt::Write as _;
        let _ = write!(s, "{b:02x}");
    }
    s
}

pub fn sha1_file(path: &Path) -> Option<String> {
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
    Some(hex(&hasher.finalize()))
}

/// Best-effort detection of a usable HTTP proxy:
/// env vars first, then the Windows per-user proxy settings.
pub fn detect_proxy() -> Option<String> {
    for key in [
        "HTTPS_PROXY",
        "https_proxy",
        "HTTP_PROXY",
        "http_proxy",
        "ALL_PROXY",
        "all_proxy",
    ] {
        if let Ok(v) = std::env::var(key) {
            let v = v.trim();
            if !v.is_empty() {
                return Some(normalize_proxy(v));
            }
        }
    }

    #[cfg(windows)]
    {
        let enabled = reg_value("ProxyEnable");
        let server = reg_value("ProxyServer");
        if enabled.as_deref() == Some("0x1") {
            if let Some(server) = server {
                let server = server.trim().trim_matches('"').to_owned();
                if server.is_empty() {
                    return None;
                }
                // Per-protocol form: "http=host:port;https=host:port"
                if server.contains('=') {
                    for part in server.split(';') {
                        let mut kv = part.splitn(2, '=');
                        let scheme = kv.next().unwrap_or("").trim();
                        let value = kv.next().unwrap_or("").trim();
                        if (scheme.eq_ignore_ascii_case("http")
                            || scheme.eq_ignore_ascii_case("https"))
                            && !value.is_empty()
                        {
                            return Some(normalize_proxy(value));
                        }
                    }
                } else {
                    return Some(normalize_proxy(&server));
                }
            }
        }
    }
    None
}

fn normalize_proxy(value: &str) -> String {
    if value.contains("://") {
        value.to_owned()
    } else {
        format!("http://{value}")
    }
}

#[cfg(windows)]
fn reg_value(name: &str) -> Option<String> {
    let mut command = std::process::Command::new("reg");
    command.args([
        "query",
        r"HKCU\Software\Microsoft\Windows\CurrentVersion\Internet Settings",
        "/v",
        name,
    ]);
    crate::win::hide_console(&mut command);
    let output = command.output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout);
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with(name) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                // name, REG_SZ/REG_DWORD, value... (values may contain spaces)
                return Some(parts[2..].join(" "));
            }
        }
    }
    None
}
