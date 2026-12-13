#include "ben_common.hpp"

void cli__print_usage() {
  BEN_TRACE_FN("cli__print_usage", "src/cli.ben", 16);
  BEN_TRACE_LINE(17);
  ben::print(ben::String("graft-ben 0.1.0"));
  BEN_TRACE_LINE(18);
  ben::print(ben::String("Keeps an xtool-built iOS app installed on your iPhone from Linux."));
  BEN_TRACE_LINE(19);
  ben::print(ben::String(""));
  BEN_TRACE_LINE(20);
  ben::print(ben::String("  graft_ben                   open the window (and tray icon)"));
  BEN_TRACE_LINE(21);
  ben::print(ben::String("  graft_ben --background      tray icon only (login autostart)"));
  BEN_TRACE_LINE(22);
  ben::print(ben::String("  graft_ben --help            show this help"));
  BEN_TRACE_LINE(23);
  ben::print(ben::String("  graft_ben --version         show version"));
  BEN_TRACE_LINE(24);
  ben::print(ben::String("  graft_ben status            the phones graft knows and when each expires"));
  BEN_TRACE_LINE(25);
  ben::print(ben::String("  graft_ben devices           query usbmuxd for attached iPhones"));
  BEN_TRACE_LINE(26);
  ben::print(ben::String("  graft_ben watch             do what the tray app does, printing as it goes"));
  BEN_TRACE_LINE(27);
  ben::print(ben::String("  graft_ben install [project] install now on the phone plugged in, then exit"));
  BEN_TRACE_LINE(28);
  ben::print(ben::String("  graft_ben webclips-profile FILE.mobileconfig"));
  BEN_TRACE_LINE(29);
  ben::print(ben::String("  graft_ben webclips-folder [--dump]"));
  BEN_TRACE_LINE(30);
  ben::print(ben::String(""));
  BEN_TRACE_LINE(31);
  ben::print(ben::String("graft-ben CLI: status | devices | watch | install [project] | webclips-profile FILE.mobileconfig | webclips-folder"));
}

void cli___sleep_ms(int64_t ms) {
  BEN_TRACE_FN("cli___sleep_ms", "src/cli.ben", 33);
  BEN_TRACE_LINE(34);
  if ((ms <= static_cast<int64_t>(0LL))) {
    return;
  }
  BEN_TRACE_LINE(36);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_usleep = ben::ffi_dlsym(h, ben::String("usleep"));
    if ((fn_usleep != static_cast<int64_t>(0LL))) {
      (void)(ben::ffi_call1(fn_usleep, (ms * static_cast<int64_t>(1000LL))));
    }
  }
}

ben::String cli___live_status() {
  BEN_TRACE_FN("cli___live_status", "src/cli.ben", 42);
  BEN_TRACE_LINE(43);
  auto rt = ben::or_else(ben::env_get(ben::String("XDG_RUNTIME_DIR")), ben::String("/tmp"));
  BEN_TRACE_LINE(44);
  auto sock = path_join(rt, ben::String("graft.sock"));
  BEN_TRACE_LINE(45);
  auto fd = net__unix_connect(sock, static_cast<int64_t>(500LL));
  BEN_TRACE_LINE(46);
  if ((fd < static_cast<int64_t>(0LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(48);
  (void)(net__unix_write(fd, ben::String("status\n")));
  BEN_TRACE_LINE(49);
  auto resp = net__unix_read_n(fd, static_cast<int64_t>(65536LL));
  BEN_TRACE_LINE(50);
  net__unix_close(fd);
  BEN_TRACE_LINE(51);
  return resp;
}

int64_t cli__run(GraftController& ctl, const ben::Array<ben::String>& args) {
  BEN_TRACE_FN("cli__run", "src/cli.ben", 53);
  BEN_TRACE_LINE(54);
  auto cmd = ben::get_idx<1>(args);
  BEN_TRACE_LINE(55);
  return [&]() -> int64_t { if ((((cmd == ben::String("--help")) || (cmd == ben::String("-h"))) || (cmd == ben::String("help")))) { cli__print_usage();
return static_cast<int64_t>(0LL);
} else { return [&]() { if (((cmd == ben::String("--version")) || (cmd == ben::String("-V")))) { ben::print(ben::String("graft 0.1.0"));
return static_cast<int64_t>(0LL);
} else { return [&]() { if ((cmd == ben::String("status"))) { auto live = cli___live_status();
if ((!live.empty())) {
  ben::print((ben::String("graft is running: ") + ben::to_str(live)));
}
auto mux_st = ben::String("not answering");
if (ctl.usbmux_ok) {
  mux_st = ben::String("ok");
}
ben::print((ben::String("graft-ben: usbmuxd ") + ben::to_str(mux_st) + ben::String(" (") + ben::to_str(ctl.attached_count) + ben::String(" attached), GPU=") + ben::to_str(ui__ui_gpu_name())));
{ auto __ben_iter = ctl.config.projects;
for (const auto& proj : __ben_iter) {
  auto aname = core_lib__app_name_from_path(proj);
  auto off_note = ben::String("");
  if ((!core_lib__config_enabled(ctl.config, proj))) {
    off_note = ben::String(", switched off");
  }
  ben::print((ben::String("project: ") + ben::to_str(aname) + ben::String(" (") + ben::to_str(proj) + ben::String(")") + ben::to_str(off_note)));
} }
if (ctl.phones.empty()) {
  ben::print(ben::String("no phones yet: plug one in with graft running"));
}
{ auto __ben_iter = ctl.phones;
for (const auto& ph : __ben_iter) {
  auto conn = ben::String("not connected");
  if (ph.connected) {
    if ((ph.via == ben::String("wifi"))) {
      conn = ben::String("on Wi-Fi");
    } else {
      conn = ben::String("connected");
    }
  }
  ben::print((ben::String("  ") + ben::to_str(ph.name) + ben::String(" (") + ben::to_str(ph.udid) + ben::String("): ") + ben::to_str(conn)));
  { auto __ben_iter = ph.apps;
  for (const auto& a : __ben_iter) {
    ben::print((ben::String("    ") + ben::to_str(a.name) + ben::String(": ") + ben::to_str(a.status_line)));
    if ((!a.last_error.empty())) {
      ben::print((ben::String("      last attempt failed: ") + ben::to_str(a.last_error)));
    }
  } }
} }
return static_cast<int64_t>(0LL);
} else { return [&]() { if ((cmd == ben::String("devices"))) { auto devs = core_usbmux__usbmux_list_devices();
ben::print((ben::String("usbmuxd (") + ben::to_str(core_usbmux__usbmux_socket_path()) + ben::String("): ") + ben::to_str(__ben_field_or_len(devs)) + ben::String(" device(s)")));
{ auto __ben_iter = devs;
for (const auto& d : __ben_iter) {
  auto via = ben::String("Wi-Fi");
  if (d.via_usb) {
    via = ben::String("USB");
  }
  ben::print((ben::String("  ") + ben::to_str(d.udid) + ben::String(" (") + ben::to_str(via) + ben::String(")")));
} }
return static_cast<int64_t>(0LL);
} else { return [&]() { if ((cmd == ben::String("webclips-profile"))) { if ((__ben_field_or_len(args) < static_cast<int64_t>(3LL))) {
  ben::print(ben::String("usage: graft_ben webclips-profile FILE.mobileconfig"));
  return static_cast<int64_t>(2LL);
}
auto out_path = ben::get_idx<2>(args);
auto clips = core_webclips__webclips_listed_all(ctl.config.projects);
auto xml = core_webclips__webclips_build_profile(ctl.config.webclip_folder, clips);
auto w = fs__write_text(out_path, xml);
if ((!static_cast<bool>(w))) {
  ben::print((ben::String("failed to write ") + ben::to_str(out_path)));
  return static_cast<int64_t>(1LL);
}
ben::print((ben::String("wrote ") + ben::to_str(__ben_field_or_len(clips)) + ben::String(" web apps to ") + ben::to_str(out_path)));
return static_cast<int64_t>(0LL);
} else { return [&]() { if ((cmd == ben::String("webclips-folder"))) { auto clips = core_webclips__webclips_listed_all(ctl.config.projects);
auto folder = ctl.config.webclip_folder.trim();
if (folder.empty()) {
  folder = ben::String("Web Apps");
}
auto udid = ben::String("");
if ((!ctl.phones.empty())) {
  udid = ben::get_idx<0>(ctl.phones).udid;
}
ben::print((ben::String("webclips-folder: folder=\"") + ben::to_str(folder) + ben::String("\" clips=") + ben::to_str(__ben_field_or_len(clips)) + ben::String(" udid=") + ben::to_str(udid)));
auto dump_mode = false;
{ auto __ben_iter = args;
for (const auto& a : __ben_iter) {
  if ((a == ben::String("--dump"))) {
    dump_mode = true;
  }
} }
if (dump_mode) {
  ben::print((ben::String("webclips-folder --dump: ") + ben::to_str(__ben_field_or_len(clips)) + ben::String(" configured clip(s)")));
  { auto __ben_iter = clips;
  for (const auto& c : __ben_iter) {
    ben::print((ben::String("  ") + ben::to_str(c.label) + ben::String(" -> ") + ben::to_str(c.url)));
  } }
}
return static_cast<int64_t>(0LL);
} else { return [&]() { if ((cmd == ben::String("watch"))) { if (ctl.config.wifi) {
  auto nb = core_wifi__find_netmuxd();
  if ((!nb.empty())) {
    (void)(core_wifi__spawn_netmuxd(nb));
  }
}
ben::print((ben::String("graft-ben watch: usbmuxd=") + ben::to_str(ctl.usbmux_ok) + ben::String(", watching ") + ben::to_str(__ben_field_or_len(ctl.config.projects)) + ben::String(" project(s)...")));
int64_t ticks = static_cast<int64_t>(0LL);
while (true) {
  auto changed = controller__poll_once(ctl);
  if (changed) {
    ben::print((ben::String("usbmuxd=") + ben::to_str(ctl.usbmux_ok) + ben::String(" attached=") + ben::to_str(ctl.attached_count)));
    if ((ctl.config.automatic && (ctl.attached_count > static_cast<int64_t>(0LL)))) {
      (void)(controller__install_now(ctl, ben::String("")));
    }
  }
  if (((ticks % static_cast<int64_t>(60LL)) == static_cast<int64_t>(0LL))) {
    controller__check_expiry_reminders(ctl);
  }
  cli___sleep_ms(static_cast<int64_t>(1000LL));
  ticks += static_cast<int64_t>(1LL);
}
return static_cast<int64_t>(0LL);
} else { return [&]() { if ((cmd == ben::String("install"))) { auto only = ben::String("");
if ((__ben_field_or_len(args) >= static_cast<int64_t>(3LL))) {
  only = ben::get_idx<2>(args);
}
auto devs = core_usbmux__usbmux_list_devices();
if (devs.empty()) {
  ben::print(ben::String("no phone plugged in or on Wi-Fi"));
  return static_cast<int64_t>(1LL);
}
auto ok = controller__install_now(ctl, only);
ben::print(ctl.log_text);
if (ok) {
  return static_cast<int64_t>(0LL);
}
return static_cast<int64_t>(1LL);
} else { cli__print_usage();
return static_cast<int64_t>(1LL);
} }();
} }();
} }();
} }();
} }();
} }();
} }();
} }();
}

