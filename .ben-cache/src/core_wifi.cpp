#include "ben_common.hpp"

ben::String core_wifi__wifi_system_socket() {
  BEN_TRACE_FN("core_wifi__wifi_system_socket", "src/core_wifi.ben", 10);
  BEN_TRACE_LINE(11);
  return ben::String("/var/run/usbmuxd");
}

ben::String core_wifi__wifi_socket_path() {
  BEN_TRACE_FN("core_wifi__wifi_socket_path", "src/core_wifi.ben", 13);
  BEN_TRACE_LINE(14);
  auto rt = ben::or_else(ben::env_get(ben::String("XDG_RUNTIME_DIR")), ben::String("/tmp"));
  BEN_TRACE_LINE(15);
  return path_join(rt, ben::String("graft-usbmuxd"));
}

ben::String core_wifi__find_netmuxd() {
  BEN_TRACE_FN("core_wifi__find_netmuxd", "src/core_wifi.ben", 17);
  BEN_TRACE_LINE(18);
  auto g = ben::or_else(ben::env_get(ben::String("GRAFT_NETMUXD")), ben::String(""));
  BEN_TRACE_LINE(19);
  if ((!g.empty())) {
    return g;
  }
  BEN_TRACE_LINE(21);
  return ben::or_else(process__run_sh(ben::String("command -v netmuxd 2>/dev/null || true")), ben::String("")).trim();
}

void core_wifi___sleep_ms(int64_t ms) {
  BEN_TRACE_FN("core_wifi___sleep_ms", "src/core_wifi.ben", 23);
  BEN_TRACE_LINE(24);
  if ((ms <= static_cast<int64_t>(0LL))) {
    return;
  }
  BEN_TRACE_LINE(26);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_usleep = ben::ffi_dlsym(h, ben::String("usleep"));
    if ((fn_usleep != static_cast<int64_t>(0LL))) {
      (void)(ben::ffi_call1(fn_usleep, (ms * static_cast<int64_t>(1000LL))));
    }
  }
}

int64_t core_wifi__spawn_netmuxd(const ben::String& bin) {
  BEN_TRACE_FN("core_wifi__spawn_netmuxd", "src/core_wifi.ben", 32);
  BEN_TRACE_LINE(33);
  if (bin.empty()) {
    return (-static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(35);
  auto sock = core_wifi__wifi_socket_path();
  BEN_TRACE_LINE(36);
  auto probe_fd = net__unix_connect(sock, static_cast<int64_t>(200LL));
  BEN_TRACE_LINE(37);
  if ((probe_fd >= static_cast<int64_t>(0LL))) {
    net__unix_close(probe_fd);
  } else {
    (void)(fs__remove_file(sock));
  }
  BEN_TRACE_LINE(41);
  auto log_dir = path_join(ben::or_else(ben::env_get(ben::String("XDG_STATE_HOME")), path_join(ben::or_else(ben::env_get(ben::String("HOME")), ben::String("/tmp")), ben::String(".local/state"))), ben::String("graft"));
  BEN_TRACE_LINE(42);
  (void)(fs__mkdir_p(log_dir));
  BEN_TRACE_LINE(43);
  auto log_file = path_join(log_dir, ben::String("netmuxd.log"));
  BEN_TRACE_LINE(44);
  auto cmd = (ben::String("USBMUXD_SOCKET_ADDRESS='' RUST_LOG=warn '") + ben::to_str(bin) + ben::String("' --upstream-usbmuxd '") + ben::to_str(core_wifi__wifi_system_socket()) + ben::String("' --socket-path '") + ben::to_str(sock) + ben::String("' --plist-storage /var/lib/lockdown >/dev/null 2>'") + ben::to_str(log_file) + ben::String("' &"));
  BEN_TRACE_LINE(45);
  (void)(process__run_sh(cmd));
  BEN_TRACE_LINE(46);
  int64_t tries = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(47);
  while ((tries < static_cast<int64_t>(50LL))) {
    auto fd = net__unix_connect(sock, static_cast<int64_t>(100LL));
    if ((fd >= static_cast<int64_t>(0LL))) {
      net__unix_close(fd);
      return static_cast<int64_t>(1LL);
    }
    core_wifi___sleep_ms(static_cast<int64_t>(100LL));
    tries += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(54);
  return static_cast<int64_t>(0LL);
}

bool core_wifi__enable_wifi_connections(const ben::String& udid) {
  BEN_TRACE_FN("core_wifi__enable_wifi_connections", "src/core_wifi.ben", 56);
  BEN_TRACE_LINE(57);
  auto r = process__run_cmd(ben::String("ideviceinfo"), ben::make_arr_or_tup(ben::String("-u"), udid, ben::String("-q"), ben::String("com.apple.mobile.wireless_lockdown"), ben::String("-k"), ben::String("EnableWifiConnections")));
  BEN_TRACE_LINE(58);
  if ((!static_cast<bool>(r))) {
    return false;
  }
  BEN_TRACE_LINE(60);
  auto val = ben::or_else(r, ben::String("")).trim();
  BEN_TRACE_LINE(61);
  return (val == ben::String("true"));
}

