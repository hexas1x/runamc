import QtQuick
import QtQuick.Shapes
import Runa 1.0

// Lightweight indeterminate spinner: one arc rotating on the render thread
// while its sweep breathes in and out like the M3 loading indicator.
Item {
    id: root

    property color color: Theme.accent
    property real size: 16
    property real weight: 2

    implicitWidth: size
    implicitHeight: size

    Shape {
        anchors.fill: parent
        preferredRendererType: Shape.CurveRenderer
        asynchronous: false
        antialiasing: true

        ShapePath {
            fillColor: "transparent"
            strokeColor: root.color
            strokeWidth: root.weight
            capStyle: ShapePath.RoundCap
            PathAngleArc {
                id: arc
                centerX: root.size / 2
                centerY: root.size / 2
                radiusX: root.size / 2 - root.weight / 2
                radiusY: root.size / 2 - root.weight / 2
                startAngle: 0
                sweepAngle: 250
            }
        }
    }

    RotationAnimator on rotation {
        from: 0
        to: 360
        duration: 780
        loops: Animation.Infinite
        running: root.visible
    }

    SequentialAnimation {
        loops: Animation.Infinite
        running: root.visible
        NumberAnimation {
            target: arc
            property: "sweepAngle"
            to: 70
            duration: 620
            easing.type: Easing.InOutCubic
        }
        NumberAnimation {
            target: arc
            property: "sweepAngle"
            to: 280
            duration: 620
            easing.type: Easing.InOutCubic
        }
    }
}
