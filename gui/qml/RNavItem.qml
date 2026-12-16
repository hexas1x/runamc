import QtQuick
import Runa 1.0

// Left sidebar entry: icon + label. The active row grows an accent bar with a
// bouncy spring, the icon nudges right and everything reacts with state layers.
Item {
    id: root

    property string icon: "home"
    property string label: ""
    property bool active: false
    property string hint: ""

    signal clicked()

    implicitHeight: 40
    implicitWidth: 196
    readonly property bool hovered: hover.hovered
    readonly property bool down: tap.pressed

    scale: down ? 0.975 : 1
    Behavior on scale {
        SpringAnimation {
            spring: Theme.springFastStiff
            damping: Theme.springFastDamp
            mass: Theme.springMass
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusMd
        color: root.active
            ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.13)
            : (root.hovered ? Qt.rgba(1, 1, 1, 0.05) : "transparent")
        border.width: 1
        border.color: root.active
            ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.18)
            : "transparent"
        antialiasing: true

        Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
        Behavior on border.color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
    }

    Rectangle {
        width: 3
        height: root.active ? 18 : 0
        radius: 2
        x: 0
        anchors.verticalCenter: parent.verticalCenter
        color: Theme.accent
        antialiasing: true

        Behavior on height {
            SpringAnimation {
                spring: Theme.springBounceStiff
                damping: Theme.springBounceDamp
                mass: Theme.springMass
            }
        }
    }

    RIcon {
        id: navIcon
        name: root.icon
        size: 17
        scale: root.active ? 1.08 : (root.hovered ? 1.04 : 1)
        color: root.active ? Theme.accent : (root.hovered ? Theme.text : Theme.muted)
        anchors.left: parent.left
        anchors.leftMargin: 16
        anchors.verticalCenter: parent.verticalCenter
        transform: Translate {
            x: root.active ? 2 : (root.hovered ? 1 : 0)
            Behavior on x {
                SpringAnimation {
                    spring: Theme.springStiff
                    damping: Theme.springDamp
                    mass: Theme.springMass
                }
            }
        }
        Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
        Behavior on scale {
            SpringAnimation {
                spring: Theme.springBounceStiff
                damping: Theme.springBounceDamp + 0.15
                mass: Theme.springMass
            }
        }
    }

    RBadge {
        id: navHint
        text: root.hint
        small: true
        anchors.right: parent.right
        anchors.rightMargin: 12
        anchors.verticalCenter: parent.verticalCenter
    }

    Text {
        text: root.label
        color: root.active ? Theme.text : Theme.muted
        font.pixelSize: Theme.fontMd
        font.weight: root.active ? Font.DemiBold : Font.Medium
        width: Math.max(0, parent.width - 16 - 17 - 11 - navHint.width - 20)
        elide: Text.ElideRight
        anchors.left: navIcon.right
        anchors.leftMargin: 11
        anchors.verticalCenter: parent.verticalCenter
        Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
    }

    HoverHandler { id: hover; cursorShape: Qt.PointingHandCursor }
    TapHandler {
        id: tap
        onTapped: root.clicked()
    }
}
