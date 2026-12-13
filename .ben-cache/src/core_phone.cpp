#include "ben_common.hpp"

ben::String core_phone__phone_name(const ben::String& udid) {
  BEN_TRACE_FN("core_phone__phone_name", "src/core_phone.ben", 6);
  BEN_TRACE_LINE(7);
  auto out = ben::or_else(process__run_cmd(ben::String("idevicename"), ben::make_arr_or_tup(ben::String("-u"), udid)), ben::String(""));
  BEN_TRACE_LINE(8);
  auto t = out.trim();
  BEN_TRACE_LINE(9);
  if (t.empty()) {
    return udid;
  }
  BEN_TRACE_LINE(11);
  return t;
}

ben::Array<ben::String> core_phone__phone_connected_udids() {
  BEN_TRACE_FN("core_phone__phone_connected_udids", "src/core_phone.ben", 13);
  BEN_TRACE_LINE(14);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(15);
  auto raw = ben::or_else(process__run_cmd(ben::String("idevice_id"), [&]() { auto _v0 = ben::String("-l"); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()), ben::String(""));
  BEN_TRACE_LINE(16);
  { auto __ben_iter = ben::RsValue::field_or_lines(raw);
  for (const auto& line : __ben_iter) {
    auto t = line.trim();
    if ((!t.empty())) {
      out.push_back(t);
    }
  } }
  BEN_TRACE_LINE(20);
  return out;
}

ben::Array<ben::String> core_phone__phone_user_apps(const ben::String& udid, bool usb) {
  BEN_TRACE_FN("core_phone__phone_user_apps", "src/core_phone.ben", 22);
  BEN_TRACE_LINE(23);
  ben::Array<ben::String> args = ben::make_arr_or_tup(ben::String("-u"), udid);
  BEN_TRACE_LINE(24);
  if ((!usb)) {
    args.push_back(ben::String("-n"));
  }
  BEN_TRACE_LINE(26);
  args.push_back(ben::String("list"));
  BEN_TRACE_LINE(27);
  args.push_back(ben::String("--user"));
  BEN_TRACE_LINE(28);
  auto raw = ben::or_else(process__run_cmd(ben::String("ideviceinstaller"), args), ben::String(""));
  BEN_TRACE_LINE(29);
  ben::Array<ben::String> ids;
  BEN_TRACE_LINE(30);
  { auto __ben_iter = ben::RsValue::field_or_lines(raw);
  for (const auto& line : __ben_iter) {
    auto t = line.trim();
    if (((t.empty() || ben::str_starts_with(t, ben::String("CFBundleIdentifier"))) || ben::str_starts_with(t, ben::String("Total:")))) {
      continue;
    }
    auto parts = ben::str_split(t, ben::String(","));
    if ((!parts.empty())) {
      auto bid = ben::get_idx<0>(parts).trim();
      if ((!bid.empty())) {
        ids.push_back(bid);
      }
    }
  } }
  BEN_TRACE_LINE(39);
  return ids;
}

bool core_phone__phone_uninstall(const ben::String& udid, bool usb, const ben::String& bundle_id) {
  BEN_TRACE_FN("core_phone__phone_uninstall", "src/core_phone.ben", 41);
  BEN_TRACE_LINE(42);
  ben::Array<ben::String> args = ben::make_arr_or_tup(ben::String("-u"), udid);
  BEN_TRACE_LINE(43);
  if ((!usb)) {
    args.push_back(ben::String("-n"));
  }
  BEN_TRACE_LINE(45);
  args.push_back(ben::String("uninstall"));
  BEN_TRACE_LINE(46);
  args.push_back(bundle_id);
  BEN_TRACE_LINE(47);
  auto r = process__run_cmd(ben::String("ideviceinstaller"), args);
  BEN_TRACE_LINE(48);
  return (!(!static_cast<bool>(r)));
}

