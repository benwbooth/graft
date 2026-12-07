//! Watching usbmuxd for iPhones being plugged in and unplugged.
//!
//! usbmuxd's socket speaks length-prefixed XML plists: we send `Listen`
//! once and it answers with `Attached` / `Detached` for as long as the
//! connection stays open (devices already connected are reported first).

use std::io::{self, Read, Write};
use std::os::unix::net::UnixStream;

#[derive(Debug, Clone)]
pub enum Event {
    /// A device appeared. `usb` is false for one usbmuxd found on the network.
    Attached { id: u64, udid: String, usb: bool },
    Detached { id: u64 },
    /// usbmuxd took the connection and is reporting devices (sent once,
    /// before any device: with no phone around nothing else ever comes).
    Listening,
}

static NETMUXD: parking_lot::RwLock<Option<String>> = parking_lot::RwLock::new(None);

/// Points graft (and the tools it runs) at netmuxd's socket, which also has
/// the phones on Wi-Fi; None goes back to the system usbmuxd.
pub fn use_netmuxd(socket: Option<String>) {
    *NETMUXD.write() = socket;
}

/// Whether graft talks through its netmuxd (Wi-Fi phones visible).
pub fn via_netmuxd() -> bool {
    NETMUXD.read().is_some()
}

/// usbmuxd's socket: graft's netmuxd when it runs, else
/// $USBMUXD_SOCKET_ADDRESS if it's a path, else the system one.
pub fn socket_path() -> String {
    if let Some(s) = NETMUXD.read().clone() {
        return s;
    }
    match std::env::var("USBMUXD_SOCKET_ADDRESS") {
        Ok(p) if p.starts_with('/') => p,
        Ok(p) if p.starts_with("UNIX:") => p[5..].to_string(),
        _ => "/var/run/usbmuxd".into(),
    }
}

/// Sends a tool (xtool, ideviceinstaller…) to the same usbmuxd as graft.
pub fn set_env(cmd: &mut std::process::Command) {
    if let Some(s) = NETMUXD.read().clone() {
        cmd.env("USBMUXD_SOCKET_ADDRESS", format!("UNIX:{s}"));
    }
}

const PLIST_MESSAGE: u32 = 8;

fn send(stream: &mut UnixStream, dict: plist::Dictionary, tag: u32) -> io::Result<()> {
    let mut body = Vec::new();
    plist::Value::Dictionary(dict).to_writer_xml(&mut body).map_err(io::Error::other)?;
    let mut msg = Vec::with_capacity(16 + body.len());
    msg.extend_from_slice(&((16 + body.len()) as u32).to_le_bytes());
    msg.extend_from_slice(&1u32.to_le_bytes()); // protocol version: plist
    msg.extend_from_slice(&PLIST_MESSAGE.to_le_bytes());
    msg.extend_from_slice(&tag.to_le_bytes());
    msg.extend_from_slice(&body);
    stream.write_all(&msg)
}

fn receive(stream: &mut UnixStream) -> io::Result<plist::Dictionary> {
    let mut header = [0u8; 16];
    stream.read_exact(&mut header)?;
    let len = u32::from_le_bytes(header[0..4].try_into().unwrap()) as usize;
    if !(16..=1 << 20).contains(&len) {
        return Err(io::Error::other(format!("usbmuxd sent a {len}-byte message")));
    }
    let mut body = vec![0u8; len - 16];
    stream.read_exact(&mut body)?;
    plist::from_bytes::<plist::Dictionary>(&body).map_err(io::Error::other)
}

/// Blocks, calling `on_event` for every device event, until the connection
/// to usbmuxd fails (usbmuxd restarted, or isn't running).
pub fn listen(mut on_event: impl FnMut(Event)) -> io::Result<()> {
    let mut stream = UnixStream::connect(socket_path())?;
    let mut d = plist::Dictionary::new();
    d.insert("MessageType".into(), "Listen".into());
    d.insert("ClientVersionString".into(), "graft".into());
    d.insert("ProgName".into(), "graft".into());
    d.insert("kLibUSBMuxVersion".into(), plist::Value::Integer(3.into()));
    send(&mut stream, d, 1)?;
    loop {
        let msg = receive(&mut stream)?;
        let kind = msg.get("MessageType").and_then(|v| v.as_string()).unwrap_or("");
        let id = msg.get("DeviceID").and_then(|v| v.as_unsigned_integer()).unwrap_or(0);
        match kind {
            "Result" => {
                let n = msg.get("Number").and_then(|v| v.as_unsigned_integer()).unwrap_or(0);
                if n != 0 {
                    return Err(io::Error::other(format!("usbmuxd refused to report devices (error {n})")));
                }
                on_event(Event::Listening);
            }
            "Attached" => {
                let props = msg.get("Properties").and_then(|v| v.as_dictionary());
                let udid = props.and_then(|p| p.get("SerialNumber")).and_then(|v| v.as_string()).unwrap_or("").to_string();
                let usb = props.and_then(|p| p.get("ConnectionType")).and_then(|v| v.as_string()) == Some("USB");
                if !udid.is_empty() {
                    on_event(Event::Attached { id, udid, usb });
                }
            }
            "Detached" => on_event(Event::Detached { id }),
            _ => {}
        }
    }
}
