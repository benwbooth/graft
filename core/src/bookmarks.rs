//! A folder of Safari bookmarks to each project's web version, kept on the
//! iPhone through iCloud: iOS has no way in for bookmarks from outside, so
//! graft edits Safari's Bookmarks.plist on a Mac signed in to the same
//! iCloud account (over SSH) and Safari syncs the folder to the phone.
//!
//! Each project lists its web apps in `.graft-bookmarks`, one per line:
//! `Name  https://url` (the URL is the last word; `#` starts a comment).
//! The folder sits in Favorites and holds exactly those bookmarks: graft
//! adds the missing ones, renames, reorders and drops ones no longer
//! listed. Bookmarks it keeps are left as they are (their iCloud records
//! with them), so an unchanged list never touches the file.

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use plist::{Dictionary, Value};

const PLIST: &str = "~/Library/Safari/Bookmarks.plist";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Bookmark {
    pub title: String,
    pub url: String,
}

/// The bookmarks a project lists in its `.graft-bookmarks`.
pub fn listed(project: &Path) -> Vec<Bookmark> {
    let Ok(text) = std::fs::read_to_string(project.join(".graft-bookmarks")) else { return Vec::new() };
    parse(&text)
}

pub fn parse(text: &str) -> Vec<Bookmark> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let (title, url) = l.rsplit_once(char::is_whitespace)?;
            let title = title.trim();
            (url.starts_with("http") && !title.is_empty()).then(|| Bookmark { title: title.to_string(), url: url.to_string() })
        })
        .collect()
}

fn ssh(host: &str, secs: &str) -> Command {
    let mut c = Command::new("timeout");
    c.args([secs, "ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", host]);
    c
}

/// Makes the Favorites folder `folder` on `host`'s Safari hold exactly
/// `items`. Ok(true) when it changed the file.
pub fn sync(host: &str, folder: &str, items: &[Bookmark]) -> Result<bool, String> {
    // The file and its modification time, read together.
    // Safari open keeps its own copy and writes it back over ours.
    let out = ssh(host, "60")
        .arg(format!("pgrep -qx Safari && {{ echo safari-open >&2; exit 4; }}; f={PLIST}; stat -f %m \"$f\" && cat \"$f\""))
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("can't run ssh ({e})"))?;
    if out.status.code() == Some(4) {
        return Err(format!("Safari is open on {host}, so it would overwrite the change"));
    }
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().lines().last().unwrap_or("").to_string();
        return Err(if err.is_empty() { format!("couldn't reach {host}") } else { format!("couldn't read Safari's bookmarks on {host}: {err}") });
    }
    let nl = out.stdout.iter().position(|b| *b == b'\n').ok_or("odd answer from the Mac")?;
    let mtime = String::from_utf8_lossy(&out.stdout[..nl]).trim().to_string();
    let mut root: Value = plist::from_bytes(&out.stdout[nl + 1..]).map_err(|e| format!("couldn't read Bookmarks.plist: {e}"))?;
    if !update(&mut root, folder, items)? {
        return Ok(false);
    }
    let mut bytes = Vec::new();
    plist::to_writer_binary(&mut bytes, &root).map_err(|e| e.to_string())?;
    // Only if Safari hasn't written it since (else the next round does
    // it again on the newer file); a backup of the old one stays next to
    // it. Then Safari runs hidden for a bit: it uploads the change to
    // iCloud (each bookmark gets its server record) and quits again.
    let script = format!(
        "f={PLIST}; t=\"$f.graft-new\"; cat > \"$t\" || exit 1; \
         pgrep -qx Safari && {{ rm -f \"$t\"; echo Safari opened meanwhile >&2; exit 3; }}; \
         [ \"$(stat -f %m \"$f\")\" = {mtime} ] || {{ rm -f \"$t\"; echo changed meanwhile >&2; exit 3; }}; \
         cp -p \"$f\" \"$f.graft-backup\" && mv \"$t\" \"$f\" || exit 1; \
         open -g -j -a Safari && sleep 45 && osascript -e 'tell application \"Safari\" to quit' >/dev/null"
    );
    let mut child = ssh(host, "150").arg(script).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("can't run ssh ({e})"))?;
    child.stdin.take().unwrap().write_all(&bytes).map_err(|e| format!("couldn't send the bookmarks: {e}"))?;
    let o = child.wait_with_output().map_err(|e| e.to_string())?;
    if !o.status.success() {
        return Err(format!("couldn't write Safari's bookmarks: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    Ok(true)
}

fn children(d: &mut Dictionary) -> &mut Vec<Value> {
    if !matches!(d.get("Children"), Some(Value::Array(_))) {
        d.insert("Children".into(), Value::Array(Vec::new()));
    }
    match d.get_mut("Children") {
        Some(Value::Array(a)) => a,
        _ => unreachable!(),
    }
}

fn s<'a>(d: &'a Dictionary, k: &str) -> &'a str {
    d.get(k).and_then(|v| v.as_string()).unwrap_or("")
}

fn uuid() -> String {
    let mut b = [0u8; 16];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        let _ = f.read_exact(&mut b);
    }
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    let h: String = b.iter().map(|x| format!("{x:02X}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

fn leaf(b: &Bookmark) -> Value {
    let mut uri = Dictionary::new();
    uri.insert("title".into(), b.title.clone().into());
    let mut d = Dictionary::new();
    d.insert("URIDictionary".into(), Value::Dictionary(uri));
    d.insert("URLString".into(), b.url.clone().into());
    d.insert("WebBookmarkType".into(), "WebBookmarkTypeLeaf".into());
    d.insert("WebBookmarkUUID".into(), uuid().into());
    Value::Dictionary(d)
}

/// Edits the parsed plist; false when it already matched.
pub fn update(root: &mut Value, folder: &str, items: &[Bookmark]) -> Result<bool, String> {
    let root = root.as_dictionary_mut().ok_or("Bookmarks.plist isn't a dictionary")?;
    let bar = children(root)
        .iter_mut()
        .filter_map(|v| v.as_dictionary_mut())
        .find(|d| s(d, "Title") == "BookmarksBar")
        .ok_or("no Favorites in Safari's bookmarks")?;
    let favs = children(bar);
    let pos = favs.iter().position(|v| v.as_dictionary().is_some_and(|d| s(d, "WebBookmarkType") == "WebBookmarkTypeList" && s(d, "Title") == folder));
    let pos = match pos {
        Some(p) => p,
        None => {
            if items.is_empty() {
                return Ok(false);
            }
            let mut d = Dictionary::new();
            d.insert("Children".into(), Value::Array(Vec::new()));
            d.insert("Title".into(), folder.into());
            d.insert("WebBookmarkType".into(), "WebBookmarkTypeList".into());
            d.insert("WebBookmarkUUID".into(), uuid().into());
            favs.push(Value::Dictionary(d));
            favs.len() - 1
        }
    };
    let dir = favs[pos].as_dictionary_mut().unwrap();
    let old: Vec<Value> = std::mem::take(children(dir));
    let mut pool: Vec<Option<Value>> = old.iter().cloned().map(Some).collect();
    let mut new = Vec::new();
    for b in items {
        // Keep the bookmark already there for this URL (and its iCloud
        // record); fix its title if that changed.
        let found = pool.iter_mut().find(|v| v.as_ref().and_then(|v| v.as_dictionary()).is_some_and(|d| s(d, "URLString") == b.url)).and_then(|v| v.take());
        new.push(match found {
            Some(mut v) => {
                let d = v.as_dictionary_mut().unwrap();
                let title = d.get("URIDictionary").and_then(|u| u.as_dictionary()).map(|u| s(u, "title").to_string()).unwrap_or_default();
                if title != b.title {
                    let mut uri = d.get("URIDictionary").and_then(|u| u.as_dictionary()).cloned().unwrap_or_default();
                    uri.insert("title".into(), b.title.clone().into());
                    d.insert("URIDictionary".into(), Value::Dictionary(uri));
                }
                v
            }
            None => leaf(b),
        });
    }
    let changed = new != old;
    *children(dir) = new;
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar() -> Value {
        let mut bar = Dictionary::new();
        bar.insert("Title".into(), "BookmarksBar".into());
        bar.insert("WebBookmarkType".into(), "WebBookmarkTypeList".into());
        bar.insert("Children".into(), Value::Array(vec![]));
        let mut root = Dictionary::new();
        root.insert("Children".into(), Value::Array(vec![Value::Dictionary(bar)]));
        Value::Dictionary(root)
    }

    #[test]
    fn parses_lines() {
        let b = parse("# web apps\nScreen Time  https://st.example/  \nbad line\nKog https://kog.example # music\n");
        assert_eq!(b, vec![Bookmark { title: "Screen Time".into(), url: "https://st.example/".into() }, Bookmark { title: "Kog".into(), url: "https://kog.example".into() }]);
    }

    #[test]
    fn adds_then_leaves_alone_then_prunes() {
        let mut root = bar();
        let items = parse("A https://a\nB https://b");
        assert!(update(&mut root, "Apps", &items).unwrap());
        assert!(!update(&mut root, "Apps", &items).unwrap());
        let uuid_b = |r: &Value| {
            let bar = &r.as_dictionary().unwrap()["Children"].as_array().unwrap()[0];
            let dir = &bar.as_dictionary().unwrap()["Children"].as_array().unwrap()[0];
            dir.as_dictionary().unwrap()["Children"].as_array().unwrap().iter().map(|v| s(v.as_dictionary().unwrap(), "WebBookmarkUUID").to_string()).collect::<Vec<_>>()
        };
        let before = uuid_b(&root);
        assert!(update(&mut root, "Apps", &parse("B2 https://b")).unwrap());
        let after = uuid_b(&root);
        assert_eq!(after, vec![before[1].clone()]);
    }
}
