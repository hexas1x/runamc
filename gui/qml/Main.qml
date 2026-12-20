import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Runa 1.0

ApplicationWindow {
    id: window

    width: 1200
    height: 800
    minimumWidth: 1000
    minimumHeight: 680
    visible: true
    color: Theme.bg
    title: qsTr("Runa — offline Minecraft launcher")
    // "none": Runa's own frameless title bar. "system": native Qt frame.
    flags: Qt.Window | (api.frameless ? Qt.FramelessWindowHint : 0)

    onClosing: {
        if (typeof api.shutdownPackHost === "function")
            api.shutdownPackHost();
    }

    property int page: 0
    property string logOpen: ""
    property string createLoader: "vanilla"
    property bool maximized: visibility === Window.Maximized
    property string pendingRemove: ""
    property var versionChoices: []
    // Boot animation state. `bootSplash` is a snapshot taken once in
    // Component.onCompleted so toggling the setting later never replays it.
    property bool bootSplash: false
    property bool shellRevealed: false

    readonly property var pageIds: ["home", "library", "content", "friends", "servers", "settings"]
    readonly property var pageNames: [qsTr("Home"), qsTr("Builds"), qsTr("Content"), qsTr("Friends"), qsTr("Servers"), qsTr("Settings")]
    readonly property string pageId: pageIds[page]
    readonly property string selectedBuild: api.selectedInstance
    readonly property var build: selectedBuild !== "" ? window.findBuild(selectedBuild) : ({})

    Backend { id: api }

    ListModel { id: buildsModel }
    ListModel { id: versionsModel }
    ListModel { id: contentModel }
    ListModel { id: contentResultsModel }
    ListModel { id: pendingModel }

    Timer {
        interval: 160
        running: true
        repeat: true
        onTriggered: api.poll()
    }

    Connections {
        target: api
        function onInstancesJsonChanged() { window.reloadBuilds(); }
        function onVersionsJsonChanged() { window.reloadVersions(); }
        function onContentJsonChanged() { window.reloadContent(); }
        function onContentResultsJsonChanged() { window.reloadContentResults(); }
        function onStatusChanged() {
            if (api.status !== "")
                toast.show(api.status, false);
        }
        function onLogTextChanged() { logView.scrollToBottom(); }
        function onFramelessChanged() { window.reassertVisibility(); }
    }

    // ---------------------------------------------------------------- helpers

    function findBuild(name) {
        for (var i = 0; i < buildsModel.count; ++i) {
            var row = buildsModel.get(i);
            if (row.name === name)
                return row;
        }
        return ({});
    }

    function installedCount() {
        var total = 0;
        for (var i = 0; i < buildsModel.count; ++i)
            if (buildsModel.get(i).installed === true)
                total += 1;
        return total;
    }

    function reloadBuilds() {
        var keep = selectedBuild;
        buildsModel.clear();
        try {
            var rows = JSON.parse(api.instancesJson);
            for (var i = 0; i < rows.length; ++i) {
                rows[i].loaderVersion = rows[i].loaderVersion || "";
                buildsModel.append(rows[i]);
            }
        } catch (error) {
            console.warn("bad instances json", error);
        }
        if (keep !== api.selectedInstance && api.selectedInstance !== "")
            return;
        if (buildsModel.count > 0 && api.selectedInstance === "")
            api.selectInstance(buildsModel.get(0).name);
    }

    function reloadVersions() {
        versionsModel.clear();
        try {
            var rows = JSON.parse(api.versionsJson);
            var choices = [];
            for (var i = 0; i < rows.length; ++i) {
                versionsModel.append(rows[i]);
                if (rows[i].kind === "release" || rows[i].type === "release" || rows[i].release === true)
                    choices.push(rows[i].id);
            }
            window.versionChoices = choices;
        } catch (error) {
            console.warn("bad versions json", error);
        }
    }

    function reloadContent() {
        contentModel.clear();
        try {
            var rows = JSON.parse(api.contentJson);
            for (var i = 0; i < rows.length; ++i)
                contentModel.append({ fileName: rows[i] });
        } catch (error) {
            console.warn("bad content json", error);
        }
    }

    function reloadContentResults() {
        contentResultsModel.clear();
        try {
            var rows = JSON.parse(api.contentResultsJson);
            for (var i = 0; i < rows.length; ++i)
                contentResultsModel.append(rows[i]);
        } catch (error) {
            console.warn("bad content results json", error);
        }
    }

    function showPage(id) {
        if (id === "mods" || id === "resourcepacks" || id === "shaders") {
            if (api)
                api.selectContentKind(id);
            page = 2;
            return;
        }
        var index = pageIds.indexOf(id);
        if (index >= 0)
            page = index;
    }

    function toast(message, critical) {
        toastItem.show(message, critical === true);
    }

    // Swapping the window frame recreates the native window on some
    // platforms; make sure it stays visible afterwards.
    function reassertVisibility() {
        Qt.callLater(function () {
            window.visible = true;
            if (window.visibility === Window.Hidden)
                window.show();
        });
    }

    function playBuild(name) {
        if (name === "")
            return;
        api.selectInstance(name);
        api.playSelected();
        logOpen = "log";
    }

    function installBuild(name) {
        if (name === "")
            return;
        api.selectInstance(name);
        api.installSelected();
    }

    Item {
        id: stage
        anchors.fill: parent

    // ------------------------------------------------------------ background
    RAmbient {
        anchors.fill: parent
        opacity: 0.9
    }

    Item {
        id: shell
        anchors.fill: parent
        opacity: window.shellRevealed ? 1 : 0
        scale: window.shellRevealed ? 1 : 0.988
        transformOrigin: Item.Center

        // ---------------------------------------------------------- titlebar
        Item {
            id: titleBar
            width: parent.width
            height: api.frameless ? 46 : 0
            visible: api.frameless
            z: 10
            opacity: window.shellRevealed ? 1 : 0
            transform: Translate { id: titleShift; y: window.shellRevealed ? 0 : -8 }

            MouseArea {
                anchors.fill: parent
                onPressed: window.startSystemMove()
                onDoubleClicked: window.visibility = window.maximized
                    ? Window.Windowed : Window.Maximized
            }

            Row {
                anchors.left: parent.left
                anchors.leftMargin: 18
                anchors.verticalCenter: parent.verticalCenter
                spacing: 10

                Rectangle {
                    width: 24
                    height: 24
                    radius: 7
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: Theme.accent }
                        GradientStop { position: 1; color: Qt.hsla((Theme.accent.hslHue + 0.1) % 1.0, 0.65, 0.55, 1) }
                    }
                    Text {
                        anchors.centerIn: parent
                        text: "R"
                        color: Theme.accentText
                        font.pixelSize: 14
                        font.weight: Font.ExtraBold
                    }
                }
                Text {
                    text: "Runa"
                    color: Theme.text
                    font.pixelSize: Theme.fontLg
                    font.weight: Font.Bold
                    font.letterSpacing: 0.2
                    anchors.verticalCenter: parent.verticalCenter
                }
                RBadge {
                    text: "OFFLINE"
                    small: true
                    anchors.verticalCenter: parent.verticalCenter
                }
            }

            Text {
                id: pageTitle
                anchors.centerIn: parent
                text: window.pageNames[window.page]
                color: Theme.dim
                font.pixelSize: Theme.fontSm
                font.weight: Font.Medium
                opacity: 1
                transform: Translate {
                    id: pageTitleShift
                    y: 0
                }
                ParallelAnimation {
                    id: pageTitleReveal
                    NumberAnimation {
                        target: pageTitle
                        property: "opacity"
                        from: 0
                        to: 1
                        duration: Theme.durMid
                        easing.type: Easing.OutCubic
                    }
                    NumberAnimation {
                        target: pageTitleShift
                        property: "y"
                        from: 5
                        to: 0
                        duration: Theme.durMid
                        easing.type: Easing.OutCubic
                    }
                }
                Connections {
                    target: window
                    function onPageChanged() { pageTitleReveal.restart(); }
                }
            }

            Row {
                anchors.right: parent.right
                anchors.rightMargin: 10
                anchors.verticalCenter: parent.verticalCenter
                spacing: 2

                RIconButton {
                    icon: "minimize"
                    iconSize: 14
                    onClicked: window.showMinimized()
                }
                RIconButton {
                    icon: window.maximized ? "restore" : "maximize"
                    iconSize: 13
                    onClicked: window.visibility = window.maximized
                        ? Window.Windowed : Window.Maximized
                }
                RIconButton {
                    icon: "close"
                    tone: "danger"
                    iconSize: 14
                    onClicked: window.close()
                }
            }
        }
        // ----------------------------------------------------------- sidebar
        Rectangle {
            id: sidebar
            anchors.top: titleBar.bottom
            anchors.bottom: parent.bottom
            anchors.left: parent.left
            // Native frame: no custom title bar, so inset the sidebar into a
            // rounded panel instead of letting the window edge cut it.
            anchors.topMargin: api.frameless ? 12 : 0
            anchors.bottomMargin: api.frameless ? 12 : 0
            anchors.leftMargin: api.frameless ? 12 : 0
            width: 224
            radius: api.frameless ? Theme.radiusLg : 0
            antialiasing: true
            color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b,
                           api.frameless ? 0.82 : 0.55)
            border.width: api.frameless ? 1 : 0
            border.color: Theme.border
            opacity: window.shellRevealed ? 1 : 0
            Behavior on radius {
                NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
            }
            transform: Translate { id: sidebarShift; x: window.shellRevealed ? 0 : -16 }

            Rectangle {
                anchors.right: parent.right
                anchors.top: parent.top
                anchors.bottom: parent.bottom
                anchors.topMargin: parent.radius
                anchors.bottomMargin: parent.radius
                width: 1
                color: Theme.border
                opacity: 0.8
            }

            Column {
                id: navColumn
                anchors.top: parent.top
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.topMargin: 10
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                spacing: 3

                Text {
                    text: qsTr("GAME")
                    color: Theme.dim
                    font.pixelSize: Theme.fontXs
                    font.weight: Font.DemiBold
                    font.letterSpacing: 1.1
                    leftPadding: 10
                    topPadding: 6
                    bottomPadding: 4
                }
                RNavItem {
                    width: parent.width
                    icon: "home"
                    label: qsTr("Home")
                    active: window.page === 0
                    onClicked: window.page = 0
                }
                RNavItem {
                    width: parent.width
                    icon: "grid"
                    label: qsTr("Builds")
                    hint: buildsModel.count > 0 ? String(buildsModel.count) : ""
                    active: window.page === 1
                    onClicked: window.page = 1
                }
                RNavItem {
                    width: parent.width
                    icon: "layers"
                    label: qsTr("Content")
                    active: window.page === 2
                    onClicked: window.page = 2
                }

                Text {
                    text: qsTr("NETWORK")
                    color: Theme.dim
                    font.pixelSize: Theme.fontXs
                    font.weight: Font.DemiBold
                    font.letterSpacing: 1.1
                    leftPadding: 10
                    topPadding: 14
                    bottomPadding: 4
                }
                RNavItem {
                    width: parent.width
                    icon: "users"
                    label: qsTr("Friends")
                    active: window.page === 3
                    onClicked: window.page = 3
                }
                RNavItem {
                    width: parent.width
                    icon: "server"
                    label: qsTr("Servers")
                    active: window.page === 4
                    onClicked: window.page = 4
                }

                Text {
                    text: qsTr("APPLICATION")
                    color: Theme.dim
                    font.pixelSize: Theme.fontXs
                    font.weight: Font.DemiBold
                    font.letterSpacing: 1.1
                    leftPadding: 10
                    topPadding: 14
                    bottomPadding: 4
                }
                RNavItem {
                    width: parent.width
                    icon: "gear"
                    label: qsTr("Settings")
                    active: window.page === 5
                    onClicked: window.page = 5
                }
            }

            Column {
                anchors.bottom: parent.bottom
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.margins: 12
                spacing: 8

                Item {
                    id: busyPanel
                    width: parent.width
                    height: api.busy ? 58 : 0
                    visible: height > 0.5
                    opacity: api.busy ? 1 : 0
                    clip: true

                    Behavior on height {
                        NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutQuint }
                    }
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                    }

                    Rectangle {
                        anchors.fill: parent
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border
                        antialiasing: true

                        Column {
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 7
                            Row {
                                width: parent.width
                                spacing: 7
                                RSpinner { size: 12; anchors.verticalCenter: parent.verticalCenter }
                                Text {
                                    width: parent.width - 19
                                    text: api.progressLabel
                                    color: Theme.text
                                    font.pixelSize: Theme.fontSm
                                    elide: Text.ElideRight
                                    anchors.verticalCenter: parent.verticalCenter
                                }
                            }
                            RProgressBar {
                                width: parent.width
                                value: api.progress
                                indeterminate: api.progress <= 0.001 || api.progress >= 1
                            }
                        }
                    }
                }

                Rectangle {
                    id: profileCard
                    width: parent.width
                    height: 62
                    radius: Theme.radiusMd
                    color: profileHover.hovered || window.page === 5
                        ? Theme.surfaceAlt : Theme.surface
                    border.width: 1
                    border.color: window.page === 5 ? Theme.borderHi : Theme.border
                    antialiasing: true
                    scale: profileTap.pressed ? 0.97 : (profileHover.hovered ? 1.015 : 1)

                    Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                    Behavior on border.color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                    Behavior on scale {
                        SpringAnimation {
                            spring: Theme.springFastStiff
                            damping: Theme.springFastDamp
                            mass: Theme.springMass
                        }
                    }

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 10
                        anchors.rightMargin: 10
                        spacing: 10

                        Rectangle {
                            width: 34
                            height: 34
                            radius: 17
                            anchors.verticalCenter: parent.verticalCenter
                            gradient: Gradient {
                                orientation: Gradient.Horizontal
                                GradientStop { position: 0; color: Theme.accent }
                                GradientStop { position: 1; color: Qt.hsla((Theme.accent.hslHue + 0.08) % 1.0, 0.6, 0.5, 1) }
                            }
                            Text {
                                anchors.centerIn: parent
                                text: api.userName.length > 0
                                    ? api.userName.charAt(0).toUpperCase() : "?"
                                color: Theme.accentText
                                font.pixelSize: 15
                                font.weight: Font.Bold
                            }
                        }

                        Column {
                            width: parent.width - 44
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2
                            Text {
                                width: parent.width
                                text: api.userName !== "" ? api.userName : qsTr("Unnamed")
                                color: Theme.text
                                font.pixelSize: Theme.fontMd
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                            }
                            Text {
                                width: parent.width
                                text: api.playerUuid.substring(0, 8) + "…"
                                color: Theme.dim
                                font.pixelSize: Theme.fontXs
                                elide: Text.ElideRight
                            }
                        }
                    }

                    HoverHandler { id: profileHover; cursorShape: Qt.PointingHandCursor }
                    TapHandler { id: profileTap; onTapped: window.page = 5 }
                }

            }
        }

        // ----------------------------------------------------------- content
        // Frameless (Qt) mode: sidebar and content are two rounded panels
        // floating on the ambient canvas with equal 12 px gutters.
        Rectangle {
            radius: api.frameless ? Theme.radiusLg : 0
            antialiasing: true
            color: Qt.rgba(Theme.surface.r, Theme.surface.g, Theme.surface.b,
                           api.frameless ? 0.42 : 0)
            border.width: api.frameless ? 1 : 0
            border.color: Theme.border
            anchors.top: titleBar.bottom
            anchors.bottom: parent.bottom
            anchors.left: sidebar.right
            anchors.right: parent.right
            anchors.topMargin: api.frameless ? 4 : 0
            anchors.bottomMargin: api.frameless ? 4 : 0
            anchors.rightMargin: api.frameless ? 12 : 0
            anchors.leftMargin: api.frameless ? 12 : 0

            Item {
                id: pageHost
                anchors.fill: parent
                anchors.leftMargin: 28
                anchors.rightMargin: 28
                anchors.topMargin: 8
                anchors.bottomMargin: 8
                opacity: window.shellRevealed ? 1 : 0
                transform: Translate { id: pageShift; y: window.shellRevealed ? 0 : 12 }

                HomePage {
                    anchors.fill: parent
                    api: api
                    app: window
                    builds: buildsModel
                    visible: opacity > 0.01
                    opacity: window.page === 0 ? 1 : 0
                    enabled: window.page === 0
                    scale: 0.985 + 0.015 * opacity
                    transformOrigin: Item.Center
                    transform: Translate { y: (1 - opacity) * 10 }
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }
                }

                LibraryPage {
                    anchors.fill: parent
                    api: api
                    app: window
                    builds: buildsModel
                    visible: opacity > 0.01
                    opacity: window.page === 1 ? 1 : 0
                    enabled: window.page === 1
                    scale: 0.985 + 0.015 * opacity
                    transformOrigin: Item.Center
                    transform: Translate { y: (1 - opacity) * 10 }
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }
                }

                ModsPage {
                    anchors.fill: parent
                    api: api
                    app: window
                    installed: contentModel
                    results: contentResultsModel
                    pending: pendingModel
                    visible: opacity > 0.01
                    opacity: window.page === 2 ? 1 : 0
                    enabled: window.page === 2
                    scale: 0.985 + 0.015 * opacity
                    transformOrigin: Item.Center
                    transform: Translate { y: (1 - opacity) * 10 }
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }
                }

                FriendsPage {
                    anchors.fill: parent
                    api: api
                    app: window
                    visible: opacity > 0.01
                    opacity: window.page === 3 ? 1 : 0
                    enabled: window.page === 3
                    scale: 0.985 + 0.015 * opacity
                    transformOrigin: Item.Center
                    transform: Translate { y: (1 - opacity) * 10 }
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }
                }

                ServersPage {
                    id: serversPage
                    anchors.fill: parent
                    api: api
                    app: window
                    visible: opacity > 0.01
                    opacity: window.page === 4 ? 1 : 0
                    enabled: window.page === 4
                    scale: 0.985 + 0.015 * opacity
                    transformOrigin: Item.Center
                    transform: Translate { y: (1 - opacity) * 10 }
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }
                }

                SettingsPage {
                    anchors.fill: parent
                    api: api
                    app: window
                    visible: opacity > 0.01
                    opacity: window.page === 5 ? 1 : 0
                    enabled: window.page === 5
                    scale: 0.985 + 0.015 * opacity
                    transformOrigin: Item.Center
                    transform: Translate { y: (1 - opacity) * 10 }
                    Behavior on opacity {
                        NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                    }
                }
            }
        }

        // --------------------------------------------------------- log drawer
        Item {
            id: logPanel
            anchors.left: sidebar.right
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            anchors.leftMargin: api.frameless ? 12 : 0
            anchors.rightMargin: api.frameless ? 12 : 0
            anchors.bottomMargin: api.frameless ? 12 : 0
            height: window.logOpen === "log" ? 208 : 0
            visible: height > 0.5
            enabled: window.logOpen === "log"
            clip: true
            z: 40

            Behavior on height {
                NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutQuint }
            }

            Rectangle {
                anchors.fill: parent
                color: Qt.rgba(Theme.bgDeep.r, Theme.bgDeep.g, Theme.bgDeep.b, 0.96)
                border.width: 0
                opacity: window.logOpen === "log" ? 1 : 0
                transform: Translate {
                    y: window.logOpen === "log" ? 0 : 24
                    Behavior on y {
                        NumberAnimation { duration: Theme.durSlow; easing.type: Easing.OutCubic }
                    }
                }

                Behavior on opacity {
                    NumberAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic }
                }

                Rectangle {
                    anchors.top: parent.top
                    width: parent.width
                    height: 1
                    color: Theme.borderHi
                }

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 1
                    height: 42
                    color: Theme.surface

                    Row {
                        anchors.fill: parent
                        anchors.leftMargin: 20
                        anchors.rightMargin: 12
                        spacing: 8
                        RIcon {
                            name: "terminal"
                            size: 15
                            color: Theme.accent
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Text {
                            text: qsTr("Launch log")
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            font.weight: Font.DemiBold
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        RBadge {
                            text: api.playing ? "RUNNING" : "IDLE"
                            tone: api.playing ? "ok" : "neutral"
                            small: true
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        Item { width: 8; height: 1 }
                        Text {
                            width: parent.width - 320
                            text: api.selectedInstance
                            color: Theme.dim
                            font.pixelSize: Theme.fontSm
                            elide: Text.ElideRight
                            anchors.verticalCenter: parent.verticalCenter
                        }
                        RIconButton {
                            icon: "close"
                            iconSize: 14
                            anchors.verticalCenter: parent.verticalCenter
                            onClicked: window.logOpen = ""
                        }
                    }
                }

                Flickable {
                    id: logView
                    anchors.top: parent.top
                    anchors.topMargin: 44
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.bottom: parent.bottom
                    anchors.margins: 2
                    anchors.leftMargin: 18
                    anchors.rightMargin: 12
                    clip: true
                    contentWidth: width
                    contentHeight: logLine.height + 12
                    boundsBehavior: Flickable.StopAtBounds

                    function scrollToBottom() {
                        contentY = Math.max(0, contentHeight - height);
                    }

                    Text {
                        id: logLine
                        width: logView.width
                        text: api.logText !== "" ? api.logText : qsTr("Log is empty. Launch a build.")
                        color: api.logText !== "" ? Theme.muted : Theme.dim
                        font.family: "monospace"
                        font.pixelSize: Theme.fontSm
                        lineHeight: 1.35
                        wrapMode: Text.WrapAnywhere
                    }
                }
            }
        }

        RToast {
            id: toastItem
            z: 150
            anchors.horizontalCenter: parent.horizontalCenter
            anchors.bottom: logPanel.top
            anchors.bottomMargin: 20
        }

        // ----------------------------------------------------------- dialogs
        RDialog {
            id: createDialog
            icon: "plus"
            title: qsTr("New build")
            subtitle: qsTr("A separate folder with mods, worlds and settings")
            confirmText: qsTr("Create")
            dialogWidth: 500

            Column {
                width: parent.width
                spacing: 14

                RTextField {
                    id: buildName
                    width: parent.width
                    placeholder: qsTr("Build name")
                    icon: "box"
                    onAccepted: createDialog.accepted()
                }

                Column {
                    width: parent.width
                    spacing: 7
                    Text {
                        text: qsTr("Minecraft version")
                        color: Theme.muted
                        font.pixelSize: Theme.fontSm
                        font.weight: Font.Medium
                    }
                    RSelect {
                        id: buildVersion
                        width: parent.width
                        icon: "grid"
                        placeholder: qsTr("Loading version list…")
                        options: window.versionChoices
                    }
                }

                Column {
                    width: parent.width
                    spacing: 7
                    Text {
                        text: qsTr("Loader")
                        color: Theme.muted
                        font.pixelSize: Theme.fontSm
                        font.weight: Font.Medium
                    }
                    Row {
                        width: parent.width
                        spacing: 10
                        RSegmented {
                            width: parent.width - loaderNote.width - 10
                            options: ["Vanilla", "NeoForge"]
                            currentIndex: window.createLoader === "neoforge" ? 1 : 0
                            onActivated: function (index) {
                                window.createLoader = index === 1 ? "neoforge" : "vanilla";
                            }
                        }
                        Text {
                            id: loaderNote
                            text: window.createLoader === "neoforge"
                                ? qsTr("mods supported") : qsTr("no mods")
                            color: Theme.dim
                            font.pixelSize: Theme.fontXs
                            anchors.verticalCenter: parent.verticalCenter
                        }
                    }
                }

                RTextField {
                    id: loaderVersion
                    width: parent.width
                    icon: "chip"
                    placeholder: qsTr("NeoForge version (empty = latest)")
                    visible: window.createLoader === "neoforge"
                }
            }

            onAccepted: window.createFromDialog()
        }

        RDialog {
            id: removeDialog
            icon: "trash"
            title: qsTr("Delete build?")
            subtitle: qsTr("The build folder, worlds and mods will be removed from disk.")
            confirmText: qsTr("Delete")
            danger: true
            dialogWidth: 440

            Text {
                width: parent.width
                text: window.pendingRemove
                color: Theme.text
                font.pixelSize: Theme.fontMd
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
            }

            onAccepted: {
                api.removeInstance(window.pendingRemove);
                window.pendingRemove = "";
                close();
            }
        }

    }

        // --------------------------------------------------------- boot splash
        // Sits above the whole shell, then destroys itself when dissolved.
        Loader {
            id: splashLoader
            anchors.fill: parent
            z: 200
            active: window.bootSplash
            sourceComponent: Component {
                RSplash {
                    version: api.version
                    onReveal: window.revealShell()
                    onDone: window.bootSplash = false
                }
            }
        }
    }

    // Shell hand-off: chrome settles first, the page content follows.
    ParallelAnimation {
        id: shellReveal

        NumberAnimation {
            target: shell
            property: "opacity"
            from: 0
            to: 1
            duration: Theme.durMid + 80
            easing.type: Easing.OutCubic
        }
        NumberAnimation {
            target: shell
            property: "scale"
            from: 0.988
            to: 1
            duration: Theme.durExpressive + 80
            easing.type: Easing.OutQuint
        }
        SequentialAnimation {
            PauseAnimation { duration: 40 }
            ParallelAnimation {
                NumberAnimation {
                    target: titleBar
                    property: "opacity"
                    from: 0
                    to: 1
                    duration: Theme.durMid
                    easing.type: Easing.OutCubic
                }
                NumberAnimation {
                    target: titleShift
                    property: "y"
                    from: -8
                    to: 0
                    duration: Theme.durSlow
                    easing.type: Easing.OutQuint
                }
                NumberAnimation {
                    target: sidebar
                    property: "opacity"
                    from: 0
                    to: 1
                    duration: Theme.durMid
                    easing.type: Easing.OutCubic
                }
                NumberAnimation {
                    target: sidebarShift
                    property: "x"
                    from: -16
                    to: 0
                    duration: Theme.durSlow
                    easing.type: Easing.OutQuint
                }
            }
        }
        SequentialAnimation {
            PauseAnimation { duration: 120 }
            ParallelAnimation {
                NumberAnimation {
                    target: pageHost
                    property: "opacity"
                    from: 0
                    to: 1
                    duration: Theme.durMid
                    easing.type: Easing.OutCubic
                }
                NumberAnimation {
                    target: pageShift
                    property: "y"
                    from: 12
                    to: 0
                    duration: Theme.durSlow + 120
                    easing.type: Easing.OutQuint
                }
            }
        }
    }

    function revealShell() {
        if (window.shellRevealed)
            return;
        window.shellRevealed = true;
        shellReveal.restart();
    }

    // Safety net: if the splash ever fails to load, the shell still appears.
    Timer {
        interval: 6000
        running: window.bootSplash && !window.shellRevealed
        onTriggered: {
            window.bootSplash = false;
            window.revealShell();
        }
    }

    // ------------------------------------------------------------- actions

    function openCreate() {
        buildName.text = "";
        loaderVersion.text = "";
        window.createLoader = "vanilla";
        if (buildVersion.currentIndex < 0 && versionChoices.length > 0)
            buildVersion.currentIndex = 0;
        createDialog.open();
    }

    function confirmRemove(name) {
        window.pendingRemove = name;
        removeDialog.open();
    }

    function createFromDialog() {
        var name = buildName.text.trim();
        if (name === "") {
            window.toast(qsTr("Enter a build name"), true);
            return;
        }
        if (window.findBuild(name).name !== undefined) {
            window.toast(qsTr("A build with this name already exists"), true);
            return;
        }
        if (buildVersion.currentIndex < 0
                || buildVersion.currentIndex >= versionChoices.length) {
            window.toast(qsTr("Select a Minecraft version"), true);
            return;
        }
        var version = versionChoices[buildVersion.currentIndex];
        api.createInstance(name, version, window.createLoader,
                           loaderVersion.text.trim());
        createDialog.close();
        window.page = 1;
    }

    onVersionChoicesChanged: {
        if (versionChoices.length > 0 && buildVersion.currentIndex < 0)
            buildVersion.currentIndex = 0;
    }

    Shortcut { sequence: "Ctrl+1"; onActivated: window.page = 0 }
    Shortcut { sequence: "Ctrl+2"; onActivated: window.page = 1 }
    Shortcut { sequence: "Ctrl+3"; onActivated: window.page = 2 }
    Shortcut { sequence: "Ctrl+4"; onActivated: window.page = 3 }
    Shortcut { sequence: "Ctrl+5"; onActivated: window.page = 4 }
    Shortcut { sequence: "Ctrl+6"; onActivated: window.page = 5 }
    Shortcut {
        sequence: "Ctrl+L"
        onActivated: window.logOpen = window.logOpen === "log" ? "" : "log"
    }
    Shortcut {
        sequence: "Ctrl+N"
        onActivated: window.openCreate()
    }
    Shortcut {
        sequence: "Escape"
        onActivated: {
            if (createDialog.opened)
                createDialog.close();
            else if (removeDialog.opened)
                removeDialog.close();
            else if (window.logOpen === "log")
                window.logOpen = "";
        }
    }

    Component.onCompleted: {
        window.bootSplash = api.splashEnabled;
        window.shellRevealed = !window.bootSplash;
        window.reloadBuilds();
        window.reloadVersions();
        window.reloadContent();
        window.reloadContentResults();
        if (api.accent !== "")
            Theme.accent = api.accent;
        var start = window.pageIds.indexOf(api.startPage);
        if (start >= 0)
            window.page = start;
        else if (api.startPage === "mods" || api.startPage === "mods-installed") {
            window.page = 2;
            api.selectContentKind("mods");
        }
        else if (api.startPage === "resourcepacks" || api.startPage === "resourcepacks-installed") {
            window.page = 2;
            api.selectContentKind("resourcepacks");
        }
        else if (api.startPage === "shaders" || api.startPage === "shaders-installed") {
            window.page = 2;
            api.selectContentKind("shaders");
        }
        else if (api.startPage === "create")
            window.openCreate();
        else if (api.startPage === "log") {
            window.page = 1;
            window.logOpen = "log";
        }
        else if (api.startPage === "remove")
            window.confirmRemove(api.selectedInstance);
        else if (api.startPage === "toast")
            window.toast(qsTr("Settings saved"))
        else if (api.startPage === "server-create"
                 || api.startPage === "server-import"
                 || api.startPage === "server-remove"
                 || api.startPage === "server-wipe"
                 || api.startPage === "server-mods"
                 || api.startPage === "server-net"
                 || api.startPage === "server-start"
                 || api.startPage === "server-resourcepacks"
                 || api.startPage === "server-resourcepack-offer") {
            window.page = 4;
            Qt.callLater(function () {
                if (api.startPage === "server-create")
                    serversPage.openCreate();
                else if (api.startPage === "server-import")
                    serversPage.openImport();
                else if (api.startPage === "server-remove")
                    serversPage.openRemove();
                else if (api.startPage === "server-wipe")
                    serversPage.openWipe();
                else if (api.startPage === "server-mods")
                    serversPage.openMods();
                else if (api.startPage === "server-net")
                    serversPage.openNet();
                else if (api.startPage === "server-start")
                    serversPage.openStart();
                else if (api.startPage === "server-resourcepacks")
                    serversPage.openResourcePacks();
                else if (api.startPage === "server-resourcepack-offer")
                    serversPage.openResourcePackOffer();
            });
        }
        if (window.versionChoices.length === 0)
            api.refresh();
    }

    // Dev helper: RUNA_SCREENSHOT=/path.png renders the window, then quits
    // (RUNA_SCREENSHOT_AT=<ms> overrides the 1400 ms settle delay).
    Timer {
        interval: api.screenshotDelay
        running: api.screenshotPath !== ""
        onTriggered: stage.grabToImage(function (result) {
            result.saveToFile(api.screenshotPath);
            Qt.quit();
        })
    }
}
