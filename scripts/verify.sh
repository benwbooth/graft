#!/usr/bin/env bash
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BEN="${BEN:-$HOME/src/benos/out/ben}"
GRAFT="${GRAFT:-$HOME/.local/bin/graft}"
SCREENSHOT_OUT="${SCREENSHOT_OUT:-/tmp/graft-verify-gui.png}"
LIMD="${LIMD:-$(ls -d /nix/store/*-libimobiledevice-*/bin 2>/dev/null | head -1)}"
II="${II:-$(ls /nix/store/*-ideviceinstaller-*/bin/ideviceinstaller 2>/dev/null | head -1)}"

pass() { echo "[PASS] $*"; }
fail() { echo "[FAIL] $*" >&2; exit 1; }

echo "=== Pillar A: Repeatable Unit & Artifact Tests ==="
cd "$ROOT"
for f in src/source.ben src/lib.ben src/phone.ben src/usbmux.ben src/webclips.ben src/wifi.ben src/xtool.ben; do
  echo "--- ben lang test $f ---"
  "$BEN" lang test "$f"
done
pass "All BenLang unit test modules passed"

LC_IPA="$HOME/.local/state/graft/bootstrap/LiveContainer-graft-v2.ipa"
if [ -f "$LC_IPA" ]; then
  python3 - "$LC_IPA" <<'EOF'
import zipfile, sys
with zipfile.ZipFile(sys.argv[1]) as z:
    d = z.read("Payload/LiveContainer.app/Frameworks/LiveContainerShared.framework/LiveContainerShared")
assert d[0x5e18:0x5e20] == bytes.fromhex("000080d2c0035fd6"), "appGroupID patch mismatch"
assert d[0x62e4:0x62ec] == bytes.fromhex("000080d2c0035fd6"), "appGroupPath patch mismatch"
assert d[0x6390:0x639c] == bytes.fromhex("800000d000a03391c0035fd6"), "certificatePassword patch mismatch"
EOF
  pass "LiveContainer-graft-v2.ipa binary patches verified"
else
  fail "Missing $LC_IPA"
fi

echo "=== Pillar B: Behavioral Checks (Daemon, HTTP :8787, Memory, USB Device) ==="
PID=$(ps -eo pid,comm | awk '$2=="graft"{print $1; exit}')
[ -n "${PID:-}" ] || fail "graft --background daemon is not running"
RSS1=$(awk '/VmRSS/{print $2}' "/proc/$PID/status")
sleep 2
RSS2=$(awk '/VmRSS/{print $2}' "/proc/$PID/status")
DELTA=$((RSS2 - RSS1))
echo "graft PID=$PID RSS1=${RSS1}KB RSS2=${RSS2}KB delta=${DELTA}KB"
[ "$RSS2" -lt 512000 ] || fail "graft RSS exceeds 500MB (${RSS2}KB)"
pass "graft daemon running with bounded memory (${RSS2}KB)"

SRC_JSON="/tmp/graft-verify-source.json"
SETUP_HTML="/tmp/graft-verify-setup.html"
curl -fsS http://127.0.0.1:8787/source.json -o "$SRC_JSON" || fail "GET /source.json failed"
curl -fsS http://127.0.0.1:8787/setup -o "$SETUP_HTML" || fail "GET /setup failed"
python3 - "$SRC_JSON" "$SETUP_HTML" <<'EOF'
import json, sys
d = json.load(open(sys.argv[1]))
apps = [a.get("name") for a in d.get("apps", [])]
expected = {"Kog", "Matinee", "Duet", "Earshot", "Imperial", "Screen Time", "avistream"}
missing = expected - set(apps)
assert not missing, f"Missing apps in source.json: {missing}"
html = open(sys.argv[2]).read()
assert "password=LCCertificatePassword" in html or "1-Tap Setup LiveContainer Cert" not in html, "/setup has stale cert password"
print("source.json apps:", apps)
EOF
rm -f "$SRC_JSON" "$SETUP_HTML"
pass "Embedded HTTP server :8787 (/source.json + /setup) verified"

STATE_JSON="$HOME/.local/state/graft/state.json"
if [ -f "$STATE_JSON" ]; then
  python3 - "$STATE_JSON" <<'EOF'
import json, sys
d = json.load(open(sys.argv[1]))
bad = []
for udid, ph in d.get("phones", {}).items():
    for app, st in ph.get("apps", {}).items():
        if st.get("lastErrorKind") == "signIn":
            bad.append((udid, app, st.get("lastError", "")[:80]))
assert not bad, f"Stale signIn errors in state.json: {bad}"
EOF
  pass "state.json has zero stale signIn errors"
fi

if [ -n "${LIMD:-}" ] && [ -x "$LIMD/idevice_id" ]; then
  UDID=$("$LIMD/idevice_id" -l 2>/dev/null | head -1 || true)
  if [ -n "${UDID:-}" ]; then
    echo "--- Checking connected USB iPhone: $UDID ---"
    if [ -n "${II:-}" ] && [ -x "$II" ]; then
      XML_OUT="/tmp/graft-verify-apps.xml"
      rm -f "$XML_OUT"
      "$II" -u "$UDID" list --user --xml > "$XML_OUT" 2>/dev/null || (sleep 1 && "$II" -u "$UDID" list --user --xml > "$XML_OUT" 2>/dev/null)
      python3 - "$XML_OUT" <<'EOF'
import sys, plistlib
apps = plistlib.load(open(sys.argv[1], "rb"))
ids = {a.get("CFBundleIdentifier", ""): a for a in apps}
lc = [a for k, a in ids.items() if k.endswith(".com.kdt.livecontainer")]
avi = [k for k in ids if k.endswith(".com.benwbooth.avistream")]
bad = [k for k in ids if any(k.endswith(s) for s in (".acorn", ".kog", ".matinee", ".duet", ".earshot", ".imperial", ".screentime"))]
assert lc, "LiveContainer not installed on phone"
assert avi, "avistream not installed natively at top level"
assert not bad, f"Unexpected top-level sideloaded apps: {bad}"
assert not lc[0].get("GroupContainers"), f"LiveContainer unexpectedly has GroupContainers: {lc[0].get('GroupContainers')}"
print("Top-level sideloaded apps OK: LiveContainer (no App Groups) + avistream")
EOF
      rm -f "$XML_OUT"
      pass "iPhone top-level apps & LiveContainer entitlements verified"
    fi
    LC_ID="XTL-7H5623WC2Z.com.kdt.livecontainer"
    TMP_P="/tmp/graft-verify-lc.plist"
    rm -f "$TMP_P"
    printf 'get /Library/Preferences/%s.plist %s\nquit\n' "$LC_ID" "$TMP_P" | "$LIMD/afcclient" -u "$UDID" --container "$LC_ID" >/dev/null 2>&1
    python3 - "$TMP_P" <<'EOF'
import plistlib, sys
d = plistlib.load(open(sys.argv[1], "rb"))
assert isinstance(d.get("LCCertificateData"), bytes) and len(d["LCCertificateData"]) > 1000, "Missing LCCertificateData"
assert d.get("LCCertificatePassword") == "LCCertificatePassword", f"Unexpected password: {d.get('LCCertificatePassword')}"
assert d.get("LCLaunchInMultitaskMode") is True, f"LCLaunchInMultitaskMode={d.get('LCLaunchInMultitaskMode')}"
print(f"LiveContainer plist OK: p12={len(d['LCCertificateData'])}B, multitask={d['LCLaunchInMultitaskMode']}")
EOF
    rm -f "$TMP_P"
    LC_APPS=$(printf 'ls /Documents/Applications\nquit\n' | "$LIMD/afcclient" -u "$UDID" --documents "$LC_ID" 2>&1)
    for app in Kog.app Matinee.app Duet.app Earshot.app Imperial.app ScreenTime.app; do
      echo "$LC_APPS" | grep -q "$app" || fail "Missing $app in LiveContainer /Documents/Applications"
    done
    pass "LiveContainer plist & all 6 guest .app bundles verified on iPhone"
  else
    echo "[SKIP] No USB iPhone connected; skipped on-device checks"
  fi
fi

echo "=== Pillar C: Capture Fresh GUI Screenshot ==="
rm -f "$SCREENSHOT_OUT"
BEN_NO_CRASH_UI=1 BEN_CRASH_DIR=/tmp/graft-crashes "$GRAFT" --screenshot "$SCREENSHOT_OUT" >/dev/null 2>&1 || true
[ -s "$SCREENSHOT_OUT" ] || fail "Failed to capture GUI screenshot at $SCREENSHOT_OUT"
ls -lh "$SCREENSHOT_OUT"
pass "Captured fresh GUI screenshot at $SCREENSHOT_OUT (inspect with read_file)"
