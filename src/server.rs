use crate::mc;
use crate::model::{Instance, Paths};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Instant;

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
    #[serde(default)]
    pub eula: bool,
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
            eula: false,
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

pub struct RunningServer {
    pub instance_id: String,
    pub child: Child,
    pub stdin: Option<ChildStdin>,
    pub logs: Arc<Mutex<VecDeque<String>>>,
    pub started: Instant,
    pub folder: PathBuf,
}

impl RunningServer {
    pub fn output(&self, limit: usize) -> Vec<String> {
        let logs = self.logs.lock().ok();
        let Some(logs) = logs else {
            return Vec::new();
        };
        logs.iter().rev().take(limit).rev().cloned().collect()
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
    if config.eula && !eula_ok {
        std::fs::write(
            &eula_path,
            "# Minecraft EULA: https://aka.ms/MinecraftEULA\neula=true\n",
        )
        .map_err(|e| format!("write eula.txt: {e}"))?;
    } else if !config.eula && !eula_ok {
        return Err(
            "Accept the Minecraft EULA in Local server → Settings before starting.".to_owned(),
        );
    }

    let jar = if config.jar.trim().is_empty() {
        detect_jar(&folder).ok_or_else(|| {
            "No server jar found. Put server.jar in the server folder or choose it in settings."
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
    let mut command = if extension == "bat" || extension == "cmd" {
        let mut command = Command::new("cmd");
        command.arg("/C").arg(&jar);
        command
    } else if extension == "sh" {
        let mut command = Command::new("sh");
        command.arg(&jar);
        command
    } else {
        let java = if config.java_path.trim().is_empty() {
            mc::detect_java(mc::required_java(&inst.mc), None)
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
        folder,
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

#[derive(Clone, Debug)]
pub struct ServerContentFile {
    pub name: String,
    pub folder: &'static str,
    pub enabled: bool,
    pub size: u64,
}

pub const CONTENT_DIRS: [(&str, &str); 4] = [
    ("mods", "Mods"),
    ("resourcepacks", "Resource packs"),
    ("shaderpacks", "Shaders"),
    ("datapacks", "Datapacks"),
];

pub fn content(folder: &Path) -> Vec<ServerContentFile> {
    let mut files = Vec::new();
    for (dir, _) in CONTENT_DIRS {
        let path = folder.join(dir);
        let Ok(read) = std::fs::read_dir(&path) else {
            continue;
        };
        for entry in read.flatten() {
            let raw = entry.file_name().to_string_lossy().to_string();
            if raw.starts_with('.') {
                continue;
            }
            let enabled = !raw.ends_with(".disabled");
            let name = raw.strip_suffix(".disabled").unwrap_or(&raw).to_owned();
            let size = entry.metadata().map(|meta| meta.len()).unwrap_or(0);
            files.push(ServerContentFile {
                name,
                folder: dir,
                enabled,
                size,
            });
        }
    }
    files.sort_by(|a, b| {
        a.folder
            .cmp(b.folder)
            .then(a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    files
}

pub fn toggle_content(folder: &Path, file: &ServerContentFile, enable: bool) -> Result<(), String> {
    let dir = folder.join(file.folder);
    let active = dir.join(&file.name);
    let disabled = dir.join(format!("{}.disabled", file.name));
    if enable {
        if disabled.exists() {
            std::fs::rename(&disabled, &active).map_err(|e| e.to_string())?;
        }
    } else if active.exists() {
        std::fs::rename(&active, &disabled).map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn tail_log(folder: &Path, limit: usize) -> String {
    let path = folder.join("logs").join("latest.log");
    let Ok(text) = std::fs::read_to_string(path) else {
        return String::new();
    };
    let lines: Vec<&str> = text.lines().rev().take(limit).collect();
    lines.into_iter().rev().collect::<Vec<_>>().join("\n")
}
