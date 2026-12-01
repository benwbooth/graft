// Qt-side helpers graft's Rust code calls: the application (native text)
// and the QML engine, plus the screenshot hook for tests.
#pragma once

#include <QtCore/QString>
#include "rust/cxx.h"

// The application object: native text rendering, names, icons.
void graft_create_app();
// The icon theme to match light or dark.
void graft_set_icon_theme(bool dark);
// Create the QML engine, load `url`, run the event loop.
int graft_run(const QString& url, const QString& importPath);
// Test hook: save every visible window (the first to `path`, others to
// path-1.png, path-2.png...).
void graft_grab_windows(const QString& path);
