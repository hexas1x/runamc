//! Minimal C++ bootstrap that the Rust side cannot express with the bindings
//! exposed by cxx-qt-lib: registering a bundled font and making it the default
//! for the whole application.

#pragma once

#include <QString>

/// Register `:/fonts/Manrope.ttf` and use it as the application default font.
/// Safe to call after `QGuiApplication` exists; a missing resource is ignored.
void runa_install_font();

/// Install the bundled Qt translation for `code` (`en` / `ru`), replacing any
/// previously installed one. English removes the translator (source language).
void runa_set_language(const QString &code);
