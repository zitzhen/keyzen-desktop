import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"

Item {
    id: page
    property var theme
    property var backend

    function classify(value) {
        try { return JSON.parse(backend.classify(value)) } catch (e) { return ({ kind: "empty", query: "" }) }
    }
    function runCheck(value) {
        checkField.text = value
        backend.check_address(value)
    }
    function fprValid(value) { return classify(value).kind === "fpr" }
    function emailValid(value) { return classify(value).kind === "email" }
    function resendHint() {
        var f = fprField.text.trim()
        var e = mailField.text.trim()
        if (f.length === 0 && e.length === 0) return "Enter both values to enable the button."
        if (classify(f).kind !== "fpr") return "The fingerprint must be 40 or 64 hex digits (v4 or v6 keys)."
        if (classify(e).kind !== "email") return "Enter the full email address as it appears on the key."
        return "Fingerprint and email look valid."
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
                text: "Verify address"
                color: page.theme.fg
                font.pixelSize: 28
                font.weight: Font.Bold
            }
            Text {
                Layout.fillWidth: true
                text: "Check whether a key is published for an address on " + backend.server_host + ", and resend the confirmation email that makes an address searchable."
                color: page.theme.muted
                font.pixelSize: 14
                wrapMode: Text.Wrap
                lineHeight: 1.25
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: 4
                Layout.preferredHeight: checkBody.implicitHeight + 36
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line
                ColumnLayout {
                    id: checkBody
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 10
                    Text {
                        text: "Check an address"
                        color: page.theme.fg
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Address search only lists keys whose owner has confirmed the address. Enter an email address to see whether a verified key is published for it."
                        color: page.theme.muted
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        lineHeight: 1.25
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        TextField {
                            id: checkField
                            Layout.fillWidth: true
                            implicitHeight: 42
                            placeholderText: "name@example.com"
                            placeholderTextColor: page.theme.muted
                            color: page.theme.fg
                            selectionColor: page.theme.accent
                            selectedTextColor: page.theme.accentFg
                            font.pixelSize: 14
                            leftPadding: 14
                            rightPadding: 14
                            selectByMouse: true
                            background: Rectangle {
                                radius: 8
                                color: page.theme.inputBg
                                border.width: 1
                                border.color: checkField.activeFocus ? page.theme.accent : page.theme.line
                            }
                            onAccepted: if (text.trim().length > 0) backend.check_address(text)
                        }
                        PillButton {
                            theme: page.theme
                            text: backend.verify_busy ? "Checking…" : "Check address"
                            icon: "shield"
                            variant: "primary"
                            implicitHeight: 42
                            enabled: !backend.verify_busy && checkField.text.trim().length > 0
                            onClicked: backend.check_address(checkField.text)
                        }
                    }
                }
            }

            Text {
                Layout.fillWidth: true
                visible: backend.verify_summary.length > 0
                text: backend.verify_summary
                color: page.theme.muted
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }

            Notice {
                Layout.fillWidth: true
                theme: page.theme
                kind: "bad"
                text: backend.verify_message
            }

            Rectangle {
                Layout.fillWidth: true
                visible: backend.verify_state === "empty"
                Layout.preferredHeight: emptyCol.implicitHeight + 44
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line
                ColumnLayout {
                    id: emptyCol
                    x: 24
                    y: 22
                    width: parent.width - 48
                    spacing: 8
                    Text {
                        text: "No published key for that address"
                        color: page.theme.fg
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Keys appear in address search only after their owner confirms the address. Submit the key first, then open the confirmation link that its owner receives by email."
                        color: page.theme.muted
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        lineHeight: 1.3
                    }
                }
            }

            Repeater {
                model: {
                    try { return JSON.parse(backend.verify_results_json) } catch (e) { return [] }
                }
                KeyCard {
                    Layout.fillWidth: true
                    theme: page.theme
                    backend: page.backend
                    keyData: modelData
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: 6
                Layout.preferredHeight: resendBody.implicitHeight + 36
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line
                ColumnLayout {
                    id: resendBody
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 10
                    Text {
                        text: "Resend verification email"
                        color: page.theme.fg
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "If the first message never arrived, ask the keyserver to send the confirmation link again. Mail is sent only when the address is a user ID on the key."
                        color: page.theme.muted
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        lineHeight: 1.25
                    }
                    Text {
                        text: "Key fingerprint"
                        color: page.theme.fg
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    TextField {
                        id: fprField
                        Layout.fillWidth: true
                        implicitHeight: 40
                        placeholderText: "40 or 64 hex digits, 0x prefix optional"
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
                            border.color: fprField.activeFocus ? page.theme.accent : page.theme.line
                        }
                    }
                    Text {
                        text: "Email"
                        color: page.theme.fg
                        font.pixelSize: 13
                        font.weight: Font.Medium
                    }
                    TextField {
                        id: mailField
                        Layout.fillWidth: true
                        implicitHeight: 40
                        placeholderText: "name@example.com"
                        placeholderTextColor: page.theme.muted
                        color: page.theme.fg
                        selectionColor: page.theme.accent
                        selectedTextColor: page.theme.accentFg
                        font.pixelSize: 13
                        leftPadding: 12
                        rightPadding: 12
                        selectByMouse: true
                        background: Rectangle {
                            radius: 8
                            color: page.theme.inputBg
                            border.width: 1
                            border.color: mailField.activeFocus ? page.theme.accent : page.theme.line
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: page.resendHint()
                        color: page.theme.muted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        Item { Layout.fillWidth: true }
                        PillButton {
                            theme: page.theme
                            text: backend.resend_state === "sending" ? "Sending…" : "Resend verification email"
                            variant: "outline"
                            enabled: page.fprValid(fprField.text) && page.emailValid(mailField.text) && backend.resend_state !== "sending"
                            onClicked: backend.resend_verify(fprField.text, mailField.text)
                        }
                    }
                    Notice {
                        Layout.fillWidth: true
                        theme: page.theme
                        kind: backend.resend_kind
                        text: backend.resend_message
                    }
                }
            }
        }
    }
}
