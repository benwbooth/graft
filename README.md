# graft

Keeps an [xtool](https://github.com/xtool-org/xtool)-built iOS app installed on your iPhone from Linux.

A free Apple ID signs sideloaded apps for 7 days. graft sits in the tray, watches usbmuxd for
your iPhone, and whenever it's plugged in (overnight while charging) it rebuilds and reinstalls
the app if the last install is getting old or there are new commits. While the phone stays plugged
in, new commits are installed too. Only commits count, in the project or in the folders its
`.graft-watch` lists: saved edits never start an install, and an install waits while any of those
folders has uncommitted edits, which the build would otherwise mix in (unless the app is about to
expire; Install Now always builds the working tree as it is). When the app is close to expiring and the phone hasn't been
plugged in, graft reminds you; when Apple wants your password again, it tells you and opens a
terminal for `xtool auth login`.

Rust + Qt Quick (cxx-qt).

- `core/` (`graft-core`, no Qt): `usbmux.rs` (usbmuxd's Listen protocol), `xtool.rs` (runs
  `xtool dev run` under `script`, since xtool needs a terminal; parses progress; answers "no" to
  any question and reports it), `lib.rs` (the engine, config, state, notifications).
- `graft-cli status | watch | install`: the same engine without the window.
- Config: `~/.config/graft/config.json`. State and logs: `~/.local/state/graft/`.
- The project is built with its own `scripts/xtool` if it has one, else `xtool` on PATH.

```bash
nix develop -c cargo build
nix build
```
