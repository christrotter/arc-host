# The service

`arc-service` is the background program, and the only thing that touches a board. `arc` is the command line for it, and `app.md` has the app. Built in phase 2 and tested on pretend boards, and in use on the user's own since 2026-12-25. What hasn't been checked on those is at the end.

| Crate | What's in it |
|---|---|
| `engine` | the boards: finding them, reading their setups, app layers, saving. It doesn't know the OS: USB and the computer are interfaces |
| `flash` | what a firmware build is, and what putting it on a board does. No I/O |
| `os` | everything that's different on another OS: raw HID, the app in front, Chrome's site, permissions, login, the socket. `crates/os/macos` has the app's `Info.plist`, launchd's file and the meeting helper |
| `service` | the program: the engine with WLED, the meeting keys, folder copies, the logs and the API |
| `view` | what the app shows of a setup, and what its edits mean. No I/O |
| `client` | the way to the API, for `arc` and the app |
| `cli` | `arc` |
| `sim` | pretend boards that keep to the firmware's rules |

## Rules

### Boards

- **Each board that's plugged in has its own session,** with three threads: one reads, one tells it things, one keeps its files. They end when it's unplugged, and the service waits for them before it ends. A keyboard has a fourth, for the text that it prints ("Files on the computer" below); nothing else depends on that one.
- **A keyboard is known by its left half's serial,** whichever half has the cable. The pedals are known by the serial they have on USB.
- **"In use" is a flag on a session.** It's the keyboard that the user picked, if it's there; else the one that's in use already, the only one, or the last one. Any other is told that it isn't in use, and has no app layer. All that changes a keyboard takes its id, so one that isn't in use can be edited, saved to and played on as well.
- **One order at the start:** who it is, its halves, its layers and keycodes, its storage, its files. Only then does it get an app layer. For the first 5 to 7 s the firmware refuses everything about files, as if it had no storage; that only counts as trouble after 10 s (`Timing::storage`).
- **The service leaves the boards alone while the old host runs,** and looks for that every second. `arc-service --only SERIAL` uses one board anyway, for a bench board, but never the one that the old host uses.
- **The keyboard is told that the computer is there only while the service works.** A thread that hasn't shown a sign of life for 10 s stops that.
- **At most 500 file requests a second,** one at a time. The keyboard still scans over 2,300 times a second then.

### Saving

The design is in `plan.md`, "Saving". What a save does:

1. If the keyboard's files changed under us, they're read again first.
2. The changes go in, or are all turned down if one of them can't.
3. The edit shows at once, if it's 64 cells or fewer. `wire::memory` works out the cells.
4. `layers.json` is written, `layers.bin` right after it, then `profiles.json`. Only what changed is.
5. If the keyboard's own settings changed, they're written last, and the keyboard starts again to go by them. It can't type for a few seconds then.
6. If that fails, the old files are put back and the edit is taken back.

The steps are the same for every firmware but for 3, 4 and 6, which are for firmware before 6.0. The notes here are about that too. The next section has what 6.0 does instead.

- **A save that needs both setup files leaves a note on the keyboard,** `arc-save.json`, until it's done. If the cable is pulled in between, the next computer finds the note and puts the old `layers.json` back.
- **The note doesn't have the keyboard's own settings.** A cable that's pulled in the moment between the files and those (about 10 ms) leaves the files saved and the settings as they were. The app then still lists them as unsaved.
- **An edit whose files never came is taken back,** a minute after the next computer sees it.
- **Every 5 s the service checks** that the keyboard has what it should, and uses it.
- **The computer keeps copies of the files,** so it doesn't read them each time. It uses one only if the keyboard says that it has exactly that file.

### Firmware 6.0

It has a file for each layer, whatever turns the layer on, and `setup`, which lists the ones that count (`layer-files.md` in the firmware). The code is `crates/engine/src/whole_layers.rs`.

- **A save sends the layers that changed, whole, and they show at once.** Then it writes their files, and `setup` last. A save that's cut off anywhere leaves the old setup, so there's no note and nothing to undo.
- **If the named keycodes get other numbers,** nothing is sent ahead. The keyboard changes to all of it once `setup` is there.
- **An app switch is the same packets,** with `_APP` as the layer.
- **Putting right:** the keyboard gives a checksum for each layer. One that isn't what its file says is sent again, without a save.
- **`LAYERS_RESET` on the keyboard** puts its own layers back as they were made. App layers stay, as they do with Reset in the app.
- **The pedals take the same packets from their firmware 2.0 on,** with the pedals' part of each layer: all of the keyboard's own layers when they're plugged in or the setup changes, and the app's with each switch. They keep the keyboard's own. The code is `crates/engine/src/pedals.rs`. Older pedals still get one block, and either works with either keyboard firmware.
- **The first time a keyboard has 6.0** the files are made from `layers.json` and `profiles.json`. Those stay as they are and aren't written any more, so older firmware brings back the setup of that day.
- **A backup has one file, `setup.json`,** with all of it. A backup from before 6.0 can still be restored.

What a person notices:

- An animation on a led plays whatever layer the led's colour comes from.
- A layer of the keyboard's own can have everything that an app layer can, and the other way round, but for what's in `GAPS`.
- `WHITE` is white. A key that showed the base effect because of that name still does, and says so in the app.
- Holding the second thumb key while plugging in leaves out app layers too.
- With pedals 2.0: a pedal's led can be off or show the base effect, on any layer. The lights between the pedals have the layer's colour as it's set in the app, where they had the one built into the pedals.

### The computer

- **The app in front:** macOS says when it changes. For Chrome, the site is read before anything is pushed, so its layer is the first one, and then every 100 ms while Chrome is in front.
- **The service never makes macOS ask for a permission** until an app or the user asks for it (`allow` below). The local network is the exception, as nobody can ask about that one (`macos-permissions.md`).
- **WLED's address is the one on the keyboard,** in the old host's settings there. The strip shows the keyboard in use only.
- **It sleeps with the keyboard, over the same time.** From firmware 6.4 the keyboard says how long falling asleep and waking take. The sparkle then replaces the strip's look led by led (WLED's blending style 1, from its version 16; an older one fades). With older firmware both take 2 s.
- **How WLED is** comes from what it answered last: fine, a warning if it was slow or has just started again, or trouble with the reason.
- **For WLED the newest wins.** One thread keeps what the strip should show and what it hasn't been told. What fails is tried again every second. Each second it also looks whether WLED has started again, or lost the meeting keys' colours.
- **The keyboard is told the computer's volume** on each change and every 2 s, for encoders that show it (from firmware 6.7). It isn't logged. How it's read: `docs/other-os.md`, "The volume".
- **The meeting keys** are worked by the old host's helper, `arc-meeting`. It's started again if it ends. Without Accessibility it only finds a Google Meet.
- **How the trackballs move is recorded** while the keyboard's setting for that is on (from firmware 6.6, `trackball-care.md`). It isn't in the log. Days are the computer's own, not UTC.
- **If a part fails, the whole program ends,** and macOS starts it again.

## What it can't prevent

Both come from the firmware, and the old host has them too. The second is only there before firmware 6.0.

- **The other half gets a save's files about half a minute later.** If the cable moves to that half sooner, the older setup is there.
- **A power cut between `layers.json` and `layers.bin`,** within the same second, starts the keyboard with its built-in layers. The next computer with the service puts that right.

## Files on the computer

| In `~/Library/Application Support/arc-host` | |
|---|---|
| `settings.json` | what `arc settings` shows |
| `boards.json` | the keyboard that's picked, the last one in use, and what the pedals said about themselves |
| `backups/<board>/` | the last 25 setups of each keyboard, for Restore. `keyboard.json` in there is made by the service, and has the keyboard's own settings |
| `templates/` | each version of a template that a keyboard came with, to tell the user's changes from those of a later one |
| `copies/` | files that keyboards have, by their crc |
| `firmware/` | the firmware files that the user has opened |
| `flashes/` | what a half was set to, from before its firmware is written until it's back and set the same, and which new half was begun |
| `trackball/<board>/` | how the keyboard's trackballs moved, by day, what came of each day, and the cleanings (`trackball-care.md`) |
| `telemetry/telemetry.csv` | each second of a keyboard as it counted it, with the old host's columns. A file is full at 5 MB and gets a number |
| `scans/<board>/2026-12.csv` | how the keyboard was in each minute, a file for each month: the least, middle and most scans in a second, how many seconds were under 1,000, the longest scan, and what its storage and the link to the other half did. A line from before 2027 has 11 columns, and then 17. When the service starts, it reads from the seconds what's missing here |
| `days.jsonl` | what happened on each day, a line for each of the last 1,000: errors and how often WLED stopped answering, and for each keyboard its saves and how long they took, how often it came back, its errors, the seconds that it was there and awake (`used`), how many of those with each app layer, and how many keys were pressed, never which (`keys`). It's counted as the log is written. What's missing when the service starts is counted from the log, except for the seconds and the keys (`crates/service/src/days.rs`) |
| `not-at-login` | the login that the service may run in, while "Start at login" is off |
| `wled-awake.json` | what the strip showed before it went to sleep, while it sleeps |
| `service.sock`, `service.lock` | the API, and that there's only one service |

| In `~/Library/Logs/arc-host` | |
|---|---|
| `service.jsonl` | what happened, one JSON object on each line. Never a site's name |
| `savetest.jsonl` | each `arc savetest` |
| `build.jsonl` | all that each build said, as lines like those of `service.jsonl` |

Times are UTC. A file that reaches 5 MB gets a number, as the app reads no more than 8 MB of one. Two settings say how much there may be, in MB, 20 to 10,000 and 250 unless it's set:

- **`logSpace`** is for all logs together. When they're full, the file goes that was written to the longest ago.
- **`metricsSpace`** is for `telemetry/`, `scans/` and `days.jsonl`. The oldest seconds go first, and their minutes stay. Only without older seconds do the oldest months go. A day is about 9 MB of seconds and 150 KB of minutes, so 250 MB has about three weeks of seconds and a year of minutes. "Delete logs…" leaves all of it.

The trackballs' recordings have their own limit (`docs/trackball-care.md`).

A line of `service.jsonl` has a `time`, a `level`, its `tags`, the `board` if it's about one, a `text`, and fields of its own:

- **Levels:** `error` is something that failed, `warning` is something that isn't as it should be but goes on or may come right by itself, `info` is what normally happens, and `debug` is only for finding a fault.
- **Tags** say what it's about: `layers`, `saving`, `boards`, `pedals`, `haptic`, `trackball`, `storage`, `wled`, `meetings`, `firmware`, `build`, `service`, `app`. A new one is added to `Tag` in `crates/engine/src/desk.rs` and named in `crates/service/src/log.rs`. The app lists what it finds in the log.
- **App layers going to a board are `debug`,** and always there: they're most of the lines, but a day of them is about 160 KB.
- **What a keyboard prints is there too,** with `isPrinted`: the text that `qmk console` shows, from every keyboard that's plugged in. `crates/wire/src/console.rs` knows the lines, and `log_printed` in `crates/service/src/hub.rs` gives them their levels:

  | The line | Level | Tags |
  |---|---|---|
  | `selftest: …` with a failure / all ok | `error` / `info` | `boards`, `haptic` |
  | `chip: …`, from firmware 6.2: what the haptic driver, the trackball's sensor and the flash chip of each half say. One that ends in `FAULT` / any other | `warning` / `info` | `boards`, and `haptic`, `trackball` or `storage` |
  | `stuck: …`, from firmware 6.13: a half's main loop stopped, or had before its last reset, and the address where. The firmware's `claude-tools/stuck-where.sh` turns that into a line of its code | `error` | `boards` |
  | `inputtest: …`: a possible short or a switch on the wrong side / started, ended, a half is done / one more key | `warning` / `info` / `debug` | `boards` |
  | `Raw-hid: received unexpected type …`, and the bytes after it | `warning` | `boards` |
  | `Layer changed to: …`, only with `debug` on `keyboard` or `all` | `debug` | `layers` |
  | `Raw-hid: Send WLED layer data: …`, only then too | `debug` | `layers`, `wled` |
  | `matrix scan frequency: …`, each second, only then too. `telemetry.csv` has it anyway for the keyboard in use | `debug` | `boards` |
  | any other | `debug` | `boards` |

  - **Lines that say which keys are pressed are never logged.** QMK prints those only when its own debugging is on.
  - **`qmk console` takes the text for itself alone.** The log says "someone started qmk console", and has none of the text until "qmk console closed, resuming logging". Each is there once, not for each keyboard. macOS tells the service nothing about it, only that no text comes. So after 2.5 s without any, though a keyboard prints every second, the service tries to open the text once more, and is refused if somebody has it. Then it only looks every 3 s whether that has ended. Another program that does the same, such as QMK Toolbox, is called `qmk console` too, as macOS doesn't say which one it is.
- **The setting `debug`** adds what would be too much for every day: `service` for each request to the API (its name, not what's in it), `keyboard` for what the keyboard in use says, when it changes, or `all`.

## The API

A Unix socket that only this user can open. A request is a JSON object on one line with an `id` and what to `do`; the answer has the same `id`, and `ok` or `error`.

| `do` | With | Answers |
|---|---|---|
| `status` | | the boards, whether a pedal is in its bootloader (`inBootloader`, also in the `boards` event), what's in front, WLED, the settings, what's allowed, the folder copies, where the logs are, the version, and the `build` of the app that it's in |
| `watch` | | the same. From then on this connection only carries events |
| `setup` | `board` | the keyboard's `setup`, and the `problems` in it |
| `check` | `board`, `changes` | the `problems` there would be, and whether the keyboard `restarts` for it. Nothing is saved. It's turned down as a save is, with `refused`, if the changes break something |
| `save` | `board`, `changes` | the same, once the keyboard has it. Like `check`, it says with `restarts` whether the keyboard starts again for it |
| `pick` | `board`, or null | the boards |
| `backups` | `board` | their `time` and `files`, and how many `changes` each would make. That's null for one that can't be read |
| `restore` | `board`, and `time` or `folder` | as `save` |
| `settings` | `change`, if there's one | the settings: `folder`, `firmware` (the firmware's folder), `logSpace`, `metricsSpace`, `debug` (`off`, `service`, `keyboard` or `all`), `trackballDays` (7 to 365 until a ball is due for cleaning, or null for no reminder), and `app` for whatever the app keeps there |
| `space` | | how much there is of `logs` and of `metrics`, in bytes |
| `trackball` | `board` | whether it `records` (`on`, `off`, `cannot`, or null while it isn't there) and that in `words`, which of them it was last set to record (`recorded`), how each of its `balls` is since its cleaning, its `days` and `marks`, and how big the `recordings` are |
| `mark` | `board`, `what` (`cleaned`), `balls` (`right`, `left`), and maybe a `date`, today without one | the same as `trackball` |
| `unmark` | `board`, `mark` as it's among the `marks` | the same |
| `wear` | `board` | for each of the `balls` how much worse it rolls than when it was clean: its `measures`, with a point for each day, what else changed, and a typical `flick` |
| `scans` | `board`, and maybe `from` and `to`, in seconds since 1970 | how the keyboard was in that time, or in all of it: at most 1,000 `points`, each with the least, middle and most scans, the seconds `under` the `floor`, and more. `every` is how many seconds a point is, and `first` when the first ever was. For an hour or less each second is a point, if `telemetry.csv` still has them |
| `marks` | `board` | what happened that its scans can show, from the log as far back as that goes: `at`, `what` (`save`, `install`, `error` or `layer`, an app layer that got to it), `words`, and how many `ms` it took |
| `days` | `board`, and maybe how many `days` (14) | a line for each of the `days` until today: `saves`, `saveMs` (one, on average), `reconnects`, `errors`, `dropouts` (of WLED), `used`, `keys` (how many were pressed, from firmware 6.16), `under` (seconds under the `floor`), and from the trackballs `mm` and `clicks`. What isn't known is null or missing. And how many `seconds` each of the `layers` was there in all of them |
| `exportScans` | `board`, `folder` | the new `folder` in there that has the minutes, a file for each month |
| `exportTrackball` | `board`, `folder`, and maybe `recordings: true` | the new `folder` in there that has the days and the cleanings, and the recordings if asked |
| `deleteRecordings` | `board` | the same. The days and marks stay |
| `clearLogs` | | nothing. All logs are deleted, those of `arc savetest` too |
| `allow` | `what`: `site` or `control` | `yes`, `no`, `not asked` or `not running`, after the user has answered macOS |
| `look` | `board`, `layer`, `changes`, and maybe `saved`, `isSaving`, `edit` and `open` | all that the app draws of that layer, and the `changes` with the edit in them. Nothing is saved |
| `find` | `board`, `text`, `changes`, `saved` | `found`, at most 40: where each is (`at`), its `title` and `words`. Keys on every layer, by what they do, what's on them or what they're called, then keycodes and the keyboard's own settings |
| `about` | `board`, `changes`, `saved` | the keycodes, colours, animations and haptics to pick from. A keycode with `hold` does that while it's held, and something else when tapped |
| `keycode` | `board`, and `text`, or `key` and `held` | the keycode for what the user typed or pressed |
| `play` | `board`, `effect`, and maybe `half` | nothing. The keyboard plays that haptic |
| `play` | `board`, `motor`, as the setting has it | nothing. Both halves play the keys' haptic as such a motor would, and keys do for 30 s. From firmware 6.3 |
| `demo` | `board`, `on`, and `which` (`animations`, which it is without one, or `wave`) | nothing. The keyboard shows that until a key is pressed: its animations in turn, or a rainbow over every led (from firmware 6.12). One that isn't in use does it alone, without the pedals and WLED. A board's `demos` has what it can show, and why one can't be started, and `demo` which one runs. Before 6.12 nothing happens while the keyboard sleeps |
| `wled` | `address` | how the WLED there is: `state` (`fine`, `warning` or `trouble`), `why`, and `words` about it. Nothing is saved |
| `findWled` | | the addresses of every WLED on the local network, such as `wled-desk.local`. It takes 3 s |
| `recent` | | the last 40 apps and sites that were in front |
| `note` | `text`, and `level` (`error` or `info`), `error` without one | nothing. It's in the log, as the app's |

- **A board** is its id. `status` gives that and the serial, its `stage` (`starting`, `loading`, `ready`, `restarting`, `flashing`, `writingOther`, `trouble`), its `name`, what its two `sides` are called, the side that the cable is in (`usb`), `demo`, `trackballsDue` (what they're called, null for the pedals), and `facts` about each side. `products` has the name of each kind, also without one plugged in.
- **A change** is `{"layer": "_NAV", "part": "R_R1_C4", "field": "key", "was": null, "now": "KC_F9"}`. Without `part` it's the layer's own field, and without `field` the whole app layer. `{"keycode": NAME}` and `{"animation": NAME}` work the same way, `{"keyboard": NAME}` is one of the keyboard's own settings, and `{"template": true}` is what the setup was made from. `was` is what the app showed when the edit began.
- **`look` is one step of the app's editing.** `edit` is what the user did, such as `{"do": "set", "at": PLACE, "path": …, "now": …}`; `crates/wire/src/files/edits.rs` has them all. `saved` is what has been saved since the app got its list, and `isSaving` says that a save is running. Without that, changes that the keyboard has already are left out of the answer's list. `open` is what the editor is for: `"layer"`, `{"part": NAME}`, `{"ball": "left"}`, `"keyboard"` for its own settings or `"wled"`. With `keycode` the answer has that one's editor too, next to what's open. An edit `{"do": "new", "typed": …}` makes one, under a name that the core finds, and the answer has it. The answer is `Look` in `app/ui/src/types.ts`. In it, a section's `column` says where in the editor it goes, a row's `otherwise` is what it would be without a value of its own, and `screen` is what the keyboard's screen calls the layer.
- **Bringing back a backup and upgrading a template are edits too,** `restore` (with `time` or `folder`) and `upgrade` (with `take`: the places where the template wins over the user). What they change is unsaved until the user saves it.
- **An unplugged keyboard still has a `look`,** if the service has read it since it started. Saving needs the keyboard.
- **A save is turned down if it breaks something:** a value that the boards can't use and that wasn't there before. What was broken already doesn't count, as new firmware can do that to a good setup. So nothing but the keyboard's own `setup` lists it, and `look` marks it on its key. `problems` in a `look` are only what the changes break, and `leftOut` is what a copied layer couldn't have.
- **A save that's turned down** also has `refused`: which places, why, and for one that another computer changed, what's there `now`.
- **Events:** `boards`, `setup`, `moved` (how far a file is), `saved`, `pushed` (an app layer, and how long it took), `telemetry`, `trackball` (something new is recorded of that board, at most once a second), `front`, `meeting`, `wled`, `copies`, `settings`, `install`, `writingOther` (how far the other half is), `building`, `buildLine`, `bare`. An app that doesn't read them is dropped after 1,000.
- **Only the app asks for what flashes,** after a click. `arc` has no command for it.

For firmware, which `firmware.md` is about:

| `do` | With | Answers |
|---|---|---|
| `firmware` | `board`, or nothing for a new board | what can go on it: `id`, `title`, `words`, `isOn`, `isOlder` (than what the board has) and `isOpened` (from a file) |
| `openFirmware` | `text`, of a firmware file | its `id`. It's kept from then on, until `forgetFirmware` |
| `makeRelease` | `firmware` | a firmware file's `name` and `text`. The app has no button for these two any more |
| `lookOver` | `board`, `firmware` | what the user should know first: `words`, whether it `stops` the install, and `isKnown` if the page says it already |
| `install` | `board`, `firmware`, `accepted`: the words that the user was shown | nothing, and it begins. `install` in `status` says how it goes, with its `steps` and how many are `done`, and how it `ended` |
| `stopInstall` | | nothing. If none runs, the user has seen how the last one ended |
| `build` | maybe `pedals` | nothing, and it begins. `building` in `status` says how it goes, and which `version` it made. `stopBuild` ends it |
| `template` | | the template's `version`, and what the `next` one can be |
| `releaseTemplate` | `board`, `kind` (`patch`, `minor`, `major`), `note` | the new `version` |
| `bare` | `firmware` | nothing, and it waits for a new board. `bare` in `status` says how it goes. `writeBare` writes it, `stopBare` ends it |

## The command line

`arc help` lists what it can do. With `--json` it prints the service's answer as it is, for scripts. `ARC_HOST_SOCKET` names another service's socket.

`arc savetest SERIAL` is the check for the scan rate. It saves another colour for the top left key, puts the old one back, and fails if the keyboard had under 1,000 scans in more than two seconds in a row, or ever under 800. However it ends, the old colour is back.

## Trying it

| | |
|---|---|
| without a board | `cargo run -p service --example pretend [FOLDER [CASE]]` runs the service on a pretend keyboard and pedals, and prints the `ARC_HOST_SOCKET` for `arc` and the app. `CASE` is a folder with a setup, like those in `crates/wire/tests/cases`. Typing `unplug keyboard` or `plug keyboard` does that, also with `pedals`, or `second` for another keyboard. `press keyboard` presses a key, and `roll keyboard` rolls its right ball. It asks this computer for real: `allow` brings up macOS's own question |
| as an app | `tools/bundle-macos.sh` builds `target/bundle/Arc Host.app` with the app, the service and `arc`, signed. With `install` it goes to `~/Applications` |
| on a bench board, beside the old app | `arc-service --only SERIAL`, from that app |

### In place of the old app

1. `tools/bundle-macos.sh install`, then `arc service on`, or "Start" on the app's Settings page. Either also starts a service that has ended. `arc` is in `~/Applications/Arc Host.app/Contents/MacOS`; a link to it works too.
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

The user checked the rest on theirs (2026-12-25): the pedals and WLED follow the layers, sleep and the screensaver, and the meeting keys.

**Not checked on a real board yet:** a cable that's pulled out during a save, and from phase 4 a change to the keyboard's own settings, with its restart, and the demo.

## Different from the old host on purpose

| What | Old host | arc-host |
|---|---|---|
| A save | to the computer's files, then synced and merged | to the keyboard, change by change |
| Chrome | its own layer first, the site's 160 ms later | the site's layer first |
| WLED | three requests a second, and a change that failed was lost | one a second, and it's tried again |
| The mouse layer on WLED | lit while a ball moves, pulsing while it's locked on | only while it's locked on (the user, 2026-12-29) |
| A strip that another computer left asleep | stays asleep | shows the preset that WLED itself starts with |
| The keyboard says that it sleeps or wakes, and the packet gets lost | the strip stays as it was | the keyboard's next word on it, within 2 s, puts it right |
| Settings, picks and backups from before | | not brought over: what counts is on the keyboard, and picking one is one click |
