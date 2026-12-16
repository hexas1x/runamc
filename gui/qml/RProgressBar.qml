import QtQuick
import Runa 1.0

// Thin progress bar with a soft moving highlight while busy.
Item {
    id: root

    property real value: 0
    property bool indeterminate: false
    property color accentColor: Theme.accent
    property bool showTrack: true

    implicitHeight: 6
    implicitWidth: 200
    readonly property real clamped: Math.max(0, Math.min(1, value))

    Rectangle {
        anchors.fill: parent
        radius: height / 2
        color: Theme.surfaceAlt
        visible: root.showTrack
        antialiasing: true
    }

    Rectangle {
        id: fill
        width: root.indeterminate ? parent.width : Math.max(root.height, parent.width * root.clamped)
        radius: height / 2
        height: parent.height
        color: root.indeterminate ? "transparent" : root.accentColor
        antialiasing: true
        clip: true

        Behavior on width {
            NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }
        Behavior on height {
            SpringAnimation {
                spring: Theme.springFastStiff
                damping: Theme.springFastDamp
                mass: Theme.springMass
            }
        }

        Rectangle {
            width: 70
            height: parent.height
            radius: height / 2
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "transparent" }
                GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.38) }
                GradientStop { position: 1; color: "transparent" }
            }
            visible: root.indeterminate
            x: -width

            NumberAnimation on x {
                running: root.indeterminate
                loops: Animation.Infinite
                from: -70
                to: root.width
                duration: 1200
                easing.type: Easing.InOutCubic
            }
        }
    }
}
