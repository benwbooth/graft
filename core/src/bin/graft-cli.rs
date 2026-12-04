//! graft without the window.
//!
//!   graft-cli status     the phones graft knows and when each expires
//!   graft-cli watch      do what the tray app does, printing as it goes
//!   graft-cli install [project]   install now (every project, or one) on
//!                                 the phone plugged in, then exit
//!   graft-cli bookmarks  update the Safari web-app bookmarks on the Mac now

use graft_core::{Engine, Saved, Update};
use std::sync::mpsc;

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "status".into());
    match cmd.as_str() {
        "status" => {
            if let Some(live) = live_status() {
                println!("graft is running: usbmuxd {}, {}", if live["usbmuxd"] == true { "ok" } else { "not answering" },
                    match live["runningApp"].as_str() {
                        Some(app) => format!("installing {app} ({} {}%)", live["stage"].as_str().unwrap_or(""), live["percent"]),
                        None => "idle".into(),
                    });
                if live["queued"].as_u64().unwrap_or(0) > 0 {
                    println!("  {} more install(s) waiting", live["queued"]);
                }
                for a in live["apps"].as_array().into_iter().flatten() {
                    println!("  {} ({}): build {}", a["name"].as_str().unwrap_or("?"), a["path"].as_str().unwrap_or(""), a["buildId"].as_str().filter(|b| !b.is_empty()).unwrap_or("?"));
                }
                for p in live["phones"].as_array().into_iter().flatten() {
                    println!("  {}: {}", p["name"].as_str().unwrap_or("?"), match p["via"].as_str() { Some("usb") => "plugged in", Some("wifi") => "on Wi-Fi", _ => "not connected" });
                    for a in p["apps"].as_array().into_iter().flatten() {
                        if a["enabled"] == false {
                            println!("    {}: switched off{}", a["app"].as_str().unwrap_or("?"),
                                if a["removing"] == true { ", removing now" } else if a["installedAt"].as_i64().unwrap_or(0) != 0 { ", removed when plugged in" } else { "" });
                            continue;
                        }
                        println!("    {}: installed {} ({}), {}{}", a["app"].as_str().unwrap_or("?"), a["installedText"].as_str().unwrap_or(""), a["installedBuild"].as_str().unwrap_or(""),
                            if a["upToDate"] == true { "up to date" } else { "out of date" },
                            if a["installing"] == true { ", installing now" } else if a["queued"] == true { ", install waiting" } else { "" });
                    }
                }
                for l in live["log"].as_array().into_iter().flatten().rev().take(8).collect::<Vec<_>>().into_iter().rev() {
                    println!("  | {}", l.as_str().unwrap_or(""));
                }
                println!();
            }
            let cfg = graft_core::Config::load();
            for p in &cfg.projects {
                println!("project: {} ({}){}", graft_core::app_name(p), p.display(), if cfg.enabled(p) { "" } else { ", switched off" });
            }
            let saved = Saved::load(cfg.projects.first().map(|p| p.as_path()));
            if saved.phones.is_empty() {
                println!("no phones yet: plug one in with graft running");
            }
            for p in saved.phones.values() {
                println!("{} ({}):", p.name, p.udid);
                for proj in &cfg.projects {
                    let a = p.app(proj);
                    let app = graft_core::app_name(proj);
                    if a.installed_at == 0 {
                        println!("  {app}: never installed");
                    } else {
                        println!(
                            "  {app}: installed {} ({}), expires {} ({})",
                            graft_core::relative(a.installed_at),
                            a.installed_build,
                            graft_core::relative(a.expires_at()),
                            graft_core::fmt_date(a.expires_at())
                        );
                    }
                    if !a.last_error.is_empty() {
                        println!("    last attempt failed: {}", a.last_error);
                    }
                }
            }
        }
        "bookmarks" => {
            let cfg = graft_core::Config::load();
            if cfg.mac.trim().is_empty() {
                eprintln!("no Mac set: put \"mac\": \"user@host\" in {}", graft_core::config_dir().join("config.json").display());
                std::process::exit(1);
            }
            let items: Vec<_> = cfg.projects.iter().flat_map(|p| graft_core::bookmarks::listed(p)).collect();
            for b in &items {
                println!("  {}  {}", b.title, b.url);
            }
            match graft_core::bookmarks::sync(cfg.mac.trim(), &cfg.bookmark_folder, &items) {
                Ok(true) => println!("updated \"{}\" in Safari on {}", cfg.bookmark_folder, cfg.mac),
                Ok(false) => println!("\"{}\" on {} already matches", cfg.bookmark_folder, cfg.mac),
                Err(e) => {
                    eprintln!("{e}");
                    std::process::exit(1);
                }
            }
        }
        "watch" | "install" => {
            let once = cmd == "install";
            // `graft-cli install ~/src/acorn`: just that project.
            let only = std::env::args().nth(2).map(|p| { let p = std::path::PathBuf::from(p); p.canonicalize().unwrap_or(p) });
            let (tx, rx) = mpsc::channel::<Update>();
            let engine = Engine::new(move |u| {
                let _ = tx.send(u);
            });
            engine.start();
            let mut started = false;
            let mut tries = 0;
            for u in rx {
                match u {
                    Update::Log(l) => println!("{l}"),
                    Update::Changed(v) => {
                        if once {
                            let running = !v["running"].is_null() || v["queued"].as_u64().unwrap_or(0) > 0;
                            if !started && !running {
                                // Wait for usbmuxd to report the phone.
                                tries += 1;
                                if engine.install_now(only.as_deref()) {
                                    started = true;
                                } else if tries > 20 {
                                    eprintln!("no phone plugged in or on Wi-Fi");
                                    std::process::exit(1);
                                }
                            } else if running {
                                started = true;
                            } else if started {
                                let failed = v["phones"].as_array().into_iter().flatten().filter(|p| p["attached"].as_bool() == Some(true)).flat_map(|p| p["apps"].as_array().cloned().unwrap_or_default())
                                    .any(|a| a["lastError"].as_str() != Some("") && only.as_ref().map_or(true, |o| a["project"].as_str() == o.to_str()));
                                std::process::exit(if failed { 1 } else { 0 });
                            }
                        }
                    }
                }
            }
        }
        _ => {
            println!("graft-cli status | watch | install [project]");
        }
    }
}

/// The running graft's live state, through its socket.
fn live_status() -> Option<serde_json::Value> {
    use std::io::{Read, Write};
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let mut s = std::os::unix::net::UnixStream::connect(dir.join("graft.sock")).ok()?;
    s.set_read_timeout(Some(std::time::Duration::from_secs(3))).ok()?;
    s.write_all(b"status\n").ok()?;
    s.shutdown(std::net::Shutdown::Write).ok()?;
    let mut out = String::new();
    s.read_to_string(&mut out).ok()?;
    serde_json::from_str(&out).ok()
}
