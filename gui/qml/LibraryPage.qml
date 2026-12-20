import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Runa 1.0

// Build library: searchable card grid plus a toolbar acting on the selection.
Item {
    id: root

    property var api
    property var app
    property var builds

    property string query: ""
    property string selected: api.selectedInstance

    readonly property bool hasSelection: selected !== ""
    readonly property var selectedBuild: hasSelection ? app.findBuild(selected) : ({})
    readonly property bool selectedInstalled: selectedBuild.installed === true

    ListModel { id: filtered }

    function rebuild() {
        filtered.clear();
        var needle = root.query.trim().toLowerCase();
        if (!root.builds)
            return;
        for (var i = 0; i < root.builds.count; ++i) {
            var row = root.builds.get(i);
            var haystack = (row.name + " " + row.version + " " + row.loader).toLowerCase();
            if (needle === "" || haystack.indexOf(needle) >= 0)
                filtered.append(row);
        }
    }

    Component.onCompleted: rebuild()
    onQueryChanged: rebuild()
    Connections {
        target: root.builds
        function onCountChanged() { root.rebuild(); }
    }
    Connections {
        target: root.api
        function onInstancesJsonChanged() { root.rebuild(); }
        function onSelectedInstanceChanged() {
            root.selected = root.api.selectedInstance;
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 16

        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            ColumnLayout {
                spacing: 3
                Text {
                    text: qsTr("Builds")
                    color: Theme.text
                    font.pixelSize: Theme.fontHero
                    font.weight: Font.Bold
                    font.letterSpacing: -0.4
                }
            }

            Item { Layout.fillWidth: true }

            RTextField {
                id: searchField
                Layout.preferredWidth: 260
                icon: "search"
                placeholder: qsTr("Search builds…")
                onEdited: function (value) { root.query = value; }
            }
            RButton {
                variant: "primary"
                icon: "plus"
                text: qsTr("New")
                onClicked: app.openCreate()
            }
        }

        // ------------------------------------------------------------ toolbar
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 58
            radius: Theme.radiusMd
            color: Theme.surface
            border.width: 1
            border.color: root.hasSelection ? Theme.borderHi : Theme.border
            antialiasing: true

            Behavior on border.color {
                ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 10
                spacing: 8

                RIcon {
                    name: "box"
                    size: 16
                    scale: root.hasSelection ? 1.08 : 1
                    color: root.hasSelection ? Theme.accent : Theme.dim
                    Behavior on color { ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic } }
                    Behavior on scale {
                        SpringAnimation {
                            spring: Theme.springBounceStiff
                            damping: Theme.springBounceDamp + 0.15
                            mass: Theme.springMass
                        }
                    }
                }
                ColumnLayout {
                    spacing: 0
                    Text {
                        text: root.hasSelection ? root.selected : qsTr("Nothing selected")
                        color: Theme.text
                        font.pixelSize: Theme.fontMd
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: root.hasSelection
                            ? "Minecraft " + (root.selectedBuild.version || "")
                                + " · " + (root.selectedBuild.loader || "")
                            : qsTr("Click a build card")
                        color: Theme.dim
                        font.pixelSize: Theme.fontXs
                    }
                }

                Item { Layout.fillWidth: true }

                RButton {
                    variant: "primary"
                    size: "sm"
                    icon: root.selectedInstalled ? "play" : "download"
                    text: root.selectedInstalled ? qsTr("Play") : qsTr("Install")
                    enabled: root.hasSelection && !api.busy
                    onClicked: {
                        if (!root.hasSelection)
                            return;
                        if (root.selectedInstalled)
                            app.playBuild(root.selected);
                        else
                            app.installBuild(root.selected);
                    }
                }
                RButton {
                    variant: "secondary"
                    size: "sm"
                    icon: "layers"
                    text: qsTr("Content")
                    enabled: root.hasSelection
                    onClicked: app.showPage("content")
                }
                RIconButton {
                    icon: "folder"
                    tone: "surface"
                    enabled: root.hasSelection
                    onClicked: api.openInstanceDir(root.selected)
                }
                RIconButton {
                    icon: "trash"
                    tone: "danger"
                    enabled: root.hasSelection
                    onClicked: app.confirmRemove(root.selected)
                }
            }
        }

        // --------------------------------------------------------------- grid
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            GridView {
                id: grid
                anchors.fill: parent
                visible: filtered.count > 0
                clip: true
                cellWidth: 282
                cellHeight: 210
                cacheBuffer: 400
                model: filtered
                boundsBehavior: Flickable.StopAtBounds

                ScrollBar.vertical: ScrollBar {
                    id: gridScroll
                    policy: ScrollBar.AsNeeded
                    width: 8
                    contentItem: Rectangle {
                        implicitWidth: 6
                        radius: 3
                        color: gridScroll.pressed
                            ? Theme.borderHi
                            : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.35)
                        Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                    }
                    background: Item {}
                }

                add: Transition {
                    NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "scale"; from: 0.9; to: 1; duration: Theme.durSlow; easing.type: Easing.OutBack; easing.overshoot: 1.08 }
                }
                remove: Transition {
                    NumberAnimation { property: "opacity"; to: 0; duration: Theme.durFast; easing.type: Easing.InCubic }
                    NumberAnimation { property: "scale"; to: 0.92; duration: Theme.durFast; easing.type: Easing.InCubic }
                }
                displaced: Transition {
                    NumberAnimation { property: "x"; duration: Theme.durMid; easing.type: Easing.OutCubic }
                    NumberAnimation { property: "y"; duration: Theme.durMid; easing.type: Easing.OutCubic }
                }

                delegate: RBuildCard {
                    width: 268
                    height: 196
                    build: ({
                        name: model.name,
                        version: model.version,
                        loader: model.loader,
                        loaderVersion: model.loaderVersion,
                        installed: model.installed
                    })
                    seed: model.accentSeed || 0
                    active: model.name === api.selectedInstance
                    onActivated: {
                        api.selectInstance(model.name);
                        root.selected = model.name;
                    }
                    onLaunch: {
                        api.selectInstance(model.name);
                        root.selected = model.name;
                        if (model.installed)
                            app.playBuild(model.name);
                        else
                            app.installBuild(model.name);
                    }
                }
            }

            ColumnLayout {
                anchors.centerIn: parent
                spacing: 10
                visible: opacity > 0.01
                opacity: filtered.count === 0 ? 1 : 0
                scale: 0.96 + 0.04 * opacity
                Behavior on opacity {
                    NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                }
                RIcon {
                    Layout.alignment: Qt.AlignHCenter
                    name: root.query !== "" ? "search" : "sparkles"
                    size: 30
                    color: Theme.dim
                }
                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: root.query !== ""
                        ? qsTr("Nothing found for “%1”").arg(root.query)
                        : qsTr("No builds yet")
                    color: Theme.muted
                    font.pixelSize: Theme.fontLg
                }
                RButton {
                    Layout.alignment: Qt.AlignHCenter
                    variant: root.query !== "" ? "ghost" : "primary"
                    icon: root.query !== "" ? "close" : "plus"
                    text: root.query !== "" ? qsTr("Clear search") : qsTr("Create your first build")
                    onClicked: {
                        if (root.query !== "") {
                            searchField.text = "";
                            root.query = "";
                        }
                        else
                            app.openCreate();
                    }
                }
            }
        }
    }
}
