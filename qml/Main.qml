// graft's window and tray icon. Everything shown comes from graft.stateJson
// (graft_core::Engine::snapshot()); nothing here waits on anything.
// Looks: Theme.qml and the G*/Mac* controls shared with orchard/grove
// (macOS 26 style, hearth's light/dark mode and accent).
import QtQuick
import QtQuick.Controls.Basic
import QtQuick.Layouts
import Qt.labs.platform as Platform
import Graft

ApplicationWindow {
    id: win
    width: 560
    height: 760
    minimumWidth: 480
    minimumHeight: 560
    title: "graft"
    visible: false
    color: Theme.window
    font.family: Theme.family
    font.pixelSize: Theme.body

    readonly property bool testing: graft.env("GRAFT_TEST") !== "" || graft.env("GRAFT_SCREENSHOT") !== ""
    property var st: ({})
    readonly property var phones: st.phones || []
    readonly property var cfg: st.config || {}
    readonly property string appName: st.app || "the app"
    readonly property bool running: !!st.running
    readonly property var plugged: phones.filter(p => p.attached)
    readonly property int remindHours: cfg.remindHours || 36
    readonly property var apps: st.apps || []
    // Every app on every phone, flattened.
    // (only the apps switched on).
    readonly property var installs: phones.reduce((all, p) => all.concat((p.apps || []).filter(a => a.enabled !== false).map(a => Object.assign({ phone: p }, a))), [])
    readonly property var activeApps: apps.filter(a => a.enabled !== false)
    readonly property bool signInNeeded: installs.some(a => a.lastErrorKind === "signIn")
    readonly property bool warn: signInNeeded || installs.some(a => a.expired || (a.hoursLeft >= 0 && a.hoursLeft < remindHours))
    property string logText: ""
    property bool quitting: false
    readonly property color caution: "#ff9f0a"
    readonly property string icons: graft.env("GRAFT_ICONS") ? "file://" + graft.env("GRAFT_ICONS") : ""

    Graft {
        id: graft
        onStateJsonChanged: win.st = JSON.parse(stateJson)
        onLogLine: line => { win.logText = (win.logText + line + "\n").slice(-60000) }
        onShowRequested: win.showWindow()
    }

    Component.onCompleted: {
        try { Theme.hearth = JSON.parse(graft.env("GRAFT_HEARTH") || "{}") || {} } catch (e) {}
        const forced = graft.env("GRAFT_THEME")
        if (forced) Theme.mode = forced
        graft.setIconTheme(Theme.dark)
        graft.start()
        win.logText = (st.log || []).join("\n") + ((st.log || []).length ? "\n" : "")
        if (testing || graft.env("GRAFT_BACKGROUND") === "") showWindow()
        if (graft.env("GRAFT_SCREENSHOT") !== "") shotTimer.start()
    }
    Timer {
        id: shotTimer
        interval: 900
        onTriggered: { graft.grabWindows(graft.env("GRAFT_SCREENSHOT")); Qt.quit() }
    }

    function showWindow() { win.show(); win.raise(); win.requestActivate() }
    // Closing keeps graft in the tray (it has phones to look after).
    onClosing: close => { if (!quitting && !testing) { close.accepted = false; win.hide() } }
    function quitApp() { quitting = true; Qt.quit() }

    function summary() {
        if (running && st.removing) return "Removing " + (st.runningApp || "the app") + "…" + (st.queued ? " (" + st.queued + " more waiting)" : "")
        if (running) return "Installing " + (st.runningApp || appName) + "… " + (st.stage || "") + (st.percent ? " " + st.percent + "%" : "")
            + (st.queued ? " (" + st.queued + " more waiting)" : "")
        if (!phones.length) return "Plug your iPhone in to install " + appName
        if (!apps.length) return "Add an xtool project in graft's settings"
        if (!activeApps.length) return "Every app is switched off in Settings"
        const p = plugged.length ? plugged[0] : phones[0]
        const list = (p.apps || []).filter(a => a.enabled !== false)
        if (list.some(a => a.lastErrorKind === "signIn")) return "Sign in to Apple again to keep " + appName + " installed"
        const missing = list.filter(a => !a.installedAt)
        if (missing.length) return missing.map(a => a.app).join(", ") + (missing.length > 1 ? " aren't" : " isn't") + " on " + p.name + " yet"
        const expired = list.filter(a => a.expired)
        if (expired.length) return expired.map(a => a.app).join(", ") + " expired on " + p.name + ". Plug it in"
        // The one that runs out first.
        const first = list.slice().sort((a, b) => a.expiresAt - b.expiresAt)[0]
        return (list.length > 1 ? "Apps on " + p.name + " work until " : first.app + " on " + p.name + " works until ") + first.expiresDate
    }

    function saveConfig(changes) {
        graft.saveConfig(JSON.stringify(Object.assign({}, cfg, changes)))
    }

    Platform.SystemTrayIcon {
        id: tray
        visible: !win.testing
        icon.source: win.icons ? win.icons + (win.running ? "/graft-tray-busy-symbolic.svg" : win.warn ? "/graft-tray-warning-symbolic.svg" : "/graft-tray-symbolic.svg") : ""
        tooltip: "graft: " + win.summary()
        onActivated: reason => {
            if (reason === Platform.SystemTrayIcon.Trigger) {
                if (win.visible && win.active) win.hide()
                else win.showWindow()
            }
        }
        menu: Platform.Menu {
            Platform.MenuItem { text: win.summary(); enabled: false }
            Platform.MenuSeparator {}
            Platform.MenuItem {
                text: win.running ? "Installing…" : "Install " + win.appName + " Now"
                enabled: !win.running && win.plugged.length > 0 && win.activeApps.length > 0
                onTriggered: graft.installNow("")
            }
            Platform.MenuItem { text: "Open graft"; onTriggered: win.showWindow() }
            Platform.MenuItem { text: "Sign In to Apple…"; onTriggered: graft.signIn() }
            Platform.MenuSeparator {}
            Platform.MenuItem { text: "Quit graft"; onTriggered: win.quitApp() }
        }
    }

    // ---- building blocks ----
    // A rounded group of rows, as in System Settings.
    component Group: Rectangle {
        default property alias rows: col.data
        Layout.fillWidth: true
        implicitHeight: col.implicitHeight
        radius: Theme.glassRadius
        color: Theme.dark ? Qt.rgba(1, 1, 1, 0.05) : Qt.rgba(0, 0, 0, 0.035)
        border.width: 1
        border.color: Theme.separator
        ColumnLayout { id: col; anchors.left: parent.left; anchors.right: parent.right; spacing: 0 }
    }
    // One row: a title (and a line under it) on the left, a control on the right.
    component Row_: Item {
        id: row
        property string title: ""
        property string detail: ""
        property bool last: false
        default property alias control: slot.data
        Layout.fillWidth: true
        implicitHeight: Math.max(Math.round(44 * Theme.pt), texts.implicitHeight + 20, slot.implicitHeight + 16)
        ColumnLayout {
            id: texts
            anchors.left: parent.left
            anchors.leftMargin: 14
            anchors.right: slot.left
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 2
            GLabel { text: row.title; Layout.fillWidth: true }
            GLabel {
                visible: row.detail !== ""
                text: row.detail
                Layout.fillWidth: true
                font.pixelSize: Theme.small
                color: Theme.fgSecondary
                wrapMode: Text.WordWrap
                elide: Text.ElideNone
            }
        }
        Row {
            id: slot
            anchors.right: parent.right
            anchors.rightMargin: 12
            anchors.verticalCenter: parent.verticalCenter
            spacing: 6
        }
        Rectangle {
            visible: !row.last
            anchors.left: parent.left; anchors.leftMargin: 14
            anchors.right: parent.right; anchors.rightMargin: 14
            anchors.bottom: parent.bottom
            height: 1
            color: Theme.separator
        }
    }
    component SectionTitle: GLabel {
        Layout.topMargin: 6
        Layout.leftMargin: 4
        font.pixelSize: Theme.small
        font.weight: Font.DemiBold
        color: Theme.fgSecondary
    }
    // − value + : a number with steps, capsule like the other controls.
    component Stepper: Rectangle {
        id: sp
        property int value: 0
        property int from: 1
        property int to: 100
        property int step: 1
        property string unit: ""
        property string tip: ""
        signal changed(int v)
        implicitWidth: Math.round(132 * Theme.pt)
        implicitHeight: Theme.controlHeight
        radius: height / 2
        color: Theme.field
        function set(v) { v = Math.max(from, Math.min(to, v)); if (v !== value) changed(v) }
        GButton { id: minus; anchors.left: parent.left; anchors.verticalCenter: parent.verticalCenter; capsule: true; text: "−"; enabled: sp.value > sp.from; onClicked: sp.set(sp.value - sp.step); tip: "Less" }
        GLabel { anchors.centerIn: parent; text: sp.value + (sp.unit ? " " + sp.unit : ""); font.features: { "tnum": 1 } }
        GButton { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; capsule: true; text: "+"; enabled: sp.value < sp.to; onClicked: sp.set(sp.value + sp.step); tip: "More" }
        HoverHandler { id: spHover }
        GTip { visible: spHover.hovered && sp.tip !== "" && !minus.hovered; text: sp.tip }
    }
    // A coloured status pill.
    component Pill: Rectangle {
        id: pill
        property alias text: pillLabel.text
        property color tone: Theme.fgSecondary
        property string tip: ""
        HoverHandler { id: pillHover }
        GTip { visible: pillHover.hovered && pill.tip !== ""; text: pill.tip }
        implicitWidth: pillLabel.implicitWidth + 16
        implicitHeight: pillLabel.implicitHeight + 6
        radius: height / 2
        color: Qt.rgba(tone.r, tone.g, tone.b, 0.16)
        GLabel { id: pillLabel; anchors.centerIn: parent; font.pixelSize: Theme.small; font.weight: Font.Medium; color: parent.tone }
    }

    Flickable {
        id: page
        anchors.fill: parent
        contentWidth: width
        contentHeight: body.implicitHeight + 40
        boundsBehavior: Flickable.StopAtBounds
        clip: true
        ScrollBar.vertical: GScrollBar {}

        ColumnLayout {
            id: body
            // The 0.001 px nudge: text never sits exactly on a half pixel at
            // 130% scale (round letters would lose a pixel).
            y: 0.001
            x: 24
            width: page.width - 48
            spacing: 10

            // ---- heading ----
            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 22
                Layout.bottomMargin: 6
                spacing: 14
                Image {
                    source: win.icons ? win.icons + "/graft.svg" : ""
                    sourceSize: Qt.size(64, 64)
                    Layout.preferredWidth: 64
                    Layout.preferredHeight: 64
                }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 3
                    GLabel { text: "graft"; font.pixelSize: Theme.large; font.weight: Font.Bold }
                    GLabel {
                        Layout.fillWidth: true
                        text: "Keeps " + win.appName + " on your iPhone. Plug it in (overnight while it charges is ideal) and graft reinstalls " + (win.apps.length > 1 ? "each app" : "it") + " before the free 7-day signing runs out, and whenever " + (win.apps.length > 1 ? "its project" : "the project") + " changes."
                        color: Theme.fgSecondary
                        font.pixelSize: Theme.small
                        wrapMode: Text.WordWrap
                        elide: Text.ElideNone
                    }
                }
                GButton {
                    Layout.alignment: Qt.AlignTop
                    text: "?"
                    capsule: true
                    flat: false
                    tip: "How graft works (F1)"
                    onClicked: helpPopup.open()
                }
            }
            Shortcut { sequence: "F1"; onActivated: helpPopup.open() }

            // ---- problems ----
            Group {
                visible: !win.testing && win.st.usbmuxd === false
                Row_ {
                    last: true
                    title: "Can't see USB devices"
                    detail: "graft talks to iPhones through usbmuxd (" + (win.st.socket || "") + "), which isn't answering. On NixOS turn on services.usbmuxd.enable and rebuild."
                }
            }
            Group {
                visible: win.signInNeeded
                Row_ {
                    last: true
                    title: "Apple wants you to sign in again"
                    detail: "graft can't sign " + win.appName + " until you sign in with your Apple ID password and the code Apple sends. It retries by itself afterwards."
                    PushButton { primary: true; text: "Sign In…"; tip: "Opens a terminal running xtool's sign-in"; onClicked: graft.signIn() }
                }
            }

            // ---- phones ----
            Group {
                visible: win.phones.length === 0
                Row_ {
                    last: true
                    title: "No iPhone yet"
                    detail: "Plug your iPhone into this computer with a USB cable and unlock it (the first time, tap Trust on the phone). graft then installs " + win.appName + " by itself."
                }
            }
            Repeater {
                model: win.phones
                delegate: Group {
                    id: card
                    required property var modelData
                    readonly property var p: modelData
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.margins: 16
                        spacing: 12
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12
                            GIcon { name: "phone|smartphone|phone-symbolic"; size: 32; tint: Theme.fgSecondary }
                            GLabel { text: p.name; font.pixelSize: Theme.title; font.weight: Font.DemiBold; Layout.fillWidth: true }
                            Pill {
                                text: p.via === "usb" ? "Plugged in" : p.via === "wifi" ? "On Wi-Fi" : "Not connected"
                                tone: p.attached ? Theme.good : Theme.fgSecondary
                                tip: p.via === "wifi" ? "Not plugged in, but on this network: graft installs over Wi-Fi"
                                   : p.attached ? "Connected by USB cable"
                                   : win.cfg.wifi !== false && !p.wifiEnabled ? "Plug it in once and graft can also install over Wi-Fi from then on"
                                   : "Plug it in, or bring it onto this Wi-Fi"
                            }
                        }
                        GLabel {
                            visible: !(p.apps || []).length
                            text: "No projects yet: add one in Settings."
                            color: Theme.fgSecondary
                            font.pixelSize: Theme.small
                        }
                        // One block per app on this phone.
                        Repeater {
                            // Apps kept to other phones don't show here at all.
                            model: (p.apps || []).filter(x => x.allowed !== false)
                            delegate: ColumnLayout {
                                id: appRow
                                required property var modelData
                                readonly property var a: modelData
                                readonly property bool soon: a.hoursLeft >= 0 && a.hoursLeft < win.remindHours
                                readonly property color tone: a.expired ? Theme.danger : soon ? win.caution : (Theme.dark ? Theme.good : "#248a3d")
                                readonly property var info: win.apps.find(x => x.project === a.project) || {}
                                readonly property bool off: a.enabled === false
                                Layout.fillWidth: true
                                spacing: 6
                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 8
                                    GLabel {
                                        Layout.fillWidth: true
                                        text: a.removing ? "Removing " + a.app + "…"
                                            : off ? a.app + " is switched off"
                                            : a.installing ? "Installing " + a.app + "…"
                                            : !a.installedAt ? a.app + " isn't installed yet"
                                            : a.expired ? a.app + " expired " + a.expiresText
                                            : a.app + " works until " + a.expiresDate
                                        font.weight: Font.Medium
                                        color: a.installing || a.removing ? Theme.fg : off ? Theme.fgSecondary : a.installedAt ? appRow.tone : Theme.fgSecondary
                                    }
                                    GButton {
                                        visible: p.attached && !off
                                        text: a.queued ? "Waiting" : "Install"
                                        capsule: true
                                        flat: false
                                        enabled: !a.installing && !a.queued
                                        tip: a.queued ? a.app + " installs after the one running now" : "Build " + a.app + " and install it on " + p.name + " now"
                                        onClicked: graft.installOn(p.udid, a.project)
                                    }
                                    GSwitch {
                                        visible: a.globallyEnabled !== false
                                        checked: a.phoneOn !== false
                                        tip: checked ? "On: kept on " + p.name + ". Turn off to remove " + a.app + " from " + p.name + " only"
                                                     : "Off for " + p.name + ". Turn on to install " + a.app + " there"
                                        onToggled: graft.setPhoneApp(p.udid, a.project, checked)
                                    }
                                }
                                // Signing left, out of 7 days (or install progress).
                                Rectangle {
                                    Layout.fillWidth: true
                                    implicitHeight: 6
                                    radius: 3
                                    color: Theme.field
                                    visible: !off && (a.installing || a.installedAt > 0)
                                    Rectangle {
                                        height: parent.height
                                        radius: 3
                                        color: a.installing ? Theme.accent : appRow.tone
                                        width: parent.width * (a.installing ? (win.st.percent || 0) / 100
                                            : Math.max(0, Math.min(1, a.hoursLeft / 168)))
                                        Behavior on width { NumberAnimation { duration: Theme.normal } }
                                    }
                                }
                                GLabel {
                                    Layout.fillWidth: true
                                    font.pixelSize: Theme.small
                                    color: Theme.fgSecondary
                                    wrapMode: Text.WordWrap
                                    elide: Text.ElideNone
                                    text: a.removing ? "Taking it off " + p.name + " · keep the phone plugged in"
                                        : off ? (a.queued ? "Removed after the job running now."
                                                 : a.installedAt ? "Removed from " + p.name + " when it's connected."
                                                 : a.globallyEnabled === false ? "Not on " + p.name + ". Switch it on in Settings to install it."
                                                 : "Switched off for " + p.name + ".")
                                        : a.installing ? (win.st.stage || "Starting") + (win.st.percent ? " · " + win.st.percent + "%" : "") + " · keep the phone plugged in"
                                        : !a.installedAt ? (a.queued ? "Installs after the one running now." : p.attached ? "Choose Install, or wait: graft installs by itself." : "Plug it in to install.")
                                        : (a.expired ? "Plug it in to reinstall. " : a.expiresText.charAt(0).toUpperCase() + a.expiresText.slice(1) + " · ")
                                          + "installed " + a.installedText
                                          + (!a.buildId ? "" : a.upToDate ? " · up to date"
                                             : " · the project has changed since")
                                          + (a.queued ? " · install waiting" : "")
                                }
                                GLabel {
                                    visible: a.lastError !== "" && a.lastErrorKind !== "signIn" && !a.installing && !a.removing && (off === (a.lastErrorKind === "remove"))
                                    Layout.fillWidth: true
                                    font.pixelSize: Theme.small
                                    color: Theme.danger
                                    wrapMode: Text.WordWrap
                                    elide: Text.ElideNone
                                    text: "Last try " + a.lastAttemptText + " failed: " + a.lastError
                                }
                            }
                        }
                        // The web apps (Home Screen icons) on this phone.
                        ColumnLayout {
                            Layout.fillWidth: true
                            visible: win.cfg.webclips !== false && (p.webclips || []).length > 0
                            spacing: 4
                            GLabel {
                                Layout.fillWidth: true
                                text: "Web apps"
                                font.weight: Font.Medium
                            }
                            GLabel {
                                Layout.fillWidth: true
                                font.pixelSize: Theme.small
                                color: Theme.fgSecondary
                                wrapMode: Text.WordWrap
                                elide: Text.ElideNone
                                text: p.webclipsInstalled ? "In the \"" + (win.cfg.webclipFolder || "Web Apps") + "\" folder on " + p.name + "'s Home Screen."
                                    : p.webclipsSent ? "Sent: on " + p.name + " open Settings › Profile Downloaded › Install."
                                    : "Sent when " + p.name + " is connected."
                            }
                            Flow {
                                Layout.fillWidth: true
                                spacing: 14
                                Repeater {
                                    model: p.webclips || []
                                    delegate: RowLayout {
                                        required property var modelData
                                        spacing: 6
                                        GSwitch {
                                            checked: modelData.on
                                            tip: checked ? modelData.label + " is on " + p.name + "'s Home Screen. Turn off to leave it off (" + p.name + " then installs the changed profile in Settings)"
                                                         : "Turn on to add " + modelData.label + " to " + p.name + "'s Home Screen"
                                            onToggled: graft.setPhoneWebclip(p.udid, modelData.label, checked)
                                        }
                                        GLabel { text: modelData.label }
                                    }
                                }
                            }
                        }
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 2
                spacing: 8
                PushButton {
                    primary: true
                    text: win.running ? (win.st.removing ? "Removing…" : "Installing…") : win.activeApps.length > 1 ? "Install All Now" : "Install Now"
                    enabled: !win.running && win.plugged.length > 0 && win.activeApps.length > 0
                    tip: win.plugged.length ? "Build " + win.appName + " and install " + (win.activeApps.length > 1 ? "them, one after another," : "it") + " on the phone now" : "Plug your iPhone in first"
                    onClicked: graft.installNow("")
                }
                PushButton {
                    text: "Sign In to Apple…"
                    tip: "Sign in with your Apple ID again (when Apple asks for it)"
                    onClicked: graft.signIn()
                }
                Item { Layout.fillWidth: true }
                PushButton {
                    text: "Logs"
                    tip: "Open the folder with every install's full output"
                    onClicked: graft.openLogs()
                }
            }

            // ---- settings ----
            SectionTitle { text: "Settings" }
            Group {
                Repeater {
                    model: win.apps
                    delegate: Row_ {
                        required property var modelData
                        title: modelData.name
                        detail: modelData.path + (modelData.enabled === false ? " · switched off" : "")
                        GSwitch {
                            anchors.verticalCenter: parent.verticalCenter
                            checked: modelData.enabled !== false
                            tip: checked ? "On: kept installed. Turn off to remove " + modelData.name + " from your iPhone (now if it's plugged in, else next time)"
                                         : "Off: not installed. Turn on to install " + modelData.name + " on your iPhone now"
                            onToggled: graft.setEnabled(modelData.project, checked)
                        }
                        PushButton {
                            text: "Remove"
                            tip: "Stop keeping " + modelData.name + " installed (it stays on the phone until it expires)"
                            onClicked: win.saveConfig({ projects: (win.cfg.projects || []).filter(p => p !== modelData.project) })
                        }
                    }
                }
                Row_ {
                    title: win.apps.length ? "Add another app" : "Project"
                    detail: "An xtool project folder (it has an xtool.yml). Each is installed on its own, one at a time."
                    PushButton { text: "Add…"; tip: "Pick an xtool project folder to keep installed too"; onClicked: folderDialog.open() }
                }
                Row_ {
                    title: "Install when plugged in"
                    detail: "And again whenever the project changes while the phone stays plugged in."
                    GSwitch {
                        checked: win.cfg.automatic !== false
                        tip: "Off: graft only installs when you choose Install Now"
                        onToggled: win.saveConfig({ automatic: checked })
                    }
                }
                Row_ {
                    title: "Install over Wi-Fi"
                    detail: win.st.netmuxd === false && win.cfg.wifi !== false
                            ? "netmuxd isn't running, so only USB works right now."
                            : "When the phone isn't plugged in but is on the same network. It needs to be plugged in once first."
                    GSwitch {
                        checked: win.cfg.wifi !== false
                        tip: "Off: only install over the USB cable"
                        onToggled: win.saveConfig({ wifi: checked })
                    }
                }
                Row_ {
                    title: "Home Screen web apps"
                    detail: "Icons for each app's web version (listed in the project's .graft-webclips), in one Home Screen folder. graft sends them when the phone connects; install them once in the phone's Settings."
                    GSwitch {
                        checked: win.cfg.webclips !== false
                        tip: "Off: graft doesn't send the web app icons"
                        onToggled: win.saveConfig({ webclips: checked })
                    }
                }
                Row_ {
                    visible: win.cfg.webclips !== false
                    title: "Web apps folder"
                    detail: "The Home Screen folder's name."
                    GField {
                        width: Math.round(200 * Theme.pt)
                        text: win.cfg.webclipFolder || "Web Apps"
                        tip: "Name of the Home Screen folder for the web app icons"
                        onEditingFinished: if (text.trim() !== "" && text.trim() !== win.cfg.webclipFolder) win.saveConfig({ webclipFolder: text.trim() })
                    }
                }
                Row_ {
                    title: "Reinstall after"
                    detail: "Signing lasts 7 days; reinstalling daily keeps a full week ahead."
                    Stepper {
                        value: win.cfg.refreshAfterHours || 20
                        from: 1; to: 160; step: 1; unit: "hours"
                        tip: "How old the last install must be before plugging in reinstalls it"
                        onChanged: v => win.saveConfig({ refreshAfterHours: v })
                    }
                }
                Row_ {
                    title: "Remind me"
                    detail: "When the app is this close to expiring and the phone isn't plugged in."
                    Stepper {
                        value: win.remindHours
                        from: 1; to: 160; step: 1; unit: "hours"
                        tip: "Hours before the app stops opening"
                        onChanged: v => win.saveConfig({ remindHours: v })
                    }
                }
                Row_ {
                    last: true
                    title: "Build"
                    detail: "Release runs faster on the phone; debug builds faster here."
                    GCombo {
                        width: Math.round(110 * Theme.pt)
                        model: ["release", "debug"]
                        currentIndex: win.cfg.configuration === "debug" ? 1 : 0
                        tip: "xtool's build configuration"
                        onActivated: win.saveConfig({ configuration: currentText })
                    }
                }
            }

            // ---- activity ----
            SectionTitle { text: "Activity" }
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: Math.round(170 * Theme.pt)
                radius: Theme.glassRadius
                color: Theme.dark ? Qt.rgba(0, 0, 0, 0.22) : Qt.rgba(0, 0, 0, 0.035)
                border.width: 1
                border.color: Theme.separator
                Flickable {
                    id: logView
                    anchors.fill: parent
                    anchors.margins: 10
                    contentWidth: width
                    contentHeight: logLabel.implicitHeight
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: GScrollBar {}
                    onContentHeightChanged: contentY = Math.max(0, contentHeight - height)
                    TextEdit {
                        id: logLabel
                        width: logView.width
                        readOnly: true
                        selectByMouse: true
                        text: win.logText.length ? win.logText.trim() : "Nothing yet."
                        color: win.logText.length ? Theme.fg : Theme.fgTertiary
                        font.family: Theme.mono
                        font.pixelSize: Theme.caption
                        wrapMode: TextEdit.Wrap
                        renderType: Text.NativeRendering
                        selectionColor: Theme.accent
                    }
                }
            }
        }
    }

    Platform.FolderDialog {
        id: folderDialog
        title: "Add an xtool project"
        onAccepted: {
            const path = decodeURIComponent(folder.toString().replace(/^file:\/\//, ""))
            const list = (win.cfg.projects || []).filter(p => p !== path)
            win.saveConfig({ projects: list.concat([path]) })
        }
    }

    Popup {
        id: helpPopup
        anchors.centerIn: Overlay.overlay
        width: Math.min(win.width - 48, 460)
        modal: true
        padding: 20
        Overlay.modal: Rectangle { color: Qt.rgba(0, 0, 0, 0.35) }
        background: Rectangle { radius: Theme.windowRadius; color: Theme.glassMenu; border.color: Theme.glassEdge; border.width: 1 }
        contentItem: ColumnLayout {
            spacing: 12
            GLabel { text: "How graft works"; font.pixelSize: Theme.title; font.weight: Font.DemiBold }
            GLabel {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                elide: Text.ElideNone
                textFormat: Text.StyledText
                lineHeight: 1.15
                text: "A free Apple ID signs apps for <b>7 days</b>; after that the app won't open until it's installed again.<br><br>"
                    + "graft watches for your iPhone on USB and on Wi-Fi. When it's plugged in (or on this network, once it has been plugged in once), every app (" + win.appName + ") installed more than "
                    + (win.cfg.refreshAfterHours || 20) + " hours ago is built with xtool and installed again, one at a time.<br><br>"
                    + "While the phone is plugged in, any change to a project (a saved edit or a commit) installs that app a few seconds later.<br><br>"
                    + "Each app has a switch in Settings. Turn it off and graft takes the app off your iPhone (right away if it's plugged in, else next time); turn it on and graft installs it right away.<br><br>"
                    + "If the phone hasn't been plugged in and the app is about to expire, graft reminds you. When Apple asks for your password again, graft tells you and <b>Sign In to Apple…</b> opens a terminal for it.<br><br>"
                    + "Closing the window keeps graft running in the tray."
            }
            PushButton { primary: true; text: "Done"; Layout.alignment: Qt.AlignRight; onClicked: helpPopup.close() }
        }
    }
}
