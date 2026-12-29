import QtQuick
import QtQuick.Controls

Rectangle {
    id: button
    property var theme
    property string text: ""
    property string variant: "outline" // primary | outline | ghost | segment
    property string icon: ""
    property string tooltip: ""
    property bool selected: false
    signal clicked()

    implicitHeight: 38
    implicitWidth: row.implicitWidth + 28
    radius: 8
    opacity: enabled ? 1.0 : 0.5
    border.width: variant === "primary" || variant === "ghost" ? 0 : 1
    border.color: selected && theme ? theme.accent : (theme ? theme.line : "#e2e7ee")
    color: {
        if (!theme) return "#ffffff"
        if (variant === "primary") return theme.accent
        if (variant === "ghost") return "transparent"
        if (variant === "segment" && selected) return theme.accentSoft
        return mouse.containsMouse ? theme.hover : theme.card
    }

    Behavior on color { ColorAnimation { duration: 90 } }

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 7
        visible: button.icon.length > 0 || button.text.length > 0
        AppIcon {
            visible: button.icon.length > 0
            name: button.icon
            size: 15
            y: 1
            color: {
                if (!button.theme) return "#14181d"
                if (button.variant === "primary") return button.theme.accentFg
                if (button.variant === "ghost") return button.theme.accent
                if (button.selected) return button.theme.accent
                return button.theme.fg
            }
        }
        Text {
            text: button.text
            font.pixelSize: 13
            font.weight: button.variant === "primary" || button.selected ? Font.DemiBold : Font.Medium
            color: {
                if (!button.theme) return "#14181d"
                if (button.variant === "primary") return button.theme.accentFg
                if (button.variant === "ghost") return button.theme.accent
                if (button.selected) return button.theme.accent
                return button.theme.fg
            }
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: button.enabled ? Qt.PointingHandCursor : Qt.ArrowCursor
        enabled: button.enabled
        onClicked: button.clicked()
    }

    ToolTip.visible: mouse.containsMouse && tooltip.length > 0
    ToolTip.text: tooltip
    ToolTip.delay: 500
}
