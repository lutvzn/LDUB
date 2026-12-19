import QtQuick
// Compile-time style selection (Qt Quick Controls best practice); a platform
// theme cannot swap in another style.
import QtQuick.Controls.Fusion
import dev.ldub

Item {
    id: page
    required property var spec
    readonly property var s: spec.scrolling
    property var iconsSeen: ({})
    property int iconsReady: 0

    function bezier(k) {
        return [k.bezier[0], k.bezier[1], k.bezier[2], k.bezier[3], 1, 1]
    }
    function rowText(i) {
        return "Row " + String(i + 1).padStart(4, "0") + " · " + page.spec.assets[i % page.spec.assets.length]
    }
    function iconLoaded(i) {
        const k = i % page.spec.assets.length
        if (!page.iconsSeen[k]) {
            page.iconsSeen[k] = true
            page.iconsReady += 1
        }
    }

    ListView {
        id: list
        anchors.fill: parent
        clip: true
        reuseItems: true
        boundsBehavior: Flickable.StopAtBounds
        model: page.s.rows
        ScrollBar.vertical: ScrollBar {}
        // Keyboard scrolling, as GTK and Rune lists offer (ListView has no current item here).
        activeFocusOnTab: true
        keyNavigationEnabled: false
        Accessible.name: "Rows"
        Keys.onPressed: (event) => {
            const top = originY
            const bottom = originY + Math.max(0, contentHeight - height)
            const steps = { [Qt.Key_Up]: -page.s.rowHeight, [Qt.Key_Down]: page.s.rowHeight,
                            [Qt.Key_PageUp]: -height, [Qt.Key_PageDown]: height }
            if (event.key === Qt.Key_Home)
                contentY = top
            else if (event.key === Qt.Key_End)
                contentY = bottom
            else if (event.key in steps)
                contentY = Math.max(top, Math.min(bottom, contentY + steps[event.key]))
            else
                return
            event.accepted = true
        }
        delegate: Item {
            id: row
            required property int index
            width: ListView.view.width
            height: page.s.rowHeight
            Row {
                anchors.verticalCenter: parent.verticalCenter
                leftPadding: 16
                spacing: 12
                Image {
                    width: page.s.icon
                    height: page.s.icon
                    sourceSize: Qt.size(page.s.icon, page.s.icon)
                    source: page.spec.png[row.index % page.spec.png.length]
                    anchors.verticalCenter: parent.verticalCenter
                    onStatusChanged: if (status === Image.Ready) page.iconLoaded(row.index)
                    Component.onCompleted: if (status === Image.Ready) page.iconLoaded(row.index)
                }
                Label {
                    text: page.rowText(row.index)
                    anchors.verticalCenter: parent.verticalCenter
                }
            }
        }
    }

    // Keyboard focus frame, outside the Flickable so it does not scroll.
    Rectangle {
        anchors.fill: list
        color: "transparent"
        border.color: list.palette.highlight
        border.width: 2
        visible: list.activeFocus
    }

    SequentialAnimation {
        id: script
        NumberAnimation {
            id: down
            target: list; property: "contentY"
            from: page.s.offset[0].v; to: page.s.offset[1].v
            duration: (page.s.offset[1].t - page.s.offset[0].t) * 1000
            easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.s.offset[1])
        }
        NumberAnimation {
            target: list; property: "contentY"
            from: page.s.offset[1].v; to: page.s.offset[2].v
            duration: (page.s.offset[2].t - page.s.offset[1].t) * 1000
            easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.s.offset[2])
        }
    }

    // Each period restarts the script on the shared clock (actions are driven by elapsed time).
    Schedule {
        running: page.spec.automated
        period: page.spec.period
        times: [0]
        // A busy GUI thread fires this late; end the first leg on time anyway.
        onFired: (i, late) => {
            down.duration = Math.max(1, (page.s.offset[1].t - page.s.offset[0].t - late) * 1000)
            script.restart()
        }
    }

    Schedule {
        running: page.spec.automated
        period: page.spec.period
        times: page.s.checks.map(c => c.t)
        onFired: (i, t) => Workload.check(page.s.checks[i].name, t,
                                           JSON.stringify({ offset: list.contentY - list.originY }))
    }

}
