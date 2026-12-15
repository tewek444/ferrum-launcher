use crate::mc;
use crate::model::{Instance, Paths};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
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

const SESSION_FILE: &str = "server-session.json";
const LAUNCH_FILE: &str = "server-launch.json";
const HOST_LOGS_CAP: usize = 2000;

#[derive(Serialize, Deserialize, Clone)]
struct ServerSession {
    instance_id: String,
    folder: String,
    host_pid: u32,
    server_pid: u32,
    port: u16,
    token: String,
    started_unix: u64,
}

#[derive(Serialize, Deserialize)]
struct HostSpec {
    session_path: String,
    instance_id: String,
    folder: String,
    program: String,
    args: Vec<String>,
    token: String,
}

struct HostShared {
    logs: VecDeque<String>,
    subscribers: Vec<TcpStream>,
}

pub struct RunningServer {
    pub instance_id: String,
    pub logs: Arc<Mutex<VecDeque<String>>>,
    pub started: Instant,
    pub folder: PathBuf,
    pub pid: u32,
    pub metrics: ServerMetrics,
    host_port: u16,
    token: String,
    exited: Arc<AtomicBool>,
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
        let command = command.replace(['\r', '\n'], " ");
        control_request(self.host_port, &self.token, &format!("CMD {command}"));
    }

    pub fn sample(&mut self) {
        self.metrics.sample(self.pid, &self.folder);
    }

    pub fn request_stop(&mut self) {
        control_request(self.host_port, &self.token, "STOP");
    }

    pub fn kill(&mut self) {
        control_request(self.host_port, &self.token, "KILL");
    }

    pub fn exited(&self) -> bool {
        self.exited.load(Ordering::Relaxed)
    }

    fn attach(session: ServerSession) -> Result<Self, String> {
        let addr = SocketAddr::from(([127, 0, 0, 1], session.port));
        let mut ping = connect_host(&addr)?;
        let request = format!("PING {}\n", session.token);
        ping.write_all(request.as_bytes())
            .and_then(|_| ping.flush())
            .map_err(|error| format!("ping server host: {error}"))?;
        let mut reply = String::new();
        BufReader::new(ping)
            .read_line(&mut reply)
            .map_err(|error| format!("ping server host: {error}"))?;
        if reply.trim() != "PONG" {
            return Err("server host rejected session".to_owned());
        }
        let mut stream = connect_host(&addr)?;
        stream
            .set_read_timeout(None)
            .map_err(|error| error.to_string())?;
        let request = format!("SUBSCRIBE {}\n", session.token);
        stream
            .write_all(request.as_bytes())
            .and_then(|_| stream.flush())
            .map_err(|error| format!("subscribe server host: {error}"))?;
        let logs = Arc::new(Mutex::new(VecDeque::with_capacity(HOST_LOGS_CAP)));
        let exited = Arc::new(AtomicBool::new(false));
        let thread_logs = logs.clone();
        let thread_exited = exited.clone();
        std::thread::spawn(move || {
            let reader = BufReader::new(stream);
            for line in reader.lines().map_while(Result::ok) {
                if let Some(text) = line.strip_prefix("LINE ") {
                    if let Ok(mut logs) = thread_logs.lock() {
                        if logs.len() >= HOST_LOGS_CAP {
                            logs.pop_front();
                        }
                        logs.push_back(text.to_owned());
                    }
                } else if line.starts_with("EXIT") {
                    break;
                }
            }
            thread_exited.store(true, Ordering::Relaxed);
        });
        let elapsed = crate::model::now_secs().saturating_sub(session.started_unix);
        let started = Instant::now()
            .checked_sub(Duration::from_secs(elapsed))
            .unwrap_or_else(Instant::now);
        let folder = PathBuf::from(&session.folder);
        let metrics = ServerMetrics::new(&folder);
        Ok(Self {
            instance_id: session.instance_id,
            logs,
            started,
            folder,
            pid: session.server_pid,
            metrics,
            host_port: session.port,
            token: session.token,
            exited,
        })
    }
}

fn connect_host(addr: &SocketAddr) -> Result<TcpStream, String> {
    let stream = TcpStream::connect_timeout(addr, Duration::from_millis(700))
        .map_err(|error| format!("connect server host: {error}"))?;
    let _ = stream.set_nodelay(true);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(700)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(700)));
    Ok(stream)
}

fn control_request(port: u16, token: &str, request: &str) {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let Ok(mut stream) = connect_host(&addr) else {
        return;
    };
    let payload = format!("{request} {token}\n");
    if stream.write_all(payload.as_bytes()).is_err() || stream.flush().is_err() {
        return;
    }
    let mut reply = [0u8; 32];
    let _ = stream.read(&mut reply);
}

pub fn attach(inst: &Instance, paths: &Paths) -> Option<RunningServer> {
    let session_path = paths.instance_dir(inst).join(SESSION_FILE);
    let text = std::fs::read_to_string(&session_path).ok()?;
    let session: ServerSession = match serde_json::from_str(&text) {
        Ok(session) => session,
        Err(_) => {
            let _ = std::fs::remove_file(&session_path);
            return None;
        }
    };
    if session.instance_id != inst.id {
        let _ = std::fs::remove_file(&session_path);
        return None;
    }
    match RunningServer::attach(session) {
        Ok(server) => Some(server),
        Err(_) => {
            let _ = std::fs::remove_file(&session_path);
            None
        }
    }
}

fn spawn_log_reader<R: Read + Send + 'static>(
    reader: R,
    shared: Arc<Mutex<HostShared>>,
    prefix: &'static str,
) {
    std::thread::spawn(move || {
        let reader = BufReader::new(reader);
        for line in reader.lines().map_while(Result::ok) {
            let text = format!("{prefix}{line}");
            let Ok(mut shared) = shared.lock() else {
                break;
            };
            if shared.logs.len() >= HOST_LOGS_CAP {
                shared.logs.pop_front();
            }
            shared.logs.push_back(text.clone());
            let message = format!("LINE {text}\n");
            let mut index = 0;
            while index < shared.subscribers.len() {
                let delivered = shared.subscribers[index]
                    .write_all(message.as_bytes())
                    .and_then(|_| shared.subscribers[index].flush())
                    .is_ok();
                if delivered {
                    index += 1;
                } else {
                    shared.subscribers.swap_remove(index);
                }
            }
        }
    });
}

fn handle_host_client(
    mut stream: TcpStream,
    token: &str,
    shared: &Arc<Mutex<HostShared>>,
    stdin: &mut Option<ChildStdin>,
    child: &mut Child,
) {
    let _ = stream.set_nodelay(true);
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_millis(700)));
    let _ = stream.set_write_timeout(Some(Duration::from_millis(700)));
    let Ok(clone) = stream.try_clone() else {
        return;
    };
    let mut reader = BufReader::new(clone);
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    let line = line.trim_end_matches(['\r', '\n']);
    let mut parts = line.splitn(3, ' ');
    let Some(op) = parts.next() else {
        return;
    };
    let Some(given_token) = parts.next() else {
        return;
    };
    if given_token != token {
        let _ = stream.write_all(b"ERR\n");
        return;
    }
    match op {
        "PING" => {
            let _ = stream.write_all(b"PONG\n");
            let _ = stream.flush();
        }
        "SUBSCRIBE" => {
            if let Ok(mut shared) = shared.lock() {
                let mut payload = String::new();
                for entry in &shared.logs {
                    payload.push_str("LINE ");
                    payload.push_str(entry);
                    payload.push('\n');
                }
                if stream.write_all(payload.as_bytes()).is_err() || stream.flush().is_err() {
                    return;
                }
                shared.subscribers.push(stream);
            }
            return;
        }
        "STOP" => {
            let ok = if let Some(stdin) = stdin.as_mut() {
                writeln!(stdin, "stop").is_ok() && stdin.flush().is_ok()
            } else {
                false
            };
            let _ = stream.write_all(if ok { b"OK\n" } else { b"ERR\n" });
        }
        "KILL" => {
            let _ = child.kill();
            let _ = stream.write_all(b"OK\n");
        }
        "CMD" => {
            let command = parts.next().unwrap_or_default();
            let ok = if let Some(stdin) = stdin.as_mut() {
                writeln!(stdin, "{command}").is_ok() && stdin.flush().is_ok()
            } else {
                false
            };
            let _ = stream.write_all(if ok { b"OK\n" } else { b"ERR\n" });
        }
        _ => {
            let _ = stream.write_all(b"ERR\n");
        }
    }
    let _ = stream.flush();
}

pub fn run_host(spec_path: &str) -> i32 {
    let Ok(text) = std::fs::read_to_string(spec_path) else {
        return 1;
    };
    let Ok(spec) = serde_json::from_str::<HostSpec>(&text) else {
        return 1;
    };
    let _ = std::fs::remove_file(spec_path);
    let mut command = Command::new(&spec.program);
    command
        .args(&spec.args)
        .current_dir(&spec.folder)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    crate::win::hide_console(&mut command);
    let Ok(mut child) = command.spawn() else {
        return 1;
    };
    let server_pid = child.id();
    let mut stdin = child.stdin.take();
    let Ok(listener) = TcpListener::bind(("127.0.0.1", 0)) else {
        let _ = child.kill();
        return 1;
    };
    let Ok(addr) = listener.local_addr() else {
        let _ = child.kill();
        return 1;
    };
    let session_path = PathBuf::from(&spec.session_path);
    let session = ServerSession {
        instance_id: spec.instance_id.clone(),
        folder: spec.folder.clone(),
        host_pid: std::process::id(),
        server_pid,
        port: addr.port(),
        token: spec.token.clone(),
        started_unix: crate::model::now_secs(),
    };
    let Ok(session_text) = serde_json::to_string_pretty(&session) else {
        let _ = child.kill();
        return 1;
    };
    let tmp_path = session_path.with_extension("json.tmp");
    if std::fs::write(&tmp_path, session_text).is_err()
        || std::fs::rename(&tmp_path, &session_path).is_err()
    {
        let _ = std::fs::remove_file(&tmp_path);
        let _ = child.kill();
        return 1;
    }
    let shared = Arc::new(Mutex::new(HostShared {
        logs: VecDeque::with_capacity(HOST_LOGS_CAP),
        subscribers: Vec::new(),
    }));
    if let Some(stdout) = child.stdout.take() {
        spawn_log_reader(stdout, shared.clone(), "");
    }
    if let Some(stderr) = child.stderr.take() {
        spawn_log_reader(stderr, shared.clone(), "[stderr] ");
    }
    let _ = listener.set_nonblocking(true);
    loop {
        loop {
            match listener.accept() {
                Ok((stream, _)) => {
                    handle_host_client(stream, &spec.token, &shared, &mut stdin, &mut child);
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => break,
                Err(_) => break,
            }
        }
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {}
            Err(_) => break,
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    std::thread::sleep(Duration::from_millis(120));
    if let Ok(mut shared) = shared.lock() {
        for mut stream in shared.subscribers.drain(..) {
            let _ = stream.write_all(b"EXIT\n");
            let _ = stream.flush();
        }
    }
    let _ = std::fs::remove_file(&session_path);
    0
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
    let (program, args): (PathBuf, Vec<String>) = if let Some((program, script_args)) = script_java {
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
        let mut args = vec![format!("-Xmx{}M", config.memory_mb.max(1024))];
        args.extend(config.jvm_args.split_whitespace().map(str::to_owned));
        args.extend(script_args);
        (java, args)
    } else if extension == "bat" || extension == "cmd" {
        let mut args = vec!["/C".to_owned(), jar.display().to_string()];
        args.extend(config.server_args.split_whitespace().map(str::to_owned));
        (PathBuf::from("cmd"), args)
    } else if extension == "sh" {
        let mut args = vec![jar.display().to_string()];
        args.extend(config.server_args.split_whitespace().map(str::to_owned));
        (PathBuf::from("sh"), args)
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
        let mut args = vec![format!("-Xmx{}M", config.memory_mb.max(1024))];
        args.extend(config.jvm_args.split_whitespace().map(str::to_owned));
        args.push("-jar".to_owned());
        args.push(java_name);
        args.extend(config.server_args.split_whitespace().map(str::to_owned));
        (java.path, args)
    };

    let instance_dir = paths.instance_dir(inst);
    std::fs::create_dir_all(&instance_dir).map_err(|e| format!("create instance dir: {e}"))?;
    let session_path = instance_dir.join(SESSION_FILE);
    let launch_path = instance_dir.join(LAUNCH_FILE);
    let _ = std::fs::remove_file(&session_path);
    let spec = HostSpec {
        session_path: session_path.display().to_string(),
        instance_id: inst.id.clone(),
        folder: folder.display().to_string(),
        program: program.display().to_string(),
        args,
        token: new_host_token(),
    };
    let spec_text = serde_json::to_string(&spec).map_err(|e| e.to_string())?;
    std::fs::write(&launch_path, spec_text)
        .map_err(|e| format!("write server launch spec: {e}"))?;
    let exe = std::env::current_exe().map_err(|e| format!("launcher exe path: {e}"))?;
    let mut host_command = Command::new(exe);
    host_command
        .arg("--server-host")
        .arg(&launch_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    crate::win::hide_console(&mut host_command);
    let mut host = host_command.spawn().map_err(|error| {
        let _ = std::fs::remove_file(&launch_path);
        format!("start server host: {error}")
    })?;
    let deadline = Instant::now() + Duration::from_secs(8);
    let session = loop {
        if let Ok(text) = std::fs::read_to_string(&session_path) {
            if let Ok(session) = serde_json::from_str::<ServerSession>(&text) {
                break session;
            }
        }
        if let Ok(Some(status)) = host.try_wait() {
            let _ = std::fs::remove_file(&session_path);
            let _ = std::fs::remove_file(&launch_path);
            return Err(format!(
                "Server host exited during start (code {:?}).",
                status.code()
            ));
        }
        if Instant::now() >= deadline {
            let _ = host.kill();
            let _ = std::fs::remove_file(&session_path);
            let _ = std::fs::remove_file(&launch_path);
            return Err("Server host did not start in time.".to_owned());
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    drop(host);
    let _ = std::fs::remove_file(&launch_path);
    RunningServer::attach(session)
}

fn new_host_token() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    format!("{:x}{:x}", nanos, std::process::id())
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
