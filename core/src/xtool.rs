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

/// Builds the project and installs it on the phone `udid` over USB.
/// `on_line` sees every line as it comes. Blocks until xtool exits.
pub fn install(project: &Path, configuration: &str, udid: &str, mut on_line: impl FnMut(Line)) -> Result<Installed, Failure> {
    let inner = format!(
        "{} dev run --configuration {} --usb --udid {}",
        xtool_command(project),
        shell_quote(configuration),
        shell_quote(udid)
    );
    let mut child = Command::new("script")
        .args(["--quiet", "--return", "--flush", "--command", &inner, "/dev/null"])
        .current_dir(project)
        // Tools read $PWD as the working directory; it must be the project's.
        .env("PWD", project)
        .env("TERM", "dumb")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| Failure { kind: FailureKind::Other, message: format!("couldn't start xtool: {e}") })?;
    let mut stdin = child.stdin.take();
    let mut stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();
    // Not ours to show line by line (nix's "dirty tree" notes), but kept for errors.
    let err_thread = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::BufReader::new(stderr).read_to_string(&mut s);
        s
    });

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
    {
        let (last_output, finished, timed_out, install_pct) = (last_output.clone(), finished.clone(), timed_out.clone(), install_pct.clone());
        let pid = child.id();
        std::thread::spawn(move || {
            while !finished.load(Ordering::Relaxed) {
                std::thread::sleep(std::time::Duration::from_secs(5));
                let limit = if install_pct.load(Ordering::Relaxed) >= 90 { STAGED_SECS } else { STALL_SECS };
                if secs().saturating_sub(last_output.load(Ordering::Relaxed)) > limit {
                    timed_out.store(true, Ordering::Relaxed);
                    // script's pseudo-terminal closes and xtool gets SIGHUP.
                    let _ = Command::new("kill").arg(pid.to_string()).status();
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
            if let Some(l) = parse_line(&line) {
                if let Line::Text(t) = &l {
                    output.push(t.clone());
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
    let err = err_thread.join().unwrap_or_default();
    for l in err.lines().filter(|l| !l.contains("is dirty")) {
        if let Some(Line::Text(t)) = parse_line(l) {
            on_line(Line::Text(t.clone()));
            output.push(t);
        }
    }
    if timed_out.load(Ordering::Relaxed) && install_pct.load(Ordering::Relaxed) >= 90 {
        return Ok(Installed::WhenClosed);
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
pub fn installed_ids(udid: &str, bundle: &str) -> Option<Vec<String>> {
    let o = Command::new("timeout").args(["30", "ideviceinstaller", "-u", udid, "list", "--user"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    if !o.status.success() {
        return None;
    }
    Some(matching_ids(&String::from_utf8_lossy(&o.stdout), bundle))
}

/// From `ideviceinstaller list` lines ("ID, \"1.0\", \"Name\""): the IDs
/// that are `bundle` or end in ".`bundle`".
pub fn matching_ids(list: &str, bundle: &str) -> Vec<String> {
    let suffix = format!(".{bundle}");
    list.lines()
        .filter_map(|l| l.split(',').next().map(str::trim))
        .filter(|id| *id == bundle || id.ends_with(&suffix))
        .map(String::from)
        .collect()
}

/// Takes the app off the phone (with its data). Ok when it's gone, also
/// when it wasn't there.
pub fn uninstall(udid: &str, bundle: &str) -> Result<(), String> {
    let unreachable = |detail: &str| {
        if detail.is_empty() { "couldn't reach the phone; unlock it and keep it plugged in".to_string() } else { format!("couldn't reach the phone ({detail})") }
    };
    let ids = installed_ids(udid, bundle).ok_or_else(|| unreachable(""))?;
    let mut text = String::new();
    for id in &ids {
        let o = Command::new("timeout")
            .args(["120", "ideviceinstaller", "-u", udid, "uninstall", id])
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("can't run ideviceinstaller ({e})"))?;
        text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    }
    match installed_ids(udid, bundle) {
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

fn git_in(dir: &Path, args: &[&str], index: Option<&Path>) -> Option<String> {
    let mut c = Command::new("git");
    c.arg("-C").arg(dir).args(args).stderr(Stdio::null());
    if let Some(i) = index {
        c.env("GIT_INDEX_FILE", i);
    }
    c.output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim_end().to_string())
}

/// One folder's committed content (at HEAD) as a git tree id.
fn tree_id(dir: &Path) -> Option<String> {
    let prefix = git_in(dir, &["rev-parse", "--show-prefix"], None)?;
    let spec = if prefix.is_empty() { "HEAD^{tree}".to_string() } else { format!("HEAD:{}", prefix.trim_end_matches('/')) };
    git_in(dir, &["rev-parse", &spec], None)
}

/// A fingerprint of what graft installs: the committed content (HEAD) of
/// the project and of every folder it lists in `.graft-watch`, as git
/// trees. A commit that changes any of them changes it; saved edits don't,
/// and committing elsewhere in those repositories doesn't either.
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

/// The sources with edits not committed yet (changed, new or deleted files
/// git doesn't ignore): a build now would mix them in.
pub fn uncommitted(project: &Path) -> Vec<PathBuf> {
    sources(project)
        .into_iter()
        .filter(|d| git_in(d, &["status", "--porcelain", "--", "."], None).map_or(true, |s| !s.is_empty()))
        .collect()
}

/// Where a commit or checkout in `dir`'s repository shows up: its git
/// folder (HEAD, packed-refs) and the shared refs/heads (worktrees keep
/// those in the main repository's git folder).
pub fn ref_dirs(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for arg in ["--absolute-git-dir", "--git-common-dir"] {
        let Some(d) = git_in(dir, &["rev-parse", "--path-format=absolute", arg], None) else { continue };
        let d = PathBuf::from(d);
        for p in [d.clone(), d.join("refs/heads")] {
            if p.is_dir() && !out.contains(&p) {
                out.push(p);
            }
        }
    }
    out
}

/// Whether a changed path in a git folder is a commit or checkout: HEAD,
/// packed-refs or a branch (not git's .lock files on the way there).
pub fn is_ref_change(path: &Path) -> bool {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if name.ends_with(".lock") {
        return false;
    }
    name == "HEAD" || name == "packed-refs" || path.components().collect::<Vec<_>>().windows(2).any(|w| {
        w[0].as_os_str() == "refs" && w[1].as_os_str() == "heads"
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installed_ids_on_the_phone() {
        let list = "CFBundleIdentifier, CFBundleShortVersionString, CFBundleDisplayName\nXTL-7H5623WC2Z.com.benwbooth.acorn, \"1.0.0\", \"Acorn\"\nXTL-7H5623WC2Z.com.benwbooth.avistream, \"1.0.0\", \"avistream\"\ncom.benwbooth.avistreamer, \"1\", \"x\"\n";
        assert_eq!(matching_ids(list, "com.benwbooth.avistream"), vec!["XTL-7H5623WC2Z.com.benwbooth.avistream"]);
        assert_eq!(matching_ids(list, "com.benwbooth.nope"), Vec::<String>::new());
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
    fn ref_changes() {
        assert!(is_ref_change(Path::new("/r/.git/HEAD")));
        assert!(is_ref_change(Path::new("/r/.git/packed-refs")));
        assert!(is_ref_change(Path::new("/r/.git/refs/heads/main")));
        assert!(is_ref_change(Path::new("/r/.git/refs/heads/feature/x")));
        assert!(!is_ref_change(Path::new("/r/.git/refs/heads/main.lock")));
        assert!(!is_ref_change(Path::new("/r/.git/index")));
        assert!(!is_ref_change(Path::new("/r/.git/FETCH_HEAD")));
    }
}
