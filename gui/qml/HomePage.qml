import QtQuick
import QtQuick.Layouts
import Runa 1.0

// Lobby: greeting, hero card for the active build, quick stats and recents.
Item {
    id: root

    property var api
    property var app
    property var builds

    readonly property var build: app.build
    readonly property string buildName: build.name || ""
    readonly property bool installed: build.installed === true
    readonly property int totalBuilds: builds ? builds.count : 0
    readonly property int readyBuilds: app.installedCount()
    property real shownMemory: api.memoryMb
    Behavior on shownMemory {
        NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutCubic }
    }

    readonly property string greeting: {
        var hour = new Date().getHours();
        if (hour < 5) return qsTr("Good night");
        if (hour < 12) return qsTr("Good morning");
        if (hour < 18) return qsTr("Good afternoon");
        return qsTr("Good evening");
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 18

        // -------------------------------------------------------------- header
        RowLayout {
            Layout.fillWidth: true
            spacing: 14

            ColumnLayout {
                spacing: 3
                Text {
                    text: root.greeting + ", " + (api.userName !== "" ? api.userName : qsTr("player"))
                    color: Theme.text
                    font.pixelSize: Theme.fontHero
                    font.weight: Font.Bold
                    font.letterSpacing: -0.4
                }
            }

            Item { Layout.fillWidth: true }

            RBadge {
                text: "OFFLINE"
                icon: "shield"
                tone: "accent"
            }
            RIconButton {
                icon: "plus"
                tone: "surface"
                iconSize: 16
                buttonSize: 36
                onClicked: app.openCreate()
            }
        }

        // ---------------------------------------------------------------- hero
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 268
            radius: Theme.radiusXl
            color: Theme.card
            border.width: 1
            border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.22)
            clip: true

            Rectangle {
                anchors.fill: parent
                radius: parent.radius
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.13) }
                    GradientStop { position: 0.42; color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.03) }
                    GradientStop { position: 1; color: "transparent" }
                }
            }

            // Decorative rings on the right: gentle breathing + slow sway.
            Item {
                id: ringArt
                width: 260
                height: parent.height
                anchors.right: parent.right
                anchors.rightMargin: 40
                opacity: 0.55

                Item {
                    id: ringStack
                    anchors.fill: parent
                    transformOrigin: Item.Center

                    SequentialAnimation on rotation {
                        loops: Animation.Infinite
                        running: true
                        NumberAnimation { from: -1.4; to: 1.4; duration: 11000; easing.type: Easing.InOutSine }
                        NumberAnimation { from: 1.4; to: -1.4; duration: 11000; easing.type: Easing.InOutSine }
                    }

                    Rectangle {
                        anchors.centerIn: parent
                        width: 300
                        height: 300
                        radius: 150
                        color: "transparent"
                        border.width: 1
                        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.25)
                        antialiasing: true
                        SequentialAnimation on scale {
                            loops: Animation.Infinite
                            running: true
                            NumberAnimation { from: 1; to: 1.035; duration: 9000; easing.type: Easing.InOutSine }
                            NumberAnimation { from: 1.035; to: 1; duration: 9000; easing.type: Easing.InOutSine }
                        }
                    }
                    Rectangle {
                        anchors.centerIn: parent
                        width: 210
                        height: 210
                        radius: 105
                        color: "transparent"
                        border.width: 1
                        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                        antialiasing: true
                    }
                    Rectangle {
                        anchors.centerIn: parent
                        width: 120
                        height: 120
                        radius: 60
                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                        antialiasing: true
                        SequentialAnimation on scale {
                            loops: Animation.Infinite
                            running: true
                            NumberAnimation { from: 1; to: 1.06; duration: 7000; easing.type: Easing.InOutSine }
                            NumberAnimation { from: 1.06; to: 1; duration: 7000; easing.type: Easing.InOutSine }
                        }
                    }
                }

                Text {
                    anchors.centerIn: parent
                    text: "R"
                    color: Theme.accent
                    font.pixelSize: 54
                    font.weight: Font.ExtraBold
                }
            }

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 26
                spacing: 10

                RowLayout {
                    spacing: 8
                    Text {
                        text: qsTr("ACTIVE BUILD")
                        color: Theme.accent
                        font.pixelSize: Theme.fontXs
                        font.weight: Font.Bold
                        font.letterSpacing: 1.4
                    }
                    Rectangle {
                        width: 34
                        height: 1
                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.4)
                    }
                    RBadge {
                        text: root.build.loader
                            ? (root.build.loader === "vanilla" ? "VANILLA" : root.build.loader.toUpperCase())
                            : "—"
                        tone: root.build.loader && root.build.loader !== "vanilla" ? "accent" : "neutral"
                        small: true
                    }
                    RBadge {
                        text: root.installed ? qsTr("INSTALLED") : qsTr("INSTALL REQUIRED")
                        tone: root.installed ? "ok" : "warn"
                        small: true
                        visible: root.buildName !== ""
                    }
                }

                Text {
                    text: root.buildName !== "" ? root.buildName
                        : (root.totalBuilds > 0 ? qsTr("Select a build") : qsTr("Create your first build"))
                    color: Theme.text
                    font.pixelSize: 30
                    font.weight: Font.Bold
                    font.letterSpacing: -0.6
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                Text {
                    text: root.buildName !== ""
                        ? "Minecraft " + (root.build.version || "—")
                            + (root.build.loaderVersion ? "  ·  NeoForge " + root.build.loaderVersion : "")
                            + "  ·  " + (root.build.installed ? qsTr("files are ready") : qsTr("will be downloaded on launch"))
                        : qsTr("A build combines a version, loader, mods and worlds in a separate folder.")
                    color: Theme.muted
                    font.pixelSize: Theme.fontMd
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }

                Item { Layout.fillHeight: true }

                RowLayout {
                    spacing: 10

                    RButton {
                        variant: "primary"
                        size: "lg"
                        icon: root.installed ? "play" : "download"
                        text: root.buildName === "" ? qsTr("Create a build")
                            : (root.installed ? qsTr("Play") : qsTr("Install"))
                        loading: api.busy
                        onClicked: {
                            if (root.buildName === "")
                                app.openCreate();
                            else if (root.installed)
                                app.playBuild(root.buildName);
                            else
                                app.installBuild(root.buildName);
                        }
                    }
                    RButton {
                        variant: "tonal"
                        size: "lg"
                        icon: "box"
                        text: qsTr("Mods")
                        visible: root.buildName !== ""
                        onClicked: app.showPage("mods")
                    }
                    RButton {
                        variant: "ghost"
                        size: "lg"
                        icon: "folder"
                        text: qsTr("Folder")
                        visible: root.buildName !== ""
                        onClicked: api.openInstanceDir(root.buildName)
                    }
                    RButton {
                        variant: "ghost"
                        size: "lg"
                        icon: "grid"
                        text: qsTr("All builds")
                        onClicked: app.showPage("library")
                    }
                }
            }
        }

        // --------------------------------------------------------------- stats
        RowLayout {
            Layout.fillWidth: true
            spacing: 14

            RCard {
                Layout.fillWidth: true
                Layout.preferredHeight: 92
                padding: 16
                interactive: false

                RowLayout {
                    anchors.fill: parent
                    spacing: 12
                    Rectangle {
                        width: 38
                        height: 38
                        radius: 11
                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                        RIcon { anchors.centerIn: parent; name: "grid"; size: 18; color: Theme.accent }
                    }
                    ColumnLayout {
                        spacing: 1
                        Text {
                            text: String(root.totalBuilds)
                            color: Theme.text
                            font.pixelSize: Theme.fontXl
                            font.weight: Font.Bold
                        }
                        Text {
                            text: qsTr("%n build(s)", "", root.totalBuilds)
                                + " · " + qsTr("%n ready", "", root.readyBuilds)
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                        }
                    }
                    Item { Layout.fillWidth: true }
                }
            }

            RCard {
                Layout.fillWidth: true
                Layout.preferredHeight: 92
                padding: 16

                RowLayout {
                    anchors.fill: parent
                    spacing: 12
                    Rectangle {
                        width: 38
                        height: 38
                        radius: 11
                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                        RIcon { anchors.centerIn: parent; name: "chip"; size: 18; color: Theme.accent }
                    }
                    ColumnLayout {
                        spacing: 1
                        Text {
                            text: (root.shownMemory / 1024).toFixed(1) + " " + qsTr("GB")
                            color: Theme.text
                            font.pixelSize: Theme.fontXl
                            font.weight: Font.Bold
                        }
                        Text { text: qsTr("game memory"); color: Theme.dim; font.pixelSize: Theme.fontXs }
                    }
                    Item { Layout.fillWidth: true }
                }
            }
        }

        // -------------------------------------------------------------- recents
        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: qsTr("Recent builds")
                color: Theme.text
                font.pixelSize: Theme.fontLg
                font.weight: Font.DemiBold
            }
            Item { Layout.fillWidth: true }
            RButton {
                variant: "ghost"
                size: "sm"
                text: qsTr("All builds")
                icon: "chevronRight"
                onClicked: app.showPage("library")
            }
        }

        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            ListView {
                id: recents
                anchors.fill: parent
                orientation: ListView.Horizontal
                spacing: 14
                clip: true
                cacheBuffer: 400
                model: root.builds
                visible: root.totalBuilds > 0
                boundsBehavior: Flickable.StopAtBounds

                add: Transition {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "scale"; from: 0.9; to: 1; duration: Theme.durSlow; easing.type: Easing.OutBack; easing.overshoot: 1.08 }
                }
                remove: Transition {
                    NumberAnimation { property: "opacity"; to: 0; duration: Theme.durFast; easing.type: Easing.InCubic }
                }
                displaced: Transition {
                    NumberAnimation { property: "x"; duration: Theme.durMid; easing.type: Easing.OutCubic }
                }

                delegate: RBuildCard {
                    width: 268
                    height: Math.min(196, recents.height)
                    build: ({
                        name: model.name,
                        version: model.version,
                        loader: model.loader,
                        loaderVersion: model.loaderVersion,
                        installed: model.installed
                    })
                    seed: model.accentSeed || 0
                    active: model.name === api.selectedInstance
                    onActivated: api.selectInstance(model.name)
                    onLaunch: {
                        api.selectInstance(model.name);
                        if (model.installed)
                            app.playBuild(model.name);
                        else
                            app.installBuild(model.name);
                    }
                }
            }

            Rectangle {
                anchors.fill: parent
                radius: Theme.radiusLg
                color: Theme.surface
                border.width: 1
                border.color: Theme.border
                antialiasing: true
                visible: opacity > 0.01
                opacity: root.totalBuilds === 0 ? 1 : 0
                scale: 0.97 + 0.03 * opacity
                Behavior on opacity {
                    NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                }

                ColumnLayout {
                    anchors.centerIn: parent
                    spacing: 10
                    RIcon { Layout.alignment: Qt.AlignHCenter; name: "sparkles"; size: 30; color: Theme.accent }
                    Text {
                        text: qsTr("No builds yet")
                        color: Theme.text
                        font.pixelSize: Theme.fontXl
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: qsTr("Create a build: version, loader and a folder for mods.")
                        color: Theme.muted
                        font.pixelSize: Theme.fontMd
                    }
                    RButton {
                        Layout.alignment: Qt.AlignHCenter
                        variant: "primary"
                        icon: "plus"
                        text: qsTr("Create a build")
                        onClicked: app.openCreate()
                    }
                }
            }
        }
    }
}
