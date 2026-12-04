//! The `Graft` controller's invokables (declared in bridge.rs).

use crate::bridge::ffi;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use graft_core::{Config, Engine, Update};
use std::io::{BufRead, BufReader, Read};
use std::pin::Pin;
use std::process::{Command, Stdio};

fn qs(s: &str) -> QString {
    QString::from(s)
}

#[derive(Default)]
pub struct GraftRust {
    pub(crate) state_json: QString,
    engine: Option<Engine>,
}

/// Where a second launch finds the running graft.
pub fn socket_path() -> std::path::PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
    dir.join("graft.sock")
}

/// Asks a running graft to show its window; true if one answered.
pub fn hand_over() -> bool {
    use std::io::Write;
    match std::os::unix::net::UnixStream::connect(socket_path()) {
        Ok(mut s) => s.write_all(b"show\n").is_ok(),
        Err(_) => false,
    }
}

impl ffi::Graft {
    pub fn start(mut self: Pin<&mut Self>) {
        if self.rust().engine.is_some() {
            return;
        }
        let qt = self.qt_thread();
        let engine = Engine::new(move |u| {
            let _ = match u {
                Update::Changed(v) => {
                    let text = v.to_string();
                    qt.queue(move |mut s| s.as_mut().set_state_json(qs(&text)))
                }
                Update::Log(l) => qt.queue(move |mut s| s.as_mut().log_line(qs(&l))),
            };
        });
        let first = engine.snapshot().to_string();
        self.as_mut().set_state_json(qs(&first));
        if std::env::var_os("GRAFT_TEST").is_none() {
            engine.start();
        }
        self.as_mut().rust_mut().get_mut().engine = Some(engine);
        self.listen();
    }

    /// A second launch asks this one to show itself.
    fn listen(&self) {
        let path = socket_path();
        let _ = std::fs::remove_file(&path);
        let Ok(listener) = std::os::unix::net::UnixListener::bind(&path) else { return };
        let qt = self.qt_thread();
        let engine = self.rust().engine.clone();
        std::thread::spawn(move || {
            for mut stream in listener.incoming().flatten() {
                let mut line = String::new();
                let _ = BufReader::new(&stream).take(64).read_line(&mut line);
                // "status": the live state as JSON (graft-cli status); else show the window.
                if line.trim() == "status" {
                    if let Some(e) = &engine {
                        use std::io::Write;
                        let _ = stream.write_all(e.snapshot().to_string().as_bytes());
                    }
                    continue;
                }
                let _ = qt.queue(|mut s| s.as_mut().show_requested());
            }
        });
    }

    pub fn install_now(self: Pin<&mut Self>, project: &QString) -> bool {
        // install_now only looks at what's plugged in and starts a thread
        // (the due checks it skips read git; a forced install doesn't).
        let project = project.to_string();
        let only = (!project.is_empty()).then(|| std::path::PathBuf::from(project));
        self.rust().engine.as_ref().map(|e| e.install_now(only.as_deref())).unwrap_or(false)
    }

    pub fn install_on(self: Pin<&mut Self>, udid: &QString, project: &QString) -> bool {
        let (udid, project) = (udid.to_string(), std::path::PathBuf::from(project.to_string()));
        self.rust().engine.as_ref().map(|e| e.install_now_on(Some(&udid), Some(&project))).unwrap_or(false)
    }

    pub fn set_phone_app(self: Pin<&mut Self>, udid: &QString, project: &QString, on: bool) {
        let (udid, project) = (udid.to_string(), std::path::PathBuf::from(project.to_string()));
        if let Some(e) = self.rust().engine.clone() {
            std::thread::spawn(move || e.set_phone_app(&udid, &project, on));
        }
    }

    pub fn set_phone_webclip(self: Pin<&mut Self>, udid: &QString, label: &QString, on: bool) {
        let (udid, label) = (udid.to_string(), label.to_string());
        if let Some(e) = self.rust().engine.clone() {
            std::thread::spawn(move || e.set_phone_webclip(&udid, &label, on));
        }
    }

    pub fn set_enabled(self: Pin<&mut Self>, project: &QString, on: bool) {
        let project = std::path::PathBuf::from(project.to_string());
        if let Some(e) = self.rust().engine.clone() {
            // Saves the config and starts installs/removals: not here.
            std::thread::spawn(move || e.set_enabled(&project, on));
        }
    }

    pub fn save_config(self: Pin<&mut Self>, json: &QString) {
        let Ok(c) = serde_json::from_str::<Config>(&json.to_string()) else { return };
        if let Some(e) = self.rust().engine.clone() {
            // Saving writes a file and the engine then reads git: not here.
            std::thread::spawn(move || e.set_config(c));
        }
    }

    pub fn sign_in(&self) {
        let Some(e) = self.rust().engine.as_ref() else { return };
        let cmd = e.snapshot()["signInCommand"].as_str().unwrap_or("xtool auth login").to_string();
        // xtool (SwiftNIO) leaves the terminal non-blocking, so a plain
        // `read` afterwards fails at once and the window vanished before
        // the result could be read: reopen /dev/tty (blocking) first.
        let script = format!(
            "echo 'Sign in with your Apple ID (graft installs with it). Choose 1: Password.'; echo; {cmd}; rc=$?; exec </dev/tty; stty sane 2>/dev/null; echo; if [ $rc = 0 ]; then echo 'Signed in. graft will retry the install by itself.'; else echo \"Sign-in failed (exit $rc).\"; fi; read -rp 'Press Enter to close this window. ' _"
        );
        let terminal = std::env::var("TERMINAL").ok().filter(|t| !t.is_empty());
        std::thread::spawn(move || {
            let tries: Vec<Vec<String>> = [terminal.map(|t| vec![t, "-e".into()]), Some(vec!["tessera".into(), "-e".into()]), Some(vec!["xterm".into(), "-e".into()])]
                .into_iter()
                .flatten()
                .collect();
            for mut t in tries {
                t.extend(["bash".into(), "-c".into(), script.clone()]);
                if Command::new(&t[0]).args(&t[1..]).stdin(Stdio::null()).spawn().is_ok() {
                    return;
                }
            }
        });
    }

    pub fn open_logs(&self) {
        let dir = graft_core::state_dir().join("logs");
        let _ = std::fs::create_dir_all(&dir);
        std::thread::spawn(move || {
            let _ = Command::new("xdg-open").arg(dir).stdout(Stdio::null()).stderr(Stdio::null()).status();
        });
    }

    pub fn set_icon_theme(&self, dark: bool) {
        ffi::graft_set_icon_theme(dark);
    }

    pub fn env(&self, name: &QString) -> QString {
        qs(&std::env::var(name.to_string()).unwrap_or_default())
    }

    pub fn grab_windows(&self, path: &QString) {
        ffi::graft_grab_windows(path);
    }
}
