import QtQuick

Rectangle {
    id: badge
    property string text: ""
    property string tone: "ok"
    property var theme
    visible: text.length > 0
    implicitWidth: label.implicitWidth + 18
    implicitHeight: 22
    radius: 11
    color: {
        if (!theme) return "transparent"
        if (tone === "bad") return theme.badBg
        if (tone === "warn") return theme.warnBg
        if (tone === "neutral") return theme.cardAlt
        if (tone === "info") return theme.infoBg
        return theme.okBg
    }
    Text {
        id: label
        anchors.centerIn: parent
        text: badge.text
        font.pixelSize: 11
        font.weight: Font.DemiBold
        color: {
            if (!badge.theme) return "#14181d"
            if (badge.tone === "bad") return badge.theme.badText
            if (badge.tone === "warn") return badge.theme.warnText
            if (badge.tone === "neutral") return badge.theme.muted
            if (badge.tone === "info") return badge.theme.infoText
            return badge.theme.okText
        }
    }
}
