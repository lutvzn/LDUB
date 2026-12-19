import QtQuick
import QtQuick.Controls.Fusion
import dev.ldub

// Text cells that all change every frame: FrameAnimation drives one time
// property, and each label binds to it.
Item {
    id: page
    required property var spec
    readonly property var g: spec.cells
    property real t: 0
    // Script time when the animation started; read once, not per frame.
    property real origin: 0

    function value(i) { return (Math.floor(page.t * page.g.rate) + i * page.g.step) % 1000 }

    Grid {
        anchors.fill: parent
        columns: page.g.cols
        Repeater {
            id: labels
            model: page.g.cols * page.g.rows
            Label {
                required property int index
                width: page.width / page.g.cols
                height: page.height / page.g.rows
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
                font.features: { "tnum": 1 }
                font.pixelSize: page.g.fontPx
                text: String(page.value(index)).padStart(3, "0")
            }
        }
    }

    FrameAnimation {
        id: clock
        onTriggered: page.t = (page.origin + elapsedTime) % page.spec.period
    }

    Component.onCompleted: Qt.callLater(() => {
        page.origin = Workload.elapsed()
        clock.start()
    })

    Schedule {
        period: page.spec.period
        times: page.g.checks.map(c => c.t)
        onFired: (i, t) => Workload.check(page.g.checks[i].name, t,
                                           JSON.stringify({ cell: Number(labels.itemAt(0).text) }))
    }
}
