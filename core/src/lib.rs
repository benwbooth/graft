//! graft's engine (no Qt): keeps xtool-built iOS apps installed on the
//! phones that get plugged in.
//!
//! A free Apple ID signs apps for 7 days. Whenever a phone is plugged in
//! over USB, graft reinstalls each project whose last install is older
//! than `refresh_after_hours` or that changed since; while it stays
//! plugged in, every change (a saved edit or a commit) is installed too.
//! Installs run one at a time (the rest wait in a queue). Phones whose
//! apps are close to expiring and not plugged in get a reminder.

pub mod phone;
pub mod usbmux;
pub mod webclips;
pub mod wifi;
pub mod xtool;

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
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
    /// Also install over Wi-Fi when the phone isn't plugged in (it must
    /// have been plugged in once, which turns its Wi-Fi connections on).
    pub wifi: bool,
    /// Projects that may only ever go on the phones listed (project path →
    /// udids). Every other phone never gets them, whatever its switches say:
    /// checked before every install.
    pub only_on: BTreeMap<PathBuf, Vec<String>>,
    /// Home Screen icons for each project's web version (.graft-webclips).
    pub webclips: bool,
    /// The Home Screen folder graft gathers them into.
    pub webclip_folder: String,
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
            wifi: true,
            only_on: BTreeMap::new(),
            webclips: true,
            webclip_folder: "Web Apps".into(),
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
    /// Whether `project` may go on the phone `udid` at all: both `only_on`
    /// and the project's own `.graft-only-on` (udids, one per line) must
    /// allow it, so the rule holds even if this config is lost.
    pub fn allowed_on(&self, project: &Path, udid: &str) -> bool {
        let config_ok = match self.only_on.get(project) {
            Some(phones) => phones.iter().any(|u| u == udid),
            None => true,
        };
        config_ok && project_only_on(project).is_none_or(|phones| phones.iter().any(|u| u == udid))
    }
    /// Whether graft keeps `project` on `phone`: switched on, allowed there,
    /// and not switched off for that phone.
    pub fn wanted(&self, project: &Path, phone: &Phone) -> bool {
        self.enabled(project) && self.allowed_on(project, &phone.udid) && !phone.off.iter().any(|k| *k == project_key(project))
    }
    /// The projects switched on.
    pub fn enabled_projects(&self) -> Vec<PathBuf> {
        self.projects.iter().filter(|p| self.enabled(p)).cloned().collect()
    }
    pub fn save(&self) -> std::io::Result<()> {
        write_atomic(&Self::path(), &serde_json::to_vec_pretty(self).unwrap())
    }
}

/// The phones a project's `.graft-only-on` allows (None: no such file).
/// Re-read whenever the file changes; an unreadable file allows nothing.
pub fn project_only_on(project: &Path) -> Option<Vec<String>> {
    use std::collections::HashMap;
    use std::sync::OnceLock;
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, (Option<std::time::SystemTime>, Option<Vec<String>>)>>> = OnceLock::new();
    let path = project.join(".graft-only-on");
    let meta = std::fs::metadata(&path).ok();
    let stamp = meta.as_ref().and_then(|m| m.modified().ok());
    let mut cache = CACHE.get_or_init(Default::default).lock();
    if let Some((s, v)) = cache.get(project) {
        if *s == stamp {
            return v.clone();
        }
    }
    let v = meta.map(|_| {
        std::fs::read_to_string(&path)
            .map(|t| t.lines().map(|l| l.split('#').next().unwrap_or("").trim().to_string()).filter(|l| !l.is_empty()).collect())
            .unwrap_or_default()
    });
    cache.insert(project.to_path_buf(), (stamp, v.clone()));
    v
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
    /// graft turned on the phone's Wi-Fi connections (it shows up on Wi-Fi).
    pub wifi_enabled: bool,
    /// Projects (project_key) switched off for this phone only.
    pub off: Vec<String>,
    /// Web apps (their names) left off this phone.
    pub webclips_off: Vec<String>,
    /// The web apps profile last sent (its hash), whether the person has
    /// installed it, and the profile whose icons are gathered in a folder.
    pub webclips_sent: String,
    pub webclips_installed: bool,
    pub webclips_gathered: String,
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

/// A desktop notification over D-Bus (off the caller's thread, given up
/// after 10 s so a missing notification daemon can't stall anything).
pub fn notify(summary: &str, body: &str, urgent: bool) {
    if std::env::var_os("GRAFT_NO_NOTIFY").is_some() {
        return;
    }
    let (summary, body) = (summary.to_string(), body.to_string());
    std::thread::spawn(move || {
        let Ok(conn) = zbus::blocking::connection::Builder::session()
            .and_then(|b| b.method_timeout(std::time::Duration::from_secs(10)).build()) else { return };
        let mut hints: std::collections::HashMap<&str, zbus::zvariant::Value> = std::collections::HashMap::new();
        hints.insert("desktop-entry", "graft".into());
        hints.insert("urgency", (if urgent { 2u8 } else { 1u8 }).into());
        let _ = conn.call_method(Some("org.freedesktop.Notifications"), "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"), "Notify",
            &("graft", 0u32, "graft", summary.as_str(), body.as_str(), Vec::<&str>::new(), hints, -1i32));
    });
}

/// Shows `dir` in the file manager, through the desktop portal's OpenURI
/// (no xdg-open).
pub fn open_folder(dir: &std::path::Path) {
    let Ok(conn) = zbus::blocking::Connection::session() else { return };
    let Ok(f) = std::fs::File::open(dir) else { return };
    let fd = zbus::zvariant::Fd::from(std::os::fd::AsFd::as_fd(&f));
    let opts: std::collections::HashMap<&str, zbus::zvariant::Value> = std::collections::HashMap::new();
    let _ = conn.call_method(Some("org.freedesktop.portal.Desktop"), "/org/freedesktop/portal/desktop",
        Some("org.freedesktop.portal.OpenURI"), "OpenFile", &("", fd, opts));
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

/// The phone's name ("Ben's iPhone").
fn device_name(udid: &str, usb: bool) -> Option<String> {
    phone::name(udid, usb)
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
    /// usbmuxd id → udid of the phones reachable, and whether that's
    /// over USB (else Wi-Fi). A phone on both has two entries.
    attached: BTreeMap<u64, (String, bool)>,
    usbmuxd_ok: bool,
    projects: BTreeMap<PathBuf, Project>,
    /// The phone and project being installed (one xtool at a time), the
    /// step and how far.
    running: Option<(String, PathBuf)>,
    /// The running job takes the app off the phone (the project is off).
    removing: bool,
    queue: VecDeque<Job>,
    /// Phones whose web apps are being looked after now.
    webclips_busy: Vec<String>,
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
                webclips_busy: Vec::new(),
                stage: String::new(),
                percent: 0,
                log: VecDeque::new(),
            })),
            sink: Arc::new(sink),
        }
    }

    /// Starts watching usbmuxd, and a check every 10 minutes (changes
    /// while plugged in, expiry reminders).
    pub fn start(&self) {
        let e = self.clone();
        std::thread::spawn(move || {
            e.run_netmuxd();
            e.watch_usb();
        });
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
        let wifi = i.config.wifi;
        for (u, usb) in i.attached.values() {
            if (*usb || wifi) && !out.contains(u) {
                out.push(u.clone());
            }
        }
        out
    }

    /// How to reach `udid`: Some(true) USB, Some(false) Wi-Fi only.
    fn connection(&self, udid: &str) -> Option<bool> {
        let i = self.inner.lock();
        let mut found = None;
        for (u, usb) in i.attached.values() {
            if u == udid && (*usb || i.config.wifi) {
                found = Some(found.unwrap_or(false) || *usb);
            }
        }
        found
    }

    /// Runs netmuxd (phones on Wi-Fi) in front of the system usbmuxd for
    /// as long as graft runs, restarting it when it dies. Without netmuxd
    /// graft talks to usbmuxd directly (USB only). Returns once the first
    /// start has settled, so the device watcher picks the right socket.
    fn run_netmuxd(&self) {
        let Some(bin) = wifi::netmuxd() else {
            self.log("netmuxd isn't installed, so graft only sees phones on USB".into());
            return;
        };
        let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
        let e = self.clone();
        std::thread::spawn(move || {
            let mut ready_tx = Some(ready_tx);
            let mut failures = 0u32;
            loop {
                let started = std::time::Instant::now();
                match wifi::spawn_netmuxd(&bin) {
                    Ok(mut child) => {
                        let sock = wifi::socket();
                        let mut up = false;
                        for _ in 0..50 {
                            if std::os::unix::net::UnixStream::connect(&sock).is_ok() {
                                up = true;
                                break;
                            }
                            if child.try_wait().ok().flatten().is_some() {
                                break;
                            }
                            std::thread::sleep(Duration::from_millis(100));
                        }
                        if up {
                            usbmux::use_netmuxd(Some(sock.to_string_lossy().into_owned()));
                            failures = 0;
                        }
                        if let Some(t) = ready_tx.take() {
                            let _ = t.send(());
                        }
                        let mut err = String::new();
                        if let Some(mut s) = child.stderr.take() {
                            use std::io::Read;
                            let _ = s.read_to_string(&mut err);
                        }
                        let status = child.wait();
                        usbmux::use_netmuxd(None);
                        let last = err.lines().filter(|l| !l.trim().is_empty()).last().unwrap_or("").to_string();
                        e.log(format!("netmuxd stopped ({}{}); USB only until it's back", status.map(|s| s.to_string()).unwrap_or_default(), if last.is_empty() { String::new() } else { format!(": {last}") }));
                    }
                    Err(err) => {
                        if let Some(t) = ready_tx.take() {
                            let _ = t.send(());
                        }
                        e.log(format!("Couldn't start netmuxd ({err}); USB only"));
                    }
                }
                if started.elapsed() < Duration::from_secs(60) {
                    failures += 1;
                }
                // Back off when it keeps dying: 5 s, then up to 5 minutes.
                std::thread::sleep(Duration::from_secs((5u64 << failures.min(6)).min(300)));
            }
        });
        let _ = ready_rx.recv_timeout(Duration::from_secs(10));
    }

    /// Turns on Wi-Fi connections on a phone just plugged in, once.
    fn enable_wifi(&self, udid: &str, name: &str) {
        {
            let i = self.inner.lock();
            if !i.config.wifi || !usbmux::via_netmuxd() || i.saved.phones.get(udid).is_some_and(|p| p.wifi_enabled) {
                return;
            }
        }
        match wifi::enable_wifi_connections(udid) {
            Ok(changed) => {
                {
                    let mut i = self.inner.lock();
                    if let Some(p) = i.saved.phones.get_mut(udid) {
                        p.wifi_enabled = true;
                    }
                    i.saved.save();
                }
                if changed {
                    self.log(format!("Turned on Wi-Fi installs on {name}: from now on graft also installs while it's on this network"));
                }
                self.changed();
            }
            Err(err) => self.log(format!("Couldn't turn on Wi-Fi installs on {name} yet ({err}); trying again next time it's plugged in")),
        }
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
                let (before, wifi) = {
                    let mut i = self.inner.lock();
                    i.usbmuxd_ok = true;
                    let wifi = i.config.wifi;
                    let before = i.attached.values().filter(|(u, _)| u == &udid).map(|(_, b)| *b).collect::<Vec<_>>();
                    i.attached.insert(id, (udid.clone(), usb));
                    (before, wifi)
                };
                if !usb && !wifi {
                    return;
                }
                let new_usb = usb && !before.contains(&true);
                let new_any = before.is_empty() || (before.iter().all(|b| !b) && !wifi);
                if new_usb || new_any {
                    let name = device_name(&udid, usb).unwrap_or_else(|| "iPhone".into());
                    {
                        let mut i = self.inner.lock();
                        let p = i.saved.phones.entry(udid.clone()).or_default();
                        p.udid = udid.clone();
                        p.name = name.clone();
                        if !usb {
                            // It only shows up on Wi-Fi when that's on.
                            p.wifi_enabled = true;
                        }
                        i.saved.save();
                    }
                    self.log(if usb { format!("{name} plugged in") } else { format!("{name} is on Wi-Fi") });
                    self.changed();
                    if usb {
                        let e = self.clone();
                        let (u, n) = (udid.clone(), name.clone());
                        std::thread::spawn(move || e.enable_wifi(&u, &n));
                    }
                    if new_any {
                        for project in self.projects() {
                            self.consider(&udid, &project, false, false);
                        }
                        self.sync_webclips(&udid, false);
                    }
                }
            }
            usbmux::Event::Detached { id } => {
                let gone = self.inner.lock().attached.remove(&id);
                if let Some((udid, usb)) = gone {
                    let still = self.connection(&udid);
                    let name = {
                        let mut i = self.inner.lock();
                        if still.is_none() {
                            // Its queued installs can't happen now.
                            i.queue.retain(|j| j.udid != udid);
                        }
                        i.saved.phones.get(&udid).map(|p| p.name.clone()).unwrap_or_default()
                    };
                    let name = if name.is_empty() { "iPhone".to_string() } else { name };
                    let wifi = self.config().wifi;
                    if usb {
                        self.log(if still.is_some() { format!("{name} unplugged; still reachable on Wi-Fi") } else { format!("{name} unplugged") });
                    } else if wifi && still.is_none() {
                        self.log(format!("{name} left Wi-Fi"));
                    }
                    self.changed();
                }
            }
            usbmux::Event::Listening => {}
        }
        // The first message proves usbmuxd answers, even with nothing plugged in.
        if !self.inner.lock().usbmuxd_ok {
            self.inner.lock().usbmuxd_ok = true;
            self.changed();
        }
    }

    /// Watches the projects and the folders they list (.graft-watch): any
    /// saved edit or commit installs that project's new version on the
    /// phones plugged in, a couple of seconds after the changes settle.
    /// Files git ignores (build output, target/) don't count.
    fn watch_projects(&self) {
        use notify::{RecursiveMode, Watcher};
        let (tx, rx) = std::sync::mpsc::channel::<notify::Result<notify::Event>>();
        // Watched folder → the projects built from it.
        let mut watched: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
        let mut watcher = match notify::recommended_watcher(move |ev| {
            let _ = tx.send(ev);
        }) {
            Ok(w) => w,
            Err(e) => {
                self.log(format!("Can't watch the projects for changes ({e}); checking every 10 minutes instead"));
                return;
            }
        };
        // Changed paths since the last look, and the projects with a commit.
        let mut pending: BTreeSet<PathBuf> = BTreeSet::new();
        let mut committed: BTreeSet<PathBuf> = BTreeSet::new();
        let mut last_check: Option<std::time::Instant> = None;
        let debug = std::env::var_os("GRAFT_DEBUG_WATCH").is_some();
        loop {
            // Again every minute in case the projects or their lists changed.
            if last_check.map_or(true, |t| t.elapsed() > Duration::from_secs(60)) {
                last_check = Some(std::time::Instant::now());
                let mut want: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
                for project in self.projects() {
                    for d in xtool::sources(&project) {
                        let v = want.entry(d).or_default();
                        if !v.contains(&project) {
                            v.push(project.clone());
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
                    if watcher.watch(&d, RecursiveMode::Recursive).is_ok() {
                        watched.insert(d, projects);
                    }
                }
            }
            match rx.recv_timeout(Duration::from_secs(2)) {
                Ok(Ok(ev)) => {
                    if debug {
                        eprintln!("watch: {:?} {:?}", ev.kind, ev.paths);
                    }
                    // Only writes count: git (ours included) reading files
                    // would otherwise look like changes, forever.
                    if matches!(ev.kind, notify::EventKind::Create(_) | notify::EventKind::Modify(_) | notify::EventKind::Remove(_)) {
                        for p in ev.paths {
                            match xtool::git_internal(&p) {
                                Some(true) => {
                                    for (d, projects) in &watched {
                                        if p.starts_with(d) {
                                            committed.extend(projects.iter().cloned());
                                        }
                                    }
                                }
                                Some(false) => {}
                                None if pending.len() < 5000 => {
                                    pending.insert(p);
                                }
                                None => {}
                            }
                        }
                    }
                }
                Ok(Err(_)) => {}
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    // Settled for 2 s: which projects got changes git doesn't ignore?
                    let mut changed = std::mem::take(&mut committed);
                    let paths: Vec<PathBuf> = std::mem::take(&mut pending).into_iter().collect();
                    for (d, projects) in &watched {
                        if projects.iter().all(|p| changed.contains(p)) {
                            continue;
                        }
                        let mine: Vec<PathBuf> = paths.iter().filter(|p| p.starts_with(d)).cloned().collect();
                        if !mine.is_empty() && !xtool::not_ignored(d, &mine).is_empty() {
                            changed.extend(projects.iter().cloned());
                        }
                    }
                    for project in changed {
                        if debug {
                            eprintln!("watch: settled, {} changed", project.display());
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
            self.log(format!("{} changed ({build})", app_name(project)));
        }
        // Edits while developing: no notifications for each one (the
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
            self.sync_webclips(udid, false);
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
                if a.installed_at == 0 || !cfg.wanted(project, p) {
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
                    notify(&format!("{app} has expired on {}", p.name), if p.wifi_enabled && cfg.wifi { "Plug the phone into this computer, or bring it onto this Wi-Fi, and graft will reinstall it." } else { "Plug the phone into this computer and graft will reinstall it." }, true);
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

    /// Looks after the Home Screen web apps on a connected phone (on a
    /// thread): sends the profile when the list changed, notices when it's
    /// been installed, then gathers the icons into their folder once.
    /// `force` sends the profile again even if it was sent before.
    pub fn sync_webclips(&self, udid: &str, force: bool) {
        let cfg = self.config();
        if !cfg.webclips {
            return;
        }
        let Some(usb) = self.connection(udid) else { return };
        let phone = self.inner.lock().saved.phones.get(udid).cloned().unwrap_or_default();
        // This phone's: its projects' web apps, less the ones left off it.
        let clips: Vec<webclips::WebClip> = cfg
            .projects
            .iter()
            .filter(|p| cfg.allowed_on(p, udid))
            .flat_map(|p| webclips::listed(p))
            .filter(|c| !phone.webclips_off.contains(&c.label))
            .collect();
        if clips.is_empty() && phone.webclips_sent.is_empty() {
            return;
        }
        {
            let mut i = self.inner.lock();
            if i.webclips_busy.iter().any(|u| u == udid) {
                return;
            }
            i.webclips_busy.push(udid.to_string());
        }
        let e = self.clone();
        let udid = udid.to_string();
        std::thread::spawn(move || {
            let r = e.webclips_step(&udid, usb, &cfg, &clips, force);
            e.inner.lock().webclips_busy.retain(|u| u != &udid);
            if let Err(err) = r {
                e.log(format!("Home Screen web apps: {err}"));
            }
            e.changed();
        });
    }

    fn webclips_step(&self, udid: &str, usb: bool, cfg: &Config, clips: &[webclips::WebClip], force: bool) -> Result<(), String> {
        if clips.is_empty() {
            // Every web app left off: take the profile (and its icons) away.
            webclips::remove(udid, usb)?;
            let mut i = self.inner.lock();
            if let Some(p) = i.saved.phones.get_mut(udid) {
                p.webclips_sent.clear();
                p.webclips_installed = false;
                p.webclips_gathered.clear();
            }
            i.saved.save();
            drop(i);
            self.log("Removed the web apps from the phone".into());
            return Ok(());
        }
        let folder = if cfg.webclip_folder.trim().is_empty() { "Web Apps".to_string() } else { cfg.webclip_folder.trim().to_string() };
        let profile = webclips::profile(&folder, clips)?;
        let key = {
            use std::hash::{Hash, Hasher};
            let mut h = std::collections::hash_map::DefaultHasher::new();
            profile.hash(&mut h);
            format!("{:016x}", h.finish())
        };
        let phone = self.inner.lock().saved.phones.get(udid).cloned().unwrap_or_default();
        let name = if phone.name.is_empty() { "iPhone".to_string() } else { phone.name.clone() };
        let save = |f: &dyn Fn(&mut Phone)| {
            let mut i = self.inner.lock();
            if let Some(p) = i.saved.phones.get_mut(udid) {
                f(p);
            }
            i.saved.save();
        };
        if force || phone.webclips_sent != key {
            webclips::send(udid, usb, profile)?;
            save(&|p| {
                p.webclips_sent = key.clone();
                p.webclips_installed = false;
            });
            self.log(format!("Sent the web apps ({}) to {name}; install them in Settings", clips.iter().map(|c| c.label.clone()).collect::<Vec<_>>().join(", ")));
            notify(
                &format!("Add the web apps to {name}"),
                "On the phone open Settings: tap \"Profile Downloaded\" near the top (or General › VPN & Device Management), then Install. graft then puts the icons in a folder.",
                false,
            );
            return Ok(());
        }
        if !phone.webclips_installed {
            if !webclips::is_installed(udid, usb)? {
                return Ok(());
            }
            save(&|p| p.webclips_installed = true);
            self.log(format!("The web apps are installed on {name}"));
        }
        if phone.webclips_gathered != key {
            match webclips::gather(udid, usb, &folder, clips)? {
                webclips::Gathered::Moved => {
                    save(&|p| p.webclips_gathered = key.clone());
                    self.log(format!("Put the web apps in the \"{folder}\" folder on {name}'s Home Screen"));
                }
                webclips::Gathered::AlreadyInFolder => save(&|p| p.webclips_gathered = key.clone()),
                webclips::Gathered::NotFound => {}
            }
        }
        Ok(())
    }

    /// Installs `project` on `udid` if it's due (or `force`d), on a worker
    /// thread; queued when another install is running.
    pub fn consider(&self, udid: &str, project: &Path, force: bool, quiet: bool) {
        let (cfg, phone) = {
            let i = self.inner.lock();
            (i.config.clone(), i.saved.phones.get(udid).cloned().unwrap_or_default())
        };
        let mut phone = phone;
        phone.udid = udid.to_string();
        let remove = !cfg.wanted(project, &phone);
        if remove {
            // Switched off: take it off the phone if graft put it there
            // (or always, when forced: the switch was just turned off).
            let a = phone.app(project);
            let failed_recently = a.last_error_kind == "remove" && now() - a.last_attempt < 3600;
            if !force && (a.installed_at == 0 || failed_recently) {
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
            // (Not when the phone was what failed: it's here again now.)
            let failed_recently = !a.last_error.is_empty() && a.last_error_kind != "device" && a.last_attempt_build == build && now() - a.last_attempt < 3600;
            if !(old || changed) || failed_recently {
                return;
            }
        }
        // Claim xtool under one lock: an automatic install and "Install
        // Now", or two projects, can all get here (one xtool at a time).
        {
            let mut i = self.inner.lock();
            if i.running.is_some() {
                // Runs once the current install ends (re-checked then
                // unless forced), even when it's this same one: new
                // changes during it get a look afterwards.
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
            return;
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
        let usb = self.connection(udid).unwrap_or(true);
        let result = match xtool::bundle_id(project) {
            Some(b) => xtool::uninstall(udid, &b, usb),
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

    /// Install now on the phones connected (`udid`, or every one when
    /// None): `project`, or every project when None. Only what each phone
    /// should have.
    pub fn install_now(&self, project: Option<&Path>) -> bool {
        self.install_now_on(None, project)
    }

    pub fn install_now_on(&self, udid: Option<&str>, project: Option<&Path>) -> bool {
        let cfg = self.config();
        let phones: Vec<String> = self.attached().into_iter().filter(|u| udid.is_none_or(|w| w == u)).collect();
        let mut any = false;
        for u in &phones {
            let mut phone = self.inner.lock().saved.phones.get(u).cloned().unwrap_or_default();
            phone.udid = u.clone();
            let projects: Vec<PathBuf> = match project {
                Some(p) => vec![p.to_path_buf()],
                None => cfg.projects.clone(),
            };
            for p in projects.iter().filter(|p| cfg.wanted(p, &phone)) {
                self.consider(u, p, true, false);
                any = true;
            }
        }
        any
    }

    /// Switches `project` on or off for one phone. On: installs it there now
    /// (if connected). Off: takes it off that phone (now, or when it's next
    /// connected). A project kept to other phones can't be switched on.
    pub fn set_phone_app(&self, udid: &str, project: &Path, on: bool) {
        let cfg = self.config();
        if on && !cfg.allowed_on(project, udid) {
            self.log(format!("{} is only for other phones", app_name(project)));
            return;
        }
        let name = {
            let mut i = self.inner.lock();
            let Some(p) = i.saved.phones.get_mut(udid) else { return };
            let key = project_key(project);
            p.off.retain(|k| *k != key);
            if !on {
                p.off.push(key);
            }
            let name = p.name.clone();
            i.saved.save();
            name
        };
        let app = app_name(project);
        self.log(if on { format!("{app} switched on for {name}") } else { format!("{app} switched off for {name}") });
        self.changed();
        if self.connection(udid).is_some() {
            self.consider(udid, project, true, false);
        }
    }

    /// Puts one web app on or leaves it off one phone (sends the phone a new
    /// profile when it's connected).
    pub fn set_phone_webclip(&self, udid: &str, label: &str, on: bool) {
        {
            let mut i = self.inner.lock();
            let Some(p) = i.saved.phones.get_mut(udid) else { return };
            p.webclips_off.retain(|l| l != label);
            if !on {
                p.webclips_off.push(label.to_string());
            }
            i.saved.save();
        }
        self.changed();
        self.sync_webclips(udid, false);
    }

    /// Whether an install is running or waiting.
    pub fn busy(&self) -> bool {
        let i = self.inner.lock();
        i.running.is_some() || !i.queue.is_empty()
    }

    fn install(&self, udid: &str, project: &Path, cfg: &Config, name: &str, quiet: bool) {
        let app = app_name(project);
        // The hard rule, once more right before xtool runs: a project kept to
        // certain phones never goes anywhere else.
        if !self.config().allowed_on(project, udid) || !cfg.allowed_on(project, udid) {
            self.log(format!("Not installing {app} on {name}: it's only for other phones"));
            {
                let mut i = self.inner.lock();
                i.running = None;
                i.stage.clear();
            }
            self.next_job(false);
            return;
        }
        let build = xtool::build_id(project).unwrap_or_default();
        {
            let mut i = self.inner.lock();
            i.stage = "Starting".into();
            i.percent = 0;
            i.project(project).build_id = build.clone();
        }
        self.changed();
        // Gone since the job was queued (a phone on Wi-Fi comes and goes):
        // xtool can't reach it either way, and told the wrong way it waits
        // forever. Its next appearance installs it.
        let Some(usb) = self.connection(udid) else {
            self.log(format!("{name} went away before {app} could install; it installs when the phone is back"));
            {
                let mut i = self.inner.lock();
                i.running = None;
                i.stage.clear();
                i.percent = 0;
            }
            self.next_job(false);
            return;
        };
        self.log(format!("Installing {app} ({build}) on {name}{}…", if usb { "" } else { " over Wi-Fi" }));
        let log_dir = state_dir().join("logs");
        let _ = std::fs::create_dir_all(&log_dir);
        let slug: String = app.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
        let log_path = log_dir.join(format!("{}-{slug}.log", now()));
        let mut file = std::fs::File::create(&log_path).ok();
        let e = self.clone();
        let result = xtool::install(project, &cfg.configuration, udid, usb, |line| match line {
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
                    a.installed_build = build.clone();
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
                    xtool::FailureKind::Device => (format!("Couldn't reach {name}"), format!("Unlock the phone and keep it plugged in (or on this Wi-Fi), then choose Install Now. ({})", f.message)),
                    xtool::FailureKind::Build => (format!("{app} didn't build"), format!("The project has a compile error; graft tries again when it changes. ({})", f.message)),
                    xtool::FailureKind::Other => (format!("Couldn't install {app}"), f.message.clone()),
                };
                // A half-finished edit that doesn't compile isn't news;
                // anything else (sign-in, a question) still is.
                // Nor is a phone on Wi-Fi that dropped out during a quiet
                // one: it installs when the phone is back.
                if !(quiet && matches!(f.kind, xtool::FailureKind::Build | xtool::FailureKind::Device)) {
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
        let via = |udid: &str| -> &str {
            let mut v = "";
            for (u, usb) in i.attached.values() {
                if u == udid {
                    if *usb {
                        return "usb";
                    } else if i.config.wifi {
                        v = "wifi";
                    }
                }
            }
            v
        };
        let t = now();
        let projects = &i.config.projects;
        let build_of = |p: &Path| i.projects.get(p).map(|s| s.build_id.clone()).unwrap_or_default();
        let apps: Vec<Value> = projects
            .iter()
            .map(|p| {
                json!({
                    "project": project_key(p),
                    "path": short_path(p),
                    "name": app_name(p),
                    "buildId": build_of(p),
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
                            "enabled": i.config.wanted(proj, ph),
                            "globallyEnabled": i.config.enabled(proj),
                            "allowed": i.config.allowed_on(proj, &ph.udid),
                            "phoneOn": !ph.off.iter().any(|k| *k == project_key(proj)),
                            "removing": i.removing && i.running.as_ref().is_some_and(|(ru, rp)| ru == &ph.udid && rp == proj),
                            "installing": !i.removing && i.running.as_ref().is_some_and(|(ru, rp)| ru == &ph.udid && rp == proj),
                            "queued": i.queue.iter().any(|j| j.udid == ph.udid && &j.project == proj),
                        })
                    })
                    .collect();
                json!({
                    "udid": ph.udid,
                    "name": if ph.name.is_empty() { "iPhone" } else { &ph.name },
                    "attached": !via(&ph.udid).is_empty(),
                    "via": via(&ph.udid),
                    "wifiEnabled": ph.wifi_enabled,
                    "webclips": i.config.projects.iter().filter(|p| i.config.allowed_on(p, &ph.udid)).flat_map(|p| webclips::listed(p)).map(|c| json!({
                        "label": c.label,
                        "on": !ph.webclips_off.contains(&c.label),
                    })).collect::<Vec<_>>(),
                    "webclipsInstalled": ph.webclips_installed,
                    "webclipsSent": !ph.webclips_sent.is_empty(),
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
            "netmuxd": usbmux::via_netmuxd(),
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
    #[test]
    fn project_file_blocks_other_phones_without_config() {
        let dir = std::env::temp_dir().join(format!("graft-only-on-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(".graft-only-on"), "# x\nBEN  # Ben\n").unwrap();
        let mut c = Config::default();
        c.projects = vec![dir.clone()];
        assert!(c.allowed_on(&dir, "BEN"));
        assert!(!c.allowed_on(&dir, "WIFE"));
        assert!(!c.wanted(&dir, &Phone { udid: "WIFE".into(), ..Default::default() }));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn only_on_is_a_hard_rule() {
        let mut c = Config::default();
        let avi = PathBuf::from("/home/x/src/avistream-ios");
        let acorn = PathBuf::from("/home/x/src/acorn");
        c.projects = vec![acorn.clone(), avi.clone()];
        c.only_on.insert(avi.clone(), vec!["BEN".into()]);
        let ben = Phone { udid: "BEN".into(), ..Default::default() };
        let wife = Phone { udid: "WIFE".into(), ..Default::default() };
        assert!(c.wanted(&avi, &ben));
        assert!(!c.wanted(&avi, &wife));
        assert!(c.wanted(&acorn, &wife));
        // Nothing on the phone itself can turn it on.
        let wife_on = Phone { udid: "WIFE".into(), off: vec![], ..Default::default() };
        assert!(!c.wanted(&avi, &wife_on));
        // Switched off for one phone only.
        let ben_off = Phone { udid: "BEN".into(), off: vec![project_key(&acorn)], ..Default::default() };
        assert!(!c.wanted(&acorn, &ben_off));
        assert!(c.wanted(&acorn, &wife));
        // Survives a save and load.
        let again = Config::parse(&serde_json::to_string(&c).unwrap());
        assert!(!again.wanted(&avi, &wife));
    }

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
