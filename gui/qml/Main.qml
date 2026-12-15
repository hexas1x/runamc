import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Runa 1.0

ApplicationWindow {
    id: window

    width: 1020
    height: 680
    minimumWidth: 820
    minimumHeight: 560
    visible: true
    title: "Runa — offline Minecraft launcher"
    color: palette.window

    Backend { id: api }
    ListModel { id: versionModel }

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

    function rebuildVersions() {
        versionModel.clear();
        try {
            var rows = JSON.parse(api.versionsJson);
            for (var i = 0; i < rows.length; ++i)
                versionModel.append(rows[i]);
            if (api.selectedId === "" && versionModel.count > 0)
                api.select(versionModel.get(0).id, versionModel.get(0).kind, versionModel.get(0).installed);
        } catch (error) {
            console.warn("bad versions json", error);
        }
    }

    Connections {
        target: api
        function onVersionsJsonChanged() { window.rebuildVersions(); }
        function onSelectedIdChanged() {
            for (var i = 0; i < versionModel.count; ++i) {
                if (versionModel.get(i).id === api.selectedId) {
                    versionList.positionViewAtIndex(i, ListView.Contain);
                    break;
                }
            }
        }
    }

    RowLayout {
        anchors.fill: parent
        anchors.margins: 14
        spacing: 14

        // ---- sidebar ---------------------------------------------------
        Rectangle {
            Layout.fillHeight: true
            Layout.preferredWidth: 268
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
                        text: api.versionCount + " версий"
                        color: palette.muted
                        font.pixelSize: 11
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
                        text: "Снапшоты"
                        tone: api.snapshots ? "secondary" : "ghost"
                        compact: true
                        checkable: false
                        enabled: !api.busy
                        onClicked: api.toggleSnapshots(!api.snapshots)
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    RButton {
                        text: api.withAssets ? "Ассеты: качать" : "Ассеты: пропустить"
                        tone: "ghost"
                        compact: true
                        checkable: false
                        Layout.fillWidth: true
                        onClicked: api.toggleAssets(!api.withAssets)
                    }
                }

                ListView {
                    id: versionList
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 0
                    model: versionModel
                    boundsBehavior: Flickable.StopAtBounds

                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                    delegate: RVersionRow {
                        required property string id
                        required property string kind
                        required property bool installed

                        width: versionList.width
                        versionId: id
                        versionKind: kind
                        isInstalled: installed
                        current: api.selectedId === id
                        onPicked: api.select(id, kind, installed)
                    }
                }
            }
        }

        // ---- main pane -------------------------------------------------
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 12

            Rectangle {
                Layout.fillWidth: true
                radius: palette.radius
                color: palette.panel
                border.width: 1
                border.color: palette.line
                implicitHeight: head.implicitHeight + 28

                ColumnLayout {
                    id: head
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        Text {
                            text: api.selectedId === "" ? "Версия не выбрана" : api.selectedId
                            color: api.selectedId === "" ? palette.muted : palette.text
                            font.pixelSize: 20
                            font.weight: Font.DemiBold
                        }
                        Rectangle {
                            visible: api.selectedKind !== ""
                            radius: 6
                            color: palette.surface
                            border.width: 1
                            border.color: palette.line
                            implicitWidth: kindText.implicitWidth + 16
                            implicitHeight: 22
                            Text {
                                id: kindText
                                anchors.centerIn: parent
                                text: api.selectedKind
                                color: palette.muted
                                font.pixelSize: 10
                            }
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            visible: api.selectedId !== ""
                            text: api.selectedInstalled ? "установлена" : "не установлена"
                            color: api.selectedInstalled ? palette.accent : palette.muted
                            font.pixelSize: 11
                        }
                    }

                    GridLayout {
                        Layout.fillWidth: true
                        columns: 2
                        columnSpacing: 10
                        rowSpacing: 8

                        Text {
                            text: "Имя игрока"
                            color: palette.muted
                            font.pixelSize: 11
                            Layout.preferredWidth: 92
                        }
                        TextField {
                            Layout.fillWidth: true
                            text: api.userName
                            placeholderText: "Steve"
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

                        Text {
                            text: "Каталог"
                            color: palette.muted
                            font.pixelSize: 11
                        }
                        TextField {
                            Layout.fillWidth: true
                            text: api.rootPath
                            color: palette.text
                            font.pixelSize: 12
                            selectByMouse: true
                            onEditingFinished: api.setRoot(text)
                            background: Rectangle {
                                radius: 8
                                color: palette.surface
                                border.width: 1
                                border.color: parent.activeFocus ? "#33544a" : palette.line
                            }
                        }

                        Text {
                            text: "Память, МБ"
                            color: palette.muted
                            font.pixelSize: 11
                            Layout.preferredWidth: 92
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 10
                            TextField {
                                id: memoryField
                                Layout.preferredWidth: 96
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
                            Text {
                                text: "Экран"
                                color: palette.muted
                                font.pixelSize: 11
                            }
                            TextField {
                                id: widthField
                                Layout.preferredWidth: 76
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
                                Layout.preferredWidth: 76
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
                            RButton {
                                text: "NeoForge"
                                compact: true
                                tone: api.loader === "neoforge" ? "primary" : "secondary"
                                onClicked: api.toggleLoader(api.loader !== "neoforge")
                            }
                            Item { Layout.fillWidth: true }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8
                        RButton {
                            text: "Установить"
                            enabled: api.selectedId !== "" && !api.busy
                            onClicked: api.installSelected()
                        }
                        RButton {
                            text: "Играть"
                            tone: "primary"
                            enabled: api.selectedId !== "" && !api.busy
                            onClicked: api.playSelected()
                        }
                        Item { Layout.fillWidth: true }
                        Text {
                            text: api.status
                            color: api.playing ? palette.accent : palette.muted
                            font.pixelSize: 11
                            elide: Text.ElideRight
                            Layout.maximumWidth: 380
                        }
                    }

                    Rectangle {
                        Layout.fillWidth: true
                        height: 6
                        radius: 3
                        color: palette.surface
                        visible: api.busy && !api.playing

                        Rectangle {
                            radius: 3
                            height: parent.height
                            width: parent.width * Math.max(0, Math.min(1, api.progress))
                            color: palette.accent
                            Behavior on width { NumberAnimation { duration: 120 } }
                        }
                    }

                    Text {
                        visible: api.busy && api.progressLabel !== ""
                        text: api.progressLabel
                        color: palette.muted
                        font.pixelSize: 10
                        elide: Text.ElideRight
                        Layout.fillWidth: true
                    }

                    Text {
                        visible: api.instancePath !== ""
                        text: "Инстанс: " + api.instancePath
                        color: palette.muted
                        font.pixelSize: 10
                        elide: Text.ElideMiddle
                        Layout.fillWidth: true
                    }
                }
            }

            // ---- log ---------------------------------------------------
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

    Connections {
        target: api
        function onLogTextChanged() {
            logFlick.contentY = Math.max(0, logFlick.contentHeight - logFlick.height);
        }
    }

    Component.onCompleted: {
        api.refresh();
    }
}
