# graft

Keeps [xtool](https://github.com/xtool-org/xtool)-built iOS apps installed on your iPhone from Linux.

A free Apple ID signs sideloaded apps for 7 days. graft sits in the tray, watches usbmuxd for
your iPhone, and whenever it's plugged in (overnight while charging) it rebuilds and reinstalls
each app whose last install is getting old or whose project changed, one at a time (a free
Apple ID allows 3 sideloaded apps). While the phone stays plugged in, every change (a saved edit
or a commit, in the project or in the folders its `.graft-watch` lists; not files git ignores) is
installed a few seconds later, and only the app whose project changed is reinstalled. When the
app is close to expiring and the phone hasn't been
plugged in, graft reminds you; when Apple wants your password again, it tells you and opens a
terminal for `xtool auth login`.

Rust + Qt Quick (cxx-qt).

- `core/` (`graft-core`, no Qt): `usbmux.rs` (usbmuxd's Listen protocol), `xtool.rs` (runs
  `xtool dev run` under `script`, since xtool needs a terminal; parses progress; answers "no" to
  any question and reports it), `lib.rs` (the engine, config, state, notifications).
- `graft-cli status | watch | install`: the same engine without the window.
- Config: `~/.config/graft/config.json`, with the projects to keep installed in `projects`
  (an older single `project` key still works). State (per phone, per app) and logs:
  `~/.local/state/graft/`.
- `graft-cli install [project]` installs every project, or just the one named.
- Each app has an on/off switch (Settings; `disabled` in the config). Turning one off takes it
  off the phones plugged in (`ideviceinstaller uninstall` with xtool.yml's `bundleID`), and off
  any other phone graft installed it on when that phone is next plugged in; turning it on
  installs it right away.
- The project is built with its own `scripts/xtool` if it has one, else `xtool` on PATH.

```bash
nix develop -c cargo build
nix build
```
