use cxx_qt_build::{CxxQtBuilder, QmlModule};

fn main() {
    CxxQtBuilder::new_qml_module(
        QmlModule::new("Runa")
            .qml_file("qml/Main.qml")
            .qml_file("qml/RButton.qml")
            .qml_file("qml/RVersionRow.qml")
            .qml_file("qml/FriendsPage.qml"),
    )
    .files(["src/backend.rs"])
    .build();
}
