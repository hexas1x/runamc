import QtQuick
import QtQuick.Layouts
import QtQuick.Shapes
import Runa 1.0

// "Ignition" — the start-up sequence. Native Qt Quick only: no video, no
// bitmaps, no shaders. The canvas is transparent on purpose so the lobby's
// ambient background is already behind the art and the hand-off is a
// cross-dissolve instead of a cut.
//
//    0.0 – 0.2 s   dark veil, bloom starts to glow
//    0.1 – 1.3 s   rings open, tile springs in, glint sweeps across the "R"
//    0.7 – 1.5 s   RUNA letters rise one by one, spacing condenses
//    0.9 – 1.4 s   accent rule draws, tagline and scan line fade in
//    1.7 s         tile "heartbeat" (ready pulse)
//    1.95 s        reveal(): shell starts entering underneath
//    1.95 – 2.5 s  splash scales up and dissolves -> done()
//
// Click or any key after 0.42 s fast-forwards the exit.
Item {
    id: root

    /// The shell should start entering; the splash is already fading.
    signal reveal()
    /// The splash is fully transparent and can be destroyed.
    signal done()

    property string version: ""
    property bool exiting: false
    property bool canSkip: false
    property int exitDuration: Theme.durExpressive

    focus: true
    Component.onCompleted: forceActiveFocus()

    function skip() {
        if (root.canSkip)
            root.startExit(220);
    }

    function startExit(duration) {
        if (root.exiting)
            return;
        root.exiting = true;
        root.exitDuration = duration;
        exitSequence.stop();
        root.reveal();
        exitFade.start();
    }

    // ----------------------------------------------------------- skip input
    Keys.onPressed: root.skip()

    Timer {
        interval: 420
        running: true
        onTriggered: root.canSkip = true
    }

    // ------------------------------------------------------------ dark veil
    // The room "lights up": starts almost black over the ambient backdrop.
    Rectangle {
        id: veil
        anchors.fill: parent
        color: "#04050a"
        opacity: 1

        SequentialAnimation {
            running: true
            PauseAnimation { duration: 110 }
            NumberAnimation {
                target: veil
                property: "opacity"
                from: 1
                to: 0
                duration: 1180
                easing.type: Easing.InOutCubic
            }
        }
    }

    // ------------------------------------------------------------------ art
    ColumnLayout {
        id: art
        width: 460
        spacing: 0
        anchors.centerIn: parent
        transform: Translate { id: artShift; y: 0 }

        // ---------------------------------------------------------- emblem
        Item {
            Layout.preferredWidth: 240
            Layout.preferredHeight: 240
            Layout.alignment: Qt.AlignHCenter

            // Accent bloom. Static geometry; only the item transform animates.
            Shape {
                id: bloom
                anchors.centerIn: parent
                width: 520
                height: 520
                opacity: 0
                scale: 0.72
                preferredRendererType: Shape.CurveRenderer

                ShapePath {
                    // A ShapePath strokes its outline by default, which would
                    // frame the glow in a 1 px white square.
                    strokeWidth: 0
                    strokeColor: "transparent"
                    fillGradient: RadialGradient {
                        // focalX/Y are required: without them Qt Shapes puts
                        // the radial centre at the item origin.
                        centerX: bloom.width / 2
                        centerY: bloom.height / 2
                        centerRadius: bloom.width / 2
                        focalX: bloom.width / 2
                        focalY: bloom.height / 2
                        GradientStop {
                            position: 0
                            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.34)
                        }
                        GradientStop {
                            position: 0.42
                            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.10)
                        }
                        GradientStop { position: 1; color: "transparent" }
                    }
                    PathRectangle { width: bloom.width; height: bloom.height }
                }
            }

            // Orbits: two hairlines plus one arc that keeps orbiting on the
            // render thread, so the emblem never looks frozen.
            Item {
                id: rings
                anchors.centerIn: parent
                width: 236
                height: 236
                opacity: 0
                scale: 1.26

                Rectangle {
                    anchors.centerIn: parent
                    width: 300
                    height: 300
                    radius: 150
                    color: "transparent"
                    border.width: 1
                    border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.05)
                    antialiasing: true
                }
                Rectangle {
                    anchors.fill: parent
                    radius: width / 2
                    color: "transparent"
                    border.width: 1
                    border.color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.13)
                    antialiasing: true
                }
                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer

                    ShapePath {
                        fillColor: "transparent"
                        strokeColor: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.85)
                        strokeWidth: 1.8
                        capStyle: ShapePath.RoundCap
                        PathAngleArc {
                            centerX: rings.width / 2
                            centerY: rings.height / 2
                            radiusX: rings.width / 2 - 1
                            radiusY: rings.width / 2 - 1
                            startAngle: 0
                            sweepAngle: 56
                        }
                    }
                    RotationAnimator on rotation {
                        from: 0
                        to: 360
                        duration: 5600
                        loops: Animation.Infinite
                        running: true
                    }
                }
            }

            // Monogram tile.
            Rectangle {
                id: tile
                anchors.centerIn: parent
                width: 92
                height: 92
                radius: 26
                clip: true
                opacity: 0
                scale: 0.62
                border.width: 1
                border.color: Qt.rgba(1, 1, 1, 0.16)
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0; color: Theme.accent }
                    GradientStop {
                        position: 1
                        color: Qt.hsla((Theme.accent.hslHue + 0.1) % 1.0, 0.62, 0.52, 1)
                    }
                }

                // Glass highlight: light falls from the top edge.
                Rectangle {
                    anchors.fill: parent
                    radius: parent.radius
                    gradient: Gradient {
                        orientation: Gradient.Vertical
                        GradientStop { position: 0; color: Qt.rgba(1, 1, 1, 0.22) }
                        GradientStop { position: 0.52; color: Qt.rgba(1, 1, 1, 0.03) }
                        GradientStop { position: 1; color: "transparent" }
                    }
                }

                Text {
                    anchors.centerIn: parent
                    text: "R"
                    color: Theme.accentText
                    font.pixelSize: 46
                    font.weight: Font.ExtraBold
                    font.letterSpacing: -1.5
                }

                // One-pass glint across the tile.
                Rectangle {
                    id: sheen
                    width: 44
                    height: tile.height * 2.4
                    y: -tile.height * 0.7
                    x: -120
                    rotation: -18
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: "transparent" }
                        GradientStop { position: 0.5; color: Qt.rgba(1, 1, 1, 0.32) }
                        GradientStop { position: 1; color: "transparent" }
                    }
                }
            }
        }

        // --------------------------------------------------------- wordmark
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: wordRow.implicitHeight
            Layout.topMargin: 14

            Row {
                id: wordRow
                anchors.centerIn: parent
                spacing: 12

                Repeater {
                    model: ["R", "U", "N", "A"]
                    delegate: Text {
                        id: letter
                        text: modelData
                        color: Theme.text
                        font.pixelSize: 36
                        font.weight: Font.Bold
                        font.letterSpacing: 0.5
                        opacity: 0
                        transform: Translate { id: letterShift; y: 16 }

                        SequentialAnimation {
                            running: true
                            PauseAnimation { duration: 720 + index * 55 }
                            ParallelAnimation {
                                NumberAnimation {
                                    target: letter
                                    property: "opacity"
                                    from: 0
                                    to: 1
                                    duration: 420
                                    easing.type: Easing.OutCubic
                                }
                                NumberAnimation {
                                    target: letterShift
                                    property: "y"
                                    from: 16
                                    to: 0
                                    duration: 620
                                    easing.type: Easing.OutQuint
                                }
                            }
                        }
                    }
                }
            }
        }

        // ------------------------------------------------------ accent rule
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: 2
            Layout.topMargin: 14

            Rectangle {
                id: rule
                anchors.centerIn: parent
                height: 2
                width: 0
                radius: 1
                opacity: 0
                color: Theme.accent
            }
        }

        // ----------------------------------------------------------- tagline
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: tagline.implicitHeight
            Layout.topMargin: 18

            Text {
                id: tagline
                anchors.centerIn: parent
                text: qsTr("OFFLINE MINECRAFT LAUNCHER")
                color: Theme.dim
                font.pixelSize: 10
                font.weight: Font.DemiBold
                font.letterSpacing: 3.2
                opacity: 0
                transform: Translate { id: tagShift; y: 8 }
            }
        }

        // -------------------------------------------------------- scan line
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: 6
            Layout.topMargin: 34

            Item {
                id: track
                anchors.centerIn: parent
                width: 208
                height: 2
                opacity: 0
                transform: Translate { id: trackShift; y: 8 }

                Rectangle {
                    anchors.fill: parent
                    radius: 1
                    color: Qt.rgba(Theme.border.r, Theme.border.g, Theme.border.b, 0.9)
                }
                // Soft halo around the travelling accent segment.
                Rectangle {
                    id: scanGlow
                    width: 104
                    height: track.height
                    y: 0
                    x: scan.x - 23
                    gradient: Gradient {
                        orientation: Gradient.Horizontal
                        GradientStop { position: 0; color: "transparent" }
                        GradientStop {
                            position: 0.5
                            color: Qt.rgba(Theme.accent.r, Theme.accent.g, Theme.accent.b, 0.32)
                        }
                        GradientStop { position: 1; color: "transparent" }
                    }
                }
                Rectangle {
                    id: scan
                    width: 58
                    height: 2
                    radius: 1
                    color: Theme.accent
                    x: 0

                    SequentialAnimation on x {
                        running: true
                        loops: Animation.Infinite
                        NumberAnimation {
                            from: 0
                            to: 150
                            duration: 1150
                            easing.type: Easing.InOutCubic
                        }
                        NumberAnimation {
                            from: 150
                            to: 0
                            duration: 1150
                            easing.type: Easing.InOutCubic
                        }
                    }
                }
            }
        }

        // ------------------------------------------------------------ version
        Item {
            Layout.fillWidth: true
            Layout.preferredHeight: versionLabel.implicitHeight
            Layout.topMargin: 16

            Text {
                id: versionLabel
                anchors.centerIn: parent
                text: "v" + root.version
                color: Theme.dim
                font.pixelSize: 10
                font.letterSpacing: 1.2
                opacity: 0
            }
        }
    }

    // Above the art so any click fast-forwards the exit.
    MouseArea {
        anchors.fill: parent
        z: 50
        onClicked: root.skip()
    }

    // --------------------------------------------------------- choreography
    // Bloom fades up while the rings open.
    SequentialAnimation {
        running: true
        PauseAnimation { duration: 170 }
        ParallelAnimation {
            NumberAnimation {
                target: bloom
                property: "opacity"
                from: 0
                to: 0.9
                duration: 900
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: bloom
                property: "scale"
                from: 0.72
                to: 1
                duration: 1250
                easing.type: Easing.OutQuint
            }
        }
    }

    SequentialAnimation {
        running: true
        PauseAnimation { duration: 110 }
        ParallelAnimation {
            NumberAnimation {
                target: rings
                property: "opacity"
                from: 0
                to: 1
                duration: 720
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: rings
                property: "scale"
                from: 1.26
                to: 1
                duration: 1000
                easing.type: Easing.OutQuint
            }
        }
    }

    // Tile springs in with a soft overshoot.
    SequentialAnimation {
        running: true
        PauseAnimation { duration: 210 }
        ParallelAnimation {
            NumberAnimation {
                target: tile
                property: "opacity"
                from: 0
                to: 1
                duration: 260
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: tile
                property: "scale"
                from: 0.62
                to: 1
                duration: 820
                easing.type: Easing.OutBack
                easing.overshoot: 1.32
            }
        }
    }

    SequentialAnimation {
        running: true
        PauseAnimation { duration: 640 }
        NumberAnimation {
            target: sheen
            property: "x"
            from: -120
            to: tile.width + 90
            duration: 760
            easing.type: Easing.InOutCubic
        }
    }

    // The wordmark condenses while the letters rise.
    SequentialAnimation {
        running: true
        PauseAnimation { duration: 700 }
        NumberAnimation {
            target: wordRow
            property: "spacing"
            from: 12
            to: 3
            duration: 950
            easing.type: Easing.OutQuint
        }
    }

    SequentialAnimation {
        running: true
        PauseAnimation { duration: 900 }
        ParallelAnimation {
            NumberAnimation {
                target: rule
                property: "opacity"
                from: 0
                to: 1
                duration: 240
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: rule
                property: "width"
                from: 0
                to: 64
                duration: 720
                easing.type: Easing.OutBack
                easing.overshoot: 1.7
            }
        }
    }

    SequentialAnimation {
        running: true
        PauseAnimation { duration: 1060 }
        ParallelAnimation {
            NumberAnimation {
                target: tagline
                property: "opacity"
                from: 0
                to: 1
                duration: 520
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: tagShift
                property: "y"
                from: 8
                to: 0
                duration: 640
                easing.type: Easing.OutQuint
            }
        }
    }

    SequentialAnimation {
        running: true
        PauseAnimation { duration: 1160 }
        ParallelAnimation {
            NumberAnimation {
                target: track
                property: "opacity"
                from: 0
                to: 1
                duration: 460
                easing.type: Easing.OutCubic
            }
            NumberAnimation {
                target: trackShift
                property: "y"
                from: 8
                to: 0
                duration: 620
                easing.type: Easing.OutQuint
            }
        }
    }

    SequentialAnimation {
        running: true
        PauseAnimation { duration: 1460 }
        NumberAnimation {
            target: versionLabel
            property: "opacity"
            from: 0
            to: 1
            duration: 420
            easing.type: Easing.OutCubic
        }
    }

    // "Ready" heartbeat right before the hand-off.
    SequentialAnimation {
        running: true
        PauseAnimation { duration: 1680 }
        NumberAnimation {
            target: tile
            property: "scale"
            from: 1
            to: 1.045
            duration: 150
            easing.type: Easing.OutCubic
        }
        NumberAnimation {
            target: tile
            property: "scale"
            from: 1.045
            to: 1
            duration: 240
            easing.type: Easing.OutCubic
        }
    }

    // ---------------------------------------------------------------- exit
    SequentialAnimation {
        id: exitSequence
        running: true
        PauseAnimation { duration: 1960 }
        ScriptAction { script: root.startExit(Theme.durExpressive) }
    }

    ParallelAnimation {
        id: exitFade
        onFinished: root.done()

        NumberAnimation {
            target: art
            property: "opacity"
            from: 1
            to: 0
            duration: root.exitDuration
            easing.type: Easing.OutCubic
        }
        NumberAnimation {
            target: art
            property: "scale"
            from: 1
            to: 1.06
            duration: root.exitDuration
            easing.type: Easing.InOutCubic
        }
        NumberAnimation {
            target: artShift
            property: "y"
            from: 0
            to: -16
            duration: root.exitDuration
            easing.type: Easing.OutCubic
        }
    }
}
