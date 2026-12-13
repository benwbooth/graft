#include "ben_common.hpp"

void controller___sync_attached_into_phones(ben::Array<Phone>& phones, const ben::Array<AttachedDevice>& devs, const GraftConfig& cfg) {
  BEN_TRACE_FN("controller___sync_attached_into_phones", "src/controller.ben", 34);
  BEN_TRACE_LINE(35);
  int64_t pi = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(36);
  while ((pi < __ben_field_or_len(phones))) {
    auto ph = phones[pi];
    ph.connected = false;
    ph.via = ben::String("");
    { auto __ben_iter = devs;
    for (const auto& d : __ben_iter) {
      if ((d.udid == ph.udid)) {
        if (d.via_usb) {
          ph.connected = true;
          ph.via = ben::String("usb");
        } else {
          if ((cfg.wifi && (!ph.connected))) {
            ph.connected = true;
            ph.via = ben::String("wifi");
          }
        }
      }
    } }
    phones.set(pi, ph);
    pi += static_cast<int64_t>(1LL);
  }
}

GraftController controller__new() {
  BEN_TRACE_FN("controller__new", "src/controller.ben", 51);
  BEN_TRACE_LINE(52);
  auto config = core_lib__load_graft_config();
  BEN_TRACE_LINE(53);
  auto phones = core_lib__load_graft_phones_with_cfg(config);
  BEN_TRACE_LINE(54);
  auto usbmux_ok = core_usbmux__usbmux_available();
  BEN_TRACE_LINE(55);
  auto devs = core_usbmux__usbmux_list_devices();
  BEN_TRACE_LINE(56);
  controller___sync_attached_into_phones(phones, devs, config);
  BEN_TRACE_LINE(57);
  return GraftController{config, ben::move(phones), config.configuration, ben::move(usbmux_ok), __ben_field_or_len(devs), false, false, ben::String("Nothing yet."), false, false, ben::String(""), ben::String(""), static_cast<int64_t>(0LL), static_cast<int64_t>(0LL), false, true, false, true};
}

void controller__append_log(GraftController& ctl, const ben::String& msg) {
  BEN_TRACE_FN("controller__append_log", "src/controller.ben", 78);
  BEN_TRACE_LINE(79);
  if (msg.trim().empty()) {
    return;
  }
  BEN_TRACE_LINE(81);
  if (((ctl.log_text == ben::String("Nothing yet.")) || ctl.log_text.empty())) {
    ctl.log_text = msg;
  } else {
    ctl.log_text = (ben::to_str(ctl.log_text) + ben::String("\n") + ben::to_str(msg));
  }
  BEN_TRACE_LINE(85);
  if ((__ben_field_or_len(ctl.log_text) > static_cast<int64_t>(60000LL))) {
    ctl.log_text = ben::ben_slice(ctl.log_text, (__ben_field_or_len(ctl.log_text) - static_cast<int64_t>(60000LL)), static_cast<int64_t>(ctl.log_text.size()));
  }
}

void controller__reload_phones(GraftController& ctl) {
  BEN_TRACE_FN("controller__reload_phones", "src/controller.ben", 88);
  BEN_TRACE_LINE(89);
  auto phones = core_lib__load_graft_phones_with_cfg(ctl.config);
  BEN_TRACE_LINE(90);
  auto devs = core_usbmux__usbmux_list_devices();
  BEN_TRACE_LINE(91);
  controller___sync_attached_into_phones(phones, devs, ctl.config);
  BEN_TRACE_LINE(92);
  ctl.phones = ben::move(phones);
  BEN_TRACE_LINE(93);
  ctl.attached_count = __ben_field_or_len(devs);
}

void controller__save_config(GraftController& ctl) {
  BEN_TRACE_FN("controller__save_config", "src/controller.ben", 95);
  BEN_TRACE_LINE(96);
  ctl.config.configuration = ctl.build_config;
  BEN_TRACE_LINE(97);
  (void)(core_lib__save_graft_config(ctl.config));
}

ben::Array<ben::String> controller___remove_str(const ben::Array<ben::String>& xs, const ben::String& target) {
  BEN_TRACE_FN("controller___remove_str", "src/controller.ben", 99);
  BEN_TRACE_LINE(100);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(101);
  { auto __ben_iter = xs;
  for (const auto& x : __ben_iter) {
    if ((x != target)) {
      out.push_back(x);
    }
  } }
  BEN_TRACE_LINE(104);
  return out;
}

bool controller___has_str(const ben::Array<ben::String>& xs, const ben::String& target) {
  BEN_TRACE_FN("controller___has_str", "src/controller.ben", 106);
  BEN_TRACE_LINE(107);
  { auto __ben_iter = xs;
  for (const auto& x : __ben_iter) {
    if ((x == target)) {
      return true;
    }
  } }
  BEN_TRACE_LINE(110);
  return false;
}

void controller__toggle_app(GraftController& ctl, int64_t pi, int64_t ai) {
  BEN_TRACE_FN("controller__toggle_app", "src/controller.ben", 112);
  BEN_TRACE_LINE(113);
  if (((pi >= static_cast<int64_t>(0LL)) && (pi < __ben_field_or_len(ctl.phones)))) {
    auto ph = ctl.phones[pi];
    if (((ai >= static_cast<int64_t>(0LL)) && (ai < __ben_field_or_len(ph.apps)))) {
      auto app = ph.apps[ai];
      app.enabled = (!app.enabled);
      app.phone_on = app.enabled;
      if (app.enabled) {
        ph.off = controller___remove_str(ph.off, app.project);
        app.status_line = (ben::to_str(app.name) + ben::String(" isn't installed yet"));
        app.sub_line = ben::String("Plug it in to install.");
      } else {
        if ((!controller___has_str(ph.off, app.project))) {
          ph.off.push_back(app.project);
        }
        app.status_line = (ben::to_str(app.name) + ben::String(" is switched off"));
        app.sub_line = (ben::String("Switched off for ") + ben::to_str(ph.name) + ben::String("."));
      }
      ph.apps.set(ai, app);
      ctl.phones.set(pi, ph);
      (void)(core_lib__save_graft_phones(ctl.phones));
    }
  }
}

void controller__toggle_webclip(GraftController& ctl, int64_t pi, int64_t wi) {
  BEN_TRACE_FN("controller__toggle_webclip", "src/controller.ben", 132);
  BEN_TRACE_LINE(133);
  if (((pi >= static_cast<int64_t>(0LL)) && (pi < __ben_field_or_len(ctl.phones)))) {
    auto ph = ctl.phones[pi];
    if (((wi >= static_cast<int64_t>(0LL)) && (wi < __ben_field_or_len(ph.webclips)))) {
      auto wc = ph.webclips[wi];
      wc.on = (!wc.on);
      if (wc.on) {
        ph.webclips_off = controller___remove_str(ph.webclips_off, wc.label);
      } else {
        if ((!controller___has_str(ph.webclips_off, wc.label))) {
          ph.webclips_off.push_back(wc.label);
        }
      }
      ph.webclips.set(wi, wc);
      ctl.phones.set(pi, ph);
      (void)(core_lib__save_graft_phones(ctl.phones));
    }
  }
}

void controller__toggle_project_enabled(GraftController& ctl, int64_t idx) {
  BEN_TRACE_FN("controller__toggle_project_enabled", "src/controller.ben", 147);
  BEN_TRACE_LINE(148);
  if (((idx < static_cast<int64_t>(0LL)) || (idx >= __ben_field_or_len(ctl.config.projects)))) {
    return;
  }
  BEN_TRACE_LINE(150);
  auto proj = ctl.config.projects[idx];
  BEN_TRACE_LINE(151);
  if (controller___has_str(ctl.config.disabled, proj)) {
    ctl.config.disabled = controller___remove_str(ctl.config.disabled, proj);
    controller__append_log(ctl, (ben::to_str(core_lib__app_name_from_path(proj)) + ben::String(" switched on")));
  } else {
    ctl.config.disabled.push_back(proj);
    controller__append_log(ctl, (ben::to_str(core_lib__app_name_from_path(proj)) + ben::String(" switched off")));
  }
  BEN_TRACE_LINE(157);
  controller__save_config(ctl);
  BEN_TRACE_LINE(158);
  controller__reload_phones(ctl);
}

void controller__remove_project(GraftController& ctl, int64_t idx) {
  BEN_TRACE_FN("controller__remove_project", "src/controller.ben", 160);
  BEN_TRACE_LINE(161);
  if (((idx < static_cast<int64_t>(0LL)) || (idx >= __ben_field_or_len(ctl.config.projects)))) {
    return;
  }
  BEN_TRACE_LINE(163);
  auto proj = ctl.config.projects[idx];
  BEN_TRACE_LINE(164);
  ctl.config.projects = controller___remove_str(ctl.config.projects, proj);
  BEN_TRACE_LINE(165);
  ctl.config.disabled = controller___remove_str(ctl.config.disabled, proj);
  BEN_TRACE_LINE(166);
  controller__append_log(ctl, (ben::String("Removed ") + ben::to_str(core_lib__app_name_from_path(proj))));
  BEN_TRACE_LINE(167);
  controller__save_config(ctl);
  BEN_TRACE_LINE(168);
  controller__reload_phones(ctl);
}

void controller__add_project(GraftController& ctl, const ben::String& proj_path) {
  BEN_TRACE_FN("controller__add_project", "src/controller.ben", 170);
  BEN_TRACE_LINE(171);
  auto t = proj_path.trim();
  BEN_TRACE_LINE(172);
  if (t.empty()) {
    return;
  }
  BEN_TRACE_LINE(174);
  if ((!controller___has_str(ctl.config.projects, t))) {
    ctl.config.projects.push_back(t);
    controller__append_log(ctl, (ben::String("Added ") + ben::to_str(core_lib__app_name_from_path(t)) + ben::String(" (") + ben::to_str(t) + ben::String(")")));
    controller__save_config(ctl);
    controller__reload_phones(ctl);
  }
}

bool controller__install_now(GraftController& ctl, const ben::String& only_project) {
  BEN_TRACE_FN("controller__install_now", "src/controller.ben", 180);
  BEN_TRACE_LINE(181);
  auto devs = core_usbmux__usbmux_list_devices();
  BEN_TRACE_LINE(182);
  ctl.attached_count = __ben_field_or_len(devs);
  BEN_TRACE_LINE(183);
  ctl.usbmux_ok = core_usbmux__usbmux_available();
  BEN_TRACE_LINE(184);
  if (devs.empty()) {
    controller__append_log(ctl, (ben::String("Checked usbmuxd (") + ben::to_str(ctl.attached_count) + ben::String(" device(s) connected). Plug in an iPhone to install.")));
    return false;
  }
  BEN_TRACE_LINE(187);
  auto sock = core_usbmux__usbmux_socket_path();
  BEN_TRACE_LINE(188);
  auto any_started = false;
  BEN_TRACE_LINE(189);
  { auto __ben_iter = devs;
  for (const auto& d : __ben_iter) {
    if (((!d.via_usb) && (!ctl.config.wifi))) {
      continue;
    }
    int64_t pi = static_cast<int64_t>(0LL);
    while ((pi < __ben_field_or_len(ctl.phones))) {
      auto ph = ctl.phones[pi];
      if ((ph.udid == d.udid)) {
        int64_t ai = static_cast<int64_t>(0LL);
        while ((ai < __ben_field_or_len(ph.apps))) {
          auto app = ph.apps[ai];
          if ((((only_project.empty() || (app.project == only_project)) && app.enabled) && app.allowed)) {
            any_started = true;
            ctl.running = true;
            ctl.running_app = app.name;
            ctl.stage = ben::String("Installing");
            controller__append_log(ctl, (ben::String("Installing ") + ben::to_str(app.name) + ben::String(" on ") + ben::to_str(ph.name) + ben::String("...")));
            auto bid = core_xtool__xtool_build_id(app.project);
            auto res = core_xtool__xtool_install(app.project, ctl.build_config, d.udid, d.via_usb, sock);
            auto now_t = core_lib__now_secs();
            app.last_attempt = now_t;
            app.last_attempt_build = bid;
            if (res.ok) {
              app.installed_at = now_t;
              app.installed_build = bid;
              app.last_error = ben::String("");
              app.last_error_kind = ben::String("");
              auto exp = (now_t + (static_cast<int64_t>(7LL) * static_cast<int64_t>(86400LL)));
              app.expires_at = exp;
              app.pct_remaining = static_cast<int64_t>(100LL);
              app.status_line = (ben::to_str(app.name) + ben::String(" works until ") + ben::to_str(core_lib__fmt_date(exp)));
              controller__append_log(ctl, (ben::String("Installed ") + ben::to_str(app.name) + ben::String(" on ") + ben::to_str(ph.name) + ben::String(". Runs until ") + ben::to_str(core_lib__fmt_date(exp)) + ben::String(".")));
              core_lib__notify((ben::to_str(app.name) + ben::String(" installed on ") + ben::to_str(ph.name)), (ben::String("Signed for 7 days, until ") + ben::to_str(core_lib__fmt_date(exp)) + ben::String(".")), false);
            } else {
              app.last_error = __ben_field_or_msg(res);
              app.last_error_kind = res.failure_kind;
              controller__append_log(ctl, (ben::String("Installing ") + ben::to_str(app.name) + ben::String(" failed: ") + ben::to_str(__ben_field_or_msg(res))));
              if ((res.failure_kind == ben::String("signIn"))) {
                core_lib__notify((ben::String("Sign in to Apple again to install ") + ben::to_str(app.name)), ben::String("Open graft and choose \"Sign In to Apple…\"."), true);
              }
            }
            ph.apps.set(ai, app);
            ctl.phones.set(pi, ph);
            (void)(core_lib__save_graft_phones(ctl.phones));
            ctl.running = false;
            ctl.running_app = ben::String("");
            ctl.stage = ben::String("");
          }
          ai += static_cast<int64_t>(1LL);
        }
      }
      pi += static_cast<int64_t>(1LL);
    }
  } }
  BEN_TRACE_LINE(235);
  if ((!any_started)) {
    controller__append_log(ctl, (ben::String("Checked usbmuxd (") + ben::to_str(ctl.attached_count) + ben::String(" device(s) connected). No eligible apps to install.")));
  }
  BEN_TRACE_LINE(237);
  return any_started;
}

void controller__check_expiry_reminders(GraftController& ctl) {
  BEN_TRACE_FN("controller__check_expiry_reminders", "src/controller.ben", 239);
  BEN_TRACE_LINE(240);
  auto now_t = core_lib__now_secs();
  BEN_TRACE_LINE(241);
  auto changed = false;
  BEN_TRACE_LINE(242);
  int64_t pi = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(243);
  while ((pi < __ben_field_or_len(ctl.phones))) {
    auto ph = ctl.phones[pi];
    if ((!ph.connected)) {
      int64_t ai = static_cast<int64_t>(0LL);
      while ((ai < __ben_field_or_len(ph.apps))) {
        auto app = ph.apps[ai];
        if (((app.enabled && (app.installed_at > static_cast<int64_t>(0LL))) && (app.expires_at > static_cast<int64_t>(0LL)))) {
          auto left = (app.expires_at - now_t);
          auto due = (left < (ctl.config.remind_hours * static_cast<int64_t>(3600LL)));
          if ((due && ((now_t - app.reminded_at) > (static_cast<int64_t>(12LL) * static_cast<int64_t>(3600LL))))) {
            if ((left <= static_cast<int64_t>(0LL))) {
              core_lib__notify((ben::to_str(app.name) + ben::String(" has expired on ") + ben::to_str(ph.name)), ben::String("Plug the phone into this computer and graft will reinstall it."), true);
            } else {
              core_lib__notify((ben::String("Plug in ") + ben::to_str(ph.name) + ben::String(" tonight")), (ben::to_str(app.name) + ben::String("'s 7-day signing runs out ") + ben::to_str(core_lib__relative_time(app.expires_at, now_t)) + ben::String(". Plug in to reinstall.")), false);
            }
            app.reminded_at = now_t;
            ph.apps.set(ai, app);
            ctl.phones.set(pi, ph);
            changed = true;
          }
        }
        ai += static_cast<int64_t>(1LL);
      }
    }
    pi += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(263);
  if (changed) {
    (void)(core_lib__save_graft_phones(ctl.phones));
  }
}

bool controller__poll_once(GraftController& ctl) {
  BEN_TRACE_FN("controller__poll_once", "src/controller.ben", 266);
  BEN_TRACE_LINE(267);
  auto prev_count = ctl.attached_count;
  BEN_TRACE_LINE(268);
  auto prev_mux = ctl.usbmux_ok;
  BEN_TRACE_LINE(269);
  auto devs = core_usbmux__usbmux_list_devices();
  BEN_TRACE_LINE(270);
  ctl.usbmux_ok = core_usbmux__usbmux_available();
  BEN_TRACE_LINE(271);
  ctl.attached_count = __ben_field_or_len(devs);
  BEN_TRACE_LINE(272);
  controller___sync_attached_into_phones(ctl.phones, devs, ctl.config);
  BEN_TRACE_LINE(273);
  if (((ctl.attached_count != prev_count) || (ctl.usbmux_ok != prev_mux))) {
    controller__append_log(ctl, (ben::String("usbmuxd=") + ben::to_str(ctl.usbmux_ok) + ben::String(", attached=") + ben::to_str(ctl.attached_count)));
    return true;
  }
  BEN_TRACE_LINE(276);
  return false;
}

ben::String controller__summary(const GraftController& ctl) {
  BEN_TRACE_FN("controller__summary", "src/controller.ben", 278);
  BEN_TRACE_LINE(279);
  if (ctl.running) {
    return (ben::String("Installing ") + ben::to_str(ctl.running_app) + ben::String("…"));
  }
  BEN_TRACE_LINE(281);
  if (ctl.phones.empty()) {
    return ben::String("Plug your iPhone in to install");
  }
  BEN_TRACE_LINE(283);
  if (ctl.config.projects.empty()) {
    return ben::String("Add an xtool project in graft's settings");
  }
  BEN_TRACE_LINE(285);
  return (ben::to_str(ben::get_idx<0>(ctl.phones).name) + ben::String(": ") + ben::to_str(ctl.attached_count) + ben::String(" connected"));
}

ben::String controller__snapshot_json(const GraftController& ctl) {
  BEN_TRACE_FN("controller__snapshot_json", "src/controller.ben", 287);
  BEN_TRACE_LINE(288);
  return (ben::String("{\"usbmuxd\":") + ben::to_str(ctl.usbmux_ok) + ben::String(",\"attached\":") + ben::to_str(ctl.attached_count) + ben::String(",\"running\":") + ben::to_str(ctl.running) + ben::String(",\"queued\":") + ben::to_str(ctl.queued) + ben::String(",\"stage\":\"") + ben::to_str(ctl.stage) + ben::String("\",\"percent\":") + ben::to_str(ctl.percent) + ben::String("}"));
}

