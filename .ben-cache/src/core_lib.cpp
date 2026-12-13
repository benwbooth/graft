#include "ben_common.hpp"

int64_t core_lib__SIGNING_DAYS() {
  BEN_TRACE_FN("core_lib__SIGNING_DAYS", "src/core_lib.ben", 12);
  BEN_TRACE_LINE(12);
  return static_cast<int64_t>(7LL);
}

int64_t core_lib__now_secs() {
  BEN_TRACE_FN("core_lib__now_secs", "src/core_lib.ben", 69);
  BEN_TRACE_LINE(70);
  return ben::time_unix_secs();
}

ben::String core_lib___home_dir() {
  BEN_TRACE_FN("core_lib___home_dir", "src/core_lib.ben", 72);
  BEN_TRACE_LINE(73);
  return ben::or_else(ben::env_get(ben::String("HOME")), ben::String("/tmp"));
}

ben::String core_lib__graft_config_dir() {
  BEN_TRACE_FN("core_lib__graft_config_dir", "src/core_lib.ben", 75);
  BEN_TRACE_LINE(76);
  auto gd = ben::or_else(ben::env_get(ben::String("GRAFT_CONFIG_DIR")), ben::String(""));
  BEN_TRACE_LINE(77);
  if ((!gd.empty())) {
    return gd;
  }
  BEN_TRACE_LINE(79);
  auto xdg = ben::or_else(ben::env_get(ben::String("XDG_CONFIG_HOME")), ben::String(""));
  BEN_TRACE_LINE(80);
  if ((!xdg.empty())) {
    return path_join(xdg, ben::String("graft"));
  }
  BEN_TRACE_LINE(82);
  return path_join(path_join(core_lib___home_dir(), ben::String(".config")), ben::String("graft"));
}

ben::String core_lib__graft_state_dir() {
  BEN_TRACE_FN("core_lib__graft_state_dir", "src/core_lib.ben", 84);
  BEN_TRACE_LINE(85);
  auto gd = ben::or_else(ben::env_get(ben::String("GRAFT_STATE_DIR")), ben::String(""));
  BEN_TRACE_LINE(86);
  if ((!gd.empty())) {
    return gd;
  }
  BEN_TRACE_LINE(88);
  auto xdg = ben::or_else(ben::env_get(ben::String("XDG_STATE_HOME")), ben::String(""));
  BEN_TRACE_LINE(89);
  if ((!xdg.empty())) {
    return path_join(xdg, ben::String("graft"));
  }
  BEN_TRACE_LINE(91);
  return path_join(path_join(core_lib___home_dir(), ben::String(".local/state")), ben::String("graft"));
}

ben::String core_lib__short_path(const ben::String& p) {
  BEN_TRACE_FN("core_lib__short_path", "src/core_lib.ben", 93);
  BEN_TRACE_LINE(94);
  auto hm = core_lib___home_dir();
  BEN_TRACE_LINE(95);
  if (((!hm.empty()) && ben::str_starts_with(p, (ben::to_str(hm) + ben::String("/"))))) {
    return (ben::String("~/") + ben::to_str(ben::ben_slice(p, (__ben_field_or_len(hm) + static_cast<int64_t>(1LL)), static_cast<int64_t>(p.size()))));
  }
  BEN_TRACE_LINE(97);
  return p;
}

bool core_lib___is_ws(int64_t b) {
  BEN_TRACE_FN("core_lib___is_ws", "src/core_lib.ben", 101);
  BEN_TRACE_LINE(102);
  return ((((b == static_cast<int64_t>(32LL)) || (b == static_cast<int64_t>(9LL))) || (b == static_cast<int64_t>(10LL))) || (b == static_cast<int64_t>(13LL)));
}

int64_t core_lib___skip_ws(const ben::String& raw, int64_t start) {
  BEN_TRACE_FN("core_lib___skip_ws", "src/core_lib.ben", 104);
  BEN_TRACE_LINE(105);
  auto n = __ben_field_or_len(raw);
  BEN_TRACE_LINE(106);
  auto i = start;
  BEN_TRACE_LINE(107);
  while (((i < n) && core_lib___is_ws(ben::str_byte_at(raw, i)))) {
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(109);
  return i;
}

int64_t core_lib___scan_json_string(const ben::String& raw, int64_t start) {
  BEN_TRACE_FN("core_lib___scan_json_string", "src/core_lib.ben", 111);
  BEN_TRACE_LINE(113);
  auto n = __ben_field_or_len(raw);
  BEN_TRACE_LINE(114);
  auto i = (start + static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(115);
  while ((i < n)) {
    auto b = ben::str_byte_at(raw, i);
    if ((b == static_cast<int64_t>(92LL))) {
      i += static_cast<int64_t>(2LL);
      continue;
    }
    if ((b == static_cast<int64_t>(34LL))) {
      return (i + static_cast<int64_t>(1LL));
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(123);
  return n;
}

ben::String core_lib___unescape_json_string(const ben::String& quoted) {
  BEN_TRACE_FN("core_lib___unescape_json_string", "src/core_lib.ben", 125);
  BEN_TRACE_LINE(126);
  if ((__ben_field_or_len(quoted) < static_cast<int64_t>(2LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(128);
  auto n = (__ben_field_or_len(quoted) - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(129);
  auto out = ben::String("");
  BEN_TRACE_LINE(130);
  int64_t i = static_cast<int64_t>(1LL);
  BEN_TRACE_LINE(131);
  while ((i < n)) {
    auto b = ben::str_byte_at(quoted, i);
    if (((b == static_cast<int64_t>(92LL)) && ((i + static_cast<int64_t>(1LL)) < n))) {
      i += static_cast<int64_t>(1LL);
      auto c = ben::str_byte_at(quoted, i);
      if ((c == static_cast<int64_t>(110LL))) {
        out += ben::String("\n");
      } else {
        if ((c == static_cast<int64_t>(114LL))) {
          out += ben::String("\r");
        } else {
          if ((c == static_cast<int64_t>(116LL))) {
            out += ben::String("\t");
          } else {
            out += ben::str_from_byte(c);
          }
        }
      }
    } else {
      out += ben::str_from_byte(b);
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(147);
  return out;
}

int64_t core_lib___scan_json_value(const ben::String& raw, int64_t start) {
  BEN_TRACE_FN("core_lib___scan_json_value", "src/core_lib.ben", 149);
  BEN_TRACE_LINE(150);
  auto n = __ben_field_or_len(raw);
  BEN_TRACE_LINE(151);
  if ((start >= n)) {
    return start;
  }
  BEN_TRACE_LINE(153);
  auto b = ben::str_byte_at(raw, start);
  BEN_TRACE_LINE(154);
  if ((b == static_cast<int64_t>(34LL))) {
    return core_lib___scan_json_string(raw, start);
  }
  BEN_TRACE_LINE(156);
  if (((b == static_cast<int64_t>(123LL)) || (b == static_cast<int64_t>(91LL)))) {
    int64_t depth = static_cast<int64_t>(1LL);
    auto i = (start + static_cast<int64_t>(1LL));
    while (((i < n) && (depth > static_cast<int64_t>(0LL)))) {
      auto c = ben::str_byte_at(raw, i);
      if ((c == static_cast<int64_t>(34LL))) {
        i = core_lib___scan_json_string(raw, i);
        continue;
      }
      if (((c == static_cast<int64_t>(123LL)) || (c == static_cast<int64_t>(91LL)))) {
        depth += static_cast<int64_t>(1LL);
      } else {
        if (((c == static_cast<int64_t>(125LL)) || (c == static_cast<int64_t>(93LL)))) {
          depth -= static_cast<int64_t>(1LL);
        }
      }
      i += static_cast<int64_t>(1LL);
    }
    return i;
  }
  BEN_TRACE_LINE(170);
  auto i = start;
  BEN_TRACE_LINE(171);
  while ((i < n)) {
    auto c = ben::str_byte_at(raw, i);
    if (((((c == static_cast<int64_t>(44LL)) || (c == static_cast<int64_t>(125LL))) || (c == static_cast<int64_t>(93LL))) || core_lib___is_ws(c))) {
      break;
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(176);
  return i;
}

ben::Array<ben::Array<ben::String>> core_lib__json_object_entries(const ben::String& obj_raw) {
  BEN_TRACE_FN("core_lib__json_object_entries", "src/core_lib.ben", 178);
  BEN_TRACE_LINE(179);
  ben::Array<ben::Array<ben::String>> entries;
  BEN_TRACE_LINE(180);
  auto t = obj_raw.trim();
  BEN_TRACE_LINE(181);
  if (((__ben_field_or_len(t) < static_cast<int64_t>(2LL)) || (ben::str_byte_at(t, static_cast<int64_t>(0LL)) != static_cast<int64_t>(123LL)))) {
    return entries;
  }
  BEN_TRACE_LINE(183);
  auto n = __ben_field_or_len(t);
  BEN_TRACE_LINE(184);
  auto i = core_lib___skip_ws(t, static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(185);
  while ((i < n)) {
    i = core_lib___skip_ws(t, i);
    if (((i >= n) || (ben::str_byte_at(t, i) == static_cast<int64_t>(125LL)))) {
      break;
    }
    if ((ben::str_byte_at(t, i) == static_cast<int64_t>(44LL))) {
      i += static_cast<int64_t>(1LL);
      continue;
    }
    if ((ben::str_byte_at(t, i) != static_cast<int64_t>(34LL))) {
      break;
    }
    auto k_end = core_lib___scan_json_string(t, i);
    auto key = core_lib___unescape_json_string(ben::ben_slice(t, i, k_end));
    i = core_lib___skip_ws(t, k_end);
    if (((i >= n) || (ben::str_byte_at(t, i) != static_cast<int64_t>(58LL)))) {
      break;
    }
    i = core_lib___skip_ws(t, (i + static_cast<int64_t>(1LL)));
    auto v_end = core_lib___scan_json_value(t, i);
    auto val = ben::ben_slice(t, i, v_end);
    entries.push_back(ben::make_arr_or_tup(key, val));
    i = v_end;
  }
  BEN_TRACE_LINE(204);
  return entries;
}

ben::Array<ben::String> core_lib__json_array_strings(const ben::String& arr_raw) {
  BEN_TRACE_FN("core_lib__json_array_strings", "src/core_lib.ben", 206);
  BEN_TRACE_LINE(207);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(208);
  auto t = arr_raw.trim();
  BEN_TRACE_LINE(209);
  if (((__ben_field_or_len(t) < static_cast<int64_t>(2LL)) || (ben::str_byte_at(t, static_cast<int64_t>(0LL)) != static_cast<int64_t>(91LL)))) {
    return out;
  }
  BEN_TRACE_LINE(211);
  auto n = __ben_field_or_len(t);
  BEN_TRACE_LINE(212);
  auto i = core_lib___skip_ws(t, static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(213);
  while ((i < n)) {
    i = core_lib___skip_ws(t, i);
    if (((i >= n) || (ben::str_byte_at(t, i) == static_cast<int64_t>(93LL)))) {
      break;
    }
    if ((ben::str_byte_at(t, i) == static_cast<int64_t>(44LL))) {
      i += static_cast<int64_t>(1LL);
      continue;
    }
    if ((ben::str_byte_at(t, i) == static_cast<int64_t>(34LL))) {
      auto v_end = core_lib___scan_json_string(t, i);
      out.push_back(core_lib___unescape_json_string(ben::ben_slice(t, i, v_end)));
      i = v_end;
    } else {
      auto v_end = core_lib___scan_json_value(t, i);
      i = v_end;
    }
  }
  BEN_TRACE_LINE(227);
  return out;
}

ben::String core_lib___entry_lookup(const ben::Array<ben::Array<ben::String>>& entries, const ben::String& key) {
  BEN_TRACE_FN("core_lib___entry_lookup", "src/core_lib.ben", 229);
  BEN_TRACE_LINE(230);
  { auto __ben_iter = entries;
  for (const auto& e : __ben_iter) {
    if (((__ben_field_or_len(e) >= static_cast<int64_t>(2LL)) && (ben::get_idx<0>(e) == key))) {
      return ben::get_idx<1>(e);
    }
  } }
  BEN_TRACE_LINE(233);
  return ben::String("");
}

bool core_lib___entry_has(const ben::Array<ben::Array<ben::String>>& entries, const ben::String& key) {
  BEN_TRACE_FN("core_lib___entry_has", "src/core_lib.ben", 235);
  BEN_TRACE_LINE(236);
  { auto __ben_iter = entries;
  for (const auto& e : __ben_iter) {
    if (((__ben_field_or_len(e) >= static_cast<int64_t>(2LL)) && (ben::get_idx<0>(e) == key))) {
      return true;
    }
  } }
  BEN_TRACE_LINE(239);
  return false;
}

ben::String core_lib___val_as_str(const ben::String& raw_val, const ben::String& def_val) {
  BEN_TRACE_FN("core_lib___val_as_str", "src/core_lib.ben", 241);
  BEN_TRACE_LINE(242);
  auto t = raw_val.trim();
  BEN_TRACE_LINE(243);
  if (((__ben_field_or_len(t) >= static_cast<int64_t>(2LL)) && (ben::str_byte_at(t, static_cast<int64_t>(0LL)) == static_cast<int64_t>(34LL)))) {
    return core_lib___unescape_json_string(t);
  }
  BEN_TRACE_LINE(245);
  return def_val;
}

int64_t core_lib___val_as_i64(const ben::String& raw_val, int64_t def_val) {
  BEN_TRACE_FN("core_lib___val_as_i64", "src/core_lib.ben", 247);
  BEN_TRACE_LINE(248);
  auto t = raw_val.trim();
  BEN_TRACE_LINE(249);
  if (t.empty()) {
    return def_val;
  }
  BEN_TRACE_LINE(251);
  return ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(t)), def_val);
}

bool core_lib___val_as_bool(const ben::String& raw_val, bool def_val) {
  BEN_TRACE_FN("core_lib___val_as_bool", "src/core_lib.ben", 253);
  BEN_TRACE_LINE(254);
  auto t = raw_val.trim();
  BEN_TRACE_LINE(255);
  if ((t == ben::String("true"))) {
    return true;
  }
  BEN_TRACE_LINE(257);
  if ((t == ben::String("false"))) {
    return false;
  }
  BEN_TRACE_LINE(259);
  return def_val;
}

ben::String core_lib___capitalize_ascii(const ben::String& s) {
  BEN_TRACE_FN("core_lib___capitalize_ascii", "src/core_lib.ben", 263);
  BEN_TRACE_LINE(264);
  if (s.empty()) {
    return s;
  }
  BEN_TRACE_LINE(266);
  auto b0 = ben::str_byte_at(s, static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(267);
  if (((b0 >= static_cast<int64_t>(97LL)) && (b0 <= static_cast<int64_t>(122LL)))) {
    return (ben::to_str(ben::str_from_byte((b0 - static_cast<int64_t>(32LL)))) + ben::to_str(ben::ben_slice(s, static_cast<int64_t>(1LL), static_cast<int64_t>(s.size()))));
  }
  BEN_TRACE_LINE(269);
  return s;
}

ben::String core_lib__app_name_from_path(const ben::String& p) {
  BEN_TRACE_FN("core_lib__app_name_from_path", "src/core_lib.ben", 271);
  BEN_TRACE_LINE(272);
  auto plist = path_join(p, ben::String("Info.plist"));
  BEN_TRACE_LINE(273);
  if (fs__path_exists(plist)) {
    auto raw = ben::or_else(fs__read_text(plist), ben::String(""));
    auto needle = ben::String("<key>CFBundleDisplayName</key>");
    if (ben::contains_any(raw, needle)) {
      auto parts = ben::str_split(raw, needle);
      if ((__ben_field_or_len(parts) >= static_cast<int64_t>(2LL))) {
        auto s1 = ben::str_split(ben::get_idx<1>(parts), ben::String("<string>"));
        if ((__ben_field_or_len(s1) >= static_cast<int64_t>(2LL))) {
          auto s2 = ben::str_split(ben::get_idx<1>(s1), ben::String("</string>"));
          if ((__ben_field_or_len(s2) >= static_cast<int64_t>(1LL))) {
            auto nm = ben::get_idx<0>(s2).trim();
            if ((!nm.empty())) {
              return nm;
            }
          }
        }
      }
    }
  }
  BEN_TRACE_LINE(286);
  auto parts = ben::str_split(p, ben::String("/"));
  BEN_TRACE_LINE(287);
  auto base = ben::String("");
  BEN_TRACE_LINE(288);
  auto i = (__ben_field_or_len(parts) - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(289);
  while ((i >= static_cast<int64_t>(0LL))) {
    if ((!parts[i].empty())) {
      base = parts[i];
      break;
    }
    i -= static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(294);
  if (((base == ben::String("ios")) && (__ben_field_or_len(parts) >= static_cast<int64_t>(2LL)))) {
    auto j = (__ben_field_or_len(parts) - static_cast<int64_t>(2LL));
    while ((j >= static_cast<int64_t>(0LL))) {
      if (((!parts[j].empty()) && (parts[j] != ben::String("ios")))) {
        base = parts[j];
        break;
      }
      j -= static_cast<int64_t>(1LL);
    }
  }
  BEN_TRACE_LINE(301);
  if (base.empty()) {
    return ben::String("the app");
  }
  BEN_TRACE_LINE(303);
  return core_lib___capitalize_ascii(base);
}

ben::String core_lib__fmt_date(int64_t ts) {
  BEN_TRACE_FN("core_lib__fmt_date", "src/core_lib.ben", 305);
  BEN_TRACE_LINE(306);
  if ((ts <= static_cast<int64_t>(0LL))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(308);
  auto out = ben::to_str(ts);
  BEN_TRACE_LINE(309);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_localtime_r = ben::ffi_dlsym(h, ben::String("localtime_r"));
    auto fn_strftime = ben::ffi_dlsym(h, ben::String("strftime"));
    if (((fn_localtime_r != static_cast<int64_t>(0LL)) && (fn_strftime != static_cast<int64_t>(0LL)))) {
      auto tbox = ben::ffi_alloc(static_cast<int64_t>(8LL));
      auto tm_buf = ben::ffi_alloc(static_cast<int64_t>(128LL));
      auto str_buf = ben::ffi_alloc(static_cast<int64_t>(64LL));
      ben::ffi_write_i64(tbox, static_cast<int64_t>(0LL), ts);
      auto tm_ptr = ben::ffi_call2(fn_localtime_r, tbox, tm_buf);
      if ((tm_ptr != static_cast<int64_t>(0LL))) {
        auto n = ben::ffi_call4(fn_strftime, str_buf, static_cast<int64_t>(64LL), ben::ffi_cstr(ben::String("%a %b %e, %l:%M %p")), tm_ptr);
        if ((n > static_cast<int64_t>(0LL))) {
          auto raw = ben::ffi_read_cstr(str_buf);
          out = string__replace(raw.trim(), ben::make_arr_or_tup(ben::String("  "), ben::String(" ")));
        }
      }
      ben::ffi_free(str_buf);
      ben::ffi_free(tm_buf);
      ben::ffi_free(tbox);
    }
  }
  BEN_TRACE_LINE(327);
  return out;
}

ben::String core_lib__relative_time(int64_t t, int64_t now_t) {
  BEN_TRACE_FN("core_lib__relative_time", "src/core_lib.ben", 329);
  BEN_TRACE_LINE(330);
  auto d = (t - now_t);
  BEN_TRACE_LINE(331);
  auto a = d;
  BEN_TRACE_LINE(332);
  if ((a < static_cast<int64_t>(0LL))) {
    a = (static_cast<int64_t>(0LL) - a);
  }
  BEN_TRACE_LINE(334);
  int64_t n = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(335);
  auto unit = ben::String("");
  BEN_TRACE_LINE(336);
  if ((a >= (static_cast<int64_t>(2LL) * static_cast<int64_t>(86400LL)))) {
    n = (a / static_cast<int64_t>(86400LL));
    unit = ben::String("day");
  } else {
    if ((a >= (static_cast<int64_t>(2LL) * static_cast<int64_t>(3600LL)))) {
      n = (a / static_cast<int64_t>(3600LL));
      unit = ben::String("hour");
    } else {
      if ((a >= static_cast<int64_t>(120LL))) {
        n = (a / static_cast<int64_t>(60LL));
        unit = ben::String("minute");
      }
    }
  }
  BEN_TRACE_LINE(345);
  if (unit.empty()) {
    return ben::String("now");
  }
  BEN_TRACE_LINE(347);
  auto s = ben::String("s");
  BEN_TRACE_LINE(348);
  if ((n == static_cast<int64_t>(1LL))) {
    s = ben::String("");
  }
  BEN_TRACE_LINE(350);
  if ((d > static_cast<int64_t>(0LL))) {
    return (ben::String("in ") + ben::to_str(n) + ben::String(" ") + ben::to_str(unit) + ben::to_str(s));
  }
  BEN_TRACE_LINE(352);
  return (ben::to_str(n) + ben::String(" ") + ben::to_str(unit) + ben::to_str(s) + ben::String(" ago"));
}

ben::String core_lib__and_list(const ben::Array<ben::String>& names) {
  BEN_TRACE_FN("core_lib__and_list", "src/core_lib.ben", 354);
  BEN_TRACE_LINE(355);
  if (names.empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(357);
  if ((__ben_field_or_len(names) == static_cast<int64_t>(1LL))) {
    return ben::get_idx<0>(names);
  }
  BEN_TRACE_LINE(359);
  ben::Array<ben::String> head;
  BEN_TRACE_LINE(360);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(361);
  while ((i < (__ben_field_or_len(names) - static_cast<int64_t>(1LL)))) {
    head.push_back(names[i]);
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(364);
  return (ben::to_str(string__join(head, ben::String(", "))) + ben::String(" and ") + ben::to_str(names[(-static_cast<int64_t>(1LL))]));
}

ben::Array<ben::String> core_lib___dedup_nonempty(const ben::Array<ben::String>& xs) {
  BEN_TRACE_FN("core_lib___dedup_nonempty", "src/core_lib.ben", 368);
  BEN_TRACE_LINE(369);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(370);
  { auto __ben_iter = xs;
  for (const auto& x : __ben_iter) {
    auto t = x.trim();
    if (t.empty()) {
      continue;
    }
    auto seen = false;
    { auto __ben_iter = out;
    for (const auto& e : __ben_iter) {
      if ((e == t)) {
        seen = true;
        break;
      }
    } }
    if ((!seen)) {
      out.push_back(t);
    }
  } }
  BEN_TRACE_LINE(381);
  return out;
}

bool core_lib___str_in(const ben::Array<ben::String>& xs, const ben::String& target) {
  BEN_TRACE_FN("core_lib___str_in", "src/core_lib.ben", 383);
  BEN_TRACE_LINE(384);
  { auto __ben_iter = xs;
  for (const auto& x : __ben_iter) {
    if ((x == target)) {
      return true;
    }
  } }
  BEN_TRACE_LINE(387);
  return false;
}

GraftConfig core_lib__load_graft_config() {
  BEN_TRACE_FN("core_lib__load_graft_config", "src/core_lib.ben", 389);
  BEN_TRACE_LINE(390);
  auto cfg_path = path_join(core_lib__graft_config_dir(), ben::String("config.json"));
  BEN_TRACE_LINE(391);
  auto raw = ben::or_else(fs__read_text(cfg_path), ben::String("{}"));
  BEN_TRACE_LINE(392);
  auto entries = core_lib__json_object_entries(raw);
  BEN_TRACE_LINE(393);
  ben::Array<ben::String> projects;
  BEN_TRACE_LINE(394);
  if (core_lib___entry_has(entries, ben::String("projects"))) {
    projects = core_lib___dedup_nonempty(core_lib__json_array_strings(core_lib___entry_lookup(entries, ben::String("projects"))));
  } else {
    if (core_lib___entry_has(entries, ben::String("project"))) {
      auto p1 = core_lib___val_as_str(core_lib___entry_lookup(entries, ben::String("project")), ben::String(""));
      if ((!p1.empty())) {
        projects = [&]() { auto _v0 = ben::move(p1); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
      }
    } else {
      projects = [&]() { auto _v0 = path_join(core_lib___home_dir(), ben::String("src/acorn")); ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
    }
  }
  BEN_TRACE_LINE(403);
  auto raw_dis = core_lib___dedup_nonempty(core_lib__json_array_strings(core_lib___entry_lookup(entries, ben::String("disabled"))));
  BEN_TRACE_LINE(404);
  ben::Array<ben::String> disabled;
  BEN_TRACE_LINE(405);
  { auto __ben_iter = raw_dis;
  for (const auto& d : __ben_iter) {
    if (core_lib___str_in(projects, d)) {
      disabled.push_back(d);
    }
  } }
  BEN_TRACE_LINE(409);
  ben::Array<OnlyOnRule> only_on;
  BEN_TRACE_LINE(410);
  auto oo_raw = core_lib___entry_lookup(entries, ben::String("onlyOn"));
  BEN_TRACE_LINE(411);
  if ((!oo_raw.empty())) {
    { auto __ben_iter = core_lib__json_object_entries(oo_raw);
    for (const auto& oe : __ben_iter) {
      if ((__ben_field_or_len(oe) >= static_cast<int64_t>(2LL))) {
        only_on.push_back(OnlyOnRule{ben::get_idx<0>(oe), core_lib___dedup_nonempty(core_lib__json_array_strings(ben::get_idx<1>(oe)))});
      }
    } }
  }
  BEN_TRACE_LINE(416);
  auto cfg_mode = core_lib___val_as_str(core_lib___entry_lookup(entries, ben::String("configuration")), ben::String("release"));
  BEN_TRACE_LINE(417);
  if (((cfg_mode != ben::String("debug")) && (cfg_mode != ben::String("release")))) {
    cfg_mode = ben::String("release");
  }
  BEN_TRACE_LINE(420);
  return GraftConfig{ben::move(projects), ben::move(disabled), core_lib___val_as_i64(core_lib___entry_lookup(entries, ben::String("refreshAfterHours")), static_cast<int64_t>(20LL)), ben::move(cfg_mode), core_lib___val_as_bool(core_lib___entry_lookup(entries, ben::String("automatic")), true), core_lib___val_as_i64(core_lib___entry_lookup(entries, ben::String("remindHours")), static_cast<int64_t>(36LL)), core_lib___val_as_bool(core_lib___entry_lookup(entries, ben::String("wifi")), true), core_lib___val_as_bool(core_lib___entry_lookup(entries, ben::String("webclips")), true), core_lib___val_as_str(core_lib___entry_lookup(entries, ben::String("webclipFolder")), ben::String("Web Apps")), ben::move(only_on)};
}

ben::String core_lib___json_str_array(const ben::Array<ben::String>& xs) {
  BEN_TRACE_FN("core_lib___json_str_array", "src/core_lib.ben", 433);
  BEN_TRACE_LINE(434);
  ben::Array<ben::String> q;
  BEN_TRACE_LINE(435);
  { auto __ben_iter = xs;
  for (const auto& x : __ben_iter) {
    q.push_back(json__quote(x));
  } }
  BEN_TRACE_LINE(437);
  return (ben::String("[") + ben::to_str(string__join(q, ben::String(", "))) + ben::String("]"));
}

bool core_lib__save_graft_config(const GraftConfig& cfg) {
  BEN_TRACE_FN("core_lib__save_graft_config", "src/core_lib.ben", 439);
  BEN_TRACE_LINE(440);
  auto cdir = core_lib__graft_config_dir();
  BEN_TRACE_LINE(441);
  (void)(fs__mkdir_p(cdir));
  BEN_TRACE_LINE(442);
  ben::Array<ben::String> oo_items;
  BEN_TRACE_LINE(443);
  { auto __ben_iter = cfg.only_on;
  for (const auto& rule : __ben_iter) {
    oo_items.push_back((ben::to_str(json__quote(rule.project)) + ben::String(": ") + ben::to_str(core_lib___json_str_array(rule.udids))));
  } }
  BEN_TRACE_LINE(445);
  auto oo_json = (ben::String("{") + ben::to_str(string__join(oo_items, ben::String(", "))) + ben::String("}"));
  BEN_TRACE_LINE(446);
  auto body = (ben::String("{\n  \"projects\": ") + ben::to_str(core_lib___json_str_array(cfg.projects)) + ben::String(",\n  \"disabled\": ") + ben::to_str(core_lib___json_str_array(cfg.disabled)) + ben::String(",\n  \"refreshAfterHours\": ") + ben::to_str(cfg.refresh_after_hours) + ben::String(",\n  \"configuration\": ") + ben::to_str(json__quote(cfg.configuration)) + ben::String(",\n  \"automatic\": ") + ben::to_str(cfg.automatic) + ben::String(",\n  \"remindHours\": ") + ben::to_str(cfg.remind_hours) + ben::String(",\n  \"wifi\": ") + ben::to_str(cfg.wifi) + ben::String(",\n  \"webclips\": ") + ben::to_str(cfg.webclips) + ben::String(",\n  \"webclipFolder\": ") + ben::to_str(json__quote(cfg.webclip_folder)) + ben::String(",\n  \"onlyOn\": ") + ben::to_str(oo_json) + ben::String("\n}"));
  BEN_TRACE_LINE(460);
  auto target = path_join(cdir, ben::String("config.json"));
  BEN_TRACE_LINE(461);
  auto tmp = path_join(cdir, ben::String("config.json.tmp"));
  BEN_TRACE_LINE(462);
  auto w = fs__write_text(tmp, body);
  BEN_TRACE_LINE(463);
  if ((!static_cast<bool>(w))) {
    return false;
  }
  BEN_TRACE_LINE(465);
  auto m = fs__move_path(tmp, target);
  BEN_TRACE_LINE(466);
  return (!(!static_cast<bool>(m)));
}

bool core_lib__config_enabled(const GraftConfig& cfg, const ben::String& project) {
  BEN_TRACE_FN("core_lib__config_enabled", "src/core_lib.ben", 468);
  BEN_TRACE_LINE(469);
  return (!core_lib___str_in(cfg.disabled, project));
}

ben::Array<ben::String> core_lib__project_only_on(const ben::String& project) {
  BEN_TRACE_FN("core_lib__project_only_on", "src/core_lib.ben", 471);
  BEN_TRACE_LINE(472);
  auto p = path_join(project, ben::String(".graft-only-on"));
  BEN_TRACE_LINE(473);
  if ((!fs__path_exists(p))) {
    return {};
  }
  BEN_TRACE_LINE(475);
  auto raw = ben::or_else(fs__read_text(p), ben::String(""));
  BEN_TRACE_LINE(476);
  ben::Array<ben::String> out;
  BEN_TRACE_LINE(477);
  { auto __ben_iter = ben::RsValue::field_or_lines(raw);
  for (const auto& ln : __ben_iter) {
    auto t = ben::get_idx<0>(ben::str_split(ln, ben::String("#"))).trim();
    if ((!t.empty())) {
      out.push_back(t);
    }
  } }
  BEN_TRACE_LINE(481);
  return out;
}

bool core_lib__has_project_only_on(const ben::String& project) {
  BEN_TRACE_FN("core_lib__has_project_only_on", "src/core_lib.ben", 483);
  BEN_TRACE_LINE(484);
  return fs__path_exists(path_join(project, ben::String(".graft-only-on")));
}

bool core_lib__config_allowed_on(const GraftConfig& cfg, const ben::String& project, const ben::String& udid) {
  BEN_TRACE_FN("core_lib__config_allowed_on", "src/core_lib.ben", 486);
  BEN_TRACE_LINE(487);
  auto cfg_ok = true;
  BEN_TRACE_LINE(488);
  { auto __ben_iter = cfg.only_on;
  for (const auto& rule : __ben_iter) {
    if ((rule.project == project)) {
      cfg_ok = core_lib___str_in(rule.udids, udid);
      break;
    }
  } }
  BEN_TRACE_LINE(492);
  if ((!cfg_ok)) {
    return false;
  }
  BEN_TRACE_LINE(494);
  if (core_lib__has_project_only_on(project)) {
    return core_lib___str_in(core_lib__project_only_on(project), udid);
  }
  BEN_TRACE_LINE(496);
  return true;
}

bool core_lib__config_wanted(const GraftConfig& cfg, const ben::String& project, const Phone& ph) {
  BEN_TRACE_FN("core_lib__config_wanted", "src/core_lib.ben", 498);
  BEN_TRACE_LINE(499);
  return ((core_lib__config_enabled(cfg, project) && core_lib__config_allowed_on(cfg, project, ph.udid)) && (!core_lib___str_in(ph.off, project)));
}

AppInstall core_lib___build_app_install(const ben::String& proj, const ben::String& app_obj, const GraftConfig& cfg, const ben::String& ph_name, const ben::String& ph_udid, const ben::Array<ben::String>& ph_off, int64_t now_t) {
  BEN_TRACE_FN("core_lib___build_app_install", "src/core_lib.ben", 503);
  BEN_TRACE_LINE(504);
  auto app_name = core_lib__app_name_from_path(proj);
  BEN_TRACE_LINE(505);
  auto entries = core_lib__json_object_entries(app_obj);
  BEN_TRACE_LINE(506);
  auto installed_at = core_lib___val_as_i64(core_lib___entry_lookup(entries, ben::String("installedAt")), static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(507);
  auto installed_build = core_lib___val_as_str(core_lib___entry_lookup(entries, ben::String("installedBuild")), ben::String(""));
  BEN_TRACE_LINE(508);
  auto last_attempt = core_lib___val_as_i64(core_lib___entry_lookup(entries, ben::String("lastAttempt")), static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(509);
  auto last_attempt_build = core_lib___val_as_str(core_lib___entry_lookup(entries, ben::String("lastAttemptBuild")), ben::String(""));
  BEN_TRACE_LINE(510);
  auto last_error = core_lib___val_as_str(core_lib___entry_lookup(entries, ben::String("lastError")), ben::String(""));
  BEN_TRACE_LINE(511);
  auto last_error_kind = core_lib___val_as_str(core_lib___entry_lookup(entries, ben::String("lastErrorKind")), ben::String(""));
  BEN_TRACE_LINE(512);
  auto reminded_at = core_lib___val_as_i64(core_lib___entry_lookup(entries, ben::String("remindedAt")), static_cast<int64_t>(0LL));
  BEN_TRACE_LINE(514);
  auto globally_enabled = core_lib__config_enabled(cfg, proj);
  BEN_TRACE_LINE(515);
  auto allowed = core_lib__config_allowed_on(cfg, proj, ph_udid);
  BEN_TRACE_LINE(516);
  auto phone_on = (!core_lib___str_in(ph_off, proj));
  BEN_TRACE_LINE(517);
  auto enabled = ((globally_enabled && allowed) && phone_on);
  BEN_TRACE_LINE(519);
  int64_t expires_at = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(520);
  int64_t hours_left = (-static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(521);
  auto expired = false;
  BEN_TRACE_LINE(522);
  int64_t pct_remaining = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(523);
  if ((installed_at > static_cast<int64_t>(0LL))) {
    expires_at = (installed_at + (core_lib__SIGNING_DAYS() * static_cast<int64_t>(86400LL)));
    auto diff = (expires_at - now_t);
    hours_left = (diff / static_cast<int64_t>(3600LL));
    expired = (expires_at <= now_t);
    auto pct = ((diff * static_cast<int64_t>(100LL)) / (core_lib__SIGNING_DAYS() * static_cast<int64_t>(86400LL)));
    if ((pct > static_cast<int64_t>(100LL))) {
      pct_remaining = static_cast<int64_t>(100LL);
    } else {
      if ((pct > static_cast<int64_t>(0LL))) {
        pct_remaining = ben::move(pct);
      }
    }
  }
  BEN_TRACE_LINE(534);
  auto status_line = ben::String("");
  BEN_TRACE_LINE(535);
  auto sub_line = ben::String("");
  BEN_TRACE_LINE(536);
  if ((!enabled)) {
    status_line = (ben::to_str(app_name) + ben::String(" is switched off"));
    if ((installed_at > static_cast<int64_t>(0LL))) {
      sub_line = (ben::String("Removed from ") + ben::to_str(ph_name) + ben::String(" when it's connected."));
    } else {
      if ((!globally_enabled)) {
        sub_line = (ben::String("Not on ") + ben::to_str(ph_name) + ben::String(". Switch it on in Settings to install it."));
      } else {
        sub_line = (ben::String("Switched off for ") + ben::to_str(ph_name) + ben::String("."));
      }
    }
  } else {
    if ((installed_at == static_cast<int64_t>(0LL))) {
      status_line = (ben::to_str(app_name) + ben::String(" isn't installed yet"));
      sub_line = ben::String("Plug it in to install.");
    } else {
      if (expired) {
        status_line = (ben::to_str(app_name) + ben::String(" expired ") + ben::to_str(core_lib__relative_time(expires_at, now_t)));
        sub_line = (ben::String("Plug it in to reinstall. installed ") + ben::to_str(core_lib__relative_time(installed_at, now_t)));
      } else {
        status_line = (ben::to_str(app_name) + ben::String(" works until ") + ben::to_str(core_lib__fmt_date(expires_at)));
        auto exp_rel = core_lib___capitalize_ascii(core_lib__relative_time(expires_at, now_t));
        auto inst_rel = core_lib__relative_time(installed_at, now_t);
        sub_line = (ben::to_str(exp_rel) + ben::String(" · installed ") + ben::to_str(inst_rel));
      }
    }
  }
  BEN_TRACE_LINE(556);
  return AppInstall{proj, ben::move(app_name), ben::move(enabled), ben::move(globally_enabled), ben::move(phone_on), ben::move(allowed), ben::move(installed_at), ben::move(installed_build), ben::move(last_attempt), ben::move(last_attempt_build), ben::move(last_error), ben::move(last_error_kind), ben::move(reminded_at), expires_at, pct_remaining, expired, hours_left, ben::move(status_line), ben::move(sub_line)};
}

ben::Array<ben::String> core_lib___listed_webclip_labels(const ben::Array<ben::String>& projects) {
  BEN_TRACE_FN("core_lib___listed_webclip_labels", "src/core_lib.ben", 578);
  BEN_TRACE_LINE(579);
  ben::Array<ben::String> labels;
  BEN_TRACE_LINE(580);
  { auto __ben_iter = projects;
  for (const auto& proj : __ben_iter) {
    auto p = path_join(proj, ben::String(".graft-webclips"));
    if (fs__path_exists(p)) {
      auto raw = ben::or_else(fs__read_text(p), ben::String(""));
      { auto __ben_iter = ben::str_split(raw, ben::String("\n"));
      for (const auto& raw_line : __ben_iter) {
        auto no_comment = string__replace(ben::get_idx<0>(ben::str_split(raw_line, ben::String("#"))), ben::make_arr_or_tup(ben::String("\t"), ben::String(" "))).trim();
        if (no_comment.empty()) {
          continue;
        }
        auto words = ben::str_split(no_comment, ben::String(" "));
        int64_t url_idx = (-static_cast<int64_t>(1LL));
        int64_t wi = static_cast<int64_t>(0LL);
        while ((wi < __ben_field_or_len(words))) {
          auto w = words[wi].trim();
          if ((ben::str_starts_with(w, ben::String("https://")) || ben::str_starts_with(w, ben::String("http://")))) {
            url_idx = wi;
            break;
          }
          wi += static_cast<int64_t>(1LL);
        }
        if ((url_idx > static_cast<int64_t>(0LL))) {
          auto lbl = ben::String("");
          int64_t j = static_cast<int64_t>(0LL);
          while ((j < url_idx)) {
            auto w = words[j].trim();
            if ((!w.empty())) {
              if ((!lbl.empty())) {
                lbl = (ben::to_str(lbl) + ben::String(" "));
              }
              lbl = (ben::to_str(lbl) + ben::to_str(w));
            }
            j += static_cast<int64_t>(1LL);
          }
          if ((!lbl.empty())) {
            labels.push_back(lbl);
          }
        }
      } }
    }
  } }
  BEN_TRACE_LINE(609);
  return labels;
}

ben::Array<Phone> core_lib__load_graft_phones_with_cfg(const GraftConfig& cfg) {
  BEN_TRACE_FN("core_lib__load_graft_phones_with_cfg", "src/core_lib.ben", 611);
  BEN_TRACE_LINE(612);
  auto st_path = path_join(core_lib__graft_state_dir(), ben::String("state.json"));
  BEN_TRACE_LINE(613);
  auto st_raw = ben::or_else(fs__read_text(st_path), ben::String("{}"));
  BEN_TRACE_LINE(614);
  auto top = core_lib__json_object_entries(st_raw);
  BEN_TRACE_LINE(615);
  auto phones_obj = core_lib___entry_lookup(top, ben::String("phones"));
  BEN_TRACE_LINE(616);
  auto phone_entries = core_lib__json_object_entries(phones_obj);
  BEN_TRACE_LINE(617);
  auto now_t = core_lib__now_secs();
  BEN_TRACE_LINE(618);
  ben::Array<Phone> phones;
  BEN_TRACE_LINE(620);
  { auto __ben_iter = phone_entries;
  for (const auto& pe : __ben_iter) {
    if ((__ben_field_or_len(pe) < static_cast<int64_t>(2LL))) {
      continue;
    }
    auto key_udid = ben::get_idx<0>(pe);
    auto p_entries = core_lib__json_object_entries(ben::get_idx<1>(pe));
    auto udid = core_lib___val_as_str(core_lib___entry_lookup(p_entries, ben::String("udid")), key_udid);
    if (udid.empty()) {
      udid = key_udid;
    }
    auto pname = core_lib___val_as_str(core_lib___entry_lookup(p_entries, ben::String("name")), ben::String("iPhone"));
    if (pname.empty()) {
      pname = ben::String("iPhone");
    }
    auto wifi_enabled = core_lib___val_as_bool(core_lib___entry_lookup(p_entries, ben::String("wifiEnabled")), false);
    auto webclips_installed = core_lib___val_as_bool(core_lib___entry_lookup(p_entries, ben::String("webclipsInstalled")), false);
    auto webclips_sent = core_lib___val_as_str(core_lib___entry_lookup(p_entries, ben::String("webclipsSent")), ben::String(""));
    auto webclips_gathered = core_lib___val_as_str(core_lib___entry_lookup(p_entries, ben::String("webclipsGathered")), ben::String(""));
    auto off = core_lib___dedup_nonempty(core_lib__json_array_strings(core_lib___entry_lookup(p_entries, ben::String("off"))));
    auto webclips_off = core_lib___dedup_nonempty(core_lib__json_array_strings(core_lib___entry_lookup(p_entries, ben::String("webclipsOff"))));
    auto apps_obj = core_lib___entry_lookup(p_entries, ben::String("apps"));
    auto app_entries = core_lib__json_object_entries(apps_obj);
    ben::Array<AppInstall> apps;
    { auto __ben_iter = cfg.projects;
    for (const auto& proj : __ben_iter) {
      auto a_raw = core_lib___entry_lookup(app_entries, proj);
      apps.push_back(core_lib___build_app_install(proj, a_raw, cfg, pname, udid, off, now_t));
    } }
    ben::Array<ben::String> allowed_projects;
    { auto __ben_iter = cfg.projects;
    for (const auto& proj : __ben_iter) {
      if (core_lib__config_allowed_on(cfg, proj, udid)) {
        allowed_projects.push_back(proj);
      }
    } }
    auto listed_wc = core_lib___listed_webclip_labels(allowed_projects);
    ben::Array<PhoneWebClip> phone_wcs;
    { auto __ben_iter = listed_wc;
    for (const auto& lbl : __ben_iter) {
      phone_wcs.push_back(PhoneWebClip{lbl, (!core_lib___str_in(webclips_off, lbl))});
    } }
    phones.push_back(Phone{udid, pname, false, ben::String(""), wifi_enabled, webclips_installed, webclips_sent, webclips_gathered, off, webclips_off, apps, phone_wcs});
  } }
  BEN_TRACE_LINE(668);
  return phones;
}

ben::Array<Phone> core_lib__load_graft_phones() {
  BEN_TRACE_FN("core_lib__load_graft_phones", "src/core_lib.ben", 670);
  BEN_TRACE_LINE(671);
  auto cfg = core_lib__load_graft_config();
  BEN_TRACE_LINE(672);
  return core_lib__load_graft_phones_with_cfg(cfg);
}

bool core_lib__save_graft_phones(const ben::Array<Phone>& phones) {
  BEN_TRACE_FN("core_lib__save_graft_phones", "src/core_lib.ben", 674);
  BEN_TRACE_LINE(675);
  auto sdir = core_lib__graft_state_dir();
  BEN_TRACE_LINE(676);
  (void)(fs__mkdir_p(sdir));
  BEN_TRACE_LINE(677);
  ben::Array<ben::String> phone_items;
  BEN_TRACE_LINE(678);
  { auto __ben_iter = phones;
  for (const auto& ph : __ben_iter) {
    ben::Array<ben::String> app_items;
    { auto __ben_iter = ph.apps;
    for (const auto& a : __ben_iter) {
      auto a_json = (ben::String("{\n      \"installedAt\": ") + ben::to_str(a.installed_at) + ben::String(",\n      \"installedBuild\": ") + ben::to_str(json__quote(a.installed_build)) + ben::String(",\n      \"lastAttempt\": ") + ben::to_str(a.last_attempt) + ben::String(",\n      \"lastAttemptBuild\": ") + ben::to_str(json__quote(a.last_attempt_build)) + ben::String(",\n      \"lastError\": ") + ben::to_str(json__quote(a.last_error)) + ben::String(",\n      \"lastErrorKind\": ") + ben::to_str(json__quote(a.last_error_kind)) + ben::String(",\n      \"remindedAt\": ") + ben::to_str(a.reminded_at) + ben::String("\n    }"));
      app_items.push_back((ben::to_str(json__quote(a.project)) + ben::String(": ") + ben::to_str(a_json)));
    } }
    auto p_json = (ben::String("{\n      \"udid\": ") + ben::to_str(json__quote(ph.udid)) + ben::String(",\n      \"name\": ") + ben::to_str(json__quote(ph.name)) + ben::String(",\n      \"apps\": {") + ben::to_str(string__join(app_items, ben::String(", "))) + ben::String("},\n      \"wifiEnabled\": ") + ben::to_str(ph.wifi_enabled) + ben::String(",\n      \"off\": ") + ben::to_str(core_lib___json_str_array(ph.off)) + ben::String(",\n      \"webclipsOff\": ") + ben::to_str(core_lib___json_str_array(ph.webclips_off)) + ben::String(",\n      \"webclipsSent\": ") + ben::to_str(json__quote(ph.webclips_sent)) + ben::String(",\n      \"webclipsInstalled\": ") + ben::to_str(ph.webclips_installed) + ben::String(",\n      \"webclipsGathered\": ") + ben::to_str(json__quote(ph.webclips_gathered)) + ben::String("\n    }"));
    phone_items.push_back((ben::to_str(json__quote(ph.udid)) + ben::String(": ") + ben::to_str(p_json)));
  } }
  BEN_TRACE_LINE(707);
  auto body = (ben::String("{\n  \"phones\": {\n    ") + ben::to_str(string__join(phone_items, ben::String(",\n    "))) + ben::String("\n  }\n}\n"));
  BEN_TRACE_LINE(708);
  auto target = path_join(sdir, ben::String("state.json"));
  BEN_TRACE_LINE(709);
  auto tmp = path_join(sdir, ben::String("state.json.tmp"));
  BEN_TRACE_LINE(710);
  auto w = fs__write_text(tmp, body);
  BEN_TRACE_LINE(711);
  if ((!static_cast<bool>(w))) {
    return false;
  }
  BEN_TRACE_LINE(713);
  auto m = fs__move_path(tmp, target);
  BEN_TRACE_LINE(714);
  return (!(!static_cast<bool>(m)));
}

void core_lib__notify(const ben::String& summary, const ben::String& body, bool urgent) {
  BEN_TRACE_FN("core_lib__notify", "src/core_lib.ben", 718);
  BEN_TRACE_LINE(719);
  auto no_n = ben::or_else(ben::env_get(ben::String("GRAFT_NO_NOTIFY")), ben::String(""));
  BEN_TRACE_LINE(720);
  if ((!no_n.empty())) {
    return;
  }
  BEN_TRACE_LINE(722);
  auto urg = ben::String("normal");
  BEN_TRACE_LINE(723);
  if (urgent) {
    urg = ben::String("critical");
  }
  BEN_TRACE_LINE(726);
  (void)(process__run_cmd(ben::String("gdbus"), ben::make_arr_or_tup(ben::String("call"), ben::String("--session"), ben::String("--dest"), ben::String("org.freedesktop.Notifications"), ben::String("--object-path"), ben::String("/org/freedesktop/Notifications"), ben::String("--method"), ben::String("org.freedesktop.Notifications.Notify"), ben::String("graft"), ben::String("0"), ben::String("graft"), summary, body, ben::String("[]"), (ben::String("{'urgency': <byte ") + ben::to_str(urg) + ben::String(">}")), ben::String("-1"))));
  BEN_TRACE_LINE(733);
  ben::Unit{};
}

void core_lib__open_folder(const ben::String& dir) {
  BEN_TRACE_FN("core_lib__open_folder", "src/core_lib.ben", 735);
  BEN_TRACE_LINE(736);
  (void)(fs__mkdir_p(dir));
  BEN_TRACE_LINE(737);
  auto r = process__run_cmd(ben::String("gio"), ben::make_arr_or_tup(ben::String("open"), dir));
  BEN_TRACE_LINE(738);
  if ((!static_cast<bool>(r))) {
    (void)(process__run_cmd(ben::String("xdg-open"), [&]() { auto _v0 = dir; ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()));
  }
  BEN_TRACE_LINE(740);
  ben::Unit{};
}

