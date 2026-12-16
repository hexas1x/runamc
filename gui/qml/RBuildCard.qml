import QtQuick
import Runa 1.0

// Build tile: gradient artwork from the accent hue, name, loader and actions.
// Hover lifts the card with a spatial spring; press squashes it slightly.
Item {
    id: root

    property var build: ({})
    property bool active: false
    property int seed: 0

    signal activated()
    signal launch()

    implicitWidth: 268
    implicitHeight: 196

    readonly property string name: build.name || qsTr("New build")
    readonly property string version: build.version || ""
    readonly property string loader: build.loader || "vanilla"
    readonly property bool installed: build.installed === true
    readonly property string initial: name.length > 0 ? name.charAt(0).toUpperCase() : "R"
    readonly property color hueA: Qt.hsla((Theme.accent.hslHue + (seed % 4) * 0.028) % 1.0,
                                          0.55, 0.5, 1)
    readonly property color hueB: Qt.hsla((Theme.accent.hslHue + 0.1 + (seed % 4) * 0.028) % 1.0,
                                          0.66, 0.28, 1)
    readonly property bool hovered: hover.hovered
    readonly property bool down: tap.pressed

    transform: Translate { y: -root.lift }
    property real lift: hovered ? 3 : 0
    scale: down ? 0.985 : (hovered ? 1.015 : 1)

    Behavior on lift {
        SpringAnimation {
            spring: Theme.springStiff
            damping: Theme.springDamp
            mass: Theme.springMass
        }
    }
    Behavior on scale {
        SpringAnimation {
            spring: Theme.springFastStiff
            damping: Theme.springFastDamp
            mass: Theme.springMass
        }
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusLg
        color: Theme.card
        border.width: 1
        border.color: root.active
            ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.55)
            : (root.hovered ? Theme.borderHi : Theme.border)
        antialiasing: true

        Behavior on border.color {
            ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }
        Behavior on color {
            ColorAnimation { duration: Theme.durFast }
        }

        Rectangle {
            id: art
            anchors.top: parent.top
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.margins: 1
            height: 108
            radius: Theme.radiusLg - 1
            clip: true
            antialiasing: true

            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: Qt.rgba(root.hueA.r, root.hueA.g, root.hueA.b, 0.85) }
                GradientStop { position: 0.55; color: Qt.rgba(root.hueB.r, root.hueB.g, root.hueB.b, 0.9) }
                GradientStop { position: 1; color: Theme.card }
            }

            Rectangle {
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.right: parent.right
                height: 64
                gradient: Gradient {
                    orientation: Gradient.Vertical
                    GradientStop { position: 0; color: "transparent" }
                    GradientStop { position: 1; color: Theme.card }
                }
            }

            // Soft geometry: two translucent discs keep the artwork alive.
            Rectangle {
                width: 118
                height: 118
                radius: 59
                x: parent.width - width * 0.55 + (root.hovered ? 10 : 0)
                y: -34
                color: Qt.rgba(1, 1, 1, 0.09)
                antialiasing: true
                Behavior on x {
                    SpringAnimation {
                        spring: Theme.springStiff
                        damping: Theme.springDamp
                        mass: Theme.springMass
                    }
                }
            }
            Rectangle {
                width: 54
                height: 54
                radius: 27
                x: parent.width - 132 - (root.hovered ? 4 : 0)
                y: 58
                color: Qt.rgba(0, 0, 0, 0.16)
                antialiasing: true
                Behavior on x {
                    SpringAnimation {
                        spring: Theme.springSoftStiff
                        damping: Theme.springSoftDamp
                        mass: Theme.springMass
                    }
                }
            }

            Text {
                text: root.initial
                x: 16
                anchors.verticalCenter: parent.verticalCenter
                anchors.verticalCenterOffset: -2
                color: Qt.rgba(1, 1, 1, 0.9)
                font.pixelSize: root.hovered ? 40 : 38
                font.weight: Font.Bold
                Behavior on font.pixelSize {
                    NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                }
            }

            RBadge {
                anchors.top: parent.top
                anchors.right: parent.right
                anchors.margins: 12
                text: root.loader === "vanilla" ? "VANILLA"
                    : root.loader === "neoforge" ? "NEOFORGE" : root.loader.toUpperCase()
                tone: root.loader === "vanilla" ? "neutral" : "accent"
                small: true
            }

            Rectangle {
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.margins: 12
                width: 6
                height: 6
                radius: 3
                color: root.installed ? Theme.accent : Theme.dim
                opacity: root.installed ? 1 : 0.5
                antialiasing: true
                Behavior on opacity { NumberAnimation { duration: Theme.durFast } }
                Behavior on color { ColorAnimation { duration: Theme.durFast } }
            }
        }
    }

    Column {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.leftMargin: 16
        anchors.rightMargin: 12
        anchors.bottomMargin: 14
        spacing: 3

        Text {
            width: parent.width - 40
            text: root.name
            color: Theme.text
            font.pixelSize: Theme.fontMd + 1
            font.weight: Font.DemiBold
            elide: Text.ElideMiddle
        }
        Text {
            width: parent.width - 40
            text: root.version + (root.installed ? "  ·  " + qsTr("installed") : "  ·  " + qsTr("not installed"))
            color: root.installed ? Theme.muted : Theme.dim
            font.pixelSize: Theme.fontSm
            elide: Text.ElideRight
        }
    }

    RIconButton {
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 10
        icon: "play"
        tone: "tonal"
        iconSize: 15
        buttonSize: 34
        accentColor: root.hueA
        onClicked: root.launch()
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        id: tap
        onTapped: root.activated()
    }
}
