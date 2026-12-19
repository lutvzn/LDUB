import QtQuick
// Compile-time style selection (Qt Quick Controls best practice); a platform
// theme cannot swap in another style.
import QtQuick.Controls.Fusion
import dev.ldub

// Animators run on the scene graph render thread (Qt Quick performance best
// practice), so their values are not readable from QML while they loop.
Item {
    id: page
    required property var spec
    readonly property var m: spec.motion
    property var artSeen: ({})
    property int artReady: 0

    function kind(i) { return Math.floor(i / page.spec.assets.length) % 2 ? "svg" : "png" }
    function artLoaded(i) {
        const k = page.kind(i) + ":" + (i % page.spec.assets.length)
        if (!page.artSeen[k]) {
            page.artSeen[k] = true
            page.artReady += 1
        }
    }

    function bezier(k) {
        return [k.bezier[0], k.bezier[1], k.bezier[2], k.bezier[3], 1, 1]
    }

    function ms(track, i) { return (track[i].t - track[i - 1].t) * 1000 }

    // Each tile loops the track its index selects (i % 4: fade, slide, scale, rotate).
    Repeater {
        id: tiles
        model: page.m.count
        Rectangle {
            id: tile
            required property int index
            readonly property int track: index % 4
            readonly property var origin: page.m.origins[index]
            readonly property alias art: art
            function restart() { [fadeScript, slideScript, scaleScript, rotateScript][track].restart() }

            x: origin[0]
            y: origin[1]
            width: page.m.tile
            height: page.m.tile
            radius: 10
            color: page.m.colors[track]

            Image {
                id: art
                anchors.centerIn: parent
                width: page.m.art
                height: page.m.art
                sourceSize: Qt.size(page.m.art, page.m.art)
                source: page.spec[page.kind(tile.index)][tile.index % page.spec.assets.length]
                Accessible.role: Accessible.Graphic
                Accessible.name: page.spec.assets[tile.index % page.spec.assets.length]
                onStatusChanged: if (status === Image.Ready) page.artLoaded(tile.index)
                Component.onCompleted: if (status === Image.Ready) page.artLoaded(tile.index)
            }

            SequentialAnimation {
                id: fadeScript
                OpacityAnimator {
                    target: tile; from: page.m.fade[0].v; to: page.m.fade[1].v; duration: page.ms(page.m.fade, 1)
                    easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.m.fade[1])
                }
                OpacityAnimator {
                    target: tile; from: page.m.fade[1].v; to: page.m.fade[2].v; duration: page.ms(page.m.fade, 2)
                    easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.m.fade[2])
                }
            }
            SequentialAnimation {
                id: slideScript
                XAnimator {
                    target: tile; from: tile.origin[0] + page.m.slide[0].v; to: tile.origin[0] + page.m.slide[1].v
                    duration: page.ms(page.m.slide, 1)
                    easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.m.slide[1])
                }
                XAnimator {
                    target: tile; from: tile.origin[0] + page.m.slide[1].v; to: tile.origin[0] + page.m.slide[2].v
                    duration: page.ms(page.m.slide, 2)
                    easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.m.slide[2])
                }
            }
            SequentialAnimation {
                id: scaleScript
                ScaleAnimator {
                    target: tile; from: page.m.scale[0].v; to: page.m.scale[1].v; duration: page.ms(page.m.scale, 1)
                    easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.m.scale[1])
                }
                ScaleAnimator {
                    target: tile; from: page.m.scale[1].v; to: page.m.scale[2].v; duration: page.ms(page.m.scale, 2)
                    easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.m.scale[2])
                }
            }
            RotationAnimator {
                id: rotateScript
                target: tile; from: page.m.rotate[0].v; to: page.m.rotate[1].v; duration: page.ms(page.m.rotate, 1)
                direction: RotationAnimator.Clockwise
                easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.m.rotate[1])
            }
        }
    }

    // Each period restarts the script on the shared clock (actions are driven by elapsed time).
    Schedule {
        period: page.spec.period
        times: [0]
        onFired: {
            for (let i = 0; i < tiles.count; ++i)
                tiles.itemAt(i).restart()
        }
    }

    Schedule {
        period: page.spec.period
        times: page.m.checks.map(c => c.t)
        onFired: (i, t) => Workload.check(page.m.checks[i].name, t, JSON.stringify({ unobservable: 1 }))
    }

}
