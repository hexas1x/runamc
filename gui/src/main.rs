//! Runa graphical wrapper: a thin QML front-end over `runa-core`.
//!
//! This binary is a separate product from the console launcher (`runa`): it is
//! built from `gui/` and links `runa-core` as a library, never through the CLI.

mod backend;
mod worker;

fn main() {
    let mut args = std::env::args().skip(1);
    while let Some(argument) = args.next() {
        if argument == "--version" || argument == "-V" {
            println!("runa-gui {}", runa_core::VERSION);
            return;
        }
        if argument == "--help" || argument == "-h" {
            println!("Runa GUI — обёртка над runa-core");
            println!("Использование: runa-gui [--version] [--help]");
            println!("Каталог данных задаётся переменной RUNA_ROOT (или RUNA_DATA).");
            println!("Аргументы: [сборка] [--user ИМЯ] [--no-assets]");
            return;
        }
        if argument == "--user" {
            if let Some(name) = args.next() {
                unsafe { std::env::set_var("RUNA_USER", name) };
            }
            continue;
        }
        if argument == "--no-assets" {
            unsafe { std::env::set_var("RUNA_NO_ASSETS", "1") };
            continue;
        }
        if argument.starts_with('-') {
            eprintln!("неизвестный аргумент: {argument}");
            std::process::exit(2);
        }
        // A bare build name starts that build as soon as the list loads.
        unsafe { std::env::set_var("RUNA_AUTOSTART", argument) };
    }

    // The stock Basic style keeps our dark palette instead of repainting it.
    unsafe {
        std::env::set_var("QT_QUICK_CONTROLS_STYLE", "Basic");
    }

    let mut app = cxx_qt_lib::QGuiApplication::new();
    let mut engine = cxx_qt_lib::QQmlApplicationEngine::new();

    if let Some(engine) = engine.as_mut() {
        engine.load(&cxx_qt_lib::QUrl::from("qrc:/qt/qml/Runa/qml/Main.qml"));
    }

    if let Some(app) = app.as_mut() {
        app.exec();
    }
}
