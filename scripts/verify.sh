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

LARA_IPA="$HOME/.local/state/graft/bootstrap/lara-f2.ipa"
[ -s "$LARA_IPA" ] || fail "Missing $LARA_IPA"
python3 - "$LARA_IPA" <<'EOF'
import zipfile, plistlib, sys
with zipfile.ZipFile(sys.argv[1]) as z:
    d = plistlib.loads(z.read("Payload/lara.app/Info.plist"))
assert d.get("CFBundleIdentifier") == "com.example.calk1.lara", f"Unexpected lara bundle ID: {d.get('CFBundleIdentifier')}"
print("lara-f2.ipa verified:", d.get("CFBundleDisplayName"), d.get("CFBundleShortVersionString"))
EOF
pass "lara-f2.ipa artifact verified"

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
python3 - "$SRC_JSON" <<'EOF'
import json, sys
d = json.load(open(sys.argv[1]))
apps = [a.get("name") for a in d.get("apps", [])]
assert "Acorn" in apps or "avistream" in apps, f"Unexpected source.json apps: {apps}"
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
ids = [a.get("CFBundleIdentifier", "") for a in apps]
assert not any(k.endswith(".com.kdt.livecontainer") for k in ids), "LiveContainer should be removed"
assert any(k.endswith(".com.benwbooth.avistream") for k in ids), "avistream not installed"
assert any(k.endswith(".com.benwbooth.acorn") for k in ids), "Acorn fallback not installed"
assert any(k.endswith(".com.example.calk1.lara") for k in ids), "lara-f2 not installed on supported iOS 27.0.1 device"
print("Top-level sideloaded apps OK: Acorn + avistream + lara-f2 (LiveContainer removed)")
EOF
      rm -f "$XML_OUT"
      pass "iPhone top-level apps verified (Acorn + avistream + lara-f2, no LiveContainer)"
    fi
    LARA_ID="XTL-7H5623WC2Z.com.example.calk1.lara"
    PROF_LS=$(printf 'ls /Library/Caches/offsets_profiles\nquit\n' | "$LIMD/afcclient" -u "$UDID" --container "$LARA_ID" 2>&1)
    echo "$PROF_LS" | grep -q "iPhone18,3-24A446.signed.v4.json" || fail "Missing pre-seeded lara-f2 offsets profile on iPhone"
    pass "lara-f2 signed offsets profile pre-seeded on iPhone"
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
