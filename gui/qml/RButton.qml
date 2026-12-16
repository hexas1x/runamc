import QtQuick
import QtQuick.Controls
import Runa 1.0

// Flat button with fully animated states; nothing comes from the stock style.
// Motion follows Material 3 Expressive: fast spatial springs, state-layer
// colour fades and a small ripple that blooms from the press point.
Item {
    id: root

    /// primary | secondary | tonal | ghost | outline | danger
    property string variant: "secondary"
    /// sm | md | lg
    property string size: "md"
    property string text: ""
    property string icon: ""
    property bool loading: false
    property bool fullWidth: false
    property color accentColor: Theme.accent

    signal clicked()

    readonly property bool primary: variant === "primary"
    readonly property bool danger: variant === "danger"
    readonly property bool ghost: variant === "ghost"
    readonly property bool tonal: variant === "tonal"
    readonly property bool outline: variant === "outline"
    readonly property bool hovered: hover.hovered && enabled
    readonly property bool down: tap.pressed && enabled

    readonly property int h: size === "sm" ? 32 : size === "lg" ? 48 : 38
    readonly property int padH: size === "sm" ? 12 : size === "lg" ? 24 : 17
    readonly property int iconSize: size === "lg" ? 18 : 15
    readonly property int radius: size === "sm" ? Theme.radiusSm
        : size === "lg" ? 14 : Theme.radiusMd

    readonly property color fg: {
        if (!enabled)
            return Theme.dim;
        if (primary)
            return Theme.accentText;
        if (danger)
            return Theme.danger;
        if (tonal || outline)
            return accentColor;
        if (ghost)
            return root.hovered ? Theme.text : Theme.muted;
        return Theme.text;
    }

    implicitWidth: Math.max(size === "lg" ? 128 : 84, row.implicitWidth + padH * 2)
    implicitHeight: h
    opacity: enabled ? 1 : 0.5
    scale: down ? 0.955 : (hovered ? 1.02 : 1)

    Behavior on scale {
        SpringAnimation {
            spring: Theme.springFastStiff
            damping: Theme.springFastDamp
            mass: Theme.springMass
        }
    }
    Behavior on opacity {
        NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
    }

    Rectangle {
        id: bg
        anchors.fill: parent
        radius: root.radius
        color: {
            if (root.primary)
                return root.hovered ? Qt.lighter(Theme.accent, 1.08) : Theme.accent;
            if (root.danger)
                return root.hovered ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.2)
                                    : Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.1);
            if (root.tonal)
                return Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b,
                               root.hovered ? 0.2 : 0.12);
            if (root.outline)
                return root.hovered
                    ? Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b, 0.1)
                    : "transparent";
            if (root.ghost)
                return root.hovered ? Qt.rgba(1, 1, 1, 0.06) : "transparent";
            return root.hovered ? Theme.surfaceAlt : Theme.surface;
        }
        border.width: root.outline ? 1 : 0
        border.color: Qt.rgba(root.accentColor.r, root.accentColor.g, root.accentColor.b,
                              root.hovered ? 0.75 : 0.5)
        antialiasing: true
        clip: true

        Behavior on color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }
        Behavior on border.color {
            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
        }

        // Press ripple: expands and fades from the tap position.
        Rectangle {
            id: ripple
            width: 140
            height: 140
            radius: 70
            color: root.primary ? Theme.accentText : root.accentColor
            opacity: 0
            scale: 0.15
            antialiasing: true

            ParallelAnimation {
                id: rippleAnim
                NumberAnimation {
                    target: ripple
                    property: "scale"
                    from: 0.15
                    to: 1
                    duration: Theme.durSlow
                    easing.type: Easing.OutCubic
                }
                SequentialAnimation {
                    NumberAnimation {
                        target: ripple
                        property: "opacity"
                        from: 0.16
                        to: 0
                        duration: Theme.durSlow
                        easing.type: Easing.OutCubic
                    }
                }
            }
        }
    }

    // Soft bloom under the primary button.
    Rectangle {
        anchors.fill: bg
        radius: bg.radius
        visible: root.primary && root.enabled
        color: "transparent"
        border.width: 1
        border.color: Qt.rgba(1, 1, 1, root.hovered ? 0.28 : 0.12)
        antialiasing: true
        Behavior on border.color {
            ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
        }
    }

    Row {
        id: row
        anchors.centerIn: parent
        spacing: 8

        RIcon {
            name: root.icon
            size: root.iconSize
            color: root.fg
            visible: root.icon !== "" && !root.loading
            anchors.verticalCenter: parent.verticalCenter
            scale: root.down ? 0.9 : 1
            Behavior on scale {
                SpringAnimation {
                    spring: Theme.springStiff
                    damping: Theme.springDamp
                    mass: Theme.springMass
                }
            }
        }
        RSpinner {
            size: root.iconSize
            color: root.fg
            visible: root.loading
            anchors.verticalCenter: parent.verticalCenter
        }
        Text {
            text: root.text
            color: root.fg
            font.pixelSize: root.size === "lg" ? Theme.fontLg : Theme.fontMd
            font.weight: root.primary || root.danger ? Font.DemiBold : Font.Medium
            visible: root.text !== ""
            anchors.verticalCenter: parent.verticalCenter
            Behavior on color {
                ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
            }
        }
    }

    HoverHandler {
        id: hover
        enabled: root.enabled
        cursorShape: Qt.PointingHandCursor
    }
    TapHandler {
        id: tap
        enabled: root.enabled
        onTapped: root.clicked()
        onPressedChanged: {
            if (tap.pressed) {
                ripple.x = tap.point.position.x - ripple.width / 2;
                ripple.y = tap.point.position.y - ripple.height / 2;
                rippleAnim.restart();
            }
        }
    }
}
