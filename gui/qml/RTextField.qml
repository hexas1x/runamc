import QtQuick
import Runa 1.0

// Custom text field: no stock TextField, fully themed focus ring and icon.
// Focus blends a soft accent glow in and lifts the field by a hair.
Item {
    id: root

    property alias text: input.text
    property alias echoMode: input.echoMode
    property alias readOnly: input.readOnly
    property string placeholder: ""
    property string icon: ""
    property string suffix: ""
    property int fieldHeight: 38

    signal accepted()
    signal edited(string value)

    readonly property bool focused: input.activeFocus
    readonly property bool hovered: hover.hovered

    implicitWidth: 220
    implicitHeight: fieldHeight

    transform: Translate {
        y: root.focused ? -1 : 0
        Behavior on y {
            NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
    }

    Rectangle {
        id: glow
        anchors.fill: bg
        anchors.margins: -2
        radius: bg.radius + 2
        color: "transparent"
        border.width: 2
        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16)
        opacity: root.focused ? 1 : 0
        scale: root.focused ? 1 : 0.98
        antialiasing: true

        Behavior on opacity {
            NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }
        Behavior on scale {
            SpringAnimation {
                spring: Theme.springStiff
                damping: Theme.springDamp
                mass: Theme.springMass
            }
        }
    }

    Rectangle {
        id: bg
        anchors.fill: parent
        radius: Theme.radiusMd
        color: root.focused
            ? Qt.lighter(Theme.surface, 1.12)
            : (root.hovered ? Theme.surfaceAlt : Theme.surface)
        border.width: 1
        border.color: root.focused
            ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.7)
            : (root.hovered ? Theme.borderHi : Theme.border)
        antialiasing: true

        Behavior on color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
        Behavior on border.color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }

        Row {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8

            RIcon {
                name: root.icon
                size: 15
                scale: root.focused ? 1.08 : 1
                color: root.focused ? Theme.accent : Theme.dim
                visible: root.icon !== ""
                anchors.verticalCenter: parent.verticalCenter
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

            Item {
                width: parent.width - (root.icon !== "" ? 23 : 0)
                    - (suffixText.visible ? suffixText.width + 6 : 0)
                height: parent.height

                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.placeholder
                    color: Theme.dim
                    font.pixelSize: Theme.fontMd
                    visible: opacity > 0.01
                    opacity: input.text === "" && !input.activeFocus ? 1 : 0
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                    }
                }

                TextInput {
                    id: input
                    anchors.fill: parent
                    verticalAlignment: TextInput.AlignVCenter
                    color: Theme.text
                    selectionColor: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                    selectedTextColor: Theme.text
                    font.pixelSize: Theme.fontMd
                    clip: true
                    onAccepted: root.accepted()
                    onTextEdited: root.edited(text)
                    cursorDelegate: Rectangle {
                        width: 2
                        height: 16
                        radius: 1
                        color: Theme.accent
                        visible: input.activeFocus
                        antialiasing: true
                        SequentialAnimation on opacity {
                            loops: Animation.Infinite
                            running: input.activeFocus
                            NumberAnimation { to: 0.15; duration: 520; easing.type: Easing.InOutQuad }
                            NumberAnimation { to: 1; duration: 520; easing.type: Easing.InOutQuad }
                        }
                    }
                }
            }

            Text {
                id: suffixText
                text: root.suffix
                color: Theme.dim
                font.pixelSize: Theme.fontSm
                visible: root.suffix !== ""
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.IBeamCursor
    }
    TapHandler {
        onTapped: input.forceActiveFocus()
    }
}
