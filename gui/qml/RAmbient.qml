import QtQuick
import QtQuick.Shapes
import Runa 1.0

// Ambient lobby background: two huge radial glows in accent hues plus a
// soft vignette. Geometry is built once; only cheap GPU transforms drift.
Item {
    id: root

    clip: true
    readonly property color second: Qt.hsla((Theme.accent.hslHue + 0.14) % 1.0, 0.6, 0.55, 1)

    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0; color: Theme.bg }
            GradientStop { position: 1; color: Theme.bgDeep }
        }
    }

    Shape {
        id: glows
        anchors.centerIn: parent
        width: root.width * 1.12
        height: root.height * 1.12
        transformOrigin: Item.Center
        preferredRendererType: Shape.CurveRenderer
        opacity: 0.5

        SequentialAnimation on rotation {
            loops: Animation.Infinite
            running: true
            NumberAnimation { from: -1.2; to: 1.2; duration: 16000; easing.type: Easing.InOutSine }
            NumberAnimation { from: 1.2; to: -1.2; duration: 16000; easing.type: Easing.InOutSine }
        }
        SequentialAnimation on scale {
            loops: Animation.Infinite
            running: true
            NumberAnimation { from: 1.0; to: 1.035; duration: 21000; easing.type: Easing.InOutSine }
            NumberAnimation { from: 1.035; to: 1.0; duration: 21000; easing.type: Easing.InOutSine }
        }

        ShapePath {
            fillGradient: RadialGradient {
                centerX: glows.width * 0.16
                centerY: glows.height * 0.05
                centerRadius: glows.width * 0.55
                focalX: glows.width * 0.16
                focalY: glows.height * 0.05
                GradientStop { position: 0; color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.4) }
                GradientStop { position: 0.45; color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12) }
                GradientStop { position: 1; color: "transparent" }
            }
            PathRectangle {
                width: glows.width
                height: glows.height
            }
        }

        ShapePath {
            fillGradient: RadialGradient {
                centerX: glows.width * 0.92
                centerY: glows.height * 0.82
                centerRadius: glows.width * 0.6
                focalX: glows.width * 0.92
                focalY: glows.height * 0.82
                GradientStop { position: 0; color: Qt.rgba(root.second.r, root.second.g, root.second.b, 0.28) }
                GradientStop { position: 0.5; color: Qt.rgba(root.second.r, root.second.g, root.second.b, 0.08) }
                GradientStop { position: 1; color: "transparent" }
            }
            PathRectangle {
                width: glows.width
                height: glows.height
            }
        }
    }

    // Vignette keeps the corners quiet and pushes focus to the centre.
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            orientation: Gradient.Vertical
            GradientStop { position: 0; color: "transparent" }
            GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.35) }
        }
    }
}
