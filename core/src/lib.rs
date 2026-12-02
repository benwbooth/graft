//! graft's engine (no Qt): keeps an xtool-built iOS app installed on the
//! phones that get plugged in.
//!
//! A free Apple ID signs apps for 7 days. Whenever a phone is plugged in
//! over USB, graft reinstalls the project if the last install is older
//! than `refresh_after_hours` or there are new commits; while it stays
//! plugged in, new commits are installed too. Only commits count: saved
//! edits never trigger an install, and an install waits while any of the
//! project's folders has uncommitted edits (a build would mix them in).
//! Phones that are close to expiring and not plugged in get a reminder.

pub mod usbmux;
pub mod xtool;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, VecDeque};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How long a free Apple ID's signature lasts.
pub const SIGNING_DAYS: i64 = 7;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
}
pub fn config_dir() -> PathBuf {
    std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("graft")
}
pub fn state_dir() -> PathBuf {
    std::env::var_os("GRAFT_STATE_DIR").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state")).join("graft")
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    /// The xtool project to keep installed.
    pub project: PathBuf,
    /// Reinstall when the last install is at least this old (hours).
    pub refresh_after_hours: u32,
    /// xtool's build configuration: "release" or "debug".
    pub configuration: String,
    /// Install by itself when a phone is plugged in (else only "Install Now").
    pub automatic: bool,
    /// Remind to plug the phone in when it expires within this many hours.
    pub remind_hours: u32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            project: home().join("src/acorn"),
            refresh_after_hours: 20,
            configuration: "release".into(),
            automatic: true,
            remind_hours: 36,
        }
    }
}

impl Config {
    fn path() -> PathBuf {
        config_dir().join("config.json")
    }
    pub fn load() -> Config {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) -> std::io::Result<()> {
        write_atomic(&Self::path(), &serde_json::to_vec_pretty(self).unwrap())
    }
    /// The app's name, for messages ("Acorn").
    pub fn app_name(&self) -> String {
        let n = self.project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "the app".into());
        let mut c = n.chars();
        match c.next() {
            Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            None => n,
        }
    }
}

/// What graft knows about one phone.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Phone {
    pub udid: String,
    pub name: String,
    /// The last successful install (unix seconds; 0 never).
    pub installed_at: i64,
    /// build_id of what was installed.
    pub installed_build: String,
    pub last_attempt: i64,
    pub last_attempt_build: String,
    /// "" when the last attempt worked.
    pub last_error: String,
    pub last_error_kind: String,
    /// The last expiry reminder (unix seconds).
    pub reminded_at: i64,
}

impl Phone {
    pub fn expires_at(&self) -> i64 {
        if self.installed_at == 0 { 0 } else { self.installed_at + SIGNING_DAYS * 86400 }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub phones: BTreeMap<String, Phone>,
}

impl Saved {
    fn path() -> PathBuf {
        state_dir().join("state.json")
    }
    pub fn load() -> Saved {
        std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }
    pub fn save(&self) {
        let _ = write_atomic(&Self::path(), &serde_json::to_vec_pretty(self).unwrap());
    }
}

fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(tmp, path)
}

/// A desktop notification (notify-send, off the caller's thread, given up
/// after 10 s so a missing notification daemon can't stall anything).
pub fn notify(summary: &str, body: &str, urgent: bool) {
    if std::env::var_os("GRAFT_NO_NOTIFY").is_some() {
        return;
    }
    let (summary, body) = (summary.to_string(), body.to_string());
    std::thread::spawn(move || {
        let mut c = Command::new("timeout");
        c.args(["10", "notify-send", "--app-name=graft", "--icon=graft", "--hint=string:desktop-entry:graft"]);
        if urgent {
            c.arg("--urgency=critical");
        }
        let _ = c.arg(&summary).arg(&body).stdout(Stdio::null()).stderr(Stdio::null()).status();
    });
}

/// "in 3 days", "in 5 hours", "2 hours ago"…
pub fn relative(t: i64) -> String {
    let d = t - now();
    let (n, unit) = {
        let a = d.abs();
        if a >= 2 * 86400 { (a / 86400, "day") } else if a >= 2 * 3600 { (a / 3600, "hour") } else if a >= 120 { (a / 60, "minute") } else { (0, "") }
    };
    if unit.is_empty() {
        return "now".into();
    }
    let s = if n == 1 { "" } else { "s" };
    if d > 0 { format!("in {n} {unit}{s}") } else { format!("{n} {unit}{s} ago") }
}

/// The phone's name ("Ben's iPhone"), from libimobiledevice.
fn device_name(udid: &str) -> Option<String> {
    let o = Command::new("timeout").args(["10", "idevicename", "-u", udid]).stderr(Stdio::null()).output().ok()?;
    let n = String::from_utf8_lossy(&o.stdout).trim().to_string();
    (o.status.success() && !n.is_empty()).then_some(n)
}

/// What the engine tells its window or terminal.
pub enum Update {
    /// The whole picture changed (Engine::snapshot()).
    Changed(Value),
    /// A line of xtool output.
    Log(String),
}

struct Inner {
    config: Config,
    saved: Saved,
    /// usbmuxd id → udid of the phones plugged in over USB.
    attached: BTreeMap<u64, String>,
    usbmuxd_ok: bool,
    /// The phone being installed to, the step and how far.
    running: Option<String>,
    /// The project changed during an install: check again when it ends.
    again: bool,
    stage: String,
    percent: u8,
    build_id: String,
    /// The folders with uncommitted edits holding up an install.
    waiting_on: Vec<PathBuf>,
    log: VecDeque<String>,
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Mutex<Inner>>,
    sink: Arc<dyn Fn(Update) + Send + Sync>,
}

impl Engine {
    pub fn new(sink: impl Fn(Update) + Send + Sync + 'static) -> Engine {
        Engine {
            inner: Arc::new(Mutex::new(Inner {
                config: Config::load(),
                saved: Saved::load(),
                attached: BTreeMap::new(),
                usbmuxd_ok: false,
                running: None,
                again: false,
                stage: String::new(),
                percent: 0,
                build_id: String::new(),
                waiting_on: Vec::new(),
                log: VecDeque::new(),
            })),
            sink: Arc::new(sink),
        }
    }

    /// Starts watching usbmuxd, and a check every 10 minutes (new commits
    /// while plugged in, expiry reminders).
    pub fn start(&self) {
        let e = self.clone();
        std::thread::spawn(move || e.watch_usb());
        let e = self.clone();
        std::thread::spawn(move || e.watch_project());
        let e = self.clone();
        std::thread::spawn(move || loop {
            e.tick();
            std::thread::sleep(Duration::from_secs(600));
        });
    }

    fn changed(&self) {
        (self.sink)(Update::Changed(self.snapshot()));
    }

    fn log(&self, line: String) {
        {
            let mut i = self.inner.lock();
            i.log.push_back(line.clone());
            while i.log.len() > 500 {
                i.log.pop_front();
            }
        }
        (self.sink)(Update::Log(line));
    }

    fn watch_usb(&self) {
        let mut said_down = false;
        loop {
            let e = self.clone();
            let r = usbmux::listen(move |ev| e.on_usb(ev));
            {
                let mut i = self.inner.lock();
                i.usbmuxd_ok = false;
                i.attached.clear();
            }
            self.changed();
            if !said_down {
                self.log(format!("Can't reach usbmuxd at {} ({}); retrying every 5 seconds", usbmux::socket_path(), r.err().map(|e| e.to_string()).unwrap_or_default()));
                said_down = true;
            }
            std::thread::sleep(Duration::from_secs(5));
        }
    }

    fn on_usb(&self, ev: usbmux::Event) {
        match ev {
            usbmux::Event::Attached { id, udid, usb } => {
                if !usb {
                    return;
                }
                let new = {
                    let mut i = self.inner.lock();
                    i.usbmuxd_ok = true;
                    let new = !i.attached.values().any(|u| u == &udid);
                    i.attached.insert(id, udid.clone());
                    new
                };
                if new {
                    let name = device_name(&udid).unwrap_or_else(|| "iPhone".into());
                    {
                        let mut i = self.inner.lock();
                        let p = i.saved.phones.entry(udid.clone()).or_default();
                        p.udid = udid.clone();
                        p.name = name.clone();
                        i.saved.save();
                    }
                    self.log(format!("{name} plugged in"));
                    self.changed();
                    self.consider(&udid, false, false);
                }
            }
            usbmux::Event::Detached { id } => {
                let gone = self.inner.lock().attached.remove(&id);
                if let Some(udid) = gone {
                    let name = self.inner.lock().saved.phones.get(&udid).map(|p| p.name.clone()).unwrap_or_default();
                    self.log(format!("{} unplugged", if name.is_empty() { "iPhone".into() } else { name }));
                    self.changed();
                }
            }
        }
        // The first message proves usbmuxd answers, even with nothing plugged in.
        if !self.inner.lock().usbmuxd_ok {
            self.inner.lock().usbmuxd_ok = true;
            self.changed();
        }
    }

    /// Watches for commits: a commit (or checkout) in the repository of
    /// the project or of any folder it lists installs the new version on
    /// the phones plugged in, a couple of seconds after it settles (an
    /// install already running gets one more afterwards). Only the git
    /// folders are watched, not the working trees.
    fn watch_project(&self) {
        use notify::{RecursiveMode, Watcher};
        let (tx, rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
        let mut watched: Vec<PathBuf> = Vec::new();
        let mut watcher = match notify::recommended_watcher(move |ev| {
            let _ = tx.send(ev);
        }) {
            Ok(w) => w,
            Err(e) => {
                self.log(format!("Can't watch the project for commits ({e}); checking every 10 minutes instead"));
                return;
            }
        };
        let mut committed = false;
        let mut last_check = std::time::Instant::now();
        let debug = std::env::var_os("GRAFT_DEBUG_WATCH").is_some();
        loop {
            // The repositories of the project and the folders it lists
            // (.graft-watch), again every minute in case either changed.
            if watched.is_empty() || last_check.elapsed() > Duration::from_secs(60) {
                last_check = std::time::Instant::now();
                let project = self.inner.lock().config.project.clone();
                let mut want: Vec<PathBuf> = Vec::new();
                for d in xtool::sources(&project) {
                    for r in xtool::ref_dirs(&d) {
                        if !want.contains(&r) {
                            want.push(r);
                        }
                    }
                }
                if want != watched {
                    for old in watched.drain(..) {
                        let _ = watcher.unwatch(&old);
                    }
                    for d in &want {
                        // refs/heads: branches with slashes are folders.
                        let mode = if d.ends_with("refs/heads") { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
                        if watcher.watch(d, mode).is_ok() {
                            watched.push(d.clone());
                        }
                    }
                }
            }
            match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(Ok(ev)) => {
                    if debug {
                        eprintln!("watch: {:?} {:?}", ev.kind, ev.paths);
                    }
                    if matches!(ev.kind, notify::EventKind::Create(_) | notify::EventKind::Modify(_) | notify::EventKind::Remove(_))
                        && ev.paths.iter().any(|p| xtool::is_ref_change(p))
                    {
                        committed = true;
                    }
                }
                Ok(Err(_)) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if std::mem::take(&mut committed) {
                        if debug {
                            eprintln!("watch: settled after a commit");
                        }
                        self.project_changed();
                    }
                }
                Err(_) => return,
            }
            if watched.is_empty() {
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }

    fn project_changed(&self) {
        if self.inner.lock().running.is_some() {
            self.inner.lock().again = true;
            return;
        }
        let project = self.inner.lock().config.project.clone();
        let build = xtool::build_id(&project).unwrap_or_default();
        let before = std::mem::replace(&mut self.inner.lock().build_id, build.clone());
        if before == build {
            return;
        }
        self.changed();
        let attached: Vec<String> = self.inner.lock().attached.values().cloned().collect();
        if !attached.is_empty() {
            self.log(format!("New commits ({build})"));
        }
        // Commits while developing: no notifications for each one (the
        // window and the tray icon still show how it went).
        for udid in &attached {
            self.consider(udid, false, true);
        }
    }

    /// Every 10 minutes: reinstall plugged-in phones whose app is due or
    /// out of date; remind about unplugged phones close to expiring.
    pub fn tick(&self) {
        let project = self.inner.lock().config.project.clone();
        let build = xtool::build_id(&project).unwrap_or_default();
        self.inner.lock().build_id = build;
        self.changed();
        let attached: Vec<String> = self.inner.lock().attached.values().cloned().collect();
        for udid in &attached {
            self.consider(udid, false, false);
        }
        let (cfg, phones) = {
            let i = self.inner.lock();
            (i.config.clone(), i.saved.phones.clone())
        };
        let t = now();
        for p in phones.values() {
            if attached.contains(&p.udid) || p.installed_at == 0 {
                continue;
            }
            let left = p.expires_at() - t;
            let due = left < cfg.remind_hours as i64 * 3600;
            // At most every 12 hours.
            if due && t - p.reminded_at > 12 * 3600 {
                let app = cfg.app_name();
                if left <= 0 {
                    notify(&format!("{app} has expired on {}", p.name), "Plug the phone into this computer and graft will reinstall it.", true);
                } else {
                    notify(
                        &format!("Plug in {} tonight", p.name),
                        &format!("{app}'s 7-day signing runs out {}. Plug the phone into this computer and graft will reinstall it.", relative(p.expires_at())),
                        false,
                    );
                }
                let mut i = self.inner.lock();
                if let Some(s) = i.saved.phones.get_mut(&p.udid) {
                    s.reminded_at = t;
                }
                i.saved.save();
            }
        }
    }

    /// Installs on `udid` if it's due (or `force`d), on a worker thread.
    pub fn consider(&self, udid: &str, force: bool, quiet: bool) {
        let (cfg, phone, busy) = {
            let i = self.inner.lock();
            (i.config.clone(), i.saved.phones.get(udid).cloned().unwrap_or_default(), i.running.is_some())
        };
        if busy {
            return;
        }
        if !force {
            if !cfg.automatic {
                return;
            }
            let build = xtool::build_id(&cfg.project).unwrap_or_default();
            let old = now() - phone.installed_at >= cfg.refresh_after_hours as i64 * 3600;
            let changed = !build.is_empty() && build != phone.installed_build;
            // Don't retry the same failing build on every tick: wait for a
            // change, a replug... or an hour.
            let failed_recently = !phone.last_error.is_empty() && phone.last_attempt_build == build && now() - phone.last_attempt < 3600;
            if !(old || changed) || failed_recently {
                self.set_waiting(Vec::new());
                return;
            }
            // Uncommitted edits would go into the build: wait for them to
            // be committed (that commit starts the install). Unless the app
            // is about to expire: a working app with them beats none.
            let dirty = xtool::uncommitted(&cfg.project);
            let expiring = phone.installed_at != 0 && phone.expires_at() - now() < cfg.remind_hours as i64 * 3600;
            if !dirty.is_empty() && !expiring {
                self.set_waiting(dirty);
                return;
            }
            self.set_waiting(Vec::new());
        }
        // Claim the phone under one lock: an automatic install and "Install
        // Now" can both get here (two xtools at once share .build and fail).
        {
            let mut i = self.inner.lock();
            if i.running.is_some() {
                return;
            }
            i.running = Some(udid.to_string());
        }
        let e = self.clone();
        let udid = udid.to_string();
        std::thread::spawn(move || e.install(&udid, &cfg, &phone.name, quiet));
    }

    /// Records (and logs, when it changes) the folders an install waits on.
    fn set_waiting(&self, dirty: Vec<PathBuf>) {
        let new = {
            let mut i = self.inner.lock();
            if i.waiting_on == dirty {
                return;
            }
            i.waiting_on = dirty.clone();
            !dirty.is_empty()
        };
        if new {
            let names: Vec<String> = dirty.iter().map(|d| short_path(d)).collect();
            self.log(format!("Waiting for uncommitted edits to be committed before installing: {}", names.join(", ")));
        }
        self.changed();
    }

    /// Install now on the phone plugged in (the first one, if several).
    pub fn install_now(&self) -> bool {
        let udid = self.inner.lock().attached.values().next().cloned();
        match udid {
            Some(u) => {
                self.consider(&u, true, false);
                true
            }
            None => false,
        }
    }

    fn install(&self, udid: &str, cfg: &Config, name: &str, quiet: bool) {
        let app = cfg.app_name();
        let build = xtool::build_id(&cfg.project).unwrap_or_default();
        // (Install Now, or an app about to expire, can build with
        // uncommitted edits.)
        let dirty_before = !xtool::uncommitted(&cfg.project).is_empty();
        {
            let mut i = self.inner.lock();
            i.stage = "Starting".into();
            i.percent = 0;
            i.build_id = build.clone();
        }
        self.changed();
        self.log(format!("Installing {app} ({build}) on {name}…"));
        let log_dir = state_dir().join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let log_path = log_dir.join(format!("{}.log", now()));
        let mut file = std::fs::File::create(&log_path).ok();
        let e = self.clone();
        let result = xtool::install(&cfg.project, &cfg.configuration, udid, |line| match line {
            xtool::Line::Progress(stage, pct) => {
                {
                    let mut i = e.inner.lock();
                    i.stage = stage;
                    i.percent = pct;
                }
                e.changed();
            }
            xtool::Line::Text(t) => {
                if let Some(f) = file.as_mut() {
                    use std::io::Write;
                    let _ = writeln!(f, "{t}");
                }
                e.log(t);
            }
        });
        // Uncommitted edits before or during the build may be in it: then
        // it isn't the commit, and committing them installs again.
        let mixed = dirty_before || !xtool::uncommitted(&cfg.project).is_empty();
        let installed = if mixed { format!("{build}+edits") } else { build.clone() };
        let t = now();
        {
            let mut i = self.inner.lock();
            i.running = None;
            i.stage.clear();
            i.percent = 0;
            let p = i.saved.phones.entry(udid.to_string()).or_default();
            p.udid = udid.to_string();
            p.last_attempt = t;
            p.last_attempt_build = build.clone();
            match &result {
                Ok(_) => {
                    p.installed_at = t;
                    p.installed_build = installed.clone();
                    p.last_error.clear();
                    p.last_error_kind.clear();
                }
                Err(f) => {
                    p.last_error = f.message.clone();
                    p.last_error_kind = serde_json::to_value(f.kind).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                }
            }
            i.saved.save();
        }
        match result {
            Ok(xtool::Installed::WhenClosed) => {
                self.log(format!("{app} is open on {name}, so iOS will finish updating it when it's closed (swipe it away in the app switcher). It then runs until {}.", fmt_date(t + SIGNING_DAYS * 86400)));
                if !quiet {
                    notify(&format!("Close {app} to finish updating it"), &format!("The new version is on {name}; iOS applies it once {app} is closed. Swipe it away in the app switcher."), false);
                }
            }
            Ok(xtool::Installed::Now) => {
                self.log(format!("Installed {app} on {name}. It runs until {}.", fmt_date(t + SIGNING_DAYS * 86400)));
                if !quiet {
                    notify(&format!("{app} installed on {name}"), &format!("Signed for 7 days, until {}.", fmt_date(t + SIGNING_DAYS * 86400)), false);
                }
            }
            Err(f) => {
                self.log(format!("Install failed: {}", f.message));
                let (title, body) = match f.kind {
                    xtool::FailureKind::SignIn => (
                        format!("Sign in to Apple again to install {app}"),
                        "Apple wants your Apple ID password and code again. Open graft and choose \"Sign In to Apple…\".".to_string(),
                    ),
                    xtool::FailureKind::Question => (format!("{app} needs you before it can install"), f.message.clone()),
                    xtool::FailureKind::Device => (format!("Couldn't reach {name}"), format!("Unlock the phone and keep it plugged in, then choose Install Now. ({})", f.message)),
                    xtool::FailureKind::Build => (format!("{app} didn't build"), format!("The project has a compile error; graft tries again when it changes. ({})", f.message)),
                    xtool::FailureKind::Other => (format!("Couldn't install {app}"), f.message.clone()),
                };
                // A half-finished edit that doesn't compile isn't news;
                // anything else (sign-in, the phone) still is.
                if !(quiet && f.kind == xtool::FailureKind::Build) {
                    notify(&title, &body, true);
                }
            }
        }
        self.changed();
        let again = std::mem::take(&mut self.inner.lock().again);
        if again {
            self.project_changed();
        }
    }

    pub fn config(&self) -> Config {
        self.inner.lock().config.clone()
    }

    pub fn set_config(&self, c: Config) {
        let _ = c.save();
        self.inner.lock().config = c;
        let e = self.clone();
        std::thread::spawn(move || e.tick());
    }

    /// Everything the window shows.
    pub fn snapshot(&self) -> Value {
        let i = self.inner.lock();
        let attached: Vec<&String> = i.attached.values().collect();
        let t = now();
        let phones: Vec<Value> = i
            .saved
            .phones
            .values()
            .map(|p| {
                json!({
                    "udid": p.udid,
                    "name": if p.name.is_empty() { "iPhone" } else { &p.name },
                    "attached": attached.contains(&&p.udid),
                    "installedAt": p.installed_at,
                    "installedText": if p.installed_at == 0 { "never".to_string() } else { relative(p.installed_at) },
                    "expiresAt": p.expires_at(),
                    "expiresText": if p.installed_at == 0 { String::new() } else { relative(p.expires_at()) },
                    "expiresDate": if p.installed_at == 0 { String::new() } else { fmt_date(p.expires_at()) },
                    "expired": p.installed_at != 0 && p.expires_at() <= t,
                    "hoursLeft": if p.installed_at == 0 { -1 } else { (p.expires_at() - t) / 3600 },
                    "installedBuild": p.installed_build,
                    "upToDate": !i.build_id.is_empty() && p.installed_build == i.build_id,
                    "lastError": p.last_error,
                    "lastErrorKind": p.last_error_kind,
                    "lastAttemptText": if p.last_attempt == 0 { String::new() } else { relative(p.last_attempt) },
                })
            })
            .collect();
        json!({
            "app": i.config.app_name(),
            "config": i.config,
            "phones": phones,
            "usbmuxd": i.usbmuxd_ok,
            "socket": usbmux::socket_path(),
            "running": i.running,
            "stage": i.stage,
            "percent": i.percent,
            "buildId": i.build_id,
            "waitingOn": i.waiting_on.iter().map(|d| short_path(d)).collect::<Vec<_>>(),
            "log": i.log.iter().collect::<Vec<_>>(),
            "signInCommand": format!("{} auth login", xtool::xtool_command(&i.config.project)),
        })
    }
}

/// A folder as "~/src/acorn".
fn short_path(p: &Path) -> String {
    match p.strip_prefix(home()) {
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    }
}

/// "Mon Dec 8, 9:30 PM" in local time.
pub fn fmt_date(t: i64) -> String {
    use chrono::TimeZone;
    match chrono::Local.timestamp_opt(t, 0).single() {
        Some(d) => d.format("%a %b %-d, %-I:%M %p").to_string(),
        None => t.to_string(),
    }
}
