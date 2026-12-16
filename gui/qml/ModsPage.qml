import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import Runa 1.0

// Modrinth browser for the selected build: search, multi-select, install, remove.
Item {
    id: root

    property var api
    property var app
    property var installed
    property var results
    property var pending

    property int tab: 0
    property int pendingRev: 0
    property string pendingFile: ""

    readonly property int pendingCount: pending ? pending.count : 0
    readonly property int installedCount: installed ? installed.count : 0
    readonly property bool vanilla: api ? (api.selectedLoader === "" || api.selectedLoader === "vanilla") : true
    readonly property bool hasBuild: api ? api.selectedInstance !== "" : false

    function notify(message, critical) {
        if (app && typeof app.toast === "function")
            app.toast(message, critical === true);
    }

    function pendingIndex(slug) {
        if (!pending)
            return -1;
        for (var i = 0; i < pending.count; ++i)
            if (pending.get(i).slug === slug)
                return i;
        return -1;
    }

    function pendingContains(slug) {
        return pendingIndex(slug) >= 0;
    }

    function isSelected(slug) {
        // pendingRev keeps delegate bindings live when the selection changes.
        var rev = root.pendingRev;
        return rev >= 0 && pendingContains(slug);
    }

    function togglePending(slug, title) {
        if (!pending)
            return;
        var index = pendingIndex(slug);
        if (index >= 0)
            pending.remove(index);
        else
            pending.append({ slug: slug, title: title });
        root.pendingRev += 1;
    }

    function runSearch() {
        if (!api)
            return;
        var query = searchField.text.trim();
        if (query === "") {
            root.notify(qsTr("Enter a search query"), true);
            return;
        }
        api.searchMods(query);
    }

    function installSelected() {
        if (pendingCount === 0)
            return;
        if (vanilla) {
            notify(qsTr("Mods are supported only by builds with a loader (NeoForge)"), true);
            return;
        }
        var slugs = [];
        for (var i = 0; i < pending.count; ++i)
            slugs.push(pending.get(i).slug);
        api.installMods(JSON.stringify(slugs));
    }

    function fmtDownloads(count) {
        if (count >= 1000000)
            return (count / 1000000).toFixed(1) + "M";
        if (count >= 1000)
            return (count / 1000).toFixed(1) + "k";
        return String(count);
    }

    Connections {
        target: root.api
        function onSelectedInstanceChanged() {
            if (root.pending) {
                root.pending.clear();
                root.pendingRev += 1;
            }
            if (root.api.selectedInstance !== "")
                root.api.refreshMods();
        }
    }

    Component.onCompleted: {
        if (api && api.startPage === "mods-installed")
            root.tab = 1;
        if (api && api.selectedInstance !== "")
            api.refreshMods();
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 14

        // -------------------------------------------------------------- header
        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                spacing: 3
                Text {
                    text: qsTr("Mods")
                    color: Theme.text
                    font.pixelSize: Theme.fontHero
                    font.weight: Font.Bold
                    font.letterSpacing: -0.4
                }
            }

            Item { Layout.fillWidth: true }

            RButton {
                variant: "ghost"
                icon: "folder"
                text: qsTr("Mods folder")
                onClicked: api.openModsDir()
            }
            RButton {
                variant: "secondary"
                icon: "refresh"
                text: qsTr("Refresh")
                onClicked: api.refreshMods()
            }
        }

        // ------------------------------------------------------- build context
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 58
            radius: Theme.radiusLg
            color: Theme.surface
            border.width: 1
            border.color: root.vanilla ? Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.35)
                                       : Theme.border

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 16
                spacing: 10

                Rectangle {
                    width: 34
                    height: 34
                    radius: 10
                    color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.12)
                    RIcon { anchors.centerIn: parent; name: "box"; size: 17; color: Theme.accent }
                }

                ColumnLayout {
                    spacing: 1
                    Text {
                        text: root.hasBuild ? api.selectedInstance : qsTr("No build selected")
                        color: Theme.text
                        font.pixelSize: Theme.fontMd
                        font.weight: Font.DemiBold
                    }
                    Text {
                        text: root.vanilla
                            ? qsTr("Vanilla builds do not load mods")
                            : qsTr("NeoForge · mods are placed in the build folder")
                        color: root.vanilla ? Theme.warning : Theme.dim
                        font.pixelSize: Theme.fontXs
                    }
                }

                Item { Layout.fillWidth: true }

                RBadge {
                    text: root.vanilla ? "VANILLA" : api.selectedLoader.toUpperCase()
                    tone: root.vanilla ? "warn" : "accent"
                    small: true
                }
                RBadge {
                    text: "MODRINTH"
                    tone: "neutral"
                    small: true
                }
            }
        }

        // ---------------------------------------------------------------- tabs
        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            RSegmented {
                Layout.preferredWidth: 340
                options: [qsTr("Search"), qsTr("Installed · %1").arg(root.installedCount)]
                currentIndex: root.tab
                onActivated: function (index) { root.tab = index; }
            }

            Item { Layout.fillWidth: true }

            RBadge {
                visible: root.pendingCount > 0 && root.tab === 0
                text: qsTr("Selected: %1").arg(root.pendingCount)
                tone: "accent"
            }
        }

        // ----------------------------------------------------------- tabs host
        Item {
            id: tabHost
            Layout.fillWidth: true
            Layout.fillHeight: true

        // ----------------------------------------------------------- search tab
        Item {
            anchors.fill: parent
            opacity: root.tab === 0 ? 1 : 0
            visible: opacity > 0.01
            enabled: root.tab === 0
            transform: Translate { y: (1 - opacity) * 10 }
            Behavior on opacity {
                NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
            }

            ColumnLayout {
                anchors.fill: parent
                spacing: 12

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 10

                    RTextField {
                        id: searchField
                        Layout.fillWidth: true
                        Layout.preferredHeight: 40
                        icon: "search"
                        placeholder: qsTr("Search mods on Modrinth — e.g. “create” or “sodium”")
                        onAccepted: root.runSearch()
                    }
                    RButton {
                        variant: "primary"
                        size: "md"
                        icon: "search"
                        text: qsTr("Search")
                        onClicked: root.runSearch()
                    }
                }

                Item {
                    Layout.fillWidth: true
                    Layout.fillHeight: true

                    ListView {
                        id: resultList
                        anchors.fill: parent
                        visible: root.results && root.results.count > 0
                        clip: true
                        spacing: 8
                        cacheBuffer: 400
                        boundsBehavior: Flickable.StopAtBounds
                        model: root.results

                        ScrollBar.vertical: ScrollBar {
                            id: modScroll
                            policy: ScrollBar.AsNeeded
                            width: 8
                            contentItem: Rectangle {
                                implicitWidth: 6
                                radius: 3
                                color: modScroll.pressed
                                    ? Theme.borderHi
                                    : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.35)
                                Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                            }
                            background: Item {}
                        }

                        add: Transition {
                            NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                            NumberAnimation { property: "scale"; from: 0.96; to: 1; duration: Theme.durSlow; easing.type: Easing.OutBack; easing.overshoot: 1.05 }
                        }
                        remove: Transition {
                            NumberAnimation { property: "opacity"; to: 0; duration: Theme.durFast; easing.type: Easing.InCubic }
                        }
                        displaced: Transition {
                            NumberAnimation { property: "y"; duration: Theme.durMid; easing.type: Easing.OutCubic }
                        }

                        delegate: Item {
                            id: hitRow
                            width: resultList.width
                            height: 84

                            readonly property bool selected: root.isSelected(model.slug)
                            readonly property bool down: rowTap.pressed
                            scale: down ? 0.988 : 1
                            Behavior on scale {
                                SpringAnimation {
                                    spring: Theme.springFastStiff
                                    damping: Theme.springFastDamp
                                    mass: Theme.springMass
                                }
                            }

                            Rectangle {
                                anchors.fill: parent
                                anchors.rightMargin: 8
                                radius: Theme.radiusLg
                                color: hitRow.selected
                                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.1)
                                    : (rowHover.hovered ? Theme.surfaceAlt : Theme.card)
                                border.width: 1
                                border.color: hitRow.selected
                                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.5)
                                    : (rowHover.hovered ? Theme.borderHi : Theme.border)
                                antialiasing: true

                                Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                Behavior on border.color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 14
                                    anchors.rightMargin: 14
                                    spacing: 12

                                    Rectangle {
                                        width: 42
                                        height: 42
                                        radius: 12
                                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b,
                                                       hitRow.selected ? 0.22 : 0.12)
                                        Text {
                                            anchors.centerIn: parent
                                            text: (model.title || "?").charAt(0).toUpperCase()
                                            color: Theme.accent
                                            font.pixelSize: 18
                                            font.weight: Font.Bold
                                        }
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2

                                        RowLayout {
                                            spacing: 8
                                            Text {
                                                text: model.title || model.slug || ""
                                                color: Theme.text
                                                font.pixelSize: Theme.fontMd
                                                font.weight: Font.DemiBold
                                                elide: Text.ElideRight
                                                Layout.maximumWidth: 420
                                            }
                                            RBadge {
                                                text: model.slug || ""
                                                small: true
                                            }
                                        }
                                        Text {
                                            Layout.fillWidth: true
                                            text: model.description || ""
                                            color: Theme.muted
                                            font.pixelSize: Theme.fontSm
                                            elide: Text.ElideRight
                                            maximumLineCount: 1
                                        }
                                        Text {
                                            text: qsTr("%1 downloads").arg(model.downloads || 0)
                                            color: Theme.dim
                                            font.pixelSize: Theme.fontXs
                                        }
                                    }

                                    Rectangle {
                                        width: 24
                                        height: 24
                                        radius: 12
                                        color: hitRow.selected ? Theme.accent : "transparent"
                                        border.width: 1
                                        border.color: hitRow.selected ? Theme.accent : Theme.borderHi
                                        scale: hitRow.selected ? 1.04 : 1
                                        antialiasing: true

                                        Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                        Behavior on border.color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                        Behavior on scale {
                                            SpringAnimation {
                                                spring: Theme.springBounceStiff
                                                damping: Theme.springBounceDamp
                                                mass: Theme.springMass
                                            }
                                        }

                                        RIcon {
                                            anchors.centerIn: parent
                                            name: "check"
                                            size: 13
                                            weight: 2.6
                                            color: Theme.accentText
                                            visible: opacity > 0.01
                                            opacity: hitRow.selected ? 1 : 0
                                            scale: hitRow.selected ? 1 : 0.4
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
                                }
                            }

                            HoverHandler { id: rowHover; cursorShape: Qt.PointingHandCursor }
                            TapHandler {
                                id: rowTap
                                onTapped: root.togglePending(model.slug, model.title)
                            }
                        }
                    }

                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 10
                        visible: !root.results || root.results.count === 0

                        RIcon {
                            Layout.alignment: Qt.AlignHCenter
                            name: "sparkles"
                            size: 32
                            color: Theme.accent
                        }
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: results && results.count === 0 && searchField.text.trim() !== ""
                                ? qsTr("Nothing found for this query")
                                : qsTr("Find mods on Modrinth")
                            color: Theme.text
                            font.pixelSize: Theme.fontLg
                            font.weight: Font.DemiBold
                        }
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            text: qsTr("Enter a name or slug and press “Search”.\nSelect several mods and install them at once.")
                            color: Theme.muted
                            font.pixelSize: Theme.fontSm
                            horizontalAlignment: Text.AlignHCenter
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 58
                    radius: Theme.radiusLg
                    color: Theme.surface
                    border.width: 1
                    border.color: root.pendingCount > 0 ? Theme.borderHi : Theme.border
                    antialiasing: true

                    Behavior on border.color {
                        ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 16
                        anchors.rightMargin: 12
                        spacing: 10

                        RIcon {
                            name: root.pendingCount > 0 ? "check" : "box"
                            size: 16
                            scale: root.pendingCount > 0 ? 1.08 : 1
                            color: root.pendingCount > 0 ? Theme.accent : Theme.dim
                            Behavior on color { ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic } }
                            Behavior on scale {
                                SpringAnimation {
                                    spring: Theme.springBounceStiff
                                    damping: Theme.springBounceDamp + 0.15
                                    mass: Theme.springMass
                                }
                            }
                        }
                        Text {
                            text: root.pendingCount > 0
                                ? qsTr("Mods selected: %1").arg(root.pendingCount)
                                : qsTr("Select mods to install them into the build")
                            color: root.pendingCount > 0 ? Theme.text : Theme.muted
                            font.pixelSize: Theme.fontMd
                        }
                        Item { Layout.fillWidth: true }
                        RButton {
                            variant: "ghost"
                            size: "sm"
                            text: qsTr("Clear selection")
                            visible: root.pendingCount > 0
                            onClicked: {
                                root.pending.clear();
                                root.pendingRev += 1;
                            }
                        }
                        RButton {
                            variant: "primary"
                            icon: "download"
                            text: root.pendingCount > 0
                                ? qsTr("Install (%1)").arg(root.pendingCount)
                                : qsTr("Install")
                            enabled: root.pendingCount > 0 && !api.busy
                            loading: api.busy && root.pendingCount > 0
                            onClicked: root.installSelected()
                        }
                    }
                }
            }
        }

        // -------------------------------------------------------- installed tab
        Item {
            anchors.fill: parent
            opacity: root.tab === 1 ? 1 : 0
            visible: opacity > 0.01
            enabled: root.tab === 1
            transform: Translate { y: (1 - opacity) * 10 }
            Behavior on opacity {
                NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
            }

            ColumnLayout {
                anchors.fill: parent
                spacing: 10

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 52
                    radius: Theme.radiusMd
                    visible: root.vanilla
                    color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.1)
                    border.width: 1
                    border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.3)

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 14
                        anchors.rightMargin: 14
                        spacing: 10
                        RIcon { name: "info"; size: 16; color: Theme.warning }
                        Text {
                            Layout.fillWidth: true
                            text: qsTr("A vanilla build does not load mods. Choose a NeoForge build in the “Builds” tab.")
                            color: Theme.warning
                            font.pixelSize: Theme.fontSm
                            elide: Text.ElideRight
                        }
                    }
                }

                ListView {
                    id: installedList
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    visible: root.installedCount > 0
                    clip: true
                    spacing: 8
                    cacheBuffer: 300
                    boundsBehavior: Flickable.StopAtBounds
                    model: root.installed

                    ScrollBar.vertical: ScrollBar {
                        id: installedScroll
                        policy: ScrollBar.AsNeeded
                        width: 8
                        contentItem: Rectangle {
                            implicitWidth: 6
                            radius: 3
                            color: installedScroll.pressed
                                ? Theme.borderHi
                                : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.35)
                            Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                        }
                        background: Item {}
                    }

                    add: Transition {
                        NumberAnimation { property: "opacity"; from: 0; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                        NumberAnimation { property: "scale"; from: 0.96; to: 1; duration: Theme.durSlow; easing.type: Easing.OutBack; easing.overshoot: 1.06 }
                    }
                    remove: Transition {
                        NumberAnimation { property: "opacity"; to: 0; duration: Theme.durFast; easing.type: Easing.InCubic }
                    }
                    displaced: Transition {
                        NumberAnimation { property: "y"; duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }

                    delegate: Item {
                        width: installedList.width
                        height: 54

                        Rectangle {
                            anchors.fill: parent
                            anchors.rightMargin: 8
                            radius: Theme.radiusMd
                            color: modHover.hovered ? Theme.surfaceAlt : Theme.card
                            border.width: 1
                            border.color: modHover.hovered ? Theme.borderHi : Theme.border
                            antialiasing: true

                            Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                            Behavior on border.color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 16
                                anchors.rightMargin: 8
                                spacing: 12

                                RIcon { name: "box"; size: 16; color: Theme.accent }
                                Text {
                                    Layout.fillWidth: true
                                    text: model.fileName || ""
                                    color: Theme.text
                                    font.pixelSize: Theme.fontMd
                                    elide: Text.ElideMiddle
                                }
                                RBadge { text: "JAR"; small: true }
                                RIconButton {
                                    icon: "trash"
                                    tone: "danger"
                                    iconSize: 15
                                    onClicked: {
                                        root.pendingFile = model.fileName;
                                        removeDialog.open();
                                    }
                                }
                            }
                        }

                        HoverHandler { id: modHover }
                    }
                }

                ColumnLayout {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.fillHeight: true
                    spacing: 10
                    visible: root.installedCount === 0
                    opacity: root.installedCount === 0 ? 1 : 0
                    scale: 0.96 + 0.04 * opacity
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }

                    Item { Layout.fillHeight: true }
                    RIcon {
                        Layout.alignment: Qt.AlignHCenter
                        name: "box"
                        size: 32
                        color: Theme.dim
                    }
                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: qsTr("No mods in this build yet")
                        color: Theme.text
                        font.pixelSize: Theme.fontLg
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: qsTr("Find mods in the “Search” tab or drop a .jar manually into the mods folder.")
                        color: Theme.muted
                        font.pixelSize: Theme.fontSm
                        horizontalAlignment: Text.AlignHCenter
                    }
                    RowLayout {
                        id: emptyHint
                        Layout.alignment: Qt.AlignHCenter
                        spacing: 10
                        RButton {
                            variant: "primary"
                            icon: "search"
                            text: qsTr("To search")
                            onClicked: root.tab = 0;
                        }
                        RButton {
                            variant: "secondary"
                            icon: "folder"
                            text: qsTr("Open folder")
                            onClicked: api.openModsDir()
                        }
                    }
                    Item { Layout.fillHeight: true }
                }
            }
        }
        }
    }

    RDialog {
        id: removeDialog
        icon: "trash"
        title: qsTr("Delete mod?")
        subtitle: qsTr("The file will be removed from this build's mods folder.")
        confirmText: qsTr("Delete")
        danger: true
        dialogWidth: 440

        Text {
            width: parent.width
            text: root.pendingFile
            color: Theme.text
            font.pixelSize: Theme.fontMd
            font.weight: Font.DemiBold
            wrapMode: Text.WrapAnywhere
        }

        onAccepted: {
            api.removeMod(root.pendingFile);
            root.pendingFile = "";
            close();
        }
    }
}
