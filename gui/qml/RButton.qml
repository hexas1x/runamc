import QtQuick
import QtQuick.Controls

// Flat button that follows the Runa palette instead of the stock style.
Button {
    id: control

    /// "primary" — accent action; "secondary" — surface; "ghost" — borderless.
    property string tone: "secondary"
    property bool compact: false

    readonly property bool primary: tone === "primary"
    readonly property bool ghost: tone === "ghost"

    hoverEnabled: true
    padding: 0
    font.pixelSize: compact ? 12 : 13
    font.weight: Font.Medium

    implicitHeight: compact ? 28 : 34
    implicitWidth: Math.max(primary ? 104 : 88, label.implicitWidth + 30)
    scale: control.pressed && control.enabled ? 0.97 : 1

    Behavior on scale {
        NumberAnimation { duration: 90 }
    }

    contentItem: Text {
        id: label
        text: control.text
        font: control.font
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
        elide: Text.ElideRight
        color: !control.enabled
            ? "#5d6773"
            : control.primary ? "#08120d" : "#e6edf3"
    }

    background: Rectangle {
        radius: 9
        border.width: control.ghost ? 0 : 1
        border.color: control.hovered ? "#2b3946" : "#1b232d"
        color: {
            if (!control.enabled)
                return "#141a21";
            if (control.primary)
                return control.hovered ? "#8bf3bd" : "#6ee7a8";
            if (control.ghost)
                return control.hovered ? "#18212b" : "transparent";
            return control.hovered ? "#1c2632" : "#151d26";
        }
    }
}
