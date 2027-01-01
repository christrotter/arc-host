# The app

`app/` is the window, and the icon in the menu bar. Phase 3 built it with the keyboard page, and phase 4 the rest but flashing (both 2026-12-25). It holds no keyboard knowledge: names, words, checks and defaults come from the service (`service.md`).

| Part | What's in it |
|---|---|
| `app/src` | the shell (Rust, Tauri 2): the window, the icon, the page's way to the service, and what only a program on the computer can do, such as listing its apps |
| `app/ui` | the page (TypeScript, React). `shell.ts` is its only way out, and `store.ts` has its state |
| `crates/view` | what the page shows, in words and colours, and what each edit means. It's part of the core, and the service runs it |
| `crates/client` | the way to the service, for the app and for `arc` |
| `devices/`, `themes/`, `palettes/` | where a board's parts are, and how everything looks (`themes.md`) |

## Its pages

| Page | What's on it |
|---|---|
| Keyboard | the layers, the keyboard and the pedals in 3D. A click on a part opens its editor, which fills the page, and "Print colours" is for trying out what to print it in (`board-view.md`) |
| Devices | each board and WLED, and with a firmware folder a new board. A board has three tabs. Firmware (only with that folder): installing it (`firmware.md`), a template's update and the backups. Config: the keyboard's own settings, with its haptics on a second tab. Other: the demos, and what there is to know about each half |
| Trackball | when each ball was cleaned, how far it has rolled since and when it's due, and under "Experiments" how much worse each rolls than when it was clean, on a graph, and what's recorded of each day (`trackball-care.md`). It's about the keyboard on show |
| Metrics | two tabs. Graphs: the scan rate of the keyboard on show, over an hour up to all there is, with red bars where it was under 1,000, and under "Details" a graph for all else that it counts. Saves, flashes, errors and app layers are marked, and a click on a mark goes to its line in the log of the same time, which is under the graphs. Then a summary, what happened per day (`PerDay.tsx`, from `days` in the API), and an export. Zooming in goes down to single seconds, for as long as those are kept. uPlot draws the graphs (`Timeline.tsx`), with colours read from the theme. Logs: the service's logs with the newest line at the top, also without a keyboard or the service (`src/logs`). A log's older files are read as they're needed, five of them by themselves |
| Settings | three tabs. General: the service (start, stop, restart, and whether it starts at login), updates and permissions. Appearance: the theme, the mode and the palette. Data: the folders for backups and firmware, and how much there is of metrics and logs and may be |
| Developer | only with a firmware folder: building firmware, and a new version of the template |

⌘1 to ⌘7 show them, ⌘, Settings, and ⌥⌘← and ⌥⌘→ the one before or after. ⌘K goes to the search at the top, and ⌘F to the page's own one if it has one. ⌘Z is Undo, and ⇧⌘Z and ⌘Y are Redo. **Undo, Redo, "Load previous save" and Save are at the top of every page,** in the middle, also over an editor (`Changes.tsx`). "Load previous save" lists the last 25 (`Backups.tsx`). The one that's current drops what isn't saved, and another one makes unsaved changes.

**The top of the window** (`Top.tsx`) has an icon for each device in the colour of how it is, one for a trackball that's due for a cleaning, the pages, the search and how the service is. Words are only there when something isn't normal (`conditions.ts` has them all). Each leads to where it's put right. **The search** (`Search.tsx`) finds keys by what they do, keycodes and the keyboard's settings on every layer, which the core looks for (`find` in `service.md`), and the app's pages and its own settings, which it knows itself.

## How it works

- **The service makes the page.** The page sends the layer, what's open, the unsaved changes and what the user just did. It gets back all there is to draw, and the new list of changes (`look` in `service.md`, 7-9 ms with 19 layers).
- **Unsaved changes stay with their keyboard,** also while it's unplugged and after quitting. Undo goes back 200 steps, and starts again with the app.
- **With two keyboards, the one on show gets the edits,** and it doesn't have to be the one in use. It's the one that the user clicked on the Devices page, for the other pages too, else the one in use. Its name and ID are over its picture, and a click there switches to the other one. An edit, Undo or save stays with the keyboard that was on show when it was made. Once a picked one is unplugged, the one in use is on show, and it comes back by itself only if its own page is still open. The icon in the menu bar is always about the one in use.
- **They never block.** The user can go on while a save runs. What's changed meanwhile stays unsaved.
- **What the keyboard has already isn't listed as unsaved,** even if the app never heard that the save was done. Values are compared as the keyboard's files have them, as a few are written in other words: `CORAL` as `[11, 176]`, until the old host is gone.
- **The search for a keycode** takes its names, what's on the key, its words and its group: `KC_VOLU`, `vol`, "volume" and "sound" all find the same one. What fits equally well stays in the list's order, so what nobody wrote words for comes last. The key's own keycode is marked if it's listed, also if the file has it under another name (`MO(4)` for `MO(_NAV)`).
- **The keyboard's own settings, WLED's address, a backup that's brought back and a template's upgrade are changes like any other,** with the same Undo and Save. Some of them make the keyboard start again, and the button then says "Save and restart".
- **A layer can be copied for another app,** a base layer too. The copy has everything but the label. What an app layer can't have is left out, and a message says what that was (`leftOut`).
- **What the boards can't use isn't saved.** The list of unsaved changes says which place and why, and Save waits. Only what the changes break counts: what was broken before, such as a keycode that newer firmware no longer has, is marked on its key and holds up nothing.
- **Several keys at once:** ⇧-click adds one or takes it out, and a box that's drawn round some picks those. The picture's own buttons are marked, and a bar over it has Edit, Copy (⌘C), Paste (⌘V) and Reset to default. In the editor each change goes to all of them that have that setting (`each` in the core's edits). What's pasted is what the copied keys have at that moment (`paste`), on any layer: one goes on all that are picked, and a few go on as many, one by one. All of it is one step for Undo. Balls, led panels and pedals can't be picked.
- **A right-click on a layer** has Rename, Copy to another app and, for an app's, Delete. The name is the one for the keyboard's screen, as the list shows that.
- **The logs are read by the app itself,** from their folder, so they're there when the service isn't. It reads what's new once a second, only while the window can be seen, and draws only the lines in sight: a full log of 5 MB opens in about 60 ms.
- **A log starts with its errors and warnings only.** The buttons for levels and tags are kept from one log to the next, but not once the user leaves the page, so a forgotten one hides nothing. No tag picked is All.
- **To edit a setup as text,** let the service copy it to a folder (Settings), change a copy of those files, and bring that back with "Load from folder…" (Settings, Data).
- **If another computer changed the same thing,** the list of changes asks: "Keep local changes" or "Use remote changes". Saving waits for that.
- **Closing the window hides it,** and it goes on following the keyboard.
- **Quitting hides the window at once, and ends a little later:** after a save that's still running, and 0.7 s for WebKit, which writes what a page keeps up to half a second late. Without that, the last change was lost in 4 of 14 tries. Opening the app again meanwhile brings it back.
- **The window shows once there's something in it,** after 1.5 s at the latest.
- **"Add an app" asks the computer:** which apps are installed, which of them run, and whose window was clicked. Neither needs a permission. Sites and recent apps come from the service.
- **Its own settings are in the service's `settings.json`,** under `app`: the theme, the palette for each theme, the user's own colours for leds, the last haptics.
- **Settings and Metrics have no bar with Save,** unless something isn't saved: nothing on them goes to the keyboard.
- **What goes wrong in it is in the service's log,** as "the app: …".

## A theme and a palette

A theme is a folder with no code, in `themes/` or in the user's own folder, where it needs no build either. A palette is a file with three to five colours, in `palettes/`, in a theme or in the user's own folder. `docs/themes.md` is how to make one, also with an LLM.

## An editor

There's one, for every kind of part and for a layer (`editor/Editor.tsx`). It fills the page, with the part in 3D as the lowest thing in it, and what's behind it can't be reached meanwhile.

- **The core says what's in it and where:** each section of a `look` has a `column`, which is `left`, `middle` (over the picture), `right` or empty (all along the top). A new kind of part needs nothing here.
- **A row without a value of its own shows what it would be,** dimmed, as `Default: …`. "Clear setting" goes back to that. For a yes or no, picking the default does it.
- **Tap and hold are two buttons.** Each has the list to itself, and only keycodes with a `hold` are in the one for hold. Hold isn't there for a keycode that can't have one round it (`canHold`), as most of the user's own.
- **About ten keycodes are listed,** the user's own first. A search finds the rest.
- **A keycode is made and changed in a menu that takes the list's place** (`editor/Menu.tsx`), also for an encoder's turn. Pedals only have QMK's, so there's none for them. It's for the user's own keycodes, and for QMK's and the keyboard's, which can have a description and a default colour. What's done in it is an edit like any other, but until its button is pressed the store remembers how it was before: Esc, ✕, Cancel and going anywhere else put that back, Undo and Save wait, and only what was there before is kept on the disk. With the button all of it is one step for Undo.
- **A new one's name comes from the core,** from what was searched for, or else from what it does (`suggested`).
- **A keycode from the list of unsaved changes or from the search** opens the same menu by itself, over the keyboard.
- **Undo while an editor is open leaves it open,** if the step was on the same layer. Otherwise it goes to the layer that it was on.

## A device file

`devices/` has one for each board, in the pixels of the photo that it was measured from. The left half is the mirror image of the right one, so each part is there once with both names. They say where things are and nothing about what they do: the page reads the names, and `tools/model.py` the places. A test in `crates/view` fails if a part is missing or there twice.

Each has a model next to it, `arcboard_mk22.glb` and `arcpedals_mk2.glb`, with its parts by the same names (`board-view.md`).

## Building it

Node 26 (`brew install node`) builds the page. It isn't in the app.

| | |
|---|---|
| once | `cd app/ui && npm ci --ignore-scripts` |
| everything, as a signed app | `tools/bundle-macos.sh`. With `install` it goes to `~/Applications`, and with `package` in a file for another Mac |
| only the page | `npm run build` in `app/ui`. The shell takes in what's in `app/ui/dist`, so build that first |
| the icons | `swift tools/icons.swift` draws them |

A plain `cargo build` or `cargo test` leaves the app out, as it takes long to build and needs the page. `-p app` has it.

## On another Mac

A release on GitHub has the app for it (`releases.md`), and `tools/bundle-macos.sh package` makes the same two files in `target/bundle`. The other Mac needs no repo, no tools and no certificate, only the same kind of processor (`arm64` for Apple silicon).

- **The first time,** from the `.dmg`: drag the app to Applications and open it. It has to be allowed once, in System Settings under Privacy & Security, "Open Anyway", as Apple hasn't notarised it. That takes a paid account.
- **It then says what to turn on** (`Welcome.tsx`), for as long as the service is off. It won't turn on from the disk image or from where it was downloaded, as macOS would look for the service there later.
- **Then from the app:** Settings, "Update" for a release, or "Install from file…" with a `.zip`. It takes only an app that's signed by the same certificate, whole, and that runs on this Mac. What's in the app's folder is replaced by renames, then the service and the app start again. Not while firmware is installed or built. An older build is fine too, which is the way back.
- **If somebody puts a newer app there by hand,** the service is still the old one. The app sees that when it's opened, by the build that each says it's from (`ArcBuild` in `Info.plist`), and starts the service again.
- **The app that `install` replaces is kept as `target/bundle/replaced.zip`,** which "Install from file…" takes too.
- **The app's folder itself is never moved,** only what's in it. macOS follows that folder. On 2026-12-26 it was moved to `target/bundle`, and macOS started the old service from there, then none once it was deleted. The script and the app turn the service off and on if it doesn't come up, and the script checks which build runs.
- **The certificate's name is in the app,** and for an "Apple Development" one that's the owner's email address. So think before giving the file to somebody else.

**Stopping it** on the Settings page only ends the service (`launchctl kill SIGTERM`, after a save that's under way), and it's back at the next login or with "Start". Neither "Stop" nor "Restart" does anything while firmware is installed or built.

**"Start at login" changes nothing now,** only what happens at the next login. macOS ends a program that's taken out of its login items, so Arc Host stays in them, and a file `not-at-login` in the service's folder says in which login the service may run: `docs/other-os.md`, "Start at login". `arc service off` does take it out, and ends it.

**At login** macOS starts the service, and `arc-host --at-login`, which opens the app with only its icon and ends. Both end at once if the user has turned "Start at login" off. The icon's isn't the app itself, as turning that off would end the app that the user has just clicked in.

`crates/os/src/macos/update.rs` and `login.rs` have all of it. The check of a real signed update is `cargo test -p os -- --ignored a_signed_update`, with a copy of an older app in `ARC_UPDATE_APP` and a package in `ARC_UPDATE`.

## Looking at it

Neither of these shows a window or takes the keyboard, so they can run while somebody works. Both need a service: `cargo run -p service --example pretend` prints the `SOCKET` of one with a pretend keyboard, or with `ARC_PRETEND_NEW=1` before it one that has firmware 6.7.

| | |
|---|---|
| the page alone | `tools/page.sh SOCKET OUT SCRIPT.js [WIDTHxHEIGHT]` runs a script in the page and saves pictures of it. It builds the page first if it's old |
| the whole app | `cargo run --release -p app --example check SCRIPT.js [OUT]`, with `ARC_HOST_SOCKET`. Its script can also press real keys, close and show the window, quit, pick an app with the crosshair, and open and cancel the dialog for a folder |

A script is the body of an async function. `tools/page.js` has what it can use: `click`, `press`, `type`, `until`. This one opens a key and takes a picture:

```js
await until('.picture[data-ready]', 40000);
await click('[data-part="R_R1_C4"]');
await until('.sheet');
await shot('key');
```

In the whole app a picture is `native.shot('key')`. The top of `app/examples/check.rs` lists the rest.

## How it's checked

| What | How |
|---|---|
| every row of every editor, and every keycode, colour and haptic in the lists, on every kind of layer: it gets to the keyboard, and nothing's left to save | `cargo test -p view -p service` |
| the page's state, drawing, search, arrow keys, and how logs are read | `npm test` in `app/ui`, and `npx tsc` for its types |
| everything else | by looking at it, with the two tools above |

On the pretend keyboard, on an M3 Pro (2026-12-25):

| | |
|---|---|
| From starting the app to the board being there | 0.42-0.49 s; 0.57 s the first time a new build runs |
| Showing the hidden window | 0.05 s |
| Memory with the window open | app 106 MB, page 88 MB, drawing 40 MB, network 15 MB |
