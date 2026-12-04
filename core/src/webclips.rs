//! Home Screen web apps: "Add to Home Screen" icons for each project's web
//! version, in one folder.
//!
//! Each project lists its web apps in `.graft-webclips`, one per line:
//! `Name  https://url  [icon.png]` (the URL is the first word starting with
//! http; an icon path after it is relative to the project; `#` starts a
//! comment). graft turns them into a configuration profile of Web Clips
//! (com.apple.webClip.managed, opening full screen like an installed web
//! app) and sends it to the phone through the MCInstall service, as Apple
//! Configurator does. On a phone that isn't supervised iOS asks first: the
//! profile waits in Settings ("Profile Downloaded") for a tap on Install.
//! Once it's installed graft gathers the icons into a Home Screen folder
//! (SpringBoard's setIconState), and leaves the folder alone afterwards,
//! wherever it's moved.
//!
//! The profile and every clip have fixed identifiers, so sending a changed
//! list replaces the old one instead of adding a second set of icons.

use std::path::{Path, PathBuf};
use std::time::Duration;

use idevice::springboardservices::SpringBoardServicesClient;
use idevice::usbmuxd::{Connection, UsbmuxdAddr};
use idevice::{Idevice, IdeviceError, IdeviceService};
use plist::{Dictionary, Value};

pub const PROFILE_ID: &str = "io.github.benwbooth.graft.webapps";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WebClip {
    pub label: String,
    pub url: String,
    pub icon: Option<PathBuf>,
}

/// The web apps a project lists in its `.graft-webclips`.
pub fn listed(project: &Path) -> Vec<WebClip> {
    let Ok(text) = std::fs::read_to_string(project.join(".graft-webclips")) else { return Vec::new() };
    parse(&text, project)
}

pub fn parse(text: &str, project: &Path) -> Vec<WebClip> {
    text.lines()
        .map(|l| l.split('#').next().unwrap_or("").trim())
        .filter(|l| !l.is_empty())
        .filter_map(|l| {
            let words: Vec<&str> = l.split_whitespace().collect();
            let at = words.iter().position(|w| w.starts_with("http://") || w.starts_with("https://"))?;
            let label = words[..at].join(" ");
            if label.is_empty() {
                return None;
            }
            let icon = (words.len() > at + 1).then(|| project.join(words[at + 1..].join(" ")));
            Some(WebClip { label, url: words[at].to_string(), icon })
        })
        .collect()
}

/// A fixed UUID for `name` (so the same profile and clips keep their
/// identity from one send to the next).
fn stable_uuid(name: &str) -> String {
    // FNV-1a, twice with different seeds: 128 bits, no extra dependency.
    let mut out = [0u8; 16];
    for (half, seed) in [(0usize, 0xcbf29ce484222325u64), (8, 0x84222325cbf29ce4)] {
        let mut h = seed;
        for b in name.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        out[half..half + 8].copy_from_slice(&h.to_be_bytes());
    }
    out[6] = (out[6] & 0x0f) | 0x50;
    out[8] = (out[8] & 0x3f) | 0x80;
    let h: String = out.iter().map(|x| format!("{x:02X}")).collect();
    format!("{}-{}-{}-{}-{}", &h[0..8], &h[8..12], &h[12..16], &h[16..20], &h[20..32])
}

fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect()
}

/// The configuration profile (XML) for `clips`, named `name`.
pub fn profile(name: &str, clips: &[WebClip]) -> Result<Vec<u8>, String> {
    let mut content = Vec::new();
    for c in clips {
        let id = format!("{PROFILE_ID}.{}", slug(&c.label));
        let mut d = Dictionary::new();
        d.insert("PayloadType".into(), "com.apple.webClip.managed".into());
        d.insert("PayloadVersion".into(), 1.into());
        d.insert("PayloadIdentifier".into(), id.clone().into());
        d.insert("PayloadUUID".into(), stable_uuid(&id).into());
        d.insert("PayloadDisplayName".into(), c.label.clone().into());
        d.insert("Label".into(), c.label.clone().into());
        d.insert("URL".into(), c.url.clone().into());
        d.insert("FullScreen".into(), true.into());
        d.insert("IsRemovable".into(), true.into());
        d.insert("Precomposed".into(), true.into());
        if let Some(icon) = &c.icon {
            let png = std::fs::read(icon).map_err(|e| format!("icon {}: {e}", icon.display()))?;
            d.insert("Icon".into(), Value::Data(png));
        }
        content.push(Value::Dictionary(d));
    }
    let mut p = Dictionary::new();
    p.insert("PayloadType".into(), "Configuration".into());
    p.insert("PayloadVersion".into(), 1.into());
    p.insert("PayloadIdentifier".into(), PROFILE_ID.into());
    p.insert("PayloadUUID".into(), stable_uuid(PROFILE_ID).into());
    p.insert("PayloadDisplayName".into(), name.into());
    p.insert("PayloadDescription".into(), "Home Screen icons for the web versions of your apps, kept up to date by graft.".into());
    p.insert("PayloadOrganization".into(), "graft".into());
    p.insert("PayloadRemovalDisallowed".into(), false.into());
    p.insert("PayloadContent".into(), Value::Array(content));
    let mut out = Vec::new();
    Value::Dictionary(p).to_writer_xml(&mut out).map_err(|e| e.to_string())?;
    Ok(out)
}

/// The phone's profile service (com.apple.mobile.MCInstall).
struct McInstall {
    idevice: Idevice,
}

impl IdeviceService for McInstall {
    fn service_name() -> std::borrow::Cow<'static, str> {
        "com.apple.mobile.MCInstall".into()
    }
    async fn from_stream(idevice: Idevice) -> Result<Self, IdeviceError> {
        Ok(McInstall { idevice })
    }
}

impl McInstall {
    /// One request, one answer (each a 4-byte big-endian length and a plist).
    async fn call(&mut self, req: Dictionary) -> Result<Dictionary, String> {
        let mut body = Vec::new();
        Value::Dictionary(req).to_writer_xml(&mut body).map_err(|e| e.to_string())?;
        let mut msg = (body.len() as u32).to_be_bytes().to_vec();
        msg.extend_from_slice(&body);
        self.idevice.send_raw(&msg).await.map_err(|e| e.to_string())?;
        let len = self.idevice.read_raw(4).await.map_err(|e| e.to_string())?;
        let len = u32::from_be_bytes(len[..4].try_into().unwrap()) as usize;
        if len > 64 << 20 {
            return Err(format!("odd answer ({len} bytes)"));
        }
        let body = self.idevice.read_raw(len).await.map_err(|e| e.to_string())?;
        let d: Dictionary = plist::from_bytes(&body).map_err(|e| e.to_string())?;
        if d.get("Status").and_then(|v| v.as_string()) == Some("Error") {
            let why = d
                .get("ErrorChain")
                .and_then(|c| c.as_array())
                .and_then(|a| a.first())
                .and_then(|e| e.as_dictionary())
                .and_then(|e| e.get("LocalizedDescription").or_else(|| e.get("USEnglishDescription")))
                .and_then(|v| v.as_string())
                .unwrap_or("the phone refused");
            return Err(why.to_string());
        }
        Ok(d)
    }

    async fn request(&mut self, kind: &str) -> Result<Dictionary, String> {
        let mut d = Dictionary::new();
        d.insert("RequestType".into(), kind.into());
        self.call(d).await
    }

    /// Whether our profile is installed (not just waiting in Settings).
    async fn installed(&mut self) -> Result<bool, String> {
        let list = self.request("GetProfileList").await?;
        let ids = list.get("OrderedIdentifiers").and_then(|v| v.as_array()).cloned().unwrap_or_default();
        Ok(ids.iter().any(|v| v.as_string() == Some(PROFILE_ID)))
    }

    async fn install(&mut self, profile: Vec<u8>) -> Result<(), String> {
        let mut d = Dictionary::new();
        d.insert("RequestType".into(), "InstallProfile".into());
        d.insert("Payload".into(), Value::Data(profile));
        self.call(d).await.map(|_| ())
    }
}

/// The phone, as usbmuxd (graft's netmuxd or the system one) knows it.
async fn provider(udid: &str, usb: bool) -> Result<idevice::provider::UsbmuxdProvider, String> {
    let addr = UsbmuxdAddr::UnixSocket(crate::usbmux::socket_path());
    let mut mux = addr.connect(0).await.map_err(|e| format!("usbmuxd: {e}"))?;
    let dev = mux
        .get_devices()
        .await
        .map_err(|e| format!("usbmuxd: {e}"))?
        .into_iter()
        .filter(|d| d.udid == udid)
        .find(|d| matches!(d.connection_type, Connection::Usb) == usb)
        .ok_or_else(|| "the phone isn't connected".to_string())?;
    Ok(dev.to_provider(addr, "graft"))
}

fn block_on<T>(f: impl std::future::Future<Output = Result<T, String>>) -> Result<T, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async { tokio::time::timeout(Duration::from_secs(60), f).await.unwrap_or_else(|_| Err("the phone didn't answer".into())) })
}

/// Whether the web apps profile is installed on the phone.
pub fn is_installed(udid: &str, usb: bool) -> Result<bool, String> {
    block_on(async {
        let p = provider(udid, usb).await?;
        let mut mc = McInstall::connect(&p).await.map_err(|e| format!("profile service: {e}"))?;
        mc.installed().await
    })
}

/// Takes the web apps profile (and its icons) off the phone.
pub fn remove(udid: &str, usb: bool) -> Result<(), String> {
    let mut id = Dictionary::new();
    id.insert("PayloadType".into(), "Configuration".into());
    id.insert("PayloadIdentifier".into(), PROFILE_ID.into());
    id.insert("PayloadUUID".into(), stable_uuid(PROFILE_ID).into());
    id.insert("PayloadVersion".into(), 1.into());
    let mut bytes = Vec::new();
    Value::Dictionary(id).to_writer_xml(&mut bytes).map_err(|e| e.to_string())?;
    block_on(async {
        let p = provider(udid, usb).await?;
        let mut mc = McInstall::connect(&p).await.map_err(|e| format!("profile service: {e}"))?;
        if !mc.installed().await? {
            return Ok(());
        }
        let mut d = Dictionary::new();
        d.insert("RequestType".into(), "RemoveProfile".into());
        d.insert("ProfileIdentifier".into(), Value::Data(bytes));
        mc.call(d).await.map(|_| ())
    })
}

/// Sends the profile; on a phone that isn't supervised it then waits in
/// Settings for the person to install it.
pub fn send(udid: &str, usb: bool, profile: Vec<u8>) -> Result<(), String> {
    block_on(async {
        let p = provider(udid, usb).await?;
        let mut mc = McInstall::connect(&p).await.map_err(|e| format!("profile service: {e}"))?;
        mc.install(profile).await
    })
}

/// A web clip (an icon that isn't an app or a folder) and its name.
fn clip_name(item: &Value) -> Option<&str> {
    let d = item.as_dictionary()?;
    if d.contains_key("bundleIdentifier") || d.contains_key("listType") {
        return None;
    }
    d.get("displayName").and_then(|v| v.as_string())
}

fn clip_date(item: &Value) -> Option<std::time::SystemTime> {
    item.as_dictionary()?.get("iconModDate")?.as_date().map(|d| d.into())
}

/// Picks our clips out of `items`: SpringBoard reports every web clip's URL
/// as "/", so they're found by name, and of several with one name (an
/// older "Add to Home Screen" one) the newest is ours.
fn ours(items: &[&Value], clips: &[WebClip]) -> Vec<usize> {
    let mut out = Vec::new();
    for c in clips {
        let best = items
            .iter()
            .enumerate()
            .filter(|(_, i)| clip_name(i) == Some(c.label.as_str()))
            .max_by_key(|(_, i)| clip_date(i));
        if let Some((n, _)) = best {
            out.push(n);
        }
    }
    out
}

pub enum Gathered {
    Moved,
    AlreadyInFolder,
    /// Fewer than two of the icons are on the Home Screen yet.
    NotFound,
}

/// The Home Screen layout as the phone reports it (for looking at).
pub fn icon_state(udid: &str, usb: bool) -> Result<Value, String> {
    block_on(async {
        let p = provider(udid, usb).await?;
        let mut sb = SpringBoardServicesClient::connect(&p).await.map_err(|e| format!("SpringBoard: {e}"))?;
        sb.get_icon_state(Some("2")).await.map_err(|e| format!("reading the Home Screen: {e}"))
    })
}

/// Moves our web clips (by URL) out of wherever they are into one folder,
/// `folder`, placed where the first of them was. Everything else stays as
/// it is.
pub fn gather(udid: &str, usb: bool, folder: &str, clips: &[WebClip]) -> Result<Gathered, String> {
    block_on(async {
        let p = provider(udid, usb).await?;
        let mut sb = SpringBoardServicesClient::connect(&p).await.map_err(|e| format!("SpringBoard: {e}"))?;
        let mut state = sb.get_icon_state(Some("2")).await.map_err(|e| format!("reading the Home Screen: {e}"))?;
        let Some(pages) = state.as_array_mut() else { return Err("odd Home Screen layout".into()) };
        // Already in a folder: leave it be.
        for page in pages.iter() {
            for item in page.as_array().into_iter().flatten() {
                let Some(d) = item.as_dictionary() else { continue };
                if d.get("listType").and_then(|v| v.as_string()) != Some("folder") {
                    continue;
                }
                let inside: Vec<&Value> = d.get("iconLists").and_then(|v| v.as_array()).into_iter().flatten().flat_map(|l| l.as_array().into_iter().flatten()).collect();
                if ours(&inside, clips).len() >= 2 {
                    return Ok(Gathered::AlreadyInFolder);
                }
            }
        }
        // Where each loose icon is: (page, index). Page 0 is the dock.
        let mut places = Vec::new();
        let mut loose = Vec::new();
        for (pi, page) in pages.iter().enumerate().skip(1) {
            for (ii, item) in page.as_array().into_iter().flatten().enumerate() {
                places.push((pi, ii));
                loose.push(item);
            }
        }
        let picked = ours(&loose, clips);
        if picked.len() < 2 {
            return Ok(Gathered::NotFound);
        }
        let mut spots: Vec<(usize, usize)> = picked.iter().map(|&n| places[n]).collect();
        let first = *spots.iter().min().unwrap();
        // Take them out (from the back, so the indexes stay right), in the
        // list's order for the folder.
        let mut taken: Vec<((usize, usize), Value)> = Vec::new();
        spots.sort();
        for &(pi, ii) in spots.iter().rev() {
            let v = pages[pi].as_array_mut().unwrap().remove(ii);
            taken.push(((pi, ii), v));
        }
        let mut found: Vec<Value> = Vec::new();
        for &n in &picked {
            let at = places[n];
            if let Some(k) = taken.iter().position(|(p, _)| *p == at) {
                found.push(taken.remove(k).1);
            }
        }
        let mut f = Dictionary::new();
        f.insert("displayName".into(), folder.into());
        f.insert("listType".into(), "folder".into());
        f.insert("iconLists".into(), Value::Array(vec![Value::Array(found)]));
        let items = pages[first.0].as_array_mut().unwrap();
        items.insert(first.1.min(items.len()), Value::Dictionary(f));
        // Pages left empty go.
        let dock = pages.remove(0);
        pages.retain(|p| p.as_array().is_some_and(|a| !a.is_empty()));
        pages.insert(0, dock);
        sb.set_icon_state_with_version(state, Some("2")).await.map_err(|e| format!("changing the Home Screen: {e}"))?;
        Ok(Gathered::Moved)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lines() {
        let c = parse("# x\nScreen Time  https://st.example/  Tiles/st.png\nKog https://kog.example\nnope\n", Path::new("/p"));
        assert_eq!(c.len(), 2);
        assert_eq!(c[0].label, "Screen Time");
        assert_eq!(c[0].icon.as_deref(), Some(Path::new("/p/Tiles/st.png")));
        assert_eq!(c[1].icon, None);
    }

    #[test]
    fn stable_ids() {
        assert_eq!(stable_uuid("a"), stable_uuid("a"));
        assert_ne!(stable_uuid("a"), stable_uuid("b"));
        let p = profile("Web Apps", &parse("Kog https://kog.example", Path::new("/p"))).unwrap();
        let v: Value = plist::from_bytes(&p).unwrap();
        assert_eq!(v.as_dictionary().unwrap()["PayloadContent"].as_array().unwrap().len(), 1);
    }
}
