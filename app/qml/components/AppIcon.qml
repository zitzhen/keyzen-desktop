import QtQuick

Canvas {
    id: icon
    property string name: "search"
    property color color: "#14181d"
    property int size: 16
    width: size
    height: size
    antialiasing: true

    onNameChanged: requestPaint()
    onColorChanged: requestPaint()
    onSizeChanged: requestPaint()

    onPaint: {
        var ctx = getContext("2d")
        ctx.clearRect(0, 0, width, height)
        var s = width
        ctx.strokeStyle = color
        ctx.fillStyle = color
        ctx.lineWidth = Math.max(1.4, s * 0.095)
        ctx.lineCap = "round"
        ctx.lineJoin = "round"
        var k = s / 16.0
        ctx.save()
        ctx.scale(k, k)
        if (name === "search") {
            ctx.beginPath()
            ctx.arc(7, 7, 4.2, 0, Math.PI * 2)
            ctx.stroke()
            ctx.beginPath()
            ctx.moveTo(10.2, 10.2)
            ctx.lineTo(14, 14)
            ctx.stroke()
        } else if (name === "shield") {
            ctx.beginPath()
            ctx.moveTo(8, 1.8)
            ctx.lineTo(13.5, 3.8)
            ctx.lineTo(13.5, 8)
            ctx.quadraticCurveTo(13.2, 12.2, 8, 14.4)
            ctx.quadraticCurveTo(2.8, 12.2, 2.5, 8)
            ctx.lineTo(2.5, 3.8)
            ctx.closePath()
            ctx.stroke()
            ctx.beginPath()
            ctx.moveTo(5.4, 8.1)
            ctx.lineTo(7.3, 10)
            ctx.lineTo(10.8, 6)
            ctx.stroke()
        } else if (name === "upload") {
            ctx.beginPath()
            ctx.moveTo(8, 10.5)
            ctx.lineTo(8, 2.5)
            ctx.moveTo(4.8, 5.6)
            ctx.lineTo(8, 2.4)
            ctx.lineTo(11.2, 5.6)
            ctx.stroke()
            ctx.beginPath()
            ctx.moveTo(2.7, 10.5)
            ctx.lineTo(2.7, 13.2)
            ctx.lineTo(13.3, 13.2)
            ctx.lineTo(13.3, 10.5)
            ctx.stroke()
        } else if (name === "sliders") {
            var ys = [3.6, 8, 12.4]
            var xs = [5, 10.5, 6.8]
            for (var i = 0; i < 3; ++i) {
                ctx.beginPath()
                ctx.moveTo(2.5, ys[i])
                ctx.lineTo(13.5, ys[i])
                ctx.stroke()
                ctx.beginPath()
                ctx.arc(xs[i], ys[i], 1.7, 0, Math.PI * 2)
                ctx.fillStyle = color
                ctx.fill()
            }
        } else if (name === "copy") {
            ctx.strokeRect(5.5, 1.8, 8, 9)
            ctx.strokeRect(2.5, 5.4, 8, 8.8)
        } else if (name === "download") {
            ctx.beginPath()
            ctx.moveTo(8, 2.4)
            ctx.lineTo(8, 10.2)
            ctx.moveTo(4.8, 7.2)
            ctx.lineTo(8, 10.4)
            ctx.lineTo(11.2, 7.2)
            ctx.stroke()
            ctx.beginPath()
            ctx.moveTo(2.7, 10.6)
            ctx.lineTo(2.7, 13.2)
            ctx.lineTo(13.3, 13.2)
            ctx.lineTo(13.3, 10.6)
            ctx.stroke()
        } else if (name === "external") {
            ctx.strokeRect(2.5, 4.5, 8.5, 9)
            ctx.beginPath()
            ctx.moveTo(8, 2.5)
            ctx.lineTo(13.5, 2.5)
            ctx.lineTo(13.5, 8)
            ctx.moveTo(13.2, 2.8)
            ctx.lineTo(7, 9)
            ctx.stroke()
        } else if (name === "check") {
            ctx.beginPath()
            ctx.moveTo(3, 8.2)
            ctx.lineTo(6.6, 11.8)
            ctx.lineTo(13, 4.8)
            ctx.stroke()
        } else if (name === "file") {
            ctx.strokeRect(3, 2, 10, 12)
            ctx.beginPath()
            ctx.moveTo(5.5, 6)
            ctx.lineTo(10.5, 6)
            ctx.moveTo(5.5, 9)
            ctx.lineTo(10.5, 9)
            ctx.stroke()
        } else if (name === "dot") {
            ctx.beginPath()
            ctx.arc(8, 8, 4, 0, Math.PI * 2)
            ctx.fill()
        }
        ctx.restore()
    }
}
