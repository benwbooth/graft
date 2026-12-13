#include "ben_common.hpp"

El ui_main_window__phone_card(const Phone& ph, int64_t pi, const GraftController& ctl, const GraftTheme& th) {
  BEN_TRACE_FN("ui_main_window__phone_card", "src/ui_main_window.ben", 10);
  BEN_TRACE_LINE(11);
  auto conn_txt = ben::String("Not connected");
  BEN_TRACE_LINE(12);
  if (ph.connected) {
    if ((ph.via == ben::String("wifi"))) {
      conn_txt = ben::String("On Wi-Fi");
    } else {
      conn_txt = ben::String("Plugged in");
    }
  }
  BEN_TRACE_LINE(17);
  auto wsub_txt = (ben::String("Sent: on ") + ben::to_str(ph.name) + ben::String(" open Settings › Profile Downloaded › Install."));
  BEN_TRACE_LINE(18);
  if (ph.webclips_installed) {
    wsub_txt = (ben::String("In the \"") + ben::to_str(ctl.config.webclip_folder) + ben::String("\" folder on ") + ben::to_str(ph.name) + ben::String("'s Home Screen."));
  }
  BEN_TRACE_LINE(21);
  ben::Array<El> wc_switches;
  BEN_TRACE_LINE(22);
  int64_t wi = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(23);
  { auto __ben_iter = ph.webclips;
  for (const auto& wc : __ben_iter) {
    wc_switches.push_back(ui__Switch(wc.label, wc.on, static_cast<int64_t>(0LL), (ben::String("wc:") + ben::to_str(pi) + ben::String(":") + ben::to_str(wi))));
    wi += static_cast<int64_t>(1LL);
  } }
  BEN_TRACE_LINE(27);
  ben::Array<El> card_children;
  BEN_TRACE_LINE(28);
  card_children.push_back(ui__Row(static_cast<int64_t>(10LL), static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Icon(ben::String("phone"), static_cast<int64_t>(18LL), static_cast<int64_t>(24LL), Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(235LL)}, ben::String("")), ui__Label(ph.name, static_cast<int64_t>(16LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), th.fg, ben::String("")), ui__Button(conn_txt, static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), (-static_cast<int64_t>(1LL)), static_cast<int64_t>(4LL), static_cast<int64_t>(12LL), true, false, false, true, ui__rgb(static_cast<int64_t>(64LL), static_cast<int64_t>(64LL), static_cast<int64_t>(68LL)), true, ui__rgb(static_cast<int64_t>(185LL), static_cast<int64_t>(185LL), static_cast<int64_t>(192LL)), ben::String("")))));
  BEN_TRACE_LINE(34);
  if (ph.apps.empty()) {
    card_children.push_back(ui__Label(ben::String("No projects yet: add one in Settings."), static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg_muted, ben::String("")));
  }
  BEN_TRACE_LINE(37);
  int64_t ai = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(38);
  { auto __ben_iter = ph.apps;
  for (const auto& app : __ben_iter) {
    if (app.allowed) {
      auto app_fg = th.fg_secondary;
      if (app.enabled) {
        app_fg = th.green;
      }
      card_children.push_back(ui__Row(static_cast<int64_t>(8LL), static_cast<int64_t>(0LL), static_cast<int64_t>(24LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Label(app.status_line, static_cast<int64_t>(14LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(22LL), static_cast<int64_t>(1LL), static_cast<int64_t>(0LL), app_fg, ben::String("")), ui__Switch(ben::String(""), app.enabled, static_cast<int64_t>(36LL), (ben::String("toggle:") + ben::to_str(pi) + ben::String(":") + ben::to_str(ai))))));
      if ((app.enabled && (app.pct_remaining > static_cast<int64_t>(0LL)))) {
        card_children.push_back(ui__Progress(app.pct_remaining, static_cast<int64_t>(6LL)));
      }
      card_children.push_back(ui__Label(app.sub_line, static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg_muted, ben::String("")));
    }
    ai += static_cast<int64_t>(1LL);
  } }
  BEN_TRACE_LINE(52);
  if ((ctl.config.webclips && (!wc_switches.empty()))) {
    card_children.push_back(ui__Label(ben::String("Web apps"), static_cast<int64_t>(13LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg, ben::String("")));
    card_children.push_back(ui__Label(wsub_txt, static_cast<int64_t>(12LL), false, false, static_cast<int64_t>(0LL), static_cast<int64_t>(18LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg_muted, ben::String("")));
    card_children.push_back(ui__Flow(static_cast<int64_t>(16LL), static_cast<int64_t>(0LL), wc_switches));
  }
  BEN_TRACE_LINE(57);
  return ui__Card(static_cast<int64_t>(16LL), static_cast<int64_t>(10LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(14LL), th.card_bg, th.card_border, ben::String(""), card_children);
}

UiTree ui_main_window__render(const GraftController& ctl, int64_t win_w, int64_t win_h, int64_t scroll_y) {
  BEN_TRACE_FN("ui_main_window__render", "src/ui_main_window.ben", 59);
  BEN_TRACE_LINE(60);
  auto th = ui_theme__for_mode(ctl.dark_theme);
  BEN_TRACE_LINE(61);
  if (ctl.show_help) {
    auto root = ui__Column(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), true, th.window, [&]() { ben::Array<El> __ui_ch; __ui_ch.push_back(ui_help_popup__view(ctl, th)); return __ui_ch; }());
    return ui__build(root, win_w, win_h);
  }
  BEN_TRACE_LINE(66);
  ben::Array<ben::String> active_names;
  BEN_TRACE_LINE(67);
  { auto __ben_iter = ctl.config.projects;
  for (const auto& p : __ben_iter) {
    if (core_lib__config_enabled(ctl.config, p)) {
      active_names.push_back(core_lib__app_name_from_path(p));
    }
  } }
  BEN_TRACE_LINE(70);
  auto app_desc = ben::String("your apps");
  BEN_TRACE_LINE(71);
  if ((!active_names.empty())) {
    app_desc = core_lib__and_list(active_names);
  }
  BEN_TRACE_LINE(74);
  ben::Array<El> scroll_items;
  BEN_TRACE_LINE(75);
  scroll_items.push_back(ui__Row(static_cast<int64_t>(14LL), static_cast<int64_t>(0LL), static_cast<int64_t>(78LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::String(""), ben::make_arr_or_tup(ui__Icon(ben::String("graft_app"), static_cast<int64_t>(54LL), static_cast<int64_t>(54LL), Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(235LL)}, ben::String("")), ui__Column(static_cast<int64_t>(4LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), false, Color{static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)}, ben::make_arr_or_tup(ui__Label(ben::String("graft"), static_cast<int64_t>(22LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(26LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg, ben::String("")), ui__WrapLabel((ben::String("Keeps ") + ben::to_str(app_desc) + ben::String(" on your iPhone. Plug it in (overnight while it charges is ideal) and graft reinstalls each app before the free 7-day signing runs out, and whenever its project changes.")), static_cast<int64_t>(12LL), false, th.fg_secondary))), ui__Icon(ben::String("help"), static_cast<int64_t>(30LL), static_cast<int64_t>(30LL), Color{static_cast<int64_t>(235LL), static_cast<int64_t>(235LL), static_cast<int64_t>(240LL), static_cast<int64_t>(235LL)}, ben::String("action:help")))));
  BEN_TRACE_LINE(84);
  if (ctl.phones.empty()) {
    scroll_items.push_back(ui__Card(static_cast<int64_t>(16LL), static_cast<int64_t>(6LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(14LL), th.card_bg, th.card_border, ben::String(""), ben::make_arr_or_tup(ui__Label(ben::String("No iPhone yet"), static_cast<int64_t>(14LL), true, false, static_cast<int64_t>(0LL), static_cast<int64_t>(20LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), th.fg, ben::String("")), ui__WrapLabel((ben::String("Plug your iPhone into this computer with a USB cable and unlock it (the first time, tap Trust on the phone). graft then installs ") + ben::to_str(app_desc) + ben::String(" by itself.")), static_cast<int64_t>(12LL), false, th.fg_muted))));
  }
  BEN_TRACE_LINE(90);
  int64_t pi = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(91);
  { auto __ben_iter = ctl.phones;
  for (const auto& ph : __ben_iter) {
    scroll_items.push_back(ui_main_window__phone_card(ph, pi, ctl, th));
    pi += static_cast<int64_t>(1LL);
  } }
  BEN_TRACE_LINE(96);
  scroll_items.push_back(ui_settings_group__view(ctl, th));
  BEN_TRACE_LINE(98);
  auto root = ui__Column(static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), static_cast<int64_t>(1LL), true, th.window, [&]() { ben::Array<El> __ui_ch; __ui_ch.push_back(ui__Scroll(scroll_y, static_cast<int64_t>(22LL), static_cast<int64_t>(14LL), static_cast<int64_t>(1LL), scroll_items)); return __ui_ch; }());
  BEN_TRACE_LINE(101);
  return ui__build(root, win_w, win_h);
}

