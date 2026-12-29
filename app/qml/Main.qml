import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import "components"
import "pages"

Window {
    id: window
    visible: true
    width: kzBackend.window_width
    height: kzBackend.window_height
    minimumWidth: 980
    minimumHeight: 660
    title: "Keyzen Desktop"
    color: theme.bg

    property var navItems: [
        { id: "search", label: "Search keys", icon: "search" },
        { id: "verify", label: "Verify address", icon: "shield" },
        { id: "submit", label: "Submit key", icon: "upload" },
        { id: "settings", label: "Settings", icon: "sliders" }
    ]
    property var recentItems: {
        try { return JSON.parse(kzBackend.history_json).slice(0, 6) } catch (e) { return [] }
    }
    function shortDetail(detail) {
        var prefix = kzBackend.server_host + " · "
        if (detail && detail.indexOf(prefix) === 0) return detail.slice(prefix.length)
        return detail
    }
    property string serverPillText: {
        if (kzBackend.server_state === "online") return "Online · " + shortDetail(kzBackend.server_detail)
        if (kzBackend.server_state === "offline") return "Offline · " + shortDetail(kzBackend.server_detail)
        return "Checking…"
    }
    property color serverDotColor: {
        if (kzBackend.server_state === "online") return "#3fc79a"
        if (kzBackend.server_state === "offline") return "#e06556"
        return theme.muted
    }

    Theme {
        id: theme
        dark: kzBackend.dark
    }

    function capture(path) {
        console.log("Capturing screenshot to " + path)
        window.contentItem.grabToImage(function(result) {
            var target = path.indexOf("file://") === 0 ? path : "file://" + path
            var ok = result.saveToFile(target)
            console.log("Screenshot saved: " + ok)
            quitTimer.start()
        })
    }

    Timer {
        id: screenshotTimer
        interval: kzBackend.screenshot_delay_ms
        repeat: false
        onTriggered: window.capture(kzBackend.screenshot_path)
    }

    Timer {
        id: quitTimer
        interval: 250
        repeat: false
        onTriggered: Qt.quit()
    }

    FileDialog {
        id: saveDialog
        title: "Save public key"
        fileMode: FileDialog.SaveFile
        nameFilters: kzBackend.export_format === "binary" ? ["OpenPGP binary keys (*.gpg)", "All files (*)"] : ["ASCII-armored keys (*.asc)", "All files (*)"]
        onAccepted: kzBackend.save_downloaded(selectedFile.toString())
        onRejected: kzBackend.cancel_download()
    }

    Connections {
        target: kzBackend
        function onDownload_changed() {
            if (kzBackend.download_state === "ready") saveDialog.open()
        }
    }

    Component.onCompleted: {
        if (kzBackend.startup_query.length > 0) {
            searchPage.runSearch(kzBackend.startup_query)
        }
        if (kzBackend.startup_verify_email.length > 0) {
            verifyPage.runCheck(kzBackend.startup_verify_email)
        }
        if (kzBackend.submit_text.length > 0) {
            submitPage.setText(kzBackend.submit_text)
        }
        kzBackend.probe_server()
        if (kzBackend.screenshot_path.length > 0) {
            screenshotTimer.start()
        }
    }

    Row {
        anchors.fill: parent

        // Sidebar
        Rectangle {
            width: 252
            height: parent.height
            color: theme.sidebar
            border.width: 0

            Rectangle {
                anchors.right: parent.right
                width: 1
                height: parent.height
                color: theme.line
            }

            ColumnLayout {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.leftMargin: 18
                anchors.rightMargin: 18
                anchors.topMargin: 22
                anchors.bottomMargin: 18
                spacing: 6

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10
                    BrandMark {
                        size: 34
                        ringColor: theme.dark ? "#dfe6ee" : "#2b3138"
                        accentColor: theme.orange
                    }
                    ColumnLayout {
                        spacing: 0
                        Text {
                            text: "KEYZEN"
                            color: theme.fg
                            font.pixelSize: 17
                            font.weight: Font.Black
                            font.letterSpacing: 1.2
                        }
                        Text {
                            text: "OPENPGP KEYSERVER"
                            color: theme.muted
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                            font.letterSpacing: 1.1
                        }
                    }
                    Item { Layout.fillWidth: true }
                }

                Item { Layout.preferredHeight: 14 }

                Text {
                    text: "WORKSPACE"
                    color: theme.muted
                    font.pixelSize: 10
                    font.weight: Font.Bold
                    font.letterSpacing: 1.3
                    Layout.leftMargin: 4
                }

                Repeater {
                    model: window.navItems
                    Rectangle {
                        id: navRow
                        Layout.fillWidth: true
                        implicitHeight: 40
                        radius: 8
                        color: kzBackend.page === modelData.id ? theme.accentSoft : (navMouse.containsMouse ? theme.hover : "transparent")

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 10
                            spacing: 10
                            AppIcon {
                                name: modelData.icon
                                size: 16
                                color: kzBackend.page === modelData.id ? theme.accent : theme.muted
                            }
                            Text {
                                Layout.fillWidth: true
                                text: modelData.label
                                color: kzBackend.page === modelData.id ? theme.accent : theme.fg
                                font.pixelSize: 14
                                font.weight: kzBackend.page === modelData.id ? Font.DemiBold : Font.Normal
                            }
                        }
                        MouseArea {
                            id: navMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: kzBackend.select_page(modelData.id)
                        }
                    }
                }

                Item { Layout.preferredHeight: 16 }

                Text {
                    text: "RECENT SEARCHES"
                    color: theme.muted
                    font.pixelSize: 10
                    font.weight: Font.Bold
                    font.letterSpacing: 1.3
                    Layout.leftMargin: 4
                }

                Repeater {
                    model: window.recentItems
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 30
                        radius: 6
                        color: recentMouse.containsMouse ? theme.hover : "transparent"
                        Text {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.verticalCenter: parent.verticalCenter
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            text: modelData.length > 30 ? modelData.slice(0, 28) + "…" : modelData
                            color: theme.muted
                            font.pixelSize: 12
                            elide: Text.ElideRight
                        }
                        MouseArea {
                            id: recentMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                kzBackend.select_page("search")
                                searchPage.runSearch(modelData)
                            }
                        }
                    }
                }
                Text {
                    visible: window.recentItems.length === 0
                    text: "No recent searches yet."
                    color: theme.muted
                    font.pixelSize: 12
                    Layout.leftMargin: 10
                }

                Item { Layout.fillHeight: true }

                Rectangle {
                    id: serverPill
                    Layout.fillWidth: true
                    implicitHeight: 54
                    radius: 10
                    color: pillMouse.containsMouse ? theme.hover : "transparent"
                    border.width: 1
                    border.color: theme.line

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 12
                        anchors.rightMargin: 10
                        spacing: 9
                        Rectangle {
                            width: 8
                            height: 8
                            radius: 4
                            color: window.serverDotColor
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 1
                            Text {
                                Layout.fillWidth: true
                                text: kzBackend.server_host
                                color: theme.fg
                                font.pixelSize: 12
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                            }
                            Text {
                                Layout.fillWidth: true
                                text: window.serverPillText
                                color: theme.muted
                                font.pixelSize: 11
                                elide: Text.ElideRight
                            }
                        }
                    }
                    MouseArea {
                        id: pillMouse
                        anchors.fill: parent
                        hoverEnabled: true
                        cursorShape: Qt.PointingHandCursor
                        onClicked: kzBackend.select_page("settings")
                    }
                }

                Text {
                    Layout.topMargin: 4
                    Layout.leftMargin: 2
                    text: "Keyzen Desktop 0.1.0 · MIT"
                    color: theme.muted
                    font.pixelSize: 11
                }
            }
        }

        // Content column
        Column {
            width: parent.width - 252
            height: parent.height

            Item {
                id: pageArea
                width: parent.width
                height: parent.height - 30
                clip: true

                Rectangle {
                    anchors.fill: parent
                    color: theme.bg
                }

                SearchPage {
                    id: searchPage
                    anchors.fill: parent
                    visible: kzBackend.page === "search"
                    theme: theme
                    backend: kzBackend
                }
                VerifyPage {
                    id: verifyPage
                    anchors.fill: parent
                    visible: kzBackend.page === "verify"
                    theme: theme
                    backend: kzBackend
                }
                SubmitPage {
                    id: submitPage
                    anchors.fill: parent
                    visible: kzBackend.page === "submit"
                    theme: theme
                    backend: kzBackend
                }
                SettingsPage {
                    id: settingsPage
                    anchors.fill: parent
                    visible: kzBackend.page === "settings"
                    theme: theme
                    backend: kzBackend
                }
            }

            Rectangle {
                width: parent.width
                height: 30
                color: theme.sidebar
                Rectangle {
                    anchors.top: parent.top
                    width: parent.width
                    height: 1
                    color: theme.line
                }
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 16
                    anchors.rightMargin: 16
                    spacing: 8
                    Rectangle {
                        width: 6
                        height: 6
                        radius: 3
                        color: theme.accent
                    }
                    Text {
                        Layout.fillWidth: true
                        text: kzBackend.status_text
                        color: theme.muted
                        font.pixelSize: 12
                        elide: Text.ElideRight
                    }
                    Text {
                        text: "Keyzen Desktop 0.1.0"
                        color: theme.muted
                        font.pixelSize: 11
                    }
                }
            }
        }
    }
}
