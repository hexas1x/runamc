import QtQuick
import QtQuick.Controls
import Runa 1.0

// Themed dropdown. Uses a Popup only as an invisible positioning helper;
// every visual is drawn by us.
Item {
    id: root

    property var options: []
    property int currentIndex: -1
    property string placeholder: qsTr("Select")
    property string icon: ""

    signal activated(int index)

    readonly property string currentLabel: currentIndex >= 0 && currentIndex < options.length
        ? String(options[currentIndex]) : ""

    implicitWidth: 200
    implicitHeight: 38
    readonly property bool open: popup.visible
    readonly property bool hovered: hover.hovered
    readonly property bool down: tap.pressed

    scale: down ? 0.99 : 1
    Behavior on scale {
        SpringAnimation {
            spring: Theme.springFastStiff
            damping: Theme.springFastDamp
            mass: Theme.springMass
        }
    }

    function openMenu() {
        popup.width = root.width;
        popup.y = root.height + 6;
        popup.open();
    }

    Rectangle {
        anchors.fill: parent
        radius: Theme.radiusMd
        color: root.hovered || root.open ? Theme.surfaceAlt : Theme.surface
        border.width: 1
        border.color: root.open
            ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.65)
            : (root.hovered ? Theme.borderHi : Theme.border)
        antialiasing: true

        Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
        Behavior on border.color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }

        Row {
            anchors.fill: parent
            anchors.leftMargin: 12
            anchors.rightMargin: 12
            spacing: 8
            RIcon {
                name: root.icon
                size: 14
                color: root.open ? Theme.accent : Theme.dim
                visible: root.icon !== ""
                anchors.verticalCenter: parent.verticalCenter
                Behavior on color { ColorAnimation { duration: Theme.durFast } }
            }
            Text {
                width: parent.width - 30
                text: root.currentLabel !== "" ? root.currentLabel : root.placeholder
                color: root.currentLabel !== "" ? Theme.text : Theme.dim
                font.pixelSize: Theme.fontMd
                elide: Text.ElideRight
                anchors.verticalCenter: parent.verticalCenter
            }
            RIcon {
                name: "chevronDown"
                size: 13
                color: root.open ? Theme.accent : Theme.dim
                rotation: root.open ? 180 : 0
                anchors.verticalCenter: parent.verticalCenter
                Behavior on rotation {
                    SpringAnimation {
                        spring: Theme.springStiff
                        damping: Theme.springDamp
                        mass: Theme.springMass
                    }
                }
                Behavior on color { ColorAnimation { duration: Theme.durFast } }
            }
        }
    }

    HoverHandler {
        id: hover
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        id: tap
        onTapped: root.open ? popup.close() : root.openMenu()
    }

    Popup {
        id: popup
        padding: 6
        modal: false
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside

        enter: Transition {
            ParallelAnimation {
                NumberAnimation {
                    property: "opacity"
                    from: 0
                    to: 1
                    duration: Theme.durFast
                    easing.type: Easing.OutCubic
                }
            }
        }
        exit: Transition {
            NumberAnimation {
                property: "opacity"
                from: 1
                to: 0
                duration: Theme.durFast
                easing.type: Easing.InCubic
            }
        }

        background: Rectangle {
            radius: Theme.radiusMd
            color: Theme.surfaceAlt
            border.width: 1
            border.color: Theme.borderHi
            antialiasing: true
        }
        contentItem: ListView {
            implicitHeight: Math.min(contentHeight, 260)
            clip: true
            model: root.options
            boundsBehavior: Flickable.StopAtBounds
            spacing: 2
            delegate: Item {
                width: popup.availableWidth
                height: 32
                readonly property bool current: index === root.currentIndex
                readonly property bool hovered: itemHover.hovered
                readonly property bool down: itemTap.pressed

                scale: down ? 0.98 : 1
                Behavior on scale {
                    SpringAnimation {
                        spring: Theme.springFastStiff
                        damping: Theme.springFastDamp
                        mass: Theme.springMass
                    }
                }

                Rectangle {
                    anchors.fill: parent
                    anchors.margins: 1
                    radius: Theme.radiusSm
                    color: itemHover.hovered || parent.current
                        ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                        : "transparent"
                    antialiasing: true
                    Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                }
                Text {
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.leftMargin: 10
                    text: modelData
                    color: parent.current ? Theme.accent : Theme.text
                    font.pixelSize: Theme.fontMd
                    font.weight: parent.current ? Font.DemiBold : Font.Normal
                    Behavior on color { ColorAnimation { duration: Theme.durFast } }
                }
                HoverHandler { id: itemHover; cursorShape: Qt.PointingHandCursor }
                TapHandler {
                    id: itemTap
                    onTapped: {
                        root.currentIndex = index;
                        root.activated(index);
                        popup.close();
                    }
                }
            }
        }
    }
}
