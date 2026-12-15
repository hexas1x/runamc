import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Item {
    id: root

    property var api: null
    property var palette: ({})
    property var info: ({})
    property string copyFeedback: ""

    readonly property var zeroTier: info.zeroTier || ({})
    readonly property var helper: info.helper || ({})
    readonly property var helperResponse: helper.response || ({})
    readonly property var helperState: helperResponse.state || null
    readonly property var nft: helperResponse.nft || null
    readonly property var networks: zeroTier.networks || []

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
            var flags = "allowDefault=" + (net.allowDefault ? "да" : "нет")
                + " · allowGlobal=" + (net.allowGlobal ? "да" : "нет")
                + " · allowManaged=" + (net.allowManaged ? "да" : "нет");
            networksModel.append({
                id: net.id,
                name: net.name || "-",
                status: net.status || "?",
                kind: net.kind || "?",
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
        root.copyFeedback = "Скопировано: " + text;
        copyTimer.restart();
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

    TextEdit {
        id: clipboard
        visible: false
        width: 1
        height: 1
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 8
            Text {
                text: "Друзья"
                color: palette.text
                font.pixelSize: 20
                font.weight: Font.DemiBold
            }
            Text {
                text: "играйте с друзьями через приватную сеть ZeroTier"
                color: palette.muted
                font.pixelSize: 11
            }
            Item { Layout.fillWidth: true }
            Text {
                visible: root.copyFeedback !== ""
                text: root.copyFeedback
                color: palette.accent
                font.pixelSize: 10
                elide: Text.ElideMiddle
                Layout.maximumWidth: 260
            }
            RButton {
                text: "Обновить"
                compact: true
                enabled: !api.netBusy
                onClicked: api.refreshNet()
            }
        }

        // ZeroTier status
        Rectangle {
            Layout.fillWidth: true
            radius: palette.radius
            color: palette.panel
            border.width: 1
            border.color: palette.line
            implicitHeight: ztColumn.implicitHeight + 24

            ColumnLayout {
                id: ztColumn
                anchors.fill: parent
                anchors.margins: 12
                spacing: 7

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Rectangle {
                        width: 9
                        height: 9
                        radius: 5
                        color: !root.zeroTier.available ? "#f08a8a"
                            : (root.zeroTier.node && root.zeroTier.node.online ? palette.accent : "#e8b86d")
                    }
                    Text {
                        text: "ZeroTier"
                        color: palette.text
                        font.pixelSize: 13
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: root.zeroTier.node
                            ? "node " + root.zeroTier.node.nodeId
                                + " · " + (root.zeroTier.node.online ? "ONLINE" : "OFFLINE")
                                + (root.zeroTier.node.version ? " · v" + root.zeroTier.node.version : "")
                            : "недоступен"
                        color: root.zeroTier.available ? palette.muted : "#f08a8a"
                        font.pixelSize: 11
                        elide: Text.ElideMiddle
                    }
                }

                Text {
                    visible: !!root.zeroTier.error
                    Layout.fillWidth: true
                    text: root.zeroTier.error || ""
                    color: root.zeroTier.accessDenied ? "#e8b86d" : "#f08a8a"
                    font.pixelSize: 11
                    wrapMode: Text.Wrap
                }
                Text {
                    visible: !root.zeroTier.available && !root.zeroTier.accessDenied
                        && !root.zeroTier.error
                    Layout.fillWidth: true
                    text: "ZeroTier One не установлен. Runa не бандлит ZeroTier — установите пакет zerotier-one отдельно."
                    color: palette.muted
                    font.pixelSize: 11
                    wrapMode: Text.Wrap
                }
                Text {
                    visible: !!root.zeroTier.warning
                    Layout.fillWidth: true
                    text: root.zeroTier.warning || ""
                    color: "#e8b86d"
                    font.pixelSize: 10
                    wrapMode: Text.Wrap
                }
            }
        }

        // Network list and actions
        Rectangle {
            Layout.fillWidth: true
            radius: palette.radius
            color: palette.panel
            border.width: 1
            border.color: palette.line
            implicitHeight: netColumn.implicitHeight + 24

            ColumnLayout {
                id: netColumn
                anchors.fill: parent
                anchors.margins: 12
                spacing: 8

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    Text {
                        text: "Сети ZeroTier"
                        color: palette.text
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Runa меняет настройки только выбранной сети; остальные не трогает"
                        color: palette.muted
                        font.pixelSize: 10
                        elide: Text.ElideRight
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.min(176, Math.max(48, networksModel.count * 58 + 8))
                    radius: 8
                    color: palette.surface
                    border.width: 1
                    border.color: palette.line

                    ListView {
                        id: networksList
                        anchors.fill: parent
                        anchors.margins: 4
                        clip: true
                        spacing: 3
                        model: networksModel
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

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
                            height: 54
                            radius: 7
                            color: selected ? "#1b2733" : (netHover.hovered ? "#141c25" : "transparent")
                            border.width: selected ? 1 : 0
                            border.color: "#2b3946"

                            ColumnLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 8
                                anchors.rightMargin: 6
                                anchors.topMargin: 4
                                anchors.bottomMargin: 4
                                spacing: 1

                                RowLayout {
                                    Layout.fillWidth: true
                                    spacing: 6
                                    Text {
                                        text: (selected ? "● " : "") + id
                                        color: selected ? palette.accent : palette.text
                                        font.pixelSize: 11
                                        font.weight: Font.DemiBold
                                    }
                                    Text {
                                        text: name
                                        color: palette.muted
                                        font.pixelSize: 10
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }
                                    Text {
                                        text: status + " · " + kind
                                        color: isPublic || isDenied ? "#f08a8a" : palette.muted
                                        font.pixelSize: 10
                                    }
                                }
                                Text {
                                    text: "IP " + address + " · " + iface + " · " + flags
                                    color: palette.muted
                                    font.pixelSize: 9
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    visible: isPublic || isDenied || homeRoutes !== ""
                                    text: isPublic
                                        ? "PUBLIC-сеть: автоматическая настройка запрещена, ссылка на Central в предупреждении."
                                        : (isDenied
                                            ? "ACCESS_DENIED: владелец сети должен авторизовать node ID в Central."
                                            : "Managed routes в LAN: " + homeRoutes)
                                    color: "#e8b86d"
                                    font.pixelSize: 9
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                            }

                            HoverHandler {
                                id: netHover
                                cursorShape: Qt.PointingHandCursor
                            }
                            TapHandler {
                                onTapped: api.selectZerotierNetwork(id)
                            }
                        }
                    }

                    Text {
                        visible: networksModel.count === 0
                        anchors.centerIn: parent
                        text: root.zeroTier.available
                            ? "Сетей нет — вступите в сеть по ID"
                            : "Сначала установите и запустите ZeroTier One"
                        color: palette.muted
                        font.pixelSize: 11
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 8
                    RButton {
                        text: "Присоединиться"
                        compact: true
                        enabled: !api.netBusy
                        onClicked: {
                            joinField.text = info.selectedNetwork || "";
                            joinDialog.open();
                        }
                    }
                    RButton {
                        text: "Пригласить друга"
                        compact: true
                        onClicked: inviteDialog.open()
                    }
                    RButton {
                        text: "Сервера"
                        compact: true
                        onClicked: serversDialog.open()
                    }
                    Item { Layout.fillWidth: true }
                    RButton {
                        text: "Локальная сеть и безопасность"
                        compact: true
                        onClicked: advancedDialog.open()
                    }
                }
            }
        }

        // Main protection / setup card
        Rectangle {
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: palette.radius
            color: palette.panel
            border.width: 1
            border.color: palette.line

            ScrollView {
                anchors.fill: parent
                anchors.margins: 12
                clip: true

                ColumnLayout {
                    width: parent.width
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Rectangle {
                            width: 9
                            height: 9
                            radius: 5
                            color: root.prepared && root.selectedReady && root.portFresh
                                ? palette.accent
                                : (root.prepared ? "#e8b86d" : palette.muted)
                        }
                        Text {
                            text: root.prepared
                                ? (root.selectedReady && root.portFresh
                                    ? "Runa защищает выбранную сеть"
                                    : "Правила Runa применены, но требуют внимания")
                                : "Защита Runa не настроена"
                            color: root.prepared && root.selectedReady && root.portFresh
                                ? palette.accent
                                : palette.text
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            visible: api.netBusy
                            text: "выполняется…"
                            color: palette.accent
                            font.pixelSize: 10
                        }
                    }

                    Text {
                        visible: root.selectedNetwork === null
                        Layout.fillWidth: true
                        text: "Выберите сеть ZeroTier в списке выше или вступите в неё по Network ID. Network ID хранится в общем конфиге Runa."
                        color: palette.muted
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }

                    Text {
                        visible: root.selectedPublic
                        Layout.fillWidth: true
                        text: "Публичная сеть (PUBLIC): Runa запрещает автоматическую настройку. Сделать сеть приватной можно только в ZeroTier Central. Нажмите, чтобы открыть Central."
                        color: "#f08a8a"
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: Qt.openUrlExternally(info.centralUrl || "https://my.zerotier.com/")
                        }
                    }

                    Text {
                        visible: root.selectedDenied
                        Layout.fillWidth: true
                        text: "ACCESS_DENIED: узел " + ((zeroTier.node && zeroTier.node.nodeId) || "?")
                            + " ожидает авторизации. Владелец сети должен разрешить этот node ID в ZeroTier Central."
                        color: "#f08a8a"
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }

                    Rectangle {
                        visible: root.selectedNetwork !== null
                        Layout.fillWidth: true
                        Layout.preferredHeight: netDetail.implicitHeight + 16
                        radius: 8
                        color: palette.surface
                        border.width: 1
                        border.color: palette.line

                        ColumnLayout {
                            id: netDetail
                            anchors.fill: parent
                            anchors.margins: 8
                            spacing: 3
                            Text {
                                text: "Сеть: " + (root.selectedNetwork ? root.selectedNetwork.id : "-")
                                    + " · " + (root.selectedNetwork ? root.selectedNetwork.name : "")
                                    + " · " + (root.selectedNetwork ? root.selectedNetwork.kind : "")
                                    + " · " + (root.selectedNetwork ? root.selectedNetwork.status : "")
                                color: palette.text
                                font.pixelSize: 11
                                font.weight: Font.DemiBold
                            }
                            Text {
                                text: "IP: " + (root.selectedNetwork
                                        ? (root.selectedNetwork.assignedAddresses && root.selectedNetwork.assignedAddresses.length > 0
                                            ? root.selectedNetwork.assignedAddresses.join(", ") : "-")
                                        : "-")
                                    + " · интерфейс: " + (root.selectedNetwork && root.selectedNetwork.interface
                                        ? root.selectedNetwork.interface : "-")
                                color: palette.muted
                                font.pixelSize: 10
                                wrapMode: Text.Wrap
                            }
                            Text {
                                text: "Порт Minecraft: " + root.effectivePort
                                    + (info.lanPort ? " (Open to LAN, сессия)" : " (по умолчанию)")
                                    + " · allowDefault=" + (root.selectedNetwork && root.selectedNetwork.allowDefault ? "да" : "нет")
                                    + " · allowGlobal=" + (root.selectedNetwork && root.selectedNetwork.allowGlobal ? "да" : "нет")
                                    + " · allowManaged=" + (root.selectedNetwork && root.selectedNetwork.allowManaged ? "да" : "нет")
                                color: palette.muted
                                font.pixelSize: 10
                                wrapMode: Text.Wrap
                            }
                            Text {
                                visible: root.selectedNetwork !== null
                                    && root.selectedNetwork.homeLanRoutes
                                    && root.selectedNetwork.homeLanRoutes.length > 0
                                Layout.fillWidth: true
                                text: "Внимание: managed routes ведут в домашнюю LAN: "
                                    + (root.selectedNetwork && root.selectedNetwork.homeLanRoutes
                                        ? root.selectedNetwork.homeLanRoutes.join(", ") : "")
                                    + ". Runa не удаляет их автоматически (нужен Central)."
                                color: "#e8b86d"
                                font.pixelSize: 10
                                wrapMode: Text.Wrap
                            }
                        }
                    }

                    RowLayout {
                        visible: root.connectionAddress !== ""
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            text: "Адрес для друга: " + root.connectionAddress
                            color: root.prepared ? palette.accent : palette.text
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        RButton {
                            text: "Скопировать"
                            compact: true
                            enabled: root.connectionAddress !== ""
                            onClicked: root.copyText(root.connectionAddress)
                        }
                        Item { Layout.fillWidth: true }
                    }

                    Text {
                        visible: root.prepared && !root.portFresh
                        Layout.fillWidth: true
                        text: "Правило Runa открыто на порту " + (info.statePort || "?")
                            + ", а текущий порт Minecraft — " + root.effectivePort
                            + ". Обновите порт или переподготовьте сеть."
                        color: "#e8b86d"
                        font.pixelSize: 10
                        wrapMode: Text.Wrap
                    }
                    Text {
                        visible: root.prepared
                        Layout.fillWidth: true
                        text: "Runa открывает только TCP " + (info.statePort || root.effectivePort)
                            + " на " + (info.stateInterface || "zt*")
                            + ". Друг тоже должен применить правила Runa на своём ПК. Оффлайн-ник не защищён от подделки."
                        color: palette.muted
                        font.pixelSize: 10
                        wrapMode: Text.Wrap
                    }
                    Text {
                        visible: !root.helperInstalled
                        Layout.fillWidth: true
                        text: "Помощник runa-net-helper не установлен. Изменения системы требуют: sudo ./install.sh --system"
                        color: "#e8b86d"
                        font.pixelSize: 10
                        wrapMode: Text.Wrap
                    }
                    Text {
                        visible: api.status !== ""
                        Layout.fillWidth: true
                        text: api.status
                        color: palette.muted
                        font.pixelSize: 10
                        wrapMode: Text.Wrap
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        RButton {
                            text: "Подготовить сеть"
                            tone: "primary"
                            compact: true
                            enabled: root.selectedReady && !root.selectedPublic
                                && !root.selectedDenied && !api.netBusy
                            onClicked: prepareConfirmDialog.open()
                        }
                        RButton {
                            text: "Сбросить настройки Runa"
                            compact: true
                            enabled: !api.netBusy
                            onClicked: resetConfirmDialog.open()
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            visible: root.selectedPublic || root.selectedDenied
                            text: "настройка заблокирована"
                            color: "#f08a8a"
                            font.pixelSize: 10
                        }
                    }
                }
            }
        }
    }

    // ---- join network ---------------------------------------------------
    Dialog {
        id: joinDialog
        modal: true
        title: "Присоединиться к сети"
        width: 440
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 8
            Text {
                text: "Подключение к сети ZeroTier"
                color: palette.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                text: "Runa запросит права через polkit и выполнит zerotier-cli join для выбранного Network ID. Сеть должна быть приватной и уже созданной в ZeroTier Central."
                color: palette.muted
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }
            TextField {
                id: joinField
                Layout.fillWidth: true
                placeholderText: "16 hex-символов, например 8056c2e21c000001"
                color: palette.text
                font.pixelSize: 12
                selectByMouse: true
                background: Rectangle {
                    radius: 8
                    color: palette.surface
                    border.width: 1
                    border.color: parent.activeFocus ? "#33544a" : palette.line
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Отмена"
                    compact: true
                    tone: "ghost"
                    onClicked: joinDialog.close()
                }
                RButton {
                    text: "Подключиться"
                    compact: true
                    tone: "primary"
                    enabled: joinField.text.trim().length === 16 && !api.netBusy
                    onClicked: {
                        var id = joinField.text.trim();
                        joinDialog.close();
                        api.joinNetwork(id);
                    }
                }
            }
        }
    }

    // ---- invite friend --------------------------------------------------
    Dialog {
        id: inviteDialog
        modal: true
        title: "Пригласить друга"
        width: 560
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 8
            Text {
                text: "Пригласить друга в сеть"
                color: palette.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                text: "1. Владелец сети создаёт приватную сеть в ZeroTier Central.\n"
                    + "2. Друг вступает в неё по Network ID (кнопка «Присоединиться» или zerotier-cli join).\n"
                    + "3. Владелец сети авторизует node ID друга в ZeroTier Central.\n"
                    + "4. После статуса OK Runa подготовит защиту на обоих ПК."
                color: palette.muted
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: inviteCol.implicitHeight + 16
                radius: 8
                color: palette.surface
                border.width: 1
                border.color: palette.line
                ColumnLayout {
                    id: inviteCol
                    anchors.fill: parent
                    anchors.margins: 8
                    spacing: 4
                    Text {
                        Layout.fillWidth: true
                        text: "Network ID: " + (info.selectedNetwork || "сеть не выбрана")
                        color: palette.text
                        font.pixelSize: 12
                        font.family: "monospace"
                        selectByMouse: true
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Ваш node ID: " + ((zeroTier.node && zeroTier.node.nodeId) || "-")
                        color: palette.text
                        font.pixelSize: 12
                        font.family: "monospace"
                        selectByMouse: true
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                RButton {
                    text: "Скопировать Network ID"
                    compact: true
                    enabled: !!info.selectedNetwork
                    onClicked: root.copyText(info.selectedNetwork)
                }
                RButton {
                    text: "Скопировать node ID"
                    compact: true
                    enabled: !!(zeroTier.node && zeroTier.node.nodeId)
                    onClicked: root.copyText(zeroTier.node ? zeroTier.node.nodeId : "")
                }
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Открыть Central"
                    compact: true
                    tone: "ghost"
                    onClicked: Qt.openUrlExternally(info.centralUrl || "https://my.zerotier.com/")
                }
                RButton {
                    text: "Закрыть"
                    compact: true
                    tone: "ghost"
                    onClicked: inviteDialog.close()
                }
            }
        }
    }

    // ---- saved servers --------------------------------------------------
    Dialog {
        id: serversDialog
        modal: true
        title: "Сервера"
        width: 620
        height: 500
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 8
            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "Сохранённые сервера"
                    color: palette.text
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                }
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Закрыть"
                    compact: true
                    tone: "ghost"
                    onClicked: serversDialog.close()
                }
            }
            Text {
                Layout.fillWidth: true
                text: "Хранятся в <каталог данных>/servers.json без секретов. Это адреса друзей для копирования в Minecraft."
                color: palette.muted
                font.pixelSize: 10
                wrapMode: Text.Wrap
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: 8
                color: palette.surface
                border.width: 1
                border.color: palette.line
                ListView {
                    id: serversList
                    anchors.fill: parent
                    anchors.margins: 4
                    clip: true
                    spacing: 3
                    model: serversModel
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                    delegate: RowLayout {
                        required property int index
                        required property string name
                        required property string endpoint
                        width: serversList.width
                        height: 30
                        spacing: 6
                        Text {
                            Layout.fillWidth: true
                            text: name + "  ·  " + endpoint
                            color: palette.text
                            font.pixelSize: 11
                            elide: Text.ElideMiddle
                        }
                        RButton {
                            text: "Скопировать"
                            compact: true
                            implicitWidth: 86
                            onClicked: root.copyText(endpoint)
                        }
                        RButton {
                            text: "✕"
                            tone: "ghost"
                            compact: true
                            implicitWidth: 26
                            onClicked: api.removeSavedServer(index)
                        }
                    }
                }
                Text {
                    visible: serversModel.count === 0
                    anchors.centerIn: parent
                    text: "Пока нет сохранённых серверов"
                    color: palette.muted
                    font.pixelSize: 11
                }
            }
            Text {
                visible: !!(info.serversError)
                Layout.fillWidth: true
                text: info.serversError || ""
                color: "#f08a8a"
                font.pixelSize: 10
                wrapMode: Text.Wrap
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                TextField {
                    id: serverName
                    Layout.preferredWidth: 120
                    placeholderText: "Имя"
                    color: palette.text
                    font.pixelSize: 11
                    selectByMouse: true
                    background: Rectangle {
                        radius: 8
                        color: palette.surface
                        border.width: 1
                        border.color: parent.activeFocus ? "#33544a" : palette.line
                    }
                }
                TextField {
                    id: serverAddress
                    Layout.fillWidth: true
                    placeholderText: "IP или адрес (например 10.147.20.9)"
                    color: palette.text
                    font.pixelSize: 11
                    selectByMouse: true
                    background: Rectangle {
                        radius: 8
                        color: palette.surface
                        border.width: 1
                        border.color: parent.activeFocus ? "#33544a" : palette.line
                    }
                }
                TextField {
                    id: serverPort
                    Layout.preferredWidth: 72
                    text: root.effectivePort
                    color: palette.text
                    font.pixelSize: 11
                    selectByMouse: true
                    validator: IntValidator { bottom: 1; top: 65535 }
                    background: Rectangle {
                        radius: 8
                        color: palette.surface
                        border.width: 1
                        border.color: parent.activeFocus ? "#33544a" : palette.line
                    }
                }
                RButton {
                    text: "Добавить"
                    compact: true
                    tone: "primary"
                    onClicked: {
                        var port = parseInt(serverPort.text);
                        if (!port || port < 1 || port > 65535)
                            port = 25565;
                        api.addSavedServer(serverName.text, serverAddress.text, port);
                        if (serverName.text.trim() !== "" && serverAddress.text.trim() !== "") {
                            serverName.text = "";
                            serverAddress.text = "";
                        }
                    }
                }
            }
        }
    }

    // ---- local network & security --------------------------------------
    Dialog {
        id: advancedDialog
        modal: true
        title: "Локальная сеть и безопасность"
        width: 640
        height: 560
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 8
            RowLayout {
                Layout.fillWidth: true
                Text {
                    text: "Локальная сеть и безопасность"
                    color: palette.text
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                }
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Закрыть"
                    compact: true
                    tone: "ghost"
                    onClicked: advancedDialog.close()
                }
            }
            ScrollView {
                Layout.fillWidth: true
                Layout.fillHeight: true
                clip: true
                ColumnLayout {
                    width: parent.width
                    spacing: 7
                    Text {
                        Layout.fillWidth: true
                        text: "Runa не бандлит ZeroTier и не открывает порты в интернет (без UPnP). Правила живут только в отдельной таблице nftables inet runa_net и не меняют глобальную policy."
                        color: palette.muted
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Выбранная сеть: " + (info.selectedNetwork || "-")
                            + "\nТип: " + (root.selectedNetwork ? root.selectedNetwork.kind : "-")
                            + " · статус: " + (root.selectedNetwork ? root.selectedNetwork.status : "-")
                            + "\nallowDefault=" + (root.selectedNetwork && root.selectedNetwork.allowDefault ? "да" : "нет")
                            + " · allowGlobal=" + (root.selectedNetwork && root.selectedNetwork.allowGlobal ? "да" : "нет")
                            + " · allowManaged=" + (root.selectedNetwork && root.selectedNetwork.allowManaged ? "да" : "нет")
                        color: palette.text
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }
                    Text {
                        visible: root.selectedNetwork !== null
                            && root.selectedNetwork.homeLanRoutes
                            && root.selectedNetwork.homeLanRoutes.length > 0
                        Layout.fillWidth: true
                        text: "Managed routes в домашнюю LAN: "
                            + (root.selectedNetwork && root.selectedNetwork.homeLanRoutes
                                ? root.selectedNetwork.homeLanRoutes.join(", ") : "")
                            + ". Runa не удаляет их автоматически."
                        color: "#e8b86d"
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            text: "Порт Minecraft по умолчанию"
                            color: palette.muted
                            font.pixelSize: 11
                        }
                        TextField {
                            id: defaultPortField
                            Layout.preferredWidth: 86
                            text: info.defaultPort || 25565
                            color: palette.text
                            font.pixelSize: 11
                            selectByMouse: true
                            validator: IntValidator { bottom: 1; top: 65535 }
                            background: Rectangle {
                                radius: 8
                                color: palette.surface
                                border.width: 1
                                border.color: parent.activeFocus ? "#33544a" : palette.line
                            }
                        }
                        RButton {
                            text: "Сохранить порт"
                            compact: true
                            onClicked: api.applyZerotierPort(parseInt(defaultPortField.text))
                        }
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        RButton {
                            text: (info.autoPrepare ? "Автообновление порта: вкл" : "Автообновление порта: выкл")
                            tone: info.autoPrepare ? "secondary" : "ghost"
                            compact: true
                            onClicked: api.applyZerotierAutoPrepare(!info.autoPrepare)
                        }
                        Text {
                            Layout.fillWidth: true
                            text: "После подтверждения в текущей игровой сессии Runa сама обновит правило при Open to LAN"
                            color: palette.muted
                            font.pixelSize: 10
                            wrapMode: Text.Wrap
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.preferredHeight: 1
                        color: palette.line
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Помощник: " + (root.helperInstalled
                            ? (helper.path || "установлен")
                            : "не установлен (sudo ./install.sh --system)")
                        color: palette.muted
                        font.pixelSize: 10
                        wrapMode: Text.WrapAnywhere
                    }
                    Text {
                        Layout.fillWidth: true
                        visible: root.nft !== null
                        text: root.nft
                            ? "nftables: " + (root.nft.available ? "nft найден" : "nft не найден")
                                + (root.nft.tablePresent === true
                                    ? ", таблица inet runa_net есть, порт " + (root.nft.port || "?")
                                    : (root.nft.tablePresent === false
                                        ? ", таблицы inet runa_net нет"
                                        : ", состояние таблицы недоступно без root"))
                                + (root.nft.error ? " (" + root.nft.error + ")" : "")
                            : ""
                        color: root.nft && root.nft.tablePresent === true ? palette.accent : palette.muted
                        font.pixelSize: 10
                        wrapMode: Text.Wrap
                    }
                    Text {
                        Layout.fillWidth: true
                        visible: !!(root.helper.error)
                        text: root.helper.error || ""
                        color: "#f08a8a"
                        font.pixelSize: 10
                        wrapMode: Text.Wrap
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Перед любым изменением Runa показывает окно подтверждения: что меняется, зачем и какие порты открываются. Сброс удаляет только таблицу Runa и возвращает только те флаги ZeroTier, которые меняла Runa."
                        color: palette.muted
                        font.pixelSize: 10
                        wrapMode: Text.Wrap
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                RButton {
                    text: "Подготовить сеть"
                    compact: true
                    tone: "primary"
                    enabled: root.selectedReady && !root.selectedPublic && !api.netBusy
                    onClicked: {
                        advancedDialog.close();
                        prepareConfirmDialog.open();
                    }
                }
                RButton {
                    text: "Сбросить настройки Runa"
                    compact: true
                    enabled: !api.netBusy
                    onClicked: {
                        advancedDialog.close();
                        resetConfirmDialog.open();
                    }
                }
            }
        }
    }

    // ---- prepare confirmation ------------------------------------------
    Dialog {
        id: prepareConfirmDialog
        modal: true
        title: "Подготовка сети"
        width: 560
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 9
            Text {
                text: "Изменить настройки сети и фаервола?"
                color: palette.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                text: "Будет запрошен пароль администратора (pkexec). Runa изменит только выбранную сеть и отдельную таблицу inet runa_net:"
                color: palette.muted
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: prepText.implicitHeight + 16
                radius: 8
                color: palette.surface
                border.width: 1
                border.color: palette.line
                Text {
                    id: prepText
                    anchors.fill: parent
                    anchors.margins: 8
                    text: "• сеть: " + (info.selectedNetwork || "-") + "\n"
                        + "• выключить allowDefault и allowGlobal у выбранной сети (если включены)\n"
                        + "• создать таблицу inet runa_net и цепочку input\n"
                        + "• разрешить входящие TCP " + root.effectivePort
                        + " только на интерфейсе " + (root.selectedNetwork && root.selectedNetwork.interface
                            ? root.selectedNetwork.interface : "zt*") + "\n"
                        + "• разрешить established/related и ICMP, остальное входящее на zt* — drop\n"
                        + "• другие сети и чужие правила nftables не меняются"
                    color: palette.text
                    font.pixelSize: 11
                    wrapMode: Text.Wrap
                }
            }
            Text {
                Layout.fillWidth: true
                text: "Фаервол Runa защищает только этот ПК; другу нужно применить свои правила. ZeroTier даёт сетевой доступ, но оффлайн-ник Minecraft можно подделать."
                color: palette.muted
                font.pixelSize: 10
                wrapMode: Text.Wrap
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Отмена"
                    compact: true
                    tone: "ghost"
                    onClicked: prepareConfirmDialog.close()
                }
                RButton {
                    text: "Подготовить"
                    compact: true
                    tone: "primary"
                    enabled: !api.netBusy
                    onClicked: {
                        var id = info.selectedNetwork;
                        var port = root.effectivePort;
                        prepareConfirmDialog.close();
                        api.prepareNetwork(id, port);
                    }
                }
            }
        }
    }

    // ---- reset confirmation --------------------------------------------
    Dialog {
        id: resetConfirmDialog
        modal: true
        title: "Сброс настроек Runa"
        width: 500
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 9
            Text {
                text: "Сбросить настройки сети Runa?"
                color: palette.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                text: "Будет запрошен пароль администратора. Runa удалит только свою таблицу nftables inet runa_net и вернёт флаги allowDefault/allowGlobal, которые меняла сама. Другие сети, чужие правила и интерфейс ZeroTier не затрагиваются."
                color: palette.muted
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Отмена"
                    compact: true
                    tone: "ghost"
                    onClicked: resetConfirmDialog.close()
                }
                RButton {
                    text: "Сбросить"
                    compact: true
                    enabled: !api.netBusy
                    onClicked: {
                        resetConfirmDialog.close();
                        api.resetNetwork();
                    }
                }
            }
        }
    }

    // ---- Open to LAN port confirmation ---------------------------------
    Dialog {
        id: lanDialog
        property int lanPort: 0
        property int oldPort: 25565
        modal: true
        title: "Open to LAN"
        width: 520
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        onClosed: {
            if (root.pendingLan)
                root.api.dismissLanPort();
        }
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 9
            Text {
                text: "Minecraft открыл игру по локальной сети"
                color: palette.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                text: "Обнаружен порт Open to LAN: " + lanDialog.lanPort
                    + ". Текущее правило Runa открывает TCP " + lanDialog.oldPort
                    + ". Обновить правило на TCP " + lanDialog.lanPort
                    + " на интерфейсе " + (info.stateInterface || "zt*") + "?"
                color: palette.muted
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }
            Text {
                visible: !!info.autoPrepare
                Layout.fillWidth: true
                text: "Автообновление включено: после подтверждения Runa запомнит разрешение на эту игровую сессию."
                color: palette.muted
                font.pixelSize: 10
                wrapMode: Text.Wrap
            }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Не сейчас"
                    compact: true
                    tone: "ghost"
                    onClicked: {
                        lanDialog.close();
                    }
                }
                RButton {
                    text: "Обновить правило"
                    compact: true
                    tone: "primary"
                    enabled: !api.netBusy
                    onClicked: {
                        root.api.confirmLanPort();
                        lanDialog.close();
                    }
                }
            }
        }
    }
}
