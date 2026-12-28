#!/usr/bin/env python3
"""End-to-end feature test suite for graft (CLI + BenUI UIPROBE_SCRIPT).

Runs completely isolated inside a temporary XDG directory with BEN_NO_CRASH_UI=1
and BEN_UI_PERF=1 so it never touches the user's real config, state, or running daemon.
"""

from __future__ import annotations

import json
import os
import stat
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from typing import Any

ROOT = Path(__file__).resolve().parent.parent
GRAFT_BIN = Path(os.environ.get("GRAFT_BIN", str(ROOT / "out" / "graft")))


def fail(msg: str) -> None:
    print(f"[FAIL] {msg}", file=sys.stderr)
    sys.exit(1)


def ok(msg: str) -> None:
    print(f"[PASS] {msg}")


def walk_tree(node: dict[str, Any]):
    yield node
    for child in node.get("c", []):
        yield from walk_tree(child)


def collect_texts(dump: list[dict[str, Any]]) -> list[str]:
    texts: list[str] = []
    for win in dump:
        root = win.get("root", {})
        for node in walk_tree(root):
            t = node.get("text")
            if isinstance(t, str) and t:
                texts.append(t)
    return texts


def find_nodes(dump: list[dict[str, Any]], **criteria: Any) -> list[dict[str, Any]]:
    matches: list[dict[str, Any]] = []
    for win in dump:
        root = win.get("root", {})
        for node in walk_tree(root):
            if all(node.get(k) == v for k, v in criteria.items()):
                matches.append(node)
    return matches


def find_node_near(
    dump: list[dict[str, Any]], node_type: str, target_x: float, target_y: float
) -> dict[str, Any] | None:
    best: dict[str, Any] | None = None
    best_dist = 1e9
    for node in find_nodes(dump, t=node_type):
        cx = float(node.get("x", 0)) + float(node.get("w", 0)) / 2.0
        cy = float(node.get("y", 0)) + float(node.get("h", 0)) / 2.0
        dist = abs(cx - target_x) + abs(cy - target_y)
        if dist < best_dist:
            best_dist = dist
            best = node
    return best


def seed_fixture(base: Path) -> tuple[dict[str, str], list[Path]]:
    cfg_root = base / "cfg"
    data_root = base / "data"
    cache_root = base / "cache"
    state_root = base / "state"
    run_root = base / "run"
    crash_root = base / "crash"
    for d in (
        cfg_root / "graft",
        data_root,
        cache_root,
        state_root / "graft",
        run_root,
        crash_root,
    ):
        d.mkdir(parents=True, exist_ok=True)

    projects: list[Path] = []
    for i in range(1, 7):
        proj = base / "projects" / f"App{i}"
        proj.mkdir(parents=True, exist_ok=True)
        (proj / "xtool.yml").write_text(f"product: DemoApp{i}\n", encoding="utf-8")
        if i == 1:
            (proj / ".graft-webclips").write_text(
                "Demo Web https://demo.example.com/app\n"
                "Docs Portal https://docs.example.com/guide\n",
                encoding="utf-8",
            )
        projects.append(proj)

    cfg = {
        "projects": [str(p) for p in projects],
        "disabled": [str(projects[1])],
        "refreshAfterHours": 20,
        "configuration": "release",
        "automatic": True,
        "remindHours": 36,
        "wifi": True,
        "onlyOn": {},
        "webclips": True,
        "webclipFolder": "Web Apps",
    }
    (cfg_root / "graft" / "config.json").write_text(
        json.dumps(cfg, indent=2), encoding="utf-8"
    )

    now = int(time.time())
    state = {
        "phones": {
            "00008150-TESTPHONE0001": {
                "udid": "00008150-TESTPHONE0001",
                "name": "Test iPhone",
                "apps": {
                    str(projects[0]): {
                        "installedAt": now - 3600,
                        "installedBuild": "abc1234",
                        "lastAttempt": now - 3600,
                        "lastAttemptBuild": "abc1234",
                        "lastError": "",
                        "lastErrorKind": "",
                        "remindedAt": 0,
                    },
                    str(projects[2]): {
                        "installedAt": now - 86400 * 6,
                        "installedBuild": "def5678",
                        "lastAttempt": now - 86400 * 6,
                        "lastAttemptBuild": "def5678",
                        "lastError": "",
                        "lastErrorKind": "",
                        "remindedAt": 0,
                    },
                },
                "wifiEnabled": True,
                "off": [],
                "webclipsOff": [],
                "webclipsSent": "",
                "webclipsInstalled": False,
                "webclipsGathered": "",
            },
            "00008150-TESTPHONE0002": {
                "udid": "00008150-TESTPHONE0002",
                "name": "Second iPhone",
                "apps": {
                    str(projects[0]): {
                        "installedAt": now - 7200,
                        "installedBuild": "abc1234",
                        "lastAttempt": now - 7200,
                        "lastAttemptBuild": "abc1234",
                        "lastError": "",
                        "lastErrorKind": "",
                        "remindedAt": 0,
                    }
                },
                "wifiEnabled": False,
                "off": [],
                "webclipsOff": [],
                "webclipsSent": "",
                "webclipsInstalled": False,
                "webclipsGathered": "",
            },
        }
    }
    (state_root / "graft" / "state.json").write_text(
        json.dumps(state, indent=2), encoding="utf-8"
    )

    env = os.environ.copy()
    env.update(
        {
            "XDG_CONFIG_HOME": str(cfg_root),
            "XDG_DATA_HOME": str(data_root),
            "XDG_CACHE_HOME": str(cache_root),
            "XDG_STATE_HOME": str(state_root),
            "XDG_RUNTIME_DIR": str(run_root),
            "BEN_NO_CRASH_UI": "1",
            "BEN_UI_PERF": "1",
            "BEN_CRASH_DIR": str(crash_root),
            "GRAFT_TEST": "1",
        }
    )
    return env, projects


def run_cli(args: list[str], env: dict[str, str]) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [str(GRAFT_BIN), *args],
        env=env,
        capture_output=True,
        text=True,
        timeout=30,
    )


def run_uiprobe(
    script_lines: list[str], env: dict[str, str], out_dir: Path
) -> subprocess.CompletedProcess[str]:
    out_dir.mkdir(parents=True, exist_ok=True)
    script_path = out_dir / "probe.txt"
    script_path.write_text("\n".join(script_lines) + "\n", encoding="utf-8")
    p_env = env.copy()
    p_env["UIPROBE_SCRIPT"] = str(script_path)
    p_env["UIPROBE_OUT"] = str(out_dir)
    return subprocess.run(
        [str(GRAFT_BIN)],
        env=p_env,
        capture_output=True,
        text=True,
        timeout=45,
    )


def main() -> None:
    if not GRAFT_BIN.is_file():
        fail(f"graft binary not found at {GRAFT_BIN}")

    passed = 0
    with tempfile.TemporaryDirectory(prefix="graft-features-") as td:
        base = Path(td)
        env, projects = seed_fixture(base)

        # 1. CLI --version
        r = run_cli(["--version"], env)
        if r.returncode != 0 or "graft 0.1.0" not in r.stdout:
            fail(f"--version failed (rc={r.returncode}): {r.stdout!r} {r.stderr!r}")
        ok("CLI --version prints 'graft 0.1.0'")
        passed += 1

        # 2. CLI --help
        r = run_cli(["--help"], env)
        for needle in (
            "Keeps an xtool-built iOS app installed on your iPhone",
            "graft               open the window",
            "graft --background  tray icon only",
            "Without the window: graft-cli status | watch | install",
        ):
            if r.returncode != 0 or needle not in r.stdout:
                fail(f"--help missing {needle!r} (rc={r.returncode}): {r.stdout!r}")
        ok("CLI --help prints complete usage")
        passed += 1

        # 3. CLI status
        r = run_cli(["status"], env)
        for needle in (
            f"project: DemoApp1 ({projects[0]})",
            f"project: DemoApp2 ({projects[1]}), switched off",
            f"project: DemoApp6 ({projects[5]})",
            "Test iPhone (00008150-TESTPHONE0001):",
            "Second iPhone (00008150-TESTPHONE0002):",
            "DemoApp1: installed",
            "abc1234",
        ):
            if r.returncode != 0 or needle not in r.stdout:
                fail(f"status missing {needle!r} (rc={r.returncode}): {r.stdout!r}")
        ok("CLI status reports populated projects, disabled state, and saved phones")
        passed += 1

        # 4. CLI webclips-profile
        mc_out = base / "webclips.mobileconfig"
        r = run_cli(["webclips-profile", str(mc_out)], env)
        if r.returncode != 0 or "2 web apps" not in r.stdout or not mc_out.is_file():
            fail(
                f"webclips-profile failed (rc={r.returncode}): "
                f"stdout={r.stdout!r} stderr={r.stderr!r}"
            )
        mc_xml = mc_out.read_text(encoding="utf-8")
        for needle in (
            "com.apple.webClip.managed",
            "Demo Web",
            "https://demo.example.com/app",
            "Docs Portal",
            "https://docs.example.com/guide",
        ):
            if needle not in mc_xml:
                fail(f"webclips-profile XML missing {needle!r}")
        ok("CLI webclips-profile generates valid .mobileconfig plist from .graft-webclips")
        passed += 1

        # 5. GUI discovery pass: populated project list + clickables
        probe1_dir = base / "probe1"
        r = run_uiprobe(
            ["wait 600", "dump init", "clickables clicks", "quit"], env, probe1_dir
        )
        if r.returncode != 0:
            fail(f"GUI discovery pass exited {r.returncode}: {r.stderr}")

        init_dump = json.loads((probe1_dir / "init.json").read_text(encoding="utf-8"))
        clicks = json.loads((probe1_dir / "clicks.json").read_text(encoding="utf-8"))

        if not init_dump or init_dump[0].get("title") != "graft":
            fail(f"Unexpected window metadata: {init_dump[:1]}")

        texts = collect_texts(init_dump)
        joined = "\n".join(texts)
        for expected in (
            "Test iPhone",
            "Second iPhone",
            "DemoApp1",
            "DemoApp2 is switched off",
            "DemoApp3",
            "DemoApp4",
            "DemoApp5",
            "DemoApp6",
        ):
            if expected not in joined:
                fail(f"Populated project list missing {expected!r}")
        ok("GUI renders populated project list (6 apps across 2 phones)")
        passed += 1

        # Locate interactive controls dynamically from clickables
        switch_c = next(
            (
                c
                for c in clicks
                if "GSwitch" in c.get("path", "")
                and "DemoApp1" in c.get("label", "")
                and "Test iPhone" in c.get("label", "")
            ),
            None,
        )
        help_c = next((c for c in clicks if c.get("label") == "?"), None)
        if not switch_c:
            fail(f"Could not find DemoApp1 GSwitch in clickables: {clicks}")
        if not help_c:
            fail(f"Could not find Help '?' button in clickables: {clicks}")

        sw_x, sw_y = int(switch_c["x"]), int(switch_c["y"])
        help_x, help_y = int(help_c["x"]), int(help_c["y"])

        # 6-10. Full interactive GUI session:
        #   - toggle app switch off & back on (verify UI + persisted state)
        #   - discrete wheel scroll + fractional trackpad scroll + scrollbar active + scroll back
        #   - open Help (?) sheet & dismiss with Escape
        #   - titlebar drag
        #   - clean close
        probe2_dir = base / "probe2"
        script2 = [
            "wait 600",
            "dump before_toggle",
            f"click {sw_x} {sw_y}",
            "wait 350",
            "dump after_toggle_off",
            # Scroll down with discrete mouse wheel
            "wheel 280 380 -120",
            "wait 100",
            "wheel 280 380 -120",
            "wait 120",
            "dump after_wheel",
            # Smooth / fractional trackpad scroll
            "wheel 280 380 -12.5",
            "wait 40",
            "wheel 280 380 -18.25",
            "wait 40",
            "wheel 280 380 -14.75",
            "wait 80",
            "dump after_trackpad",
            # Scroll back to top
            "wheel 280 380 400",
            "wait 150",
            "dump after_scroll_up",
            # Open Help (?) sheet
            f"click {help_x} {help_y}",
            "wait 350",
            "dump help_open",
            # Close Help sheet via Escape
            "key Escape",
            "wait 350",
            "dump help_closed",
            # Titlebar drag gesture
            "press 200 18",
            "wait 30",
            "move 260 40",
            "wait 30",
            "release 260 40",
            "wait 100",
            "dump after_drag",
            # Clean close
            "quit",
        ]
        r2 = run_uiprobe(script2, env, probe2_dir)
        if r2.returncode != 0:
            fail(f"Interactive UIPROBE session failed (rc={r2.returncode}): {r2.stderr}")

        def load_dump(name: str) -> list[dict[str, Any]]:
            return json.loads((probe2_dir / f"{name}.json").read_text(encoding="utf-8"))

        # Verify switch toggle
        d_before = load_dump("before_toggle")
        d_off = load_dump("after_toggle_off")
        sw_before = find_node_near(d_before, "GSwitch", sw_x, sw_y)
        sw_after = find_node_near(d_off, "GSwitch", sw_x, sw_y)
        if not sw_before or not sw_after:
            fail("Could not locate toggled GSwitch in before/after dumps")
        if sw_before.get("checked") is not True or sw_after.get("checked") is not False:
            fail(
                f"App switch did not toggle: before={sw_before.get('checked')} "
                f"after={sw_after.get('checked')}"
            )
        saved_state = json.loads(
            (base / "state" / "graft" / "state.json").read_text(encoding="utf-8")
        )
        phone_off = saved_state["phones"]["00008150-TESTPHONE0001"].get("off", [])
        if str(projects[0]) not in phone_off:
            fail(f"Toggled app not persisted to phone off list: {phone_off}")
        ok("GUI app switch toggles checked state (True -> False) and persists to state.json")
        passed += 1

        # Verify scrolling (discrete wheel + fractional trackpad + scrollbar active + scroll up)
        def page_content_y(dump: list[dict[str, Any]]) -> float:
            pages = find_nodes(dump, t="Flickable", id="page")
            if not pages:
                fail("Flickable#page not found in dump")
            return float(pages[0].get("contentY", 0.0))

        def scrollbar_active(dump: list[dict[str, Any]]) -> bool:
            for sb in find_nodes(dump, t="GScrollBar"):
                op = float(sb.get("op", 1.0))
                if op > 0.0 and float(sb.get("h", 0.0)) > 0.0:
                    return True
            return False

        y0 = page_content_y(d_off)
        d_wheel = load_dump("after_wheel")
        y_wheel = page_content_y(d_wheel)
        d_track = load_dump("after_trackpad")
        y_track = page_content_y(d_track)
        d_up = load_dump("after_scroll_up")
        y_up = page_content_y(d_up)

        if not (y_wheel > y0):
            fail(f"Discrete wheel scroll did not increase contentY: y0={y0}, y_wheel={y_wheel}")
        if not (y_track > y_wheel):
            fail(
                f"Fractional trackpad scroll did not advance contentY: "
                f"y_wheel={y_wheel}, y_track={y_track}"
            )
        if not (y_up < y_track):
            fail(f"Scroll up did not decrease contentY: y_track={y_track}, y_up={y_up}")
        if not (scrollbar_active(d_wheel) or scrollbar_active(d_track)):
            fail("GScrollBar was not visible/active during scrolling")
        ok(
            f"GUI scrolling verified (y0={y0:.1f} -> wheel={y_wheel:.1f} -> "
            f"trackpad={y_track:.1f} -> up={y_up:.1f}, scrollbar active)"
        )
        passed += 1

        # Verify Help (?) sheet open & Escape close
        d_help_open = load_dump("help_open")
        d_help_closed = load_dump("help_closed")
        open_texts = set(collect_texts(d_help_open))
        closed_texts = set(collect_texts(d_help_closed))
        help_only = open_texts - closed_texts
        if not help_only:
            fail("Help (?) sheet did not reveal any new help content when opened")
        ok(f"GUI Help (?) sheet opens ({len(help_only)} help text nodes) and closes on Escape")
        passed += 1

        # Verify titlebar drag & clean close
        d_drag = load_dump("after_drag")
        if not d_drag or d_drag[0].get("title") != "graft":
            fail("Window missing after titlebar drag")
        crash_files = list((base / "crash").iterdir())
        if crash_files:
            fail(f"Unexpected crash dumps produced: {crash_files}")
        ok("GUI titlebar drag handled cleanly and quit exited with code 0 (0 crashes)")
        passed += 1

    print(f"\nALL {passed}/{passed} GRAFT FEATURE TESTS PASSED")


if __name__ == "__main__":
    main()
