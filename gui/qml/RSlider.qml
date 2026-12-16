import QtQuick
import Runa 1.0

// Custom slider: 6px rail, filled accent track, knob grows on hover/press.
// The fill and knob share an animated ratio so stepping stays fluid; the knob
// uses a bouncy spring so it visibly breathes while dragging.
Item {
    id: root

    property real from: 0
    property real to: 100
    property real stepSize: 1
    property real value: 0
    property color accentColor: Theme.accent

    signal moved(real value)

    readonly property real ratio: to > from
        ? Math.max(0, Math.min(1, (value - from) / (to - from))) : 0
    // Animated ratio keeps the fill and knob moving smoothly between steps.
    property real shownRatio: ratio
    Behavior on shownRatio {
        NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
    }
    readonly property bool hovered: mouse.containsMouse
    readonly property bool hot: mouse.pressed || hovered

    implicitHeight: 28
    implicitWidth: 200

    function commit(position) {
        var raw = root.from + Math.max(0, Math.min(1, position)) * (root.to - root.from);
        var stepped = Math.round(raw / root.stepSize) * root.stepSize;
        stepped = Math.round(Math.max(root.from, Math.min(root.to, stepped)) * 1000) / 1000;
        if (stepped === root.value)
            return;
        root.value = stepped;
        root.moved(stepped);
    }

    Rectangle {
        id: rail
        anchors.verticalCenter: parent.verticalCenter
        width: parent.width
        height: root.hot ? 8 : 6
        radius: height / 2
        color: Theme.surfaceAlt
        antialiasing: true

        Behavior on height {
            SpringAnimation {
                spring: Theme.springFastStiff
                damping: Theme.springFastDamp
                mass: Theme.springMass
            }
        }
    }

    Rectangle {
        anchors.verticalCenter: parent.verticalCenter
        width: Math.max(rail.height, rail.width * root.shownRatio)
        height: rail.height
        radius: height / 2
        color: root.accentColor
        antialiasing: true
    }

    Item {
        id: knobby
        width: 24
        height: 24
        x: Math.max(0, Math.min(root.width - width, rail.width * root.shownRatio - width / 2))
        anchors.verticalCenter: parent.verticalCenter

        Rectangle {
            id: halo
            anchors.centerIn: parent
            width: 26
            height: 26
            radius: 13
            color: Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b, 0.16)
            opacity: root.hot ? 1 : 0
            scale: root.hot ? 1 : 0.6
            antialiasing: true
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

        Rectangle {
            id: thumb
            anchors.centerIn: parent
            width: root.hot ? 18 : 14
            height: width
            radius: width / 2
            color: "#ffffff"
            border.width: 3
            border.color: root.accentColor
            antialiasing: true
            Behavior on width {
                SpringAnimation {
                    spring: Theme.springFastStiff
                    damping: Theme.springFastDamp
                    mass: Theme.springMass
                }
            }
        }
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        preventStealing: true
        onPressed: function (event) { root.commit(event.x / Math.max(1, root.width)); }
        onPositionChanged: function (event) {
            if (pressed)
                root.commit(event.x / Math.max(1, root.width));
        }
    }
}
