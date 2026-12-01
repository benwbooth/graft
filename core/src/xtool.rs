//! Building and installing the project with xtool.
//!
//! xtool reads stdin through an event loop that refuses anything but a
//! terminal, so it runs under `script` (a pseudo-terminal). Its output is
//! progress lines ("[Signing]  66%") plus text; a question it asks
//! ("Continue? (yes/no):") is answered "no" and reported, never guessed.

use std::io::{Read, Write};
use std::path::Path;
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

/// Builds the project and installs it on the phone `udid` over USB.
/// `on_line` sees every line as it comes. Blocks until xtool exits.
pub fn install(project: &Path, configuration: &str, udid: &str, mut on_line: impl FnMut(Line)) -> Result<(), Failure> {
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

    let mut output: Vec<String> = Vec::new();
    let mut asked: Option<String> = None;
    let mut pending = String::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = match stdout.read(&mut buf) {
            Ok(0) | Err(_) => break,
            Ok(n) => n,
        };
        pending.push_str(&String::from_utf8_lossy(&buf[..n]));
        // Lines end in \n, progress redraws end in \r.
        while let Some(pos) = pending.find(['\n', '\r']) {
            let line: String = pending.drain(..=pos).collect();
            if let Some(l) = parse_line(&line) {
                if let Line::Text(t) = &l {
                    output.push(t.clone());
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
    let status = child.wait().map_err(|e| Failure { kind: FailureKind::Other, message: e.to_string() })?;
    let err = err_thread.join().unwrap_or_default();
    for l in err.lines().filter(|l| !l.contains("is dirty")) {
        if let Some(Line::Text(t)) = parse_line(l) {
            on_line(Line::Text(t.clone()));
            output.push(t);
        }
    }
    if status.success() && asked.is_none() {
        Ok(())
    } else {
        Err(classify(&output, asked.as_deref()))
    }
}

/// A fingerprint of what would be built: the working tree's content as a
/// git tree (uncommitted edits and untracked files included, ignored files
/// not), so an unchanged checkout never reinstalls, any edit does, and
/// committing what's already installed doesn't.
pub fn build_id(project: &Path) -> Option<String> {
    let git = |args: &[&str], index: Option<&Path>| {
        let mut c = Command::new("git");
        c.arg("-C").arg(project).args(args).stderr(Stdio::null());
        if let Some(i) = index {
            c.env("GIT_INDEX_FILE", i);
        }
        c.output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let dirty = !git(&["status", "--porcelain"], None)?.is_empty();
    if !dirty {
        return git(&["rev-parse", "--short=12", "HEAD^{tree}"], None);
    }
    let index = std::env::temp_dir().join(format!("graft-index-{}", std::process::id()));
    let real = git(&["rev-parse", "--git-path", "index"], None)?;
    let real = if Path::new(&real).is_absolute() { real.into() } else { project.join(real) };
    let _ = std::fs::copy(&real, &index);
    let tree = git(&["add", "-A"], Some(&index)).and_then(|_| git(&["write-tree"], Some(&index)));
    let _ = std::fs::remove_file(&index);
    Some(tree?[..12].to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
