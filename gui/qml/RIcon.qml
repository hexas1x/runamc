import QtQuick
import QtQuick.Shapes
import Runa 1.0

// Vector icon set drawn from 24x24 stroke paths. Keeping the paths in QML
// avoids bundling a pile of SVG files and lets icons follow the accent colour.
Item {
    id: root

    property string name: "dot"
    property color color: Theme.text
    property real size: 18
    /// Visual stroke weight at the design size of 24.
    property real weight: 2.0
    property bool active: false

    readonly property bool filled: name === "play" || name === "sparkles"
        || name === "dots" || name === "record"

    implicitWidth: size
    implicitHeight: size
    opacity: active ? 1 : 0.92

    Behavior on opacity {
        NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
    }

    readonly property var paths: ({
        "home": "M4 11 L12 4 L20 11 V19.6 H14.6 V14.6 H9.4 V19.6 H4 Z",
        "box": "M12 3.4 L20.4 8 V16 L12 20.6 L3.6 16 V8 Z M3.6 8 L12 12.6 L20.4 8 M12 12.6 V20.6",
        "grid": "M4 4 H10.4 V10.4 H4 Z M13.6 4 H20 V10.4 H13.6 Z M4 13.6 H10.4 V20 H4 Z M13.6 13.6 H20 V20 H13.6 Z",
        "users": "M9 11.4 A3.4 3.4 0 1 0 9 4.6 A3.4 3.4 0 1 0 9 11.4 Z M3.2 20 C3.2 16.4 5.8 14.2 9 14.2 C12.2 14.2 14.8 16.4 14.8 20 M15.6 5.2 A3.4 3.4 0 0 1 15.6 11.6 M17.2 14.6 C19.4 15.4 20.8 17.3 20.8 20",
        "gear": "M12 8.4 A3.6 3.6 0 1 0 12 15.6 A3.6 3.6 0 1 0 12 8.4 Z M12 3 V5.2 M12 18.8 V21 M3 12 H5.2 M18.8 12 H21 M5.6 5.6 L7.2 7.2 M16.8 16.8 L18.4 18.4 M18.4 5.6 L16.8 7.2 M7.2 16.8 L5.6 18.4",
        "play": "M8.2 5.1 L18.8 12 L8.2 18.9 Z",
        "plus": "M12 5 V19 M5 12 H19",
        "download": "M12 4 V15 M7.5 10.6 L12 15.1 L16.5 10.6 M5 19.6 H19",
        "folder": "M3.6 7.6 A1.6 1.6 0 0 1 5.2 6 H9.2 L11.2 8.3 H18.8 A1.6 1.6 0 0 1 20.4 9.9 V17.4 A1.6 1.6 0 0 1 18.8 19 H5.2 A1.6 1.6 0 0 1 3.6 17.4 Z",
        "trash": "M4.6 7 H19.4 M9.4 7 V4.8 H14.6 V7 M6.4 7 L7.4 19.2 H16.6 L17.6 7 M10.2 10.4 V16 M13.8 10.4 V16",
        "wipe": "M4.8 15.4 L12.8 7.4 A1.6 1.6 0 0 1 15 7.4 L18.8 11.2 A1.6 1.6 0 0 1 18.8 13.4 L14.3 17.9 H8.3 Z M9.4 17.9 L14.4 12.9 M19.4 20 H8.2",
        "close": "M6.6 6.6 L17.4 17.4 M17.4 6.6 L6.6 17.4",
        "minimize": "M5.6 12 H18.4",
        "maximize": "M6.6 6.6 H17.4 V17.4 H6.6 Z",
        "restore": "M8.6 8.6 H17.4 V17.4 H8.6 Z M5.6 15.4 V5.6 H15.4",
        "search": "M10.8 4.8 A6 6 0 1 0 10.8 16.8 A6 6 0 1 0 10.8 4.8 Z M15.2 15.2 L19.4 19.4",
        "check": "M5.6 12.4 L10 16.8 L18.4 7.6",
        "copy": "M8.6 8.6 H19 V19 H8.6 Z M15.4 5.4 H5 V15.8",
        "refresh": "M4.8 12 A7.2 7.2 0 0 1 17.2 6.6 M19.2 12 A7.2 7.2 0 0 1 6.8 17.4 M17.2 3.4 V6.8 H13.8 M6.8 20.6 V17.2 H10.2",
        "terminal": "M3.6 5.6 H20.4 V18.4 H3.6 Z M7.4 10 L10.4 12.4 L7.4 14.8 M12.4 14.8 H16.4",
        "chevronDown": "M6.6 9.6 L12 15 L17.4 9.6",
        "chevronRight": "M9.6 6.6 L15 12 L9.6 17.4",
        "chevronLeft": "M14.4 6.6 L9 12 L14.4 17.4",
        "dots": "M6 12 m-1.4 0 a1.4 1.4 0 1 0 2.8 0 a1.4 1.4 0 1 0 -2.8 0 M12 12 m-1.4 0 a1.4 1.4 0 1 0 2.8 0 a1.4 1.4 0 1 0 -2.8 0 M18 12 m-1.4 0 a1.4 1.4 0 1 0 2.8 0 a1.4 1.4 0 1 0 -2.8 0",
        "sparkles": "M11 3.4 L12.7 8.9 L18.2 10.6 L12.7 12.3 L11 17.8 L9.3 12.3 L3.8 10.6 L9.3 8.9 Z M18 15 L18.8 17.2 L21 18 L18.8 18.8 L18 21 L17.2 18.8 L15 18 L17.2 17.2 Z",
        "shield": "M12 3.4 L19.6 6 V11.8 C19.6 16 16.2 19.1 12 20.6 C7.8 19.1 4.4 16 4.4 11.8 V6 Z",
        "globe": "M12 4 A8 8 0 1 0 12 20 A8 8 0 1 0 12 4 Z M4 12 H20 M12 4 C8.6 7 8.6 17 12 20 C15.4 17 15.4 7 12 4",
        "external": "M14 5 H19 V10 M19 5 L12 12 M17 14 V18.4 H5.6 V7 H10",
        "user": "M12 11.4 A3.5 3.5 0 1 0 12 4.4 A3.5 3.5 0 1 0 12 11.4 Z M5 20 C5 16.5 8 14.4 12 14.4 C16 14.4 19 16.5 19 20",
        "monitor": "M3.6 5.6 H20.4 V16.2 H3.6 Z M9 20 H15 M12 16.2 V20",
        "chip": "M7 7 H17 V17 H7 Z M10 10 H14 V14 H10 Z M12 3.4 V7 M12 17 V20.6 M3.4 12 H7 M17 12 H20.6",
        "info": "M12 3.6 A8.4 8.4 0 1 0 12 20.4 A8.4 8.4 0 1 0 12 3.6 Z M12 11 V16.4 M12 7.6 V8.2",
        "alert": "M12 4 L21 19.6 H3 Z M12 9.6 V14 M12 16.4 V17",
        "lock": "M7.6 10.4 V8 A4.4 4.4 0 0 1 16.4 8 V10.4 M5.6 10.4 H18.4 V20 H5.6 Z",
        "link": "M9.6 14.4 L14.4 9.6 M8 12 L6.6 13.4 A3.2 3.2 0 0 0 11.1 17.9 L12.5 16.5 M12 7.5 L13.4 6.1 A3.2 3.2 0 0 1 17.9 10.6 L16.5 12",
        "wifi": "M4 9 C8 5.4 16 5.4 20 9 M7 12.4 C9.6 10.4 14.4 10.4 17 12.4 M9.7 15.8 C11 14.8 13 14.8 14.3 15.8 M12 19 H12.01",
        "record": "M12 12 m-4.4 0 a4.4 4.4 0 1 0 8.8 0 a4.4 4.4 0 1 0 -8.8 0",
        "server": "M4.4 4.8 H19.6 V10.4 H4.4 Z M4.4 13.6 H19.6 V19.2 H4.4 Z M7.6 7.6 H7.7 M7.6 16.4 H7.7 M12 7.6 H16 M12 16.4 H16",
        "send": "M4.4 11.4 L19.6 4.8 L14.8 19.2 L11.4 13 Z M11.4 13 L19.6 4.8",
        "stop": "M7 7 H17 V17 H7 Z",
        "dot": "M12 12 m-2.2 0 a2.2 2.2 0 1 0 4.4 0 a2.2 2.2 0 1 0 -4.4 0",
        "layers": "M12 3.6 L20.4 8 L12 12.4 L3.6 8 Z M3.6 12 L12 16.4 L20.4 12 M3.6 16 L12 20.4 L20.4 16",
        "image": "M4 5.6 H20 V18.4 H4 Z M4 15.2 L9 10.6 L13 14.2 L16 11.4 L20 15 M14.8 8.6 A1.3 1.3 0 1 0 17.4 8.6 A1.3 1.3 0 1 0 14.8 8.6 Z"
    })

    Shape {
        anchors.centerIn: parent
        width: 24
        height: 24
        scale: root.size / 24
        transformOrigin: Item.Center
        preferredRendererType: Shape.GeometryRenderer

        ShapePath {
            fillColor: root.filled ? root.color : "transparent"
            strokeColor: root.filled ? "transparent" : root.color
            strokeWidth: root.weight
            capStyle: ShapePath.RoundCap
            joinStyle: ShapePath.RoundJoin
            PathSvg { path: root.paths[root.name] || root.paths["dot"] }
        }
    }
}
