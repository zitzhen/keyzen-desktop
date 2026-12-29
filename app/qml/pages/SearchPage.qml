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
    function classifyHint(value) {
        var c = classify(value)
        if (c.kind === "fpr") return "Full fingerprint · " + c.query.length + " hex digits · looked up directly"
        if (c.kind === "keyid") return "Long key ID · 16 hex digits · looked up directly"
        if (c.kind === "email") return "Email address · searches verified identities"
        if (c.kind === "text") return "Name or text · searches verified identities"
        return ""
    }
    function runSearch(value) {
        field.text = value
        backend.search(value)
    }
    function historyItems() {
        try {
            var list = JSON.parse(backend.history_json)
            return list.slice(0, 6)
        } catch (e) { return [] }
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
                text: "Search keys"
                color: page.theme.fg
                font.pixelSize: 28
                font.weight: Font.Bold
            }
            Text {
                Layout.fillWidth: true
                text: "Look up a public key by fingerprint, key ID, verified name, or verified email address on " + backend.server_host + "."
                color: page.theme.muted
                font.pixelSize: 14
                wrapMode: Text.Wrap
                lineHeight: 1.25
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.topMargin: 4
                Layout.preferredHeight: searchBody.implicitHeight + 36
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line

                ColumnLayout {
                    id: searchBody
                    x: 20
                    y: 18
                    width: parent.width - 40
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        TextField {
                            id: field
                            Layout.fillWidth: true
                            implicitHeight: 42
                            placeholderText: "Fingerprint, key ID, name, or email address"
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
                                border.color: field.activeFocus ? page.theme.accent : page.theme.line
                            }
                            onAccepted: backend.search(text)
                        }
                        PillButton {
                            theme: page.theme
                            text: backend.search_busy ? "Searching…" : "Search"
                            icon: "search"
                            variant: "primary"
                            implicitHeight: 42
                            enabled: !backend.search_busy && field.text.trim().length > 0
                            onClicked: backend.search(field.text)
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        visible: text.length > 0
                        text: page.classifyHint(field.text)
                        color: page.theme.muted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        visible: page.historyItems().length > 0
                        spacing: 8
                        Text {
                            text: "Recent"
                            color: page.theme.muted
                            font.pixelSize: 12
                        }
                        Repeater {
                            model: page.historyItems()
                            Rectangle {
                                implicitWidth: historyLabel.implicitWidth + 18
                                implicitHeight: 24
                                radius: 12
                                color: historyMouse.containsMouse ? page.theme.hover : page.theme.cardAlt
                                border.width: 1
                                border.color: page.theme.line
                                Text {
                                    id: historyLabel
                                    anchors.centerIn: parent
                                    text: modelData.length > 26 ? modelData.slice(0, 24) + "…" : modelData
                                    color: page.theme.muted
                                    font.pixelSize: 12
                                }
                                MouseArea {
                                    id: historyMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: page.runSearch(modelData)
                                }
                            }
                        }
                        Item { Layout.fillWidth: true }
                    }
                }
            }

            Notice {
                Layout.fillWidth: true
                theme: page.theme
                kind: "warn"
                text: backend.search_warning
            }

            Text {
                Layout.fillWidth: true
                visible: backend.search_summary.length > 0
                text: backend.search_summary
                color: page.theme.muted
                font.pixelSize: 13
                wrapMode: Text.Wrap
            }

            Notice {
                Layout.fillWidth: true
                theme: page.theme
                kind: "bad"
                text: backend.search_message
            }

            Rectangle {
                Layout.fillWidth: true
                visible: backend.search_state === "empty"
                Layout.preferredHeight: emptyColumn.implicitHeight + 44
                radius: 14
                color: page.theme.card
                border.width: 1
                border.color: page.theme.line
                ColumnLayout {
                    id: emptyColumn
                    x: 24
                    y: 22
                    width: parent.width - 48
                    spacing: 8
                    Text {
                        Layout.fillWidth: true
                        text: backend.search_empty_title
                        color: page.theme.fg
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: backend.search_empty_body
                        color: page.theme.muted
                        font.pixelSize: 13
                        wrapMode: Text.Wrap
                        lineHeight: 1.3
                    }
                }
            }

            Repeater {
                model: {
                    try { return JSON.parse(backend.search_results_json) } catch (e) { return [] }
                }
                KeyCard {
                    Layout.fillWidth: true
                    theme: page.theme
                    backend: page.backend
                    keyData: modelData
                }
            }

            Notice {
                Layout.fillWidth: true
                theme: page.theme
                kind: backend.download_kind
                text: backend.download_message
            }
        }
    }
}
