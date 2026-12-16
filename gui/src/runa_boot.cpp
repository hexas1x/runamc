#include "runa_boot.h"

#include <QCoreApplication>
#include <QFont>
#include <QFontDatabase>
#include <QGuiApplication>
#include <QQmlEngine>
#include <QStringList>
#include <QTranslator>
#include <QWindow>
#include <qqml.h>

namespace {
QTranslator *runa_translator = nullptr;
}

void runa_install_font()
{
    const int id = QFontDatabase::addApplicationFont(QStringLiteral(":/fonts/Manrope.ttf"));
    if (id < 0) {
        return;
    }
    const QStringList families = QFontDatabase::applicationFontFamilies(id);
    if (families.isEmpty()) {
        return;
    }
    QFont font(families.constFirst());
    font.setStyleStrategy(QFont::PreferAntialias);
    QGuiApplication::setFont(font);
}

void runa_set_language(const QString &code)
{
    if (runa_translator != nullptr) {
        QCoreApplication::removeTranslator(runa_translator);
        delete runa_translator;
        runa_translator = nullptr;
    }
    if (code == QStringLiteral("ru")) {
        auto *translator = new QTranslator();
        if (translator->load(QStringLiteral(":/i18n/runa_ru.qm"))) {
            QCoreApplication::installTranslator(translator);
            runa_translator = translator;
        } else {
            delete translator;
        }
    }
    // Re-evaluate qsTr() bindings in every live QML engine.
    const auto windows = QGuiApplication::topLevelWindows();
    for (QWindow *window : windows) {
        if (QQmlEngine *engine = qmlEngine(window)) {
            engine->retranslate();
        }
    }
}
