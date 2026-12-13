#include "ben_common.hpp"

ben::String core_webclips__webclips_profile_id() {
  BEN_TRACE_FN("core_webclips__webclips_profile_id", "src/core_webclips.ben", 14);
  BEN_TRACE_LINE(15);
  return ben::String("io.github.benwbooth.graft.webapps");
}

ben::String core_webclips__webclips_slug(const ben::String& s) {
  BEN_TRACE_FN("core_webclips__webclips_slug", "src/core_webclips.ben", 17);
  BEN_TRACE_LINE(18);
  auto out = ben::String("");
  BEN_TRACE_LINE(19);
  int64_t i = static_cast<int64_t>(0LL);
  BEN_TRACE_LINE(20);
  while ((i < __ben_field_or_len(s))) {
    auto ch = ben::ben_slice(s, i, (i + static_cast<int64_t>(1LL)));
    if ((((ch == ben::String(" ")) || (ch == ben::String("_"))) || (ch == ben::String("/")))) {
      out = (ben::to_str(out) + ben::String("-"));
    } else {
      out = (ben::to_str(out) + ben::to_str(ch));
    }
    i += static_cast<int64_t>(1LL);
  }
  BEN_TRACE_LINE(27);
  return out;
}

ben::String core_webclips__webclips_stable_uuid(const ben::String& name) {
  BEN_TRACE_FN("core_webclips__webclips_stable_uuid", "src/core_webclips.ben", 29);
  BEN_TRACE_LINE(30);
  auto h = encoding__sha256_hex((ben::String("graft-webclip:") + ben::to_str(name)));
  BEN_TRACE_LINE(31);
  return (ben::to_str(ben::ben_slice(h, static_cast<int64_t>(0LL), static_cast<int64_t>(8LL))) + ben::String("-") + ben::to_str(ben::ben_slice(h, static_cast<int64_t>(8LL), static_cast<int64_t>(12LL))) + ben::String("-5") + ben::to_str(ben::ben_slice(h, static_cast<int64_t>(13LL), static_cast<int64_t>(16LL))) + ben::String("-8") + ben::to_str(ben::ben_slice(h, static_cast<int64_t>(17LL), static_cast<int64_t>(20LL))) + ben::String("-") + ben::to_str(ben::ben_slice(h, static_cast<int64_t>(20LL), static_cast<int64_t>(32LL))));
}

ben::Array<WebClip> core_webclips__webclips_parse(const ben::String& text, const ben::String& project_dir) {
  BEN_TRACE_FN("core_webclips__webclips_parse", "src/core_webclips.ben", 33);
  BEN_TRACE_LINE(34);
  ben::Array<WebClip> out;
  BEN_TRACE_LINE(35);
  { auto __ben_iter = ben::str_split(text, ben::String("\n"));
  for (const auto& raw_line : __ben_iter) {
    auto no_comment = string__replace(ben::get_idx<0>(ben::str_split(raw_line, ben::String("#"))), ben::make_arr_or_tup(ben::String("\t"), ben::String(" "))).trim();
    if (no_comment.empty()) {
      continue;
    }
    auto words = ben::str_split(no_comment, ben::String(" "));
    int64_t url_idx = (-static_cast<int64_t>(1LL));
    int64_t i = static_cast<int64_t>(0LL);
    while ((i < __ben_field_or_len(words))) {
      auto w = words[i].trim();
      if ((ben::str_starts_with(w, ben::String("https://")) || ben::str_starts_with(w, ben::String("http://")))) {
        url_idx = i;
        break;
      }
      i += static_cast<int64_t>(1LL);
    }
    if ((url_idx > static_cast<int64_t>(0LL))) {
      auto label = ben::String("");
      int64_t j = static_cast<int64_t>(0LL);
      while ((j < url_idx)) {
        auto w = words[j].trim();
        if ((!w.empty())) {
          if ((!label.empty())) {
            label = (ben::to_str(label) + ben::String(" "));
          }
          label = (ben::to_str(label) + ben::to_str(w));
        }
        j += static_cast<int64_t>(1LL);
      }
      auto url = words[url_idx].trim();
      auto icon_path = ben::String("");
      int64_t k = (url_idx + static_cast<int64_t>(1LL));
      while ((k < __ben_field_or_len(words))) {
        auto ic = words[k].trim();
        if ((!ic.empty())) {
          icon_path = path_join(project_dir, ic);
          break;
        }
        k += static_cast<int64_t>(1LL);
      }
      if ((!label.empty())) {
        out.push_back(WebClip{label, url, icon_path});
      }
    }
  } }
  BEN_TRACE_LINE(69);
  return out;
}

ben::Array<WebClip> core_webclips__webclips_listed(const ben::String& project_dir) {
  BEN_TRACE_FN("core_webclips__webclips_listed", "src/core_webclips.ben", 71);
  BEN_TRACE_LINE(72);
  auto p = path_join(project_dir, ben::String(".graft-webclips"));
  BEN_TRACE_LINE(73);
  if ((!fs__path_exists(p))) {
    ben::Array<WebClip> empty;
    return empty;
  }
  BEN_TRACE_LINE(76);
  auto raw = ben::or_else(fs__read_text(p), ben::String(""));
  BEN_TRACE_LINE(77);
  return core_webclips__webclips_parse(raw, project_dir);
}

ben::Array<WebClip> core_webclips__webclips_listed_all(const ben::Array<ben::String>& projects) {
  BEN_TRACE_FN("core_webclips__webclips_listed_all", "src/core_webclips.ben", 79);
  BEN_TRACE_LINE(80);
  ben::Array<WebClip> all;
  BEN_TRACE_LINE(81);
  { auto __ben_iter = projects;
  for (const auto& proj : __ben_iter) {
    { auto __ben_iter = core_webclips__webclips_listed(proj);
    for (const auto& c : __ben_iter) {
      all.push_back(c);
    } }
  } }
  BEN_TRACE_LINE(84);
  return all;
}

ben::String core_webclips___b64_char(int64_t idx) {
  BEN_TRACE_FN("core_webclips___b64_char", "src/core_webclips.ben", 86);
  BEN_TRACE_LINE(87);
  auto tbl = ben::String("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/");
  BEN_TRACE_LINE(88);
  return ben::ben_slice(tbl, idx, (idx + static_cast<int64_t>(1LL)));
}

ben::String core_webclips___read_file_base64(const ben::String& path) {
  BEN_TRACE_FN("core_webclips___read_file_base64", "src/core_webclips.ben", 90);
  BEN_TRACE_LINE(91);
  auto out = ben::String("");
  BEN_TRACE_LINE(92);
  {
    auto h = ben::ffi_dlopen(ben::String(""));
    auto fn_fopen = ben::ffi_dlsym(h, ben::String("fopen"));
    auto fn_fseek = ben::ffi_dlsym(h, ben::String("fseek"));
    auto fn_ftell = ben::ffi_dlsym(h, ben::String("ftell"));
    auto fn_fread = ben::ffi_dlsym(h, ben::String("fread"));
    auto fn_fclose = ben::ffi_dlsym(h, ben::String("fclose"));
    auto fp = ben::ffi_call2(fn_fopen, ben::ffi_cstr(path), ben::ffi_cstr(ben::String("rb")));
    if ((fp != static_cast<int64_t>(0LL))) {
      (void)(ben::ffi_call3(fn_fseek, fp, static_cast<int64_t>(0LL), static_cast<int64_t>(2LL)));
      auto sz = ben::ffi_call1(fn_ftell, fp);
      (void)(ben::ffi_call3(fn_fseek, fp, static_cast<int64_t>(0LL), static_cast<int64_t>(0LL)));
      if (((sz > static_cast<int64_t>(0LL)) && (sz < static_cast<int64_t>(4194304LL)))) {
        auto buf = ben::ffi_alloc(sz);
        if ((buf != static_cast<int64_t>(0LL))) {
          auto got = ben::ffi_call4(fn_fread, buf, static_cast<int64_t>(1LL), sz, fp);
          if ((got == sz)) {
            int64_t i = static_cast<int64_t>(0LL);
            while ((i < got)) {
              auto b0 = ben::ffi_read_u8(buf, i);
              int64_t b1 = static_cast<int64_t>(0LL);
              int64_t b2 = static_cast<int64_t>(0LL);
              auto has1 = false;
              auto has2 = false;
              if (((i + static_cast<int64_t>(1LL)) < got)) {
                b1 = ben::ffi_read_u8(buf, (i + static_cast<int64_t>(1LL)));
                has1 = true;
              }
              if (((i + static_cast<int64_t>(2LL)) < got)) {
                b2 = ben::ffi_read_u8(buf, (i + static_cast<int64_t>(2LL)));
                has2 = true;
              }
              auto n = (((b0 << static_cast<int64_t>(16LL)) | (b1 << static_cast<int64_t>(8LL))) | b2);
              auto c0 = ((n >> static_cast<int64_t>(18LL)) & static_cast<int64_t>(63LL));
              auto c1 = ((n >> static_cast<int64_t>(12LL)) & static_cast<int64_t>(63LL));
              auto c2 = ((n >> static_cast<int64_t>(6LL)) & static_cast<int64_t>(63LL));
              auto c3 = (n & static_cast<int64_t>(63LL));
              out += core_webclips___b64_char(c0);
              out += core_webclips___b64_char(c1);
              if (has1) {
                out += core_webclips___b64_char(c2);
              } else {
                out += ben::String("=");
              }
              if (has2) {
                out += core_webclips___b64_char(c3);
              } else {
                out += ben::String("=");
              }
              i += static_cast<int64_t>(3LL);
            }
          }
          ben::ffi_free(buf);
        }
      }
      (void)(ben::ffi_call1(fn_fclose, fp));
    }
  }
  BEN_TRACE_LINE(140);
  return out;
}

ben::String core_webclips__xml_escape(const ben::String& s) {
  BEN_TRACE_FN("core_webclips__xml_escape", "src/core_webclips.ben", 142);
  BEN_TRACE_LINE(143);
  auto r1 = string__replace(s, ben::make_arr_or_tup(ben::String("&"), ben::String("&amp;")));
  BEN_TRACE_LINE(144);
  auto r2 = string__replace(r1, ben::make_arr_or_tup(ben::String("<"), ben::String("&lt;")));
  BEN_TRACE_LINE(145);
  return string__replace(r2, ben::make_arr_or_tup(ben::String(">"), ben::String("&gt;")));
}

ben::String core_webclips__webclips_build_profile(const ben::String& folder_name, const ben::Array<WebClip>& clips) {
  BEN_TRACE_FN("core_webclips__webclips_build_profile", "src/core_webclips.ben", 148);
  BEN_TRACE_LINE(149);
  auto pid = core_webclips__webclips_profile_id();
  BEN_TRACE_LINE(150);
  auto effective_folder = folder_name.trim();
  BEN_TRACE_LINE(151);
  if (effective_folder.empty()) {
    effective_folder = ben::String("Web Apps");
  }
  BEN_TRACE_LINE(153);
  auto items = ben::String("");
  BEN_TRACE_LINE(154);
  { auto __ben_iter = clips;
  for (const auto& c : __ben_iter) {
    auto cid = (ben::to_str(pid) + ben::String(".") + ben::to_str(core_webclips__webclips_slug(c.label)));
    auto icon_xml = ben::String("");
    if (((!c.icon_path.empty()) && fs__path_exists(c.icon_path))) {
      auto b64 = core_webclips___read_file_base64(c.icon_path);
      if ((!b64.empty())) {
        icon_xml = (ben::String("\n      <key>Icon</key><data>") + ben::to_str(b64) + ben::String("</data>"));
      }
    }
    auto entry = (ben::String("<dict>\n  <key>PayloadType</key><string>com.apple.webClip.managed</string>\n  <key>PayloadVersion</key><integer>1</integer>\n  <key>PayloadIdentifier</key><string>") + ben::to_str(cid) + ben::String("</string>\n  <key>PayloadUUID</key><string>") + ben::to_str(core_webclips__webclips_stable_uuid(cid)) + ben::String("</string>\n  <key>PayloadDisplayName</key><string>") + ben::to_str(core_webclips__xml_escape(c.label)) + ben::String("</string>\n  <key>Label</key><string>") + ben::to_str(core_webclips__xml_escape(c.label)) + ben::String("</string>\n  <key>URL</key><string>") + ben::to_str(core_webclips__xml_escape(c.url)) + ben::String("</string>\n  <key>FullScreen</key><true/>\n  <key>IsRemovable</key><true/>\n  <key>Precomposed</key><true/>") + ben::to_str(icon_xml) + ben::String("\n</dict>"));
    items = (ben::to_str(items) + ben::to_str(entry) + ben::String("\n"));
  } }
  BEN_TRACE_LINE(177);
  return (ben::String("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\">\n<dict>\n  <key>PayloadType</key><string>Configuration</string>\n  <key>PayloadVersion</key><integer>1</integer>\n  <key>PayloadIdentifier</key><string>") + ben::to_str(pid) + ben::String("</string>\n  <key>PayloadUUID</key><string>") + ben::to_str(core_webclips__webclips_stable_uuid(pid)) + ben::String("</string>\n  <key>PayloadDisplayName</key><string>") + ben::to_str(core_webclips__xml_escape(effective_folder)) + ben::String("</string>\n  <key>PayloadDescription</key><string>Home Screen icons for the web versions of your apps, kept up to date by graft.</string>\n  <key>PayloadOrganization</key><string>graft</string>\n  <key>PayloadRemovalDisallowed</key><false/>\n  <key>PayloadContent</key>\n  <array>\n") + ben::to_str(items) + ben::String("  </array>\n</dict>\n</plist>"));
}

bool core_webclips__webclips_send(const ben::String& udid, const ben::String& profile_xml) {
  BEN_TRACE_FN("core_webclips__webclips_send", "src/core_webclips.ben", 197);
  BEN_TRACE_LINE(198);
  auto tmp = (ben::String("/tmp/graft_webclips_") + ben::to_str(udid) + ben::String(".mobileconfig"));
  BEN_TRACE_LINE(199);
  (void)(fs__write_text(tmp, profile_xml));
  BEN_TRACE_LINE(200);
  auto r = process__run_cmd(ben::String("cfg"), ben::make_arr_or_tup(ben::String("install_profile"), ben::String("-u"), udid, tmp));
  BEN_TRACE_LINE(201);
  (void)(fs__remove_file(tmp));
  BEN_TRACE_LINE(202);
  return (!(!static_cast<bool>(r)));
}

