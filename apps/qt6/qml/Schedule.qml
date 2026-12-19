import QtQuick
import dev.ldub

// Fires `times` (script times within one period) by elapsed time. Sleeps between
// entries; a late timer still fires every entry it skipped past, in order.
Item {
    id: schedule
    property var times: []
    property real period: 5
    property real prev: -1e-9
    // Interactive mode leaves user-driven pages alone (see Args::scripted).
    property bool running: true
    signal fired(int index, real t)

    function run() {
        const e = Workload.elapsed()
        const due = []
        if (e > prev) {
            for (let c = Math.floor(prev / period); c <= Math.floor(e / period); ++c) {
                for (let i = 0; i < times.length; ++i) {
                    const at = c * period + times[i]
                    if (at > prev && at <= e)
                        due.push([at, i])
                }
            }
        }
        due.sort((x, y) => x[0] - y[0])
        prev = e
        const p = e - Math.floor(e / period) * period
        for (const d of due)
            fired(d[1], p)
        let next = Infinity
        for (const t of times)
            next = Math.min(next, t > p ? t - p : t + period - p)
        // Short sleeps only: QML timers follow the animation clock, and a 5 s one woke
        // hundreds of ms late on slower machines.
        timer.interval = Math.max(1, Math.min(250, Math.ceil(next * 1000)))
        timer.restart()
    }

    Timer {
        id: timer
        repeat: false
        onTriggered: schedule.run()
    }

    // After the page reported its mount, so elapsed time starts at the page.
    Component.onCompleted: if (running) Qt.callLater(run)
}
