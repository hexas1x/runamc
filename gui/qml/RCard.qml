import QtQuick
import Runa 1.0

// Rounded surface used everywhere. Content goes into the default property.
// Interactive cards lift and grow subtly with spring motion on hover.
Item {
    id: root

    default property alias content: inner.data

    property int radius: Theme.radiusLg
    property int padding: 18
    property color fill: Theme.card
    property color borderColor: Theme.border
    property bool interactive: false
    property bool raised: false
    property real lift: 0

    implicitWidth: inner.childrenRect.width + padding * 2
    implicitHeight: inner.childrenRect.height + padding * 2
    scale: interactive && hover.hovered ? 1.012 : 1
    transform: Translate { y: root.lift }

    Behavior on scale {
        SpringAnimation {
            spring: Theme.springStiff
            damping: Theme.springDamp
            mass: Theme.springMass
        }
    }
    Behavior on lift {
        SpringAnimation {
            spring: Theme.springStiff
            damping: Theme.springDamp
            mass: Theme.springMass
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: root.radius
        color: root.fill
        border.width: 1
        border.color: root.interactive && hover.hovered ? Theme.borderHi : root.borderColor
        antialiasing: true

        Behavior on border.color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
        Behavior on color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }

        gradient: root.raised ? raisedGradient : null

        Gradient {
            id: raisedGradient
            orientation: Gradient.Vertical
            GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0.045) }
            GradientStop { position: 0.55; color: "transparent" }
            GradientStop { position: 1; color: Qt.rgba(0, 0, 0, 0.18) }
        }
    }

    Item {
        id: inner
        anchors.fill: parent
        anchors.margins: root.padding
        clip: false
    }

    HoverHandler {
        id: hover
        enabled: root.interactive
    }
}
