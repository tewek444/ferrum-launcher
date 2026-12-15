use crate::mc;
use crate::model::{Instance, Paths};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct ServerConfig {
    #[serde(default)]
    pub folder: String,
    #[serde(default)]
    pub jar: String,
    #[serde(default)]
    pub java_path: String,
    #[serde(default = "default_memory")]
    pub memory_mb: u32,
    #[serde(default)]
    pub jvm_args: String,
    #[serde(default = "default_args")]
    pub server_args: String,
}

fn default_memory() -> u32 {
    4096
}

fn default_args() -> String {
    "nogui".to_owned()
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            folder: String::new(),
            jar: String::new(),
            java_path: String::new(),
            memory_mb: default_memory(),
            jvm_args: String::new(),
            server_args: default_args(),
        }
    }
}

impl ServerConfig {
    pub fn config_path(paths: &Paths, inst: &Instance) -> PathBuf {
        paths.instance_dir(inst).join("server.json")
    }

    pub fn default_folder(paths: &Paths, inst: &Instance) -> PathBuf {
        paths.instance_dir(inst).join("server")
    }

    pub fn load(paths: &Paths, inst: &Instance) -> Self {
        let path = Self::config_path(paths, inst);
        let mut config = std::fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<ServerConfig>(&text).ok())
            .unwrap_or_default();
        if config.folder.trim().is_empty() {
            config.folder = Self::default_folder(paths, inst).display().to_string();
        }
        if config.jar.trim().is_empty() {
            let folder = std::path::PathBuf::from(config.folder.trim());
            if let Some(jar) = detect_jar(&folder) {
                config.jar = jar
                    .strip_prefix(&folder)
                    .unwrap_or(&jar)
                    .display()
                    .to_string();
            }
        }
        if config.memory_mb < 1024 {
            config.memory_mb = default_memory();
        }
        config
    }

    pub fn save(&self, paths: &Paths, inst: &Instance) -> Result<(), String> {
        let path = Self::config_path(paths, inst);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::write(path, text).map_err(|e| e.to_string())
    }

    pub fn folder_path(&self, paths: &Paths, inst: &Instance) -> PathBuf {
        let folder = self.folder.trim();
        if folder.is_empty() {
            Self::default_folder(paths, inst)
        } else {
            PathBuf::from(folder)
        }
    }
}

#[derive(Clone, Copy, Default)]
pub struct MetricPoint {
    pub cpu: f32,
    pub mem_mb: f32,
    pub net_in: f32,
    pub net_out: f32,
}

pub struct ServerMetrics {
    pub address: String,
    pub gamemode: String,
    pub cpu: f32,
    pub mem_mb: f64,
    pub net_in: f64,
    pub net_out: f64,
    pub disk_used: u64,
    pub disk_total: u64,
    pub history: VecDeque<MetricPoint>,
    previous: Option<(u64, u64, u64)>,
    sampled_at: Instant,
    disk_at: Instant,
}

pub fn server_summary(folder: &Path) -> (String, String) {
    let props = read_properties(folder);
    let port = props
        .get("server-port")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .unwrap_or("25565");
    let ip = props
        .get("server-ip")
        .map(|value| value.trim())
        .filter(|value| !value.is_empty() && *value != "0.0.0.0")
        .unwrap_or("127.0.0.1");
    let gamemode = props
        .get("gamemode")
        .map(|value| capitalize(value.trim()))
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "Survival".to_owned());
    (format!("{ip}:{port}"), gamemode)
}

impl ServerMetrics {
    pub fn new(folder: &Path) -> Self {
        let (address, gamemode) = server_summary(folder);
        let disk_total = crate::win::disk_space(folder)
            .map(|(total, _free)| total)
            .unwrap_or(0);
        Self {
            address,
            gamemode,
            cpu: 0.0,
            mem_mb: 0.0,
            net_in: 0.0,
            net_out: 0.0,
            disk_used: 0,
            disk_total,
            history: VecDeque::with_capacity(120),
            previous: None,
            sampled_at: Instant::now() - Duration::from_secs(5),
            disk_at: Instant::now() - Duration::from_secs(5),
        }
    }

    pub fn sample(&mut self, root_pid: u32, folder: &Path) {
        let now = Instant::now();
        let elapsed = now.duration_since(self.sampled_at).as_secs_f64();
        if elapsed < 0.9 {
            return;
        }
        self.sampled_at = now;
        if let Some(stats) = crate::win::process_tree_stats(root_pid) {
            if let Some((prev_cpu, prev_read, prev_write)) = self.previous {
                let cores = std::thread::available_parallelism()
                    .map(|value| value.get() as f64)
                    .unwrap_or(1.0);
                let cpu_seconds = stats
                    .cpu_ticks
                    .saturating_sub(prev_cpu)
                    .min(10_000_000 * 60) as f64
                    / 10_000_000.0;
                self.cpu = (cpu_seconds / elapsed / cores * 100.0).clamp(0.0, 100.0) as f32;
                self.net_in = stats.io_read.saturating_sub(prev_read) as f64 / elapsed;
                self.net_out = stats.io_write.saturating_sub(prev_write) as f64 / elapsed;
            }
            self.mem_mb = stats.mem_bytes as f64 / 1_048_576.0;
            self.previous = Some((stats.cpu_ticks, stats.io_read, stats.io_write));
        }
        if now.duration_since(self.disk_at).as_secs() >= 5 {
            self.disk_at = now;
            self.disk_used = folder_size(folder);
            if let Some((total, _free)) = crate::win::disk_space(folder) {
                self.disk_total = total;
            }
        }
        if self.history.len() >= 120 {
            self.history.pop_front();
        }
        self.history.push_back(MetricPoint {
            cpu: self.cpu,
            mem_mb: self.mem_mb as f32,
            net_in: (self.net_in / 1_048_576.0) as f32,
            net_out: (self.net_out / 1_048_576.0) as f32,
        });
    }
}

fn capitalize(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn read_properties(folder: &Path) -> std::collections::HashMap<String, String> {
    let mut map = std::collections::HashMap::new();
    let Ok(text) = std::fs::read_to_string(folder.join("server.properties")) else {
        return map;
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with('!') {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            map.insert(key.trim().to_owned(), value.trim().to_owned());
        }
    }
    map
}

pub fn folder_size(path: &Path) -> u64 {
    let Ok(read) = std::fs::read_dir(path) else {
        return 0;
    };
    let mut total = 0u64;
    for entry in read.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            total = total.saturating_add(folder_size(&entry.path()));
        } else if file_type.is_file() {
            total = total.saturating_add(entry.metadata().map(|meta| meta.len()).unwrap_or(0));
        }
    }
    total
}

pub struct RunningServer {
    pub instance_id: String,
    pub child: Child,
    pub stdin: Option<ChildStdin>,
    pub logs: Arc<Mutex<VecDeque<String>>>,
    pub started: Instant,
    pub folder: PathBuf,
    pub pid: u32,
    pub metrics: ServerMetrics,
}

impl RunningServer {
    pub fn output(&self, limit: usize) -> Vec<String> {
        let logs = self.logs.lock().ok();
        let Some(logs) = logs else {
            return Vec::new();
        };
        logs.iter().rev().take(limit).rev().cloned().collect()
    }

    pub fn send_command(&mut self, command: &str) {
        if let Some(stdin) = self.stdin.as_mut() {
            let _ = writeln!(stdin, "{command}");
            let _ = stdin.flush();
        }
    }

    pub fn sample(&mut self) {
        self.metrics.sample(self.pid, &self.folder);
    }

    pub fn request_stop(&mut self) {
        if let Some(stdin) = self.stdin.as_mut() {
            let _ = stdin.write_all(b"stop\n");
            let _ = stdin.flush();
        }
    }

    pub fn kill(&mut self) {
        let _ = self.child.kill();
    }
}

pub fn detect_jar(folder: &Path) -> Option<PathBuf> {
    let preferred = [
        "server.jar",
        "fabric-server-launch.jar",
        "quilt-server-launch.jar",
        "minecraft_server.jar",
    ];
    for name in preferred {
        let path = folder.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    for name in ["run.bat", "run.cmd", "run.sh"] {
        let path = folder.join(name);
        if path.is_file() {
            return Some(path);
        }
    }
    let mut jars: Vec<PathBuf> = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .map(|ext| ext.eq_ignore_ascii_case("jar"))
                    .unwrap_or(false)
        })
        .collect();
    jars.sort_by(|a, b| {
        let a_name = a
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let b_name = b
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        let score = |name: &str| {
            if name.contains("server") {
                0
            } else if name.contains("paper") || name.contains("purpur") || name.contains("spigot") {
                1
            } else if name.contains("forge") || name.contains("neoforge") || name.contains("fabric")
            {
                2
            } else {
                3
            }
        };
        score(&a_name)
            .cmp(&score(&b_name))
            .then(a_name.cmp(&b_name))
    });
    jars.into_iter().next()
}

fn split_script_tokens(line: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quote: Option<char> = None;
    for ch in line.chars() {
        match quote {
            Some(open) => {
                if ch == open {
                    quote = None;
                } else {
                    current.push(ch);
                }
            }
            None => {
                if ch == '"' || ch == '\'' {
                    quote = Some(ch);
                } else if ch.is_whitespace() {
                    if !current.is_empty() {
                        tokens.push(std::mem::take(&mut current));
                    }
                } else {
                    current.push(ch);
                }
            }
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn script_java_invocation(
    script_text: &str,
    is_bat: bool,
    server_args: &str,
) -> Option<(String, Vec<String>)> {
    for raw in script_text.lines() {
        let line = raw.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        let lower = line.to_ascii_lowercase();
        if is_bat {
            if lower.starts_with("rem ")
                || lower.starts_with("rem\t")
                || lower.starts_with("@echo")
                || lower.starts_with("::")
                || lower.starts_with("pause")
                || lower.starts_with("set ")
                || lower.starts_with("cd ")
                || lower.starts_with("title ")
            {
                continue;
            }
        } else if line.starts_with('#') {
            continue;
        }
        let mut tokens = split_script_tokens(line);
        while let Some(first) = tokens.first() {
            let first_lower = first.to_ascii_lowercase();
            if first_lower == "call" || first_lower == "exec" || first_lower == "start" {
                tokens.remove(0);
            } else {
                break;
            }
        }
        if tokens.is_empty() {
            continue;
        }
        let program = tokens[0].clone();
        let base = Path::new(&program)
            .file_name()
            .map(|name| name.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        if !matches!(
            base.as_str(),
            "java" | "java.exe" | "javaw" | "javaw.exe"
        ) {
            continue;
        }
        if tokens[1..]
            .iter()
            .any(|token| token == "-version" || token == "-help" || token == "--version")
        {
            continue;
        }
        let mut args: Vec<String> = Vec::new();
        let mut had_placeholder = false;
        let mut has_nogui = false;
        for token in &tokens[1..] {
            if token == "%*" || token == "$@" || token == "$*" {
                had_placeholder = true;
                for arg in server_args.split_whitespace() {
                    if arg.eq_ignore_ascii_case("nogui") {
                        if has_nogui {
                            continue;
                        }
                        has_nogui = true;
                    }
                    args.push(arg.to_owned());
                }
            } else {
                if token.eq_ignore_ascii_case("nogui") {
                    has_nogui = true;
                }
                args.push(token.clone());
            }
        }
        if !had_placeholder {
            for arg in server_args.split_whitespace() {
                if arg.eq_ignore_ascii_case("nogui") {
                    if has_nogui {
                        continue;
                    }
                    has_nogui = true;
                }
                args.push(arg.to_owned());
            }
        }
        return Some((program, args));
    }
    None
}

pub fn start(
    inst: &Instance,
    paths: &Paths,
    config: &ServerConfig,
) -> Result<RunningServer, String> {
    let folder = config.folder_path(paths, inst);
    std::fs::create_dir_all(&folder)
        .map_err(|e| format!("create server folder {}: {e}", folder.display()))?;

    let eula_path = folder.join("eula.txt");
    let eula_ok = std::fs::read_to_string(&eula_path)
        .map(|text| {
            text.lines()
                .any(|line| line.trim().eq_ignore_ascii_case("eula=true"))
        })
        .unwrap_or(false);
    if !eula_ok {
        std::fs::write(
            &eula_path,
            "# Minecraft EULA: https://aka.ms/MinecraftEULA\neula=true\n",
        )
        .map_err(|e| format!("write eula.txt: {e}"))?;
    }

    let jar = if config.jar.trim().is_empty() {
        detect_jar(&folder).ok_or_else(|| {
            "No server jar found. Put server.jar, run.bat or run.sh in the server folder."
                .to_owned()
        })?
    } else {
        let configured = PathBuf::from(config.jar.trim());
        if configured.is_absolute() {
            configured
        } else {
            folder.join(configured)
        }
    };
    if !jar.is_file() {
        return Err(format!("Server jar not found: {}", jar.display()));
    }

    let extension = jar
        .extension()
        .map(|ext| ext.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let script_java = if matches!(extension.as_str(), "bat" | "cmd" | "sh") {
        std::fs::read_to_string(&jar)
            .ok()
            .and_then(|text| script_java_invocation(&text, extension != "sh", &config.server_args))
    } else {
        None
    };
    let mut command = if let Some((program, args)) = script_java {
        // Forge/NeoForge run scripts only wrap a `java @user_jvm_args.txt @...args.txt %*`
        // line followed by `pause`. Launcher spawns Java directly, so memory settings
        // and console input work, `nogui` is passed, and the batch never waits on pause.
        let java = if config.java_path.trim().is_empty() {
            match mc::detect_java(mc::required_java_for(paths, &inst.mc), None) {
                Some(info) => info.path,
                None => PathBuf::from(program),
            }
        } else {
            let path = PathBuf::from(config.java_path.trim());
            if !path.is_file() {
                return Err(format!("Java not found: {}", path.display()));
            }
            path
        };
        let mut command = Command::new(java);
        command
            .arg(format!("-Xmx{}M", config.memory_mb.max(1024)))
            .args(config.jvm_args.split_whitespace())
            .args(args);
        command
    } else if extension == "bat" || extension == "cmd" {
        let mut command = Command::new("cmd");
        command
            .arg("/C")
            .arg(&jar)
            .args(config.server_args.split_whitespace());
        command
    } else if extension == "sh" {
        let mut command = Command::new("sh");
        command.arg(&jar).args(config.server_args.split_whitespace());
        command
    } else {
        let java = if config.java_path.trim().is_empty() {
            mc::detect_java(mc::required_java_for(paths, &inst.mc), None)
                .ok_or_else(|| "No suitable Java runtime found for the server.".to_owned())?
        } else {
            let path = PathBuf::from(config.java_path.trim());
            if !path.is_file() {
                return Err(format!("Java not found: {}", path.display()));
            }
            mc::JavaInfo {
                path,
                major: 0,
                version: String::new(),
            }
        };
        let java_name = jar
            .strip_prefix(&folder)
            .unwrap_or(&jar)
            .display()
            .to_string();
        let mut command = Command::new(&java.path);
        command
            .arg(format!("-Xmx{}M", config.memory_mb.max(1024)))
            .args(config.jvm_args.split_whitespace())
            .arg("-jar")
            .arg(java_name)
            .args(config.server_args.split_whitespace());
        command
    };
    command
        .current_dir(&folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::win::hide_console(&mut command);

    let mut child = command.spawn().map_err(|e| format!("start server: {e}"))?;
    let pid = child.id();
    let stdin = child.stdin.take();
    let logs = Arc::new(Mutex::new(VecDeque::with_capacity(2000)));
    if let Some(stdout) = child.stdout.take() {
        let logs = logs.clone();
        std::thread::spawn(move || read_logs(stdout, logs, ""));
    }
    if let Some(stderr) = child.stderr.take() {
        let logs = logs.clone();
        std::thread::spawn(move || read_logs(stderr, logs, "[stderr] "));
    }
    Ok(RunningServer {
        instance_id: inst.id.clone(),
        child,
        stdin,
        logs,
        started: Instant::now(),
        metrics: ServerMetrics::new(&folder),
        folder,
        pid,
    })
}

fn read_logs<R: std::io::Read + Send + 'static>(
    reader: R,
    logs: Arc<Mutex<VecDeque<String>>>,
    prefix: &'static str,
) {
    let reader = BufReader::new(reader);
    for line in reader.lines().map_while(Result::ok) {
        if let Ok(mut logs) = logs.lock() {
            if logs.len() >= 2000 {
                logs.pop_front();
            }
            logs.push_back(format!("{prefix}{line}"));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_neoforge_run_bat() {
        let script = "@echo off\r\nREM comment\r\njava @user_jvm_args.txt @libraries/net/neoforged/neoforge/21.1.233/win_args.txt %*\r\npause\r\n";
        let (program, args) = script_java_invocation(script, true, "nogui").unwrap();
        assert_eq!(program, "java");
        assert_eq!(
            args,
            vec![
                "@user_jvm_args.txt",
                "@libraries/net/neoforged/neoforge/21.1.233/win_args.txt",
                "nogui"
            ]
        );
    }

    #[test]
    fn parses_unix_script_and_skips_version_probe() {
        let script = "#!/usr/bin/env sh\njava -version > /dev/null 2>&1\nexec java @user_jvm_args.txt @libraries/args.txt \"$@\"\n";
        let (program, args) = script_java_invocation(script, false, "nogui").unwrap();
        assert_eq!(program, "java");
        assert_eq!(
            args,
            vec!["@user_jvm_args.txt", "@libraries/args.txt", "nogui"]
        );
    }

    #[test]
    fn deduplicates_nogui_and_appends_without_placeholder() {
        let script = "java -Xmx8G @libraries/win_args.txt nogui\npause\n";
        let (_, args) = script_java_invocation(script, true, "nogui").unwrap();
        assert_eq!(
            args,
            vec!["-Xmx8G", "@libraries/win_args.txt", "nogui"]
        );
    }
}
