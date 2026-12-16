import QtQuick
import Runa 1.0

// Segmented control with a sliding highlight; all segments share one width.
// The highlight stretches and settles with a spring, labels tint smoothly.
Item {
    id: root

    property var options: []
    property int currentIndex: 0
    property color accentColor: Theme.accent

    signal activated(int index)

    readonly property int count: options.length
    readonly property real step: count > 0 ? width / count : 0

    implicitHeight: 34
    implicitWidth: Math.max(160, count * 84)

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusMd
        color: Theme.surface
        border.width: 1
        border.color: Theme.border
        antialiasing: true
    }

    Rectangle {
        id: highlight
        width: Math.max(0, root.step - 6)
        height: parent.height - 8
        y: 4
        x: 3 + root.currentIndex * root.step
        radius: Theme.radiusSm
        color: Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b, 0.18)
        border.width: 1
        border.color: Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b, 0.46)
        antialiasing: true

        Behavior on x {
            SpringAnimation {
                spring: Theme.springStiff
                damping: Theme.springBounceDamp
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
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
    }

    Row {
        anchors.fill: parent
        Repeater {
            model: root.options
            delegate: Item {
                id: segment
                width: root.step
                height: root.height
                readonly property bool current: index === root.currentIndex
                readonly property bool hovered: segHover.hovered
                readonly property bool down: segTap.pressed

                scale: down ? 0.96 : 1
                Behavior on scale {
                    SpringAnimation {
                        spring: Theme.springFastStiff
                        damping: Theme.springFastDamp
                        mass: Theme.springMass
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 4
                    radius: Theme.radiusSm
                    color: segment.hovered && !segment.current
                        ? Qt.rgba(1, 1, 1, 0.045)
                        : "transparent"
                    antialiasing: true
                    Behavior on color {
                        ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                    }
                }

                Text {
                    anchors.centerIn: parent
                    text: modelData
                    color: segment.current ? root.accentColor : Theme.muted
                    font.pixelSize: Theme.fontSm
                    font.weight: segment.current ? Font.DemiBold : Font.Medium
                    Behavior on color {
                        ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                    }
                }
                HoverHandler { id: segHover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    id: segTap
                    onTapped: root.activated(index)
                }
            }
        }
    }
}
