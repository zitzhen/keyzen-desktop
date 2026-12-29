import QtQuick

Canvas {
    id: mark
    property color ringColor: "#2b3138"
    property color accentColor: "#e8772e"
    property int size: 38
    width: size
    height: size
    antialiasing: true

    onSizeChanged: requestPaint()
    onRingColorChanged: requestPaint()
    onAccentColorChanged: requestPaint()

    onPaint: {
        var ctx = getContext("2d")
        ctx.clearRect(0, 0, width, height)
        var cx = width / 2
        var cy = height / 2
        var r = width * 0.34
        ctx.lineWidth = Math.max(2, width * 0.085)
        ctx.strokeStyle = ringColor
        ctx.beginPath()
        ctx.arc(cx, cy, r, 0, Math.PI * 2)
        ctx.stroke()
        ctx.beginPath()
        ctx.moveTo(cx - r * 0.55, cy)
        ctx.lineTo(cx + r * 1.9, cy)
        ctx.moveTo(cx + r * 1.15, cy)
        ctx.lineTo(cx + r * 1.15, cy + r * 0.42)
        ctx.moveTo(cx + r * 1.55, cy)
        ctx.lineTo(cx + r * 1.55, cy + r * 0.32)
        ctx.stroke()
        ctx.fillStyle = accentColor
        var nodes = [[cx - r, cy], [cx, cy - r], [cx + r * 0.72, cy - r * 0.7], [cx - r * 0.3, cy + r]]
        for (var i = 0; i < nodes.length; ++i) {
            ctx.beginPath()
            ctx.arc(nodes[i][0], nodes[i][1], Math.max(1.6, width * 0.045), 0, Math.PI * 2)
            ctx.fill()
        }
    }
}
