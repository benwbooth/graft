#include "ben_common.hpp"

ben::String core_xtool__shell_quote(const ben::String& s) {
  BEN_TRACE_FN("core_xtool__shell_quote", "src/core_xtool.ben", 21);
  BEN_TRACE_LINE(22);
  auto rep = string__replace(s, ben::make_arr_or_tup(ben::String("'"), ben::String("'\"'\"'")));
  BEN_TRACE_LINE(23);
  return (ben::String("'") + ben::to_str(rep) + ben::String("'"));
}

ben::String core_xtool___path_basename(const ben::String& p) {
  BEN_TRACE_FN("core_xtool___path_basename", "src/core_xtool.ben", 25);
  BEN_TRACE_LINE(26);
  auto parts = ben::str_split(p, ben::String("/"));
  BEN_TRACE_LINE(27);
  auto i = (__ben_field_or_len(parts) - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(28);
  while ((i >= static_cast<int64_t>(0LL))) {
    if ((!parts[i].empty())) {
      return parts[i];
    }
    i -= static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(32);
  return p;
}

ben::String core_xtool__xtool_command(const ben::String& project_dir) {
  BEN_TRACE_FN("core_xtool__xtool_command", "src/core_xtool.ben", 34);
  BEN_TRACE_LINE(35);
  auto wrapper = path_join(project_dir, ben::String("scripts/xtool"));
  BEN_TRACE_LINE(36);
  if (fs_is_file(wrapper)) {
    return core_xtool__shell_quote(wrapper);
  }
  BEN_TRACE_LINE(38);
  return ben::String("xtool");
}

ben::String core_xtool__xtool_app_name(const ben::String& project_dir) {
  BEN_TRACE_FN("core_xtool__xtool_app_name", "src/core_xtool.ben", 40);
  BEN_TRACE_LINE(41);
  auto yml = path_join(project_dir, ben::String("xtool.yml"));
  BEN_TRACE_LINE(42);
  if (fs__path_exists(yml)) {
    auto raw = ben::or_else(fs__read_text(yml), ben::String(""));
    { auto __ben_iter = ben::RsValue::field_or_lines(raw);
    for (const auto& ln : __ben_iter) {
      auto t = ln.trim();
      if (ben::str_starts_with(t, ben::String("product:"))) {
        auto v = ben::ben_slice(t, static_cast<int64_t>(8LL), static_cast<int64_t>(t.size())).trim();
        if ((!v.empty())) {
          return string__replace(v, ben::make_arr_or_tup(ben::String("\""), ben::String("")));
        }
      }
    } }
  }
  BEN_TRACE_LINE(50);
  return core_xtool___path_basename(project_dir);
}

ben::String core_xtool__xtool_bundle_id(const ben::String& project_dir) {
  BEN_TRACE_FN("core_xtool__xtool_bundle_id", "src/core_xtool.ben", 52);
  BEN_TRACE_LINE(53);
  auto yml = path_join(project_dir, ben::String("xtool.yml"));
  BEN_TRACE_LINE(54);
  if ((!fs__path_exists(yml))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(56);
  auto raw = ben::or_else(fs__read_text(yml), ben::String(""));
  BEN_TRACE_LINE(57);
  { auto __ben_iter = ben::RsValue::field_or_lines(raw);
  for (const auto& ln : __ben_iter) {
    auto t = ln.trim();
    if (ben::str_starts_with(t, ben::String("bundleID:"))) {
      auto v1 = string__replace(ben::ben_slice(t, static_cast<int64_t>(9LL), static_cast<int64_t>(t.size())).trim(), ben::make_arr_or_tup(ben::String("\""), ben::String("")));
      auto v = string__replace(v1, ben::make_arr_or_tup(ben::String("'"), ben::String("")));
      if ((!v.empty())) {
        return v;
      }
    }
  } }
  BEN_TRACE_LINE(64);
  return ben::String("");
}

bool core_xtool__xtool_available() {
  BEN_TRACE_FN("core_xtool__xtool_available", "src/core_xtool.ben", 66);
  BEN_TRACE_LINE(67);
  return (!process__which(ben::String("xtool")).empty());
}

ben::Array<ben::String> core_xtool__xtool_sources(const ben::String& project_dir) {
  BEN_TRACE_FN("core_xtool__xtool_sources", "src/core_xtool.ben", 69);
  BEN_TRACE_LINE(70);
  ben::Array<ben::String> out = [&]() { auto _v0 = project_dir; ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }();
  BEN_TRACE_LINE(71);
  auto gw = path_join(project_dir, ben::String(".graft-watch"));
  BEN_TRACE_LINE(72);
  if (fs__path_exists(gw)) {
    auto raw = ben::or_else(fs__read_text(gw), ben::String(""));
    { auto __ben_iter = ben::RsValue::field_or_lines(raw);
    for (const auto& ln : __ben_iter) {
      auto t = ben::get_idx<0>(ben::str_split(ln, ben::String("#"))).trim();
      if ((!t.empty())) {
        auto cand = path_join(project_dir, t);
        auto real = ben::or_else(process__run_cmd(ben::String("realpath"), [&]() { auto _v0 = cand; ben::Array<ben::decay_t<decltype(_v0)>> _a; _a.push_back(_v0); return _a; }()), ben::String("")).trim();
        auto resolved = cand;
        if ((!real.empty())) {
          resolved = real;
        }
        if (fs_is_dir(resolved)) {
          auto seen = false;
          { auto __ben_iter = out;
          for (const auto& existing : __ben_iter) {
            if ((existing == resolved)) {
              seen = true;
              break;
            }
          } }
          if ((!seen)) {
            out.push_back(resolved);
          }
        }
      }
    } }
  }
  BEN_TRACE_LINE(90);
  return out;
}

ben::String core_xtool__xtool_build_id(const ben::String& project_dir) {
  BEN_TRACE_FN("core_xtool__xtool_build_id", "src/core_xtool.ben", 92);
  BEN_TRACE_LINE(93);
  if ((!fs_is_dir(project_dir))) {
    return ben::String("");
  }
  BEN_TRACE_LINE(95);
  auto srcs = core_xtool__xtool_sources(project_dir);
  BEN_TRACE_LINE(96);
  auto combined = ben::String("");
  BEN_TRACE_LINE(97);
  { auto __ben_iter = srcs;
  for (const auto& d : __ben_iter) {
    auto head = ben::or_else(process__run_cmd(ben::String("git"), ben::make_arr_or_tup(ben::String("-C"), d, ben::String("rev-parse"), ben::String("HEAD^{tree}"))), ben::String("")).trim();
    auto st = ben::or_else(process__run_cmd(ben::String("git"), ben::make_arr_or_tup(ben::String("-C"), d, ben::String("status"), ben::String("--porcelain=v1"), ben::String("-uall"))), ben::String("")).trim();
    if ((head.empty() && st.empty())) {
      continue;
    }
    combined += (ben::to_str(d) + ben::String(":") + ben::to_str(head) + ben::String(":") + ben::to_str(st) + ben::String(";"));
  } }
  BEN_TRACE_LINE(103);
  if (combined.empty()) {
    return ben::String("");
  }
  BEN_TRACE_LINE(105);
  auto h = encoding__sha256_hex(combined);
  BEN_TRACE_LINE(106);
  return ben::ben_slice(h, static_cast<int64_t>(0LL), static_cast<int64_t>(12LL));
}

ben::String core_xtool___strip_ansi(const ben::String& s) {
  BEN_TRACE_FN("core_xtool___strip_ansi", "src/core_xtool.ben", 108);
  BEN_TRACE_LINE(109);
  auto out = ben::String("");
  BEN_TRACE_LINE(110);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(111);
  auto n = __ben_field_or_len(s);
  BEN_TRACE_LINE(112);
  while ((i < n)) {
    auto b = ben::str_byte_at(s, i);
    if ((b == static_cast<int64_t>(27LL))) {
      i += static_cast<int64_t>(1LL);
      if (((i < n) && (ben::str_byte_at(s, i) == static_cast<int64_t>(91LL)))) {
        i += static_cast<int64_t>(1LL);
        while ((i < n)) {
          auto c = ben::str_byte_at(s, i);
          i += static_cast<int64_t>(1LL);
          if ((((c >= static_cast<int64_t>(65LL)) && (c <= static_cast<int64_t>(90LL))) || ((c >= static_cast<int64_t>(97LL)) && (c <= static_cast<int64_t>(122LL))))) {
            break;
          }
        }
      }
      continue;
    }
    out += ben::str_from_byte(b);
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(126);
  return out;
}

XtoolLine core_xtool__xtool_parse_line(const ben::String& raw) {
  BEN_TRACE_FN("core_xtool__xtool_parse_line", "src/core_xtool.ben", 128);
  BEN_TRACE_LINE(129);
  auto s = core_xtool___strip_ansi(raw).trim();
  BEN_TRACE_LINE(130);
  if (s.empty()) {
    return XtoolLine{false, ben::String(""), static_cast<int64_t>(0LL), ben::String("")};
  }
  BEN_TRACE_LINE(132);
  if (((ben::str_starts_with(s, ben::String("[")) && ben::str_ends_with(s, ben::String("%"))) && ben::contains_any(s, ben::String("]")))) {
    auto rest = ben::ben_slice(s, static_cast<int64_t>(1LL), static_cast<int64_t>(s.size()));
    auto parts = ben::str_split(rest, ben::String("]"));
    if ((__ben_field_or_len(parts) >= static_cast<int64_t>(2LL))) {
      auto stage = ben::get_idx<0>(parts).trim();
      auto pct_s = string__replace(ben::get_idx<1>(parts), ben::make_arr_or_tup(ben::String("%"), ben::String(""))).trim();
      auto pct = ben::or_else(([&](const ben::String& _s) -> ben::Option<int64_t> { char* _e = nullptr; long long _v = ::strtoll(_s.c_str(), &_e, 10); if (_e && _e != _s.c_str()) return ben::some(static_cast<int64_t>(_v)); return ben::None; }(pct_s)), (-static_cast<int64_t>(1LL)));
      if ((pct >= static_cast<int64_t>(0LL))) {
        auto clamped = ben::move(pct);
        if ((clamped > static_cast<int64_t>(100LL))) {
          clamped = static_cast<int64_t>(100LL);
        }
        return XtoolLine{true, ben::move(stage), ben::move(clamped), s};
      }
    }
  }
  BEN_TRACE_LINE(144);
  return XtoolLine{false, ben::String(""), static_cast<int64_t>(0LL), ben::move(s)};
}

XtoolResult core_xtool__xtool_classify_failure(const ben::Array<ben::String>& output, const ben::String& asked) {
  BEN_TRACE_FN("core_xtool__xtool_classify_failure", "src/core_xtool.ben", 146);
  BEN_TRACE_LINE(147);
  if ((!asked.empty())) {
    return XtoolResult{false, false, ben::String("question"), (ben::String("xtool asked something graft won't answer for you: ") + ben::to_str(asked))};
  }
  BEN_TRACE_LINE(149);
  auto all = string__join(output, ben::String("\n"));
  BEN_TRACE_LINE(150);
  auto lower = string__to_ascii_lower(all);
  BEN_TRACE_LINE(151);
  auto last_err = ben::String("");
  BEN_TRACE_LINE(152);
  auto i = (__ben_field_or_len(output) - static_cast<int64_t>(1LL));
  BEN_TRACE_LINE(153);
  while ((i >= static_cast<int64_t>(0LL))) {
    if ((ben::contains_any(output[i], ben::String("Error")) || ben::contains_any(output[i], ben::String("error:")))) {
      last_err = output[i];
      break;
    }
    i -= static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(158);
  if ((last_err.empty() && (__ben_field_or_len(output) > static_cast<int64_t>(0LL)))) {
    last_err = output[(-static_cast<int64_t>(1LL))];
  }
  BEN_TRACE_LINE(160);
  auto kind = ben::String("other");
  BEN_TRACE_LINE(161);
  if ((((((ben::contains_any(lower, ben::String("xtool auth")) || ben::contains_any(lower, ben::String("not logged in"))) || ben::contains_any(lower, ben::String("log in again"))) || ben::contains_any(lower, ben::String("unauthorized"))) || ben::contains_any(lower, ben::String("401"))) || ben::contains_any(lower, ben::String("session has expired")))) {
    kind = ben::String("signIn");
  } else {
    if ((ben::contains_any(lower, ben::String("error: build failed")) || (ben::contains_any(lower, ben::String("compiling")) && ben::contains_any(lower, ben::String("error:"))))) {
      kind = ben::String("build");
    } else {
      if ((((((ben::contains_any(lower, ben::String("device is locked")) || ben::contains_any(lower, ben::String("passcode"))) || ben::contains_any(lower, ben::String("no device"))) || ben::contains_any(lower, ben::String("device not found"))) || ben::contains_any(lower, ben::String("muxerror"))) || ben::contains_any(lower, ben::String("disconnected")))) {
        kind = ben::String("device");
      }
    }
  }
  BEN_TRACE_LINE(167);
  return XtoolResult{false, false, ben::move(kind), ben::move(last_err)};
}

XtoolResult core_xtool__xtool_install(const ben::String& project_dir, const ben::String& configuration, const ben::String& udid, bool usb, const ben::String& sock_path) {
  BEN_TRACE_FN("core_xtool__xtool_install", "src/core_xtool.ben", 169);
  BEN_TRACE_LINE(170);
  auto conn_flag = ben::String("--network");
  BEN_TRACE_LINE(171);
  if (usb) {
    conn_flag = ben::String("--usb");
  }
  BEN_TRACE_LINE(173);
  auto xcmd = core_xtool__xtool_command(project_dir);
  BEN_TRACE_LINE(174);
  auto inner = (ben::String("cd ") + ben::to_str(core_xtool__shell_quote(project_dir)) + ben::String(" && PWD=") + ben::to_str(core_xtool__shell_quote(project_dir)) + ben::String(" TERM=dumb USBMUXD_SOCKET_ADDRESS=UNIX:") + ben::to_str(core_xtool__shell_quote(sock_path)) + ben::String(" ") + ben::to_str(xcmd) + ben::String(" dev run --configuration ") + ben::to_str(core_xtool__shell_quote(configuration)) + ben::String(" ") + ben::to_str(conn_flag) + ben::String(" --udid ") + ben::to_str(core_xtool__shell_quote(udid)));
  BEN_TRACE_LINE(175);
  auto log_file = (ben::String("/tmp/graft_xtool_") + ben::to_str(udid) + ben::String(".log"));
  BEN_TRACE_LINE(176);
  (void)(fs__remove_file(log_file));
  BEN_TRACE_LINE(177);
  auto sh_cmd = (ben::String("printf 'no\\n' | timeout 300s script -q -e -c ") + ben::to_str(core_xtool__shell_quote(inner)) + ben::String(" /dev/null > ") + ben::to_str(core_xtool__shell_quote(log_file)) + ben::String(" 2>&1"));
  BEN_TRACE_LINE(178);
  auto res = process__run_sh(sh_cmd);
  BEN_TRACE_LINE(179);
  auto raw = ben::or_else(fs__read_text(log_file), ben::String(""));
  BEN_TRACE_LINE(180);
  (void)(fs__remove_file(log_file));
  BEN_TRACE_LINE(181);
  ben::Array<ben::String> lines;
  BEN_TRACE_LINE(182);
  auto installed = false;
  BEN_TRACE_LINE(183);
  int64_t install_pct = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(184);
  auto asked = ben::String("");
  BEN_TRACE_LINE(185);
  { auto __ben_iter = ben::str_split(raw, ben::String("\n"));
  for (const auto& ln : __ben_iter) {
    if (ben::contains_any(ln, ben::String("is dirty"))) {
      continue;
    }
    auto parsed = core_xtool__xtool_parse_line(ln);
    if (parsed.text.empty()) {
      continue;
    }
    if (parsed.is_progress) {
      if (((parsed.stage == ben::String("Installing")) && (parsed.percent > install_pct))) {
        install_pct = parsed.percent;
      }
      if (((parsed.percent == static_cast<int64_t>(100LL)) && ((parsed.stage == ben::String("Installing")) || (parsed.stage == ben::String("Verifying"))))) {
        installed = true;
      }
    } else {
      if ((ben::contains_any(parsed.text, ben::String("(yes/no)")) || ben::str_ends_with(parsed.text, ben::String("?")))) {
        asked = parsed.text;
      }
      lines.push_back(parsed.text);
    }
  } }
  BEN_TRACE_LINE(200);
  if ((!static_cast<bool>(res))) {
    if ((install_pct >= static_cast<int64_t>(90LL))) {
      return XtoolResult{true, true, ben::String(""), ben::String("")};
    }
    return core_xtool__xtool_classify_failure(lines, asked);
  }
  BEN_TRACE_LINE(204);
  if ((asked.empty() && installed)) {
    return XtoolResult{true, false, ben::String(""), ben::String("")};
  }
  BEN_TRACE_LINE(206);
  if (asked.empty()) {
    return XtoolResult{false, false, ben::String("other"), ben::String("xtool finished without the phone confirming the install")};
  }
  BEN_TRACE_LINE(208);
  return core_xtool__xtool_classify_failure(lines, asked);
}

