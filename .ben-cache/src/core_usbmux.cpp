#include "ben_common.hpp"

ben::String core_usbmux__usbmux_socket_path() {
  BEN_TRACE_FN("core_usbmux__usbmux_socket_path", "src/core_usbmux.ben", 18);
  BEN_TRACE_LINE(19);
  auto rt = ben::or_else(ben::env_get(ben::String("XDG_RUNTIME_DIR")), ben::String("/tmp"));
  BEN_TRACE_LINE(20);
  auto nm = path_join(rt, ben::String("graft-usbmuxd"));
  BEN_TRACE_LINE(21);
  if (fs__path_exists(nm)) {
    return nm;
  }
  BEN_TRACE_LINE(23);
  auto env_addr = ben::or_else(ben::env_get(ben::String("USBMUXD_SOCKET_ADDRESS")), ben::String(""));
  BEN_TRACE_LINE(24);
  if (ben::str_starts_with(env_addr, ben::String("UNIX:"))) {
    return ben::ben_slice(env_addr, static_cast<int64_t>(5LL), static_cast<int64_t>(env_addr.size()));
  }
  BEN_TRACE_LINE(26);
  if (ben::str_starts_with(env_addr, ben::String("/"))) {
    return env_addr;
  }
  BEN_TRACE_LINE(28);
  return ben::String("/var/run/usbmuxd");
}

bool core_usbmux__usbmux_send_plist(int64_t fd, const ben::String& body) {
  BEN_TRACE_FN("core_usbmux__usbmux_send_plist", "src/core_usbmux.ben", 30);
  BEN_TRACE_LINE(31);
  auto total_len = (static_cast<int64_t>(16LL) + __ben_field_or_len(body));
  BEN_TRACE_LINE(32);
  auto ok1 = net__unix_write_u32_le(fd, total_len);
  BEN_TRACE_LINE(33);
  auto ok2 = net__unix_write_u32_le(fd, static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(34);
  auto ok3 = net__unix_write_u32_le(fd, static_cast<int64_t>(8LL));
  BEN_TRACE_LINE(35);
  auto ok4 = net__unix_write_u32_le(fd, static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(36);
  auto nw = net__unix_write(fd, body);
  BEN_TRACE_LINE(37);
  return ((((ok1 && ok2) && ok3) && ok4) && (nw >= static_cast<int64_t>(0LL)));
}

ben::String core_usbmux__usbmux_read_plist(int64_t fd) {
  BEN_TRACE_FN("core_usbmux__usbmux_read_plist", "src/core_usbmux.ben", 39);
  BEN_TRACE_LINE(40);
  auto rlen = net__unix_read_u32_le(fd);
  BEN_TRACE_LINE(41);
  (void)(net__unix_read_u32_le(fd));
  BEN_TRACE_LINE(42);
  (void)(net__unix_read_u32_le(fd));
  BEN_TRACE_LINE(43);
  (void)(net__unix_read_u32_le(fd));
  BEN_TRACE_LINE(44);
  if ((rlen <= static_cast<int64_t>(16LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(46);
  return net__unix_read_n(fd, (rlen - static_cast<int64_t>(16LL)));
}

ben::String core_usbmux__usbmux_request_list_xml(const ben::String& sock_path) {
  BEN_TRACE_FN("core_usbmux__usbmux_request_list_xml", "src/core_usbmux.ben", 48);
  BEN_TRACE_LINE(49);
  auto fd = net__unix_connect(sock_path, static_cast<int64_t>(1000LL));
  BEN_TRACE_LINE(50);
  if ((fd < static_cast<int64_t>(0LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(52);
  auto body = ben::String("<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist version=\"1.0\"><dict><key>MessageType</key><string>ListDevices</string><key>ClientVersionString</key><string>graft-ben</string><key>ProgName</key><string>graft-ben</string><key>kLibUSBMuxVersion</key><integer>3</integer></dict></plist>");
  BEN_TRACE_LINE(55);
  if ((!core_usbmux__usbmux_send_plist(fd, body))) {
    net__unix_close(fd);
    return ben::String("");
  }
  BEN_TRACE_LINE(58);
  auto resp = core_usbmux__usbmux_read_plist(fd);
  BEN_TRACE_LINE(59);
  net__unix_close(fd);
  BEN_TRACE_LINE(60);
  return resp;
}

bool core_usbmux__usbmux_available() {
  BEN_TRACE_FN("core_usbmux__usbmux_available", "src/core_usbmux.ben", 62);
  BEN_TRACE_LINE(63);
  auto xml = core_usbmux__usbmux_request_list_xml(core_usbmux__usbmux_socket_path());
  BEN_TRACE_LINE(64);
  return (!xml.empty());
}

ben::String core_usbmux___extract_tag_val(const ben::String& seg, const ben::String& key, const ben::String& tag) {
  BEN_TRACE_FN("core_usbmux___extract_tag_val", "src/core_usbmux.ben", 66);
  BEN_TRACE_LINE(67);
  auto needle = (ben::String("<key>") + ben::to_str(key) + ben::String("</key>"));
  BEN_TRACE_LINE(68);
  if ((!ben::contains_any(seg, needle))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(70);
  auto parts = ben::str_split(seg, needle);
  BEN_TRACE_LINE(71);
  if ((__ben_field_or_len(parts) < static_cast<int64_t>(2LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(73);
  auto open_t = (ben::String("<") + ben::to_str(tag) + ben::String(">"));
  BEN_TRACE_LINE(74);
  auto close_t = (ben::String("</") + ben::to_str(tag) + ben::String(">"));
  BEN_TRACE_LINE(75);
  auto s1 = ben::str_split(ben::get_idx<1>(parts), open_t);
  BEN_TRACE_LINE(76);
  if ((__ben_field_or_len(s1) < static_cast<int64_t>(2LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(78);
  auto s2 = ben::str_split(ben::get_idx<1>(s1), close_t);
  BEN_TRACE_LINE(79);
  if ((__ben_field_or_len(s2) < static_cast<int64_t>(1LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(81);
  return ben::get_idx<0>(s2).trim();
}

ben::Array<AttachedDevice> core_usbmux__usbmux_list_devices() {
  BEN_TRACE_FN("core_usbmux__usbmux_list_devices", "src/core_usbmux.ben", 83);
  BEN_TRACE_LINE(84);
  auto xml = core_usbmux__usbmux_request_list_xml(core_usbmux__usbmux_socket_path());
  BEN_TRACE_LINE(85);
  ben::Array<AttachedDevice> out;
  BEN_TRACE_LINE(86);
  if (xml.empty()) {
    return out;
  }
  BEN_TRACE_LINE(89);
  auto parts = ben::str_split(xml, ben::String("<key>SerialNumber</key>"));
  BEN_TRACE_LINE(90);
  int64_t i = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(91);
  while ((i < __ben_field_or_len(parts))) {
    auto seg = parts[i];
    auto s1 = ben::str_split(seg, ben::String("<string>"));
    if ((__ben_field_or_len(s1) >= static_cast<int64_t>(2LL))) {
      auto s2 = ben::str_split(ben::get_idx<1>(s1), ben::String("</string>"));
      if ((__ben_field_or_len(s2) >= static_cast<int64_t>(1LL))) {
        auto udid = ben::get_idx<0>(s2).trim();
        if ((!udid.empty())) {
          auto via_usb = (ben::contains_any(parts[(i - static_cast<int64_t>(1LL))], ben::String("<string>USB</string>")) || ben::contains_any(seg, ben::String("<string>USB</string>")));
          out.push_back(AttachedDevice{udid, via_usb});
        }
      }
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(102);
  return out;
}

int64_t core_usbmux__usbmux_open_listen(const ben::String& sock_path) {
  BEN_TRACE_FN("core_usbmux__usbmux_open_listen", "src/core_usbmux.ben", 104);
  BEN_TRACE_LINE(105);
  auto fd = net__unix_connect(sock_path, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(106);
  if ((fd < static_cast<int64_t>(0LL))) {
    return (-static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(108);
  auto body = ben::String("<?xml version=\"1.0\" encoding=\"UTF-8\"?><!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\"><plist version=\"1.0\"><dict><key>MessageType</key><string>Listen</string><key>ClientVersionString</key><string>graft-ben</string><key>ProgName</key><string>graft-ben</string><key>kLibUSBMuxVersion</key><integer>3</integer></dict></plist>");
  BEN_TRACE_LINE(111);
  if ((!core_usbmux__usbmux_send_plist(fd, body))) {
    net__unix_close(fd);
    return (-static_cast<int64_t>(1LL));
  }
  BEN_TRACE_LINE(114);
  return fd;
}

UsbmuxEvent core_usbmux__usbmux_parse_event(const ben::String& xml) {
  BEN_TRACE_FN("core_usbmux__usbmux_parse_event", "src/core_usbmux.ben", 116);
  BEN_TRACE_LINE(117);
  auto mtype = core_usbmux___extract_tag_val(xml, ben::String("MessageType"), ben::String("string"));
  BEN_TRACE_LINE(118);
  auto dev_id = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(core_usbmux___extract_tag_val(xml, ben::String("DeviceID"), ben::String("integer")))), static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(119);
  if ((mtype == ben::String("Attached"))) {
    auto udid = core_usbmux___extract_tag_val(xml, ben::String("SerialNumber"), ben::String("string"));
    auto conn = core_usbmux___extract_tag_val(xml, ben::String("ConnectionType"), ben::String("string"));
    return UsbmuxEvent{ben::String("attached"), dev_id, ben::move(udid), (conn == ben::String("USB"))};
  }
  BEN_TRACE_LINE(123);
  if ((mtype == ben::String("Detached"))) {
    return UsbmuxEvent{ben::String("detached"), ben::move(dev_id), ben::String(""), false};
  }
  BEN_TRACE_LINE(125);
  return UsbmuxEvent{ben::String("other"), static_cast<int64_t>(0LL), ben::String(""), false};
}

