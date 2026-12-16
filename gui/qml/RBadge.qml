import QtQuick
import Runa 1.0

// Small status pill: version type, loader, "installed", warnings.
Item {
    id: root

    property string text: ""
    property string icon: ""
    property string tone: "neutral"   // neutral | accent | ok | warn | danger
    property bool small: false

    readonly property color fg: {
        switch (tone) {
        case "accent": return Theme.accent;
        case "ok": return Theme.accent;
        case "warn": return Theme.warning;
        case "danger": return Theme.danger;
        default: return Theme.muted;
        }
    }

    implicitWidth: pill.width
    implicitHeight: pill.height
    visible: text !== ""

    Rectangle {
        id: pill
        width: pillRow.width + (root.small ? 12 : 16)
        height: root.small ? 18 : 22
        radius: height / 2
        color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.12)
        border.width: 1
        border.color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.22)
        antialiasing: true

        Behavior on width {
            NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
        Behavior on color {
            ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }
        Behavior on border.color {
            ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }

        Row {
            id: pillRow
            anchors.centerIn: parent
            spacing: 4
            RIcon {
                name: root.icon
                size: root.small ? 9 : 11
                color: root.fg
                visible: root.icon !== ""
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                text: root.text
                color: root.fg
                font.pixelSize: root.small ? Theme.fontXs : Theme.fontXs + 1
                font.weight: Font.DemiBold
                font.letterSpacing: 0.3
                anchors.verticalCenter: parent.verticalCenter
                Behavior on color {
                    ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                }
            }
        }
    }
}
