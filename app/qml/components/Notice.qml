import QtQuick

Rectangle {
    id: notice
    property var theme
    property string text: ""
    property string kind: "ok" // ok | bad | warn | info
    visible: text.length > 0
    implicitHeight: visible ? Math.ceil(label.implicitHeight) + 20 : 0
    radius: 8
    color: {
        if (!theme) return "transparent"
        if (kind === "bad") return theme.badBg
        if (kind === "warn") return theme.warnBg
        if (kind === "info") return theme.infoBg
        return theme.okBg
    }
    Text {
        id: label
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.verticalCenter: parent.verticalCenter
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        text: notice.text
        wrapMode: Text.Wrap
        font.pixelSize: 13
        lineHeight: 1.25
        color: {
            if (!notice.theme) return "#14181d"
            if (notice.kind === "bad") return notice.theme.badText
            if (notice.kind === "warn") return notice.theme.warnText
            if (notice.kind === "info") return notice.theme.infoText
            return notice.theme.okText
        }
    }
}
