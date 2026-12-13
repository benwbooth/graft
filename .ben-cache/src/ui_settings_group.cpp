#include "ben_common.hpp"

El ui_settings_group__stepper(int64_t val, const ben::String& unit, const ben::String& minus, const ben::String& plus, const GraftTheme& th) {
  BEN_TRACE_FN("ui_settings_group__stepper", "src/ui_settings_group.ben", 8);
  BEN_TRACE_LINE(9);
  return ui__Row(static_cast<int64_t>(4LL), static_cast<int64_t>(4LL), static_cast<int64_t>(30LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(15LL), true, ui__rgb(static_cast<int64_t>(50LL), static_cast<int64_t>(52LL), static_cast<int64_t>(57LL)), ben::String(""), [&]() { ben::Array<El> __ui_ch; __ui_ch.push_back(ui__Button(ben::String("−"), static_cast<int64_t>(24LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, true, ui__rgb(static_cast<int64_t>(66LL), static_cast<int64_t>(68LL), static_cast<int64_t>(74LL)), false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, minus)); __ui_ch.push_back(ui__Label((ben::to_str(val) + ben::String(" ") + ben::to_str(unit)), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(68LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), th.fg, ben::String(""))); __ui_ch.push_back(ui__Button(ben::String("+"), static_cast<int64_t>(24LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, true, ui__rgb(static_cast<int64_t>(66LL), static_cast<int64_t>(68LL), static_cast<int64_t>(74LL)), false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, plus)); return __ui_ch; }());
}

El ui_settings_group__setting_row(const ben::String& title, const ben::String& detail, const GraftTheme& th, const ben::Array<El>& children) {
  BEN_TRACE_FN("ui_settings_group__setting_row", "src/ui_settings_group.ben", 14);
  BEN_TRACE_LINE(15);
  auto text_col = ui__Column(static_cast<int64_t>(3LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, [&]() { ben::Array<El> __ui_ch; __ui_ch.push_back(ui__Label(title, static_cast<int64_t>(13LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(19LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg, ben::String(""))); __ui_ch.push_back(ui__Label(detail, static_cast<int64_t>(11LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(17LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg_muted, ben::String(""))); return __ui_ch; }());
  BEN_TRACE_LINE(18);
  ben::Array<El> kids = [&]() { auto _v0 = ben::move(text_col); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
  BEN_TRACE_LINE(19);
  { auto __ben_iter = children;
  for (const auto& c : __ben_iter) {
    kids.push_back(c);
  } }
  BEN_TRACE_LINE(21);
  return ui__Row(static_cast<int64_t>(14LL), static_cast<int64_t>(2LL), static_cast<int64_t>(50LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), kids);
}

El ui_settings_group__view(const GraftController& ctl, const GraftTheme& th) {
  BEN_TRACE_FN("ui_settings_group__view", "src/ui_settings_group.ben", 23);
  BEN_TRACE_LINE(24);
  auto has_conn = (ctl.attached_count > static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(25);
  int64_t active_apps = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(26);
  { auto __ben_iter = ctl.config.projects;
  for (const auto& p : __ben_iter) {
    if (core_lib__config_enabled(ctl.config, p)) {
      active_apps += static_cast<int64_t>(1LL);
    }
  } }
  BEN_TRACE_LINE(29);
  auto install_label = ben::String("Install Now");
  BEN_TRACE_LINE(30);
  if (ctl.running) {
    if (ctl.removing) {
      install_label = ben::String("Removing…");
    } else {
      install_label = ben::String("Installing…");
    }
  } else {
    if ((active_apps > static_cast<int64_t>(1LL))) {
      install_label = ben::String("Install All Now");
    }
  }
  BEN_TRACE_LINE(38);
  auto wifi_detail = ben::String("When the phone is on the same network (plug in once first).");
  BEN_TRACE_LINE(39);
  if ((!ctl.config.wifi)) {
    wifi_detail = ben::String("Off: only install over the USB cable.");
  }
  BEN_TRACE_LINE(42);
  auto add_title = ben::String("Project");
  BEN_TRACE_LINE(43);
  if ((__ben_field_or_len(ctl.config.projects) > static_cast<int64_t>(0LL))) {
    add_title = ben::String("Add another app");
  }
  BEN_TRACE_LINE(46);
  ben::Array<El> group_rows;
  BEN_TRACE_LINE(47);
  int64_t idx = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(48);
  { auto __ben_iter = ctl.config.projects;
  for (const auto& proj : __ben_iter) {
    auto aname = core_lib__app_name_from_path(proj);
    auto en = core_lib__config_enabled(ctl.config, proj);
    auto pdetail = core_lib__short_path(proj);
    if ((!en)) {
      pdetail = (ben::to_str(pdetail) + ben::String(" · switched off"));
    }
    group_rows.push_back(ui_settings_group__setting_row(aname, pdetail, th, ben::make_arr_or_tup(ui__Switch(ben::String(""), en, static_cast<int64_t>(36LL), (ben::String("proj_toggle:") + ben::to_str(idx))), ui__Button(ben::String("Remove"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, (ben::String("proj_remove:") + ben::to_str(idx))))));
    idx += static_cast<int64_t>(1LL);
  } }
  BEN_TRACE_LINE(60);
  group_rows.push_back(ui_settings_group__setting_row(add_title, ben::String("An xtool project folder (it has an xtool.yml)."), th, [&]() { auto _v0 = ui__Button(ben::String("Add…"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("action:add_project")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(63);
  group_rows.push_back(ui_settings_group__setting_row(ben::String("Install when plugged in"), ben::String("And again whenever the project changes while plugged in."), th, [&]() { auto _v0 = ui__Switch(ben::String(""), ctl.config.automatic, static_cast<int64_t>(36LL), ben::String("cfg:auto")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(66);
  group_rows.push_back(ui_settings_group__setting_row(ben::String("Install over Wi-Fi"), wifi_detail, th, [&]() { auto _v0 = ui__Switch(ben::String(""), ctl.config.wifi, static_cast<int64_t>(36LL), ben::String("cfg:wifi")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(69);
  group_rows.push_back(ui_settings_group__setting_row(ben::String("Home Screen web apps"), ben::String("Icons for each app's web version in one Home Screen folder."), th, [&]() { auto _v0 = ui__Switch(ben::String(""), ctl.config.webclips, static_cast<int64_t>(36LL), ben::String("cfg:webclips")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(72);
  if (ctl.config.webclips) {
    group_rows.push_back(ui_settings_group__setting_row(ben::String("Web apps folder"), ben::String("The Home Screen folder's name (click and type)."), th, [&]() { auto _v0 = ui__TextField(ctl.config.webclip_folder, ben::String("Web Apps"), ctl.focus_folder, static_cast<int64_t>(180LL), ben::String("focus:folder"), ben::String(""), static_cast<int64_t>(0LL)); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  }
  BEN_TRACE_LINE(76);
  group_rows.push_back(ui_settings_group__setting_row(ben::String("Reinstall after"), ben::String("Signing lasts 7 days; reinstalling daily keeps a full week ahead."), th, [&]() { auto _v0 = ui_settings_group__stepper(ctl.config.refresh_after_hours, ben::String("hours"), ben::String("cfg:refresh_minus"), ben::String("cfg:refresh_plus"), th); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(79);
  group_rows.push_back(ui_settings_group__setting_row(ben::String("Remind me"), ben::String("When the app is this close to expiring."), th, [&]() { auto _v0 = ui_settings_group__stepper(ctl.config.remind_hours, ben::String("hours"), ben::String("cfg:remind_minus"), ben::String("cfg:remind_plus"), th); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(82);
  group_rows.push_back(ui_settings_group__setting_row(ben::String("Build"), ben::String("Release runs faster on the phone; debug builds faster here."), th, [&]() { auto _v0 = ui__Button(ctl.build_config, static_cast<int64_t>(0LL), static_cast<int64_t>(30LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("cfg:build_mode")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  BEN_TRACE_LINE(86);
  return ui__Column(static_cast<int64_t>(12LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, [&]() { ben::Array<El> __ui_ch; __ui_ch.push_back(ui__Row(static_cast<int64_t>(10LL), static_cast<int64_t>(0LL), static_cast<int64_t>(34LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), [&]() { ben::Array<El> __ui_ch; __ui_ch.push_back(ui__Button(install_label, static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, true, has_conn, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("action:install_all"))); __ui_ch.push_back(ui__Button(ben::String("Sign In to Apple…"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("action:sign_in"))); __ui_ch.push_back(ui__Spacer(static_cast<int64_t>(1LL))); __ui_ch.push_back(ui__Button(ben::String("Logs"), static_cast<int64_t>(0LL), static_cast<int64_t>(28LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), true, false, true, false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, false, Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(255LL)}, ben::String("action:logs"))); return __ui_ch; }())); __ui_ch.push_back(ui__Label(ben::String("Settings"), static_cast<int64_t>(15LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg, ben::String(""))); __ui_ch.push_back(ui__Group(static_cast<int64_t>(16LL), static_cast<int64_t>(10LL), static_cast<int64_t>(14LL), th.card_bg, th.card_border, group_rows)); __ui_ch.push_back(ui__Label(ben::String("Activity"), static_cast<int64_t>(15LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg, ben::String(""))); __ui_ch.push_back(ui__Group(static_cast<int64_t>(14LL), static_cast<int64_t>(6LL), static_cast<int64_t>(12LL), ui__rgb(static_cast<int64_t>(32LL), static_cast<int64_t>(32LL), static_cast<int64_t>(35LL)), ui__rgb(static_cast<int64_t>(52LL), static_cast<int64_t>(52LL), static_cast<int64_t>(56LL)), [&]() { ben::Array<El> __ui_ch; __ui_ch.push_back(ui__Label(ctl.log_text, static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg_muted, ben::String(""))); return __ui_ch; }())); return __ui_ch; }());
}

