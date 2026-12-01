// graft's window and tray icon. Everything shown comes from graft.stateJson
// (graft_core::Engine::snapshot()); nothing here waits on anything.
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Qt.labs.platform as Platform
import Graft

ApplicationWindow {
    id: win
    width: 520
    height: 680
    minimumWidth: 440
    minimumHeight: 520
    title: "graft"
    visible: false
    color: pal.window

    readonly property bool testing: graft.env("GRAFT_TEST") !== "" || graft.env("GRAFT_SCREENSHOT") !== ""
    property var st: ({})
    readonly property var phones: st.phones || []
    readonly property var cfg: st.config || {}
    readonly property string appName: st.app || "the app"
    readonly property bool running: !!st.running
    readonly property var plugged: phones.filter(p => p.attached)
    readonly property bool signInNeeded: phones.some(p => p.lastErrorKind === "signIn")
    readonly property bool warn: signInNeeded || phones.some(p => p.expired || (p.hoursLeft >= 0 && p.hoursLeft < (cfg.remindHours || 36)))
    property string logText: ""
    property bool quitting: false

    SystemPalette { id: pal; colorGroup: SystemPalette.Active }
    readonly property color muted: Qt.rgba(pal.windowText.r, pal.windowText.g, pal.windowText.b, 0.62)
    readonly property color cardColor: Qt.tint(pal.window, Qt.rgba(pal.windowText.r, pal.windowText.g, pal.windowText.b, 0.06))
    readonly property color good: "#34a853"
    readonly property color bad: "#e5534b"
    readonly property color caution: "#d29922"

    Graft {
        id: graft
        onStateJsonChanged: win.st = JSON.parse(stateJson)
        onLogLine: line => {
            win.logText = (win.logText + line + "\n").slice(-60000)
        }
        onShowRequested: win.showWindow()
    }

    Component.onCompleted: {
        graft.start()
        win.logText = (st.log || []).join("\n") + ((st.log || []).length ? "\n" : "")
        if (testing || graft.env("GRAFT_BACKGROUND") === "") showWindow()
        if (graft.env("GRAFT_SCREENSHOT") !== "") shotTimer.start()
    }
    Timer {
        id: shotTimer
        interval: 800
        onTriggered: { graft.grabWindows(graft.env("GRAFT_SCREENSHOT")); Qt.quit() }
    }

    function showWindow() { win.show(); win.raise(); win.requestActivate() }
    // Closing keeps graft in the tray (it has phones to look after).
    onClosing: close => { if (!quitting && !testing) { close.accepted = false; win.hide() } }
    function quitApp() { quitting = true; Qt.quit() }

    function summary() {
        if (running) return "Installing " + appName + "… " + (st.stage || "") + (st.percent ? " " + st.percent + "%" : "")
        if (!phones.length) return "Plug your iPhone into this computer to install " + appName
        const p = plugged.length ? plugged[0] : phones[0]
        if (p.lastErrorKind === "signIn") return "Sign in to Apple again to keep " + appName + " installed"
        if (!p.installedAt) return appName + " isn't installed on " + p.name + " yet"
        if (p.expired) return appName + " expired on " + p.name + " — plug it in"
        return appName + " on " + p.name + " expires " + p.expiresText
    }

    function saveConfig(changes) {
        const c = Object.assign({}, cfg, changes)
        graft.saveConfig(JSON.stringify(c))
    }

    Platform.SystemTrayIcon {
        id: tray
        visible: !win.testing
        icon.source: graft.env("GRAFT_ICONS") ? "file://" + graft.env("GRAFT_ICONS")
            + (win.running ? "/graft-tray-busy-symbolic.svg" : win.warn ? "/graft-tray-warning-symbolic.svg" : "/graft-tray-symbolic.svg") : ""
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

    component Card: Rectangle {
        default property alias content: inner.data
        Layout.fillWidth: true
        implicitHeight: inner.implicitHeight + 28
        radius: 10
        color: win.cardColor
        ColumnLayout {
            id: inner
            anchors.fill: parent
            anchors.margins: 14
            spacing: 6
        }
    }
    component Hint: Label {
        Layout.fillWidth: true
        wrapMode: Text.WordWrap
        color: win.muted
        font.pixelSize: 12
    }
    component Tip: ToolTip {
        delay: 400
    }

    ScrollView {
        anchors.fill: parent
        contentWidth: availableWidth
        ColumnLayout {
            // The 0.001 px nudge: text never sits exactly on a half pixel at
            // 130% scale (round letters would lose a pixel).
            anchors.top: parent.top
            anchors.topMargin: 0.001
            width: parent.width
            spacing: 12

            // ---- heading ----
            RowLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 18
                Layout.rightMargin: 18
                Layout.topMargin: 16
                spacing: 12
                Image {
                    source: graft.env("GRAFT_ICONS") ? "file://" + graft.env("GRAFT_ICONS") + "/graft.svg" : ""
                    sourceSize: Qt.size(48, 48)
                    Layout.preferredWidth: 48
                    Layout.preferredHeight: 48
                }
                ColumnLayout {
                    spacing: 2
                    Layout.fillWidth: true
                    Label { text: "graft"; font.pixelSize: 20; font.weight: Font.DemiBold }
                    Label {
                        Layout.fillWidth: true
                        text: "Keeps " + win.appName + " installed on your iPhone. Plug the phone into this computer (overnight while it charges is perfect) and graft reinstalls it before the 7-day signing runs out, and whenever the project changes."
                        wrapMode: Text.WordWrap
                        color: win.muted
                        font.pixelSize: 12
                    }
                }
                ToolButton {
                    text: "?"
                    font.pixelSize: 16
                    onClicked: helpPopup.open()
                    Tip { visible: parent.hovered; text: "How graft works (F1)" }
                }
            }
            Shortcut { sequence: "F1"; onActivated: helpPopup.open() }

            ColumnLayout {
                Layout.fillWidth: true
                Layout.leftMargin: 18
                Layout.rightMargin: 18
                spacing: 12

                // ---- problems first ----
                Card {
                    visible: !win.testing && win.st.usbmuxd === false
                    Label { text: "Can't see USB devices"; font.weight: Font.DemiBold; color: win.bad }
                    Hint { text: "graft talks to iPhones through usbmuxd (" + (win.st.socket || "") + "), which isn't answering. On NixOS turn on services.usbmuxd.enable and rebuild." }
                }
                Card {
                    visible: win.signInNeeded
                    Label { text: "Apple wants you to sign in again"; font.weight: Font.DemiBold; color: win.bad }
                    Hint { text: "xtool's Apple ID login has expired, so graft can't sign " + win.appName + ". Sign in with your Apple ID password and the code Apple sends; graft retries on its own afterwards." }
                    Button {
                        text: "Sign In to Apple…"
                        onClicked: graft.signIn()
                        Tip { visible: parent.hovered; text: "Opens a terminal running xtool's sign-in" }
                    }
                }

                // ---- phones ----
                Card {
                    visible: win.phones.length === 0
                    Label { text: "No iPhone yet"; font.weight: Font.DemiBold }
                    Hint { text: "Plug your iPhone into this computer with a USB cable and unlock it. The first time, tap Trust on the phone. graft then installs " + win.appName + " by itself." }
                }
                Repeater {
                    model: win.phones
                    delegate: Card {
                        required property var modelData
                        readonly property var p: modelData
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 8
                            Rectangle {
                                width: 10; height: 10; radius: 5
                                color: p.attached ? win.good : win.muted
                                HoverHandler { id: dotHover }
                                Tip { visible: dotHover.hovered; text: p.attached ? "Plugged in over USB" : "Not plugged in" }
                            }
                            Label { text: p.name; font.pixelSize: 15; font.weight: Font.DemiBold; Layout.fillWidth: true }
                            Label {
                                text: p.attached ? "Plugged in" : "Not plugged in"
                                color: win.muted
                                font.pixelSize: 12
                            }
                        }
                        Label {
                            Layout.fillWidth: true
                            wrapMode: Text.WordWrap
                            text: !p.installedAt ? win.appName + " hasn't been installed on this phone yet."
                                : p.expired ? win.appName + " expired " + p.expiresText + ". Plug the phone in to reinstall it."
                                : win.appName + " works until " + p.expiresDate + " (" + p.expiresText + ")."
                            color: p.expired ? win.bad : (p.hoursLeft >= 0 && p.hoursLeft < (win.cfg.remindHours || 36)) ? win.caution : pal.windowText
                        }
                        Hint {
                            visible: p.installedAt > 0
                            text: "Installed " + p.installedText
                                + (!win.st.buildId ? "" : p.upToDate ? " · up to date with the project" : " · the project has changed since")
                                + (p.installedBuild ? " (" + p.installedBuild + ")" : "")
                        }
                        Hint {
                            visible: p.lastError !== "" && p.lastErrorKind !== "signIn"
                            color: win.bad
                            text: "Last try (" + p.lastAttemptText + ") failed: " + p.lastError
                        }
                    }
                }

                // ---- installing ----
                Card {
                    visible: win.running
                    Label { text: "Installing " + win.appName + "…"; font.weight: Font.DemiBold }
                    ProgressBar {
                        Layout.fillWidth: true
                        from: 0; to: 100
                        value: win.st.percent || 0
                        indeterminate: !win.st.percent
                    }
                    Hint { text: (win.st.stage || "Starting") + " — keep the phone plugged in." }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Button {
                        text: win.running ? "Installing…" : "Install Now"
                        highlighted: true
                        enabled: !win.running && win.plugged.length > 0
                        onClicked: graft.installNow()
                        Tip {
                            visible: parent.hovered
                            text: win.plugged.length ? "Build " + win.appName + " and install it on the phone now" : "Plug your iPhone in first"
                        }
                    }
                    Button {
                        text: "Sign In to Apple…"
                        onClicked: graft.signIn()
                        Tip { visible: parent.hovered; text: "Sign in with your Apple ID again (when Apple asks for it)" }
                    }
                    Item { Layout.fillWidth: true }
                    Button {
                        text: "Logs"
                        onClicked: graft.openLogs()
                        Tip { visible: parent.hovered; text: "Open the folder with every install's full output" }
                    }
                }

                // ---- activity ----
                Label { text: "Activity"; font.weight: Font.DemiBold; Layout.topMargin: 4 }
                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 150
                    radius: 8
                    color: win.cardColor
                    ScrollView {
                        id: logScroll
                        anchors.fill: parent
                        anchors.margins: 6
                        TextArea {
                            id: logArea
                            readOnly: true
                            text: win.logText.length ? win.logText : "Nothing yet."
                            font.family: "monospace"
                            font.pixelSize: 11
                            wrapMode: TextEdit.Wrap
                            background: null
                            onTextChanged: cursorPosition = length
                        }
                    }
                }

                // ---- settings ----
                Label { text: "Settings"; font.weight: Font.DemiBold; Layout.topMargin: 4 }
                Card {
                    Label { text: "Project" }
                    RowLayout {
                        Layout.fillWidth: true
                        TextField {
                            id: projectField
                            Layout.fillWidth: true
                            text: win.cfg.project || ""
                            onEditingFinished: if (text !== win.cfg.project) win.saveConfig({ project: text })
                            Tip { visible: parent.hovered; text: "The xtool project (a folder with xtool.yml) to keep installed" }
                        }
                        Button {
                            text: "Choose…"
                            onClicked: folderDialog.open()
                            Tip { visible: parent.hovered; text: "Pick the project folder" }
                        }
                    }
                    Hint { text: "graft builds this folder with its scripts/xtool (or xtool on your PATH) and installs it." }

                    Switch {
                        text: "Install by itself when the phone is plugged in"
                        checked: win.cfg.automatic !== false
                        onToggled: win.saveConfig({ automatic: checked })
                        Tip { visible: parent.hovered; text: "Off: graft only installs when you choose Install Now" }
                    }
                    RowLayout {
                        Label { text: "Reinstall when the last install is"; Layout.fillWidth: true; wrapMode: Text.WordWrap }
                        SpinBox {
                            from: 1; to: 160
                            value: win.cfg.refreshAfterHours || 20
                            editable: true
                            onValueModified: win.saveConfig({ refreshAfterHours: value })
                            Tip { visible: parent.hovered; text: "Hours. Signing lasts 7 days (168 hours); a day keeps a full week ahead." }
                        }
                        Label { text: "hours old" }
                    }
                    RowLayout {
                        Label { text: "Remind me to plug in when it expires within"; Layout.fillWidth: true; wrapMode: Text.WordWrap }
                        SpinBox {
                            from: 1; to: 160
                            value: win.cfg.remindHours || 36
                            editable: true
                            onValueModified: win.saveConfig({ remindHours: value })
                            Tip { visible: parent.hovered; text: "Hours before the app stops opening" }
                        }
                        Label { text: "hours" }
                    }
                    RowLayout {
                        Label { text: "Build"; Layout.fillWidth: true }
                        ComboBox {
                            model: ["release", "debug"]
                            currentIndex: win.cfg.configuration === "debug" ? 1 : 0
                            onActivated: win.saveConfig({ configuration: currentText })
                            Tip { visible: parent.hovered; text: "Release is faster on the phone; debug builds quicker" }
                        }
                    }
                }
                Item { Layout.preferredHeight: 8 }
            }
        }
    }

    Platform.FolderDialog {
        id: folderDialog
        title: "Choose the xtool project"
        onAccepted: {
            const f = decodeURIComponent(folder.toString().replace(/^file:\/\//, ""))
            win.saveConfig({ project: f })
        }
    }

    Popup {
        id: helpPopup
        anchors.centerIn: Overlay.overlay
        width: Math.min(win.width - 40, 460)
        modal: true
        padding: 18
        background: Rectangle { radius: 12; color: pal.window; border.color: win.cardColor; border.width: 1 }
        contentItem: ColumnLayout {
            spacing: 10
            Label { text: "How graft works"; font.pixelSize: 16; font.weight: Font.DemiBold }
            Label {
                Layout.fillWidth: true
                wrapMode: Text.WordWrap
                textFormat: Text.StyledText
                text: "A free Apple ID signs apps for <b>7 days</b>; after that the app won't open until it's installed again.<br><br>"
                    + "graft watches for your iPhone on USB. When it's plugged in and " + win.appName + " was installed more than "
                    + (win.cfg.refreshAfterHours || 20) + " hours ago, or the project has changed, graft builds it with xtool and installs it. "
                    + "While the phone stays plugged in, new changes are installed too.<br><br>"
                    + "If the phone hasn't been plugged in and the app is about to expire, graft reminds you.<br><br>"
                    + "Now and then Apple asks for your password again: graft tells you, and <b>Sign In to Apple…</b> opens a terminal to do it.<br><br>"
                    + "Closing the window keeps graft running in the tray."
            }
            Button { text: "Close"; Layout.alignment: Qt.AlignRight; onClicked: helpPopup.close() }
        }
    }
}
