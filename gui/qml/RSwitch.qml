import QtQuick
import Runa 1.0

// Animated pill switch. Tap anywhere on the row, not only on the knob.
// The knob morphs in size and travels with a bouncy M3 Expressive spring;
// a check mark grows in as the switch settles.
Item {
    id: root

    property bool checked: false
    property color accentColor: Theme.accent

    signal toggled(bool value)

    implicitWidth: 42
    implicitHeight: 24
    opacity: enabled ? 1 : 0.45
    readonly property bool hovered: hover.hovered
    readonly property bool down: tap.pressed

    Behavior on opacity {
        NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
    }

    Rectangle {
        id: track
        anchors.fill: parent
        radius: height / 2
        color: root.checked
            ? root.accentColor
            : (root.hovered ? Theme.surfaceAlt : Theme.surfaceAlt)
        border.width: 1
        border.color: root.checked
            ? root.accentColor
            : (root.hovered ? Theme.borderHi : Theme.borderHi)
        antialiasing: true

        Behavior on color {
            ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }
        Behavior on border.color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
    }

    Rectangle {
        id: knob
        width: root.down ? 22 : (root.checked ? 20 : 16)
        height: width
        radius: width / 2
        y: (root.height - height) / 2
        x: root.checked ? root.width - width - 2 : 2
        color: root.checked ? Theme.accentText : Theme.muted
        antialiasing: true

        Behavior on x {
            SpringAnimation {
                spring: Theme.springBounceStiff
                damping: Theme.springBounceDamp + 0.1
                mass: Theme.springMass
            }
        }
        Behavior on width {
            SpringAnimation {
                spring: Theme.springFastStiff
                damping: Theme.springFastDamp
                mass: Theme.springMass
            }
        }
        Behavior on color {
            ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }

        RIcon {
            anchors.centerIn: parent
            name: "check"
            size: parent.width * 0.62
            weight: 3.2
            color: root.accentColor
            opacity: root.checked ? 1 : 0
            scale: root.checked ? 1 : 0.4
            Behavior on opacity {
                NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
            }
            Behavior on scale {
                SpringAnimation {
                    spring: Theme.springBounceStiff
                    damping: Theme.springBounceDamp
                    mass: Theme.springMass
                }
            }
        }
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        id: tap
        onTapped: {
            root.checked = !root.checked;
            root.toggled(root.checked);
        }
    }
}
