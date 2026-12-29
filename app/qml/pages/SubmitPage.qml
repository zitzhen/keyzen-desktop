import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "../components"
import QtQuick.Dialogs
import "../components"

Item {
    id: page
    property var theme
    property var backend

    readonly property var previewKeys: {
        try { return JSON.parse(backend.submit_preview_json) } catch (e) { return [] }
    }
    readonly property var successInfo: {
        try { return JSON.parse(backend.submit_success_json) } catch (e) { return ({}) }
    }
    readonly property string successFpr: String(successInfo.fpr || "").toUpperCase()
    readonly property string successCommand: "gpg --keyserver hkps://" + backend.server_host + " --recv-keys 0x" + successFpr

    function copyCommand() {
        clip.text = successCommand
        clip.selectAll()
        clip.copy()
        backend.note_copied()
    }
    function setText(value) {
        editor.text = value
        backend.inspect_submit(value)
    }
    function formatFingerprint(value) {
        var clean = String(value || "").trim().toUpperCase()
        var out = []
        for (var i = 0; i < clean.length; i += 4) out.push(clean.substring(i, i + 4))
        return out.join(" ")
    }
    function formatDate(seconds) {
        if (!seconds || seconds <= 0) return ""
        return new Date(seconds * 1000).toISOString().slice(0, 10)
    }
    function keyMeta(k) {
        var parts = []
        parts.push("v" + k.version)
        var algo = String(k.algoName || ("Algorithm " + k.algo))
        if (k.bits && k.bits > 0) algo += ", " + k.bits + "-bit"
        parts.push(algo)
        if (k.created && k.created > 0) parts.push("created " + formatDate(k.created))
        if (k.expires && k.expires > 0) parts.push((k.expired ? "expired " : "expires ") + formatDate(k.expires))
        else parts.push("expires never")
        parts.push(String(k.packets || 0) + " packets")
        parts.push(String(k.bytes || 0) + " bytes")
        var subs = Number(k.subkeys || 0)
        parts.push(String(subs) + (subs === 1 ? " subkey" : " subkeys"))
        return parts.join(" · ")
    }
    function canSubmit() {
        return backend.submit_valid && !backend.submit_busy
    }

    TextEdit {
        id: clip
        visible: false
    }

    FileDialog {
        id: openDialog
        title: "Open public key"
        nameFilters: ["OpenPGP keys (*.asc *.gpg *.pgp *.key)", "All files (*)"]
        onAccepted: {
            var text = backend.load_submit_file(selectedFile.toString())
            if (text.length > 0) editor.text = text
        }
    }

    Timer {
        id: debounce
        interval: 350
        repeat: false
        onTriggered: backend.inspect_submit(editor.text)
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
            y: 26
            spacing: 14

            Text {
                Layout.fillWidth: true
                text: "Submit key"
                color: page.theme.fg
                font.pixelSize: 28
                font.weight: Font.Bold
            }
            Text {
                Layout.fillWidth: true
                text: "Publish a public key on " + backend.server_host + ". The key is checked on this computer before anything is uploaded, and each address on it must be confirmed by email before it appears in address search."
                color: page.theme.muted
                font.pixelSize: 14
                wrapMode: Text.Wrap
                lineHeight: 1.25
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: 4
                Layout.preferredHeight: keyBody.implicitHeight + 36
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line

                ColumnLayout {
                    id: keyBody
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            text: "Public key"
                            color: page.theme.fg
                            font.pixelSize: 16
                            font.weight: Font.DemiBold
                        }
                        PillButton {
                            theme: page.theme
                            text: "Open file…"
                            icon: "file"
                            variant: "outline"
                            implicitHeight: 34
                            onClicked: openDialog.open()
                        }
                        PillButton {
                            theme: page.theme
                            text: "Clear"
                            variant: "ghost"
                            implicitHeight: 34
                            onClicked: {
                                editor.text = ""
                                backend.clear_submit()
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 178
                        radius: 8
                        color: page.theme.inputBg
                        border.width: 1
                        border.color: editor.activeFocus ? page.theme.accent : page.theme.line

                        ScrollView {
                            anchors.fill: parent
                            anchors.margins: 1
                            clip: true
                            TextArea {
                                id: editor
                                width: parent.width
                                placeholderText: "-----BEGIN PGP PUBLIC KEY BLOCK-----\n\n...paste the armored public key here...\n-----END PGP PUBLIC KEY BLOCK-----"
                                placeholderTextColor: page.theme.muted
                                color: page.theme.fg
                                selectionColor: page.theme.accent
                                selectedTextColor: page.theme.accentFg
                                font.family: page.theme.fontMono
                                font.pixelSize: 13
                                leftPadding: 12
                                rightPadding: 12
                                topPadding: 10
                                bottomPadding: 10
                                wrapMode: TextEdit.WrapAnywhere
                                selectByMouse: true
                                background: Rectangle { color: "transparent" }
                                onTextChanged: debounce.restart()
                            }
                        }
                    }

                    Notice {
                        Layout.fillWidth: true
                        theme: page.theme
                        kind: backend.submit_notice_kind
                        text: backend.submit_notice
                    }

                    Repeater {
                        model: page.previewKeys
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: previewCol.implicitHeight + 28
                            radius: 10
                            color: page.theme.cardAlt
                            border.width: 1
                            border.color: page.theme.line

                            ColumnLayout {
                                id: previewCol
                                x: 16
                                y: 14
                                width: parent.width - 32
                                spacing: 8

                                RowLayout {
                                    Layout.fillWidth: true
                                    Text {
                                        Layout.fillWidth: true
                                        text: "Key " + (index + 1) + " of " + page.previewKeys.length
                                        color: page.theme.muted
                                        font.pixelSize: 12
                                        font.weight: Font.DemiBold
                                    }
                                    Badge {
                                        theme: page.theme
                                        text: "Revoked"
                                        tone: "bad"
                                        visible: modelData.revoked === true
                                    }
                                    Badge {
                                        theme: page.theme
                                        text: "Public key"
                                        tone: "ok"
                                    }
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: page.formatFingerprint(modelData.fpr)
                                    color: page.theme.fg
                                    font.family: page.theme.fontMono
                                    font.pixelSize: 14
                                    font.weight: Font.Medium
                                    wrapMode: Text.Wrap
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: page.keyMeta(modelData)
                                    color: page.theme.muted
                                    font.pixelSize: 13
                                    wrapMode: Text.Wrap
                                }
                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 4
                                    visible: (modelData.uids || []).length > 0
                                    Repeater {
                                        model: modelData.uids || []
                                        Text {
                                            Layout.fillWidth: true
                                            text: "User ID: " + (modelData.uid || "")
                                            color: page.theme.fg
                                            font.pixelSize: 13
                                            wrapMode: Text.Wrap
                                        }
                                    }
                                }
                                Text {
                                    Layout.fillWidth: true
                                    visible: (modelData.uids || []).length === 0
                                    text: "No user IDs on this key."
                                    color: page.theme.muted
                                    font.pixelSize: 13
                                }
                            }
                        }
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 2
                        columnSpacing: 16
                        rowSpacing: 6

                        Text {
                            Layout.fillWidth: true
                            text: "Turnstile token (optional)"
                            color: page.theme.fg
                            font.pixelSize: 13
                            font.weight: Font.Medium
                        }
                        Text {
                            Layout.fillWidth: true
                            text: "Operator token (optional)"
                            color: page.theme.fg
                            font.pixelSize: 13
                            font.weight: Font.Medium
                        }
                        TextField {
                            id: turnstileField
                            Layout.fillWidth: true
                            implicitHeight: 40
                            placeholderText: "cf-turnstile-response token"
                            placeholderTextColor: page.theme.muted
                            color: page.theme.fg
                            selectionColor: page.theme.accent
                            selectedTextColor: page.theme.accentFg
                            font.family: page.theme.fontMono
                            font.pixelSize: 12
                            leftPadding: 10
                            rightPadding: 10
                            selectByMouse: true
                            background: Rectangle {
                                radius: 8
                                color: page.theme.inputBg
                                border.width: 1
                                border.color: turnstileField.activeFocus ? page.theme.accent : page.theme.line
                            }
                        }
                        TextField {
                            id: bearerField
                            Layout.fillWidth: true
                            implicitHeight: 40
                            placeholderText: "Bearer token"
                            placeholderTextColor: page.theme.muted
                            color: page.theme.fg
                            selectionColor: page.theme.accent
                            selectedTextColor: page.theme.accentFg
                            font.family: page.theme.fontMono
                            font.pixelSize: 12
                            leftPadding: 10
                            rightPadding: 10
                            selectByMouse: true
                            echoMode: TextInput.Password
                            background: Rectangle {
                                radius: 8
                                color: page.theme.inputBg
                                border.width: 1
                                border.color: bearerField.activeFocus ? page.theme.accent : page.theme.line
                            }
                        }
                        Text {
                            Layout.fillWidth: true
                            text: "Only needed if you already hold a token from another client. Cloudflare's challenge cannot be shown inside this app; without a token or operator token, use the web submit page."
                            color: page.theme.muted
                            font.pixelSize: 12
                            wrapMode: Text.Wrap
                            lineHeight: 1.2
                        }
                        Text {
                            Layout.fillWidth: true
                            text: "An operator token from the server's configuration skips the challenge. It is used once for this submission and never stored."
                            color: page.theme.muted
                            font.pixelSize: 12
                            wrapMode: Text.Wrap
                            lineHeight: 1.2
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.topMargin: 4
                        PillButton {
                            theme: page.theme
                            text: "Open web submit page"
                            icon: "external"
                            variant: "outline"
                            implicitHeight: 38
                            onClicked: Qt.openUrlExternally(backend.server_url.replace(/\/$/, "") + "/submit/")
                        }
                        Item { Layout.fillWidth: true }
                        PillButton {
                            theme: page.theme
                            text: backend.submit_busy ? "Submitting…" : "Submit public key"
                            icon: "upload"
                            variant: "primary"
                            implicitHeight: 38
                            enabled: page.canSubmit()
                            onClicked: backend.submit_key(editor.text, turnstileField.text, bearerField.text)
                        }
                    }
                }
            }

            Notice {
                Layout.fillWidth: true
                theme: page.theme
                kind: "bad"
                visible: !backend.submit_busy && backend.submit_result_message.length > 0 && !backend.submit_result_ok
                text: backend.submit_result_message
            }

            Rectangle {
                Layout.fillWidth: true
                visible: backend.submit_result_ok && page.successFpr.length > 0
                Layout.preferredHeight: successCol.implicitHeight + 40
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line

                ColumnLayout {
                    id: successCol
                    x: 22
                    y: 20
                    width: parent.width - 44
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        Text {
                            Layout.fillWidth: true
                            text: "Key submitted"
                            color: page.theme.fg
                            font.pixelSize: 18
                            font.weight: Font.Bold
                        }
                        Badge {
                            theme: page.theme
                            text: "Published"
                            tone: "ok"
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: backend.submit_result_message
                        color: page.theme.muted
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        lineHeight: 1.25
                    }
                    Text {
                        text: "Fingerprint"
                        color: page.theme.muted
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: page.formatFingerprint(page.successFpr)
                        color: page.theme.fg
                        font.family: page.theme.fontMono
                        font.pixelSize: 14
                        font.weight: Font.Medium
                        wrapMode: Text.Wrap
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 40
                        radius: 8
                        color: page.theme.codeBg
                        border.width: 1
                        border.color: page.theme.line
                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 6
                            spacing: 8
                            Text {
                                Layout.fillWidth: true
                                text: page.successCommand
                                color: page.theme.fg
                                font.family: page.theme.fontMono
                                font.pixelSize: 12
                                wrapMode: Text.WrapAnywhere
                            }
                            PillButton {
                                theme: page.theme
                                text: "Copy"
                                icon: "copy"
                                variant: "ghost"
                                implicitHeight: 28
                                onClicked: page.copyCommand()
                            }
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "The key is fetchable by fingerprint straight away. Address search starts working once each address on it is confirmed by email."
                        color: page.theme.muted
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        lineHeight: 1.25
                    }
                }
            }
        }
    }
}
