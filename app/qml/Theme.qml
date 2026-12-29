import QtQuick

QtObject {
    property bool dark: false

    readonly property color bg: dark ? "#0e1216" : "#fbfcfd"
    readonly property color sidebar: dark ? "#0b0f13" : "#f5f7fa"
    readonly property color card: dark ? "#151b21" : "#ffffff"
    readonly property color cardAlt: dark ? "#10161c" : "#f3f5f8"
    readonly property color line: dark ? "#242e38" : "#e2e7ee"
    readonly property color fg: dark ? "#e8edf3" : "#14181d"
    readonly property color muted: dark ? "#9aa7b6" : "#5b6572"
    readonly property color accent: dark ? "#4bd6ab" : "#0b6b52"
    readonly property color accentFg: dark ? "#08130f" : "#ffffff"
    readonly property color accentSoft: dark ? "#10291f" : "#e3f1ec"
    readonly property color codeBg: dark ? "#10161c" : "#f3f5f8"
    readonly property color inputBg: dark ? "#0f151a" : "#ffffff"
    readonly property color hover: dark ? "#1a232b" : "#ebf0f4"
    readonly property color orange: "#e8772e"
    readonly property color okText: dark ? "#5be0b5" : "#0b6b52"
    readonly property color okBg: dark ? "#122b22" : "#e0f2eb"
    readonly property color badText: dark ? "#ff9b8f" : "#a52f25"
    readonly property color badBg: dark ? "#331a18" : "#fbe6e3"
    readonly property color warnText: dark ? "#f0bc6e" : "#8a5210"
    readonly property color warnBg: dark ? "#33240f" : "#fff1d9"
    readonly property color infoText: dark ? "#8cc5ff" : "#1d5b96"
    readonly property color infoBg: dark ? "#132535" : "#e5f1fb"

    readonly property string fontMono: "DejaVu Sans Mono"
    readonly property int radius: 12
}
