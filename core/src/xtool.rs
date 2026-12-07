//! Building and installing the project with xtool.
//!
//! xtool reads stdin through an event loop that refuses anything but a
//! terminal, so it runs under `script` (a pseudo-terminal). Its output is
//! progress lines ("[Signing]  66%") plus text; a question it asks
//! ("Continue? (yes/no):") is answered "no" and reported, never guessed.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, PartialEq)]
pub enum Line {
    /// A step and how far along it is: ("Installing", 40).
    Progress(String, u8),
    Text(String),
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum FailureKind {
    /// Apple wants the password (and 2FA code) again.
    SignIn,
    /// xtool asked a question (revoking certificates…); we answered no.
    Question,
    /// The phone went away or is locked.
    Device,
    /// The app didn't compile.
    Build,
    Other,
}

/// How an install ended well.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Installed {
    /// The new version is on the phone.
    Now,
    /// The app was open, so iOS staged the new version and applies it once
    /// the app is closed (iOS 27 "Stage (New Update)"; xtool waits on it
    /// forever, so graft stops waiting).
    WhenClosed,
}

#[derive(Debug, Clone)]
pub struct Failure {
    pub kind: FailureKind,
    pub message: String,
}

/// The project's xtool wrapper (acorn's `scripts/xtool`, which runs xtool
/// in the project's Swift environment), else `xtool` on PATH.
pub fn xtool_command(project: &Path) -> String {
    let wrapper = project.join("scripts/xtool");
    if wrapper.is_file() {
        shell_quote(&wrapper.to_string_lossy())
    } else {
        "xtool".into()
    }
}

pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

/// Strips terminal colour codes.
fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for c in chars.by_ref() {
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    out
}

pub fn parse_line(raw: &str) -> Option<Line> {
    let s = plain(raw);
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    if let (Some(rest), true) = (s.strip_prefix('['), s.ends_with('%')) {
        if let Some((stage, pct)) = rest.split_once(']') {
            if let Ok(p) = pct.trim().trim_end_matches('%').trim().parse::<u8>() {
                return Some(Line::Progress(stage.trim().to_string(), p.min(100)));
            }
        }
    }
    Some(Line::Text(s.to_string()))
}

/// What a failed run's output says went wrong.
pub fn classify(output: &[String], asked: Option<&str>) -> Failure {
    if let Some(q) = asked {
        return Failure { kind: FailureKind::Question, message: format!("xtool asked something graft won't answer for you: {q}") };
    }
    let all = output.join("\n");
    let lower = all.to_lowercase();
    let last_error = output
        .iter()
        .rev()
        .find(|l| l.contains("Error") || l.contains("error:"))
        .cloned()
        .unwrap_or_else(|| output.last().cloned().unwrap_or_default());
    let kind = if lower.contains("xtool auth") || lower.contains("not logged in") || lower.contains("log in again")
        || lower.contains("unauthorized") || lower.contains("401") || lower.contains("session has expired")
    {
        FailureKind::SignIn
    } else if lower.contains("error: build failed") || lower.contains("compiling") && lower.contains("error:") {
        FailureKind::Build
    } else if lower.contains("device is locked") || lower.contains("passcode") || lower.contains("no device")
        || lower.contains("device not found") || lower.contains("muxerror") || lower.contains("disconnected")
    {
        FailureKind::Device
    } else {
        FailureKind::Other
    };
    Failure { kind, message: last_error }
}

/// Seconds without any output before an install counts as stuck.
const STALL_SECS: u64 = 300;
/// Once the copy to the phone is past 90%: quiet this long means iOS staged
/// the update because the app is open.
const STAGED_SECS: u64 = 45;
/// How long xtool may sit at "Waiting for device to be connected": the
/// phone it was told to use (USB or Wi-Fi) isn't there, and xtool would
/// wait for it forever (2026-12-07: started over USB while the phone was
/// only on Wi-Fi). graft starts again once the phone shows up.
const DEVICE_WAIT_SECS: u64 = 30;

/// A pseudo-terminal: (master, slave).
fn open_pty() -> std::io::Result<(std::os::fd::OwnedFd, std::os::fd::OwnedFd)> {
    use std::os::fd::FromRawFd;
    let (mut m, mut s) = (0, 0);
    // A wide terminal, so progress lines aren't wrapped.
    let ws = libc::winsize { ws_row: 50, ws_col: 200, ws_xpixel: 0, ws_ypixel: 0 };
    if unsafe { libc::openpty(&mut m, &mut s, std::ptr::null_mut(), std::ptr::null(), &ws) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    unsafe {
        libc::fcntl(m, libc::F_SETFD, libc::FD_CLOEXEC);
        Ok((std::os::fd::OwnedFd::from_raw_fd(m), std::os::fd::OwnedFd::from_raw_fd(s)))
    }
}

/// Builds the project and installs it on the phone `udid` over USB, or
/// over Wi-Fi when `usb` is false. `on_line` sees every line as it comes.
/// Blocks until xtool exits.
pub fn install(project: &Path, configuration: &str, udid: &str, usb: bool, mut on_line: impl FnMut(Line)) -> Result<Installed, Failure> {
    let inner = format!(
        "{} dev run --configuration {} {} --udid {}",
        xtool_command(project),
        shell_quote(configuration),
        if usb { "--usb" } else { "--network" },
        shell_quote(udid)
    );
    // On a pseudo-terminal of its own (what `script` gave it): xtool only
    // prints progress and asks its questions on a terminal.
    let fail = |m: String| Failure { kind: FailureKind::Other, message: m };
    let (master, slave) = open_pty().map_err(|e| fail(format!("couldn't open a terminal for xtool: {e}")))?;
    let mut cmd = Command::new("/bin/sh");
    crate::usbmux::set_env(&mut cmd);
    {
        use std::os::unix::process::CommandExt;
        let s = |f: &std::os::fd::OwnedFd| f.try_clone().map(Stdio::from);
        let (i, o, e) = (s(&slave), s(&slave), s(&slave));
        let (Ok(i), Ok(o), Ok(e)) = (i, o, e) else { return Err(fail("couldn't open a terminal for xtool".into())) };
        cmd.args(["-c", &inner]).stdin(i).stdout(o).stderr(e);
        // Its own session with the terminal as the controlling one, so
        // stopping it reaches the whole group (sh, nix, xtool).
        unsafe { cmd.pre_exec(|| { libc::setsid(); libc::ioctl(0, libc::TIOCSCTTY, 0); Ok(()) }); }
    }
    let mut child = cmd
        .current_dir(project)
        // Tools read $PWD as the working directory; it must be the project's.
        .env("PWD", project)
        .env("TERM", "dumb")
        .spawn()
        .map_err(|e| fail(format!("couldn't start xtool: {e}")))?;
    // Only the child holds the terminal side now: reads end (EIO) once it's gone.
    drop(cmd);
    drop(slave);
    let mut stdout = std::fs::File::from(master);
    let mut stdin = stdout.try_clone().ok();

    // Watchdog: xtool can wait forever on a phone that stopped answering
    // (stuck at "Installing 91%", 2026-12-01). No output for STALL_SECS:
    // stop it and report it.
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use std::sync::Arc;
    let secs = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let last_output = Arc::new(AtomicU64::new(secs()));
    // How far the copy to the phone got: past ~90% and quiet means staged.
    let install_pct = Arc::new(AtomicU64::new(0));
    let finished = Arc::new(AtomicBool::new(false));
    let timed_out = Arc::new(AtomicBool::new(false));
    // Since when xtool has been waiting for the phone (0: it isn't).
    let waiting_since = Arc::new(AtomicU64::new(0));
    {
        let (last_output, finished, timed_out, install_pct, waiting_since) = (last_output.clone(), finished.clone(), timed_out.clone(), install_pct.clone(), waiting_since.clone());
        let pid = child.id();
        std::thread::spawn(move || {
            while !finished.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_secs(5));
                let limit = if install_pct.load(Ordering::Relaxed) >= 90 { STAGED_SECS } else { STALL_SECS };
                let waiting = waiting_since.load(Ordering::Relaxed);
                let no_phone = waiting != 0 && secs().saturating_sub(waiting) > DEVICE_WAIT_SECS;
                if no_phone || secs().saturating_sub(last_output.load(Ordering::Relaxed)) > limit {
                    timed_out.store(true, Ordering::Relaxed);
                    // The whole session: sh, nix and xtool.
                    unsafe { libc::kill(-(pid as i32), libc::SIGTERM) };
                    return;
                }
            }
        });
    }

    let mut output: Vec<String> = Vec::new();
    let mut asked: Option<String> = None;
    let mut pending = String::new();
    let mut buf = [0u8; 4096];
    // A real install ends with the phone confirming it.
    let mut installed = false;
    loop {
        let n = match stdout.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        last_output.store(secs(), Ordering::Relaxed);
        pending.push_str(&String::from_utf8_lossy(&buf[..n]));
        // Lines end in \n, progress redraws end in \r.
        while let Some(pos) = pending.find(['\n', '\r']) {
            let line: String = pending.drain(..=pos).collect();
            // nix's "tree is dirty" notes: not ours to show.
            if line.contains("is dirty") { continue; }
            if let Some(l) = parse_line(&line) {
                if let Line::Text(t) = &l {
                    output.push(t.clone());
                    if t.contains("Waiting for device") {
                        waiting_since.store(secs(), Ordering::Relaxed);
                    } else {
                        waiting_since.store(0, Ordering::Relaxed);
                    }
                } else {
                    waiting_since.store(0, Ordering::Relaxed);
                }
                if let Line::Progress(stage, pct) = &l {
                    if stage == "Installing" {
                        install_pct.fetch_max(*pct as u64, Ordering::Relaxed);
                    }
                    if *pct == 100 && (stage == "Installing" || stage == "Verifying") {
                        installed = true;
                    }
                }
                on_line(l);
            }
        }
        // A question waits without a newline.
        let tail = plain(&pending);
        if asked.is_none() && (tail.contains("(yes/no)") || tail.trim_end().ends_with('?')) {
            let q = tail.trim().to_string();
            on_line(Line::Text(format!("{q} → answered no")));
            output.push(q.clone());
            asked = Some(q);
            pending.clear();
            if let Some(w) = stdin.as_mut() {
                let _ = w.write_all(b"no\n");
                let _ = w.flush();
            }
        }
    }
    drop(stdin);
    finished.store(true, Ordering::Relaxed);
    let status = child.wait().map_err(|e| Failure { kind: FailureKind::Other, message: e.to_string() })?;
    if timed_out.load(Ordering::Relaxed) && install_pct.load(Ordering::Relaxed) >= 90 {
        return Ok(Installed::WhenClosed);
    }
    if timed_out.load(Ordering::Relaxed) && waiting_since.load(Ordering::Relaxed) != 0 {
        return Err(Failure {
            kind: FailureKind::Device,
            message: format!("the phone wasn't reachable {} for {DEVICE_WAIT_SECS} s, so graft stopped xtool; it tries again when the phone shows up", if usb { "over USB" } else { "over Wi-Fi" }),
        });
    }
    if timed_out.load(Ordering::Relaxed) {
        return Err(Failure {
            kind: FailureKind::Device,
            message: format!("xtool stopped responding for {} minutes (last: {}), so graft stopped it", STALL_SECS / 60, output.last().cloned().unwrap_or_default()),
        });
    }
    if status.success() && asked.is_none() && installed {
        Ok(Installed::Now)
    } else if status.success() && asked.is_none() {
        Err(Failure { kind: FailureKind::Other, message: "xtool finished without the phone confirming the install".into() })
    } else {
        Err(classify(&output, asked.as_deref()))
    }
}

/// The app's bundle ID (xtool.yml's `bundleID`).
pub fn bundle_id(project: &Path) -> Option<String> {
    let t = std::fs::read_to_string(project.join("xtool.yml")).ok()?;
    t.lines().find_map(|l| {
        let v = l.trim().strip_prefix("bundleID:")?.trim().trim_matches(|c| c == '"' || c == '\'');
        (!v.is_empty()).then(|| v.to_string())
    })
}

/// The IDs the app is installed under on the phone (None when the phone
/// can't be asked). A free account's xtool install prefixes xtool.yml's ID
/// with its team ("XTL-7H5623WC2Z.com.benwbooth.acorn").
pub fn installed_ids(udid: &str, bundle: &str, usb: bool) -> Option<Vec<String>> {
    crate::phone::user_apps(udid, usb).ok().map(|ids| matching(ids, bundle))
}

/// The IDs that are `bundle` or end in ".`bundle`", sorted.
pub fn matching(ids: impl IntoIterator<Item = String>, bundle: &str) -> Vec<String> {
    let suffix = format!(".{bundle}");
    let mut m: Vec<String> = ids.into_iter().filter(|id| id == bundle || id.ends_with(&suffix)).collect();
    m.sort();
    m
}


/// Takes the app off the phone (with its data). Ok when it's gone, also
/// when it wasn't there.
pub fn uninstall(udid: &str, bundle: &str, usb: bool) -> Result<(), String> {
    let unreachable = |detail: &str| {
        if detail.is_empty() { "couldn't reach the phone; unlock it and keep it plugged in".to_string() } else { format!("couldn't reach the phone ({detail})") }
    };
    let ids = installed_ids(udid, bundle, usb).ok_or_else(|| unreachable(""))?;
    let mut text = String::new();
    for id in &ids {
        if let Err(e) = crate::phone::uninstall(udid, usb, id) { text = e; }
    }
    match installed_ids(udid, bundle, usb) {
        Some(left) if left.is_empty() => Ok(()),
        Some(_) => Err(last_line(&text).unwrap_or_else(|| "the phone kept it".into())),
        None => Err(unreachable(&last_line(&text).unwrap_or_default())),
    }
}

fn last_line(t: &str) -> Option<String> {
    t.lines().map(str::trim).filter(|l| !l.is_empty()).last().map(String::from)
}

/// The folders a build reads: the project, plus each folder listed in its
/// `.graft-watch` (one per line, relative to the project; `#` comments), such
/// as a Rust backend in a sibling checkout.
pub fn sources(project: &Path) -> Vec<PathBuf> {
    let mut out = vec![project.to_path_buf()];
    if let Ok(t) = std::fs::read_to_string(project.join(".graft-watch")) {
        for line in t.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            if let Ok(p) = project.join(line).canonicalize() {
                if p.is_dir() && !out.contains(&p) {
                    out.push(p);
                }
            }
        }
    }
    out
}

/// The repository `dir` is in, its work tree and `dir` relative to it.
fn repo_of(dir: &Path) -> Option<(git2::Repository, PathBuf, PathBuf)> {
    let repo = git2::Repository::discover(dir).ok()?;
    let work = repo.workdir()?.canonicalize().ok()?;
    let rel = dir.canonicalize().ok()?.strip_prefix(&work).ok()?.to_path_buf();
    Some((repo, work, rel))
}

/// One folder's content as a git tree id (uncommitted edits and untracked
/// files included, ignored files not): `git add -A` into a copy of the
/// index (in memory, never saved), then that folder's tree.
fn tree_id(dir: &Path) -> Option<String> {
    let (repo, _, rel) = repo_of(dir)?;
    let mut index = repo.index().ok()?;
    let spec = if rel.as_os_str().is_empty() { ".".to_string() } else { rel.to_string_lossy().into_owned() };
    index.add_all([&spec], git2::IndexAddOption::DEFAULT, None).ok()?;
    index.update_all([&spec], None).ok()?;
    let tree = index.write_tree().ok()?;
    if rel.as_os_str().is_empty() {
        return Some(tree.to_string());
    }
    let id = repo.find_tree(tree).ok()?.get_path(&rel).ok()?.id().to_string();
    Some(id)
}

/// A fingerprint of what would be built: the content of the project and of
/// every folder it lists in `.graft-watch`, as git trees, so an unchanged
/// checkout never reinstalls, any saved edit does, and committing what's
/// already installed doesn't.
pub fn build_id(project: &Path) -> Option<String> {
    let ids: Vec<String> = sources(project).iter().map(|d| tree_id(d)).collect::<Option<_>>()?;
    if ids.len() == 1 {
        return Some(ids[0][..12].to_string());
    }
    // FNV-1a over all of them, shown like a tree id.
    let mut h: u64 = 0xcbf29ce484222325;
    for b in ids.join("+").bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    Some(format!("{h:016x}")[..12].to_string())
}

/// Which of `paths` (all inside `dir`'s repository) git doesn't ignore.
pub fn not_ignored(dir: &Path, paths: &[PathBuf]) -> Vec<PathBuf> {
    let Some((repo, work, _)) = repo_of(dir) else { return paths.to_vec() };
    paths.iter().filter(|p| {
        let rel = p.strip_prefix(&work).or_else(|_| p.strip_prefix(repo.workdir().unwrap_or(&work))).unwrap_or(p);
        !repo.is_path_ignored(rel).unwrap_or(false)
    }).cloned().collect()
}

/// For a path inside a `.git` folder: Some(true) when it's HEAD or a ref (a
/// commit or checkout), Some(false) for the rest of git's own files; None
/// for any other path.
pub fn git_internal(path: &Path) -> Option<bool> {
    let comps: Vec<String> = path.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect();
    let i = comps.iter().position(|c| c == ".git")?;
    Some(matches!(comps.get(i + 1).map(String::as_str), Some("HEAD" | "refs" | "packed-refs")) && !comps.last().is_some_and(|l| l.ends_with(".lock")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_ids_on_the_phone() {
        let list = || ["XTL-7H5623WC2Z.com.benwbooth.acorn", "XTL-7H5623WC2Z.com.benwbooth.avistream", "com.benwbooth.avistreamer"].map(String::from);
        assert_eq!(matching(list(), "com.benwbooth.avistream"), vec!["XTL-7H5623WC2Z.com.benwbooth.avistream"]);
        assert_eq!(matching(list(), "com.benwbooth.nope"), Vec::<String>::new());
    }

    #[test]
    fn progress_and_text() {
        assert_eq!(parse_line("[Installing]  40%\r"), Some(Line::Progress("Installing".into(), 40)));
        assert_eq!(parse_line("\u{1b}[0;36m[Signing] 100%"), Some(Line::Progress("Signing".into(), 100)));
        assert_eq!(parse_line("Build complete! (2.01 secs)\n"), Some(Line::Text("Build complete! (2.01 secs)".into())));
        assert_eq!(parse_line("[1 / 2] Acorn-App-product"), Some(Line::Text("[1 / 2] Acorn-App-product".into())));
        assert_eq!(parse_line("  \r"), None);
    }

    #[test]
    fn failures() {
        let out = vec!["Building…".to_string(), "Error: Unexpected response, expected status code: created, response: unauthorized".to_string()];
        assert_eq!(classify(&out, None).kind, FailureKind::SignIn);
        assert_eq!(classify(&[], Some("Continue? (yes/no):")).kind, FailureKind::Question);
        let out = vec!["/x/ContentView.swift:6:17: error: 'buildBlock' is only available".to_string(), "error: Build failed".to_string()];
        assert_eq!(classify(&out, None).kind, FailureKind::Build);
    }

    #[test]
    fn git_internal_paths() {
        assert_eq!(git_internal(Path::new("/r/.git/HEAD")), Some(true));
        assert_eq!(git_internal(Path::new("/r/.git/refs/heads/feature/x")), Some(true));
        assert_eq!(git_internal(Path::new("/r/.git/refs/heads/main.lock")), Some(false));
        assert_eq!(git_internal(Path::new("/r/.git/index")), Some(false));
        assert_eq!(git_internal(Path::new("/r/src/main.swift")), None);
    }

    #[test]
    fn many_ignored_paths_dont_hang() {
        let dir = std::env::temp_dir().join(format!("graft-ignore-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("build")).unwrap();
        git2::Repository::init(&dir).unwrap();
        std::fs::write(dir.join(".gitignore"), "build/\n").unwrap();
        let mut paths: Vec<PathBuf> = (0..20000).map(|i| dir.join(format!("build/some/long/intermediate/path/object-{i:05}.o"))).collect();
        paths.push(dir.join("src.swift"));
        let kept = not_ignored(&dir, &paths);
        assert_eq!(kept, vec![dir.join("src.swift")]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod git_parity {
    /// GRAFT_TREE_DIR=<folder in a repo> GRAFT_TREE_EXPECT=<git's tree id>
    #[test]
    #[ignore]
    fn tree_id_matches_git() {
        let d = std::env::var("GRAFT_TREE_DIR").unwrap();
        assert_eq!(super::tree_id(std::path::Path::new(&d)).unwrap(), std::env::var("GRAFT_TREE_EXPECT").unwrap());
    }
}
