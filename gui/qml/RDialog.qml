import QtQuick
import Runa 1.0

// Modal dialog shell: dimmed backdrop, card that springs in, header + footer.
// Entrance uses Material 3 Expressive spatial motion: fade + rise + springy pop.
Item {
    id: root

    property string icon: ""
    property string title: ""
    property string subtitle: ""
    property string confirmText: ""
    property string cancelText: qsTr("Cancel")
    property bool confirmEnabled: true
    property bool danger: false
    property bool opened: false
    property int dialogWidth: 470
    default property alias content: body.data

    signal accepted()
    signal rejected()

    anchors.fill: parent
    visible: opacity > 0
    opacity: 0
    z: 200

    function open() { root.opened = true; }
    function close() { root.opened = false; }

    onOpenedChanged: opacity = opened ? 1 : 0
    Behavior on opacity {
        NumberAnimation {
            duration: root.opened ? Theme.durMid : Theme.durFast
            easing.type: root.opened ? Easing.OutCubic : Easing.InCubic
        }
    }

    Rectangle {
        anchors.fill: parent
        color: Theme.overlay
    }

    MouseArea {
        anchors.fill: parent
        onClicked: {
            root.rejected();
            root.close();
        }
    }

    Rectangle {
        id: card
        width: Math.min(root.dialogWidth, parent.width - 64)
        height: Math.max(140, column.implicitHeight + 44)
        anchors.centerIn: parent
        radius: Theme.radiusXl
        color: Theme.surface
        border.width: 1
        border.color: Theme.borderHi
        antialiasing: true
        scale: root.opened ? 1 : 0.9
        transform: Translate {
            y: root.opened ? 0 : 18
            Behavior on y {
                SpringAnimation {
                    spring: Theme.springStiff
                    damping: Theme.springDamp
                    mass: Theme.springMass
                }
            }
        }

        Behavior on scale {
            SpringAnimation {
                spring: Theme.springBounceStiff
                damping: Theme.springBounceDamp + 0.1
                mass: Theme.springMass
            }
        }

        MouseArea { anchors.fill: parent; onClicked: {} }

        Column {
            id: column
            anchors.fill: parent
            anchors.margins: 22
            spacing: 14

            Row {
                width: parent.width
                spacing: 12

                Rectangle {
                    width: 38
                    height: 38
                    radius: Theme.radiusMd
                    visible: root.icon !== ""
                    color: root.danger
                        ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.12)
                        : Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                    antialiasing: true
                    RIcon {
                        anchors.centerIn: parent
                        name: root.icon
                        size: 18
                        color: root.danger ? Theme.danger : Theme.accent
                    }
                }

                Column {
                    width: parent.width - 46 - closeButton.width
                    spacing: 3
                    anchors.verticalCenter: parent.verticalCenter
                    Text {
                        width: parent.width
                        text: root.title
                        color: Theme.text
                        font.pixelSize: Theme.fontXl
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }
                    Text {
                        width: parent.width
                        text: root.subtitle
                        color: Theme.muted
                        font.pixelSize: Theme.fontSm
                        wrapMode: Text.WordWrap
                        visible: root.subtitle !== ""
                    }
                }

                RIconButton {
                    id: closeButton
                    icon: "close"
                    buttonSize: 30
                    onClicked: {
                        root.rejected();
                        root.close();
                    }
                }
            }

            Item {
                id: body
                width: parent.width
                height: childrenRect.height
            }

            Item {
                width: parent.width
                height: 40

                Row {
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    spacing: 8

                    RButton {
                        variant: "ghost"
                        text: root.cancelText
                        visible: root.cancelText !== ""
                        onClicked: {
                            root.rejected();
                            root.close();
                        }
                    }
                    RButton {
                        variant: root.danger ? "danger" : "primary"
                        text: root.confirmText
                        visible: root.confirmText !== ""
                        enabled: root.confirmEnabled
                        onClicked: root.accepted()
                    }
                }
            }
        }
    }
}
