import QtQuick
import QtQuick.Layouts
import QtQuick.Controls
import QtQuick.Dialogs
import Runa 1.0

// Unified Modrinth browser for the selected build: mods, resource packs and
// shader packs. Each kind has its own game folder, install rules and local
// files, while sharing the same animated search / install / manage surface.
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
    property bool searched: false

    readonly property string kind: api ? api.contentKind : "mods"
    readonly property bool isMods: kind === "mods"
    readonly property bool isPacks: kind === "resourcepacks"
    readonly property bool isShaders: kind === "shaders"
    readonly property bool needsLoader: !isPacks
    readonly property bool vanilla: api ? (api.selectedLoader === "" || api.selectedLoader === "vanilla") : true
    readonly property bool blocked: needsLoader && vanilla
    readonly property bool hasBuild: api ? api.selectedInstance !== "" : false
    readonly property int kindIndex: isPacks ? 1 : (isShaders ? 2 : 0)
    readonly property int pendingCount: pending ? pending.count : 0
    readonly property int installedCount: installed ? installed.count : 0

    readonly property string kindIcon: isPacks ? "image" : (isShaders ? "sparkles" : "box")
    readonly property string kindTitle: isPacks ? qsTr("Resource packs")
        : (isShaders ? qsTr("Shader packs") : qsTr("Mods"))
    readonly property string addButtonText: isMods ? qsTr("Add .jar") : qsTr("Add .zip")
    readonly property string blockedMessage: isMods
        ? qsTr("Vanilla builds do not load mods — choose a NeoForge build.")
        : qsTr("Vanilla builds cannot load shader packs — choose a build with a loader.")
    readonly property string searchPlaceholder: qsTr("Search on Modrinth")
    readonly property string contextSubtitle: {
        if (!root.hasBuild)
            return qsTr("Select a build in “Builds”");
        if (root.blocked)
            return root.blockedMessage;
        return "";
    }
    readonly property string selectedLabel: qsTr("Selected: %1").arg(pendingCount)
    readonly property string installedEmptyTitle: qsTr("Nothing here yet")

    function fmtDownloads(count) {
        count = Number(count) || 0;
        if (count >= 1000000)
            return String(Number((count / 1000000).toFixed(1))) + "M";
        if (count >= 1000)
            return String(Number((count / 1000).toFixed(1))) + "K";
        return String(count);
    }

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

    function blockedToast() {
        root.notify(root.blockedMessage, true);
    }

    function runSearch() {
        if (!api)
            return;
        if (root.blocked) {
            root.blockedToast();
            return;
        }
        var query = searchField.text.trim();
        if (query === "") {
            root.notify(qsTr("Enter a search query"), true);
            return;
        }
        root.searched = true;
        api.searchContent(query);
    }

    function refreshAll() {
        if (!api)
            return;
        root.searched = false;
        api.refreshContent();
    }

    function installSelected() {
        if (pendingCount === 0)
            return;
        if (root.blocked) {
            root.blockedToast();
            return;
        }
        var slugs = [];
        for (var i = 0; i < pending.count; ++i)
            slugs.push(pending.get(i).slug);
        api.installContent(JSON.stringify(slugs));
    }

    function addLocalFile() {
        if (!root.hasBuild) {
            root.notify(qsTr("Select a build first"), true);
            return;
        }
        if (root.blocked) {
            root.blockedToast();
            return;
        }
        fileDialog.open();
    }

    Connections {
        target: root.api
        function onSelectedInstanceChanged() {
            if (root.pending) {
                root.pending.clear();
                root.pendingRev += 1;
            }
            root.searched = false;
            if (root.api.selectedInstance !== "")
                root.api.refreshContent();
            else
                root.api.refreshContent();
        }
    }

    onKindChanged: {
        if (pending) {
            pending.clear();
            pendingRev += 1;
        }
        searched = false;
        if (typeof searchField !== "undefined")
            searchField.text = "";
        kindSwapAnim.restart();
    }

    Component.onCompleted: {
        if (api && (api.startPage === "mods-installed"
                || api.startPage === "resourcepacks-installed"
                || api.startPage === "shaders-installed"))
            root.tab = 1;
        if (api && api.selectedInstance !== "")
            api.refreshContent();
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
                RowLayout {
                    spacing: 8
                    Text {
                        text: root.kindTitle
                        color: Theme.text
                        font.pixelSize: Theme.fontHero
                        font.weight: Font.Bold
                        font.letterSpacing: -0.4
                    }
                }
            }

            Item { Layout.fillWidth: true }

            RButton {
                variant: "tonal"
                icon: "plus"
                text: root.addButtonText
                enabled: root.hasBuild && !root.blocked
                onClicked: root.addLocalFile()
            }
            RButton {
                variant: "ghost"
                icon: "folder"
                text: qsTr("Folder")
                enabled: root.hasBuild
                onClicked: api.openContentDir()
            }
            RButton {
                variant: "secondary"
                icon: "refresh"
                text: qsTr("Refresh")
                onClicked: root.refreshAll()
            }
        }

        // ---------------------------------------------------- content kind tabs
        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            RSegmented {
                Layout.preferredWidth: 430
                options: [qsTr("Mods"), qsTr("Resource packs"), qsTr("Shader packs")]
                currentIndex: root.kindIndex
                onActivated: function (index) {
                    var kind = index === 0 ? "mods" : (index === 1 ? "resourcepacks" : "shaders");
                    if (root.api && kind !== root.kind)
                        root.api.selectContentKind(kind);
                }
            }
        }

        // ------------------------------------------------------- build context
        Rectangle {
            id: heroCard
            Layout.fillWidth: true
            Layout.preferredHeight: root.contextSubtitle !== "" ? 68 : 54
            radius: Theme.radiusLg
            color: Theme.surface
            border.width: 1
            border.color: root.blocked
                ? Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.42)
                : Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.22)
            antialiasing: true
            transformOrigin: Item.Center

            Behavior on border.color {
                ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
            }

            SequentialAnimation {
                id: kindSwapAnim
                ParallelAnimation {
                    NumberAnimation {
                        target: heroCard
                        property: "scale"
                        from: 0.982
                        to: 1
                        duration: Theme.durSlow
                        easing.type: Easing.OutBack
                        easing.overshoot: 1.05
                    }
                    NumberAnimation {
                        target: heroIcon
                        property: "rotation"
                        from: -12
                        to: 0
                        duration: Theme.durSlow
                        easing.type: Easing.OutCubic
                    }
                }
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 16
                spacing: 12

                Rectangle {
                    id: heroIcon
                    width: 38
                    height: 38
                    radius: 11
                    color: root.blocked
                        ? Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.12)
                        : Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.13)
                    transformOrigin: Item.Center

                    Behavior on color {
                        ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }

                    RIcon {
                        anchors.centerIn: parent
                        name: root.kindIcon
                        size: 19
                        color: root.blocked ? Theme.warning : Theme.accent
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 1
                    Text {
                        Layout.fillWidth: true
                        text: root.hasBuild ? api.selectedInstance : qsTr("No build selected")
                        color: Theme.text
                        font.pixelSize: Theme.fontMd
                        font.weight: Font.DemiBold
                        elide: Text.ElideRight
                    }
                    Text {
                        Layout.fillWidth: true
                        visible: root.contextSubtitle !== ""
                        text: root.contextSubtitle
                        color: root.blocked ? Theme.warning : Theme.dim
                        font.pixelSize: Theme.fontXs
                        elide: Text.ElideRight
                        Behavior on color {
                            ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                        }
                    }
                }
            }
        }

        // ---------------------------------------------------------------- tabs
        RSegmented {
            Layout.preferredWidth: 340
            options: [qsTr("Search"), qsTr("Installed · %1").arg(root.installedCount)]
            currentIndex: root.tab
            onActivated: function (index) { root.tab = index; }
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
                        placeholder: root.searchPlaceholder
                        enabled: !root.blocked
                        onAccepted: root.runSearch()
                    }
                    RButton {
                        variant: "primary"
                        size: "md"
                        icon: "search"
                        text: qsTr("Search")
                        enabled: !root.blocked
                        loading: root.api ? root.api.contentSearching : false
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
                                        Behavior on color {
                                            ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                                        }
                                        RIcon {
                                            anchors.centerIn: parent
                                            name: root.kindIcon
                                            size: 18
                                            color: Theme.accent
                                            scale: hitRow.selected ? 1.08 : 1
                                            Behavior on scale {
                                                SpringAnimation {
                                                    spring: Theme.springBounceStiff
                                                    damping: Theme.springBounceDamp
                                                    mass: Theme.springMass
                                                }
                                            }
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
                                            text: qsTr("%1 downloads").arg(root.fmtDownloads(model.downloads || 0))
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
                        opacity: visible ? 1 : 0
                        Behavior on opacity {
                            NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                        }

                        Item {
                            Layout.alignment: Qt.AlignHCenter
                            width: 54
                            height: 54
                            Rectangle {
                                anchors.fill: parent
                                radius: 18
                                color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.1)
                                border.width: 1
                                border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.22)
                            }
                            RIcon {
                                anchors.centerIn: parent
                                name: root.searched ? "search" : root.kindIcon
                                size: 24
                                color: Theme.accent
                            }
                        }
                        Text {
                            Layout.alignment: Qt.AlignHCenter
                            visible: root.searched && searchField.text.trim() !== ""
                            text: qsTr("Nothing found")
                            color: Theme.text
                            font.pixelSize: Theme.fontLg
                            font.weight: Font.DemiBold
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 54
                    visible: root.pendingCount > 0
                    radius: Theme.radiusLg
                    color: Theme.surface
                    border.width: 1
                    border.color: Theme.borderHi
                    antialiasing: true

                    RowLayout {
                        anchors.fill: parent
                        anchors.leftMargin: 16
                        anchors.rightMargin: 12
                        spacing: 10

                        RIcon { name: "check"; size: 16; color: Theme.accent }
                        Text {
                            text: root.selectedLabel
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        RButton {
                            variant: "ghost"
                            size: "sm"
                            text: qsTr("Clear selection")
                            onClicked: {
                                root.pending.clear();
                                root.pendingRev += 1;
                            }
                        }
                        RButton {
                            variant: "primary"
                            icon: "download"
                            text: qsTr("Install")
                            enabled: !api.busy && !root.blocked
                            loading: api.busy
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

                                RIcon { name: root.kindIcon; size: 16; color: Theme.accent }
                                Text {
                                    Layout.fillWidth: true
                                    text: model.fileName || ""
                                    color: Theme.text
                                    font.pixelSize: Theme.fontMd
                                    elide: Text.ElideMiddle
                                }
                                RBadge { text: root.isMods ? "JAR" : "ZIP"; small: true }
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
                    Item {
                        Layout.alignment: Qt.AlignHCenter
                        width: 54
                        height: 54
                        Rectangle {
                            anchors.fill: parent
                            radius: 18
                            color: Theme.surface
                            border.width: 1
                            border.color: Theme.border
                        }
                        RIcon {
                            anchors.centerIn: parent
                            name: root.kindIcon
                            size: 24
                            color: Theme.dim
                        }
                    }
                    Text {
                        Layout.alignment: Qt.AlignHCenter
                        text: root.installedEmptyTitle
                        color: Theme.text
                        font.pixelSize: Theme.fontLg
                        font.weight: Font.DemiBold
                    }
                    RButton {
                        Layout.alignment: Qt.AlignHCenter
                        variant: "primary"
                        icon: "search"
                        text: qsTr("To search")
                        onClicked: root.tab = 0;
                    }
                    Item { Layout.fillHeight: true }
                }
            }
        }
        }
    }

    FileDialog {
        id: fileDialog
        title: root.isMods ? qsTr("Add a mod .jar")
            : (root.isPacks ? qsTr("Add a resource pack .zip") : qsTr("Add a shader pack .zip"))
        nameFilters: [root.isMods ? qsTr("Mod archives (*.jar)") : qsTr("Zip archives (*.zip)")]
        onAccepted: {
            if (root.api && selectedFile.toString() !== "")
                root.api.addContentFileUrl(selectedFile.toString());
        }
    }

    RDialog {
        id: removeDialog
        icon: "trash"
        title: root.isMods ? qsTr("Delete mod?")
            : (root.isPacks ? qsTr("Delete resource pack?") : qsTr("Delete shader pack?"))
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
            api.removeContent(root.pendingFile);
            root.pendingFile = "";
            close();
        }
    }
}
