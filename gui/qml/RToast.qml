import QtQuick
import Runa 1.0

// Bottom-centre toast: springs up from below, fades out when idle.
Item {
    id: root

    property string text: ""
    property string icon: "check"
    property bool critical: false
    property bool shown: false

    anchors.horizontalCenter: parent.horizontalCenter
    anchors.bottom: parent.bottom
    anchors.bottomMargin: 28
    width: pill.width
    height: pill.height
    opacity: shown ? 1 : 0
    scale: shown ? 1 : 0.92

    function show(message, isCritical) {
        root.text = message;
        root.critical = isCritical === true;
        root.shown = true;
        hideTimer.restart();
    }

    Timer {
        id: hideTimer
        interval: 3200
        onTriggered: root.shown = false
    }

    Behavior on opacity {
        NumberAnimation {
            duration: root.shown ? Theme.durMid : Theme.durFast
            easing.type: root.shown ? Easing.OutCubic : Easing.InCubic
        }
    }
    Behavior on scale {
        SpringAnimation {
            spring: Theme.springBounceStiff
            damping: Theme.springBounceDamp + 0.1
            mass: Theme.springMass
        }
    }
    transform: Translate {
        y: root.shown ? 0 : 22
        Behavior on y {
            SpringAnimation {
                spring: Theme.springStiff
                damping: Theme.springDamp
                mass: Theme.springMass
            }
        }
    }

    Rectangle {
        id: pill
        width: content.width + 34
        height: 42
        radius: 21
        color: Theme.surfaceAlt
        border.width: 1
        border.color: root.critical
            ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.5)
            : Theme.borderHi
        antialiasing: true

        Behavior on color { ColorAnimation { duration: Theme.durFast } }
        Behavior on border.color { ColorAnimation { duration: Theme.durFast } }
        Behavior on width {
            NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }

        Row {
            id: content
            anchors.centerIn: parent
            spacing: 9
            RIcon {
                name: root.critical ? "alert" : root.icon
                size: 15
                color: root.critical ? Theme.danger : Theme.accent
                anchors.verticalCenter: parent.verticalCenter
            }
            Text {
                text: root.text
                color: Theme.text
                font.pixelSize: Theme.fontMd
                anchors.verticalCenter: parent.verticalCenter
            }
        }
    }
}
