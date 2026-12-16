import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import Runa 1.0

// Launcher settings: profile, performance, downloads, look, about.
Item {
    id: root

    property var api
    property var app

    readonly property var accents: [
        { name: "Mint", value: "#6ee7a8" },
        { name: "Sky", value: "#6bb8ff" },
        { name: "Lilac", value: "#a78bfa" },
        { name: "Peach", value: "#f9a37a" },
        { name: "Lime", value: "#c3e88d" },
        { name: "Rose", value: "#f27676" }
    ]

    // Smoothly animated copy of the slider value used by the label.
    property real shownMemory: memorySlider.value
    Behavior on shownMemory {
        NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
    }

    function applyAccent(value) {
        api.applyAccent(value);
        Theme.accent = value;
    }

    onApiChanged: {
        if (api.accent !== "")
            Theme.accent = api.accent;
    }

    Timer {
        id: memoryDebounce
        interval: 350
        onTriggered: api.applyMemory(memorySlider.value)
    }

    Component.onCompleted: {
        if (api.scroll > 0)
            flick.contentY = api.scroll;
    }

    Flickable {
        id: flick
        anchors.fill: parent
        contentWidth: width
        contentHeight: column.height + 24
        clip: true
        boundsBehavior: Flickable.StopAtBounds

        ScrollBar.vertical: ScrollBar {
            id: settingsScroll
            policy: ScrollBar.AsNeeded
            width: 8
            contentItem: Rectangle {
                implicitWidth: 6
                radius: 3
                color: settingsScroll.pressed
                    ? Theme.borderHi
                    : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.35)
                Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
            }
            background: Item {}
        }

        ColumnLayout {
            id: column
            width: flick.width - 18
            spacing: 16

            // ------------------------------------------------------------- head
            RowLayout {
                Layout.fillWidth: true
                spacing: 12
                ColumnLayout {
                    spacing: 3
                    Text {
                        text: qsTr("Settings")
                        color: Theme.text
                        font.pixelSize: Theme.fontHero
                        font.weight: Font.Bold
                        font.letterSpacing: -0.4
                    }
                }
                Item { Layout.fillWidth: true }
                RButton {
                    variant: "ghost"
                    size: "sm"
                    icon: "folder"
                    text: qsTr("Data directory")
                    onClicked: api.openDataDir()
                }
            }

            // ---------------------------------------------------------- profile
            RCard {
                Layout.fillWidth: true
                Layout.preferredHeight: 128
                padding: 20

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 12

                    RowLayout {
                        spacing: 10
                        Rectangle {
                            width: 34
                            height: 34
                            radius: 10
                            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                            RIcon { anchors.centerIn: parent; name: "user"; size: 17; color: Theme.accent }
                        }
                        ColumnLayout {
                            spacing: 1
                            Text { text: qsTr("Profile"); color: Theme.text; font.pixelSize: Theme.fontLg; font.weight: Font.DemiBold }
                        }
                        Item { Layout.fillWidth: true }
                        RBadge { text: "OFFLINE"; tone: "accent"; small: true }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12

                        RTextField {
                            id: nameField
                            Layout.preferredWidth: 240
                            icon: "user"
                            placeholder: qsTr("Player name")
                            text: api.userName
                            onAccepted: {
                                var value = text.trim();
                                if (value !== "" && value !== api.userName)
                                    api.setUser(value);
                            }
                        }
                        RTextField {
                            Layout.fillWidth: true
                            icon: "lock"
                            readOnly: true
                            suffix: "UUID v3"
                            text: api.playerUuid
                        }
                        RButton {
                            variant: "secondary"
                            icon: "check"
                            text: qsTr("Save")
                            onClicked: {
                                var value = nameField.text.trim();
                                if (value === "") {
                                    app.toast(qsTr("Player name cannot be empty"), true);
                                    return;
                                }
                                api.setUser(value);
                                app.toast(qsTr("Profile saved"));
                            }
                        }
                    }
                }
            }

            // ------------------------------------------------------ performance
            RCard {
                Layout.fillWidth: true
                Layout.preferredHeight: 180
                padding: 20

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 14

                    RowLayout {
                        spacing: 10
                        Rectangle {
                            width: 34
                            height: 34
                            radius: 10
                            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                            RIcon { anchors.centerIn: parent; name: "chip"; size: 17; color: Theme.accent }
                        }
                        ColumnLayout {
                            spacing: 1
                            Text { text: qsTr("Performance"); color: Theme.text; font.pixelSize: Theme.fontLg; font.weight: Font.DemiBold }
                        }
                        Item { Layout.fillWidth: true }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        RowLayout {
                            width: parent.width
                            Text { text: qsTr("Game memory"); color: Theme.muted; font.pixelSize: Theme.fontSm }
                            Item { Layout.fillWidth: true }
                            Text {
                                text: Math.round(root.shownMemory) + " " + qsTr("MB")
                                color: Theme.text
                                font.pixelSize: Theme.fontSm
                                font.weight: Font.DemiBold
                            }
                        }
                        RSlider {
                            id: memorySlider
                            Layout.fillWidth: true
                            from: 1024
                            to: api.maxMemoryMb
                            stepSize: 512
                            value: api.memoryMb
                            onMoved: memoryDebounce.restart()
                        }
                        RowLayout {
                            width: parent.width
                            Repeater {
                                model: [2048, 4096, 8192, 12288, 16384]
                                delegate: RButton {
                                    variant: "ghost"
                                    size: "sm"
                                    visible: modelData <= root.api.maxMemoryMb
                                    text: Math.round(modelData / 1024) + " " + qsTr("GB")
                                    onClicked: {
                                        memorySlider.value = modelData;
                                        api.applyMemory(modelData);
                                    }
                                }
                            }
                            Item { Layout.fillWidth: true }
                        }
                    }
                }
            }

            // -------------------------------------------------------- downloads
            RCard {
                Layout.fillWidth: true
                Layout.preferredHeight: 218
                padding: 20

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 12

                    RowLayout {
                        spacing: 10
                        Rectangle {
                            width: 34
                            height: 34
                            radius: 10
                            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                            RIcon { anchors.centerIn: parent; name: "download"; size: 17; color: Theme.accent }
                        }
                        ColumnLayout {
                            spacing: 1
                            Text { text: qsTr("Downloads and data"); color: Theme.text; font.pixelSize: Theme.fontLg; font.weight: Font.DemiBold }
                        }
                        Item { Layout.fillWidth: true }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: qsTr("Game assets"); color: Theme.text; font.pixelSize: Theme.fontMd }
                            Text { text: qsTr("Sounds and textures. Without them the game starts but stays silent."); color: Theme.dim; font.pixelSize: Theme.fontXs }
                        }
                        RSwitch {
                            checked: api.withAssets
                            onToggled: function (value) { api.applyAssets(value); }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text { text: qsTr("Snapshots in version list"); color: Theme.text; font.pixelSize: Theme.fontMd }
                            Text { text: qsTr("Show Minecraft test builds"); color: Theme.dim; font.pixelSize: Theme.fontXs }
                        }
                        RSwitch {
                            checked: api.snapshots
                            onToggled: function (value) { api.applySnapshots(value); }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        RTextField {
                            Layout.fillWidth: true
                            readOnly: true
                            icon: "folder"
                            text: api.rootPath
                        }
                        RButton {
                            variant: "secondary"
                            icon: "external"
                            text: qsTr("Open")
                            onClicked: api.openDataDir()
                        }
                        RButton {
                            variant: "ghost"
                            icon: "terminal"
                            text: qsTr("Log")
                            onClicked: app.logOpen = "log"
                        }
                    }
                }
            }

            // -------------------------------------------------------- appearance
            RCard {
                Layout.fillWidth: true
                Layout.preferredHeight: 280
                padding: 20

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 14

                    RowLayout {
                        spacing: 10
                        Rectangle {
                            width: 34
                            height: 34
                            radius: 10
                            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                            RIcon { anchors.centerIn: parent; name: "sparkles"; size: 17; color: Theme.accent }
                        }
                        ColumnLayout {
                            spacing: 1
                            Text { text: qsTr("Appearance"); color: Theme.text; font.pixelSize: Theme.fontLg; font.weight: Font.DemiBold }
                        }
                        Item { Layout.fillWidth: true }
                        RButton {
                            variant: "ghost"
                            size: "sm"
                            icon: "refresh"
                            text: qsTr("Reset")
                            onClicked: {
                                root.applyAccent("#6ee7a8");
                                root.app.toast(qsTr("Accent reset"));
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Repeater {
                            model: root.accents
                            delegate: Item {
                                id: swatch
                                width: 36
                                height: 36
                                readonly property bool selected: root.api.accent === modelData.value
                                    || (root.api.accent === "" && Theme.accent === modelData.value)
                                scale: swatchTap.pressed ? 0.88 : (swatchHover.hovered ? 1.12 : 1)
                                Behavior on scale {
                                    SpringAnimation {
                                        spring: Theme.springBounceStiff
                                        damping: Theme.springBounceDamp
                                        mass: Theme.springMass
                                    }
                                }
                                Rectangle {
                                    anchors.fill: parent
                                    radius: 18
                                    color: modelData.value
                                    border.width: 2
                                    border.color: swatch.selected ? Theme.text : "transparent"
                                    antialiasing: true
                                    Behavior on border.color {
                                        ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                                    }
                                    RIcon {
                                        anchors.centerIn: parent
                                        name: "check"
                                        size: 15
                                        weight: 2.6
                                        color: "#0b0c10"
                                        visible: opacity > 0.01
                                        opacity: swatch.selected ? 1 : 0
                                        scale: swatch.selected ? 1 : 0.4
                                        Behavior on opacity {
                                            NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                                        }
                                        Behavior on scale {
                                            SpringAnimation {
                                                spring: Theme.springBounceStiff
                                                damping: Theme.springBounceDamp
                                                mass: Theme.springMass
                                            }
                                        }
                                    }
                                }
                                HoverHandler { id: swatchHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler {
                                    id: swatchTap
                                    onTapped: {
                                        root.applyAccent(modelData.value);
                                        root.app.toast(qsTr("Accent: %1").arg(modelData.name));
                                    }
                                }
                            }
                        }

                        Item { Layout.fillWidth: true }

                        RTextField {
                            id: accentField
                            Layout.preferredWidth: 140
                            icon: "sparkles"
                            placeholder: "#6ee7a8"
                            onAccepted: {
                                if (/^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$/.test(text)) {
                                    root.applyAccent(text);
                                    root.app.toast(qsTr("Accent saved"));
                                } else {
                                    root.app.toast(qsTr("Expected a colour like #6ee7a8"), true);
                                }
                            }
                        }
                        RButton {
                            variant: "secondary"
                            icon: "check"
                            text: qsTr("Apply")
                            onClicked: accentField.accepted()
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.border
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                text: qsTr("Boot animation")
                                color: Theme.text
                                font.pixelSize: Theme.fontMd
                            }
                            Text {
                                text: qsTr("Short animated start-up. Turn it off to open the lobby instantly.")
                                color: Theme.dim
                                font.pixelSize: Theme.fontXs
                            }
                        }
                        RSwitch {
                            checked: api.splashEnabled
                            onToggled: function (value) {
                                api.applySplash(value);
                                app.toast(value ? qsTr("Boot animation on")
                                                : qsTr("Boot animation off"));
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.border
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                text: qsTr("Window frame")
                                color: Theme.text
                                font.pixelSize: Theme.fontMd
                            }
                            Text {
                                text: qsTr("Qt: frameless window with Runa's own title bar. GTK: native window frame.")
                                color: Theme.dim
                                font.pixelSize: Theme.fontXs
                            }
                        }
                        RSegmented {
                            Layout.preferredWidth: 256
                            options: [qsTr("Auto"), "Qt", "GTK"]
                            currentIndex: api.windowFrame === "gtk" ? 2
                                : (api.windowFrame === "qt" ? 1 : 0)
                            onActivated: function (index) {
                                api.applyWindowFrame(index === 2 ? "gtk"
                                                    : (index === 1 ? "qt" : "auto"));
                                app.toast(index === 2 ? qsTr("Window frame: GTK")
                                          : (index === 1 ? qsTr("Window frame: Qt")
                                                         : qsTr("Window frame: auto")));
                            }
                        }
                    }
                }
            }

            // ------------------------------------------------------------ language
            RCard {
                Layout.fillWidth: true
                Layout.preferredHeight: 132
                padding: 20

                ColumnLayout {
                    anchors.fill: parent
                    spacing: 12

                    RowLayout {
                        spacing: 10
                        Rectangle {
                            width: 34
                            height: 34
                            radius: 10
                            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                            RIcon { anchors.centerIn: parent; name: "globe"; size: 17; color: Theme.accent }
                        }
                        ColumnLayout {
                            spacing: 1
                            Text { text: qsTr("Language"); color: Theme.text; font.pixelSize: Theme.fontLg; font.weight: Font.DemiBold }
                            Text {
                                text: qsTr("Interface language. Auto follows the system locale.")
                                color: Theme.dim
                                font.pixelSize: Theme.fontXs
                            }
                        }
                        Item { Layout.fillWidth: true }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        RSegmented {
                            Layout.preferredWidth: 340
                            options: [qsTr("Auto"), "English", "Русский"]
                            currentIndex: api.languagePref === "en" ? 1
                                : (api.languagePref === "ru" ? 2 : 0)
                            onActivated: function (index) {
                                api.applyLanguage(index === 1 ? "en" : (index === 2 ? "ru" : "auto"));
                            }
                        }
                        Item { Layout.fillWidth: true }
                        RBadge {
                            text: api.language.toUpperCase()
                            tone: "accent"
                            small: true
                        }
                    }
                }
            }

            // ------------------------------------------------------------- about
            RCard {
                Layout.fillWidth: true
                Layout.preferredHeight: 112
                padding: 20

                RowLayout {
                    anchors.fill: parent
                    spacing: 14

                    Rectangle {
                        width: 44
                        height: 44
                        radius: 13
                        gradient: Gradient {
                            orientation: Gradient.Horizontal
                            GradientStop { position: 0; color: Theme.accent }
                            GradientStop { position: 1; color: Qt.hsla((Theme.accent.hslHue + 0.1) % 1.0, 0.65, 0.55, 1) }
                        }
                        Text {
                            anchors.centerIn: parent
                            text: "R"
                            color: Theme.accentText
                            font.pixelSize: 22
                            font.weight: Font.ExtraBold
                        }
                    }

                    ColumnLayout {
                        spacing: 2
                        Text {
                            text: "Runa " + api.version
                            color: Theme.text
                            font.pixelSize: Theme.fontLg
                            font.weight: Font.DemiBold
                        }
                        Text {
                            text: qsTr("Offline Minecraft launcher · GPL-3.0-or-later")
                            color: Theme.muted
                            font.pixelSize: Theme.fontSm
                        }
                    }

                    Item { Layout.fillWidth: true }

                    ColumnLayout {
                        spacing: 2
                        Text { text: qsTr("Data directory"); color: Theme.dim; font.pixelSize: Theme.fontXs }
                        Text {
                            text: api.rootPath
                            color: Theme.muted
                            font.pixelSize: Theme.fontSm
                            elide: Text.ElideMiddle
                            Layout.maximumWidth: 360
                        }
                        Text { text: qsTr("Config"); color: Theme.dim; font.pixelSize: Theme.fontXs; Layout.topMargin: 4 }
                        Text {
                            text: api.configPath
                            color: Theme.muted
                            font.pixelSize: Theme.fontSm
                            elide: Text.ElideMiddle
                            Layout.maximumWidth: 360
                        }
                    }
                }
            }
        }
    }
}
