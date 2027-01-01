# arc-host plan

The app, sync and flashing for the arcboard mk22 keyboard and arcpedals mk2 foot pedals, rebuilt from scratch. It replaces `~/git/qmk-hid-host` (the "old host" and "old app" below) and talks to the same firmware.

Written 2026-12-24 from the code at qmk-hid-host `7a2f731` and firmware 5.48.1. The core, the background service and the command line are done, and the service has run the user's keyboard and pedals since 2026-12-25. The app has its keyboard page, in daily use since the same day, and everything else is built. A keyboard and the pedals have been flashed from it. Keep this file current: tick a phase off when its "done when" holds, and write down what changed on the way.

## Goals

- Everything needed to configure the keyboard works from an app: keys, layers, leds, haptics, trackball, pedals, sync, flashing.
- A separate background service does all the HID and OS work. The app is only its face.
- macOS first, Windows next, Linux possible. Rust is the backbone.
- As good to use as the old app, which is the design to start from. Visual themes, and "pick an app to customize", are basics, not extras.
- One kind of layer. The old app treats base layers and app profiles as different things, so each feature was built twice or forgotten once.

## Status

| Phase | State |
|---|---|
| 0. Spikes | done 2026-12-24 |
| 1. Core | done 2026-12-24 |
| 2. Service | done 2026-12-25: `arc savetest` passes on the user's keyboard, and the user says it all works. It has been their daily one since |
| 3. Keyboard page | done 2026-12-25: the user has it on their keyboard and says it all works. Built again on 2026-12-31, in 3D, from the UI review: the user has tried it and says it works |
| 4. Rest of the app | built 2026-12-25 and tested on pretend boards. Done again on 2026-12-31 from the UI review (`ui-review.md`). The user's full pass is next |
| 5. Flashing | done 2026-12-26: the user has flashed both halves of a keyboard and both pedals from the app |
| 6. Package, move both Macs, retire the old app | begun 2026-12-25: the package, updates and the icon at login are built. Moving the Macs is next |
| 7. Firmware cleanup | being built, on `phase-7` branches |
| Windows | on hold, see its section |

## Decided (the user, 2026-12-24)

| Decision | What it means here |
|---|---|
| New repo, same keyboard protocol | the firmware, its HID packets and the files on the keyboard are a fixed contract until phase 7. No phase before that needs a firmware change |
| Old app work has stopped completely | no features and no fixes in qmk-hid-host. It stays installed as the daily app, and the way back, until phase 6. Faults in it are only a list of things not to rebuild (below) |
| Windows waits | it's for a friend, not the user. No Windows code now, only the few rules that keep it cheap later |
| Home base goes, the need behind it stays | one of the user's computers runs the app but can't keep or commit changes. Changes made there must be saved to the keyboard |
| "When" has a fourth kind, "the trackball moves" | it's what turns the mouse layer on. A base layer's "when" is shown in the app but not edited, because it follows from the keys and the automouse |
| Node is fine for the UI | it builds the TypeScript and React app and is never part of the installed one. On this Mac since 2026-12-25 (Homebrew) |

## Saving: the keyboard is where the setup lives

This replaces home base and away.

- **Every computer works the same way.** There is no home base, no switch and no "which Mac is this" question.
- **Save puts the change on the keyboard.** The next computer it's plugged into reads it from there. The user moves the keyboard between computers with a USB switch, so a disconnect is normal and can come at any moment.
- **A computer needs only the app.** No repo, no git, no folder to choose.
- **App layers are saved the same way.** In the old app they were saved on the computer first and then backed up to the keyboard.
- **With the keyboard unplugged,** edits stay unsaved in the app and can be saved when it's back.
- **Optional: "also keep a copy in this folder".** After each change, and on connecting, the service writes the keyboard's setup to a folder, for git history. It goes one way only: the app never reads the folder back unless asked to restore from it, and never commits.
- **Backups:** the last 25 versions per board, in the app's own data folder. They're used only by Restore, never as a source, so an old copy can't overwrite the keyboard.

**Why this also means fewer conflicts:** the app sends a save as a list of changes ("`R_R1_C4` on NAV becomes Copy"), and the service applies them to what the keyboard holds now. Nothing merges whole files. A question comes up only if the same part was changed on another computer after this edit began.

**Tests for it.** The first two are in `crates/engine/tests/all/saves.rs` and pass:
- Two services with separate data folders and one pretend keyboard: change a key on the first, move the keyboard, and the second shows it. Neither has a folder set.
- The keyboard is unplugged halfway through a save: it ends up with the old setup or the new one, never a mix.
- By hand in phase 6: a change made on the second Mac shows up on the first, and in its folder copy.

## The pieces

A fuller diagram is in `docs/architecture.md`. The service is described in `docs/service.md`, and the app in `docs/app.md`. Keep them in step. What people check by hand, on their own computers, is in `docs/testing/`: a page for every OS and one for macOS.

```
  App (window, tray)      Command line      Browser extension (later)
          \                    |                   /
           +------------- local socket -----------+
                               |
                 Background service (Rust)
        core: layers, keycodes, sync, packets, flashing
        OS layer: focused app, picker, drives, autostart, sleep
                               |
                           raw HID
                  keyboard(s)  ·  foot pedals
```

- **The service** is the only thing that touches the keyboard. It starts at login with no window.
- **The app** shows state and sends requests. It holds no keyboard knowledge: every check, name and default comes from the core. Closing or crashing it doesn't affect the keyboard. It asks the OS only which apps run and whose window the user clicked, for "Add an app".
- **The command line** uses the same API and replaces the old Swift and Python test tools. It has no flash command.
- **The API** is a Unix socket open to this user only, with events, so nothing polls files. The old app and host used 27 JSON files. It isn't a localhost port: this API can rewrite keys and start flashes, and any web page can try a localhost port.
- **The service accepts a flash only from a button press in the app.** A person always starts one.

```
crates/   model     layers, parts, keycodes, templates            (no I/O)
          wire      packets, layer files, app layers             (no I/O)
          view      what the app shows, and what its edits mean   (no I/O)
          engine    board sessions, app layers, saving, later flashing
          os        the same functions on each OS; macos/, later windows/ and linux/
          service   the background program: the rest, and the API
          client    the way to the API, for the app and arc
          cli       the command line, arc
          sim       pretend keyboards and pedals
app/      Tauri shell and web UI
devices/   themes/   palettes/   docs/
```

**The app is Tauri 2 with TypeScript and React.** Its own process is Rust, themes are easy, and the board, forms and popovers are routine web work. The logic is in the core, so the UI can be replaced. The keyboard is a 3D model and the pedals are SVG, as `docs/board-view.md` says.

## One kind of layer

The full data model, and how it maps to today's files, are in `docs/data-model.md`.

There is one entity, a **layer**. A base layer and an app profile differ only in *when* they apply.

```
Layer
  name, label, colour
  when:      always | a key turns it on | the trackball moves | this app or site is in front
  settings:  animation, trackball, haptics
  parts:     "L_R1_C1", "L_RING", "PEDAL_L_TOE", ...
               each: key(s), led(s), animation, haptic
```

- One list in the app with a "When" column, one editor, one Reset, one set of colours.
- Fields are a closed list in Rust. Where a layer is turned into packets, every field must be handled or the code doesn't compile.
- A test runs every field on every kind of layer. If today's firmware can't do one, the gap is declared in one table with the reason, and the app shows it. That table is phase 7's work list.
- One named keycode table, generated once into Rust. The app gets its types and names from the core, not from a copy.

Two names for the same thing are how the old split began. In code and in the app, say "layer" and "app layer", not "profile". "Profile" is only for the packet and `profiles.json` of firmware before 6.0.

**What was built twice in the old firmware and app**, as a check that the new model covers it: encoder colours, wing panel colours, led animations, trackball, haptics.

## Limits to hold to

| | Limit | Old host |
|---|---|---|
| Keyboard scan rate during background work | at least 1,000/s in every second; 800 only in a burst of 1-2 s | checked by its `savetest` |
| A saved edit on both halves | under 1 s | under 1 s |
| Service memory | under 25 MB | 16 MB |
| Window open | under 0.5 s | 0.44-0.53 s the first time, 0.01-0.02 s after that |
| App switch to keyboard updated, from macOS saying so to the keyboard's ack | no slower than the old host | 17 ms (7-27). For a site in Chrome, Chrome's own layer comes first and the site's 160 ms later |

## Phases

### 0. Spikes

Small throwaway tests, run on 2026-12-24 (macOS 27.0.1, M3 Pro). The code is in `~/git/arc-host-spikes`, not here, because its test data comes from real layers.

| Spike | Question | Answer |
|---|---|---|
| macOS permissions | can a separate background program hold Accessibility, and Automation for Chrome, itself? Do they survive a restart and an updated build? | **Yes, both,** with no app running. They lasted over a restart of the Mac, where the service came back by itself at login, and over updated builds. Raw HID and app switches need no permission. So macOS starts the service, not the app. Detail: `docs/macos-permissions.md` |
| Board view | does the 8-bit board look right and stay smooth in Tauri on macOS? | **Yes.** The user: it looks right (2026-12-24). 60 frames/s with every led animating, and 16 ms to switch layer. So Tauri stays. Detail: `docs/board-view.md` |
| Baselines | how long does the old app take from an app switch to the keyboard's ack, and to open its window? | in the limits above |

**Done when** each has an answer: done. The test app and its permissions are gone from this Mac.

Rust is installed (Homebrew, 1.100). Tauri is at 2.13.1, which needs 1.92 or newer.

### 1. Core

`model` and `wire`, the keycode table, and reading and writing the current files. No I/O, so all of it is tested without a keyboard. Its rules, its tests and what it does differently from the old host on purpose are in `docs/core.md`.

- It reads and writes the on-keyboard files as they are now: `layers.json`, `profiles.json`, `layers.bin` (format 4) and the names and factory files. Fields the new model doesn't use stay, `homeBase` included, because the old host still reads these files.
- The new model sits above them. `layers.json` and `profiles.json` become one list of layers when read, and are split again when written.
- It supports keyboard firmware 5.48 and later and pedals 1.7 and later only. The layers overlay, the older `layers.bin` formats and everything for firmware without `_IDENT` are left out.
- It also makes and reads the packets for live edits, the older pedals' block, files on the keyboard and `_IDENT`.
- What it makes is compared with what a copy of the old host makes from the same files. That test lives outside both repos, in `~/git/arc-host-spikes/reference`, because it uses real files. Run it after a change to `wire`, until phase 6.

**Done when** the user's real files go in and come out byte-identical, `layers.bin` and every profile's packets match the old host's, and the every-field-on-every-layer test passes: done. Over 2,000 made-up setups match as well, and every older version of the user's files on this Mac also comes out as it went in. **The user** checks nothing.

### 2. Service

Board sessions, focused app, pushing app layers, saving, clock, heartbeat, the pedals' relay, WLED, meeting keys (the old Swift helper is kept, speaking the same lines), sleep and screensaver, telemetry; the command line; the pretend boards. How it works, its rules, its API and how to run it in place of the old app are in `docs/service.md`.

Decided on the way:

- **Nothing is imported from `~/Documents/qmk-hid-host`.** What counts is on the keyboard already. The old folder only has backups, which keyboard was picked (one click), and this Mac's copies.
- **The boards may only be used by one host.** The service lets go of them within a second when the old host starts, and takes them when it ends. So changing over, and going back, is only a matter of quitting or opening the old app.
- **The keyboard's sleep comes from its layer state packet too,** every 2 s. The old host only knew it from one packet, which could get lost.
- **WLED needs macOS's Local Network permission,** which nothing can ask about or check (`docs/macos-permissions.md`).

**Done when** it can replace the old host for a day on macOS, `arc savetest` passes on a real keyboard (it did on 2026-12-25), and the saving tests above pass (they do). **The user** runs it for a day: `docs/service.md`, "In place of the old app".

### 3. Keyboard page

The board view, the one layer list, the key editor, the app picker (crosshair, running apps, recent apps), themes. How it works, how to build it and how to look at it are in `docs/app.md`, and the board in `docs/board-view.md`.

- Themes are data: fonts, shapes and colours. A new theme is a new folder with no code. **There's one picture of the boards, as System has it,** in every theme and palette (the user, 2026-12-27): shapes, colours and letters. Only light and dark differ. What themes could set there is gone from the app, and with it 8-bit's boards of big pixels.
- **From 2026-12-26 they work as Winamp's skins did** (the user): a folder can also have style rules and pictures, and start from another theme. The user's own are read while the app runs, so an LLM can make one from a picture while the user watches. `docs/themes.md` is the guide, and `tools/theme.mjs` takes the pictures and finds text that's hard to read. 8-bit was the first: VT323 was ragged at every size it had, so it has Departure Mono now.
- **From 2026-12-27 the look is three choices** (the user): a base theme, then light or dark, then a palette. A palette has a name and three colours, `base`, `main` and `spark`, with `paper` and `second` if they're wanted. Every other colour is worked out from them so that it can be read. A theme comes with palettes of its own, any palette goes with any theme, and the user's own are files that the Settings page makes. Art deco locomotives is the theme that shows it. "Keyboard palette" was a theme before and is a palette now, and who had it on gets 8-bit with that palette.
- **From 2026-12-31 the keyboard is in 3D, and an editor fills the page** (the user, UI review). It took the place of the flat keyboard and the popover, with no switch between them. `app/ui/src/board/` stays for the pedals until they have a model too. What was decided and what's left is in `ui-review.md`. From 2027-01-01 "Print colours" is on that page, to try out what to print the keyboard in (`docs/board-view.md`).
- Carried over, as it worked: unsaved edits that never block, one Reset.
- White is offered as numbers, never as the name `WHITE`: by name it shows the base effect (`docs/core.md`, "Led numbers that aren't a colour").
- Closing the window hides it.

Decided on the way:

- **The core makes the page,** not the app: words, colours, choices, and why something can't be done (`crates/view`). An edit goes to the service as what the user did, and comes back as changes. So the page has nothing to keep in step with the keyboard.
- **The tests hold it to "one kind of layer".** They set, save and reset every row of every editor on every kind of layer.
- **Unsaved edits are the app's,** and the service keeps none. They stay with their keyboard while it's unplugged and after quitting.
- **The app starts the service** if it doesn't run.

**Done when** any key, led, encoder, haptic, trackball or pedal can be changed on any layer: it can, on the pretend keyboard. **The user** uses it daily from here.

### 4. Rest of the app

Keycodes, settings, devices, logs, backups and restore, the optional folder copy, board templates and their upgrades, the demo.

Decided on the way:

- **Everything that ends up on the keyboard is an ordinary change:** its own settings, WLED's address, a backup that's brought back, a template's upgrade. They can be undone, and nothing is written until Save.
- **The keyboard only reads its own settings when it starts,** so saving one restarts it. The app says so before.
- **An upgrade asks only about what the user has changed too.** For that the service keeps each version of a template that a keyboard came with.
- **Making and releasing a template stays with the firmware folder,** so it's in phase 5's Build panel.
- **The app reads the logs itself,** so they're there when the service isn't.
- **Each line in the log has a level and tags** (the user, 2026-12-26), for the buttons over the logs on the Metrics page. The text that a keyboard prints is in there too (`docs/service.md`). A bench board's text came through (2026-12-26), but the service hasn't run on a real one with it yet. Last is all that the chips can say, which needs new firmware and so waits for phase 7 (`improvements.md`).

**Done when** nothing needs the old app except flashing: checked against the old host's list of features. **The user** does one full pass, with the new checks in `docs/testing/`.

### 5. Flashing

Installing a build and making a build become separate things.

- **Install:** pick a released build and press Flash. The service does the checks, the settings backup, the first half, the other half over the split link, and the pedals, all in Rust. No Python, Swift or QMK.
- **Build:** a panel that appears when a firmware folder is set. It runs the firmware's own `build.sh`. Making the keyboard's layers a new version of its template goes here too, as that's a file in the same folder.
- **Bare board:** a factory-new half through the ROM bootloader, as the old Bootloader tab does.

All three are built (2026-12-25) and work on pretend boards. How they work, and how to try them, is in `docs/firmware.md`.

Decided on the way:

- **Released firmware is a single file** (the user, 2026-12-25): the keyboard's and the pedals' builds with their checks, made by the app that built them and opened on the other computer. Getting it from GitHub can come later.
- **The engine makes the checks itself, right before it writes,** whatever the app thought. The half with the USB cable has to have the build first.
- **The other half's settings go by the list of its own firmware.** The half with the cable has the new one by then, so the service remembers each firmware's list. If it has never seen the other half's, the USB cable has to be moved.
- **A failure says whether anything was written, and whether the cable may come out.**
- **`arc` can't flash or build.** Only the app can, after a click.
- **A new half has to be empty.** The old app also wiped a half that has something on it, to give it another bootloader. That isn't here, unless the user wants it.

On a real keyboard (2026-12-25, by its log): a build made from the app went on the half with the cable in 24 s, through its bootloader's drive, and on the other half through the cable between them in 1 min 48 s. The settings were checked, and both halves have the same firmware.

Faster from firmware 6.9.0 (2026-12-27, by the log of its first install on a real keyboard): 26.4 s for both halves, where 6.5.0 took 136 s. The first half sends what it runs, at 1,000,000 baud, and doesn't wait for its files. `docs/firmware.md`, "The fast loader", has how, and what to look for in the log.

The pedals (2026-12-26, by its log): 1.7.0 to 1.8.0 on both in 46 s, with each bootloader started by hand and the cable moved once. The first try had failed: the user had started the bootloader before the install, and nothing said not to. Now the app does.

Not tried yet: the pedals' bootloader started by the app, which 1.8.0 can do, and `dfu-util` on a real chip, once there's a new half.

**Done when** both halves and the pedals have been flashed from the app. **The user** does every flash.

### 6. Package, move both Macs, retire the old app

An installable app with the service, start at login, and updates. The second Mac is why this comes before retiring anything: it must be able to install the app and run it with no repo.

Built (2026-12-25), and described in `docs/app.md`, "On another Mac":

- **The app comes from releases on GitHub** (the user, 2026-12-26), and looks for newer ones by itself. They're built and signed on the user's Mac by `tools/release.sh`, while GitHub only runs the tests. `docs/releases.md` has all of it.
- **It isn't notarised yet:** that takes a paid Apple account, which the user will get later. Until then each Mac has to allow the app once. `docs/releases.md` has the steps for the change.
- **The first time it's opened** it shows what to turn on.
- **"Install from file…" on the Settings page** takes only an app with the same signature.
- **The icon comes at login,** without the window, whenever the service does.

An update of a copy of the app is tested with real signed builds. The button from end to end, the login and the second Mac are for the user (M24-M27 and M29-M31 in `docs/testing/macos.md`).

The first release, 0.2.0, was published from `main` on 2026-12-26. The user's Mac updated itself to it with the button.

Left:

- Every build is signed with the same certificate and renamed into place, so the permissions last.
- Try the permission steps on macOS 27.3, with Accessibility limited to Zoom, Teams and Slack (`docs/macos-permissions.md`).
- Uninstall the old app from both Macs. Then the service needn't look whether it runs (`service/src/old_host.rs`).

**Done when** both Macs run it, the second-Mac saving test passes, and the old app is uninstalled from both. **The user** installs on both.

### 7. Firmware cleanup

**Built, on the boards, and checked** (the user, 2026-12-26): keyboard 6.3.0 on two keyboards, pedals 2.1.0. Both Macs have left the old app (the user, 2026-12-26). The format is in the firmware's `layer-files.md`.

Decided (the user, 2026-12-26):
- One format, one lookup and one small file per layer, for every kind of layer. The list of base layers stays compiled in, which is a declared gap; making it data is in Ideas.
- With it, each on its own: the chips' diagnostics in the log, a warning for a half set to the wrong side, the haptic motor's details, and the pedals' cleanup.

How it's done:
- **Firmware 6.0.0** keeps every layer, `_APP` too, in one array of the same struct, filled from the template and then from files or the computer. The profile packets, live edits and their lookups go.
- **A save** writes the layers that changed, and `setup` last. A file counts only if `setup` has its checksum, so a save that's cut off leaves the old setup.
- **One packet path** for a save and an app switch: this layer now has these cells.
- **Arc Host works with both:** firmware before 6.0.0 as today, and 6.0.0. On its first connection to 6.0.0 it makes the new files from `layers.json` and `profiles.json` and leaves those alone, so flashing 5.50 again brings that day's setup back.
- **`WHITE`** becomes a real white. Keys that show the base effect because of it are changed to say so, and look the same.
- **The pedals (2.0)** take the same cells.

State:

| | |
|---|---|
| Keyboard firmware 6.0.0 to 6.3.0 | on two keyboards, and the user's checks passed (the user, 2026-12-26). In the log after that, no second under 1,200 scans once a keyboard had started, with four saves among them. `layer-files.md` ends with what to check on a board, and `release.md` has the rest per version. 6.3.1 (no false faults in the log) is built, not on a board yet |
| The pedals' firmware 2.0.0 and 2.1.0 | on the pedals, and the user's checks passed (the user, 2026-12-26). What to check is at the end of `layers-on-pedals.md` |
| Arc Host with these and with older firmware | built, and tested on pretend boards with new and old firmware in every combination. On this Mac with keyboards on 5.48, 5.50 and 6.3 (the user, 2026-12-26) |
| What's there only for the old host | looked at, and it stays for now. The rules for its files are also how firmware 5.50 gets the same bytes as before, which is the way back. They go together with that firmware (`docs/core.md`, the end). The look whether the old app runs goes once its login item is gone from both Macs |
| Both halves set to one side | keyboard 6.1.0: a band on the screens, a warning in the app and a line in the log. Not seen on a board yet |
| The chips' diagnostics | keyboard 6.2.0: a line for each chip after each self-test, by chip in the log |
| The haptic motor's values | keyboard 6.3.0: set in the app, tried without a restart. No value on the page is above what the motors on the list can take (`MOTORS` in `crates/model/src/haptic.rs`). Not changed on a board yet: **the first try is the user's,** as wrong values could overdrive a motor |
| An encoder shows the computer's volume | an animation, `volume`, from keyboard 6.7.0 (`volume_leds.c`, effect 6, packet `0x19`), as a VU meter, with its three colours, its brightness and how dim the rest is in the layer (the user, 2026-12-27: green, yellow and red as 6 / 4 / 2, dim is 70% of bright). From 6.8.0 the leds after the volume can be one colour with its own brightness instead, which the user asked for the same day and which isn't on a board yet. 6.5.0 and 6.5.1 had it as a box with fixed colours, and the user saw the bar and its direction work (2026-12-27). As an animation it isn't on a board yet. The app turns the box into the animation. Only `watch_volume` is macOS's own (`docs/other-os.md`). It isn't in a template, as `layers.json` has no place for it |
| Recording the trackballs | keyboard 6.6.0 (`motion.c`, packet `0x1A`, setting `motion_record`) and the app's Trackball page, built 2026-12-27: release 1 of `docs/trackball-care.md`. Its checks on a board, A90 to A97, are still to do, and A133: each ball has its own switch since 2026-12-31. It records on the user's keyboard since that day. Release 2, the graph (`motion.rs` and `wear.rs` in `crates/service`), was built the same day, on the user's word, before there's a week to show |
| A demo to test the leds | keyboard 6.12.0 (`_DEMO` 2, `_IDENT` byte 17 at 2), built 2026-12-30 on the user's ask, and both demos work on the user's spare since that day (waking from sleep isn't tried yet): a rainbow from left to right over every led of both halves, beside the demo that there was. The first demo has all five effects again: since 6.0 it had only those on the board's own layers, which on the user's spare was one. Starting a demo wakes the keyboard. The words and the choice come from `demos` in `crates/view/src/device.rs`. Checks A41 and A114 to A116 |
| The firmware from the UI review | keyboard 6.13.0 to 6.17.0, built 2027-01-01, with Arc Host's side: where a stopped keyboard stopped, in the log (6.13, for the firmware's issue 49); a note on the left half's screen that USB is best in the right one (6.14); a trackball's speed for scrolling apart from its speed as a pointer, on each layer (6.15, `scrollCpi`, `_IDENT` byte 3 at 18); how many keys were pressed a day, never which (6.16, `_TELEMETRY` type id 2, byte 16 at 3); an LRA's drive, sample, blanking and dissipation time (6.17, `haptic_timing`, byte 18 at 3). **Not on a board yet.** The user tries them on the spare first: A142 to A145 |
| The pedals' cleanup | pedals 2.1.0: the trackball's and its ring's code, and what nothing used, are out |

What a person notices with 6.0.0: `docs/service.md`, "Firmware 6.0".

**Before phase 7** (the user, 2026-12-26): the kind of haptic motor, LRA or ERM, is a setting of the keyboard, `haptic_motor`, from firmware 5.50. It takes a byte that was unused, so older firmware and the old host work as before, and the app says so where it's missing. It's part of the board: Reset, backups and templates leave it (`KeyboardField::stays`). The user has checked it on a board with ERM motors. A keyboard that isn't in use can be changed and saved to as well (the user, 2026-12-26): the one on show gets the edits (`docs/app.md`).

**Done when** the firmware has one lookup and one format. **The user** flashes both halves.

### Later ideas

- The trackball's "oil change light" itself, after its recording and graph (above): release 3, once a cleaning or two have shown which measures are about dirt. `docs/trackball-care.md`.
- App layers kept on the keyboard, with the computer only saying which app is in front. Any computer with a tiny helper would then have them. It needs a spike for speed and memory: about 57 KB of heap was free on 2026-12-18.
- Flashing the half on USB with no bootloader drive, by staging the image on its own flash chip. That would remove the macOS permission prompt (old issue 31). Unproven and riskier than today's way.

## Windows (on hold)

Starts when the friend is ready, any time after phase 4. Nothing before it waits for it.

**What keeps it cheap, from phase 1 on:**
- OS calls live only in `crates/os` and the Tauri shell. A test fails if OS-specific code appears anywhere else.
- The API's transport is behind an interface (`os::Listener`, `os::Connection`): a Unix socket now, a named pipe on Windows.
- An app layer's match has a kind (bundle id, name, site). An unknown kind is kept and skipped quietly, so an `exe` kind can be added. Don't write `exe` into `profiles.json` while the old host still reads it.
- A named keycode can hold a value per OS in the model. Only macOS is filled in.

**What each OS has to supply** is in `docs/other-os.md`, by function and by feature.

**The work, when it starts:**

| Item | Notes |
|---|---|
| Spikes first | does raw HID open and answer `_IDENT`; do app switches come through, Store apps included; does the board view work in WebView2; can the bootloader drive be found by USB serial |
| The keys themselves | 33 of the template's 81 named keycodes use Cmd. Each needs a Windows value ("Back" is Cmd+[ on macOS, Alt+Left on Windows) |
| `ALT_TAB`, `SFT_ALT_TAB`, `SUP_ALT_TAB` | they hold Cmd in `keymap.c`, so they need a small firmware release |
| The service | a normal background program started at sign-in, not a "Windows Service": those run in an isolated session and can't see which app is in front |
| App in front | `SetWinEventHook` with `EVENT_SYSTEM_FOREGROUND`, then `GetWindowThreadProcessId` and `QueryFullProcessImageNameW` (suggested, untested) |
| Browser site | an extension using native messaging, as AppleScript doesn't exist there |
| Folders | data in `%APPDATA%\arc-host`, logs in `%LOCALAPPDATA%\arc-host\logs` |
| Meeting keys, bare boards | later: Meet through the extension; a bare half probably needs a USB driver installed by hand |
| Installer and signing | whether an individual in Canada can get Microsoft's signing service now is unclear, and new apps show a SmartScreen warning at first either way |

## The contract

The code wins over these docs if they disagree. The firmware is at `~/git/qmk_firmware/keyboards/handwired/arcboard_mk22`, the pedals next to it in `arcpedals_mk2`. Its `docs-index.md` lists every doc.

| Subject | Firmware docs and code | Old host source |
|---|---|---|
| Every packet type | `keymaps/christrotter/hid_functionality.h` | `src/keyboard.rs`, `src/keyboard/requests.rs` |
| What a device can do | `ident.md` (its feature table) | `src/ident.rs` |
| Keyboard 6.0 and pedals 2.0: every layer's file and packets | `layer-files.md` | none |
| Before 6.0: `layers.json`, `layers.bin` | `layers-on-keyboard.md`, `layers-overlay.md`, `factory-layers.md` | `src/layer_file.rs`, `src/layers.rs` |
| Before 6.0: live edits | `live-layer-edits.md` | `src/layers.rs` |
| Before 6.0: app layers (the profile push) | `app-profiles.md` | `src/profiles/` |
| Files on the keyboard | `keyboard-files.md` | `src/sync/` |
| Named keycodes | `custom-keycodes.md` | `src/custom_keycodes.rs`, `tools/gen-keycodes.py` |
| Animations, trackball, haptics | `led-animations.md`, `trackball-and-haptics.md` | `src/led_anims.rs`, `src/trackball.rs`, `src/haptics.rs` |
| Templates and upgrades | `board-templates.md` | `src/layer_file.rs`, `macos/BoardTemplates.swift`, `macos/TemplateUpgrade.swift` |
| Several boards | `multiple-boards.md` | `src/boards.rs`, `src/picked.rs` |
| Pedals | `../arcpedals_mk2/layers-on-pedals.md` | `src/pedal_layers.rs`, `src/pedals.rs`, `src/providers/relay.rs` |
| Flashing, bare boards | `build-and-flash.md`, `bootloader.md` | `src/firmware.rs`, `src/bootloader.rs`, `macos/Flash.swift`, the firmware's `claude-tools/flash-other.swift` |
| Meeting keys | `meeting-controls.md` | `src/providers/meeting.rs`, `macos/meeting/main.swift` |
| How it should look | `menu-bar-app-redesign.md` | `macos/`, `ui-change-proposal.md` |

The firmware's `improvements.md` ("Host integration") lists every feature the old host has. Use it as the checklist for phases 2 to 4.

## Faults in the old host not to rebuild

Faults in arc-host itself go in this repo's `issues.md`. These are from the old host's `issues.md`; the numbers are that file's. Its `wont-do.md` has what was tried or ruled out.

| Old issue | Fault | Rule here |
|---|---|---|
| 47, 46, Inbox | the same editor built twice, and drifting: app layers have no way back to a default and can't set an led to off; haptics have no Reset | one editor and one Reset, tested on every kind of layer |
| 22, 57 | start order: app layers load before the keyboard's own keycodes and presets are known, so keys go missing until the next app switch | one start sequence per board; push only once its data is loaded |
| 3, 4 | connect and stop races leave threads running or waiting for ever | a session owns its tasks and ends them all |
| 56, 58 | the same state logged again and again, and a file rewritten every second | act and log only on a real change; sort lists before comparing |
| 28, 36 | pushes resent for an ack that can't come, or that comes late just after the pedals connect | know from `_IDENT` who acks; allow for a slow first reply |
| 35 | no reply to a file commit within 3 s, though it had landed | on a timeout, read back before trying again |
| 40 | a 100 ms sleep after each relayed packet | relay at once |
| 19 | switching to Chrome shows Chrome's layer, then the site's | read the site before the first push |
| 8 | the keyboard shows "connected" while the host's parts are stuck | the heartbeat depends on the parts being alive |
| 54, 33 | flashing decided from stale information, and gave the wrong advice after a failure | ask both halves fresh; word each failure by whether anything was written |
| none, found in phase 1 | one bad value on an app layer's key drops the rest of that key; a label or colour that's taken away stays; a removed animation shows until the files are saved | leave out only what can't be used, and say so; the keyboard shows what the files say. All of them are in `docs/core.md` |

## Still to decide

| Question | Needed by |
|---|---|
| Whether released firmware is published too. QMK is GPL, so each build needs a link to its source then, and so does a firmware file that's given to somebody else | the first one given away |
| Whether reading an app's shortcuts is worth its permission. From macOS 27.3 the user has to add each app to be read | phase 3 |
| Whether an led named `WHITE` should become a real white. By that name a key, or an encoder of a base layer, shows the base effect. The app writes white as numbers, and offers that where a file has the name. The user's only one is on an app layer's encoder, which shows it as white already | phase 3 |
| Whether the browser extension also replaces AppleScript on macOS | Windows |

## Background

- The three options weighed, with their estimates, are in `~/git/qmk-hid-host/cross-platform-plan.md`. The estimate for this one was about 5 hours of Claude's working time, Windows included, and about 7 checks by the user at the keyboard. The first is a rough guess.
- That plan built on a friend's estimate, `OS-neutral_port_of_qmk-hid-host.md` in the same folder. What still applies is above.
- Sources: [macOS permissions and background programs](https://developer.apple.com/forums/thread/853725), [Tauri 2.12](https://v2.tauri.app/blog/tauri-2.12/), [Slint 1.17](https://slint.dev/blog/slint-1.17-released), [Windows session 0 isolation](https://techcommunity.microsoft.com/blog/askperf/application-compatibility---session-0-isolation/372361), [Windows code signing options](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options).
