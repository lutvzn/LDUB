import QtQuick
// Compile-time style selection (Qt Quick Controls best practice); a platform
// theme cannot swap in another style.
import QtQuick.Controls.Fusion
import QtQuick.Layouts
import dev.ldub

Item {
    id: page
    required property var spec
    readonly property var c: spec.controls
    implicitHeight: grid.implicitHeight + 32

    function bezier(k) {
        return [k.bezier[0], k.bezier[1], k.bezier[2], k.bezier[3], 1, 1]
    }

    function values() {
        return JSON.stringify({
            a: sliderA.value,
            b: sliderB.value,
            "switch": toggle.checked ? 1 : 0,
            check: check.checked ? 1 : 0,
            menu_open: combo.popup.visible ? 1 : 0,
            selected: combo.currentIndex
        })
    }

    function act(action) {
        switch (action.kind) {
        case "switch-on":
            if (!toggle.checked)
                toggle.toggle()
            break
        case "check-on":
            if (!check.checked)
                check.toggle()
            break
        case "open-menu":
            combo.popup.open()
            break
        case "select": {
            // Click the delegate in the open popup, as a pointer would.
            const item = combo.popup.contentItem.itemAtIndex(action.index)
            if (item)
                item.clicked()
            break
        }
        case "reset":
            reset.clicked()
            break
        }
    }

    GridLayout {
        id: grid
        anchors.fill: parent
        anchors.margins: 16
        columns: 3
        rowSpacing: 12
        columnSpacing: 16

        Label { id: labelA; text: page.c.labels.a }
        Slider {
            id: sliderA
            from: page.c.min; to: page.c.max; stepSize: 1
            value: page.c.defaults.a
            Layout.fillWidth: true
            Accessible.name: labelA.text
        }
        Label { text: Math.round(sliderA.value); horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 40 }

        Label { id: labelB; text: page.c.labels.b }
        Slider {
            id: sliderB
            from: page.c.min; to: page.c.max; stepSize: 1
            value: page.c.defaults.b
            Layout.fillWidth: true
            Accessible.name: labelB.text
        }
        Label { text: Math.round(sliderB.value); horizontalAlignment: Text.AlignRight; Layout.preferredWidth: 40 }

        Label { id: labelSwitch; text: page.c.labels["switch"] }
        Switch { id: toggle; Accessible.name: labelSwitch.text; Layout.columnSpan: 2 }

        Item { implicitWidth: 1 }
        CheckBox { id: check; text: page.c.labels.check; Layout.columnSpan: 2 }

        Label { id: labelCombo; text: page.c.labels.dropdown }
        ComboBox {
            id: combo
            model: page.c.options
            currentIndex: page.c.defaults.selected
            Accessible.name: labelCombo.text
            Layout.columnSpan: 2
        }

        Item { implicitWidth: 1 }
        Button {
            id: reset
            text: page.c.labels.button
            Layout.columnSpan: 2
            onClicked: {
                sliderA.value = page.c.defaults.a
                sliderB.value = page.c.defaults.b
                toggle.checked = false
                check.checked = false
                combo.currentIndex = page.c.defaults.selected
            }
        }
    }

    ParallelAnimation {
        id: sweep
        NumberAnimation {
            target: sliderA; property: "value"
            from: page.c.a[0].v; to: page.c.a[1].v
            duration: (page.c.a[1].t - page.c.a[0].t) * 1000
            easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.c.a[1])
        }
        NumberAnimation {
            target: sliderB; property: "value"
            from: page.c.b[0].v; to: page.c.b[1].v
            duration: (page.c.b[1].t - page.c.b[0].t) * 1000
            easing.type: Easing.BezierSpline; easing.bezierCurve: page.bezier(page.c.b[1])
        }
    }

    // Entry 0 starts the sweep, then the actions, then the checkpoints.
    Schedule {
        running: page.spec.automated
        period: page.spec.period
        times: [0].concat(page.c.actions.map(a => a.t), page.c.checks.map(c => c.t))
        onFired: (i, t) => {
            const n = page.c.actions.length
            if (i === 0)
                sweep.restart()
            else if (i <= n)
                page.act(page.c.actions[i - 1])
            else
                Workload.check(page.c.checks[i - 1 - n].name, t, page.values())
        }
    }

}
