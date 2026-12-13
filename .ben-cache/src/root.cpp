#include "ben_common.hpp"

void _sleep_ms(int64_t ms) {
  BEN_TRACE_FN("_sleep_ms", "src/main.ben", 19);
  BEN_TRACE_LINE(20);
  if ((ms <= static_cast<int64_t>(0LL))) {
    return;
  }
  BEN_TRACE_LINE(22);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_usleep = ben::ffi_dlsym(h, ben::String("usleep"));
    if ((fn_usleep != static_cast<int64_t>(0LL))) {
      (void)(ben::ffi_call1(fn_usleep, (ms * static_cast<int64_t>(1000LL))));
    }
  }
}

bool _load_hearth_dark() {
  BEN_TRACE_FN("_load_hearth_dark", "src/main.ben", 28);
  BEN_TRACE_LINE(30);
  auto forced = ben::or_else(ben::env_get(ben::String("GRAFT_THEME")), ben::String(""));
  BEN_TRACE_LINE(31);
  if ((forced == ben::String("light"))) {
    return false;
  }
  BEN_TRACE_LINE(33);
  if ((forced == ben::String("dark"))) {
    return true;
  }
  BEN_TRACE_LINE(35);
  auto hearth_env = ben::or_else(ben::env_get(ben::String("GRAFT_HEARTH")), ben::String(""));
  BEN_TRACE_LINE(36);
  if (ben::contains_any(hearth_env, ben::String("light"))) {
    return false;
  }
  BEN_TRACE_LINE(38);
  if (ben::contains_any(hearth_env, ben::String("dark"))) {
    return true;
  }
  BEN_TRACE_LINE(40);
  auto xdg = ben::or_else(ben::env_get(ben::String("XDG_CONFIG_HOME")), ben::String(""));
  BEN_TRACE_LINE(41);
  auto cfg_base = path_join(ben::or_else(ben::env_get(ben::String("HOME")), ben::String("/tmp")), ben::String(".config"));
  BEN_TRACE_LINE(42);
  if ((!xdg.empty())) {
    cfg_base = ben::move(xdg);
  }
  BEN_TRACE_LINE(44);
  auto hearth_path = path_join(path_join(cfg_base, ben::String("hearth")), ben::String("settings.json"));
  BEN_TRACE_LINE(45);
  if (fs__path_exists(hearth_path)) {
    auto txt = ben::or_else(fs__read_text(hearth_path), ben::String(""));
    if (ben::contains_any(txt, ben::String("\"light\""))) {
      return false;
    }
  }
  BEN_TRACE_LINE(49);
  return true;
}

ben::String _sock_path() {
  BEN_TRACE_FN("_sock_path", "src/main.ben", 51);
  BEN_TRACE_LINE(52);
  auto rt = ben::or_else(ben::env_get(ben::String("XDG_RUNTIME_DIR")), ben::String("/tmp"));
  BEN_TRACE_LINE(53);
  return path_join(rt, ben::String("graft.sock"));
}

bool _hand_over(const ben::String& msg) {
  BEN_TRACE_FN("_hand_over", "src/main.ben", 55);
  BEN_TRACE_LINE(56);
  auto fd = net__unix_connect(_sock_path(), static_cast<int64_t>(300LL));
  BEN_TRACE_LINE(57);
  if ((fd < static_cast<int64_t>(0LL))) {
    return false;
  }
  BEN_TRACE_LINE(59);
  (void)(net__unix_write(fd, msg));
  BEN_TRACE_LINE(60);
  net__unix_close(fd);
  BEN_TRACE_LINE(61);
  return true;
}

bool _start_system_tray(const GraftController& ctl) {
  BEN_TRACE_FN("_start_system_tray", "src/main.ben", 63);
  BEN_TRACE_LINE(65);
  auto r = process__run_cmd(ben::String("gdbus"), ben::make_arr_or_tup(ben::String("call"), ben::String("--session"), ben::String("--dest"), ben::String("org.kde.StatusNotifierWatcher"), ben::String("--object-path"), ben::String("/StatusNotifierWatcher"), ben::String("--method"), ben::String("org.freedesktop.DBus.Peer.Ping")));
  BEN_TRACE_LINE(71);
  return (!(!static_cast<bool>(r)));
}

void _start_background_engine(const GraftController& ctl, const ben::Channel<ben::String>& notify_ch) {
  BEN_TRACE_FN("_start_background_engine", "src/main.ben", 73);
  BEN_TRACE_LINE(74);
  auto cfg_wifi = ctl.config.wifi;
  BEN_TRACE_LINE(75);
  auto projects = ctl.config.projects;
  BEN_TRACE_LINE(76);
  (void)(ben::spawn_task([=]() mutable { if (cfg_wifi) {
  auto nb = core_wifi__find_netmuxd();
  if ((!nb.empty())) {
    (void)(core_wifi__spawn_netmuxd(nb));
  }
}
ben::Array<ben::String> last_ids;
{ auto __ben_iter = projects;
for (const auto& p : __ben_iter) {
  last_ids.push_back(core_xtool__xtool_build_id(p));
} }
int64_t ticks = static_cast<int64_t>(0LL);
while (true) {
  _sleep_ms(static_cast<int64_t>(3000LL));
  ticks += static_cast<int64_t>(1LL);
  notify_ch.send(ben::String("poll"));
  if (((ticks % static_cast<int64_t>(2LL)) == static_cast<int64_t>(0LL))) {
    int64_t idx = static_cast<int64_t>(0LL);
    while ((idx < __ben_field_or_len(projects))) {
      auto cur_id = core_xtool__xtool_build_id(projects[idx]);
      if (((!cur_id.empty()) && (cur_id != last_ids[idx]))) {
        last_ids.set(idx, cur_id);
        notify_ch.send((ben::String("changed:") + ben::to_str(projects[idx])));
      }
      idx += static_cast<int64_t>(1LL);
    }
  }
  if (((ticks % static_cast<int64_t>(200LL)) == static_cast<int64_t>(0LL))) {
    notify_ch.send(ben::String("tick"));
  }
}
}));
}

int64_t _run_background_tray(GraftController& ctl) {
  BEN_TRACE_FN("_run_background_tray", "src/main.ben", 101);
  BEN_TRACE_LINE(102);
  ctl.tray_mode = true;
  BEN_TRACE_LINE(103);
  ctl.window_visible = false;
  BEN_TRACE_LINE(104);
  (void)(_start_system_tray(ctl));
  BEN_TRACE_LINE(106);
  ben::Channel<ben::String> notify_ch;
  BEN_TRACE_LINE(107);
  _start_background_engine(ctl, notify_ch);
  BEN_TRACE_LINE(108);
  while ((!ctl.should_quit)) {
    auto kind = ben::or_else(notify_ch.recv(), ben::String(""));
    if (kind.empty()) {
      break;
    }
    if ((kind == ben::String("poll"))) {
      if (controller__poll_once(ctl)) {
        if ((ctl.config.automatic && (ctl.attached_count > static_cast<int64_t>(0LL)))) {
          (void)(controller__install_now(ctl, ben::String("")));
        }
      }
    } else {
      if (ben::str_starts_with(kind, ben::String("changed:"))) {
        auto proj = ben::ben_slice(kind, static_cast<int64_t>(8LL), static_cast<int64_t>(kind.size()));
        if ((ctl.config.automatic && (ctl.attached_count > static_cast<int64_t>(0LL)))) {
          (void)(controller__install_now(ctl, proj));
        }
      } else {
        if ((kind == ben::String("tick"))) {
          controller__check_expiry_reminders(ctl);
        }
      }
    }
  }
  BEN_TRACE_LINE(122);
  return static_cast<int64_t>(0LL);
}

int64_t main_run() {
  BEN_TRACE_FN("main_run", "src/main.ben", 124);
  BEN_TRACE_LINE(125);
  auto ctl = controller__new();
  BEN_TRACE_LINE(126);
  ctl.dark_theme = _load_hearth_dark();
  BEN_TRACE_LINE(127);
  auto args = ben::cli_args();
  BEN_TRACE_LINE(129);
  auto screenshot_arg = ben::String("");
  BEN_TRACE_LINE(130);
  auto background_flag = false;
  BEN_TRACE_LINE(131);
  auto has_audit = false;
  BEN_TRACE_LINE(132);
  auto has_bench = false;
  BEN_TRACE_LINE(133);
  auto cli_passthrough = false;
  BEN_TRACE_LINE(134);
  int64_t ai = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(135);
  while ((ai < __ben_field_or_len(args))) {
    auto a = args[ai];
    if ((a == ben::String("--audit-ui"))) {
      has_audit = true;
    } else {
      if ((a == ben::String("--bench-ui"))) {
        has_bench = true;
      } else {
        if ((a == ben::String("--background"))) {
          background_flag = true;
        } else {
          if ((a == ben::String("--screenshot"))) {
            if (((ai + static_cast<int64_t>(1LL)) < __ben_field_or_len(args))) {
              screenshot_arg = args[(ai + static_cast<int64_t>(1LL))];
              ai += static_cast<int64_t>(1LL);
            }
          } else {
            if (((((a == ben::String("--help")) || (a == ben::String("-h"))) || (a == ben::String("--version"))) || (a == ben::String("-V")))) {
              cli_passthrough = true;
            } else {
              if ((!ben::str_starts_with(a, ben::String("--")))) {
                cli_passthrough = true;
              } else {
                cli_passthrough = true;
              }
            }
          }
        }
      }
    }
    ai += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(155);
  if (has_audit) {
    auto t0 = ui_main_window__render(ctl, static_cast<int64_t>(560LL), static_cast<int64_t>(760LL), static_cast<int64_t>(0LL));
    auto help_act = ui__hit_test(t0, static_cast<int64_t>(523LL), static_cast<int64_t>(61LL));
    ben::print((ben::String("hit(help 523,61)     = ") + ben::to_str(help_act)));
    bridge__dispatch(ctl, help_act);
    ben::print((ben::String("show_help after click= ") + ben::to_str(ctl.show_help)));
    auto t_help = ui_main_window__render(ctl, static_cast<int64_t>(560LL), static_cast<int64_t>(760LL), static_cast<int64_t>(0LL));
    ben::print((ben::String("help_nodes           = ") + ben::to_str(__ben_field_or_len(t_help.nodes))));
    ctl.show_help = false;
    auto sw_act = ui__hit_test(t0, static_cast<int64_t>(500LL), static_cast<int64_t>(176LL));
    ben::print((ben::String("hit(switch 500,176)  = ") + ben::to_str(sw_act)));
    auto t_sc = ui_main_window__render(ctl, static_cast<int64_t>(560LL), static_cast<int64_t>(760LL), static_cast<int64_t>(120LL));
    ben::print((ben::String("scroll_value(120)    = ") + ben::to_str(ui__ui_scroll_value(t_sc))));
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(170);
  if (has_bench) {
    auto c = ui__canvas_new(static_cast<int64_t>(560LL), static_cast<int64_t>(760LL));
    int64_t build_total = static_cast<int64_t>(0LL);
    int64_t render_total = static_cast<int64_t>(0LL);
    int64_t fi = static_cast<int64_t>(0LL);
    while ((fi < static_cast<int64_t>(30LL))) {
      auto t0 = ben::time_unix_millis();
      auto tree = ui_main_window__render(ctl, static_cast<int64_t>(560LL), static_cast<int64_t>(760LL), static_cast<int64_t>(0LL));
      auto t1 = ben::time_unix_millis();
      ui__render_tree_hovered(c, tree, ben::String(""));
      auto t2 = ben::time_unix_millis();
      build_total += (t1 - t0);
      render_total += (t2 - t1);
      fi += static_cast<int64_t>(1LL);
    }
    auto total = (build_total + render_total);
    ben::print((ben::String("BENCH_UI: 30 frames in ") + ben::to_str(total) + ben::String("ms (avg ") + ben::to_str((total / static_cast<int64_t>(30LL))) + ben::String("ms/frame: build=") + ben::to_str((build_total / static_cast<int64_t>(30LL))) + ben::String("ms render=") + ben::to_str((render_total / static_cast<int64_t>(30LL))) + ben::String("ms) gpu=") + ben::to_str(ui__ui_gpu_name())));
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(188);
  if (cli_passthrough) {
    return cli__run(ctl, args);
  }
  BEN_TRACE_LINE(191);
  if ((!screenshot_arg.empty())) {
    auto c = ui__canvas_new(static_cast<int64_t>(560LL), static_cast<int64_t>(760LL));
    int64_t scroll_y = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::or_else(ben::env_get(ben::String("BENUI_SCROLL_Y")), ben::String("0")))), static_cast<int64_t>(0LL));
    auto tree = ui_main_window__render(ctl, static_cast<int64_t>(560LL), static_cast<int64_t>(760LL), scroll_y);
    ui__render_tree_hovered(c, tree, ben::String(""));
    (void)(ui__save_ppm(c, screenshot_arg));
    return static_cast<int64_t>(0LL);
  }
  BEN_TRACE_LINE(199);
  auto is_test = (!ben::or_else(ben::env_get(ben::String("GRAFT_TEST")), ben::String("")).empty());
  BEN_TRACE_LINE(200);
  auto is_shot = (!ben::or_else(ben::env_get(ben::String("BENUI_SCREENSHOT")), ben::String("")).empty());
  BEN_TRACE_LINE(202);
  if (background_flag) {
    if (_hand_over(ben::String("ping\n"))) {
      return static_cast<int64_t>(0LL);
    }
    return _run_background_tray(ctl);
  }
  BEN_TRACE_LINE(207);
  if (((!is_test) && (!is_shot))) {
    if (_hand_over(ben::String("show\n"))) {
      return static_cast<int64_t>(0LL);
    }
  }
  BEN_TRACE_LINE(211);
  int64_t win_w = static_cast<int64_t>(560LL);
  BEN_TRACE_LINE(212);
  int64_t win_h = static_cast<int64_t>(760LL);
  BEN_TRACE_LINE(213);
  int64_t scroll_y = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::or_else(ben::env_get(ben::String("BENUI_SCROLL_Y")), ben::String("0")))), static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(215);
  if (ui__window_open(ben::String("graft"))) {
    auto init_w = ui__window_width();
    auto init_h = ui__window_height();
    if (((init_w >= static_cast<int64_t>(320LL)) && (init_h >= static_cast<int64_t>(320LL)))) {
      win_w = ben::move(init_w);
      win_h = ben::move(init_h);
    }
    auto canvas = ui__canvas_new(win_w, win_h);
    auto dirty = true;
    auto hovered = ben::String("");
    auto tree = ui_main_window__render(ctl, win_w, win_h, scroll_y);
    auto bg_started = false;
    int64_t gui_ticks = static_cast<int64_t>(0LL);
    if (((!is_test) && (!is_shot))) {
      (void)(_start_system_tray(ctl));
      bg_started = true;
      if (ctl.config.wifi) {
        (void)(ben::spawn_task([=]() mutable { auto nb = core_wifi__find_netmuxd();
if ((!nb.empty())) {
  (void)(core_wifi__spawn_netmuxd(nb));
}
return static_cast<int64_t>(0LL);
}));
      }
    }
    while ((!ctl.should_quit)) {
      if (dirty) {
        tree = ui_main_window__render(ctl, win_w, win_h, scroll_y);
        if ((!ctl.show_help)) {
          scroll_y = ui__ui_scroll_value(tree);
        }
        ui__render_tree_hovered(canvas, tree, hovered);
        (void)(ui__window_present(canvas));
        dirty = false;
      }
      int64_t ev = (-static_cast<int64_t>(1LL));
      if (is_shot) {
        ev = ui__window_wait_event();
      } else {
        ev = ui__window_wait_event_timeout(static_cast<int64_t>(250LL));
      }
      if (bg_started) {
        gui_ticks += static_cast<int64_t>(1LL);
        if (((gui_ticks % static_cast<int64_t>(12LL)) == static_cast<int64_t>(0LL))) {
          if (controller__poll_once(ctl)) {
            dirty = true;
          }
        }
        if (((gui_ticks % static_cast<int64_t>(2400LL)) == static_cast<int64_t>(0LL))) {
          controller__check_expiry_reminders(ctl);
        }
      }
      if ((ev == (-static_cast<int64_t>(1LL)))) {
        ctl.should_quit = true;
      } else {
        if ((ev == static_cast<int64_t>(1LL))) {
          auto act = ui__hit_test(tree, ui__mouse_x(), ui__mouse_y());
          if ((!act.empty())) {
            bridge__dispatch(ctl, act);
            dirty = true;
          }
        } else {
          if ((ev == static_cast<int64_t>(2LL))) {
            auto nw = ui__window_width();
            auto nh = ui__window_height();
            if (((nw >= static_cast<int64_t>(320LL)) && (nh >= static_cast<int64_t>(240LL)))) {
              win_w = nw;
              win_h = nh;
              ui__canvas_resize(canvas, win_w, win_h);
              dirty = true;
            }
          } else {
            if ((ev == static_cast<int64_t>(3LL))) {
              scroll_y += ui__ui_scroll_dy();
              if ((scroll_y < static_cast<int64_t>(0LL))) {
                scroll_y = static_cast<int64_t>(0LL);
              }
              dirty = true;
            } else {
              if ((ev == static_cast<int64_t>(4LL))) {
                auto kc = ui__key_code();
                if ((kc == static_cast<int64_t>(1LL))) {
                  ctl.show_help = false;
                  ctl.focus_folder = false;
                  dirty = true;
                } else {
                  if (ctl.focus_folder) {
                    ctl.config.webclip_folder = ui__key_edit(ctl.config.webclip_folder, kc, ui__key_char());
                    controller__save_config(ctl);
                    dirty = true;
                  }
                }
              } else {
                if ((ev == static_cast<int64_t>(5LL))) {
                  auto nhov = ui__hit_test(tree, ui__mouse_x(), ui__mouse_y());
                  if ((nhov != hovered)) {
                    hovered = nhov;
                    dirty = true;
                  }
                }
              }
            }
          }
        }
      }
    }
  } else {
    ben::print((ben::String("graft-ben: loaded ") + ben::to_str(__ben_field_or_len(ctl.phones)) + ben::String(" phone(s), usbmuxd=") + ben::to_str(ctl.usbmux_ok) + ben::String(", GPU=") + ben::to_str(ui__ui_gpu_name())));
  }
  BEN_TRACE_LINE(297);
  return static_cast<int64_t>(0LL);
}

