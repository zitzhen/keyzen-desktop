import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"

Item {
    id: page
    property var theme
    property var backend

    property string localTheme: backend.theme_mode
    property string localFormat: backend.export_format
    property int localTimeout: backend.timeout_seconds

    function syncFromBackend() {
        urlField.text = backend.server_url
        localTheme = backend.theme_mode
        localFormat = backend.export_format
        localTimeout = backend.timeout_seconds
    }
    function changeTimeout(delta) {
        var next = localTimeout + delta
        if (next < 3) next = 3
        if (next > 120) next = 120
        localTimeout = next
    }

    Component.onCompleted: syncFromBackend()

    Connections {
        target: page.backend
        function onSettings_changed() { page.syncFromBackend() }
    }

    Flickable {
        id: flick
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: column.height + 72
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        ColumnLayout {
            id: column
            width: Math.min(880, flick.width - 72)
            x: Math.max(36, (flick.width - width) / 2)
            y: 32
            spacing: 16

            Text {
                Layout.fillWidth: true
                text: "Settings"
                color: page.theme.fg
                font.pixelSize: 28
                font.weight: Font.Bold
            }
            Text {
                Layout.fillWidth: true
                text: "Choose which keyserver to use, how downloads are encoded, and how the app behaves on this computer."
                color: page.theme.muted
                font.pixelSize: 14
                wrapMode: Text.Wrap
                lineHeight: 1.25
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: 4
                Layout.preferredHeight: serverBody.implicitHeight + 36
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line

                ColumnLayout {
                    id: serverBody
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 10

                    Text {
                        text: "Keyserver"
                        color: page.theme.fg
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: "Server URL"
                        color: page.theme.fg
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        TextField {
                            id: urlField
                            Layout.fillWidth: true
                            implicitHeight: 40
                            placeholderText: "https://keyzen.zitzhen.cn"
                            placeholderTextColor: page.theme.muted
                            color: page.theme.fg
                            selectionColor: page.theme.accent
                            selectedTextColor: page.theme.accentFg
                            font.family: page.theme.fontMono
                            font.pixelSize: 13
                            leftPadding: 12
                            rightPadding: 12
                            selectByMouse: true
                            background: Rectangle {
                                radius: 8
                                color: page.theme.inputBg
                                border.width: 1
                                border.color: urlField.activeFocus ? page.theme.accent : page.theme.line
                            }
                            onAccepted: backend.test_connection(text)
                        }
                        PillButton {
                            theme: page.theme
                            text: backend.connection_state === "testing" ? "Testing…" : "Test connection"
                            variant: "outline"
                            implicitHeight: 40
                            enabled: backend.connection_state !== "testing" && urlField.text.trim().length > 0
                            onClicked: backend.test_connection(urlField.text)
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "The client speaks HKP, VKS, and WKD to this origin. Default: https://keyzen.zitzhen.cn"
                        color: page.theme.muted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }
                    Notice {
                        Layout.fillWidth: true
                        theme: page.theme
                        kind: page.backend.connection_state === "ok" ? "ok" : (page.backend.connection_state === "fail" ? "bad" : "info")
                        text: page.backend.connection_message
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: appearanceBody.implicitHeight + 36
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line

                ColumnLayout {
                    id: appearanceBody
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 10

                    Text {
                        text: "Appearance"
                        color: page.theme.fg
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: "Theme"
                        color: page.theme.fg
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        PillButton {
                            Layout.fillWidth: true
                            theme: page.theme
                            variant: "segment"
                            text: "System"
                            selected: page.localTheme === "system"
                            onClicked: page.localTheme = "system"
                        }
                        PillButton {
                            Layout.fillWidth: true
                            theme: page.theme
                            variant: "segment"
                            text: "Light"
                            selected: page.localTheme === "light"
                            onClicked: page.localTheme = "light"
                        }
                        PillButton {
                            Layout.fillWidth: true
                            theme: page.theme
                            variant: "segment"
                            text: "Dark"
                            selected: page.localTheme === "dark"
                            onClicked: page.localTheme = "dark"
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "System follows the operating system's light or dark setting."
                        color: page.theme.muted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }
                    Text {
                        Layout.topMargin: 4
                        text: "Download format"
                        color: page.theme.fg
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 0
                        PillButton {
                            Layout.fillWidth: true
                            theme: page.theme
                            variant: "segment"
                            text: "Armored (.asc)"
                            selected: page.localFormat === "armored"
                            onClicked: page.localFormat = "armored"
                        }
                        PillButton {
                            Layout.fillWidth: true
                            theme: page.theme
                            variant: "segment"
                            text: "Binary (.gpg)"
                            selected: page.localFormat === "binary"
                            onClicked: page.localFormat = "binary"
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Armored keys are text and safe to paste into email. Binary keys are what gpg stores internally."
                        color: page.theme.muted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: connBody.implicitHeight + 36
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line

                ColumnLayout {
                    id: connBody
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 10

                    Text {
                        text: "Connection"
                        color: page.theme.fg
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: "Request timeout"
                        color: page.theme.fg
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    RowLayout {
                        spacing: 10
                        PillButton {
                            theme: page.theme
                            text: "−"
                            variant: "outline"
                            implicitWidth: 38
                            enabled: page.localTimeout > 3
                            onClicked: page.changeTimeout(-5)
                        }
                        Text {
                            text: page.localTimeout + " seconds"
                            color: page.theme.fg
                            font.pixelSize: 14
                            font.weight: Font.Medium
                            Layout.minimumWidth: 96
                            horizontalAlignment: Text.AlignHCenter
                        }
                        PillButton {
                            theme: page.theme
                            text: "+"
                            variant: "outline"
                            implicitWidth: 38
                            enabled: page.localTimeout < 120
                            onClicked: page.changeTimeout(5)
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Applies to searches, key downloads, submissions, and address checks."
                        color: page.theme.muted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }
                }
            }

            Notice {
                Layout.fillWidth: true
                theme: page.theme
                kind: backend.settings_notice_kind
                text: backend.settings_notice
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                PillButton {
                    theme: page.theme
                    text: "Reset to defaults"
                    variant: "outline"
                    onClicked: backend.reset_settings()
                }
                Item { Layout.fillWidth: true }
                PillButton {
                    theme: page.theme
                    text: "Save settings"
                    icon: "check"
                    variant: "primary"
                    onClicked: backend.save_settings(urlField.text, page.localTheme, page.localFormat, page.localTimeout)
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: 4
                Layout.preferredHeight: aboutBody.implicitHeight + 36
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line

                ColumnLayout {
                    id: aboutBody
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 8

                    Text {
                        text: "About"
                        color: page.theme.fg
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: "Keyzen Desktop 0.1.0"
                        color: page.theme.fg
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "A native desktop client for the Keyzen OpenPGP keyserver. It speaks HKP, VKS, and WKD, checks every key on this computer before upload, and keeps its settings in a plain JSON file."
                        color: page.theme.muted
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        lineHeight: 1.25
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Core library 0.1.0 · " + "Qt 6" + " · MIT License · Keyzen is © 2026 ZIT小圳创科工作室."
                        color: page.theme.muted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }
                }
            }
        }
    }
}
