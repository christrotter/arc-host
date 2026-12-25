# The service

`arc-service` is the background program: the only thing that touches a board or asks the OS anything. `arc` is the command line for it. Built in phase 2 and tested on pretend boards, and in use on the user's own since 2026-12-25. What hasn't been checked on those is at the end.

| Crate | What's in it |
|---|---|
| `engine` | the boards: finding them, reading their setups, app layers, saving. It doesn't know the OS: USB and the computer are interfaces |
| `os` | everything that's different on another OS: raw HID, the app in front, Chrome's site, permissions, login, the socket. `crates/os/macos` has the app's `Info.plist`, launchd's file and the meeting helper |
| `service` | the program: the engine with WLED, the meeting keys, folder copies, the logs and the API |
| `cli` | `arc` |
| `sim` | pretend boards that keep to the firmware's rules |

## Rules

### Boards

- **Each board that's plugged in has its own session,** with three threads: one reads, one tells it things, one keeps its files. They end when it's unplugged, and the service waits for them before it ends.
- **A keyboard is known by its left half's serial,** whichever half has the cable. The pedals are known by the serial they have on USB.
- **"In use" is a flag on a session.** It's the keyboard that the user picked, if it's there; else the one that's in use already, the only one, or the last one. Any other is told that it isn't in use, and has no app layer.
- **One order at the start:** who it is, its halves, its layers and keycodes, its storage, its files. Only then does it get an app layer.
- **The service leaves the boards alone while the old host runs,** and looks for that every second. `arc-service --only SERIAL` uses one board anyway, for a bench board, but never the one that the old host uses.
- **The keyboard is told that the computer is there only while the service works.** A thread that hasn't shown a sign of life for 10 s stops that.
- **At most 500 file requests a second,** one at a time. The keyboard still scans over 2,300 times a second then.

### Saving

The design is in `plan.md`, "Saving". What a save does:

1. If the keyboard's files changed under us, they're read again first.
2. The changes go in, or are all turned down if one of them can't.
3. The edit shows at once, if it's 64 cells or fewer. `wire::memory` works out the cells.
4. `layers.json` is written, `layers.bin` right after it, then `profiles.json`. Only what changed is.
5. If that fails, the old files are put back and the edit is taken back.

- **A save that needs both setup files leaves a note on the keyboard,** `arc-save.json`, until it's done. If the cable is pulled in between, the next computer finds the note and puts the old `layers.json` back.
- **An edit whose files never came is taken back,** a minute after the next computer sees it.
- **Every 5 s the service checks** that the keyboard has what it should, and uses it.
- **The computer keeps copies of the files,** so it doesn't read them each time. It uses one only if the keyboard says that it has exactly that file.

### The computer

- **The app in front:** macOS says when it changes. For Chrome, the site is read before anything is pushed, so its layer is the first one, and then every 100 ms while Chrome is in front.
- **The service never makes macOS ask for a permission** until an app or the user asks for it (`allow` below). The local network is the exception, as nobody can ask about that one (`macos-permissions.md`).
- **WLED's address is the one on the keyboard,** in the old host's settings there. The strip shows the keyboard in use only.
- **For WLED the newest wins.** One thread keeps what the strip should show and what it hasn't been told. What fails is tried again every second. Each second it also looks whether WLED has started again, or lost the meeting keys' colours.
- **The meeting keys** are worked by the old host's helper, `arc-meeting`. It's started again if it ends. Without Accessibility it only finds a Google Meet.
- **If a part fails, the whole program ends,** and macOS starts it again.

## What it can't prevent

Both come from the firmware, and the old host has them too.

- **The other half gets a save's files about half a minute later.** If the cable moves to that half sooner, the older setup is there.
- **A power cut between `layers.json` and `layers.bin`,** within the same second, starts the keyboard with its built-in layers. The next computer with the service puts that right.

## Files on the computer

| In `~/Library/Application Support/arc-host` | |
|---|---|
| `settings.json` | what `arc settings` shows |
| `boards.json` | the keyboard that's picked, the last one in use, and the pedals' own keycodes |
| `backups/<board>/` | the last 5 setups of each keyboard, for Restore |
| `copies/` | files that keyboards have, by their crc |
| `wled-awake.json` | what the strip showed before it went to sleep, while it sleeps |
| `service.sock`, `service.lock` | the API, and that there's only one service |

| In `~/Library/Logs/arc-host` | |
|---|---|
| `service.jsonl` | what happened, one JSON object on each line. Never a site's name |
| `telemetry.csv` | each second of a keyboard as it counted it, with the old host's columns |
| `savetest.jsonl` | each `arc savetest` |

Times are UTC. A log that reaches 5 MB gets a number, and the oldest one goes.

## The API

A Unix socket that only this user can open. A request is a JSON object on one line with an `id` and what to `do`; the answer has the same `id`, and `ok` or `error`.

| `do` | With | Answers |
|---|---|---|
| `status` | | the boards, what's in front, WLED, the settings, what's allowed, the version |
| `watch` | | the same. From then on this connection only carries events |
| `setup` | `board` | the keyboard's `setup`, and the `problems` in it |
| `check` | `board`, `changes` | the `problems` there would be. Nothing is saved |
| `save` | `board`, `changes` | the same, once the keyboard has it |
| `pick` | `board`, or null | the boards |
| `backups` | `board` | their `time` and `files` |
| `restore` | `board`, and `time` or `folder` | as `save` |
| `settings` | `change`, if there's one | the settings: `folder` and `meetingKeys` |
| `allow` | `what`: `site` or `control` | `yes`, `no`, `not asked` or `not running`, after the user has answered macOS |

- **A board** is its id. `status` gives that and the serial.
- **A change** is `{"layer": "_NAV", "part": "R_R1_C4", "field": "key", "was": null, "now": "KC_F9"}`. Without `part` it's the layer's own field, and without `field` the whole app layer. `{"keycode": NAME}` and `{"animation": NAME}` work the same way. `was` is what the app showed when the edit began.
- **A save that's turned down** also has `refused`: which places, why, and for one that another computer changed, what's there `now`.
- **Events:** `boards`, `setup`, `moved` (how far a file is), `saved`, `pushed` (an app layer, and how long it took), `telemetry`, `front`, `meeting`, `wled`, `copies`, `settings`. An app that doesn't read them is dropped after 1,000.
- **There's no request that flashes.** That comes in phase 5, from the app only.

## The command line

`arc help` lists what it can do. With `--json` it prints the service's answer as it is, for scripts. `ARC_HOST_SOCKET` names another service's socket.

`arc savetest SERIAL` is the check for the scan rate. It saves another colour for the top left key, puts the old one back, and fails if the keyboard had under 1,000 scans in more than two seconds in a row, or ever under 800. However it ends, the old colour is back.

## Trying it

| | |
|---|---|
| without a board | `cargo run -p service --example pretend` runs the service on a pretend keyboard and pedals, and prints the `ARC_HOST_SOCKET` for `arc` |
| as an app | `tools/bundle-macos.sh` builds `target/bundle/Arc Host.app`, signed. With `install` it goes to `~/Applications` |
| on a bench board, beside the old app | `arc-service --only SERIAL`, from that app |

### In place of the old app

1. `tools/bundle-macos.sh install`, then `arc service on`. `arc` is in `~/Applications/Arc Host.app/Contents/MacOS`; a link to it works too.
2. See that the old app has nothing left to save or to bring in: from now on only what's on the keyboard counts. Then quit it from its menu. Within seconds `arc status` shows the keyboard.
3. With Chrome open, `arc allow site`. macOS asks once. For the meeting keys in Zoom, Teams and Slack, `arc allow control`.
4. macOS asks about the local network when WLED is first told something.

**To go back,** open the old app: the service lets go of the boards within a second. Then `arc service off`. The old app also comes back by itself at the next login.

Changes made meanwhile are on the keyboard, and the old app then offers to bring them in.

## How it's checked

| What | How |
|---|---|
| The engine, the service and `arc` | `cargo test`: each runs on pretend boards, 50 times as fast. A test can lose packets, pull the cable at any point, or fill the storage |
| Both of the plan's tests for saving | `a_change_goes_with_the_keyboard` and `a_save_is_never_half_done` in `crates/engine/tests/all/saves.rs`. The second pulls the cable at every packet of a save |
| That OS code stays in `crates/os` | `crates/model/tests/os_code.rs` |
| Memory and speed on pretend boards (2026-12-25) | 15 MB. From macOS saying which app is in front to the app layer being there: 0.5 ms, or 13 ms for Chrome with its site |
| The user's keyboard and pedals (2026-12-25, the first 18 minutes) | 3,079 scans in a normal second, as with the old host. Never under 1,797, also while every file was read; the old host was never under 2,033 in 5 hours. The slowest seconds are the keyboard's own checks, once a minute, and the slowest of all came after `arc savetest`. An app switch took 4 to 14 ms, USB included, and Chrome 33 and 70 ms, as its site is read first |
| `arc savetest` on that keyboard (2026-12-25) | passed: 3,076 scans a second normally, never under 1,998 during a save, and 2,570 while it's copied to the other half. An edit showed after 84 ms, its files were there after 4.5 s and on the other half after 36 s. Afterwards `layers.json` was the same as before, byte for byte |

**Not checked on a real board yet:** what the pedals and WLED show, sleep and the screensaver, the meeting keys, and a cable that's pulled out during a save.

## Different from the old host on purpose

| What | Old host | arc-host |
|---|---|---|
| A save | to the computer's files, then synced and merged | to the keyboard, change by change |
| Chrome | its own layer first, the site's 160 ms later | the site's layer first |
| WLED | three requests a second, and a change that failed was lost | one a second, and it's tried again |
| A strip that another computer left asleep | stays asleep | shows the preset that WLED itself starts with |
| The keyboard says that it sleeps or wakes, and the packet gets lost | the strip stays as it was | the keyboard's next word on it, within 2 s, puts it right |
| Settings, picks and backups from before | | not brought over: what counts is on the keyboard, and picking one is one click |
