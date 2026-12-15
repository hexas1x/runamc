import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Runa 1.0

ApplicationWindow {
    id: window

    width: 1080
    height: 760
    minimumWidth: 920
    minimumHeight: 660
    visible: true
    title: "Runa — offline Minecraft launcher"
    color: palette.window

    property string createLoader: "vanilla"
    property int pendingVersion: 0
    property string currentTab: "builds"

    Backend { id: api }
    ListModel { id: buildsModel }
    ListModel { id: versionsModel }
    ListModel { id: modsModel }
    ListModel { id: modResultsModel }
    ListModel { id: pendingModel }

    QtObject {
        id: palette
        readonly property color window: "#0c1015"
        readonly property color panel: "#111821"
        readonly property color surface: "#151d26"
        readonly property color line: "#1b232d"
        readonly property color text: "#dbe4ec"
        readonly property color muted: "#8091a2"
        readonly property color accent: "#6ee7a8"
        readonly property int radius: 12
    }

    Timer {
        interval: 150
        running: true
        repeat: true
        onTriggered: api.poll()
    }

    Connections {
        target: api
        function onInstancesJsonChanged() { window.reloadBuilds(); }
        function onVersionsJsonChanged() { window.reloadVersions(); }
        function onModsJsonChanged() { window.reloadMods(); }
        function onModResultsJsonChanged() { window.reloadModResults(); }
        function onLogTextChanged() {
            logFlick.contentY = Math.max(0, logFlick.contentHeight - logFlick.height);
        }
    }

    function reloadBuilds() {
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
    }

    function reloadVersions() {
        versionsModel.clear();
        try {
            var rows = JSON.parse(api.versionsJson);
            for (var i = 0; i < rows.length; ++i)
                versionsModel.append(rows[i]);
        } catch (error) {
            console.warn("bad versions json", error);
        }
    }

    function reloadMods() {
        modsModel.clear();
        try {
            var rows = JSON.parse(api.modsJson);
            for (var i = 0; i < rows.length; ++i)
                modsModel.append({ fileName: rows[i] });
        } catch (error) {
            console.warn("bad mods json", error);
        }
    }

    function reloadModResults() {
        modResultsModel.clear();
        try {
            var rows = JSON.parse(api.modResultsJson);
            for (var i = 0; i < rows.length; ++i)
                modResultsModel.append(rows[i]);
        } catch (error) {
            console.warn("bad mod results json", error);
        }
    }

    function pendingIndex(slug) {
        for (var i = 0; i < pendingModel.count; ++i) {
            if (pendingModel.get(i).slug === slug)
                return i;
        }
        return -1;
    }

    function pendingContains(slug) {
        return pendingIndex(slug) >= 0;
    }

    function togglePending(slug, title) {
        var index = pendingIndex(slug);
        if (index >= 0)
            pendingModel.remove(index);
        else
            pendingModel.append({ slug: slug, title: title });
        pendingVersion++;
    }

    function clearPending() {
        pendingModel.clear();
        pendingVersion++;
    }

    ColumnLayout {
        anchors.fill: parent
        anchors.margins: 14
        spacing: 10

        RowLayout {
            Layout.fillWidth: true
            spacing: 6
            RButton {
                text: "Сборки"
                compact: true
                tone: window.currentTab === "builds" ? "primary" : "ghost"
                onClicked: window.currentTab = "builds"
            }
            RButton {
                text: "Друзья"
                compact: true
                tone: window.currentTab === "friends" ? "primary" : "ghost"
                onClicked: window.currentTab = "friends"
            }
            Item { Layout.fillWidth: true }
        }

        RowLayout {
            visible: window.currentTab === "builds"
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 14

            // ---- sidebar: builds -------------------------------------------
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 274
            radius: palette.radius
            color: palette.panel
            border.width: 1
            border.color: palette.line

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 14
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        text: "Runa"
                        color: palette.text
                        font.pixelSize: 22
                        font.weight: Font.DemiBold
                    }
                    Item { Layout.fillWidth: true }
                    Text {
                        text: buildsModel.count + " сбор."
                        color: palette.muted
                        font.pixelSize: 11
                    }
                }

                RButton {
                    text: "Новая сборка"
                    tone: "primary"
                    compact: true
                    Layout.fillWidth: true
                    enabled: !api.busy
                    onClicked: {
                        createError.text = "";
                        createDialog.open();
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    spacing: 6
                    RButton {
                        text: "Обновить"
                        compact: true
                        Layout.fillWidth: true
                        enabled: !api.busy
                        onClicked: api.refresh()
                    }
                    RButton {
                        text: api.snapshots ? "Снапшоты: вкл" : "Снапшоты: выкл"
                        tone: api.snapshots ? "secondary" : "ghost"
                        compact: true
                        Layout.fillWidth: true
                        enabled: !api.busy
                        onClicked: api.applySnapshots(!api.snapshots)
                    }
                }

                ListView {
                    id: buildsList
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 4
                    model: buildsModel
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                    delegate: Rectangle {
                        id: buildRow
                        required property string name
                        required property string version
                        required property string loader
                        required property string loaderVersion

                        width: buildsList.width
                        height: 54
                        radius: 8
                        color: api.selectedInstance === name
                            ? "#1b2733"
                            : (rowHover.hovered ? "#141c25" : "transparent")
                        border.width: api.selectedInstance === name ? 1 : 0
                        border.color: "#2b3946"

                        ColumnLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 10
                            anchors.topMargin: 7
                            anchors.bottomMargin: 7
                            spacing: 2

                            Text {
                                Layout.fillWidth: true
                                text: buildRow.name
                                color: api.selectedInstance === buildRow.name
                                    ? palette.accent : palette.text
                                font.pixelSize: 13
                                font.weight: Font.DemiBold
                                elide: Text.ElideRight
                            }
                            Text {
                                text: buildRow.version + " · "
                                    + (buildRow.loader === "vanilla"
                                        ? "vanilla"
                                        : "NeoForge" + (buildRow.loaderVersion ? " " + buildRow.loaderVersion : ""))
                                color: palette.muted
                                font.pixelSize: 10
                                elide: Text.ElideRight
                            }
                        }

                        HoverHandler {
                            id: rowHover
                            cursorShape: Qt.PointingHandCursor
                        }
                        TapHandler {
                            onTapped: api.selectInstance(buildRow.name)
                        }
                    }
                }

                Text {
                    visible: buildsModel.count === 0
                    Layout.fillWidth: true
                    text: "Сборок пока нет. Создайте первую: имя, версия и лоадер."
                    color: palette.muted
                    font.pixelSize: 11
                    wrapMode: Text.Wrap
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 1
                    color: palette.line
                }

                Text {
                    Layout.fillWidth: true
                    text: "Конфиг:\n" + api.configPath
                    color: palette.muted
                    font.pixelSize: 9
                    wrapMode: Text.WrapAnywhere
                }
            }
        }

        // ---- main pane --------------------------------------------------
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 10

            // Selected build header
            Rectangle {
                visible: api.selectedInstance !== ""
                Layout.fillWidth: true
                radius: palette.radius
                color: palette.panel
                border.width: 1
                border.color: palette.line
                implicitHeight: headColumn.implicitHeight + 28

                ColumnLayout {
                    id: headColumn
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 9

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            text: api.selectedInstance
                            color: palette.text
                            font.pixelSize: 20
                            font.weight: Font.DemiBold
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                        Rectangle {
                            radius: 6
                            color: palette.surface
                            border.width: 1
                            border.color: palette.line
                            implicitWidth: verText.implicitWidth + 16
                            implicitHeight: 22
                            Text {
                                id: verText
                                anchors.centerIn: parent
                                text: api.selectedVersion
                                color: palette.muted
                                font.pixelSize: 10
                            }
                        }
                        Rectangle {
                            radius: 6
                            color: palette.surface
                            border.width: 1
                            border.color: palette.line
                            implicitWidth: loaderText.implicitWidth + 16
                            implicitHeight: 22
                            Text {
                                id: loaderText
                                anchors.centerIn: parent
                                text: api.selectedLoader === "vanilla" ? "vanilla" : "NeoForge"
                                color: api.selectedLoader === "vanilla" ? palette.muted : palette.accent
                                font.pixelSize: 10
                            }
                        }
                    }

                    Text {
                        Layout.fillWidth: true
                        text: "Папка сборки: " + api.selectedInstancePath
                        color: palette.muted
                        font.pixelSize: 10
                        elide: Text.ElideMiddle
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        RButton {
                            text: "Установить"
                            enabled: api.selectedInstance !== "" && !api.busy
                            onClicked: api.installSelected()
                        }
                        RButton {
                            text: api.playing ? "Игра запущена" : "Играть"
                            tone: "primary"
                            enabled: api.selectedInstance !== "" && !api.busy
                            onClicked: api.playSelected()
                        }
                        RButton {
                            text: "Моды"
                            compact: true
                            enabled: api.selectedInstance !== "" && !api.busy
                            onClicked: {
                                api.refreshMods();
                                clearPending();
                                modsDialog.open();
                            }
                        }
                        Item { Layout.fillWidth: true }
                        RButton {
                            text: "Удалить"
                            tone: "ghost"
                            compact: true
                            enabled: api.selectedInstance !== "" && !api.busy && !api.playing
                            onClicked: removeDialog.open()
                        }
                    }
                }
            }

            // Placeholder when no build is selected
            Rectangle {
                visible: api.selectedInstance === ""
                Layout.fillWidth: true
                radius: palette.radius
                color: palette.panel
                border.width: 1
                border.color: palette.line
                implicitHeight: emptyColumn.implicitHeight + 32

                ColumnLayout {
                    id: emptyColumn
                    anchors.fill: parent
                    anchors.margins: 16
                    spacing: 8
                    Text {
                        text: "Сборки Runa"
                        color: palette.text
                        font.pixelSize: 19
                        font.weight: Font.DemiBold
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Сборка как в Prism/MultiMC: своё имя, версия Minecraft, лоадер (vanilla или NeoForge) и отдельная папка со всеми мирами, модами, конфигами и шейдерами."
                        color: palette.muted
                        font.pixelSize: 12
                        wrapMode: Text.Wrap
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Нажмите «Новая сборка» слева. У выбранной сборки кнопка «Моды» открывает установку с Modrinth и папку mods/."
                        color: palette.muted
                        font.pixelSize: 11
                        wrapMode: Text.Wrap
                    }
                    Text {
                        Layout.fillWidth: true
                        text: "Данные: " + api.rootPath + "/instances/<имя сборки>"
                        color: palette.muted
                        font.pixelSize: 10
                        elide: Text.ElideMiddle
                    }
                }
            }

            // Launch settings (shared with the CLI)
            Rectangle {
                Layout.fillWidth: true
                radius: palette.radius
                color: palette.panel
                border.width: 1
                border.color: palette.line
                implicitHeight: settingsColumn.implicitHeight + 24

                ColumnLayout {
                    id: settingsColumn
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text {
                            text: "Настройки запуска"
                            color: palette.text
                            font.pixelSize: 12
                            font.weight: Font.DemiBold
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: "общие для CLI и GUI"
                            color: palette.muted
                            font.pixelSize: 10
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text { text: "Игрок"; color: palette.muted; font.pixelSize: 11 }
                        TextField {
                            Layout.preferredWidth: 116
                            text: api.userName
                            color: palette.text
                            font.pixelSize: 12
                            selectByMouse: true
                            onEditingFinished: api.setUser(text)
                            background: Rectangle {
                                radius: 8
                                color: palette.surface
                                border.width: 1
                                border.color: parent.activeFocus ? "#33544a" : palette.line
                            }
                        }
                        Text { text: "Память, МБ"; color: palette.muted; font.pixelSize: 11 }
                        TextField {
                            id: memoryField
                            Layout.preferredWidth: 82
                            text: api.memoryMb
                            color: palette.text
                            font.pixelSize: 12
                            selectByMouse: true
                            validator: IntValidator { bottom: 512; top: 65536 }
                            onEditingFinished: api.applyMemory(parseInt(text))
                            background: Rectangle {
                                radius: 8
                                color: palette.surface
                                border.width: 1
                                border.color: parent.activeFocus ? "#33544a" : palette.line
                            }
                        }
                        Text { text: "Экран"; color: palette.muted; font.pixelSize: 11 }
                        TextField {
                            id: widthField
                            Layout.preferredWidth: 72
                            text: api.resWidth
                            color: palette.text
                            font.pixelSize: 12
                            selectByMouse: true
                            validator: IntValidator { bottom: 320; top: 16384 }
                            onEditingFinished: api.applyResolution(parseInt(text), parseInt(heightField.text))
                            background: Rectangle {
                                radius: 8
                                color: palette.surface
                                border.width: 1
                                border.color: parent.activeFocus ? "#33544a" : palette.line
                            }
                        }
                        Text { text: "×"; color: palette.muted; font.pixelSize: 11 }
                        TextField {
                            id: heightField
                            Layout.preferredWidth: 72
                            text: api.resHeight
                            color: palette.text
                            font.pixelSize: 12
                            selectByMouse: true
                            validator: IntValidator { bottom: 240; top: 16384 }
                            onEditingFinished: api.applyResolution(parseInt(widthField.text), parseInt(text))
                            background: Rectangle {
                                radius: 8
                                color: palette.surface
                                border.width: 1
                                border.color: parent.activeFocus ? "#33544a" : palette.line
                            }
                        }
                        Item { Layout.fillWidth: true }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        Text { text: "Каталог данных"; color: palette.muted; font.pixelSize: 11 }
                        TextField {
                            Layout.fillWidth: true
                            text: api.rootPath
                            color: palette.text
                            font.pixelSize: 11
                            selectByMouse: true
                            onEditingFinished: api.setRoot(text)
                            background: Rectangle {
                                radius: 8
                                color: palette.surface
                                border.width: 1
                                border.color: parent.activeFocus ? "#33544a" : palette.line
                            }
                        }
                        RButton {
                            text: api.withAssets ? "Ассеты: качать" : "Ассеты: пропустить"
                            tone: "ghost"
                            compact: true
                            onClicked: api.applyAssets(!api.withAssets)
                        }
                    }
                }
            }

            // Game log
            Rectangle {
                Layout.fillWidth: true
                Layout.fillHeight: true
                radius: palette.radius
                color: "#0a0e13"
                border.width: 1
                border.color: palette.line

                Flickable {
                    id: logFlick
                    anchors.fill: parent
                    anchors.margins: 12
                    clip: true
                    contentWidth: width
                    contentHeight: logText.implicitHeight
                    boundsBehavior: Flickable.StopAtBounds

                    Text {
                        id: logText
                        width: logFlick.width
                        text: api.logText === "" ? "Лог игры появится здесь после запуска." : api.logText
                        color: api.logText === "" ? palette.muted : "#9fb2c4"
                        font.family: "monospace"
                        font.pixelSize: 11
                        wrapMode: Text.WrapAnywhere
                    }
                }
            }
        }
    }

    FriendsPage {
        visible: window.currentTab === "friends"
        Layout.fillWidth: true
        Layout.fillHeight: true
        api: api
        palette: palette
    }
    }

    // ---- create build dialog -------------------------------------------
    Dialog {
        id: createDialog
        modal: true
        title: "Новая сборка"
        width: 460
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
            id: createColumn
            spacing: 8

            Text {
                text: "Новая сборка"
                color: palette.text
                font.pixelSize: 17
                font.weight: Font.DemiBold
            }

            Text { text: "Имя сборки (это же имя папки)"; color: palette.muted; font.pixelSize: 11 }
            TextField {
                id: createName
                Layout.fillWidth: true
                placeholderText: "Например, Моя сборка"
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

            Text { text: "Версия Minecraft"; color: palette.muted; font.pixelSize: 11 }
            TextField {
                id: createVersion
                Layout.fillWidth: true
                placeholderText: "Например, 1.21.4"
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

            Rectangle {
                visible: versionsModel.count > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 112
                radius: 8
                color: palette.surface
                border.width: 1
                border.color: palette.line

                ListView {
                    id: versionPickList
                    anchors.fill: parent
                    anchors.margins: 4
                    clip: true
                    model: versionsModel
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                    delegate: Rectangle {
                        required property string id
                        required property string kind
                        width: versionPickList.width
                        height: 26
                        radius: 6
                        color: createVersion.text === id ? "#1b2733"
                            : (pickHover.hovered ? "#141c25" : "transparent")
                        Text {
                            anchors.left: parent.left
                            anchors.leftMargin: 8
                            anchors.verticalCenter: parent.verticalCenter
                            text: id + (kind === "release" ? "" : "  (" + kind + ")")
                            color: createVersion.text === id ? palette.accent : palette.text
                            font.pixelSize: 11
                        }
                        HoverHandler { id: pickHover; cursorShape: Qt.PointingHandCursor }
                        TapHandler {
                            onTapped: createVersion.text = id
                        }
                    }
                }
            }

            Text { text: "Загрузчик"; color: palette.muted; font.pixelSize: 11 }
            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                RButton {
                    text: "Без лоадера"
                    compact: true
                    Layout.fillWidth: true
                    tone: window.createLoader === "vanilla" ? "primary" : "secondary"
                    onClicked: window.createLoader = "vanilla"
                }
                RButton {
                    text: "NeoForge"
                    compact: true
                    Layout.fillWidth: true
                    tone: window.createLoader === "neoforge" ? "primary" : "secondary"
                    onClicked: window.createLoader = "neoforge"
                }
            }
            TextField {
                id: createLoaderVersion
                visible: window.createLoader === "neoforge"
                Layout.fillWidth: true
                placeholderText: "Версия NeoForge (пусто = автоматически)"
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

            Text {
                id: createError
                visible: text !== ""
                Layout.fillWidth: true
                color: "#f08a8a"
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 8
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Отмена"
                    compact: true
                    tone: "ghost"
                    onClicked: createDialog.close()
                }
                RButton {
                    text: "Создать"
                    compact: true
                    tone: "primary"
                    onClicked: {
                        var name = createName.text.trim();
                        var version = createVersion.text.trim();
                        if (name === "" || version === "") {
                            createError.text = "Укажите имя сборки и версию Minecraft";
                            return;
                        }
                        createError.text = "";
                        api.createInstance(name, version, window.createLoader, createLoaderVersion.text);
                        if (api.selectedInstance === name) {
                            createDialog.close();
                            createName.text = "";
                            createVersion.text = "";
                            createLoaderVersion.text = "";
                            window.createLoader = "vanilla";
                        } else {
                            createError.text = api.status;
                        }
                    }
                }
            }
        }
    }

    // ---- remove build confirmation -------------------------------------
    Dialog {
        id: removeDialog
        modal: true
        title: "Удалить сборку"
        width: 400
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
            spacing: 10
            Text {
                Layout.fillWidth: true
                text: "Удалить сборку «" + api.selectedInstance + "»?"
                color: palette.text
                font.pixelSize: 15
                font.weight: Font.DemiBold
                wrapMode: Text.Wrap
            }
            Text {
                Layout.fillWidth: true
                text: "Будут удалены все миры, моды, конфиги и шейдеры в папке этой сборки. Действие необратимо."
                color: palette.muted
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }
            RowLayout {
                Layout.fillWidth: true
                Layout.topMargin: 4
                spacing: 8
                Item { Layout.fillWidth: true }
                RButton {
                    text: "Отмена"
                    compact: true
                    tone: "ghost"
                    onClicked: removeDialog.close()
                }
                RButton {
                    text: "Удалить"
                    compact: true
                    onClicked: {
                        var name = api.selectedInstance;
                        removeDialog.close();
                        api.removeInstance(name);
                    }
                }
            }
        }
    }

    // ---- mods settings dialog (Prism-style) ---------------------------
    Dialog {
        id: modsDialog
        modal: true
        title: "Моды сборки"
        width: 820
        height: api.selectedLoader === "vanilla" ? 190 : 610
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        topPadding: 16
        bottomPadding: 16
        leftPadding: 16
        rightPadding: 16
        onOpened: {
            modQuery.text = "";
            api.searchMods("");
        }
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 8
                Text {
                    text: "Моды сборки «" + api.selectedInstance + "»"
                    color: palette.text
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    elide: Text.ElideRight
                    Layout.fillWidth: true
                }
                RButton {
                    text: "Открыть папку модов"
                    compact: true
                    onClicked: api.openModsDir()
                }
                RButton {
                    text: "Закрыть"
                    compact: true
                    tone: "ghost"
                    onClicked: modsDialog.close()
                }
            }

            Text {
                visible: api.selectedLoader === "vanilla"
                Layout.fillWidth: true
                text: "Ванильная сборка не загружает моды. Выберите сборку с NeoForge или создайте новую — там доступны поиск и установка с Modrinth, а также ручная папка mods/."
                color: palette.muted
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }

            RowLayout {
                visible: api.selectedLoader !== "vanilla"
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 10

                ColumnLayout {
                    Layout.preferredWidth: 300
                    Layout.fillHeight: true
                    spacing: 4

                    Text {
                        text: "Установленные (mods/) · " + modsModel.count
                        color: palette.muted
                        font.pixelSize: 10
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 8
                        color: palette.surface
                        border.width: 1
                        border.color: palette.line

                        ListView {
                            id: modsList
                            anchors.fill: parent
                            anchors.margins: 4
                            clip: true
                            spacing: 2
                            model: modsModel
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                            delegate: RowLayout {
                                required property string fileName
                                width: modsList.width
                                height: 28
                                spacing: 4
                                Text {
                                    Layout.fillWidth: true
                                    text: fileName
                                    color: palette.text
                                    font.pixelSize: 11
                                    elide: Text.ElideMiddle
                                }
                                RButton {
                                    text: "✕"
                                    tone: "ghost"
                                    compact: true
                                    implicitWidth: 26
                                    enabled: !api.busy
                                    onClicked: api.removeMod(fileName)
                                }
                            }
                        }

                        Text {
                            visible: modsModel.count === 0
                            anchors.centerIn: parent
                            text: "Пока пусто"
                            color: palette.muted
                            font.pixelSize: 11
                        }
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    spacing: 4

                    Text {
                        text: "Поиск на Modrinth · пусто = популярные"
                        color: palette.muted
                        font.pixelSize: 10
                    }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        TextField {
                            id: modQuery
                            Layout.fillWidth: true
                            placeholderText: "Например, jei или sodium"
                            color: palette.text
                            font.pixelSize: 11
                            selectByMouse: true
                            enabled: !api.busy
                            onAccepted: {
                                if (!api.busy)
                                    api.searchMods(modQuery.text);
                            }
                            background: Rectangle {
                                radius: 8
                                color: palette.surface
                                border.width: 1
                                border.color: parent.activeFocus ? "#33544a" : palette.line
                            }
                        }
                        RButton {
                            text: "Найти"
                            compact: true
                            enabled: !api.busy
                            onClicked: api.searchMods(modQuery.text)
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        radius: 8
                        color: palette.surface
                        border.width: 1
                        border.color: palette.line

                        ListView {
                            id: resultsList
                            anchors.fill: parent
                            anchors.margins: 4
                            clip: true
                            spacing: 4
                            model: modResultsModel
                            boundsBehavior: Flickable.StopAtBounds
                            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                            delegate: RowLayout {
                                required property string slug
                                required property string title
                                required property string description
                                required property real downloads

                                width: resultsList.width
                                height: 46
                                spacing: 8

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 1
                                    Text {
                                        Layout.fillWidth: true
                                        text: title + "  ·  " + slug
                                        color: palette.text
                                        font.pixelSize: 11
                                        font.weight: Font.DemiBold
                                        elide: Text.ElideRight
                                    }
                                    Text {
                                        Layout.fillWidth: true
                                        text: description
                                        color: "#b4c3d2"
                                        font.pixelSize: 10
                                        elide: Text.ElideRight
                                    }
                                }
                                RButton {
                                    text: {
                                        window.pendingVersion;
                                        return window.pendingContains(slug) ? "В списке" : "Выбрать";
                                    }
                                    tone: {
                                        window.pendingVersion;
                                        return window.pendingContains(slug) ? "secondary" : "primary";
                                    }
                                    compact: true
                                    enabled: !api.busy
                                    onClicked: window.togglePending(slug, title)
                                }
                            }
                        }

                        Text {
                            visible: modResultsModel.count === 0
                            anchors.centerIn: parent
                            text: "Введите название или нажмите «Найти» для популярных модов"
                            color: palette.muted
                            font.pixelSize: 11
                        }
                    }
                }
            }

            Rectangle {
                visible: api.selectedLoader !== "vanilla" && pendingModel.count > 0
                Layout.fillWidth: true
                Layout.preferredHeight: 92
                radius: 8
                color: palette.surface
                border.width: 1
                border.color: palette.line

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 6
                    spacing: 2

                    Text {
                        text: "Выбрано для установки: " + pendingModel.count
                        color: palette.muted
                        font.pixelSize: 10
                    }

                    ListView {
                        id: pendingList
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        clip: true
                        spacing: 2
                        model: pendingModel
                        boundsBehavior: Flickable.StopAtBounds
                        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                        delegate: RowLayout {
                            required property string slug
                            required property string title
                            width: pendingList.width
                            height: 24
                            spacing: 6

                            Text {
                                Layout.fillWidth: true
                                text: title + " (" + slug + ")"
                                color: palette.text
                                font.pixelSize: 10
                                elide: Text.ElideRight
                            }
                            RButton {
                                text: "✕"
                                tone: "ghost"
                                compact: true
                                implicitWidth: 24
                                implicitHeight: 22
                                enabled: !api.busy
                                onClicked: window.togglePending(slug, title)
                            }
                        }
                    }
                }
            }

            RowLayout {
                visible: api.selectedLoader !== "vanilla"
                Layout.fillWidth: true
                spacing: 8

                Text {
                    Layout.fillWidth: true
                    text: api.busy
                        ? api.status + (api.progressLabel !== "" ? " · " + api.progressLabel : "")
                        : "К установке: " + pendingModel.count
                    color: api.busy ? palette.accent : palette.muted
                    font.pixelSize: 11
                    elide: Text.ElideRight
                }
                RButton {
                    text: "Очистить"
                    compact: true
                    tone: "ghost"
                    enabled: pendingModel.count > 0 && !api.busy
                    onClicked: window.clearPending()
                }
                RButton {
                    text: "Проверить и установить"
                    compact: true
                    tone: "primary"
                    enabled: pendingModel.count > 0 && !api.busy
                    onClicked: confirmInstallDialog.open()
                }
            }
        }
    }

    // ---- confirmation before downloading selected mods ----------------
    Dialog {
        id: confirmInstallDialog
        modal: true
        title: "Установка модов"
        width: 520
        anchors.centerIn: Overlay.overlay
        closePolicy: Popup.CloseOnEscape
        standardButtons: Dialog.NoButton
        topPadding: 16
        bottomPadding: 16
        leftPadding: 16
        rightPadding: 16
        background: Rectangle {
            color: palette.panel
            radius: palette.radius
            border.width: 1
            border.color: palette.line
        }
        contentItem: ColumnLayout {
            spacing: 10

            Text {
                text: "Установить выбранные моды?"
                color: palette.text
                font.pixelSize: 16
                font.weight: Font.DemiBold
            }
            Text {
                Layout.fillWidth: true
                text: "Будет скачано с Modrinth и установлено в mods/ сборки «"
                    + api.selectedInstance + "»: " + pendingModel.count + " шт."
                color: palette.muted
                font.pixelSize: 11
                wrapMode: Text.Wrap
            }
            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(240, Math.max(48, pendingModel.count * 28 + 12))
                radius: 8
                color: palette.surface
                border.width: 1
                border.color: palette.line

                ListView {
                    id: confirmList
                    anchors.fill: parent
                    anchors.margins: 6
                    clip: true
                    spacing: 2
                    model: pendingModel
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                    delegate: RowLayout {
                        required property string title
                        required property string slug
                        width: confirmList.width
                        height: 24
                        spacing: 6
                        Text {
                            Layout.fillWidth: true
                            text: "• " + title
                            color: palette.text
                            font.pixelSize: 11
                            elide: Text.ElideRight
                        }
                        Text {
                            text: "(" + slug + ")"
                            color: palette.muted
                            font.pixelSize: 10
                        }
                    }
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
                    onClicked: confirmInstallDialog.close()
                }
                RButton {
                    text: "Скачать и установить"
                    compact: true
                    tone: "primary"
                    enabled: pendingModel.count > 0 && !api.busy
                    onClicked: {
                        var slugs = [];
                        for (var i = 0; i < pendingModel.count; ++i)
                            slugs.push(pendingModel.get(i).slug);
                        confirmInstallDialog.close();
                        api.installMods(JSON.stringify(slugs));
                        window.clearPending();
                    }
                }
            }
        }
    }

    Component.onCompleted: {
        reloadBuilds();
        reloadVersions();
        reloadMods();
        reloadModResults();
        api.refresh();
    }
}
