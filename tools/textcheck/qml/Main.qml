import QtQuick
import QtQuick.Controls.Fusion
import QtQuick.Layouts

ApplicationWindow {
    width: 480; height: 360; visible: true
    title: "Text check · Qt"
    // Qt Quick mirrors only where asked: follow the application's layout direction.
    LayoutMirroring.enabled: Qt.application.layoutDirection === Qt.RightToLeft
    LayoutMirroring.childrenInherit: true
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
        ListView {
            Layout.fillWidth: true; implicitHeight: contentHeight
            model: ["Apple", "Banana", "Cherry"]
            activeFocusOnTab: true
            Accessible.role: Accessible.List
            Accessible.name: "Fruit"
            delegate: ItemDelegate { required property string modelData; text: modelData; width: ListView.view.width }
        }
    }
}
