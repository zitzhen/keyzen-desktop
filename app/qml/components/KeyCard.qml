import QtQuick
import QtQuick.Layouts

Rectangle {
    id: root
    property var theme
    property var backend
    property var keyData: ({})
    property string host: backend ? backend.server_host : ""

    readonly property var key: keyData || ({})
    readonly property string fpr: String(key.fpr || "").toUpperCase()
    readonly property bool verified: key.verified === true
    readonly property bool revoked: key.revoked === true
    readonly property bool expired: key.expired === true
    readonly property var uids: key.uids || []
    readonly property string command: "gpg --keyserver hkps://" + host + " --recv-keys 0x" + fpr
    readonly property string displayFpr: formatFingerprint(fpr)
    readonly property string metaLine: describeKey(key)
    readonly property bool downloading: backend && backend.download_state === "busy" && backend.download_fpr === fpr

    function formatFingerprint(value) {
        var clean = String(value || "").trim().toUpperCase()
        var out = []
        for (var i = 0; i < clean.length; i += 4) out.push(clean.substring(i, i + 4))
        return out.join(" ")
    }
    function formatDate(seconds) {
        if (!seconds || seconds <= 0) return ""
        var d = new Date(seconds * 1000)
        return d.toISOString().slice(0, 10)
    }
    function algoName(algo) {
        if (algo === 1 || algo === 2 || algo === 3) return "RSA"
        if (algo === 16 || algo === 20) return "ElGamal"
        if (algo === 17) return "DSA"
        if (algo === 18) return "ECDH"
        if (algo === 19) return "ECDSA"
        if (algo === 22) return "EdDSA"
        return "Algorithm " + algo
    }
    function copyCommand() {
        clip.text = command
        clip.selectAll()
        clip.copy()
        if (backend) backend.note_copied()
    }
    function describeKey(k) {
        var parts = []
        var name = algoName(k.algo)
        if (k.bits && k.bits > 0) name += ", " + k.bits + "-bit"
        parts.push(name)
        if (k.created && k.created > 0) parts.push("created " + formatDate(k.created))
        if (k.expires && k.expires > 0) parts.push((k.expired ? "expired " : "expires ") + formatDate(k.expires))
        return parts.join(" · ")
    }

    width: parent ? parent.width : 0
    implicitHeight: body.implicitHeight + 32
    height: implicitHeight
    radius: 14
    color: theme.card
    border.width: 1
    border.color: theme.line

    TextEdit {
        id: clip
        visible: false
    }

    ColumnLayout {
        id: body
        x: 20
        y: 16
        width: parent.width - 40
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            Text {
                Layout.fillWidth: true
                text: root.displayFpr
                color: root.theme.fg
                font.family: root.theme.fontMono
                font.pixelSize: 14
                font.weight: Font.Medium
                wrapMode: Text.Wrap
                textFormat: Text.PlainText
            }
            Row {
                spacing: 6
                Badge {
                    theme: root.theme
                    text: root.verified ? "Verified" : "Unverified"
                    tone: root.verified ? "ok" : "warn"
                }
                Badge {
                    theme: root.theme
                    text: "Revoked"
                    tone: "bad"
                    visible: root.revoked
                }
                Badge {
                    theme: root.theme
                    text: "Expired"
                    tone: "bad"
                    visible: root.expired
                }
            }
        }

        Text {
            Layout.fillWidth: true
            text: root.metaLine
            color: root.theme.muted
            font.pixelSize: 13
            wrapMode: Text.Wrap
            textFormat: Text.PlainText
        }

        ColumnLayout {
            Layout.fillWidth: true
            spacing: 6
            visible: root.verified && root.uids.length > 0
            Repeater {
                model: root.verified ? root.uids : []
                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Text {
                        Layout.fillWidth: true
                        text: modelData.uid || ""
                        color: root.theme.fg
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        textFormat: Text.PlainText
                    }
                    Badge {
                        theme: root.theme
                        text: "Revoked"
                        tone: "bad"
                        visible: modelData.revoked === true
                    }
                    Badge {
                        theme: root.theme
                        text: "Expired"
                        tone: "bad"
                        visible: modelData.expired === true && modelData.revoked !== true
                    }
                }
            }
        }

        Notice {
            Layout.fillWidth: true
            theme: root.theme
            kind: "warn"
            visible: !root.verified
            text: root.verified ? "" : "No address on this key has been confirmed by its owner. Its user IDs are not shown, and you should not rely on any identity the key claims until you have checked the fingerprint with its owner."
        }

        Rectangle {
            Layout.fillWidth: true
            implicitHeight: 40
            radius: 8
            color: root.theme.codeBg
            border.width: 1
            border.color: root.theme.line
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 6
                spacing: 8
                Text {
                    Layout.fillWidth: true
                    text: root.command
                    color: root.theme.fg
                    font.family: root.theme.fontMono
                    font.pixelSize: 12
                    wrapMode: Text.WrapAnywhere
                    textFormat: Text.PlainText
                }
                PillButton {
                    theme: root.theme
                    text: "Copy"
                    icon: "copy"
                    variant: "ghost"
                    implicitHeight: 28
                    onClicked: root.copyCommand()
                }
            }
        }

        RowLayout {
            Layout.fillWidth: true
            Item { Layout.fillWidth: true }
            PillButton {
                theme: root.theme
                text: root.downloading ? "Downloading…" : (root.backend && root.backend.export_format === "binary" ? "Download .gpg" : "Download .asc")
                icon: "download"
                enabled: root.verified && !root.downloading
                tooltip: root.verified ? "" : "A key without a confirmed address cannot be downloaded by fingerprint. Verify an address on the key first."
                onClicked: {
                    if (root.backend) root.backend.download_key(root.fpr)
                }
            }
        }
    }
}
