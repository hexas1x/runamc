//! Thin bridge to the C++ bootstrap helpers (font registration, translations).

#[cxx::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("runa_boot.h");
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        fn runa_install_font();
        fn runa_set_language(code: &QString);
    }
}

/// Register the bundled UI font and set it as the application default.
pub fn install_font() {
    ffi::runa_install_font();
}

/// Install (or remove) the bundled Qt translation for `code` (`en` / `ru`).
pub fn set_language(code: &str) {
    let value = cxx_qt_lib::QString::from(code);
    ffi::runa_set_language(&value);
}
