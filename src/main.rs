//! graft: keeps an xtool-built iOS app installed on your iPhone from Linux.
//! Plug the phone in (overnight, charging) and graft reinstalls the app
//! before the free Apple ID's 7-day signing runs out, and whenever the
//! project changes.
//!
//!   graft                     open the window (and the tray icon)
//!   graft --background        tray icon only (login autostart)
//!   graft --screenshot FILE   (tests) grab the window and quit;
//!                             GRAFT_TEST=1 skips watching usbmuxd

mod bridge;
mod controller;

use bridge::ffi;
use cxx_qt_lib::QString;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--screenshot" => {
                if let Some(p) = args.get(i + 1) {
                    let abs = std::env::current_dir().unwrap_or_default().join(p);
                    std::env::set_var("GRAFT_SCREENSHOT", abs);
                }
                i += 1;
            }
            "--background" => std::env::set_var("GRAFT_BACKGROUND", "1"),
            "--help" | "-h" => {
                println!("graft\n\nKeeps an xtool-built iOS app installed on your iPhone: plug it in and graft\nreinstalls the app before its 7-day signing runs out.\n\n  graft               open the window\n  graft --background  tray icon only\n\nWithout the window: graft-cli status | watch | install");
                return;
            }
            "--version" => {
                println!("graft {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            _ => {}
        }
        i += 1;
    }
    // One graft: a second launch shows the running one's window.
    if std::env::var_os("GRAFT_SCREENSHOT").is_none() && std::env::var_os("GRAFT_TEST").is_none() {
        if std::env::var_os("GRAFT_BACKGROUND").is_some() {
            if std::os::unix::net::UnixStream::connect(controller::socket_path()).is_ok() {
                return;
            }
        } else if controller::hand_over() {
            return;
        }
    }
    // The icons: the source checkout's, else the package's.
    let icons = [
        std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/icons")),
        std::env::current_exe().ok().and_then(|e| Some(e.parent()?.parent()?.join("share/graft/icons"))).unwrap_or_default(),
    ];
    if let Some(d) = icons.iter().find(|d| d.join("graft.svg").is_file()) {
        std::env::set_var("GRAFT_ICONS", d);
    }
    // hearth's light/dark mode and accent, so graft matches the shell.
    let hearth = std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"))
        .join("hearth/settings.json");
    if let Ok(t) = std::fs::read_to_string(hearth) {
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
            std::env::set_var("GRAFT_HEARTH", v["appearance"].to_string());
        }
    }
    set_qt_env("QT_QUICK_CONTROLS_STYLE", "Basic");
    // Its own Qt's plugins first (a desktop QT_PLUGIN_PATH from another Qt
    // build would stop the window from opening).
    if let Some(p) = option_env!("GRAFT_QT_PLUGINS").filter(|p| std::path::Path::new(p).is_dir()) {
        let old = std::env::var("QT_PLUGIN_PATH").unwrap_or_default();
        set_qt_env("QT_PLUGIN_PATH", if old.is_empty() { p.to_string() } else { format!("{p}:{old}") });
    }
    ffi::graft_create_app();
    let import = option_env!("GRAFT_QT_QML").filter(|p| std::path::Path::new(p).exists()).unwrap_or("");
    let code = ffi::graft_run(&QString::from("qrc:/qt/qml/Graft/qml/Main.qml"), &QString::from(import));
    std::process::exit(code);
}

/// Sets an environment variable Qt reads while starting, noting what it was
/// (as `__APP_ORIG_<name>`: empty = unset, else "=value") so native.cpp
/// puts it back once the window is loaded: programs graft starts get the
/// desktop's own.
fn set_qt_env(name: &str, value: impl AsRef<std::ffi::OsStr>) {
    let note = format!("__APP_ORIG_{name}");
    if std::env::var_os(&note).is_none() {
        let was = std::env::var_os(name)
            .map(|v| {
                let mut s = std::ffi::OsString::from("=");
                s.push(v);
                s
            })
            .unwrap_or_default();
        std::env::set_var(&note, was);
    }
    std::env::set_var(name, value);
}
