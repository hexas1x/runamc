import QtQuick
import Runa 1.0

// Compact square icon button used in title bars, cards and list rows.
// Hover grows the icon slightly; press squashes the button with a fast spring.
Item {
    id: root

    property string icon: "dots"
    property string tooltip: ""
    property string tone: "ghost"     // ghost | surface | tonal | danger
    property real iconSize: 16
    property real buttonSize: 32
    property color accentColor: Theme.accent

    signal clicked()

    readonly property bool hovered: hover.hovered && enabled
    readonly property bool down: tap.pressed && enabled
    implicitWidth: buttonSize
    implicitHeight: buttonSize
    opacity: enabled ? 1 : 0.4
    scale: down ? 0.88 : (hovered ? 1.06 : 1)

    Behavior on scale {
        SpringAnimation {
            spring: Theme.springBounceStiff
            damping: Theme.springBounceDamp + 0.2
            mass: Theme.springMass
        }
    }
    Behavior on opacity {
        NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusSm + 2
        color: {
            if (!root.enabled)
                return "transparent";
            if (root.tone === "danger")
                return root.hovered ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.18)
                                    : "transparent";
            if (root.tone === "tonal")
                return Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b,
                               root.hovered ? 0.22 : 0.14);
            if (root.tone === "surface")
                return root.hovered ? Theme.surfaceAlt : Theme.surface;
            return root.hovered ? Qt.rgba(1, 1, 1, 0.08) : "transparent";
        }
        border.width: root.tone === "surface" ? 1 : 0
        border.color: root.hovered ? Theme.borderHi : Theme.border
        antialiasing: true

        Behavior on color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
        Behavior on border.color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
    }

    RIcon {
        anchors.centerIn: parent
        name: root.icon
        size: root.iconSize
        color: root.tone === "danger"
            ? Theme.danger
            : (root.tone === "tonal" ? root.accentColor
               : (root.hovered ? Theme.text : Theme.muted))
        scale: root.down ? 0.86 : (root.hovered ? 1.08 : 1)
        Behavior on color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
        Behavior on scale {
            SpringAnimation {
                spring: Theme.springStiff
                damping: Theme.springDamp
                mass: Theme.springMass
            }
        }
    }

    HoverHandler {
        id: hover
        enabled: root.enabled
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        id: tap
        enabled: root.enabled
        onTapped: root.clicked()
    }
}
