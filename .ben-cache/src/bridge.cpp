#include "ben_common.hpp"

void bridge___launch_sign_in(const GraftController& ctl) {
  BEN_TRACE_FN("bridge___launch_sign_in", "src/bridge.ben", 9);
  BEN_TRACE_LINE(10);
  auto xcmd = ben::String("xtool");
  BEN_TRACE_LINE(11);
  if ((__ben_field_or_len(ctl.config.projects) > static_cast<int64_t>(0LL))) {
    xcmd = core_xtool__xtool_command(ben::get_idx<0>(ctl.config.projects));
  }
  BEN_TRACE_LINE(13);
  auto cmd = (ben::to_str(xcmd) + ben::String(" auth login"));
  BEN_TRACE_LINE(14);
  auto script = (ben::String("echo 'Sign in with your Apple ID (graft installs with it). Choose 1: Password.'; echo; ") + ben::to_str(cmd) + ben::String("; rc=$?; exec </dev/tty; stty sane 2>/dev/null; echo; if [ $rc = 0 ]; then echo 'Signed in.'; else echo \"Sign-in failed (exit $rc).\"; fi; read -rp 'Press Enter to close this window. ' _"));
  BEN_TRACE_LINE(15);
  auto sh = (ben::String("for t in \"$TERMINAL\" tessera xterm xfce4-terminal foot kitty alacritty; do [ -n \"$t\" ] && command -v \"$t\" >/dev/null 2>&1 && exec \"$t\" -e bash -c '") + ben::to_str(script) + ben::String("' </dev/null >/dev/null 2>&1 & done"));
  BEN_TRACE_LINE(16);
  (void)(process__run_sh(sh));
}

ben::String bridge___pick_folder() {
  BEN_TRACE_FN("bridge___pick_folder", "src/bridge.ben", 18);
  BEN_TRACE_LINE(19);
  { auto __ben_iter = ben::make_arr_or_tup(ben::String("zenity --file-selection --directory --title='Add an xtool project'"), ben::String("kdialog --getexistingdirectory ~ 'Add an xtool project'"));
  for (const auto& cmd : __ben_iter) {
    auto r = process__run_sh(cmd);
    if ((!(!static_cast<bool>(r)))) {
      auto picked = ben::or_else(r, ben::String("")).trim();
      if ((!picked.empty())) {
        return picked;
      }
    }
  } }
  BEN_TRACE_LINE(25);
  return ben::String("");
}

void bridge__dispatch(GraftController& ctl, const ben::String& act) {
  BEN_TRACE_FN("bridge__dispatch", "src/bridge.ben", 27);
  BEN_TRACE_LINE(28);
  if (act.empty()) {
    ctl.focus_folder = false;
    return;
  }
  BEN_TRACE_LINE(31);
  if ((act != ben::String("focus:folder"))) {
    ctl.focus_folder = false;
  }
  BEN_TRACE_LINE(33);
  if ((act == ben::String("window:close"))) {
    if (ctl.tray_mode) {
      ctl.window_visible = false;
    } else {
      ctl.should_quit = true;
    }
  } else {
    if ((act == ben::String("action:quit"))) {
      ctl.should_quit = true;
    } else {
      if ((act == ben::String("action:show"))) {
        ctl.window_visible = true;
      } else {
        if ((act == ben::String("action:help"))) {
          ctl.show_help = true;
        } else {
          if ((act == ben::String("action:help_close"))) {
            ctl.show_help = false;
          } else {
            if ((act == ben::String("focus:folder"))) {
              ctl.focus_folder = true;
            } else {
              if ((act == ben::String("cfg:auto"))) {
                ctl.config.automatic = (!ctl.config.automatic);
                controller__save_config(ctl);
              } else {
                if ((act == ben::String("cfg:wifi"))) {
                  ctl.config.wifi = (!ctl.config.wifi);
                  controller__save_config(ctl);
                } else {
                  if ((act == ben::String("cfg:webclips"))) {
                    ctl.config.webclips = (!ctl.config.webclips);
                    controller__save_config(ctl);
                  } else {
                    if ((act == ben::String("cfg:build_mode"))) {
                      if ((ctl.build_config == ben::String("release"))) {
                        ctl.build_config = ben::String("debug");
                      } else {
                        ctl.build_config = ben::String("release");
                      }
                      controller__save_config(ctl);
                    } else {
                      if ((act == ben::String("cfg:refresh_minus"))) {
                        if ((ctl.config.refresh_after_hours > static_cast<int64_t>(1LL))) {
                          ctl.config.refresh_after_hours = (ctl.config.refresh_after_hours - static_cast<int64_t>(1LL));
                          controller__save_config(ctl);
                        }
                      } else {
                        if ((act == ben::String("cfg:refresh_plus"))) {
                          if ((ctl.config.refresh_after_hours < static_cast<int64_t>(160LL))) {
                            ctl.config.refresh_after_hours += static_cast<int64_t>(1LL);
                            controller__save_config(ctl);
                          }
                        } else {
                          if ((act == ben::String("cfg:remind_minus"))) {
                            if ((ctl.config.remind_hours > static_cast<int64_t>(1LL))) {
                              ctl.config.remind_hours = (ctl.config.remind_hours - static_cast<int64_t>(1LL));
                              controller__save_config(ctl);
                            }
                          } else {
                            if ((act == ben::String("cfg:remind_plus"))) {
                              if ((ctl.config.remind_hours < static_cast<int64_t>(160LL))) {
                                ctl.config.remind_hours += static_cast<int64_t>(1LL);
                                controller__save_config(ctl);
                              }
                            } else {
                              if ((act == ben::String("action:install_all"))) {
                                (void)(controller__install_now(ctl, ben::String("")));
                              } else {
                                if ((act == ben::String("action:sign_in"))) {
                                  bridge___launch_sign_in(ctl);
                                  controller__append_log(ctl, ben::String("Opened terminal for `xtool auth login`."));
                                } else {
                                  if ((act == ben::String("action:logs"))) {
                                    auto logs_dir = path_join(core_lib__graft_state_dir(), ben::String("logs"));
                                    core_lib__open_folder(logs_dir);
                                    controller__append_log(ctl, (ben::String("Logs folder: ") + ben::to_str(logs_dir)));
                                  } else {
                                    if ((act == ben::String("action:add_project"))) {
                                      auto picked = bridge___pick_folder();
                                      if ((!picked.empty())) {
                                        controller__add_project(ctl, picked);
                                      } else {
                                        controller__append_log(ctl, ben::String("Add project: select a folder containing xtool.yml"));
                                      }
                                    } else {
                                      if (ben::str_starts_with(act, ben::String("proj_toggle:"))) {
                                        auto parts = ben::str_split(act, ben::String(":"));
                                        if ((__ben_field_or_len(parts) == static_cast<int64_t>(2LL))) {
                                          controller__toggle_project_enabled(ctl, ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<1>(parts))), (-static_cast<int64_t>(1LL))));
                                        }
                                      } else {
                                        if (ben::str_starts_with(act, ben::String("proj_remove:"))) {
                                          auto parts = ben::str_split(act, ben::String(":"));
                                          if ((__ben_field_or_len(parts) == static_cast<int64_t>(2LL))) {
                                            controller__remove_project(ctl, ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<1>(parts))), (-static_cast<int64_t>(1LL))));
                                          }
                                        } else {
                                          if (ben::str_starts_with(act, ben::String("toggle:"))) {
                                            auto parts = ben::str_split(act, ben::String(":"));
                                            if ((__ben_field_or_len(parts) == static_cast<int64_t>(3LL))) {
                                              controller__toggle_app(ctl, ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<1>(parts))), (-static_cast<int64_t>(1LL))), ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<2>(parts))), (-static_cast<int64_t>(1LL))));
                                            }
                                          } else {
                                            if (ben::str_starts_with(act, ben::String("wc:"))) {
                                              auto parts = ben::str_split(act, ben::String(":"));
                                              if ((__ben_field_or_len(parts) == static_cast<int64_t>(3LL))) {
                                                controller__toggle_webclip(ctl, ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<1>(parts))), (-static_cast<int64_t>(1LL))), ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(ben::get_idx<2>(parts))), (-static_cast<int64_t>(1LL))));
                                              }
                                            }
                                          }
                                        }
                                      }
                                    }
                                  }
                                }
                              }
                            }
                          }
                        }
                      }
                    }
                  }
                }
              }
            }
          }
        }
      }
    }
  }
}

