import QtQuick
import dev.ldub

// Everything at once. Left: controls over progress. Right: the list, the text
// cells and the tiles.
Item {
    id: page
    required property var spec
    readonly property int assets: list.iconsReady + tiles.artReady

    Column {
        width: page.spec.columnWidth
        height: parent.height
        ControlsPage { id: controls; spec: page.spec; width: parent.width; height: implicitHeight }
        ProgressPage { spec: page.spec; width: parent.width; height: parent.height - controls.height }
    }
    Column {
        x: page.spec.columnWidth
        width: page.spec.columnWidth
        ScrollingPage { id: list; spec: page.spec; width: parent.width; height: page.spec.listHeight }
        CellsGrid { spec: page.spec; width: parent.width; height: page.spec.cellsHeight }
        MotionPage { id: tiles; spec: page.spec; width: parent.width; height: page.spec.tilesHeight }
    }

    onAssetsChanged: Workload.mounted("dashboard", assets)
    Component.onCompleted: Workload.mounted("dashboard", assets)
}
