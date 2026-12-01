#include "native_helpers.h"

#include <QtCore/QDir>
#include <QtCore/QFile>
#include <QtCore/QProcessEnvironment>
#include <QtCore/QUrl>
#include <QtGui/QGuiApplication>
#include <QtGui/QIcon>
#include <QtGui/QPainter>
#include <QtCore/QUrlQuery>
#include <QtQuick/QQuickImageProvider>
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

namespace {

// image://icon/<name>[|fallback...]?tint=rrggbb : a freedesktop theme icon,
// drawn at exactly the size asked (line-art glyphs lose strokes when
// shrunk), optionally recoloured (one-colour toolbar glyphs).
class IconProvider : public QQuickImageProvider {
public:
    // QImage, not QPixmap: this runs on a loader thread.
    IconProvider() : QQuickImageProvider(QQuickImageProvider::Image, QQuickImageProvider::ForceAsynchronousImageLoading) {}
    QImage requestImage(const QString& id, QSize* size, const QSize& req) override
    {
        const int s = qMax(16, qMax(req.width(), req.height()));
        QString key = id;
        QColor tint;
        const int q = key.lastIndexOf(QLatin1Char('?'));
        if (q >= 0) {
            const QUrlQuery query(key.mid(q + 1));
            if (query.hasQueryItem(QStringLiteral("tint")))
                tint = QColor(QLatin1Char('#') + query.queryItemValue(QStringLiteral("tint")));
            key.truncate(q);
        }
        QIcon icon;
        for (const QString& n : QUrl::fromPercentEncoding(key.toUtf8()).split(QLatin1Char('|'), Qt::SkipEmptyParts)) {
            if (QIcon::hasThemeIcon(n)) { icon = QIcon::fromTheme(n); break; }
        }
        // No such icon: a null image, so the Image fails and the caller can
        // draw its own stand-in (AppIcon's initial tile).
        if (icon.isNull()) {
            if (size) *size = QSize();
            return QImage();
        }
        QImage img(s, s, QImage::Format_ARGB32_Premultiplied);
        img.fill(Qt::transparent);
        {
            QPainter p(&img);
            icon.paint(&p, QRect(0, 0, s, s));
            if (tint.isValid() && tint.alpha() > 0) {
                p.setCompositionMode(QPainter::CompositionMode_SourceIn);
                p.fillRect(img.rect(), tint);
            }
        }
        if (size) *size = img.size();
        return img;
    }
};

bool themeExists(const QString& name)
{
    for (const QString& d : QIcon::themeSearchPaths())
        if (QFile::exists(d + QLatin1Char('/') + name + QStringLiteral("/index.theme"))) return true;
    return false;
}

}  // namespace

void graft_set_icon_theme(bool dark)
{
    // The desktop's own theme when it set one; else WhiteSur (as grove),
    // then Breeze's or Adwaita's icon data.
    static const QString desktop = QIcon::themeName();
    if (!desktop.isEmpty() && desktop != QLatin1String("hicolor")) return;
    const QStringList tries = dark ? QStringList { QStringLiteral("WhiteSur-dark"), QStringLiteral("breeze-dark"), QStringLiteral("Adwaita") }
                                   : QStringList { QStringLiteral("WhiteSur"), QStringLiteral("breeze"), QStringLiteral("Adwaita") };
    for (const QString& t : tries) {
        if (themeExists(t)) { QIcon::setThemeName(t); break; }
    }
    QIcon::setFallbackThemeName(QStringLiteral("hicolor"));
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
    // Theme icons (image://icon/<name>) from the desktop's icon folders.
    QStringList paths = QIcon::themeSearchPaths();
    const QString home = QString::fromLocal8Bit(qgetenv("HOME"));
    QString dataHome = QString::fromLocal8Bit(qgetenv("XDG_DATA_HOME"));
    if (dataHome.isEmpty()) dataHome = home + QStringLiteral("/.local/share");
    QStringList want { dataHome + QStringLiteral("/icons"), home + QStringLiteral("/.icons") };
    QString dirs = QString::fromLocal8Bit(qgetenv("XDG_DATA_DIRS"));
    if (dirs.isEmpty()) dirs = QStringLiteral("/usr/local/share:/usr/share");
    for (const QString& d : dirs.split(QLatin1Char(':'), Qt::SkipEmptyParts)) want << d + QStringLiteral("/icons");
    want << QStringLiteral("/run/current-system/sw/share/icons") << home + QStringLiteral("/.nix-profile/share/icons");
    for (const QString& w : want)
        if (!paths.contains(w) && QFile::exists(w)) paths << w;
    QIcon::setThemeSearchPaths(paths);
    graft_set_icon_theme(true);
    QGuiApplication::setWindowIcon(QIcon::fromTheme(QStringLiteral("graft"), fallback));
}

int graft_run(const QString& url, const QString& importPath)
{
    auto* engine = new QQmlApplicationEngine;
    engine->addImageProvider(QStringLiteral("icon"), new IconProvider);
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
