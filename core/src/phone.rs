//! The phone over lockdown, in process (the idevice crate; no
//! ideviceinstaller / idevicename / timeout): the apps installed, taking one
//! off, and the phone's name. Through graft's usbmuxd (netmuxd) when it
//! runs, so a phone on Wi-Fi answers too.

use std::time::Duration;

use idevice::installation_proxy::InstallationProxyClient;
use idevice::lockdown::LockdownClient;
use idevice::provider::IdeviceProvider;
use idevice::usbmuxd::{Connection, UsbmuxdAddr, UsbmuxdConnection};
use idevice::IdeviceService;

/// Runs `f` with a provider for the phone `udid` (its USB connection, or a
/// Wi-Fi one when `usb` is false), given up after `secs`.
fn with_phone<T>(udid: &str, usb: bool, secs: u64,
                 f: impl AsyncFnOnce(&dyn IdeviceProvider) -> Result<T, String>) -> Result<T, String> {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|e| e.to_string())?;
    rt.block_on(async {
        let run = async {
            let addr = UsbmuxdAddr::UnixSocket(crate::usbmux::socket_path());
            let mut mux: UsbmuxdConnection = addr.connect(0).await.map_err(|e| format!("usbmuxd: {e}"))?;
            let dev = mux.get_devices().await.map_err(|e| format!("usbmuxd: {e}"))?
                .into_iter()
                .find(|d| d.udid == udid && matches!(d.connection_type, Connection::Usb) == usb)
                .ok_or_else(|| if usb { "the phone isn't on USB" } else { "the phone isn't on Wi-Fi" }.to_string())?;
            let provider = dev.to_provider(addr, "graft");
            f(&provider).await
        };
        tokio::time::timeout(Duration::from_secs(secs), run).await.unwrap_or_else(|_| Err("the phone didn't answer".into()))
    })
}

/// The bundle IDs of the user's apps.
pub fn user_apps(udid: &str, usb: bool) -> Result<Vec<String>, String> {
    with_phone(udid, usb, 30, async |p| {
        let mut ip = InstallationProxyClient::connect(p).await.map_err(|e| format!("installation proxy: {e}"))?;
        let apps = ip.get_apps(Some("User"), None).await.map_err(|e| format!("installation proxy: {e}"))?;
        Ok(apps.into_keys().collect())
    })
}

/// Takes the app `id` off the phone (with its data).
pub fn uninstall(udid: &str, usb: bool, id: &str) -> Result<(), String> {
    with_phone(udid, usb, 120, async |p| {
        let mut ip = InstallationProxyClient::connect(p).await.map_err(|e| format!("installation proxy: {e}"))?;
        ip.uninstall(id, None).await.map_err(|e| e.to_string())
    })
}

/// The phone's name ("Ben's iPhone").
pub fn name(udid: &str, usb: bool) -> Option<String> {
    with_phone(udid, usb, 10, async |p| {
        let mut lockdown = LockdownClient::connect(p).await.map_err(|e| e.to_string())?;
        if let Ok(pairing) = p.get_pairing_file().await { let _ = lockdown.start_session(&pairing).await; }
        lockdown.get_value(Some("DeviceName"), None).await.map_err(|e| e.to_string())?
            .as_string().map(String::from).ok_or_else(|| "no name".into())
    }).ok().filter(|n| !n.is_empty())
}
