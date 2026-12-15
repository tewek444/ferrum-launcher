#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod app;
mod content_meta;
mod curseforge;
mod horizon_mods;
mod i18n;
mod mc;
mod migrate;
mod model;
mod modrinth;
mod net;
mod server;
mod setup;
mod sqlite_read;
mod theme;
mod ui;
mod win;

fn main() -> eframe::Result<()> {
    if setup::requested() {
        return setup::run();
    }
    if std::env::args().nth(1).as_deref() == Some("--test") {
        std::process::exit(cli_test());
    }
    if std::env::args().nth(1).as_deref() == Some("--java") {
        std::process::exit(cli_java());
    }
    if std::env::args().nth(1).as_deref() == Some("--catalog") {
        std::process::exit(cli_catalog());
    }
    if std::env::args().nth(1).as_deref() == Some("--install-mod") {
        std::process::exit(cli_install_mod());
    }
    if std::env::args().nth(1).as_deref() == Some("--server-host") {
        let spec = std::env::args().nth(2).unwrap_or_default();
        std::process::exit(server::run_host(&spec));
    }

    let _single_instance = win::acquire_single_instance();
    if _single_instance.is_none() {
        win::focus_existing_window();
        return Ok(());
    }

    let icon = theme::make_icon();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([940.0, 700.0])
            .with_title("Ferrum Launcher")
            .with_icon(icon)
            .with_decorations(false)
            .with_app_id("ferrum-launcher"),
        vsync: true,
        centered: true,
        ..Default::default()
    };

    eframe::run_native(
        "Ferrum Launcher",
        options,
        Box::new(|cc| Ok(Box::new(app::App::new(cc)))),
    )
}

fn cli_catalog() -> i32 {
    let query = std::env::args().nth(2).unwrap_or_default();
    let paths = model::Paths::detect();
    let data = model::Data::load(&paths);
    let Some(inst) = data.instances.first() else {
        eprintln!("no instances");
        return 1;
    };
    let loader = modrinth::modrinth_loader(inst.loader);
    let http = net::Http::new();
    match modrinth::search(&http, &query, "mod", &inst.mc, loader) {
        Ok(response) => {
            println!(
                "total={} shown={}",
                response.total_hits,
                response.hits.len()
            );
            for hit in response.hits.iter().take(10) {
                println!(
                    "{}  {}  ({} downloads)\n  {}",
                    hit.project_id, hit.title, hit.downloads, hit.description
                );
            }
            0
        }
        Err(error) => {
            eprintln!("catalog failed: {error}");
            1
        }
    }
}

fn cli_install_mod() -> i32 {
    let project_id = match std::env::args().nth(2) {
        Some(id) => id,
        None => {
            eprintln!("usage: --install-mod <project_id>");
            return 1;
        }
    };
    let paths = model::Paths::detect();
    let data = model::Data::load(&paths);
    let Some(inst) = data.instances.first().cloned() else {
        eprintln!("no instances");
        return 1;
    };
    let loader = modrinth::modrinth_loader(inst.loader);
    let http = net::Http::new();
    let info = match modrinth::project(&http, &project_id) {
        Ok(info) => info,
        Err(error) => {
            eprintln!("project lookup failed: {error}");
            return 1;
        }
    };
    match modrinth::install_project(
        &http,
        &paths,
        &inst,
        &project_id,
        &info.title,
        info.icon_url.as_deref(),
        "mod",
        &inst.mc,
        loader,
    ) {
        Ok(message) => {
            println!("{message}");
            0
        }
        Err(error) => {
            eprintln!("install failed: {error}");
            1
        }
    }
}

fn cli_java() -> i32 {
    use mc::InstallMsg;
    let major = std::env::args()
        .nth(2)
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(17);
    let paths = model::Paths::detect();
    let http = net::Http::new();
    let emit = |msg: InstallMsg| match msg {
        InstallMsg::Phase(phase) => println!("[phase] {phase}"),
        InstallMsg::Progress { current, total } => {
            if total > 0 {
                print!(
                    "\r[{:>5.1}%] {} / {}",
                    current as f64 / total as f64 * 100.0,
                    model::format_bytes(current),
                    model::format_bytes(total)
                );
                use std::io::Write;
                let _ = std::io::stdout().flush();
            }
        }
    };
    match mc::ensure_java_runtime(&http, &paths, major, None, &emit) {
        Ok(java) => {
            println!("\nJava {} at {}", java.major, java.path.display());
            0
        }
        Err(error) => {
            eprintln!("\nJava download failed: {error}");
            1
        }
    }
}

/// Headless smoke test: ensure the default instance is installed, launch it,
/// wait 25 seconds and report whether the JVM survived startup.
fn cli_test() -> i32 {
    use mc::InstallMsg;

    let paths = model::Paths::detect();
    let data = model::Data::load(&paths);
    let Some(inst) = data.instances.first().cloned() else {
        eprintln!("no instances in {:?}", paths.state_file());
        return 1;
    };
    println!(
        "instance: {} ({}, {}, loader {})",
        inst.name,
        inst.mc,
        inst.loader.name(),
        inst.loader_version
    );

    if !mc::is_installed(&inst, &paths) {
        let http = net::Http::new();
        let emit = |msg: InstallMsg| match msg {
            InstallMsg::Phase(phase) => println!("[phase] {phase}"),
            InstallMsg::Progress { current, total } => {
                if total > 0 {
                    print!(
                        "\r[{:>5.1}%] {} / {}",
                        current as f64 / total as f64 * 100.0,
                        model::format_bytes(current),
                        model::format_bytes(total)
                    );
                    use std::io::Write;
                    let _ = std::io::stdout().flush();
                }
            }
        };
        match mc::install(&http, &paths, &inst, data.java_path.as_deref(), &emit) {
            Ok(version) => println!("\ninstalled version: {version}"),
            Err(error) => {
                eprintln!("\ninstall failed: {error}");
                return 1;
            }
        }
    }

    println!("launching...");
    let mut child = match mc::launch(
        &inst,
        &paths,
        &data.account,
        data.memory_mb,
        data.java_path.as_deref(),
    ) {
        Ok(child) => child,
        Err(error) => {
            eprintln!("launch failed: {error}");
            return 1;
        }
    };
    println!("pid {}", child.id());
    std::thread::sleep(std::time::Duration::from_secs(25));
    match child.try_wait() {
        Ok(None) => {
            println!("still running after 25s — OK");
            let _ = child.kill();
            0
        }
        Ok(Some(status)) => {
            eprintln!("exited early: {status}");
            let log = paths
                .instance_dir(&inst)
                .join("logs")
                .join("ferrum-launch.log");
            if let Ok(text) = std::fs::read_to_string(&log) {
                let tail: Vec<&str> = text.lines().rev().take(40).collect();
                for line in tail.into_iter().rev() {
                    eprintln!("{line}");
                }
            }
            1
        }
        Err(error) => {
            eprintln!("try_wait: {error}");
            1
        }
    }
}
