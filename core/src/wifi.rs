//! Installing over Wi-Fi.
//!
//! The system usbmuxd only knows phones on USB. graft runs netmuxd in front
//! of it (`--upstream-usbmuxd`): netmuxd passes the USB phones through and
//! adds the ones it finds on the network (Bonjour `_apple-mobdev2._tcp`),
//! so xtool and libimobiledevice reach the phone either way through one
//! socket. A phone only advertises itself on Wi-Fi once its lockdown
//! setting `EnableWifiConnections` is on (Finder's "Show this iPhone when
//! on Wi-Fi"); graft turns that on the first time the phone is plugged in.

use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use idevice::lockdown::LockdownClient;
use idevice::provider::IdeviceProvider;
use idevice::usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection};
use idevice::IdeviceService;

const DOMAIN: &str = "com.apple.mobile.wireless_lockdown";
const KEY: &str = "EnableWifiConnections";
/// The system usbmuxd (where USB phones are).
pub const SYSTEM_SOCKET: &str = "/var/run/usbmuxd";

/// The socket graft's netmuxd listens on.
pub fn socket() -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    dir.join("graft-usbmuxd")
}

/// The netmuxd to run: $GRAFT_NETMUXD, else `netmuxd` on PATH.
pub fn netmuxd() -> Option<PathBuf> {
    if let Some(p) = std::env::var_os("GRAFT_NETMUXD") {
        return Some(PathBuf::from(p));
    }
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join("netmuxd")).find(|p| p.is_file()))
}

/// Starts netmuxd on [`socket`] in front of the system usbmuxd. It dies
/// with graft (setpriv's parent-death signal).
pub fn spawn_netmuxd(bin: &PathBuf) -> std::io::Result<Child> {
    let sock = socket();
    // A socket file left by a netmuxd that died with an earlier graft:
    // netmuxd refuses to start while the path exists.
    if std::os::unix::net::UnixStream::connect(&sock).is_err() {
        let _ = std::fs::remove_file(&sock);
    }
    use std::os::unix::process::CommandExt;
    let mut cmd = Command::new(bin);
    // It dies with graft (PR_SET_PDEATHSIG, what setpriv --pdeathsig did).
    unsafe { cmd.pre_exec(|| { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL); Ok(()) }); }
    cmd
        .args(["--upstream-usbmuxd", SYSTEM_SOCKET, "--socket-path"])
        .arg(&sock)
        .args(["--plist-storage", "/var/lib/lockdown"])
        .env_remove("USBMUXD_SOCKET_ADDRESS")
        .env("RUST_LOG", "warn")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
}

/// Turns on the phone's Wi-Fi connections (it must be on USB, unlocked and
/// trusting this computer). Ok(true) when it was off and is now on.
pub fn enable_wifi_connections(udid: &str) -> Result<bool, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let run = async {
            // Straight to the system usbmuxd: only the USB connection can
            // change this.
            let addr = UsbmuxdAddr::UnixSocket(SYSTEM_SOCKET.into());
            let mut mux: UsbmuxdConnection = addr.connect(0).await.map_err(|e| format!("usbmuxd: {e}"))?;
            let dev = mux
                .get_devices()
                .await
                .map_err(|e| format!("usbmuxd: {e}"))?
                .into_iter()
                .find(|d| d.udid == udid && matches!(d.connection_type, Connection::Usb))
                .ok_or_else(|| "the phone isn't on USB".to_string())?;
            let provider = dev.to_provider(addr, "graft");
            let pairing = provider.get_pairing_file().await.map_err(|e| format!("pairing record: {e}"))?;
            let mut lockdown = LockdownClient::connect(&provider).await.map_err(|e| format!("lockdown: {e}"))?;
            lockdown.start_session(&pairing).await.map_err(|e| format!("lockdown session: {e}"))?;
            let on = lockdown.get_value(Some(KEY), Some(DOMAIN)).await.ok().and_then(|v| v.as_boolean()).unwrap_or(false);
            if on {
                return Ok(false);
            }
            lockdown.set_value(KEY, true.into(), Some(DOMAIN)).await.map_err(|e| format!("lockdown: {e}"))?;
            Ok(true)
        };
        tokio::time::timeout(Duration::from_secs(30), run).await.unwrap_or_else(|_| Err("the phone didn't answer".into()))
    })
}
