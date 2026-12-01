#include "native_helpers.h"

#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtCore/QProcessEnvironment>
#include <QtCore/QUrl>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QWindow>
#include <QtQml/QQmlApplicationEngine>
#include <QtQuick/QQuickWindow>
#include <QtWidgets/QApplication>
#include <algorithm>

// Puts back what start-up changed in the environment for Qt (noted as
// __APP_ORIG_<name>: empty = unset, else "=value") once the main QML has
// loaded, so programs graft starts (xtool, the terminal) get the desktop's own.
static void restoreLaunchEnv()
{
    const QStringList keys = QProcessEnvironment::systemEnvironment().keys();
    for (const QString& k : keys) {
        if (!k.startsWith(QLatin1String("__APP_ORIG_")))
            continue;
        const QByteArray key = k.toLocal8Bit();
        const QByteArray name = k.mid(11).toLocal8Bit();
        const QByteArray v = qgetenv(key.constData());
        if (v.startsWith('='))
            qputenv(name.constData(), v.mid(1));
        else
            qunsetenv(name.constData());
        qunsetenv(key.constData());
    }
}

void graft_create_app()
{
    // Native text (Ben's rule for every Qt Quick app).
    QQuickWindow::setTextRenderType(QQuickWindow::NativeTextRendering);
    static int argc = 1;
    static char name[] = "graft";
    static char* argv[] = { name, nullptr };
    // QApplication, not QGuiApplication: the tray icon's menu needs widgets.
    new QApplication(argc, argv);
    QGuiApplication::setApplicationName(QStringLiteral("graft"));
    QGuiApplication::setApplicationDisplayName(QStringLiteral("graft"));
    QGuiApplication::setApplicationVersion(QStringLiteral(GRAFT_VERSION));
    QGuiApplication::setOrganizationName(QStringLiteral("graft"));
    QGuiApplication::setDesktopFileName(QStringLiteral("graft"));
    QGuiApplication::setQuitOnLastWindowClosed(false);
    const QString icons = QString::fromLocal8Bit(qgetenv("GRAFT_ICONS"));
    QIcon fallback = icons.isEmpty() ? QIcon() : QIcon(icons + QStringLiteral("/graft.svg"));
    QGuiApplication::setWindowIcon(QIcon::fromTheme(QStringLiteral("graft"), fallback));
}

int graft_run(const QString& url, const QString& importPath)
{
    auto* engine = new QQmlApplicationEngine;
    if (!importPath.isEmpty()) engine->addImportPath(importPath);
    engine->load(QUrl(url));
    if (engine->rootObjects().isEmpty()) return 1;
    restoreLaunchEnv();
    return QGuiApplication::exec();
}

void graft_grab_windows(const QString& path)
{
    int n = 0;
    QList<QQuickWindow*> wins;
    for (QWindow* w : QGuiApplication::topLevelWindows())
        if (auto* q = qobject_cast<QQuickWindow*>(w); q && q->isVisible()) wins << q;
    std::stable_sort(wins.begin(), wins.end(), [](QQuickWindow* a, QQuickWindow* b) { return a->width() * a->height() > b->width() * b->height(); });
    for (QQuickWindow* q : wins) {
        QString out = path;
        if (n > 0) out.replace(QStringLiteral(".png"), QStringLiteral("-%1.png").arg(n));
        q->grabWindow().save(out);
        n++;
    }
}
