import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts

ApplicationWindow {
    width: 480; height: 240; visible: true
    title: "Text check · Qt"
    ColumnLayout {
        anchors.centerIn: parent; width: 360; spacing: 12
        TextField {
            Layout.fillWidth: true
            focus: true
            placeholderText: "Type here"
            Accessible.name: "Name"
            onTextChanged: console.info("text: " + text)
        }
        CheckBox { text: "Enabled"; onCheckedChanged: console.info("check: " + checked) }
        Slider {
            Layout.fillWidth: true
            from: 0; to: 100; stepSize: 1
            Accessible.name: "Level"
            onValueChanged: console.info("slider: " + value)
        }
    }
}
