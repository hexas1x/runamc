import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs
import Runa 1.0

// Dedicated local servers: list, lifecycle, live console, mods, network rules.
Item {
    id: root

    property var api: null
    property var app: null

    property int modelRev: 0
    property string modQuery: ""
    property string localModPath: ""
    property string selectedPackFile: ""
    readonly property bool packHostActive: root.api
        ? (root.api.serverResourcePackHostUrl !== ""
           && root.api.serverResourcePackHostServer === root.api.selectedServer)
        : false
    readonly property bool packHostPending: root.api
        ? (root.api.serverResourcePackHostBusy
           && root.api.serverResourcePackHostServer === root.api.selectedServer
           && root.api.serverResourcePackHostUrl === "")
        : false

    ListModel { id: serversModel }
    ListModel { id: serverModsModel }
    ListModel { id: serverModResultsModel }
    ListModel { id: serverResourcePacksModel }
    ListModel { id: serverResourcePackResultsModel }

    readonly property var selected: root.api ? root.findServer(root.api.selectedServer) : null
    readonly property var sel: root.selected ? root.selected : ({
        srvName: "", version: "", loader: "vanilla", loaderLabel: "Vanilla",
        loaderVersion: "", port: 25565, memoryMb: 2048, folder: "", mods: "", log: "",
        eulaAccepted: false, installed: false, running: false, pid: 0, stalePid: false,
        firewallApplied: false, firewallPortMatches: false, firewallPort: 0,
        firewallNetwork: "", networkSelected: "", worldsJson: "[]"
    })
    readonly property bool hasServers: serversModel.count > 0
    readonly property bool hasSelection: root.api ? root.api.selectedServer !== "" && root.selected !== null : false
    readonly property bool selectedRunning: root.sel.running === true
    readonly property bool selectedInstalled: root.sel.installed === true
    readonly property bool selectedEula: root.sel.eulaAccepted === true
    readonly property bool selectedVanilla: root.sel.loader !== "neoforge"
    readonly property bool busySelected: root.api
        ? (root.api.serverBusy && root.api.serverBusyName === root.api.selectedServer) : false
    readonly property string consoleHint: {
        if (!root.hasSelection)
            return "";
        if (root.api && root.api.serverConsole)
            return qsTr("Command, e.g. list, say hello, op Steve, stop");
        if (root.selectedRunning)
            return qsTr("Server was started outside Runa — console input is unavailable");
        return qsTr("Start the server from Runa to use the console");
    }

    function notify(message, critical) {
        if (app && typeof app.toast === "function")
            app.toast(message, critical === true);
    }

    function copyPackUrl(text) {
        if (!text)
            return;
        packClipboard.text = text;
        packClipboard.selectAll();
        packClipboard.copy();
        root.notify(qsTr("Copied: %1").arg(text));
    }

    function findServer(name) {
        var rev = root.modelRev;
        for (var i = 0; i < serversModel.count; ++i) {
            var row = serversModel.get(i);
            if (rev >= 0 && row.srvName === name)
                return row;
        }
        return null;
    }

    function reloadServers() {
        serversModel.clear();
        try {
            var rows = JSON.parse(root.api ? (root.api.serversJson || "[]") : "[]");
            for (var i = 0; i < rows.length; ++i) {
                var row = rows[i] || {};
                serversModel.append({
                    srvName: String(row.name || ""),
                    version: String(row.version || ""),
                    loader: String(row.loader || "vanilla"),
                    loaderLabel: row.loader === "neoforge" ? "NeoForge" : "Vanilla",
                    loaderVersion: String(row.loaderVersion || ""),
                    port: row.port || 25565,
                    memoryMb: row.memoryMb || 2048,
                    folder: String(row.folder || ""),
                    mods: String(row.mods || ""),
                    log: String(row.log || ""),
                    eulaAccepted: row.eulaAccepted === true,
                    installed: row.installed === true,
                    running: row.running === true,
                    pid: row.pid || 0,
                    stalePid: row.stalePid === true,
                    firewallApplied: row.firewallApplied === true,
                    firewallPortMatches: row.firewallPortMatches === true,
                    firewallPort: row.firewallPort || 0,
                    firewallNetwork: String(row.firewallNetwork || ""),
                    networkSelected: String(row.networkSelected || ""),
                    worldsJson: JSON.stringify(Array.isArray(row.worlds) ? row.worlds : [])
                });
            }
        } catch (error) {
            console.warn("bad servers json", error);
        }
        root.modelRev += 1;
    }

    function reloadServerMods() {
        serverModsModel.clear();
        try {
            var rows = JSON.parse(root.api ? (root.api.serverModsJson || "[]") : "[]");
            for (var i = 0; i < rows.length; ++i)
                serverModsModel.append({ fileName: String(rows[i]) });
        } catch (error) {
            console.warn("bad server mods json", error);
        }
    }

    function reloadServerModResults() {
        serverModResultsModel.clear();
        try {
            var rows = JSON.parse(root.api ? (root.api.serverModResultsJson || "[]") : "[]");
            for (var i = 0; i < rows.length; ++i) {
                var row = rows[i] || {};
                serverModResultsModel.append({
                    slug: String(row.slug || ""),
                    title: String(row.title || row.slug || ""),
                    description: String(row.description || ""),
                    downloads: row.downloads || 0,
                    downloadsLabel: root.fmtDownloads(row.downloads || 0)
                });
            }
        } catch (error) {
            console.warn("bad server mod results json", error);
        }
    }

    function reloadServerResourcePacks() {
        serverResourcePacksModel.clear();
        try {
            var rows = JSON.parse(root.api ? (root.api.serverResourcePacksJson || "[]") : "[]");
            for (var i = 0; i < rows.length; ++i)
                serverResourcePacksModel.append({ fileName: String(rows[i]) });
        } catch (error) {
            console.warn("bad server resource packs json", error);
        }
    }

    function reloadServerResourcePackResults() {
        serverResourcePackResultsModel.clear();
        try {
            var rows = JSON.parse(root.api ? (root.api.serverResourcePackResultsJson || "[]") : "[]");
            for (var i = 0; i < rows.length; ++i) {
                var row = rows[i] || {};
                serverResourcePackResultsModel.append({
                    slug: String(row.slug || ""),
                    title: String(row.title || row.slug || ""),
                    description: String(row.description || ""),
                    downloads: row.downloads || 0,
                    downloadsLabel: root.fmtDownloads(row.downloads || 0)
                });
            }
        } catch (error) {
            console.warn("bad server resource pack results json", error);
        }
    }

    function fmtDownloads(count) {
        count = Number(count) || 0;
        if (count >= 1000000)
            return String(Number((count / 1000000).toFixed(1))) + "M";
        if (count >= 1000)
            return String(Number((count / 1000).toFixed(1))) + "K";
        return String(count);
    }

    function selectServer(name) {
        if (!root.api || name === "")
            return;
        root.api.selectServer(name);
    }

    function openCreate() {
        createName.text = "";
        createLoaderVersion.text = "";
        createPort.text = "25565";
        createMemory.text = "2048";
        createLoader.currentIndex = 0;
        createEula.checked = false;
        createInstall.checked = true;
        if (createVersion.currentIndex < 0 && root.app && root.app.versionChoices.length > 0)
            createVersion.currentIndex = 0;
        createDialog.open();
    }

    function openImport() {
        importName.text = "";
        importPath.text = "";
        importVersion.text = "";
        importLoaderVersion.text = "";
        importPort.text = "";
        importMemory.text = "";
        importLoader.currentIndex = 0;
        importDialog.open();
    }

    function openRemove() {
        if (!root.hasSelection)
            return;
        removeFiles.checked = false;
        removeDialog.open();
    }

    function openWipe() {
        if (!root.hasSelection)
            return;
        wipeConfirm.checked = false;
        wipeDialog.open();
    }

    function wipeFromDialog() {
        if (!root.api || root.api.selectedServer === "")
            return;
        if (!wipeConfirm.checked) {
            root.notify(qsTr("Confirm that the worlds will be permanently deleted"), true);
            return;
        }
        root.api.wipeServer(root.api.selectedServer);
        wipeDialog.close();
    }

    function openMods() {
        if (!root.hasSelection)
            return;
        modSearch.text = "";
        localModPath = "";
        modsDialog.open();
        root.api.refreshServerMods();
    }

    function openNet() {
        if (!root.hasSelection)
            return;
        netNetwork.text = "";
        netPort.text = "";
        netDialog.open();
    }

    function openResourcePacks() {
        if (!root.hasSelection)
            return;
        packSearch.text = "";
        selectedPackFile = "";
        packOfferDialog.close();
        resourcePacksDialog.open();
        root.api.refreshServerResourcePacks(root.api.selectedServer);
    }

    function openResourcePackOffer(file) {
        var chosen = file || "";
        if (chosen === "" && serverResourcePacksModel.count > 0)
            chosen = serverResourcePacksModel.get(0).fileName;
        root.selectedPackFile = chosen;
        offerMode.currentIndex = 1;
        if (root.api) {
            offerUrl.text = root.api.serverResourcePackUrl || "";
            offerRequire.checked = root.api.serverResourcePackRequired === true;
        }
        packOfferDialog.open();
    }

    function runPackSearch() {
        if (!root.api || !root.hasSelection)
            return;
        var query = packSearch.text.trim();
        if (query === "") {
            root.notify(qsTr("Enter a search query"), true);
            return;
        }
        root.api.searchServerResourcePacks(root.api.selectedServer, query);
    }

    function installServerPack(slug) {
        if (!root.api || !root.hasSelection || slug === "")
            return;
        root.api.installServerResourcePacks(root.api.selectedServer, JSON.stringify([slug]));
    }

    function removeServerPack(fileName) {
        if (!root.api || !root.hasSelection)
            return;
        root.api.removeServerResourcePackFile(root.api.selectedServer, fileName);
    }

    function submitPackOffer() {
        if (!root.api || !root.hasSelection || root.selectedPackFile === "") {
            root.notify(qsTr("Choose a .zip from the server library first"), true);
            return;
        }
        var url = offerUrl.text.trim();
        if (url === "") {
            root.notify(qsTr("Enter a public http(s) URL for the resource pack"), true);
            return;
        }
        if (url.indexOf("http://") !== 0 && url.indexOf("https://") !== 0) {
            root.notify(qsTr("The URL must start with http:// or https://"), true);
            return;
        }
        root.api.useServerResourcePack(root.api.selectedServer, root.selectedPackFile,
                                       url, offerRequire.checked);
        packOfferDialog.close();
    }

    function openStart() {
        if (!root.hasSelection)
            return;
        startMemory.text = String(root.sel.memoryMb || 2048);
        startNet.checked = false;
        startDialog.open();
    }

    function createFromDialog() {
        var name = createName.text.trim();
        if (name === "") {
            root.notify(qsTr("Enter a server name"), true);
            return;
        }
        if (createVersion.currentIndex < 0
                || !root.app
                || createVersion.currentIndex >= root.app.versionChoices.length) {
            root.notify(qsTr("Select a Minecraft version"), true);
            return;
        }
        var port = parseInt(createPort.text.trim(), 10);
        if (isNaN(port) || port < 1 || port > 65535) {
            root.notify(qsTr("Port must be in range 1..65535"), true);
            return;
        }
        var memory = parseInt(createMemory.text.trim(), 10);
        if (isNaN(memory) || memory < 1) {
            root.notify(qsTr("Memory must be a positive number of MiB"), true);
            return;
        }
        var version = root.app.versionChoices[createVersion.currentIndex];
        var loader = createLoader.currentIndex === 1 ? "neoforge" : "vanilla";
        root.api.createServer(name, version, loader, createLoaderVersion.text.trim(),
                              port, memory, createEula.checked, createInstall.checked);
        createDialog.close();
    }

    function importFromDialog() {
        var name = importName.text.trim();
        var path = importPath.text.trim();
        if (name === "") {
            root.notify(qsTr("Enter a server name"), true);
            return;
        }
        if (path === "") {
            root.notify(qsTr("Enter the server folder path"), true);
            return;
        }
        var loader = importLoader.currentIndex === 1 ? "vanilla"
            : importLoader.currentIndex === 2 ? "neoforge" : "";
        root.api.importServer(name, path, importVersion.text.trim(), loader,
                              importLoaderVersion.text.trim(), importPort.text.trim(),
                              importMemory.text.trim());
        importDialog.close();
    }

    function removeFromDialog() {
        if (!root.api || root.api.selectedServer === "")
            return;
        root.api.removeServer(root.api.selectedServer, removeFiles.checked);
        removeDialog.close();
    }

    function startFromDialog() {
        if (!root.hasSelection || !root.api)
            return;
        var memory = parseInt(startMemory.text.trim(), 10);
        if (isNaN(memory) || memory < 1) {
            root.notify(qsTr("Memory must be a positive number of MiB"), true);
            return;
        }
        if (!root.selectedEula) {
            root.notify(qsTr("Accept the Minecraft EULA before starting the server"), true);
            return;
        }
        root.api.startServer(root.api.selectedServer, memory, startNet.checked);
        startDialog.close();
    }

    function sendConsole() {
        if (!root.api || !root.api.serverConsole)
            return;
        var line = consoleInput.text.trim();
        if (line === "")
            return;
        root.api.sendServerCommand(root.api.selectedServer, line);
        consoleInput.text = "";
    }

    function submitNet() {
        if (!root.api || !root.hasSelection)
            return;
        root.api.prepareServerNet(root.api.selectedServer,
                                  netNetwork.text.trim(), netPort.text.trim());
        netDialog.close();
    }

    function runModSearch() {
        if (!root.api || !root.hasSelection)
            return;
        var query = modSearch.text.trim();
        if (query === "") {
            root.notify(qsTr("Enter a search query"), true);
            return;
        }
        root.api.searchServerMods(root.api.selectedServer, query);
    }

    function installServerMod(slug) {
        if (!root.api || !root.hasSelection || slug === "")
            return;
        if (root.selectedVanilla) {
            root.notify(qsTr("Vanilla servers do not load mods — use NeoForge"), true);
            return;
        }
        root.api.installServerMods(root.api.selectedServer, JSON.stringify([slug]));
    }

    function addLocalMod() {
        var path = localModPath.trim();
        if (path === "") {
            root.notify(qsTr("Enter the path to a .jar file"), true);
            return;
        }
        if (root.selectedVanilla) {
            root.notify(qsTr("Vanilla servers do not load mods — use NeoForge"), true);
            return;
        }
        root.api.addServerModFile(root.api.selectedServer, path);
        localModPath = "";
    }

    function removeServerMod(fileName) {
        if (!root.api || !root.hasSelection)
            return;
        root.api.removeServerMod(root.api.selectedServer, fileName);
    }

    Connections {
        target: root.app
        function onVersionChoicesChanged() {
            if (createVersion.currentIndex < 0
                    && root.app && root.app.versionChoices.length > 0)
                createVersion.currentIndex = 0;
        }
    }

    Connections {
        target: root.api
        function onServersJsonChanged() { root.reloadServers(); }
        function onServerModsJsonChanged() { root.reloadServerMods(); }
        function onServerModResultsJsonChanged() { root.reloadServerModResults(); }
        function onServerResourcePacksJsonChanged() { root.reloadServerResourcePacks(); }
        function onServerResourcePackResultsJsonChanged() { root.reloadServerResourcePackResults(); }
        function onSelectedServerChanged() {
            detailIn.restart();
        }
        function onServerLogTextChanged() {
            Qt.callLater(consoleFlick.scrollToBottom);
        }
    }

    Component.onCompleted: {
        root.reloadServers();
        root.reloadServerMods();
        root.reloadServerModResults();
        root.reloadServerResourcePacks();
        root.reloadServerResourcePackResults();
        if (root.api)
            root.api.refreshServers();
    }

    // ------------------------------------------------------------- page body
    ColumnLayout {
        anchors.fill: parent
        spacing: 16

        // ------------------------------------------------------------- header
        Item {
            Layout.fillWidth: true
            Layout.topMargin: 10
            implicitHeight: headColumn.implicitHeight

            ColumnLayout {
                id: headColumn
                anchors.left: parent.left
                anchors.top: parent.top
                spacing: 4

                RowLayout {
                    spacing: 12
                    Text {
                        text: qsTr("Servers")
                        color: Theme.text
                        font.pixelSize: Theme.fontHero
                        font.weight: Font.Bold
                        font.letterSpacing: -0.4
                    }
                    RBadge {
                        text: serversModel.count === 1
                            ? qsTr("1 server")
                            : qsTr("%1 servers").arg(serversModel.count)
                        tone: root.hasServers ? "accent" : "neutral"
                        small: true
                        Layout.alignment: Qt.AlignVCenter
                    }
                    RBadge {
                        visible: root.selectedRunning
                        text: qsTr("RUNNING")
                        tone: "ok"
                        small: true
                        Layout.alignment: Qt.AlignVCenter
                    }
                }
            }

            RowLayout {
                anchors.right: parent.right
                anchors.top: parent.top
                spacing: 10

                RIconButton {
                    icon: "refresh"
                    tone: "surface"
                    iconSize: 16
                    buttonSize: 38
                    enabled: root.api ? !root.api.serverBusy : false
                    Layout.alignment: Qt.AlignVCenter
                    onClicked: root.api.refreshServers()
                }
                RButton {
                    variant: "secondary"
                    icon: "folder"
                    text: qsTr("Import")
                    onClicked: root.openImport()
                }
                RButton {
                    variant: "primary"
                    icon: "plus"
                    text: qsTr("New server")
                    onClicked: root.openCreate()
                }
            }
        }

        // --------------------------------------------------------- busy banner
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: root.api && root.api.serverBusy ? 46 : 0
            visible: height > 0.5
            clip: true
            radius: Theme.radiusMd
            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.08)
            border.width: 1
            border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.28)

            Behavior on Layout.preferredHeight {
                NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutQuint }
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 14
                spacing: 10
                opacity: root.api && root.api.serverBusy ? 1 : 0
                Behavior on opacity {
                    NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                }

                RSpinner { size: 14 }
                Text {
                    Layout.fillWidth: true
                    text: root.api ? root.api.serverBusyLabel : ""
                    color: Theme.text
                    font.pixelSize: Theme.fontSm
                    elide: Text.ElideRight
                }
                Text {
                    visible: root.api && root.api.serverBusyName !== ""
                    text: root.api ? root.api.serverBusyName : ""
                    color: Theme.accent
                    font.pixelSize: Theme.fontSm
                    font.weight: Font.DemiBold
                }
            }
        }

        // ------------------------------------------------------- empty state
        RCard {
            Layout.fillWidth: true
            Layout.fillHeight: true
            implicitWidth: 0
            implicitHeight: 0
            visible: !root.hasServers
            padding: 28

            ColumnLayout {
                anchors.centerIn: parent
                width: Math.min(parent.width - 40, 460)
                spacing: 14

                Item {
                    Layout.alignment: Qt.AlignHCenter
                    width: 88
                    height: 88

                    Rectangle {
                        id: glowPulse
                        anchors.centerIn: parent
                        width: 88
                        height: 88
                        radius: 44
                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.08)
                        scale: 0.86
                        opacity: 0.85
                    }
                    Rectangle {
                        anchors.centerIn: parent
                        width: 62
                        height: 62
                        radius: 20
                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.14)
                        border.width: 1
                        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                        RIcon {
                            anchors.centerIn: parent
                            name: "server"
                            size: 28
                            color: Theme.accent
                        }
                    }

                    SequentialAnimation {
                        id: pulse
                        running: !root.hasServers
                        loops: Animation.Infinite
                        ParallelAnimation {
                            NumberAnimation { target: glowPulse; property: "scale"; from: 0.86; to: 1.14; duration: 1700; easing.type: Easing.InOutSine }
                            NumberAnimation { target: glowPulse; property: "opacity"; from: 0.85; to: 0.2; duration: 1700; easing.type: Easing.InOutSine }
                        }
                        ParallelAnimation {
                            NumberAnimation { target: glowPulse; property: "scale"; from: 1.14; to: 0.86; duration: 1700; easing.type: Easing.InOutSine }
                            NumberAnimation { target: glowPulse; property: "opacity"; from: 0.2; to: 0.85; duration: 1700; easing.type: Easing.InOutSine }
                        }
                    }
                }

                Text {
                    Layout.alignment: Qt.AlignHCenter
                    text: qsTr("No local servers yet")
                    color: Theme.text
                    font.pixelSize: Theme.fontXl
                    font.weight: Font.DemiBold
                }
                RowLayout {
                    Layout.alignment: Qt.AlignHCenter
                    Layout.topMargin: 6
                    spacing: 10
                    RButton {
                        variant: "primary"
                        icon: "plus"
                        text: qsTr("Create server")
                        onClicked: root.openCreate()
                    }
                    RButton {
                        variant: "secondary"
                        icon: "folder"
                        text: qsTr("Import folder")
                        onClicked: root.openImport()
                    }
                }
            }
        }

        // ------------------------------------------------------ main content
        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: root.hasServers
            spacing: 16

            // ---------------------------------------------- server list
            Rectangle {
                Layout.preferredWidth: 286
                Layout.fillHeight: true
                radius: Theme.radiusLg
                color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b, 0.72)
                border.width: 1
                border.color: Theme.border
                antialiasing: true
                clip: true

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.leftMargin: 4
                        Layout.rightMargin: 4
                        Layout.topMargin: 2
                        spacing: 8
                        Text {
                            text: qsTr("Your servers")
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                            font.weight: Font.DemiBold
                            font.letterSpacing: 0.8
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: serversModel.count
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                        }
                    }

                    ListView {
                        id: serverList
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 8
                        model: serversModel
                        boundsBehavior: Flickable.StopAtBounds
                        add: Transition {
                            NumberAnimation { properties: "opacity,scale"; from: 0.0; to: 1.0; duration: Theme.durMid; easing.type: Easing.OutCubic }
                        }
                        displaced: Transition {
                            NumberAnimation { properties: "y,opacity"; duration: Theme.durMid; easing.type: Easing.OutCubic }
                        }
                        remove: Transition {
                            NumberAnimation { property: "opacity"; to: 0; duration: Theme.durFast }
                        }
                        ScrollBar.vertical: ScrollBar {
                            id: serverScroll
                            policy: ScrollBar.AsNeeded
                            contentItem: Rectangle {
                                implicitWidth: 6
                                radius: 3
                                color: serverScroll.pressed
                                    ? Theme.borderHi
                                    : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.35)
                            }
                            background: Item {}
                        }

                        delegate: Item {
                            id: serverItem
                            width: serverList.width - 8
                            height: 86
                            readonly property bool current: root.api ? root.api.selectedServer === model.srvName : false
                            readonly property bool itemBusy: root.api
                                ? (root.api.serverBusy && root.api.serverBusyName === model.srvName) : false

                            Rectangle {
                                anchors.fill: parent
                                radius: Theme.radiusMd
                                color: serverItem.current
                                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.13)
                                    : (itemHover.hovered ? Theme.surfaceAlt : Theme.surface)
                                border.width: 1
                                border.color: serverItem.current
                                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.55)
                                    : Theme.border
                                antialiasing: true
                                scale: itemTap.pressed ? 0.975 : (itemHover.hovered ? 1.012 : 1)

                                Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                Behavior on border.color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                Behavior on scale {
                                    SpringAnimation {
                                        spring: Theme.springFastStiff
                                        damping: Theme.springFastDamp
                                        mass: Theme.springMass
                                    }
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 10
                                    spacing: 10

                                    Rectangle {
                                        width: 38
                                        height: 38
                                        radius: Theme.radiusMd
                                        color: model.running
                                            ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16)
                                            : Theme.bg
                                        border.width: 1
                                        border.color: model.running
                                            ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.45)
                                            : Theme.border
                                        RIcon {
                                            anchors.centerIn: parent
                                            name: itemBusy ? "refresh" : "server"
                                            size: 17
                                            color: model.running ? Theme.accent : Theme.muted
                                            RotationAnimator on rotation {
                                                running: serverItem.itemBusy
                                                from: 0
                                                to: 360
                                                duration: 1200
                                                loops: Animation.Infinite
                                            }
                                        }
                                    }

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 4
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6
                                            Text {
                                                Layout.fillWidth: true
                                                text: model.srvName
                                                color: Theme.text
                                                font.pixelSize: Theme.fontMd
                                                font.weight: Font.DemiBold
                                                elide: Text.ElideRight
                                            }
                                            Rectangle {
                                                width: 7
                                                height: 7
                                                radius: 4
                                                color: model.running ? Theme.accent
                                                    : (model.stalePid ? Theme.warning : Theme.dim)
                                            }
                                        }
                                        RowLayout {
                                            spacing: 6
                                            RBadge {
                                                text: model.loaderLabel
                                                small: true
                                                tone: model.loader === "neoforge" ? "accent" : "neutral"
                                            }
                                            Text {
                                                text: model.version
                                                color: Theme.muted
                                                font.pixelSize: Theme.fontXs
                                                elide: Text.ElideRight
                                            }
                                        }
                                        RowLayout {
                                            spacing: 10
                                            Text {
                                                text: model.running
                                                    ? qsTr("Running · :%1").arg(model.port)
                                                    : qsTr("Port %1").arg(model.port)
                                                color: model.running ? Theme.accent : Theme.dim
                                                font.pixelSize: Theme.fontXs
                                            }
                                            Text {
                                                text: qsTr("%1 MiB").arg(model.memoryMb)
                                                color: Theme.dim
                                                font.pixelSize: Theme.fontXs
                                            }
                                        }
                                    }
                                }

                                HoverHandler { id: itemHover; cursorShape: Qt.PointingHandCursor }
                                TapHandler {
                                    id: itemTap
                                    onTapped: root.selectServer(model.srvName)
                                }
                            }
                        }
                    }
                }
            }

            // -------------------------------------------- selected server
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                // Placeholder when nothing is selected (rare).
                RCard {
                    anchors.fill: parent
                    implicitWidth: 0
                    implicitHeight: 0
                    visible: !root.hasSelection
                    ColumnLayout {
                        anchors.centerIn: parent
                        spacing: 10
                        RIcon { Layout.alignment: Qt.AlignHCenter; name: "server"; size: 30; color: Theme.dim }
                        Text {
                            text: qsTr("Select a server")
                            color: Theme.muted
                            font.pixelSize: Theme.fontLg
                        }
                    }
                }

                ColumnLayout {
                    id: detailPane
                    anchors.fill: parent
                    spacing: 14
                    visible: root.hasSelection

                    ParallelAnimation {
                        id: detailIn
                        NumberAnimation { target: detailPane; property: "opacity"; from: 0.45; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                        NumberAnimation { target: detailShift; property: "y"; from: 8; to: 0; duration: Theme.durSlow; easing.type: Easing.OutCubic }
                    }

                    transform: Translate { id: detailShift; y: 0 }

                    // ---------------------------------------- hero card
                    RCard {
                        Layout.fillWidth: true
                        padding: 18

                        ColumnLayout {
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            spacing: 14

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 12

                                Rectangle {
                                    width: 48
                                    height: 48
                                    radius: 15
                                    color: root.selectedRunning
                                        ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.16)
                                        : Theme.surfaceAlt
                                    border.width: 1
                                    border.color: root.selectedRunning
                                        ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.4)
                                        : Theme.border
                                    RIcon {
                                        anchors.centerIn: parent
                                        name: "server"
                                        size: 22
                                        color: root.selectedRunning ? Theme.accent : Theme.text
                                    }
                                }

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 4
                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8
                                        Text {
                                            text: root.sel.srvName || ""
                                            color: Theme.text
                                            font.pixelSize: Theme.fontXl
                                            font.weight: Font.Bold
                                            elide: Text.ElideRight
                                            Layout.fillWidth: true
                                        }
                                        RBadge {
                                            text: root.selectedRunning
                                                ? qsTr("RUNNING")
                                                : (root.busySelected ? qsTr("BUSY") : qsTr("STOPPED"))
                                            tone: root.selectedRunning ? "ok"
                                                : (root.busySelected ? "accent" : "neutral")
                                            small: true
                                        }
                                    }
                                    RowLayout {
                                        spacing: 6
                                        Text {
                                            text: root.sel.version || ""
                                            color: Theme.muted
                                            font.pixelSize: Theme.fontSm
                                            font.weight: Font.Medium
                                        }
                                        Text { text: "·"; color: Theme.dim; font.pixelSize: Theme.fontSm }
                                        Text {
                                            text: root.sel.loaderLabel
                                                + (root.sel.loaderVersion !== "" ? " " + root.sel.loaderVersion : "")
                                            color: Theme.muted
                                            font.pixelSize: Theme.fontSm
                                        }
                                        Text { text: "·"; color: Theme.dim; font.pixelSize: Theme.fontSm }
                                        Text {
                                            text: root.selectedRunning && root.sel.pid > 0
                                                ? qsTr("PID %1").arg(root.sel.pid)
                                                : (root.selectedInstalled ? qsTr("Files installed") : qsTr("Not installed"))
                                            color: Theme.dim
                                            font.pixelSize: Theme.fontSm
                                        }
                                    }
                                }
                            }

                            // Status chips
                            Flow {
                                Layout.fillWidth: true
                                spacing: 8

                                Rectangle {
                                    height: 26
                                    radius: 8
                                    width: chipPortRow.implicitWidth + 20
                                    color: Theme.surfaceAlt
                                    border.width: 1
                                    border.color: Theme.border
                                    Row {
                                        id: chipPortRow
                                        anchors.centerIn: parent
                                        spacing: 6
                                        RIcon { name: "globe"; size: 12; color: Theme.dim; anchors.verticalCenter: parent.verticalCenter }
                                        Text {
                                            text: qsTr("Port %1").arg(root.sel.port || 25565)
                                            color: Theme.text
                                            font.pixelSize: Theme.fontXs
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                    }
                                }

                                Rectangle {
                                    height: 26
                                    radius: 8
                                    width: chipMemRow.implicitWidth + 20
                                    color: Theme.surfaceAlt
                                    border.width: 1
                                    border.color: Theme.border
                                    Row {
                                        id: chipMemRow
                                        anchors.centerIn: parent
                                        spacing: 6
                                        RIcon { name: "chip"; size: 12; color: Theme.dim; anchors.verticalCenter: parent.verticalCenter }
                                        Text {
                                            text: qsTr("%1 MiB RAM").arg(root.sel.memoryMb || 2048)
                                            color: Theme.text
                                            font.pixelSize: Theme.fontXs
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                    }
                                }

                                Rectangle {
                                    height: 26
                                    radius: 8
                                    width: chipEulaRow.implicitWidth + 20
                                    color: root.selectedEula
                                        ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.1)
                                        : Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.12)
                                    border.width: 1
                                    border.color: root.selectedEula
                                        ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.3)
                                        : Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.4)
                                    Row {
                                        id: chipEulaRow
                                        anchors.centerIn: parent
                                        spacing: 6
                                        RIcon {
                                            name: root.selectedEula ? "check" : "alert"
                                            size: 12
                                            color: root.selectedEula ? Theme.accent : Theme.warning
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                        Text {
                                            text: root.selectedEula ? qsTr("EULA accepted") : qsTr("EULA not accepted")
                                            color: root.selectedEula ? Theme.accent : Theme.warning
                                            font.pixelSize: Theme.fontXs
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                    }
                                }

                                Rectangle {
                                    visible: root.sel.firewallApplied
                                    height: 26
                                    radius: 8
                                    width: chipNetRow.implicitWidth + 20
                                    color: root.sel.firewallPortMatches
                                        ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.1)
                                        : Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.12)
                                    border.width: 1
                                    border.color: root.sel.firewallPortMatches
                                        ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.3)
                                        : Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.4)
                                    Row {
                                        id: chipNetRow
                                        anchors.centerIn: parent
                                        spacing: 6
                                        RIcon { name: "shield"; size: 12; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter }
                                        Text {
                                            text: root.sel.firewallPortMatches
                                                ? qsTr("Network rules active · :%1").arg(root.sel.firewallPort)
                                                : qsTr("Rule is for port %1 — update it").arg(root.sel.firewallPort)
                                            color: root.sel.firewallPortMatches ? Theme.accent : Theme.warning
                                            font.pixelSize: Theme.fontXs
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                    }
                                }

                                Rectangle {
                                    visible: root.api ? root.api.serverResourcePackUrl !== "" : false
                                    height: 26
                                    radius: 8
                                    width: chipPackRow.implicitWidth + 20
                                    color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.1)
                                    border.width: 1
                                    border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.3)
                                    Row {
                                        id: chipPackRow
                                        anchors.centerIn: parent
                                        spacing: 6
                                        RIcon { name: "image"; size: 12; color: Theme.accent; anchors.verticalCenter: parent.verticalCenter }
                                        Text {
                                            text: root.api && root.api.serverResourcePackRequired
                                                ? qsTr("Resource pack offered · required")
                                                : qsTr("Resource pack offered")
                                            color: Theme.accent
                                            font.pixelSize: Theme.fontXs
                                            anchors.verticalCenter: parent.verticalCenter
                                        }
                                    }
                                }
                            }

                            // Action row
                            Flow {
                                Layout.fillWidth: true
                                spacing: 8

                                RButton {
                                    visible: !root.selectedRunning
                                    variant: "primary"
                                    icon: "play"
                                    text: root.selectedInstalled ? qsTr("Start") : qsTr("Install & start")
                                    loading: root.busySelected
                                    enabled: root.api ? !root.api.serverBusy : false
                                    onClicked: root.openStart()
                                }
                                RButton {
                                    visible: root.selectedRunning
                                    variant: "danger"
                                    icon: "stop"
                                    text: qsTr("Stop")
                                    loading: root.busySelected && root.selectedRunning
                                    enabled: root.api ? !root.api.serverBusy : false
                                    onClicked: root.api.stopServer(root.api.selectedServer)
                                }
                                RButton {
                                    visible: !root.selectedInstalled && !root.selectedRunning
                                    variant: "secondary"
                                    icon: "download"
                                    text: qsTr("Install files")
                                    enabled: root.api ? !root.api.serverBusy : false
                                    onClicked: root.api.installServer(root.api.selectedServer)
                                }
                                RButton {
                                    variant: "tonal"
                                    icon: "box"
                                    text: qsTr("Mods")
                                    onClicked: root.openMods()
                                }
                                RButton {
                                    variant: "tonal"
                                    icon: "image"
                                    text: qsTr("Resource packs")
                                    onClicked: root.openResourcePacks()
                                }
                                RButton {
                                    variant: "outline"
                                    icon: "shield"
                                    text: qsTr("Network")
                                    onClicked: root.openNet()
                                }
                                RButton {
                                    variant: "ghost"
                                    icon: "folder"
                                    text: qsTr("Folder")
                                    onClicked: root.api.openServerDir(root.api.selectedServer, false)
                                }
                                RButton {
                                    visible: !root.selectedEula && !root.selectedRunning
                                    variant: "tonal"
                                    accentColor: Theme.warning
                                    icon: "check"
                                    text: qsTr("Accept EULA")
                                    onClicked: root.api.acceptServerEula(root.api.selectedServer)
                                }
                                RButton {
                                    variant: "tonal"
                                    accentColor: Theme.warning
                                    icon: "wipe"
                                    text: qsTr("Wipe world")
                                    enabled: root.api ? !root.api.serverBusy && !root.selectedRunning : false
                                    onClicked: root.openWipe()
                                }
                                RButton {
                                    variant: "ghost"
                                    icon: "trash"
                                    text: qsTr("Remove")
                                    enabled: root.api ? !root.api.serverBusy && !root.selectedRunning : false
                                    onClicked: root.openRemove()
                                }
                            }
                        }
                    }

                    // ---------------------------------------- console card
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        Layout.minimumHeight: 220
                        radius: Theme.radiusLg
                        color: Theme.card
                        border.width: 1
                        border.color: Theme.border
                        clip: true
                        antialiasing: true

                        ColumnLayout {
                            anchors.fill: parent
                            spacing: 0

                            // Console header
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 46
                                color: Theme.surface

                                Rectangle {
                                    anchors.bottom: parent.bottom
                                    width: parent.width
                                    height: 1
                                    color: Theme.border
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 16
                                    anchors.rightMargin: 10
                                    spacing: 9

                                    RIcon {
                                        name: "terminal"
                                        size: 16
                                        color: root.api && root.api.serverConsole ? Theme.accent : Theme.dim
                                    }
                                    Text {
                                        text: qsTr("Server console")
                                        color: Theme.text
                                        font.pixelSize: Theme.fontMd
                                        font.weight: Font.DemiBold
                                    }
                                    Rectangle {
                                        width: 7
                                        height: 7
                                        radius: 4
                                        color: root.api && root.api.serverConsole
                                            ? Theme.accent
                                            : (root.selectedRunning ? Theme.warning : Theme.dim)
                                        SequentialAnimation on opacity {
                                            running: root.api && root.api.serverConsole
                                            loops: Animation.Infinite
                                            NumberAnimation { from: 1; to: 0.35; duration: 900; easing.type: Easing.InOutSine }
                                            NumberAnimation { from: 0.35; to: 1; duration: 900; easing.type: Easing.InOutSine }
                                        }
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        text: root.api && root.api.serverConsole
                                            ? qsTr("interactive")
                                            : (root.selectedRunning ? qsTr("log only") : qsTr("waiting for start"))
                                        color: Theme.dim
                                        font.pixelSize: Theme.fontXs
                                    }
                                    RIconButton {
                                        icon: "copy"
                                        buttonSize: 30
                                        iconSize: 14
                                        tooltip: qsTr("Copy log")
                                        enabled: root.api && root.api.serverLogText !== ""
                                        onClicked: {
                                            clipboard.text = root.api.serverLogText;
                                            clipboard.selectAll();
                                            clipboard.copy();
                                            root.notify(qsTr("Server log copied"));
                                        }
                                    }
                                }
                            }

                            // Log viewport
                            Flickable {
                                id: consoleFlick
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                clip: true
                                contentWidth: width
                                contentHeight: Math.max(height, consoleLine.height + 24)
                                boundsBehavior: Flickable.StopAtBounds

                                function scrollToBottom() {
                                    contentY = Math.max(0, contentHeight - height);
                                }

                                Text {
                                    id: consoleLine
                                    width: consoleFlick.width - 32
                                    x: 16
                                    y: 12
                                    text: root.api && root.api.serverLogText !== ""
                                        ? root.api.serverLogText
                                        : qsTr("The server log will appear here after start.")
                                    color: root.api && root.api.serverLogText !== "" ? Theme.muted : Theme.dim
                                    font.family: "monospace"
                                    font.pixelSize: Theme.fontSm
                                    lineHeight: 1.35
                                    wrapMode: Text.WrapAnywhere
                                }

                                ScrollBar.vertical: ScrollBar {
                                    id: consoleScroll
                                    policy: ScrollBar.AsNeeded
                                    contentItem: Rectangle {
                                        implicitWidth: 6
                                        radius: 3
                                        color: consoleScroll.pressed
                                            ? Theme.borderHi
                                            : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.35)
                                    }
                                    background: Item {}
                                }
                            }

                            // Command input
                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 58
                                color: Theme.surface

                                Rectangle {
                                    anchors.top: parent.top
                                    width: parent.width
                                    height: 1
                                    color: Theme.border
                                }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    spacing: 8

                                    RTextField {
                                        id: consoleInput
                                        Layout.fillWidth: true
                                        icon: "chevronRight"
                                        placeholder: root.consoleHint
                                        enabled: root.api ? root.api.serverConsole : false
                                        onAccepted: root.sendConsole()
                                    }
                                    RButton {
                                        variant: "primary"
                                        icon: "send"
                                        text: qsTr("Send")
                                        enabled: root.api ? root.api.serverConsole : false
                                        onClicked: root.sendConsole()
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    // Hidden clipboard helper for copying the server log.
    TextEdit {
        id: clipboard
        visible: false
        width: 1
        height: 1
    }

    // ------------------------------------------------------------- dialogs
    RDialog {
        id: createDialog
        icon: "plus"
        title: qsTr("New server")
        confirmText: qsTr("Create")
        dialogWidth: 540

        Column {
            width: parent.width
            spacing: 12

            RTextField {
                id: createName
                width: parent.width
                icon: "server"
                placeholder: qsTr("Server name")
                onAccepted: createDialog.accepted()
            }

            RowLayout {
                width: parent.width
                spacing: 12

                Column {
                    Layout.fillWidth: true
                    spacing: 6
                    Text {
                        text: qsTr("Minecraft version")
                        color: Theme.muted
                        font.pixelSize: Theme.fontSm
                        font.weight: Font.Medium
                    }
                    RSelect {
                        id: createVersion
                        width: parent.width
                        icon: "grid"
                        placeholder: qsTr("Loading version list…")
                        options: root.app ? root.app.versionChoices : []
                    }
                }

                Column {
                    Layout.preferredWidth: 176
                    spacing: 6
                    Text {
                        text: qsTr("Loader")
                        color: Theme.muted
                        font.pixelSize: Theme.fontSm
                        font.weight: Font.Medium
                    }
                    RSegmented {
                        id: createLoader
                        width: parent.width
                        options: ["Vanilla", "NeoForge"]
                        onActivated: function (index) { currentIndex = index; }
                    }
                }
            }

            RTextField {
                id: createLoaderVersion
                width: parent.width
                icon: "chip"
                placeholder: qsTr("NeoForge version (empty = latest)")
                visible: createLoader.currentIndex === 1
            }

            RowLayout {
                width: parent.width
                spacing: 12

                RTextField {
                    id: createPort
                    Layout.fillWidth: true
                    icon: "globe"
                    placeholder: qsTr("Port (25565)")
                }
                RTextField {
                    id: createMemory
                    Layout.fillWidth: true
                    icon: "chip"
                    placeholder: qsTr("Memory, MiB (2048)")
                }
            }

            Rectangle {
                width: parent.width
                height: eulaRow.implicitHeight + 22
                radius: Theme.radiusMd
                color: createEula.checked
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.08)
                    : Theme.surfaceAlt
                border.width: 1
                border.color: createEula.checked
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                    : Theme.border
                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                RowLayout {
                    id: eulaRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    spacing: 12
                    RSwitch { id: createEula }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text {
                            text: qsTr("Accept Minecraft EULA")
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            font.weight: Font.Medium
                        }
                        Text {
                            Layout.fillWidth: true
                            text: qsTr("Required to start")
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }

            RowLayout {
                width: parent.width
                spacing: 12
                RSwitch { id: createInstall }
                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 2
                    Text {
                        text: qsTr("Install files right away")
                        color: Theme.text
                        font.pixelSize: Theme.fontMd
                        font.weight: Font.Medium
                    }
                }
            }
        }

        onAccepted: root.createFromDialog()
    }

    RDialog {
        id: importDialog
        icon: "folder"
        title: qsTr("Import server")
        confirmText: qsTr("Import")
        dialogWidth: 540

        Column {
            width: parent.width
            spacing: 12

            RTextField {
                id: importName
                width: parent.width
                icon: "server"
                placeholder: qsTr("Server name in Runa")
            }
            RTextField {
                id: importPath
                width: parent.width
                icon: "folder"
                placeholder: qsTr("Path to server folder")
            }

            RowLayout {
                width: parent.width
                spacing: 12
                RTextField {
                    id: importVersion
                    Layout.fillWidth: true
                    icon: "grid"
                    placeholder: qsTr("Minecraft version (auto)")
                }
                RSegmented {
                    id: importLoader
                    Layout.preferredWidth: 250
                    options: [qsTr("Auto"), "Vanilla", "NeoForge"]
                    currentIndex: 0
                    onActivated: function (index) { currentIndex = index; }
                }
            }

            RTextField {
                id: importLoaderVersion
                width: parent.width
                icon: "chip"
                placeholder: qsTr("NeoForge version (auto)")
                visible: importLoader.currentIndex === 2
            }

            RowLayout {
                width: parent.width
                spacing: 12
                RTextField {
                    id: importPort
                    Layout.fillWidth: true
                    icon: "globe"
                    placeholder: qsTr("Port (from server.properties)")
                }
                RTextField {
                    id: importMemory
                    Layout.fillWidth: true
                    icon: "chip"
                    placeholder: qsTr("Memory, MiB (2048)")
                }
            }

        }

        onAccepted: root.importFromDialog()
    }

    RDialog {
        id: removeDialog
        icon: "trash"
        title: qsTr("Remove server?")
        confirmText: qsTr("Remove")
        danger: true
        dialogWidth: 470

        Column {
            width: parent.width
            spacing: 12

            Text {
                width: parent.width
                text: root.sel.srvName || ""
                color: Theme.text
                font.pixelSize: Theme.fontLg
                font.weight: Font.DemiBold
            }
            Text {
                width: parent.width
                text: root.sel.folder || ""
                color: Theme.muted
                font.pixelSize: Theme.fontSm
                elide: Text.ElideMiddle
            }

            Rectangle {
                width: parent.width
                height: removeRow.implicitHeight + 22
                radius: Theme.radiusMd
                color: removeFiles.checked
                    ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.1)
                    : Theme.surfaceAlt
                border.width: 1
                border.color: removeFiles.checked
                    ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.4)
                    : Theme.border
                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                RowLayout {
                    id: removeRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    spacing: 12
                    RSwitch { id: removeFiles; accentColor: Theme.danger }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text {
                            text: qsTr("Delete server folder and all files")
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            font.weight: Font.Medium
                        }
                        Text {
                            Layout.fillWidth: true
                            text: removeFiles.checked
                                ? qsTr("Worlds, mods, logs and configuration will be permanently deleted.")
                                : qsTr("Only Runa metadata is removed; worlds, mods and configuration stay on disk.")
                            color: removeFiles.checked ? Theme.danger : Theme.dim
                            font.pixelSize: Theme.fontXs
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }
        }

        onAccepted: root.removeFromDialog()
    }

    RDialog {
        id: wipeDialog
        icon: "wipe"
        title: qsTr("Wipe server worlds?")
        confirmText: qsTr("Wipe")
        confirmEnabled: wipeConfirm.checked
        danger: true
        dialogWidth: 520

        Column {
            width: parent.width
            spacing: 12

            Text {
                width: parent.width
                text: root.sel.srvName || ""
                color: Theme.text
                font.pixelSize: Theme.fontLg
                font.weight: Font.DemiBold
            }
            Text {
                width: parent.width
                text: qsTr("The worlds and all player progress will be permanently deleted. Mods, configs and server files stay in place; a new map will be generated on the next start.")
                color: Theme.muted
                font.pixelSize: Theme.fontSm
                wrapMode: Text.WordWrap
            }

            Rectangle {
                width: parent.width
                height: worldsColumn.implicitHeight + 24
                radius: Theme.radiusMd
                color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.08)
                border.width: 1
                border.color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.3)
                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                ColumnLayout {
                    id: worldsColumn
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    spacing: 8
                    Text {
                        text: qsTr("Worlds to delete")
                        color: Theme.danger
                        font.pixelSize: Theme.fontXs
                        font.weight: Font.DemiBold
                        font.letterSpacing: 0.5
                    }
                    Flow {
                        Layout.fillWidth: true
                        spacing: 6
                        visible: wipeWorldsRepeater.count > 0
                        Repeater {
                            id: wipeWorldsRepeater
                            model: {
                                try {
                                    return JSON.parse(root.sel.worldsJson || "[]");
                                } catch (error) {
                                    return [];
                                }
                            }
                            Rectangle {
                                width: worldLabel.implicitWidth + 18
                                height: 24
                                radius: 8
                                color: Theme.surfaceAlt
                                border.width: 1
                                border.color: Theme.border
                                Text {
                                    id: worldLabel
                                    anchors.centerIn: parent
                                    text: modelData
                                    color: Theme.text
                                    font.pixelSize: Theme.fontXs
                                }
                            }
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        visible: wipeWorldsRepeater.count === 0
                        text: qsTr("No worlds found yet — the first start will generate a new map.")
                        color: Theme.muted
                        font.pixelSize: Theme.fontXs
                        wrapMode: Text.WordWrap
                    }
                }
            }

            Rectangle {
                width: parent.width
                height: wipeConfirmRow.implicitHeight + 22
                radius: Theme.radiusMd
                color: wipeConfirm.checked
                    ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.1)
                    : Theme.surfaceAlt
                border.width: 1
                border.color: wipeConfirm.checked
                    ? Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.4)
                    : Theme.border
                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                RowLayout {
                    id: wipeConfirmRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    spacing: 12
                    RSwitch { id: wipeConfirm; accentColor: Theme.danger }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text {
                            Layout.fillWidth: true
                            text: qsTr("I understand the worlds will be permanently deleted")
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            font.weight: Font.Medium
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            Layout.fillWidth: true
                            text: qsTr("This cannot be undone.")
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                        }
                    }
                }
            }
        }

        onAccepted: root.wipeFromDialog()
    }

    RDialog {
        id: startDialog
        icon: "play"
        title: qsTr("Start server")
        confirmText: qsTr("Start")
        dialogWidth: 470

        Column {
            width: parent.width
            spacing: 12

            Column {
                width: parent.width
                spacing: 6
                Text {
                    text: qsTr("Memory limit (MiB)")
                    color: Theme.muted
                    font.pixelSize: Theme.fontSm
                    font.weight: Font.Medium
                }
                RTextField {
                    id: startMemory
                    width: parent.width
                    icon: "chip"
                    placeholder: qsTr("2048")
                }
            }

            Rectangle {
                width: parent.width
                height: startNetRow.implicitHeight + 22
                radius: Theme.radiusMd
                color: startNet.checked
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.08)
                    : Theme.surfaceAlt
                border.width: 1
                border.color: startNet.checked
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                    : Theme.border
                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                RowLayout {
                    id: startNetRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    spacing: 12
                    RSwitch { id: startNet }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text {
                            text: qsTr("Prepare Runa network before start")
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            font.weight: Font.Medium
                        }
                        Text {
                            Layout.fillWidth: true
                            text: root.sel.networkSelected
                                ? qsTr("ZeroTier network %1 · opens TCP %2 for friends (pkexec)").arg(root.sel.networkSelected).arg(root.sel.port)
                                : qsTr("No ZeroTier network selected yet — configure it in Friends first")
                            color: root.sel.networkSelected ? Theme.dim : Theme.warning
                            font.pixelSize: Theme.fontXs
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }

        }

        onAccepted: root.startFromDialog()
    }

    RDialog {
        id: modsDialog
        icon: "box"
        title: qsTr("Server mods")
        confirmText: ""
        cancelText: qsTr("Close")
        dialogWidth: 780

        ColumnLayout {
            width: parent.width
            height: 424
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                RTextField {
                    id: modSearch
                    Layout.fillWidth: true
                    icon: "search"
                    placeholder: qsTr("Search mods on Modrinth")
                    onAccepted: root.runModSearch()
                }
                RButton {
                    variant: "primary"
                    icon: "search"
                    text: qsTr("Search")
                    loading: root.api ? root.api.serverModsBusy : false
                    enabled: root.api ? !root.api.serverModsBusy && !root.selectedVanilla : false
                    onClicked: root.runModSearch()
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: root.selectedVanilla ? 42 : 0
                visible: root.selectedVanilla
                radius: Theme.radiusMd
                color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.1)
                border.width: 1
                border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.4)

                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 12
                    anchors.rightMargin: 12
                    spacing: 8
                    RIcon { name: "alert"; size: 15; color: Theme.warning }
                    Text {
                        Layout.fillWidth: true
                        text: qsTr("Vanilla servers do not load mods — choose NeoForge")
                        color: Theme.warning
                        font.pixelSize: Theme.fontSm
                        elide: Text.ElideRight
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 12

                // Modrinth results
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumWidth: 220
                    spacing: 6

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border
                        clip: true

                        ListView {
                            id: modResultsList
                            anchors.fill: parent
                            anchors.margins: 6
                            clip: true
                            spacing: 6
                            model: serverModResultsModel
                            boundsBehavior: Flickable.StopAtBounds
                            add: Transition {
                                NumberAnimation { properties: "opacity,scale"; from: 0; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                            }

                            delegate: Rectangle {
                                width: modResultsList.width - 6
                                height: 64
                                radius: Theme.radiusSm
                                color: resultHover.hovered ? Theme.surfaceAlt : Theme.card
                                border.width: 1
                                border.color: resultHover.hovered ? Theme.borderHi : Theme.border

                                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 8
                                    spacing: 8

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6
                                            Text {
                                                Layout.fillWidth: true
                                                text: model.title
                                                color: Theme.text
                                                font.pixelSize: Theme.fontSm
                                                font.weight: Font.DemiBold
                                                elide: Text.ElideRight
                                            }
                                            Text {
                                                text: model.slug
                                                color: Theme.dim
                                                font.pixelSize: Theme.fontXs
                                                elide: Text.ElideRight
                                                Layout.maximumWidth: 100
                                            }
                                        }
                                        Text {
                                            Layout.fillWidth: true
                                            text: model.description
                                            color: Theme.muted
                                            font.pixelSize: Theme.fontXs
                                            elide: Text.ElideRight
                                        }
                                        Text {
                                            text: qsTr("%1 downloads").arg(model.downloadsLabel)
                                            color: Theme.dim
                                            font.pixelSize: Theme.fontXs
                                        }
                                    }

                                    RButton {
                                        size: "sm"
                                        variant: "tonal"
                                        icon: "plus"
                                        text: qsTr("Install")
                                        enabled: root.api
                                            ? !root.api.serverModsBusy && !root.api.serverBusy && !root.selectedVanilla
                                            : false
                                        onClicked: root.installServerMod(model.slug)
                                    }
                                }

                                HoverHandler { id: resultHover }
                            }
                        }

                        RIcon {
                            id: modResultsEmpty
                            anchors.centerIn: parent
                            visible: serverModResultsModel.count === 0 && !(root.api && root.api.serverModsBusy)
                            name: "search"
                            size: 24
                            color: Theme.dim
                        }
                    }
                }

                // Installed mods + local file
                ColumnLayout {
                    Layout.preferredWidth: 252
                    Layout.minimumWidth: 252
                    Layout.maximumWidth: 252
                    Layout.fillHeight: true
                    spacing: 6

                    RowLayout {
                        spacing: 8
                        Text {
                            text: qsTr("Installed (%1)").arg(serverModsModel.count)
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                            font.weight: Font.DemiBold
                            font.letterSpacing: 0.7
                        }
                        Item { Layout.fillWidth: true }
                        RButton {
                            size: "sm"
                            variant: "ghost"
                            icon: "folder"
                            text: qsTr("Folder")
                            onClicked: root.api.openServerDir(root.api.selectedServer, true)
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border
                        clip: true

                        ListView {
                            id: installedModsList
                            anchors.fill: parent
                            anchors.margins: 6
                            clip: true
                            spacing: 4
                            model: serverModsModel
                            boundsBehavior: Flickable.StopAtBounds
                            add: Transition {
                                NumberAnimation { properties: "opacity"; from: 0; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                            }
                            remove: Transition {
                                NumberAnimation { property: "opacity"; to: 0; duration: Theme.durFast }
                            }

                            delegate: Rectangle {
                                width: installedModsList.width - 6
                                height: 36
                                radius: Theme.radiusSm
                                color: modRowHover.hovered ? Theme.surfaceAlt : "transparent"

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 2
                                    spacing: 4

                                    RIcon {
                                        name: "box"
                                        size: 14
                                        color: Theme.accent
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        text: model.fileName
                                        color: Theme.text
                                        font.pixelSize: Theme.fontSm
                                        elide: Text.ElideMiddle
                                    }
                                    RIconButton {
                                        icon: "trash"
                                        tone: "danger"
                                        buttonSize: 28
                                        iconSize: 13
                                        enabled: root.api ? !root.api.serverBusy : false
                                        onClicked: root.removeServerMod(model.fileName)
                                    }
                                }

                                HoverHandler { id: modRowHover }
                            }
                        }

                        Text {
                            anchors.centerIn: parent
                            visible: serverModsModel.count === 0
                            text: qsTr("No mods installed")
                            color: Theme.dim
                            font.pixelSize: Theme.fontSm
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        RTextField {
                            Layout.fillWidth: true
                            icon: "folder"
                            placeholder: qsTr("/path/to/mod.jar")
                            text: root.localModPath
                            onEdited: function (value) { root.localModPath = value; }
                            onAccepted: root.addLocalMod()
                        }
                        RButton {
                            size: "sm"
                            variant: "secondary"
                            icon: "plus"
                            text: qsTr("Add")
                            enabled: root.api ? !root.api.serverBusy && !root.selectedVanilla : false
                            onClicked: root.addLocalMod()
                        }
                    }
                    Text {
                        Layout.fillWidth: true
                        visible: root.selectedRunning
                        text: qsTr("Restart the server to apply changes")
                        color: Theme.dim
                        font.pixelSize: Theme.fontXs
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }
    }

    RDialog {
        id: netDialog
        icon: "shield"
        title: qsTr("Server network and firewall")
        confirmText: qsTr("Prepare rules")
        dialogWidth: 540

        Column {
            width: parent.width
            spacing: 12

            Rectangle {
                width: parent.width
                height: netStatusRow.implicitHeight + 22
                radius: Theme.radiusMd
                color: root.sel.firewallApplied && root.sel.firewallPortMatches
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.08)
                    : (root.sel.firewallApplied
                        ? Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.1)
                        : Theme.surfaceAlt)
                border.width: 1
                border.color: root.sel.firewallApplied && root.sel.firewallPortMatches
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                    : (root.sel.firewallApplied
                        ? Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.4)
                        : Theme.border)

                RowLayout {
                    id: netStatusRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    spacing: 10
                    RIcon {
                        name: root.sel.firewallApplied ? "shield" : "info"
                        size: 17
                        color: root.sel.firewallApplied
                            ? (root.sel.firewallPortMatches ? Theme.accent : Theme.warning)
                            : Theme.muted
                    }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text {
                            Layout.fillWidth: true
                            text: root.sel.firewallApplied
                                ? (root.sel.firewallPortMatches
                                    ? qsTr("Runa rules are active for TCP %1").arg(root.sel.firewallPort)
                                    : qsTr("Runa rules are set for TCP %1, server uses %2").arg(root.sel.firewallPort).arg(root.sel.port))
                                : qsTr("Runa firewall rules are not applied")
                            color: Theme.text
                            font.pixelSize: Theme.fontSm
                            font.weight: Font.Medium
                            wrapMode: Text.WordWrap
                        }
                        Text {
                            Layout.fillWidth: true
                            text: root.sel.firewallApplied && root.sel.firewallNetwork !== ""
                                ? qsTr("ZeroTier network %1 · interface %2").arg(root.sel.firewallNetwork).arg("zt*")
                                : qsTr("ZeroTier creates a private network without port forwarding")
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                            wrapMode: Text.WordWrap
                        }
                    }
                }
            }

            Text {
                width: parent.width
                text: qsTr("Runa opens only the Minecraft TCP port on the ZeroTier interface, keeps other incoming traffic blocked and prevents internet exposure. Administrator rights are requested via polkit (pkexec).")
                color: Theme.muted
                font.pixelSize: Theme.fontSm
                wrapMode: Text.WordWrap
            }

            Column {
                width: parent.width
                spacing: 6
                Text {
                    text: qsTr("ZeroTier network ID (optional)")
                    color: Theme.muted
                    font.pixelSize: Theme.fontSm
                    font.weight: Font.Medium
                }
                RTextField {
                    id: netNetwork
                    width: parent.width
                    icon: "globe"
                    placeholder: root.sel.networkSelected !== ""
                        ? root.sel.networkSelected
                        : qsTr("16 hex characters; defaults to Friends settings")
                }
            }

            Column {
                width: parent.width
                spacing: 6
                Text {
                    text: qsTr("TCP port (optional)")
                    color: Theme.muted
                    font.pixelSize: Theme.fontSm
                    font.weight: Font.Medium
                }
                RTextField {
                    id: netPort
                    width: parent.width
                    icon: "globe"
                    placeholder: qsTr("Defaults to server port %1").arg(root.sel.port || 25565)
                }
            }

            Rectangle {
                width: parent.width
                height: 1
                color: Theme.border
            }

            RowLayout {
                width: parent.width
                spacing: 10
                RButton {
                    variant: "danger"
                    icon: "trash"
                    text: qsTr("Remove Runa rules")
                    enabled: root.api ? root.sel.firewallApplied && !root.api.serverBusy : false
                    onClicked: {
                        root.api.removeServerNet(root.api.selectedServer);
                        netDialog.close();
                    }
                }
                Item { Layout.fillWidth: true }
                Text {
                    text: qsTr("Friends also require this PC and the friend to be in the same network")
                    color: Theme.dim
                    font.pixelSize: Theme.fontXs
                    wrapMode: Text.WordWrap
                    horizontalAlignment: Text.AlignRight
                    Layout.maximumWidth: 260
                }
            }
        }

        onAccepted: root.submitNet()
    }

    FileDialog {
        id: serverPackFileDialog
        title: qsTr("Add a server resource pack .zip")
        nameFilters: [qsTr("Zip archives (*.zip)")]
        onAccepted: {
            if (root.api && root.hasSelection && selectedFile.toString() !== "")
                root.api.addServerResourcePackFileUrl(root.api.selectedServer, selectedFile.toString());
        }
    }

    RDialog {
        id: resourcePacksDialog
        icon: "image"
        title: qsTr("Server resource packs")
        confirmText: ""
        cancelText: qsTr("Close")
        dialogWidth: 860

        ColumnLayout {
            width: parent.width
            height: 500
            spacing: 10

            // Active pack advertised in server.properties
            Rectangle {
                id: activePackCard
                Layout.fillWidth: true
                Layout.preferredHeight: activePackRow.implicitHeight + 24
                radius: Theme.radiusMd
                readonly property bool active: root.api ? root.api.serverResourcePackUrl !== "" : false
                color: active
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.09)
                    : Theme.surfaceAlt
                border.width: 1
                border.color: active
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.36)
                    : Theme.border
                antialiasing: true

                Behavior on color { ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic } }
                Behavior on border.color { ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic } }

                RowLayout {
                    id: activePackRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    spacing: 12

                    Rectangle {
                        width: 38
                        height: 38
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.14)
                        RIcon {
                            anchors.centerIn: parent
                            name: activePackCard.active ? "check" : "image"
                            size: 18
                            color: Theme.accent
                        }
                    }

                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 2
                        Text {
                            Layout.fillWidth: true
                            text: !activePackCard.active
                                ? qsTr("No resource pack offered")
                                : (root.api && root.api.serverResourcePackRequired
                                    ? qsTr("Resource pack required for players")
                                    : qsTr("Resource pack offered to players"))
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                        }
                        Text {
                            Layout.fillWidth: true
                            visible: root.api ? root.api.serverResourcePackUrl !== "" : false
                            text: root.api ? root.api.serverResourcePackUrl : ""
                            color: Theme.muted
                            font.pixelSize: Theme.fontXs
                            elide: Text.ElideMiddle
                        }
                        Text {
                            Layout.fillWidth: true
                            visible: root.api ? root.api.serverResourcePackSha1 !== "" : false
                            text: root.api ? qsTr("SHA1: %1").arg(root.api.serverResourcePackSha1) : ""
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                            elide: Text.ElideMiddle
                        }
                    }

                    RButton {
                        visible: root.api ? root.api.serverResourcePackUrl !== "" : false
                        size: "sm"
                        variant: "danger"
                        icon: "close"
                        text: qsTr("Turn off")
                        enabled: root.api ? !root.api.serverResourcePacksBusy : false
                        onClicked: root.api.clearServerResourcePack(root.api.selectedServer)
                    }
                    RButton {
                        size: "sm"
                        variant: "primary"
                        icon: "image"
                        text: qsTr("Offer pack")
                        enabled: root.api
                            ? serverResourcePacksModel.count > 0 && !root.api.serverResourcePacksBusy
                            : false
                        onClicked: root.openResourcePackOffer("")
                    }
                }
            }

            Rectangle {
                visible: root.selectedRunning
                Layout.fillWidth: true
                Layout.preferredHeight: packRestartRow.implicitHeight + 18
                radius: Theme.radiusMd
                color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.1)
                border.width: 1
                border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.35)
                RowLayout {
                    id: packRestartRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 10
                    spacing: 8
                    RIcon { name: "alert"; size: 15; color: Theme.warning }
                    Text {
                        Layout.fillWidth: true
                        text: qsTr("Restart the server to apply resource pack changes")
                        color: Theme.warning
                        font.pixelSize: Theme.fontSm
                        wrapMode: Text.WordWrap
                    }
                }
            }

            // Modrinth search
            RowLayout {
                Layout.fillWidth: true
                spacing: 8

                RTextField {
                    id: packSearch
                    Layout.fillWidth: true
                    icon: "search"
                    placeholder: qsTr("Search resource packs on Modrinth")
                    onAccepted: root.runPackSearch()
                }
                RButton {
                    variant: "primary"
                    icon: "search"
                    text: qsTr("Search")
                    loading: root.api ? root.api.serverResourcePacksBusy : false
                    enabled: root.api ? !root.api.serverResourcePacksBusy : false
                    onClicked: root.runPackSearch()
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 12

                // Modrinth results
                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    Layout.minimumWidth: 220
                    spacing: 6

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border
                        clip: true

                        ListView {
                            id: packResultsList
                            anchors.fill: parent
                            anchors.margins: 6
                            clip: true
                            spacing: 6
                            model: serverResourcePackResultsModel
                            boundsBehavior: Flickable.StopAtBounds
                            add: Transition {
                                NumberAnimation { properties: "opacity,scale"; from: 0; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                            }

                            delegate: Rectangle {
                                width: packResultsList.width - 6
                                height: 64
                                radius: Theme.radiusSm
                                color: packResultHover.hovered ? Theme.surfaceAlt : Theme.card
                                border.width: 1
                                border.color: packResultHover.hovered ? Theme.borderHi : Theme.border

                                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    anchors.rightMargin: 8
                                    spacing: 8

                                    ColumnLayout {
                                        Layout.fillWidth: true
                                        spacing: 2
                                        RowLayout {
                                            Layout.fillWidth: true
                                            spacing: 6
                                            Text {
                                                Layout.fillWidth: true
                                                text: model.title
                                                color: Theme.text
                                                font.pixelSize: Theme.fontSm
                                                font.weight: Font.DemiBold
                                                elide: Text.ElideRight
                                            }
                                            Text {
                                                text: model.slug
                                                color: Theme.dim
                                                font.pixelSize: Theme.fontXs
                                                elide: Text.ElideRight
                                                Layout.maximumWidth: 100
                                            }
                                        }
                                        Text {
                                            Layout.fillWidth: true
                                            text: model.description
                                            color: Theme.muted
                                            font.pixelSize: Theme.fontXs
                                            elide: Text.ElideRight
                                        }
                                        Text {
                                            text: qsTr("%1 downloads").arg(model.downloadsLabel)
                                            color: Theme.dim
                                            font.pixelSize: Theme.fontXs
                                        }
                                    }

                                    RButton {
                                        size: "sm"
                                        variant: "tonal"
                                        icon: "download"
                                        text: qsTr("Install")
                                        enabled: root.api ? !root.api.serverResourcePacksBusy && !root.api.serverBusy : false
                                        onClicked: root.installServerPack(model.slug)
                                    }
                                }

                                HoverHandler { id: packResultHover }
                            }
                        }

                        RIcon {
                            anchors.centerIn: parent
                            visible: serverResourcePackResultsModel.count === 0
                                && !(root.api && root.api.serverResourcePacksBusy)
                            name: "search"
                            size: 24
                            color: Theme.dim
                        }
                    }
                }

                // Local server pack library
                ColumnLayout {
                    Layout.preferredWidth: 270
                    Layout.minimumWidth: 270
                    Layout.maximumWidth: 270
                    Layout.fillHeight: true
                    spacing: 6

                    RowLayout {
                        spacing: 8
                        Text {
                            text: qsTr("Library (%1)").arg(serverResourcePacksModel.count)
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                            font.weight: Font.DemiBold
                            font.letterSpacing: 0.7
                        }
                        Item { Layout.fillWidth: true }
                        RButton {
                            size: "sm"
                            variant: "ghost"
                            icon: "folder"
                            text: qsTr("Folder")
                            onClicked: root.api.openServerResourcePackDir(root.api.selectedServer)
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border
                        clip: true

                        ListView {
                            id: installedPacksList
                            anchors.fill: parent
                            anchors.margins: 6
                            clip: true
                            spacing: 4
                            model: serverResourcePacksModel
                            boundsBehavior: Flickable.StopAtBounds
                            add: Transition {
                                NumberAnimation { properties: "opacity"; from: 0; to: 1; duration: Theme.durMid; easing.type: Easing.OutCubic }
                            }
                            remove: Transition {
                                NumberAnimation { property: "opacity"; to: 0; duration: Theme.durFast }
                            }

                            delegate: Rectangle {
                                width: installedPacksList.width - 6
                                height: 38
                                radius: Theme.radiusSm
                                color: root.selectedPackFile === model.fileName
                                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.09)
                                    : (packRowHover.hovered ? Theme.surfaceAlt : "transparent")

                                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 8
                                    anchors.rightMargin: 2
                                    spacing: 4

                                    RIcon {
                                        name: "image"
                                        size: 14
                                        color: Theme.accent
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        text: model.fileName
                                        color: Theme.text
                                        font.pixelSize: Theme.fontSm
                                        elide: Text.ElideMiddle
                                    }
                                    RIconButton {
                                        icon: "globe"
                                        tone: "surface"
                                        buttonSize: 28
                                        iconSize: 13
                                        tooltip: qsTr("Offer to players")
                                        enabled: root.api ? !root.api.serverResourcePacksBusy : false
                                        onClicked: root.openResourcePackOffer(model.fileName)
                                    }
                                    RIconButton {
                                        icon: "trash"
                                        tone: "danger"
                                        buttonSize: 28
                                        iconSize: 13
                                        enabled: root.api ? !root.api.serverResourcePacksBusy : false
                                        onClicked: root.removeServerPack(model.fileName)
                                    }
                                }

                                HoverHandler { id: packRowHover }
                            }
                        }

                        Text {
                            anchors.centerIn: parent
                            visible: serverResourcePacksModel.count === 0
                            text: qsTr("Library is empty")
                            color: Theme.dim
                            font.pixelSize: Theme.fontSm
                        }
                    }

                    RButton {
                        Layout.fillWidth: true
                        size: "sm"
                        variant: "secondary"
                        icon: "plus"
                        text: qsTr("Add local .zip")
                        enabled: root.api ? !root.api.serverResourcePacksBusy : false
                        onClicked: serverPackFileDialog.open()
                    }
                }
            }
        }
    }

    RDialog {
        id: packOfferDialog
        icon: "image"
        title: qsTr("Offer resource pack")
        confirmText: offerMode.currentIndex === 1
            ? qsTr("Start hosting")
            : qsTr("Offer to players")
        dialogWidth: 540

        ColumnLayout {
            width: parent.width
            spacing: 12

            RSegmented {
                id: offerMode
                Layout.fillWidth: true
                options: [qsTr("Public URL"), qsTr("Host from this PC")]
                currentIndex: 1
                onActivated: function (index) {
                    offerMode.currentIndex = index;
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: selectedPackRow.implicitHeight + 20
                radius: Theme.radiusMd
                color: Theme.surfaceAlt
                border.width: 1
                border.color: Theme.border

                RowLayout {
                    id: selectedPackRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 10
                    spacing: 10
                    RIcon { name: "image"; size: 17; color: Theme.accent }
                    Text {
                        Layout.fillWidth: true
                        text: root.selectedPackFile !== ""
                            ? root.selectedPackFile
                            : qsTr("No resource pack chosen")
                        color: Theme.text
                        font.pixelSize: Theme.fontSm
                        font.weight: Font.DemiBold
                        elide: Text.ElideMiddle
                    }
                }
            }

            Rectangle {
                visible: root.selectedRunning
                Layout.fillWidth: true
                implicitHeight: offerRestartRow.implicitHeight + 18
                radius: Theme.radiusMd
                color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.1)
                border.width: 1
                border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.35)
                RowLayout {
                    id: offerRestartRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 10
                    spacing: 8
                    RIcon { name: "alert"; size: 15; color: Theme.warning }
                    Text {
                        Layout.fillWidth: true
                        text: qsTr("Restart the server to apply resource pack changes")
                        color: Theme.warning
                        font.pixelSize: Theme.fontSm
                        wrapMode: Text.WordWrap
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                visible: offerMode.currentIndex === 1
                implicitHeight: packHostRow.implicitHeight + 20
                radius: Theme.radiusMd
                color: root.packHostActive
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.09)
                    : Theme.surfaceAlt
                border.width: 1
                border.color: root.packHostActive
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.36)
                    : Theme.border

                Behavior on color { ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic } }
                Behavior on border.color { ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic } }

                RowLayout {
                    id: packHostRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 10
                    spacing: 10

                    RIcon {
                        name: "wifi"
                        size: 17
                        color: root.packHostActive ? Theme.accent : Theme.dim
                    }
                    Text {
                        Layout.fillWidth: true
                        text: root.packHostActive
                            ? root.api.serverResourcePackHostUrl
                            : (root.packHostPending ? qsTr("Starting host…") : qsTr("Not hosting"))
                        color: root.packHostActive ? Theme.text : Theme.muted
                        font.pixelSize: Theme.fontSm
                        elide: Text.ElideMiddle
                    }
                    RSpinner {
                        visible: root.packHostPending
                        size: 14
                    }
                    RIconButton {
                        visible: root.packHostActive
                        icon: "copy"
                        tone: "surface"
                        buttonSize: 30
                        iconSize: 14
                        tooltip: qsTr("Copy URL")
                        onClicked: root.copyPackUrl(root.api.serverResourcePackHostUrl)
                    }
                    RButton {
                        visible: root.packHostActive
                        size: "sm"
                        variant: "danger"
                        icon: "stop"
                        text: qsTr("Stop")
                        onClicked: root.api.stopServerResourcePackHost()
                    }
                }
            }

            ColumnLayout {
                Layout.fillWidth: true
                visible: offerMode.currentIndex === 0
                spacing: 6
                Text {
                    text: qsTr("Public URL")
                    color: Theme.muted
                    font.pixelSize: Theme.fontSm
                    font.weight: Font.Medium
                }
                RTextField {
                    id: offerUrl
                    Layout.fillWidth: true
                    icon: "globe"
                    placeholder: qsTr("https://example.com/packs/name.zip")
                }
            }

            Rectangle {
                Layout.fillWidth: true
                implicitHeight: offerRequireRow.implicitHeight + 22
                radius: Theme.radiusMd
                color: offerRequire.checked
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.08)
                    : Theme.surfaceAlt
                border.width: 1
                border.color: offerRequire.checked
                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.35)
                    : Theme.border

                Behavior on color { ColorAnimation { duration: Theme.durFast } }

                RowLayout {
                    id: offerRequireRow
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.margins: 12
                    spacing: 12
                    RSwitch { id: offerRequire }
                    Text {
                        Layout.fillWidth: true
                        text: qsTr("Require the resource pack")
                        color: Theme.text
                        font.pixelSize: Theme.fontMd
                        font.weight: Font.Medium
                    }
                }
            }
        }

        onAccepted: {
            if (offerMode.currentIndex === 1) {
                if (root.api && root.hasSelection && root.selectedPackFile !== "")
                    root.api.startServerResourcePackHost(root.api.selectedServer,
                                                         root.selectedPackFile,
                                                         offerRequire.checked);
            } else {
                root.submitPackOffer();
            }
        }
    }

    TextEdit {
        id: packClipboard
        visible: false
        width: 0
        height: 0
    }
}
