//! graft's engine (no Qt): keeps xtool-built iOS apps installed on the
//! phones that get plugged in.
//!
//! A free Apple ID signs apps for 7 days. Whenever a phone is plugged in
//! over USB, graft reinstalls each project whose last install is older
//! than `refresh_after_hours` or that has new commits; while it stays
//! plugged in, new commits are installed too. Only commits count: saved
//! edits never trigger an install, and an install waits while any of the
//! project's folders has uncommitted edits (a build would mix them in).
//! Installs run one at a time (the rest wait in a queue). Phones whose
//! apps are close to expiring and not plugged in get a reminder.

pub mod usbmux;
pub mod xtool;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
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
    std::env::var_os("GRAFT_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".config")).join("graft")
    })
}
pub fn state_dir() -> PathBuf {
    std::env::var_os("GRAFT_STATE_DIR").map(PathBuf::from).unwrap_or_else(|| {
        std::env::var_os("XDG_STATE_HOME").map(PathBuf::from).unwrap_or_else(|| home().join(".local/state")).join("graft")
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Config {
    /// The xtool projects to keep installed.
    pub projects: Vec<PathBuf>,
    /// Projects switched off: never installed, and taken off the phones
    /// (now, or when each is next plugged in).
    pub disabled: Vec<PathBuf>,
    /// Older configs kept one project here (read, never written).
    #[serde(skip_serializing)]
    pub project: Option<PathBuf>,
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
            projects: vec![home().join("src/acorn")],
            disabled: Vec::new(),
            project: None,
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
        std::fs::read_to_string(Self::path()).ok().map(|t| Self::parse(&t)).unwrap_or_default()
    }
    /// Reads a config, turning an old single `project` into the list.
    pub fn parse(text: &str) -> Config {
        let raw: Value = serde_json::from_str(text).unwrap_or(Value::Null);
        let mut c: Config = serde_json::from_value(raw.clone()).unwrap_or_default();
        if raw.get("projects").is_none() && c.project.is_some() {
            c.projects.clear();
        }
        c.normalize();
        c
    }
    /// Folds the old `project` into `projects` and drops duplicates.
    pub fn normalize(&mut self) {
        let mut out: Vec<PathBuf> = Vec::new();
        for p in self.project.take().into_iter().chain(self.projects.drain(..)) {
            if !p.as_os_str().is_empty() && !out.contains(&p) {
                out.push(p);
            }
        }
        self.projects = out;
        let projects = &self.projects;
        self.disabled.retain(|p| projects.contains(p));
        self.disabled.dedup();
    }
    /// Whether graft keeps `project` on the phones (not switched off).
    pub fn enabled(&self, project: &Path) -> bool {
        !self.disabled.iter().any(|p| p == project)
    }
    /// The projects switched on.
    pub fn enabled_projects(&self) -> Vec<PathBuf> {
        self.projects.iter().filter(|p| self.enabled(p)).cloned().collect()
    }
    pub fn save(&self) -> std::io::Result<()> {
        write_atomic(&Self::path(), &serde_json::to_vec_pretty(self).unwrap())
    }
}

/// The app's name, for messages: its Info.plist's CFBundleDisplayName
/// ("Acorn", "avistream"), else the folder's name capitalized. Read once
/// per project (snapshots ask for it often, some on the UI thread).
pub fn app_name(project: &Path) -> String {
    static NAMES: std::sync::OnceLock<Mutex<BTreeMap<PathBuf, String>>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(Default::default);
    if let Some(n) = names.lock().get(project) {
        return n.clone();
    }
    let n = read_app_name(project);
    names.lock().insert(project.to_path_buf(), n.clone());
    n
}

fn read_app_name(project: &Path) -> String {
    if let Ok(t) = std::fs::read_to_string(project.join("Info.plist")) {
        if let Some(i) = t.find("<key>CFBundleDisplayName</key>") {
            let rest = &t[i..];
            if let (Some(a), Some(b)) = (rest.find("<string>"), rest.find("</string>")) {
                if a < b {
                    let n = rest[a + 8..b].trim();
                    if !n.is_empty() {
                        return n.to_string();
                    }
                }
            }
        }
    }
    let n = project.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "the app".into());
    let mut c = n.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => n,
    }
}

/// The key a project's state is saved under.
pub fn project_key(project: &Path) -> String {
    project.to_string_lossy().into_owned()
}

/// One app on one phone.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppInstall {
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

impl AppInstall {
    pub fn expires_at(&self) -> i64 {
        if self.installed_at == 0 { 0 } else { self.installed_at + SIGNING_DAYS * 86400 }
    }
}

/// What graft knows about one phone.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Phone {
    pub udid: String,
    pub name: String,
    /// project_key → that app's installs on this phone.
    pub apps: BTreeMap<String, AppInstall>,
    /// Older state kept one app's fields on the phone itself (read, never
    /// written; moved into `apps` under the first project).
    #[serde(flatten, skip_serializing)]
    legacy: AppInstall,
}

impl Phone {
    pub fn app(&self, project: &Path) -> AppInstall {
        self.apps.get(&project_key(project)).cloned().unwrap_or_default()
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
    /// The saved state; an older single-app state belongs to `first`
    /// (the first project in the config).
    pub fn load(first: Option<&Path>) -> Saved {
        let mut s: Saved = std::fs::read_to_string(Self::path()).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        s.migrate(first);
        s
    }
    fn migrate(&mut self, first: Option<&Path>) {
        for p in self.phones.values_mut() {
            let old = std::mem::take(&mut p.legacy);
            if let Some(first) = first {
                if (old.installed_at != 0 || old.last_attempt != 0) && !p.apps.contains_key(&project_key(first)) {
                    p.apps.insert(project_key(first), old);
                }
            }
        }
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

/// "Acorn", "Acorn and avistream", "a, b and c".
pub fn and_list(names: &[String]) -> String {
    match names.len() {
        0 => String::new(),
        1 => names[0].clone(),
        n => format!("{} and {}", names[..n - 1].join(", "), names[n - 1]),
    }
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

/// What graft knows about one project right now.
#[derive(Default)]
struct Project {
    build_id: String,
    /// Its folders with uncommitted edits holding up an install.
    waiting_on: Vec<PathBuf>,
}

/// An install waiting for the one running to finish.
#[derive(Clone, PartialEq)]
struct Job {
    udid: String,
    project: PathBuf,
    force: bool,
    quiet: bool,
}

struct Inner {
    config: Config,
    saved: Saved,
    /// usbmuxd id → udid of the phones plugged in over USB.
    attached: BTreeMap<u64, String>,
    usbmuxd_ok: bool,
    projects: BTreeMap<PathBuf, Project>,
    /// The phone and project being installed (one xtool at a time), the
    /// step and how far.
    running: Option<(String, PathBuf)>,
    /// The running job takes the app off the phone (the project is off).
    removing: bool,
    queue: VecDeque<Job>,
    stage: String,
    percent: u8,
    log: VecDeque<String>,
}

impl Inner {
    fn project(&mut self, p: &Path) -> &mut Project {
        self.projects.entry(p.to_path_buf()).or_default()
    }
}

#[derive(Clone)]
pub struct Engine {
    inner: Arc<Mutex<Inner>>,
    sink: Arc<dyn Fn(Update) + Send + Sync>,
}

impl Engine {
    pub fn new(sink: impl Fn(Update) + Send + Sync + 'static) -> Engine {
        let config = Config::load();
        let saved = Saved::load(config.projects.first().map(|p| p.as_path()));
        Engine {
            inner: Arc::new(Mutex::new(Inner {
                config,
                saved,
                attached: BTreeMap::new(),
                usbmuxd_ok: false,
                projects: BTreeMap::new(),
                running: None,
                removing: false,
                queue: VecDeque::new(),
                stage: String::new(),
                percent: 0,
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
        std::thread::spawn(move || e.watch_projects());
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

    fn projects(&self) -> Vec<PathBuf> {
        self.inner.lock().config.projects.clone()
    }

    fn attached(&self) -> Vec<String> {
        let i = self.inner.lock();
        let mut out: Vec<String> = Vec::new();
        for u in i.attached.values() {
            if !out.contains(u) {
                out.push(u.clone());
            }
        }
        out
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
                    for project in self.projects() {
                        self.consider(&udid, &project, false, false);
                    }
                }
            }
            usbmux::Event::Detached { id } => {
                let gone = self.inner.lock().attached.remove(&id);
                if let Some(udid) = gone {
                    let name = {
                        let mut i = self.inner.lock();
                        // Its queued installs can't happen now.
                        i.queue.retain(|j| j.udid != udid);
                        i.saved.phones.get(&udid).map(|p| p.name.clone()).unwrap_or_default()
                    };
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

    /// Watches for commits: a commit (or checkout) in the repository of a
    /// project or of any folder it lists installs that project's new
    /// version on the phones plugged in, a couple of seconds after it
    /// settles. Only the git folders are watched, not the working trees.
    fn watch_projects(&self) {
        use notify::{RecursiveMode, Watcher};
        let (tx, rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
        // Watched git folder → the projects that read from that repository.
        let mut watched: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        let mut watcher = match notify::recommended_watcher(move |ev| {
            let _ = tx.send(ev);
        }) {
            Ok(w) => w,
            Err(e) => {
                self.log(format!("Can't watch the projects for commits ({e}); checking every 10 minutes instead"));
                return;
            }
        };
        let mut committed: BTreeSet<PathBuf> = BTreeSet::new();
        let mut last_check: Option<std::time::Instant> = None;
        let debug = std::env::var_os("GRAFT_DEBUG_WATCH").is_some();
        loop {
            // The repositories of each project and the folders it lists
            // (.graft-watch), again every minute in case any changed.
            if last_check.map_or(true, |t| t.elapsed() > Duration::from_secs(60)) {
                last_check = Some(std::time::Instant::now());
                let mut want: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
                for project in self.projects() {
                    for d in xtool::sources(&project) {
                        for r in xtool::ref_dirs(&d) {
                            let v = want.entry(r).or_default();
                            if !v.contains(&project) {
                                v.push(project.clone());
                            }
                        }
                    }
                }
                let old: Vec<PathBuf> = watched.keys().filter(|d| !want.contains_key(*d)).cloned().collect();
                for d in old {
                    let _ = watcher.unwatch(&d);
                    watched.remove(&d);
                }
                for (d, projects) in want {
                    if let Some(v) = watched.get_mut(&d) {
                        *v = projects;
                        continue;
                    }
                    // refs/heads: branches with slashes are folders.
                    let mode = if d.ends_with("refs/heads") { RecursiveMode::Recursive } else { RecursiveMode::NonRecursive };
                    if watcher.watch(&d, mode).is_ok() {
                        watched.insert(d, projects);
                    }
                }
            }
            match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(Ok(ev)) => {
                    if debug {
                        eprintln!("watch: {:?} {:?}", ev.kind, ev.paths);
                    }
                    if matches!(ev.kind, notify::EventKind::Create(_) | notify::EventKind::Modify(_) | notify::EventKind::Remove(_)) {
                        for p in ev.paths.iter().filter(|p| xtool::is_ref_change(p)) {
                            for (d, projects) in &watched {
                                if p.starts_with(d) {
                                    committed.extend(projects.iter().cloned());
                                }
                            }
                        }
                    }
                }
                Ok(Err(_)) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    for project in std::mem::take(&mut committed) {
                        if debug {
                            eprintln!("watch: settled after a commit for {}", project.display());
                        }
                        self.project_changed(&project);
                    }
                }
                Err(_) => return,
            }
            if watched.is_empty() {
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }

    fn project_changed(&self, project: &Path) {
        let build = xtool::build_id(project).unwrap_or_default();
        let before = std::mem::replace(&mut self.inner.lock().project(project).build_id, build.clone());
        if before == build {
            return;
        }
        self.changed();
        let attached = self.attached();
        if !attached.is_empty() {
            self.log(format!("New commits in {} ({build})", app_name(project)));
        }
        // Commits while developing: no notifications for each one (the
        // window and the tray icon still show how it went).
        for udid in &attached {
            self.consider(udid, project, false, true);
        }
    }

    /// Every 10 minutes: reinstall the apps on plugged-in phones that are
    /// due or out of date; remind about unplugged phones close to expiring.
    pub fn tick(&self) {
        let projects = self.projects();
        for project in &projects {
            let build = xtool::build_id(project).unwrap_or_default();
            self.inner.lock().project(project).build_id = build;
        }
        self.changed();
        let attached = self.attached();
        for udid in &attached {
            for project in &projects {
                self.consider(udid, project, false, false);
            }
        }
        let (cfg, phones) = {
            let i = self.inner.lock();
            (i.config.clone(), i.saved.phones.clone())
        };
        let t = now();
        for p in phones.values() {
            if attached.contains(&p.udid) {
                continue;
            }
            for project in &projects {
                let a = p.app(project);
                if a.installed_at == 0 || !cfg.enabled(project) {
                    continue;
                }
                let left = a.expires_at() - t;
                let due = left < cfg.remind_hours as i64 * 3600;
                // At most every 12 hours.
                if !due || t - a.reminded_at <= 12 * 3600 {
                    continue;
                }
                let app = app_name(project);
                if left <= 0 {
                    notify(&format!("{app} has expired on {}", p.name), "Plug the phone into this computer and graft will reinstall it.", true);
                } else {
                    notify(
                        &format!("Plug in {} tonight", p.name),
                        &format!("{app}'s 7-day signing runs out {}. Plug the phone into this computer and graft will reinstall it.", relative(a.expires_at())),
                        false,
                    );
                }
                let mut i = self.inner.lock();
                if let Some(s) = i.saved.phones.get_mut(&p.udid) {
                    s.apps.entry(project_key(project)).or_default().reminded_at = t;
                }
                i.saved.save();
            }
        }
    }

    /// Installs `project` on `udid` if it's due (or `force`d), on a worker
    /// thread; queued when another install is running.
    pub fn consider(&self, udid: &str, project: &Path, force: bool, quiet: bool) {
        let (cfg, phone) = {
            let i = self.inner.lock();
            (i.config.clone(), i.saved.phones.get(udid).cloned().unwrap_or_default())
        };
        let remove = !cfg.enabled(project);
        if remove {
            // Switched off: take it off the phone if graft put it there
            // (or always, when forced: the switch was just turned off).
            let a = phone.app(project);
            let failed_recently = a.last_error_kind == "remove" && now() - a.last_attempt < 3600;
            if !force && (a.installed_at == 0 || failed_recently) {
                self.set_waiting(project, Vec::new());
                return;
            }
        } else if !force {
            if !cfg.automatic {
                return;
            }
            let a = phone.app(project);
            let build = xtool::build_id(project).unwrap_or_default();
            let old = now() - a.installed_at >= cfg.refresh_after_hours as i64 * 3600;
            let changed = !build.is_empty() && build != a.installed_build;
            // Don't retry the same failing build on every tick: wait for a
            // change, a replug... or an hour.
            let failed_recently = !a.last_error.is_empty() && a.last_attempt_build == build && now() - a.last_attempt < 3600;
            if !(old || changed) || failed_recently {
                self.set_waiting(project, Vec::new());
                return;
            }
            // Uncommitted edits would go into the build: wait for them to
            // be committed (that commit starts the install). Unless the app
            // is about to expire: a working app with them beats none.
            let dirty = xtool::uncommitted(project);
            let expiring = a.installed_at != 0 && a.expires_at() - now() < cfg.remind_hours as i64 * 3600;
            if !dirty.is_empty() && !expiring {
                self.set_waiting(project, dirty);
                return;
            }
            self.set_waiting(project, Vec::new());
        }
        // Claim xtool under one lock: an automatic install and "Install
        // Now", or two projects, can all get here (one xtool at a time).
        {
            let mut i = self.inner.lock();
            if i.running.is_some() {
                // Runs once the current install ends (re-checked then
                // unless forced), even when it's this same one: new
                // commits during it get a look afterwards.
                match i.queue.iter_mut().find(|j| j.udid == udid && j.project == project) {
                    Some(j) => {
                        j.force |= force;
                        j.quiet &= quiet;
                    }
                    None => i.queue.push_back(Job { udid: udid.to_string(), project: project.to_path_buf(), force, quiet }),
                }
                drop(i);
                self.changed();
                return;
            }
            i.running = Some((udid.to_string(), project.to_path_buf()));
            i.removing = remove;
        }
        let e = self.clone();
        let udid = udid.to_string();
        let project = project.to_path_buf();
        if remove {
            std::thread::spawn(move || e.remove(&udid, &project, &phone.name, quiet));
        } else {
            std::thread::spawn(move || e.install(&udid, &project, &cfg, &phone.name, quiet));
        }
    }

    /// Switches `project` on or off. On: installs it now on the phones
    /// plugged in (others get it when plugged in). Off: takes it off the
    /// phones plugged in now, and off the others when they're plugged in.
    pub fn set_enabled(&self, project: &Path, on: bool) {
        let c = {
            let mut i = self.inner.lock();
            if i.config.enabled(project) == on {
                return;
            }
            if on {
                i.config.disabled.retain(|p| p != project);
            } else {
                i.config.disabled.push(project.to_path_buf());
            }
            i.config.normalize();
            i.config.clone()
        };
        let _ = c.save();
        let app = app_name(project);
        self.log(if on { format!("{app} switched on") } else { format!("{app} switched off") });
        self.changed();
        for udid in self.attached() {
            self.consider(&udid, project, true, false);
        }
    }

    /// Takes `project`'s app off the phone (it was switched off).
    fn remove(&self, udid: &str, project: &Path, name: &str, quiet: bool) {
        let app = app_name(project);
        {
            let mut i = self.inner.lock();
            i.stage = "Removing".into();
            i.percent = 0;
        }
        self.changed();
        self.log(format!("Removing {app} from {name}…"));
        let result = match xtool::bundle_id(project) {
            Some(b) => xtool::uninstall(udid, &b),
            None => Err(format!("no bundleID in {}", short_path(&project.join("xtool.yml")))),
        };
        let t = now();
        {
            let mut i = self.inner.lock();
            i.running = None;
            i.removing = false;
            i.stage.clear();
            let p = i.saved.phones.entry(udid.to_string()).or_default();
            p.udid = udid.to_string();
            let a = p.apps.entry(project_key(project)).or_default();
            match &result {
                // Gone: nothing to reinstall or remind about.
                Ok(()) => *a = AppInstall::default(),
                Err(e) => {
                    a.last_attempt = t;
                    a.last_error = format!("Couldn't remove it: {e}");
                    a.last_error_kind = "remove".into();
                }
            }
            i.saved.save();
        }
        match result {
            Ok(()) => self.log(format!("Removed {app} from {name}")),
            Err(e) => {
                self.log(format!("Removing {app} from {name} failed: {e}"));
                if !quiet {
                    notify(&format!("Couldn't remove {app} from {name}"), &format!("Unlock the phone and keep it plugged in; graft tries again when it's plugged in. ({e})"), true);
                }
            }
        }
        self.next_job(false);
    }

    /// Records (and logs, when it changes) the folders an install waits on.
    fn set_waiting(&self, project: &Path, dirty: Vec<PathBuf>) {
        let new = {
            let mut i = self.inner.lock();
            let p = i.project(project);
            if p.waiting_on == dirty {
                return;
            }
            p.waiting_on = dirty.clone();
            !dirty.is_empty()
        };
        if new {
            let names: Vec<String> = dirty.iter().map(|d| short_path(d)).collect();
            self.log(format!("Waiting for uncommitted edits to be committed before installing {}: {}", app_name(project), names.join(", ")));
        }
        self.changed();
    }

    /// Install now on the phone plugged in (the first one, if several):
    /// `project`, or every project when None.
    pub fn install_now(&self, project: Option<&Path>) -> bool {
        let Some(udid) = self.attached().into_iter().next() else { return false };
        let projects = match project {
            Some(p) => vec![p.to_path_buf()],
            None => self.config().enabled_projects(),
        };
        if projects.is_empty() {
            return false;
        }
        for p in &projects {
            self.consider(&udid, p, true, false);
        }
        true
    }

    /// Whether an install is running or waiting.
    pub fn busy(&self) -> bool {
        let i = self.inner.lock();
        i.running.is_some() || !i.queue.is_empty()
    }

    fn install(&self, udid: &str, project: &Path, cfg: &Config, name: &str, quiet: bool) {
        let app = app_name(project);
        let build = xtool::build_id(project).unwrap_or_default();
        // (Install Now, or an app about to expire, can build with
        // uncommitted edits.)
        let dirty_before = !xtool::uncommitted(project).is_empty();
        {
            let mut i = self.inner.lock();
            i.stage = "Starting".into();
            i.percent = 0;
            i.project(project).build_id = build.clone();
        }
        self.changed();
        self.log(format!("Installing {app} ({build}) on {name}…"));
        let log_dir = state_dir().join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let slug: String = app.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        let log_path = log_dir.join(format!("{}-{slug}.log", now()));
        let mut file = std::fs::File::create(&log_path).ok();
        let e = self.clone();
        let result = xtool::install(project, &cfg.configuration, udid, |line| match line {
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
        let mixed = dirty_before || !xtool::uncommitted(project).is_empty();
        let installed = if mixed { format!("{build}+edits") } else { build.clone() };
        let t = now();
        {
            let mut i = self.inner.lock();
            i.running = None;
            i.stage.clear();
            i.percent = 0;
            let p = i.saved.phones.entry(udid.to_string()).or_default();
            p.udid = udid.to_string();
            let a = p.apps.entry(project_key(project)).or_default();
            a.last_attempt = t;
            a.last_attempt_build = build.clone();
            match &result {
                Ok(_) => {
                    a.installed_at = t;
                    a.installed_build = installed.clone();
                    a.last_error.clear();
                    a.last_error_kind.clear();
                }
                Err(f) => {
                    a.last_error = f.message.clone();
                    a.last_error_kind = serde_json::to_value(f.kind).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
                }
            }
            i.saved.save();
        }
        let sign_in = matches!(&result, Err(f) if f.kind == xtool::FailureKind::SignIn);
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
                self.log(format!("Installing {app} failed: {}", f.message));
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
        self.next_job(sign_in);
    }

    /// Starts the next job waiting, if any (the same phone needs the same
    /// sign-in, so after a sign-in failure only forced ones go ahead).
    /// Each is decided afresh: a project switched off meanwhile is removed
    /// instead, and one switched back on is installed.
    fn next_job(&self, sign_in: bool) {
        loop {
            let job = {
                let mut i = self.inner.lock();
                if i.running.is_some() {
                    break;
                }
                match i.queue.pop_front() {
                    Some(j) => j,
                    None => break,
                }
            };
            if sign_in && !job.force && self.config().enabled(&job.project) {
                continue;
            }
            self.consider(&job.udid, &job.project, job.force, job.quiet);
        }
        self.changed();
    }

    pub fn config(&self) -> Config {
        self.inner.lock().config.clone()
    }

    pub fn set_config(&self, mut c: Config) {
        c.normalize();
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
        let projects = &i.config.projects;
        let build_of = |p: &Path| i.projects.get(p).map(|s| s.build_id.clone()).unwrap_or_default();
        let apps: Vec<Value> = projects
            .iter()
            .map(|p| {
                let s = i.projects.get(p);
                json!({
                    "project": project_key(p),
                    "path": short_path(p),
                    "name": app_name(p),
                    "buildId": build_of(p),
                    "waitingOn": s.map(|s| s.waiting_on.iter().map(|d| short_path(d)).collect::<Vec<_>>()).unwrap_or_default(),
                    "enabled": i.config.enabled(p),
                    "running": i.running.as_ref().is_some_and(|(_, rp)| rp == p),
                    "queued": i.queue.iter().any(|j| &j.project == p),
                })
            })
            .collect();
        let phones: Vec<Value> = i
            .saved
            .phones
            .values()
            .map(|ph| {
                let papps: Vec<Value> = projects
                    .iter()
                    .map(|proj| {
                        let a = ph.app(proj);
                        let build = build_of(proj);
                        json!({
                            "project": project_key(proj),
                            "app": app_name(proj),
                            "installedAt": a.installed_at,
                            "installedText": if a.installed_at == 0 { "never".to_string() } else { relative(a.installed_at) },
                            "expiresAt": a.expires_at(),
                            "expiresText": if a.installed_at == 0 { String::new() } else { relative(a.expires_at()) },
                            "expiresDate": if a.installed_at == 0 { String::new() } else { fmt_date(a.expires_at()) },
                            "expired": a.installed_at != 0 && a.expires_at() <= t,
                            "hoursLeft": if a.installed_at == 0 { -1 } else { (a.expires_at() - t) / 3600 },
                            "installedBuild": a.installed_build,
                            "buildId": build,
                            "upToDate": !build.is_empty() && a.installed_build == build,
                            "lastError": a.last_error,
                            "lastErrorKind": a.last_error_kind,
                            "lastAttemptText": if a.last_attempt == 0 { String::new() } else { relative(a.last_attempt) },
                            "enabled": i.config.enabled(proj),
                            "removing": i.removing && i.running.as_ref().is_some_and(|(ru, rp)| ru == &ph.udid && rp == proj),
                            "installing": !i.removing && i.running.as_ref().is_some_and(|(ru, rp)| ru == &ph.udid && rp == proj),
                            "queued": i.queue.iter().any(|j| j.udid == ph.udid && &j.project == proj),
                        })
                    })
                    .collect();
                json!({
                    "udid": ph.udid,
                    "name": if ph.name.is_empty() { "iPhone" } else { &ph.name },
                    "attached": attached.contains(&&ph.udid),
                    "apps": papps,
                })
            })
            .collect();
        let names: Vec<String> = projects.iter().filter(|p| i.config.enabled(p)).map(|p| app_name(p)).collect();
        json!({
            "app": if names.is_empty() { "your apps".to_string() } else { and_list(&names) },
            "apps": apps,
            "config": i.config,
            "phones": phones,
            "usbmuxd": i.usbmuxd_ok,
            "socket": usbmux::socket_path(),
            "running": i.running.as_ref().map(|(u, _)| u.clone()),
            "runningProject": i.running.as_ref().map(|(_, p)| project_key(p)),
            "runningApp": i.running.as_ref().map(|(_, p)| app_name(p)),
            "removing": i.removing,
            "queued": i.queue.len(),
            "stage": i.stage,
            "percent": i.percent,
            "log": i.log.iter().collect::<Vec<_>>(),
            "signInCommand": format!("{} auth login", projects.first().map(|p| xtool::xtool_command(p)).unwrap_or_else(|| "xtool".into())),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_single_project_config() {
        let c = Config::parse(r#"{"project": "/x/acorn", "automatic": false}"#);
        assert_eq!(c.projects, vec![PathBuf::from("/x/acorn")]);
        assert!(!c.automatic);
        assert!(!serde_json::to_string(&c).unwrap().contains("\"project\""));
        let c = Config::parse(r#"{"projects": ["/a", "/b", "/a"], "project": "/b"}"#);
        assert_eq!(c.projects, vec![PathBuf::from("/b"), PathBuf::from("/a")]);
        let c = Config::parse(r#"{"automatic": true}"#);
        assert_eq!(c.projects, Config::default().projects);
    }

    #[test]
    fn switched_off_projects() {
        let c = Config::parse(r#"{"projects": ["/a", "/b"], "disabled": ["/b", "/gone", "/b"]}"#);
        assert_eq!(c.disabled, vec![PathBuf::from("/b")]);
        assert!(c.enabled(Path::new("/a")) && !c.enabled(Path::new("/b")));
        assert_eq!(c.enabled_projects(), vec![PathBuf::from("/a")]);
        assert!(Config::parse(r#"{"projects": ["/a"]}"#).enabled(Path::new("/a")));
    }

    #[test]
    fn old_single_app_state() {
        let mut s: Saved = serde_json::from_str(r#"{"phones":{"u":{"udid":"u","name":"iPhone","installedAt":100,"installedBuild":"abc"}}}"#).unwrap();
        s.migrate(Some(Path::new("/x/acorn")));
        let a = s.phones["u"].app(Path::new("/x/acorn"));
        assert_eq!((a.installed_at, a.installed_build.as_str()), (100, "abc"));
        let out = serde_json::to_value(&s).unwrap();
        assert!(out["phones"]["u"].get("installedAt").is_none());
        assert_eq!(out["phones"]["u"]["apps"]["/x/acorn"]["installedAt"], 100);
    }
}
