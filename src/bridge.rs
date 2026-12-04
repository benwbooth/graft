//! The Rust <-> C++/QML boundary: the `Graft` controller QML talks to.
//!
//! Nothing here waits on usbmuxd, git, xtool or the disk: the engine works
//! on its own threads and answers through `stateJson` and `logLine`.

#[cxx_qt::bridge]
pub mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
    }

    unsafe extern "C++" {
        include!("native_helpers.h");
        fn graft_create_app();
        fn graft_run(url: &QString, import_path: &QString) -> i32;
        fn graft_grab_windows(path: &QString);
        fn graft_set_icon_theme(dark: bool);
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        /// Everything shown (graft_core::Engine::snapshot()).
        #[qproperty(QString, state_json, cxx_name = "stateJson")]
        type Graft = super::GraftRust;
    }

    impl cxx_qt::Threading for Graft {}

    #[auto_cxx_name]
    extern "RustQt" {
        /// A line of xtool output or of what graft did.
        #[qsignal]
        fn log_line(self: Pin<&mut Graft>, line: QString);
        /// Show the window (a second launch asked).
        #[qsignal]
        fn show_requested(self: Pin<&mut Graft>);

        /// Start watching for phones (once, from the QML).
        #[qinvokable]
        fn start(self: Pin<&mut Graft>);
        /// Install now on the phone plugged in: `project`, or every project
        /// when ""; false when no phone is plugged in.
        #[qinvokable]
        fn install_now(self: Pin<&mut Graft>, project: &QString) -> bool;
        /// Install `project` now on the phone `udid` (only if it belongs there).
        #[qinvokable]
        fn install_on(self: Pin<&mut Graft>, udid: &QString, project: &QString) -> bool;
        /// Switch `project` on or off for the phone `udid` only.
        #[qinvokable]
        fn set_phone_app(self: Pin<&mut Graft>, udid: &QString, project: &QString, on: bool);
        /// Put the web app `label` on, or leave it off, the phone `udid`.
        #[qinvokable]
        fn set_phone_webclip(self: Pin<&mut Graft>, udid: &QString, label: &QString, on: bool);
        /// Switch `project` on (install it now) or off (take it off the phones).
        #[qinvokable]
        fn set_enabled(self: Pin<&mut Graft>, project: &QString, on: bool);
        /// Save the settings (graft_core::Config as JSON).
        #[qinvokable]
        fn save_config(self: Pin<&mut Graft>, json: &QString);
        /// Open a terminal running xtool's Apple ID sign-in.
        #[qinvokable]
        fn sign_in(self: &Graft);
        /// Open the folder with every install's full output.
        #[qinvokable]
        fn open_logs(self: &Graft);
        /// Light or dark theme icons.
        #[qinvokable]
        fn set_icon_theme(self: &Graft, dark: bool);
        #[qinvokable]
        fn env(self: &Graft, name: &QString) -> QString;
        /// Test hook: save the windows to `path`.
        #[qinvokable]
        fn grab_windows(self: &Graft, path: &QString);
    }
}

pub use crate::controller::GraftRust;
