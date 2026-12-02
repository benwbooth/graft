//! graft without the window.
//!
//!   graft-cli status     the phones graft knows and when each expires
//!   graft-cli watch      do what the tray app does, printing as it goes
//!   graft-cli install    install now on the phone plugged in, then exit

use graft_core::{Engine, Saved, Update};
use std::sync::mpsc;

fn main() {
    let cmd = std::env::args().nth(1).unwrap_or_else(|| "status".into());
    match cmd.as_str() {
        "status" => {
            if let Some(live) = live_status() {
                println!("graft is running: usbmuxd {}, build {}, {}", if live["usbmuxd"] == true { "ok" } else { "not answering" }, live["buildId"].as_str().unwrap_or("?"),
                    match live["running"].as_str() { Some(_) => format!("installing ({} {}%)", live["stage"].as_str().unwrap_or(""), live["percent"]), None => "idle".into() });
                for p in live["phones"].as_array().into_iter().flatten() {
                    println!("  {}: {}, installed {} ({}), {}", p["name"].as_str().unwrap_or("?"), if p["attached"] == true { "plugged in" } else { "not plugged in" },
                        p["installedText"].as_str().unwrap_or(""), p["installedBuild"].as_str().unwrap_or(""), if p["upToDate"] == true { "up to date" } else { "out of date" });
                }
                let waiting: Vec<&str> = live["waitingOn"].as_array().into_iter().flatten().filter_map(|w| w.as_str()).collect();
                if !waiting.is_empty() {
                    println!("  waiting for uncommitted edits to be committed: {}", waiting.join(", "));
                }
                for l in live["log"].as_array().into_iter().flatten().rev().take(8).collect::<Vec<_>>().into_iter().rev() {
                    println!("  | {}", l.as_str().unwrap_or(""));
                }
                println!();
            }
            let cfg = graft_core::Config::load();
            println!("project: {}", cfg.project.display());
            let saved = Saved::load();
            if saved.phones.is_empty() {
                println!("no phones yet: plug one in with graft running");
            }
            for p in saved.phones.values() {
                if p.installed_at == 0 {
                    println!("{} ({}): never installed", p.name, p.udid);
                } else {
                    println!(
                        "{} ({}): installed {} ({}), expires {} ({})",
                        p.name,
                        p.udid,
                        graft_core::relative(p.installed_at),
                        p.installed_build,
                        graft_core::relative(p.expires_at()),
                        graft_core::fmt_date(p.expires_at())
                    );
                }
                if !p.last_error.is_empty() {
                    println!("  last attempt failed: {}", p.last_error);
                }
            }
        }
        "watch" | "install" => {
            let once = cmd == "install";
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
                            let running = !v["running"].is_null();
                            if !started && !running {
                                // Wait for usbmuxd to report the phone.
                                tries += 1;
                                if engine.install_now() {
                                    started = true;
                                } else if tries > 20 {
                                    eprintln!("no phone plugged in over USB");
                                    std::process::exit(1);
                                }
                            } else if running {
                                started = true;
                            } else if started {
                                let failed = v["phones"].as_array().into_iter().flatten().any(|p| p["attached"].as_bool() == Some(true) && p["lastError"].as_str() != Some(""));
                                std::process::exit(if failed { 1 } else { 0 });
                            }
                        }
                    }
                }
            }
        }
        _ => {
            println!("graft-cli status | watch | install");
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
