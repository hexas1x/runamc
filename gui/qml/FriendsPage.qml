import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Runa 1.0

// Friends page: ZeroTier status, network selection, firewall preparation,
// saved servers and local network security settings.
Item {
    id: root

    property var api: null
    property var app: null
    property var info: ({})
    property string copyFeedback: ""

    readonly property var zeroTier: info.zeroTier || ({})
    readonly property var helper: info.helper || ({})
    readonly property var helperResponse: helper.response || ({})
    readonly property var helperState: helperResponse.state || null
    readonly property var nft: helperResponse.nft || null
    readonly property var networks: zeroTier.networks || []

    readonly property string nodeId: (zeroTier.node && zeroTier.node.nodeId)
        ? String(zeroTier.node.nodeId) : ""
    readonly property bool ztAvailable: zeroTier.available === true
    readonly property bool ztOnline: ztAvailable && !!(zeroTier.node && zeroTier.node.online)
    readonly property bool ztNeedsRoot: zeroTier.needsRoot === true
        || !!(helperResponse.authtoken && helperResponse.authtoken.readable === false)

    readonly property var selectedNetwork: {
        if (!info.selectedNetwork)
            return null;
        for (var i = 0; i < networks.length; ++i) {
            if (String(networks[i].id).toLowerCase() === String(info.selectedNetwork).toLowerCase())
                return networks[i];
        }
        return null;
    }
    readonly property bool selectedPublic: selectedNetwork !== null && selectedNetwork.kind === "PUBLIC"
    readonly property bool selectedDenied: selectedNetwork !== null && selectedNetwork.status === "ACCESS_DENIED"
    readonly property bool selectedReady: selectedNetwork !== null
        && selectedNetwork.status === "OK"
        && selectedNetwork.kind === "PRIVATE"
        && !!selectedNetwork.interface
        && selectedNetwork.interface.indexOf("zt") === 0
        && selectedNetwork.assignedAddresses && selectedNetwork.assignedAddresses.length > 0
    readonly property bool prepared: info.prepared === true
    readonly property bool portFresh: info.portFresh === true
    readonly property bool helperInstalled: helper.installed === true
    readonly property bool nftOk: nft !== null && nft.available === true && nft.accessible === true && nft.tablePresent === true
    readonly property bool pendingLan: (info.pendingLanPort || 0) > 0
    readonly property string connectionAddress: info.connectionAddress || ""
    readonly property int effectivePort: info.port || info.defaultPort || 25565

    ListModel { id: networksModel }
    ListModel { id: serversModel }

    function reloadNet() {
        try {
            info = JSON.parse(api.netJson || "{}");
        } catch (error) {
            console.warn("bad net json", error);
            info = ({});
        }
        rebuildNetworks();
        rebuildServers();
        if (pendingLan) {
            lanDialog.lanPort = info.pendingLanPort;
            lanDialog.oldPort = info.statePort || info.defaultPort || 25565;
            if (!lanDialog.opened)
                lanDialog.open();
        } else if (lanDialog.opened) {
            lanDialog.close();
        }
    }

    function rebuildNetworks() {
        networksModel.clear();
        for (var i = 0; i < networks.length; ++i) {
            var net = networks[i];
            var address = "-";
            if (net.assignedAddresses && net.assignedAddresses.length > 0)
                address = String(net.assignedAddresses[0]).split("/")[0];
            var flags = "allowDefault=" + (net.allowDefault ? qsTr("yes") : qsTr("no"))
                + " · allowGlobal=" + (net.allowGlobal ? qsTr("yes") : qsTr("no"))
                + " · allowManaged=" + (net.allowManaged ? qsTr("yes") : qsTr("no"));
            networksModel.append({
                id: net.id,
                name: net.name || "-",
                status: net.status || qsTr("?"),
                kind: net.kind || qsTr("?"),
                address: address,
                iface: net.interface || "-",
                flags: flags,
                selected: info.selectedNetwork
                    && String(net.id).toLowerCase() === String(info.selectedNetwork).toLowerCase(),
                isPublic: net.kind === "PUBLIC",
                isDenied: net.status === "ACCESS_DENIED",
                homeRoutes: (net.homeLanRoutes && net.homeLanRoutes.length > 0)
                    ? net.homeLanRoutes.join(", ") : ""
            });
        }
    }

    function rebuildServers() {
        serversModel.clear();
        var list = info.servers || [];
        for (var i = 0; i < list.length; ++i) {
            var server = list[i];
            serversModel.append({
                index: i,
                name: server.name,
                address: server.address,
                port: server.port,
                endpoint: netAddress(server.address, server.port)
            });
        }
    }

    function netAddress(address, port) {
        if (String(address).indexOf(":") >= 0)
            return "[" + address + "]:" + port;
        return address + ":" + port;
    }

    function copyText(text) {
        if (!text)
            return;
        clipboard.text = text;
        clipboard.selectAll();
        clipboard.copy();
        root.copyFeedback = qsTr("Copied: %1").arg(text);
        copyTimer.restart();
    }

    function notify(message, critical) {
        if (root.app && typeof root.app.toast === "function")
            root.app.toast(message, critical === true);
    }

    function submitJoin() {
        var id = joinField.text.trim();
        if (id.length !== 16) {
            root.notify(qsTr("Enter a 16 hex character Network ID"), true);
            return;
        }
        if (!root.api || root.api.netBusy)
            return;
        joinDialog.close();
        root.api.joinNetwork(id);
    }

    Connections {
        target: root.api
        function onNetJsonChanged() { root.reloadNet(); }
    }

    Component.onCompleted: {
        reloadNet();
        if (api)
            api.refreshNet();
    }

    Timer {
        id: copyTimer
        interval: 2200
        onTriggered: root.copyFeedback = ""
    }

    // Hidden helper used by copyText() to push text into the system clipboard.
    TextEdit {
        id: clipboard
        visible: false
        width: 1
        height: 1
    }

    // ------------------------------------------------------------- page body
    Flickable {
        id: pageFlick
        anchors.fill: parent
        clip: true
        contentWidth: width
        contentHeight: pageContent.height + 24
        boundsBehavior: Flickable.StopAtBounds

        ScrollBar.vertical: ScrollBar {
            id: pageScroll
            policy: ScrollBar.AsNeeded
            contentItem: Rectangle {
                implicitWidth: 6
                radius: 3
                color: pageScroll.pressed
                    ? Theme.borderHi
                    : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.35)
                Behavior on color { ColorAnimation { duration: Theme.durFast } }
            }
            background: Item {}
        }

        ColumnLayout {
            id: pageContent
            width: pageFlick.width - 16
            spacing: 18

            // -------------------------------------------------------- header
            Item {
                Layout.fillWidth: true
                Layout.topMargin: 4
                implicitHeight: headColumn.implicitHeight

                ColumnLayout {
                    id: headColumn
                    anchors.left: parent.left
                    anchors.top: parent.top
                    spacing: 5

                    RowLayout {
                        spacing: 12
                        Text {
                            text: qsTr("Friends")
                            color: Theme.text
                            font.pixelSize: Theme.fontHero
                            font.weight: Font.Bold
                            font.letterSpacing: -0.4
                        }
                        RBadge {
                            text: root.ztOnline ? "ONLINE" : "OFFLINE"
                            tone: root.ztOnline ? "ok" : (root.ztAvailable || root.ztNeedsRoot ? "warn" : "danger")
                            small: true
                            Layout.alignment: Qt.AlignVCenter
                        }
                        RSpinner {
                            size: 14
                            visible: root.api ? root.api.netBusy : false
                            Layout.alignment: Qt.AlignVCenter
                        }
                    }
                }

                RowLayout {
                    anchors.right: parent.right
                    anchors.top: parent.top
                    spacing: 10

                    Text {
                        visible: opacity > 0.01
                        opacity: root.copyFeedback !== "" ? 1 : 0
                        text: root.copyFeedback
                        color: Theme.accent
                        font.pixelSize: Theme.fontSm
                        elide: Text.ElideMiddle
                        Layout.maximumWidth: 260
                        Layout.alignment: Qt.AlignVCenter
                        Behavior on opacity {
                            NumberAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic }
                        }
                    }
                    RIconButton {
                        icon: "refresh"
                        tone: "surface"
                        iconSize: 16
                        buttonSize: 38
                        enabled: root.api ? !root.api.netBusy : false
                        Layout.alignment: Qt.AlignVCenter
                        onClicked: root.api.refreshNet()
                    }
                }
            }

            // ------------------------------------------------- ZeroTier status
            RCard {
                Layout.fillWidth: true
                padding: 20

                ColumnLayout {
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    spacing: 12

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Rectangle {
                            width: 9
                            height: 9
                            radius: 5
                            color: !root.ztAvailable && !root.ztNeedsRoot ? Theme.danger
                                : (root.ztOnline ? Theme.accent : Theme.warning)
                            Behavior on color { ColorAnimation { duration: Theme.durMid } }
                        }
                        Text {
                            text: "ZeroTier"
                            color: Theme.text
                            font.pixelSize: Theme.fontLg
                            font.weight: Font.DemiBold
                        }
                        RBadge {
                            visible: !!(root.zeroTier.node && root.zeroTier.node.version)
                            text: root.zeroTier.node && root.zeroTier.node.version
                                ? "v" + root.zeroTier.node.version : ""
                            icon: "globe"
                            tone: "accent"
                            small: true
                        }
                        Item { Layout.fillWidth: true }

                        RowLayout {
                            spacing: 4
                            visible: root.nodeId !== ""
                            Text {
                                text: root.nodeId
                                color: Theme.muted
                                font.pixelSize: Theme.fontSm
                                font.family: "monospace"
                                elide: Text.ElideMiddle
                                Layout.maximumWidth: 200
                            }
                            RIconButton {
                                icon: "copy"
                                tone: "surface"
                                iconSize: 13
                                buttonSize: 28
                                tooltip: qsTr("Copy node ID")
                                onClicked: root.copyText(root.nodeId)
                            }
                        }
                        RBadge {
                            text: root.ztOnline ? "ONLINE" : "OFFLINE"
                            tone: root.ztOnline ? "ok" : (root.ztAvailable || root.ztNeedsRoot ? "warn" : "danger")
                            small: true
                        }
                    }

                    // Error from ZeroTier (ACCESS_DENIED is a warning).
                    Rectangle {
                        visible: !!root.zeroTier.error && !root.ztNeedsRoot
                        Layout.fillWidth: true
                        Layout.preferredHeight: ztErrorRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: root.zeroTier.accessDenied
                            ? Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.1)
                            : Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.1)
                        border.width: 1
                        border.color: root.zeroTier.accessDenied
                            ? Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.28)
                            : Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.28)

                        RowLayout {
                            id: ztErrorRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "alert"
                                size: 15
                                color: root.zeroTier.accessDenied ? Theme.warning : Theme.danger
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: root.zeroTier.error || ""
                                color: root.zeroTier.accessDenied ? Theme.warning : Theme.danger
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Root access needed for authtoken.secret: a notice with a one-time grant action.
                    Rectangle {
                        visible: root.ztNeedsRoot
                        Layout.fillWidth: true
                        Layout.preferredHeight: ztRootRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.08)
                        border.width: 1
                        border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.24)

                        RowLayout {
                            id: ztRootRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "lock"
                                size: 15
                                color: Theme.warning
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: root.zeroTier.needsRoot && root.zeroTier.error
                                    ? root.zeroTier.error
                                    : qsTr("Root access is required to read ZeroTier's authtoken.secret. Grant access once — Runa will request administrator rights via polkit.")
                                color: Theme.warning
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                            RButton {
                                text: qsTr("Grant access")
                                icon: "lock"
                                variant: "secondary"
                                size: "sm"
                                enabled: root.api ? !root.api.netBusy : false
                                onClicked: grantAccessDialog.open()
                            }
                        }
                    }

                    // ZeroTier not installed at all.
                    Rectangle {
                        visible: !root.ztAvailable && !root.zeroTier.accessDenied
                            && !root.ztNeedsRoot && !root.zeroTier.error
                        Layout.fillWidth: true
                        Layout.preferredHeight: ztMissingRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border

                        RowLayout {
                            id: ztMissingRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "info"
                                size: 15
                                color: Theme.muted
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("ZeroTier One is not installed. Runa does not bundle ZeroTier — install the zerotier-one package separately.")
                                color: Theme.muted
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Non-fatal ZeroTier warning.
                    Rectangle {
                        visible: !!root.zeroTier.warning
                        Layout.fillWidth: true
                        Layout.preferredHeight: ztWarnRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.08)
                        border.width: 1
                        border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.24)

                        RowLayout {
                            id: ztWarnRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "alert"
                                size: 15
                                color: Theme.warning
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: root.zeroTier.warning || ""
                                color: Theme.warning
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }
                }
            }

            // ---------------------------------------------- networks + actions
            RCard {
                Layout.fillWidth: true
                padding: 20

                ColumnLayout {
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    spacing: 12

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        RIcon {
                            name: "globe"
                            size: 16
                            color: Theme.accent
                        }
                        Text {
                            text: qsTr("ZeroTier networks")
                            color: Theme.text
                            font.pixelSize: Theme.fontLg
                            font.weight: Font.DemiBold
                        }
                        Item { Layout.fillWidth: true }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: Math.min(212, Math.max(58, networksModel.count * 68 + 12))
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border

                        ListView {
                            id: networksList
                            anchors.fill: parent
                            anchors.margins: 6
                            clip: true
                            spacing: 4
                            model: networksModel
                            boundsBehavior: Flickable.StopAtBounds

                            ScrollBar.vertical: ScrollBar {
                                id: networksScroll
                                policy: networksModel.count > 2 ? ScrollBar.AsNeeded : ScrollBar.AlwaysOff
                                contentItem: Rectangle {
                                    implicitWidth: 5
                                    radius: 2.5
                                    color: networksScroll.pressed
                                        ? Theme.borderHi
                                        : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.3)
                                }
                                background: Item {}
                            }

                            delegate: Rectangle {
                                required property string id
                                required property string name
                                required property string status
                                required property string kind
                                required property string address
                                required property string iface
                                required property string flags
                                required property bool selected
                                required property bool isPublic
                                required property bool isDenied
                                required property string homeRoutes

                                width: networksList.width
                                height: 64
                                radius: Theme.radiusSm + 2
                                color: selected
                                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.1)
                                    : (netHover.hovered ? Theme.surfaceAlt : "transparent")
                                border.width: 1
                                border.color: selected
                                    ? Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.45)
                                    : "transparent"

                                Behavior on color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                Behavior on border.color { ColorAnimation { duration: Theme.durFast; easing.type: Easing.OutCubic } }
                                antialiasing: true

                                ColumnLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 12
                                    anchors.rightMargin: 12
                                    anchors.topMargin: 8
                                    anchors.bottomMargin: 8
                                    spacing: 2

                                    RowLayout {
                                        Layout.fillWidth: true
                                        spacing: 8

                                        Rectangle {
                                            width: 7
                                            height: 7
                                            radius: 3.5
                                            color: selected ? Theme.accent : Theme.dim
                                            antialiasing: true
                                            Behavior on color { ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic } }
                                        }
                                        Text {
                                            text: id
                                            color: selected ? Theme.accent : Theme.text
                                            font.pixelSize: Theme.fontSm
                                            font.weight: Font.DemiBold
                                            font.family: "monospace"
                                        }
                                        Text {
                                            Layout.fillWidth: true
                                            text: name
                                            color: Theme.muted
                                            font.pixelSize: Theme.fontSm
                                            elide: Text.ElideRight
                                        }
                                        RBadge {
                                            text: kind
                                            tone: isPublic ? "danger" : "accent"
                                            small: true
                                        }
                                        Text {
                                            text: status
                                            color: isDenied ? Theme.danger : Theme.muted
                                            font.pixelSize: Theme.fontXs
                                            font.weight: Font.DemiBold
                                        }
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        text: "IP " + address + " · " + iface + " · " + flags
                                        color: Theme.dim
                                        font.pixelSize: Theme.fontXs
                                        elide: Text.ElideRight
                                    }
                                    Text {
                                        visible: isPublic || isDenied || homeRoutes !== ""
                                        Layout.fillWidth: true
                                        text: isPublic
                                            ? qsTr("PUBLIC network: automatic setup is forbidden, see the Central link in the warning.")
                                            : (isDenied
                                                ? qsTr("ACCESS_DENIED: the network owner must authorise the node ID in Central.")
                                                : qsTr("Managed routes into LAN: ") + homeRoutes)
                                        color: Theme.warning
                                        font.pixelSize: Theme.fontXs
                                        elide: Text.ElideRight
                                    }
                                }

                                HoverHandler {
                                    id: netHover
                                    cursorShape: Qt.PointingHandCursor
                                }
                                TapHandler {
                                    onTapped: root.api.selectZerotierNetwork(id)
                                }
                            }
                        }

                        Column {
                            visible: networksModel.count === 0
                            anchors.centerIn: parent
                            spacing: 6
                            RIcon {
                                name: "wifi"
                                size: 22
                                color: Theme.dim
                                anchors.horizontalCenter: parent.horizontalCenter
                            }
                            Text {
                                text: root.ztNeedsRoot
                                    ? qsTr("Grant access to ZeroTier to see networks")
                                    : (root.ztAvailable
                                        ? qsTr("No networks — join one by ID")
                                        : qsTr("Install and start ZeroTier One first"))
                                color: Theme.muted
                                font.pixelSize: Theme.fontSm
                            }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        RButton {
                            text: qsTr("Join")
                            icon: "plus"
                            variant: "secondary"
                            size: "sm"
                            enabled: root.api ? !root.api.netBusy : false
                            onClicked: {
                                joinField.text = root.info.selectedNetwork || "";
                                joinDialog.open();
                            }
                        }
                        RButton {
                            text: qsTr("Invite a friend")
                            icon: "users"
                            variant: "secondary"
                            size: "sm"
                            onClicked: inviteDialog.open()
                        }
                        RButton {
                            text: qsTr("Servers")
                            icon: "link"
                            variant: "secondary"
                            size: "sm"
                            onClicked: serversDialog.open()
                        }
                        Item { Layout.fillWidth: true }
                        RButton {
                            text: qsTr("Local network and security")
                            icon: "shield"
                            variant: "outline"
                            size: "sm"
                            onClicked: advancedDialog.open()
                        }
                    }
                }
            }

            // ------------------------------------------ protection & setup
            RCard {
                Layout.fillWidth: true
                padding: 20

                ColumnLayout {
                    anchors.top: parent.top
                    anchors.left: parent.left
                    anchors.right: parent.right
                    spacing: 12

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        Rectangle {
                            width: 9
                            height: 9
                            radius: 5
                            color: root.prepared && root.selectedReady && root.portFresh
                                ? Theme.accent
                                : (root.prepared ? Theme.warning : Theme.dim)
                            antialiasing: true
                            Behavior on color { ColorAnimation { duration: Theme.durMid; easing.type: Easing.OutCubic } }
                        }
                        Text {
                            Layout.fillWidth: true
                            text: root.prepared
                                ? (root.selectedReady && root.portFresh
                                    ? qsTr("Runa protects the selected network")
                                    : qsTr("Runa rules are applied but need attention"))
                                : qsTr("Runa protection is not configured")
                            color: root.prepared && root.selectedReady && root.portFresh
                                ? Theme.accent
                                : Theme.text
                            font.pixelSize: Theme.fontLg
                            font.weight: Font.DemiBold
                        }
                        RowLayout {
                            spacing: 7
                            visible: root.api ? root.api.netBusy : false
                            RSpinner { size: 12 }
                            Text {
                                text: qsTr("working…")
                                color: Theme.accent
                                font.pixelSize: Theme.fontSm
                            }
                        }
                    }

                    // No network selected.
                    Rectangle {
                        visible: root.selectedNetwork === null
                        Layout.fillWidth: true
                        Layout.preferredHeight: noNetRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border

                        RowLayout {
                            id: noNetRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "info"
                                size: 15
                                color: Theme.muted
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Choose a ZeroTier network above or join one by Network ID. The Network ID is stored in the shared Runa config.")
                                color: Theme.muted
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Public network warning (clickable -> ZeroTier Central).
                    Rectangle {
                        visible: root.selectedPublic
                        Layout.fillWidth: true
                        Layout.preferredHeight: publicRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.1)
                        border.width: 1
                        border.color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.28)

                        RowLayout {
                            id: publicRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "alert"
                                size: 15
                                color: Theme.danger
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Public network (PUBLIC): Runa forbids automatic setup. A network can only be made private in ZeroTier Central. Click to open Central.")
                                color: Theme.danger
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                            RIcon {
                                name: "external"
                                size: 15
                                color: Theme.danger
                                Layout.alignment: Qt.AlignVCenter
                            }
                        }
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Qt.openUrlExternally(root.info.centralUrl || "https://my.zerotier.com/")
                        }
                    }

                    // ACCESS_DENIED explanation.
                    Rectangle {
                        visible: root.selectedDenied
                        Layout.fillWidth: true
                        Layout.preferredHeight: deniedRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.1)
                        border.width: 1
                        border.color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.28)

                        RowLayout {
                            id: deniedRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "lock"
                                size: 15
                                color: Theme.danger
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("ACCESS_DENIED: node %1 is waiting for authorisation. The network owner must allow this node ID in ZeroTier Central.")
                                    .arg(root.nodeId !== "" ? root.nodeId : "?")
                                color: Theme.danger
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Selected network detail panel.
                    Rectangle {
                        visible: root.selectedNetwork !== null
                        Layout.fillWidth: true
                        Layout.preferredHeight: netDetail.implicitHeight + 28
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border

                        ColumnLayout {
                            id: netDetail
                            anchors.top: parent.top
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.margins: 14
                            spacing: 9

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8

                                RIcon {
                                    name: "globe"
                                    size: 15
                                    color: Theme.accent
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: (root.selectedNetwork ? root.selectedNetwork.id : "-")
                                        + (root.selectedNetwork && root.selectedNetwork.name
                                            ? " · " + root.selectedNetwork.name : "")
                                    color: Theme.text
                                    font.pixelSize: Theme.fontMd
                                    font.weight: Font.DemiBold
                                    font.family: "monospace"
                                    elide: Text.ElideRight
                                }
                                RBadge {
                                    text: root.selectedNetwork ? root.selectedNetwork.kind : ""
                                    tone: root.selectedPublic ? "danger" : "accent"
                                    small: true
                                }
                                RBadge {
                                    text: root.selectedNetwork ? root.selectedNetwork.status : ""
                                    tone: root.selectedNetwork && root.selectedNetwork.status === "OK"
                                        ? "ok" : "danger"
                                    small: true
                                }
                            }

                            Rectangle {
                                Layout.fillWidth: true
                                Layout.preferredHeight: 1
                                color: Theme.border
                            }

                            GridLayout {
                                Layout.fillWidth: true
                                columns: 2
                                columnSpacing: 16
                                rowSpacing: 6

                                Text {
                                    text: qsTr("IP address")
                                    color: Theme.dim
                                    font.pixelSize: Theme.fontSm
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: root.selectedNetwork
                                        ? (root.selectedNetwork.assignedAddresses
                                            && root.selectedNetwork.assignedAddresses.length > 0
                                            ? root.selectedNetwork.assignedAddresses.join(", ") : "-")
                                        : "-"
                                    color: Theme.text
                                    font.pixelSize: Theme.fontSm
                                    font.family: "monospace"
                                    wrapMode: Text.Wrap
                                }
                                Text {
                                    text: qsTr("Interface")
                                    color: Theme.dim
                                    font.pixelSize: Theme.fontSm
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: root.selectedNetwork && root.selectedNetwork.interface
                                        ? root.selectedNetwork.interface : "-"
                                    color: Theme.text
                                    font.pixelSize: Theme.fontSm
                                    font.family: "monospace"
                                }
                                Text {
                                    text: qsTr("Minecraft port")
                                    color: Theme.dim
                                    font.pixelSize: Theme.fontSm
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: String(root.effectivePort)
                                        + (root.info.lanPort ? qsTr(" (Open to LAN, session)") : qsTr(" (default)"))
                                    color: Theme.text
                                    font.pixelSize: Theme.fontSm
                                }
                                Text {
                                    text: qsTr("Network flags")
                                    color: Theme.dim
                                    font.pixelSize: Theme.fontSm
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: "allowDefault=" + (root.selectedNetwork && root.selectedNetwork.allowDefault ? qsTr("yes") : qsTr("no"))
                                        + " · allowGlobal=" + (root.selectedNetwork && root.selectedNetwork.allowGlobal ? qsTr("yes") : qsTr("no"))
                                        + " · allowManaged=" + (root.selectedNetwork && root.selectedNetwork.allowManaged ? qsTr("yes") : qsTr("no"))
                                    color: Theme.text
                                    font.pixelSize: Theme.fontSm
                                    wrapMode: Text.Wrap
                                }
                            }
                        }
                    }

                    // Home-LAN managed route warning.
                    Rectangle {
                        visible: root.selectedNetwork !== null
                            && root.selectedNetwork.homeLanRoutes
                            && root.selectedNetwork.homeLanRoutes.length > 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: lanRouteRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.08)
                        border.width: 1
                        border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.24)

                        RowLayout {
                            id: lanRouteRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "alert"
                                size: 15
                                color: Theme.warning
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Warning: managed routes lead into the home LAN: ")
                                    + (root.selectedNetwork && root.selectedNetwork.homeLanRoutes
                                        ? root.selectedNetwork.homeLanRoutes.join(", ") : "")
                                    + qsTr(". Runa does not remove them automatically (Central is required).")
                                color: Theme.warning
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Connection address for the friend to join.
                    Rectangle {
                        visible: root.connectionAddress !== ""
                        Layout.fillWidth: true
                        Layout.preferredHeight: addressRow.implicitHeight + 24
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.09)
                        border.width: 1
                        border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b,
                            root.prepared ? 0.45 : 0.22)

                        RowLayout {
                            id: addressRow
                            anchors.fill: parent
                            anchors.margins: 12
                            spacing: 10

                            Rectangle {
                                width: 34
                                height: 34
                                radius: Theme.radiusSm + 2
                                color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.14)
                                RIcon {
                                    anchors.centerIn: parent
                                    name: "link"
                                    size: 16
                                    color: Theme.accent
                                }
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 2
                                Text {
                                    text: qsTr("Address for a friend")
                                    color: Theme.muted
                                    font.pixelSize: Theme.fontXs
                                    font.weight: Font.DemiBold
                                    font.letterSpacing: 0.4
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: root.connectionAddress
                                    color: root.prepared ? Theme.accent : Theme.text
                                    font.pixelSize: Theme.fontMd
                                    font.weight: Font.DemiBold
                                    font.family: "monospace"
                                    elide: Text.ElideMiddle
                                }
                            }
                            RIconButton {
                                icon: "copy"
                                tone: "tonal"
                                iconSize: 15
                                buttonSize: 34
                                tooltip: qsTr("Copy address")
                                onClicked: root.copyText(root.connectionAddress)
                            }
                        }
                    }

                    // Port drift warning.
                    Rectangle {
                        visible: root.prepared && !root.portFresh
                        Layout.fillWidth: true
                        Layout.preferredHeight: staleRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.08)
                        border.width: 1
                        border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.24)

                        RowLayout {
                            id: staleRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "alert"
                                size: 15
                                color: Theme.warning
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("The Runa rule is open on port ") + (root.info.statePort || qsTr("?"))
                                    + qsTr(", while the current Minecraft port is ") + root.effectivePort
                                    + qsTr(". Update the port or prepare the network again.")
                                color: Theme.warning
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Prepared info note.
                    Rectangle {
                        visible: root.prepared
                        Layout.fillWidth: true
                        Layout.preferredHeight: prepNoteRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border

                        RowLayout {
                            id: prepNoteRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "shield"
                                size: 15
                                color: Theme.accent
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Runa opens only TCP ") + (root.info.statePort || root.effectivePort)
                                    + qsTr(" on ") + (root.info.stateInterface || "zt*")
                                    + qsTr(". Your friend must also apply Runa rules on their PC. An offline nickname is not protected from spoofing.")
                                color: Theme.muted
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Helper missing warning.
                    Rectangle {
                        visible: !root.helperInstalled
                        Layout.fillWidth: true
                        Layout.preferredHeight: helperMissingRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.08)
                        border.width: 1
                        border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.24)

                        RowLayout {
                            id: helperMissingRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "alert"
                                size: 15
                                color: Theme.warning
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("The runa-net-helper is not installed. System changes require: sudo ./install.sh --system")
                                color: Theme.warning
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.border
                    }

                    // Primary actions.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        RButton {
                            text: qsTr("Prepare network")
                            icon: "shield"
                            variant: "primary"
                            enabled: root.selectedReady && !root.selectedPublic
                                && !root.selectedDenied
                                && (root.api ? !root.api.netBusy : false)
                            onClicked: prepareConfirmDialog.open()
                        }
                        RButton {
                            text: qsTr("Reset Runa settings")
                            icon: "refresh"
                            variant: "danger"
                            enabled: root.api ? !root.api.netBusy : false
                            onClicked: resetConfirmDialog.open()
                        }
                        Item { Layout.fillWidth: true }
                        RBadge {
                            visible: root.selectedPublic || root.selectedDenied
                            text: qsTr("setup blocked")
                            icon: "lock"
                            tone: "danger"
                            small: true
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------ join network
    RDialog {
        id: joinDialog
        icon: "link"
        title: qsTr("Join a network")
        subtitle: qsTr("Runa will request polkit privileges and run zerotier-cli join for the selected Network ID. The network must be private and already created in ZeroTier Central.")
        confirmText: qsTr("Connect")
        cancelText: qsTr("Cancel")
        dialogWidth: 460

        Column {
            width: parent.width
            spacing: 10

            Text {
                text: "Network ID"
                color: Theme.muted
                font.pixelSize: Theme.fontSm
                font.weight: Font.Medium
            }
            RTextField {
                id: joinField
                width: parent.width
                icon: "globe"
                placeholder: qsTr("16 hex characters, e.g. 8056c2e21c000001")
                onAccepted: root.submitJoin()
            }
            Text {
                width: parent.width
                text: qsTr("A 16 hex character Network ID can be copied from ZeroTier Central.")
                color: Theme.dim
                font.pixelSize: Theme.fontXs
                wrapMode: Text.Wrap
            }
        }

        onAccepted: root.submitJoin()
    }

    // ------------------------------------------------------ invite friend
    RDialog {
        id: inviteDialog
        icon: "users"
        title: qsTr("Invite a friend to the network")
        subtitle: qsTr("ZeroTier connects you directly — without port forwarding or a public IP.")
        confirmText: ""
        cancelText: qsTr("Close")
        dialogWidth: 580

        Column {
            width: parent.width
            spacing: 12

            Text {
                width: parent.width
                text: qsTr("1. The network owner creates a private network in ZeroTier Central.\n"
                    + "2. The friend joins it by Network ID (the “Join” button or zerotier-cli join).\n"
                    + "3. The network owner authorises the friend's node ID in ZeroTier Central.\n"
                    + "4. Once the status is OK, Runa prepares protection on both PCs.")
                color: Theme.muted
                font.pixelSize: Theme.fontSm
                lineHeight: 1.35
                wrapMode: Text.Wrap
            }

            Rectangle {
                width: parent.width
                height: inviteCol.implicitHeight + 24
                radius: Theme.radiusMd
                color: Theme.surface
                border.width: 1
                border.color: Theme.border

                ColumnLayout {
                    id: inviteCol
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            text: "Network ID"
                            color: Theme.dim
                            font.pixelSize: Theme.fontSm
                        }
                        Text {
                            Layout.fillWidth: true
                            text: root.info.selectedNetwork || qsTr("no network selected")
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            font.family: "monospace"
                            elide: Text.ElideMiddle
                        }
                        RButton {
                            text: qsTr("Copy")
                            icon: "copy"
                            variant: "secondary"
                            size: "sm"
                            enabled: !!root.info.selectedNetwork
                            onClicked: root.copyText(root.info.selectedNetwork)
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.border
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            text: qsTr("Your node ID")
                            color: Theme.dim
                            font.pixelSize: Theme.fontSm
                        }
                        Text {
                            Layout.fillWidth: true
                            text: root.nodeId !== "" ? root.nodeId : "-"
                            color: Theme.text
                            font.pixelSize: Theme.fontMd
                            font.family: "monospace"
                            elide: Text.ElideMiddle
                        }
                        RButton {
                            text: qsTr("Copy")
                            icon: "copy"
                            variant: "secondary"
                            size: "sm"
                            enabled: root.nodeId !== ""
                            onClicked: root.copyText(root.nodeId)
                        }
                    }
                }
            }

            RowLayout {
                width: parent.width
                spacing: 8
                RButton {
                    text: qsTr("Open ZeroTier Central")
                    icon: "external"
                    variant: "tonal"
                    size: "sm"
                    onClicked: Qt.openUrlExternally(root.info.centralUrl || "https://my.zerotier.com/")
                }
                Item { Layout.fillWidth: true }
            }
        }
    }

    // ----------------------------------------------------- saved servers
    RDialog {
        id: serversDialog
        icon: "link"
        title: qsTr("Servers")
        subtitle: qsTr("Stored in <data directory>/servers.json without secrets. These are friends' addresses to copy into Minecraft.")
        confirmText: ""
        cancelText: qsTr("Close")
        dialogWidth: 640

        Column {
            width: parent.width
            spacing: 12

            Rectangle {
                width: parent.width
                height: 300
                radius: Theme.radiusMd
                color: Theme.surface
                border.width: 1
                border.color: Theme.border

                ListView {
                    id: serversList
                    anchors.fill: parent
                    anchors.margins: 6
                    clip: true
                    spacing: 4
                    model: serversModel
                    boundsBehavior: Flickable.StopAtBounds

                    ScrollBar.vertical: ScrollBar {
                        id: serversScroll
                        policy: ScrollBar.AsNeeded
                        contentItem: Rectangle {
                            implicitWidth: 5
                            radius: 2.5
                            color: serversScroll.pressed
                                ? Theme.borderHi
                                : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.3)
                        }
                        background: Item {}
                    }

                    delegate: Rectangle {
                        required property int index
                        required property string name
                        required property string endpoint

                        width: serversList.width
                        height: 46
                        radius: Theme.radiusSm
                        color: serverHover.hovered ? Theme.surfaceAlt : "transparent"

                        Behavior on color { ColorAnimation { duration: Theme.durFast } }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 4
                            spacing: 6

                            RIcon {
                                name: "wifi"
                                size: 14
                                color: Theme.accent
                            }
                            ColumnLayout {
                                Layout.fillWidth: true
                                spacing: 1
                                Text {
                                    Layout.fillWidth: true
                                    text: name
                                    color: Theme.text
                                    font.pixelSize: Theme.fontMd
                                    font.weight: Font.DemiBold
                                    elide: Text.ElideRight
                                }
                                Text {
                                    Layout.fillWidth: true
                                    text: endpoint
                                    color: Theme.muted
                                    font.pixelSize: Theme.fontXs
                                    font.family: "monospace"
                                    elide: Text.ElideMiddle
                                }
                            }
                            RIconButton {
                                icon: "copy"
                                tone: "surface"
                                iconSize: 14
                                buttonSize: 30
                                tooltip: qsTr("Copy address")
                                onClicked: root.copyText(endpoint)
                            }
                            RIconButton {
                                icon: "trash"
                                tone: "danger"
                                iconSize: 14
                                buttonSize: 30
                                tooltip: qsTr("Delete server")
                                onClicked: root.api.removeSavedServer(index)
                            }
                        }

                        HoverHandler { id: serverHover }
                    }
                }

                Text {
                    visible: serversModel.count === 0
                    anchors.centerIn: parent
                    text: qsTr("No saved servers yet")
                    color: Theme.muted
                    font.pixelSize: Theme.fontSm
                }
            }

            Rectangle {
                visible: !!(root.info.serversError)
                width: parent.width
                height: serversErrorRow.implicitHeight + 20
                radius: Theme.radiusMd
                color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.1)
                border.width: 1
                border.color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.28)

                RowLayout {
                    id: serversErrorRow
                    anchors.fill: parent
                    anchors.margins: 10
                    spacing: 9
                    RIcon {
                        name: "alert"
                        size: 15
                        color: Theme.danger
                        Layout.alignment: Qt.AlignTop
                    }
                    Text {
                        Layout.fillWidth: true
                        text: root.info.serversError || ""
                        color: Theme.danger
                        font.pixelSize: Theme.fontSm
                        wrapMode: Text.Wrap
                    }
                }
            }

            RowLayout {
                width: parent.width
                spacing: 8
                RButton {
                    text: qsTr("Add server")
                    icon: "plus"
                    variant: "primary"
                    size: "sm"
                    onClicked: {
                        serverName.text = "";
                        serverAddress.text = "";
                        serverPort.text = String(root.effectivePort);
                        addServerDialog.open();
                    }
                }
                Item { Layout.fillWidth: true }
            }
        }
    }

    // ------------------------------------------------------ add server
    RDialog {
        id: addServerDialog
        icon: "plus"
        title: qsTr("Add server")
        subtitle: qsTr("A friend's address on the ZeroTier network and the Minecraft port.")
        confirmText: qsTr("Add")
        cancelText: qsTr("Cancel")
        dialogWidth: 480

        Column {
            width: parent.width
            spacing: 10

            RTextField {
                id: serverName
                width: parent.width
                icon: "user"
                placeholder: qsTr("Name")
            }
            RTextField {
                id: serverAddress
                width: parent.width
                icon: "globe"
                placeholder: qsTr("IP or address (e.g. 10.147.20.9)")
            }
            RTextField {
                id: serverPort
                width: parent.width
                icon: "link"
                suffix: qsTr("port")
                placeholder: "25565"
                onAccepted: addServerDialog.accepted()
            }
        }

        onAccepted: {
            var port = parseInt(serverPort.text);
            if (!port || port < 1 || port > 65535)
                port = 25565;
            root.api.addSavedServer(serverName.text, serverAddress.text, port);
            if (serverName.text.trim() !== "" && serverAddress.text.trim() !== "") {
                serverName.text = "";
                serverAddress.text = "";
            }
            addServerDialog.close();
        }
    }

    // ------------------------------------------ local network & security
    RDialog {
        id: advancedDialog
        icon: "shield"
        title: qsTr("Local network and security")
        subtitle: qsTr("Minecraft port, automatic rule updates and helper status.")
        confirmText: ""
        cancelText: qsTr("Close")
        dialogWidth: 680

        Column {
            width: parent.width
            spacing: 12

            Flickable {
                width: parent.width
                height: 400
                clip: true
                contentWidth: width
                contentHeight: advColumn.implicitHeight + 6
                boundsBehavior: Flickable.StopAtBounds

                ScrollBar.vertical: ScrollBar {
                    id: advScroll
                    policy: ScrollBar.AsNeeded
                    contentItem: Rectangle {
                        implicitWidth: 5
                        radius: 2.5
                        color: advScroll.pressed
                            ? Theme.borderHi
                            : Qt.rgba(Theme.muted.r, Theme.muted.g, Theme.muted.b, 0.3)
                    }
                    background: Item {}
                }

                ColumnLayout {
                    id: advColumn
                    width: parent.width - 14
                    spacing: 10

                    Text {
                        Layout.fillWidth: true
                        text: qsTr("Runa does not bundle ZeroTier and does not open ports to the internet (no UPnP). Rules live only in the separate nftables table inet runa_net and do not change the global policy.")
                        color: Theme.muted
                        font.pixelSize: Theme.fontSm
                        wrapMode: Text.Wrap
                    }

                    // Selected network summary.
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: advNetCol.implicitHeight + 24
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border

                        ColumnLayout {
                            id: advNetCol
                            anchors.fill: parent
                            anchors.margins: 12
                            spacing: 4

                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Selected network: ") + (root.info.selectedNetwork || "-")
                                color: Theme.text
                                font.pixelSize: Theme.fontMd
                                font.weight: Font.DemiBold
                                font.family: "monospace"
                                wrapMode: Text.WrapAnywhere
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Type: ") + (root.selectedNetwork ? root.selectedNetwork.kind : "-")
                                    + qsTr(" · status: ") + (root.selectedNetwork ? root.selectedNetwork.status : "-")
                                    + " · allowDefault=" + (root.selectedNetwork && root.selectedNetwork.allowDefault ? qsTr("yes") : qsTr("no"))
                                    + " · allowGlobal=" + (root.selectedNetwork && root.selectedNetwork.allowGlobal ? qsTr("yes") : qsTr("no"))
                                    + " · allowManaged=" + (root.selectedNetwork && root.selectedNetwork.allowManaged ? qsTr("yes") : qsTr("no"))
                                color: Theme.muted
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Managed routes into home LAN.
                    Rectangle {
                        visible: root.selectedNetwork !== null
                            && root.selectedNetwork.homeLanRoutes
                            && root.selectedNetwork.homeLanRoutes.length > 0
                        Layout.fillWidth: true
                        Layout.preferredHeight: advLanRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.08)
                        border.width: 1
                        border.color: Qt.rgba(Theme.warning.r, Theme.warning.g, Theme.warning.b, 0.24)

                        RowLayout {
                            id: advLanRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "alert"
                                size: 15
                                color: Theme.warning
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Managed routes into the home LAN: ")
                                    + (root.selectedNetwork && root.selectedNetwork.homeLanRoutes
                                        ? root.selectedNetwork.homeLanRoutes.join(", ") : "")
                                    + qsTr(". Runa does not remove them automatically.")
                                color: Theme.warning
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Default Minecraft port.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                text: qsTr("Default Minecraft port")
                                color: Theme.text
                                font.pixelSize: Theme.fontMd
                                font.weight: Font.Medium
                            }
                            Text {
                                text: qsTr("Used in nftables rules and in the address for friends.")
                                color: Theme.dim
                                font.pixelSize: Theme.fontXs
                            }
                        }
                        RTextField {
                            id: defaultPortField
                            Layout.preferredWidth: 110
                            text: String(root.info.defaultPort || 25565)
                            icon: "link"
                            placeholder: "25565"
                            onAccepted: root.api.applyZerotierPort(parseInt(defaultPortField.text))
                        }
                        RButton {
                            text: qsTr("Save port")
                            icon: "check"
                            variant: "secondary"
                            size: "sm"
                            onClicked: {
                                var port = parseInt(defaultPortField.text);
                                if (!port || port < 1 || port > 65535) {
                                    root.notify(qsTr("Port must be in range 1..65535"), true);
                                    return;
                                }
                                root.api.applyZerotierPort(port);
                            }
                        }
                    }

                    // Auto-update rule on Open to LAN.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12

                        RSwitch {
                            checked: root.info.autoPrepare === true
                            Layout.alignment: Qt.AlignVCenter
                            onToggled: function (value) {
                                root.api.applyZerotierAutoPrepare(value);
                            }
                        }
                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                text: qsTr("Auto-update port on Open to LAN")
                                color: Theme.text
                                font.pixelSize: Theme.fontMd
                                font.weight: Font.Medium
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("After confirmation in the current game session, Runa will update the rule itself on Open to LAN")
                                color: Theme.muted
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: Theme.border
                    }

                    // Helper state.
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 9
                        RIcon {
                            name: "chip"
                            size: 15
                            color: root.helperInstalled ? Theme.accent : Theme.warning
                            Layout.alignment: Qt.AlignTop
                        }
                        Text {
                            Layout.fillWidth: true
                            text: qsTr("Helper: ") + (root.helperInstalled
                                ? (root.helper.path || qsTr("installed"))
                                : qsTr("not installed (sudo ./install.sh --system)"))
                            color: Theme.muted
                            font.pixelSize: Theme.fontSm
                            wrapMode: Text.WrapAnywhere
                        }
                    }

                    // Firewall (nftables) state.
                    RowLayout {
                        visible: root.nft !== null
                        Layout.fillWidth: true
                        spacing: 9
                        RIcon {
                            name: "shield"
                            size: 15
                            color: root.nft && root.nft.tablePresent === true ? Theme.accent : Theme.dim
                            Layout.alignment: Qt.AlignTop
                        }
                        Text {
                            Layout.fillWidth: true
                            text: root.nft
                                ? qsTr("nftables: ") + (root.nft.available ? qsTr("nft found") : qsTr("nft not found"))
                                    + (root.nft.tablePresent === true
                                        ? qsTr(", table inet runa_net present, port ") + (root.nft.port || qsTr("?"))
                                        : (root.nft.tablePresent === false
                                            ? qsTr(", table inet runa_net absent")
                                            : qsTr(", table state unavailable without root")))
                                    + (root.nft.error ? " (" + root.nft.error + ")" : "")
                                : ""
                            color: root.nft && root.nft.tablePresent === true ? Theme.accent : Theme.muted
                            font.pixelSize: Theme.fontSm
                            wrapMode: Text.Wrap
                        }
                    }

                    // Helper error.
                    Rectangle {
                        visible: !!(root.helper.error)
                        Layout.fillWidth: true
                        Layout.preferredHeight: helperErrRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.1)
                        border.width: 1
                        border.color: Qt.rgba(Theme.danger.r, Theme.danger.g, Theme.danger.b, 0.28)

                        RowLayout {
                            id: helperErrRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "alert"
                                size: 15
                                color: Theme.danger
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: root.helper.error || ""
                                color: Theme.danger
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    // Safety note.
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: advNoteRow.implicitHeight + 20
                        radius: Theme.radiusMd
                        color: Theme.surface
                        border.width: 1
                        border.color: Theme.border

                        RowLayout {
                            id: advNoteRow
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 9
                            RIcon {
                                name: "lock"
                                size: 15
                                color: Theme.muted
                                Layout.alignment: Qt.AlignTop
                            }
                            Text {
                                Layout.fillWidth: true
                                text: qsTr("Before any change Runa shows a confirmation dialog: what changes, why and which ports open. Reset removes only Runa's table and restores only the ZeroTier flags Runa changed.")
                                color: Theme.muted
                                font.pixelSize: Theme.fontSm
                                wrapMode: Text.Wrap
                            }
                        }
                    }
                }
            }

            RowLayout {
                width: parent.width
                spacing: 8

                RButton {
                    text: qsTr("Prepare network")
                    icon: "shield"
                    variant: "primary"
                    size: "sm"
                    enabled: root.selectedReady && !root.selectedPublic
                        && (root.api ? !root.api.netBusy : false)
                    onClicked: {
                        advancedDialog.close();
                        prepareConfirmDialog.open();
                    }
                }
                RButton {
                    text: qsTr("Reset Runa settings")
                    icon: "refresh"
                    variant: "danger"
                    size: "sm"
                    enabled: root.api ? !root.api.netBusy : false
                    onClicked: {
                        advancedDialog.close();
                        resetConfirmDialog.open();
                    }
                }
                Item { Layout.fillWidth: true }
            }
        }
    }

    // ------------------------------------------- prepare confirmation
    RDialog {
        id: prepareConfirmDialog
        icon: "shield"
        title: qsTr("Change network and firewall settings?")
        subtitle: qsTr("An administrator password will be requested (pkexec). Runa will change only the selected network and the separate inet runa_net table:")
        confirmText: qsTr("Prepare")
        cancelText: qsTr("Cancel")
        dialogWidth: 570

        Column {
            width: parent.width
            spacing: 12

            Rectangle {
                width: parent.width
                height: prepText.implicitHeight + 24
                radius: Theme.radiusMd
                color: Theme.surface
                border.width: 1
                border.color: Theme.border

                Text {
                    id: prepText
                    anchors.fill: parent
                    anchors.margins: 12
                    text: qsTr("• network: %1\n"
                        + "• disable allowDefault and allowGlobal on the selected network (if enabled)\n"
                        + "• create the inet runa_net table and the input chain\n"
                        + "• allow incoming TCP %2 on interface %3 only\n"
                        + "• allow established/related and ICMP, drop the rest of incoming traffic on zt*\n"
                        + "• other networks and foreign nftables rules are untouched")
                        .arg(root.info.selectedNetwork || "-")
                        .arg(root.effectivePort)
                        .arg(root.selectedNetwork && root.selectedNetwork.interface
                            ? root.selectedNetwork.interface : "zt*")
                    color: Theme.text
                    font.pixelSize: Theme.fontSm
                    lineHeight: 1.4
                    wrapMode: Text.Wrap
                }
            }

            Text {
                width: parent.width
                text: qsTr("Runa's firewall protects only this PC; your friend must apply their own rules. ZeroTier provides network access, but an offline Minecraft nickname can be spoofed.")
                color: Theme.muted
                font.pixelSize: Theme.fontXs
                wrapMode: Text.Wrap
            }
        }

        onAccepted: {
            if (!root.api || root.api.netBusy)
                return;
            var id = root.info.selectedNetwork;
            var port = root.effectivePort;
            prepareConfirmDialog.close();
            root.api.prepareNetwork(id, port);
        }
    }

    // ------------------------------------------- reset confirmation
    RDialog {
        id: resetConfirmDialog
        icon: "trash"
        title: qsTr("Reset Runa network settings?")
        subtitle: qsTr("An administrator password will be requested. Runa will remove only its own nftables table inet runa_net and restore the allowDefault/allowGlobal flags it changed itself. Other networks, foreign rules and the ZeroTier interface are untouched.")
        confirmText: qsTr("Reset")
        cancelText: qsTr("Cancel")
        danger: true
        dialogWidth: 510

        onAccepted: {
            if (!root.api || root.api.netBusy)
                return;
            resetConfirmDialog.close();
            root.api.resetNetwork();
        }
    }

    // ------------------------------------------- grant ZeroTier token access
    RDialog {
        id: grantAccessDialog
        icon: "lock"
        title: qsTr("Grant ZeroTier access?")
        subtitle: qsTr("An administrator password will be requested (pkexec). Runa will grant your user read access to /var/lib/zerotier-one/authtoken.secret with a persistent file ACL (setfacl). Only this file is changed; zerotier-cli will work without root afterwards.")
        confirmText: qsTr("Grant access")
        cancelText: qsTr("Cancel")
        dialogWidth: 520

        onAccepted: {
            if (!root.api || root.api.netBusy)
                return;
            grantAccessDialog.close();
            root.api.grantNetAccess();
        }
    }

    // ------------------------------------ Open to LAN port confirmation
    RDialog {
        id: lanDialog
        property int lanPort: 0
        property int oldPort: 25565
        icon: "wifi"
        title: qsTr("Minecraft opened a LAN game")
        subtitle: qsTr("Open to LAN port detected: ") + lanDialog.lanPort
            + qsTr(". The current Runa rule opens TCP ") + lanDialog.oldPort
            + qsTr(". Update the rule to TCP ") + lanDialog.lanPort
            + qsTr(" on interface ") + (root.info.stateInterface || "zt*") + qsTr("?")
        confirmText: qsTr("Update rule")
        cancelText: qsTr("Not now")
        dialogWidth: 520

        onOpenedChanged: {
            if (!opened && root.pendingLan)
                root.api.dismissLanPort();
        }

        Rectangle {
            visible: root.info.autoPrepare === true
            width: parent.width
            height: lanAutoRow.implicitHeight + 20
            radius: Theme.radiusMd
            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.08)
            border.width: 1
            border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.24)

            RowLayout {
                id: lanAutoRow
                anchors.fill: parent
                anchors.margins: 10
                spacing: 9
                RIcon {
                    name: "info"
                    size: 15
                    color: Theme.accent
                    Layout.alignment: Qt.AlignTop
                }
                Text {
                    Layout.fillWidth: true
                    text: qsTr("Auto-update is enabled: after confirmation Runa will remember permission for this game session.")
                    color: Theme.muted
                    font.pixelSize: Theme.fontSm
                    wrapMode: Text.Wrap
                }
            }
        }

        onAccepted: {
            if (!root.api || root.api.netBusy)
                return;
            root.api.confirmLanPort();
            lanDialog.close();
        }
    }
}
