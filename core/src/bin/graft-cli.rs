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
