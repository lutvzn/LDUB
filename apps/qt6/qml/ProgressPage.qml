import QtQuick
// Compile-time style selection (Qt Quick Controls best practice); a platform
// theme cannot swap in another style.
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import dev.ldub

Item {
    id: page
    required property var spec

    ColumnLayout {
        anchors.fill: parent
        anchors.leftMargin: 16
        anchors.rightMargin: 16
        spacing: 8

        Label { id: risingLabel; text: "Rising" }
        RowLayout {
            ProgressBar { id: rising; Layout.fillWidth: true; Accessible.name: risingLabel.text }
            Label { text: Math.round(rising.value * 100) + "%"; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 48 }
        }
        Label { id: fallingLabel; text: "Falling" }
        RowLayout {
            ProgressBar { id: falling; value: 1; Layout.fillWidth: true; Accessible.name: fallingLabel.text }
            Label { text: Math.round(falling.value * 100) + "%"; horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 48 }
        }
        Label { id: busyLabel; text: "Working" }
        BusyIndicator { running: true; Accessible.name: busyLabel.text }
        Item { Layout.fillHeight: true }
    }

    ParallelAnimation {
        id: script
        NumberAnimation {
            target: rising; property: "value"; from: 0; to: 1; duration: page.spec.period * 1000
        }
        NumberAnimation {
            target: falling; property: "value"; from: 1; to: 0; duration: page.spec.period * 1000
        }
    }

    // Each period restarts the script on the shared clock (actions are driven by elapsed time).
    Schedule {
        period: page.spec.period
        times: [0]
        onFired: script.restart()
    }

    Schedule {
        period: page.spec.period
        times: page.spec.progress.checks.map(c => c.t)
        onFired: (i, t) => Workload.check(page.spec.progress.checks[i].name, t,
                                           JSON.stringify({ rising: rising.value, falling: falling.value }))
    }

}
