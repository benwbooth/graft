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
    readonly property bool signInNeeded: phones.some(p => p.lastErrorKind === "signIn")
    readonly property bool warn: signInNeeded || phones.some(p => p.expired || (p.hoursLeft >= 0 && p.hoursLeft < remindHours))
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
        if (running) return "Installing " + appName + "… " + (st.stage || "") + (st.percent ? " " + st.percent + "%" : "")
        if (!phones.length) return "Plug your iPhone in to install " + appName
        const p = plugged.length ? plugged[0] : phones[0]
        if (p.lastErrorKind === "signIn") return "Sign in to Apple again to keep " + appName + " installed"
        if (!p.installedAt) return appName + " isn't on " + p.name + " yet"
        if (p.expired) return appName + " expired on " + p.name + ". Plug it in"
        return appName + " on " + p.name + " works until " + p.expiresDate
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
                enabled: !win.running && win.plugged.length > 0
                onTriggered: graft.installNow()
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
        property alias text: pillLabel.text
        property color tone: Theme.fgSecondary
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
                        text: "Keeps " + win.appName + " on your iPhone. Plug it in (overnight while it charges is ideal) and graft reinstalls it before the free 7-day signing runs out, and whenever the project changes."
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
                    readonly property bool soon: p.hoursLeft >= 0 && p.hoursLeft < win.remindHours
                    readonly property color tone: p.expired ? Theme.danger : soon ? win.caution : (Theme.dark ? Theme.good : "#248a3d")
                    readonly property bool installingHere: win.running && win.st.running === p.udid
                    ColumnLayout {
                        Layout.fillWidth: true
                        Layout.margins: 16
                        spacing: 10
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12
                            GIcon { name: "phone|smartphone|phone-symbolic"; size: 32; tint: Theme.fgSecondary }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1
                                GLabel { text: p.name; font.pixelSize: Theme.title; font.weight: Font.DemiBold; Layout.fillWidth: true }
                                GLabel {
                                    Layout.fillWidth: true
                                    text: card.installingHere ? "Installing " + win.appName + "…"
                                        : !p.installedAt ? win.appName + " isn't installed yet"
                                        : p.expired ? win.appName + " expired " + p.expiresText
                                        : win.appName + " works until " + p.expiresDate
                                    color: card.installingHere ? Theme.fgSecondary : p.installedAt ? card.tone : Theme.fgSecondary
                                }
                            }
                            Pill {
                                text: p.attached ? "Plugged in" : "Not plugged in"
                                tone: p.attached ? Theme.good : Theme.fgSecondary
                            }
                        }
                        // Signing left, out of 7 days (or install progress).
                        Rectangle {
                            Layout.fillWidth: true
                            implicitHeight: 6
                            radius: 3
                            color: Theme.field
                            visible: card.installingHere || p.installedAt > 0
                            Rectangle {
                                height: parent.height
                                radius: 3
                                color: card.installingHere ? Theme.accent : card.tone
                                width: parent.width * (card.installingHere ? (win.st.percent || 0) / 100
                                    : Math.max(0, Math.min(1, p.hoursLeft / 168)))
                                Behavior on width { NumberAnimation { duration: Theme.normal } }
                            }
                        }
                        GLabel {
                            Layout.fillWidth: true
                            font.pixelSize: Theme.small
                            color: Theme.fgSecondary
                            wrapMode: Text.WordWrap
                            elide: Text.ElideNone
                            text: card.installingHere ? (win.st.stage || "Starting") + (win.st.percent ? " · " + win.st.percent + "%" : "") + " · keep the phone plugged in"
                                : !p.installedAt ? (p.attached ? "Choose Install Now, or wait: graft installs by itself." : "Plug it in to install.")
                                : (p.expired ? "Plug it in to reinstall. " : p.expiresText.charAt(0).toUpperCase() + p.expiresText.slice(1) + " · ")
                                  + "installed " + p.installedText
                                  + (!win.st.buildId ? "" : p.upToDate ? " · up to date"
                                     : p.installedBuild.endsWith("+edits") && p.installedBuild.startsWith(win.st.buildId) ? " · with edits not committed yet"
                                     : " · there are new commits")
                                  + (win.st.waitingOn && win.st.waitingOn.length ? " · waiting for edits in " + win.st.waitingOn.join(", ") + " to be committed" : "")
                        }
                        GLabel {
                            visible: p.lastError !== "" && p.lastErrorKind !== "signIn" && !card.installingHere
                            Layout.fillWidth: true
                            font.pixelSize: Theme.small
                            color: Theme.danger
                            wrapMode: Text.WordWrap
                            elide: Text.ElideNone
                            text: "Last try " + p.lastAttemptText + " failed: " + p.lastError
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
                    text: win.running ? "Installing…" : "Install Now"
                    enabled: !win.running && win.plugged.length > 0
                    tip: win.plugged.length ? "Build " + win.appName + " and install it on the phone now" : "Plug your iPhone in first"
                    onClicked: graft.installNow()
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
                Row_ {
                    title: "Project"
                    detail: win.cfg.project || ""
                    PushButton { text: "Choose…"; tip: "Pick the xtool project folder (it has an xtool.yml)"; onClicked: folderDialog.open() }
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
        title: "Choose the xtool project"
        onAccepted: win.saveConfig({ project: decodeURIComponent(folder.toString().replace(/^file:\/\//, "")) })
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
                    + "graft watches for your iPhone on USB. When it's plugged in and " + win.appName + " was installed more than "
                    + (win.cfg.refreshAfterHours || 20) + " hours ago, graft builds it with xtool and installs it.<br><br>"
                    + "While the phone is plugged in, every change to the project (an edit or a commit) is installed a few seconds later.<br><br>"
                    + "If the phone hasn't been plugged in and the app is about to expire, graft reminds you. When Apple asks for your password again, graft tells you and <b>Sign In to Apple…</b> opens a terminal for it.<br><br>"
                    + "Closing the window keeps graft running in the tray."
            }
            PushButton { primary: true; text: "Done"; Layout.alignment: Qt.AlignRight; onClicked: helpPopup.close() }
        }
    }
}
