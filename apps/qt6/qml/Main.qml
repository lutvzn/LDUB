import QtQuick
// Compile-time style selection (Qt Quick Controls best practice); a platform
// theme cannot swap in another style.
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import dev.ldub

ApplicationWindow {
    id: root
    readonly property var spec: JSON.parse(Workload.spec)

    width: spec.width
    height: spec.height
    flags: Qt.Window | Qt.FramelessWindowHint
    visible: true
    title: "LDUB · Qt 6"

    header: ToolBar {
        height: root.spec.headerHeight
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 16
            anchors.rightMargin: 16
            Label {
                text: "LDUB · Qt 6"
                font.bold: true
                Layout.fillWidth: true
            }
            ComboBox {
                id: selector
                model: root.spec.pages.map(p => p.title)
                currentIndex: root.spec.startPage
                Accessible.name: "Page"
            }
        }
    }

    // Mounts only the selected page.
    Loader {
        anchors.fill: parent
        sourceComponent: [baseline, dashboard][selector.currentIndex]
    }

    Component {
        id: baseline
        Item {
            Component.onCompleted: Qt.callLater(() => Workload.mounted("baseline", 0))
        }
    }
    Component { id: dashboard; DashboardPage { spec: root.spec } }

    // Drains presentation feedback only until the first frame is on screen.
    Timer {
        interval: 20
        repeat: true
        running: !Workload.ready
        onTriggered: Workload.poll()
    }

    Timer {
        interval: Workload.quitAfter()
        running: Workload.ready && interval > 0
        onTriggered: {
            Workload.finish()
            Qt.quit()
        }
    }
}
