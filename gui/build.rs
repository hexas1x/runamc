use std::path::PathBuf;
use std::process::Command;

use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("out dir"));
    let ts = manifest_dir.join("i18n/runa_ru.ts");
    let qm = out_dir.join("runa_ru.qm");
    let qrc = out_dir.join("i18n.qrc");

    println!("cargo:rerun-if-changed={}", ts.display());

    let lrelease = ["lrelease6", "lrelease"]
        .into_iter()
        .find(|tool| Command::new(tool).arg("-version").output().is_ok());
    let compiled = lrelease.is_some_and(|tool| {
        Command::new(tool)
            .arg(&ts)
            .arg("-qm")
            .arg(&qm)
            .status()
            .is_ok_and(|status| status.success())
            && qm.is_file()
    });
    if !compiled {
        eprintln!("warning: lrelease not found or failed; Russian GUI translation is skipped");
    }

    let mut qrc_text = String::from("<RCC>\n  <qresource prefix=\"/i18n\">\n");
    if compiled {
        qrc_text.push_str("    <file alias=\"runa_ru.qm\">runa_ru.qm</file>\n");
    }
    qrc_text.push_str("  </qresource>\n</RCC>\n");
    std::fs::write(&qrc, qrc_text).expect("write i18n qrc");

    CxxQtBuilder::new_qml_module(
        QmlModule::new("Runa")
            .qml_file("qml/FriendsPage.qml")
            .qml_file("qml/HomePage.qml")
            .qml_file("qml/LibraryPage.qml")
            .qml_file("qml/Main.qml")
            .qml_file("qml/ModsPage.qml")
            .qml_file("qml/RAmbient.qml")
            .qml_file("qml/RBadge.qml")
            .qml_file("qml/RBuildCard.qml")
            .qml_file("qml/RButton.qml")
            .qml_file("qml/RCard.qml")
            .qml_file("qml/RDialog.qml")
            .qml_file("qml/RIcon.qml")
            .qml_file("qml/RIconButton.qml")
            .qml_file("qml/RNavItem.qml")
            .qml_file("qml/RProgressBar.qml")
            .qml_file("qml/RSegmented.qml")
            .qml_file("qml/RSelect.qml")
            .qml_file("qml/RSlider.qml")
            .qml_file("qml/RSpinner.qml")
            .qml_file("qml/RSplash.qml")
            .qml_file("qml/RSwitch.qml")
            .qml_file("qml/RTextField.qml")
            .qml_file("qml/RToast.qml")
            .qml_file("qml/ServersPage.qml")
            .qml_file("qml/SettingsPage.qml"),
    )
    .files(["src/backend.rs", "src/theme.rs", "src/boot.rs"])
    .cpp_file("src/runa_boot.cpp")
    .include_dir("src")
    .qrc("fonts.qrc")
    .qrc(&qrc)
    .build();
}
