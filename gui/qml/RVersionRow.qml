import QtQuick

// One row in the version list: id, channel and an installed marker.
Item {
    id: root

    property string versionId: ""
    property string versionKind: "release"
    property bool isInstalled: false
    property bool current: false

    signal picked()

    implicitHeight: 38

    Rectangle {
        anchors.fill: parent
        anchors.margins: 2
        radius: 8
        color: root.current ? "#1b2733" : (hover.hovered ? "#141c25" : "transparent")
        border.width: root.current ? 1 : 0
        border.color: "#2b3946"
    }

    Text {
        id: idText
        anchors.left: parent.left
        anchors.leftMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        text: root.versionId
        color: root.current ? "#6ee7a8" : "#dbe4ec"
        font.pixelSize: 13
        font.weight: root.current ? Font.DemiBold : Font.Normal
    }

    Text {
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
        text: root.isInstalled ? "●" : (root.versionKind === "release" ? "" : "snap")
        color: root.isInstalled ? "#6ee7a8" : "#5d6773"
        font.pixelSize: 10
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.PointingHandCursor
    }

    TapHandler {
        onTapped: root.picked()
    }
}
