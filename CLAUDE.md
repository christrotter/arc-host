# arc-host

The app, background service and flashing for the arcboard mk22 keyboard and arcpedals mk2. It's a rewrite of `~/git/qmk-hid-host` on the same keyboard protocol.

**Read `plan.md` first.** It has the decisions, the phases and their state, and where every packet and file format is defined. Keep it current in the same change as the work. Keep this file short: detail goes in `plan.md` or a page in `docs/`, one per subject.

## Hardware safety

- **Never flash the keyboard or the pedals, or ask one to enter its bootloader,** even when asked to "flash". A person does it. Get it ready, say so, and stop.
- **Name a board by its USB serial** for anything that changes it (wipe, settings, files, layers), never "the first mk22". Several can be plugged in.
- **Don't touch the board the old host is using** (`active` in `~/Documents/qmk-hid-host/usb-devices.json`) unless the user says so. Test on the pretend keyboard, then on a bench board.
- **Background work keeps the keyboard at 1,000 scans/s or more** in every second; 800 only in a burst of 1-2 s. Going slower is fine, going under isn't.
- A passing test or a clean build doesn't show that hardware behaviour works. Say what needs checking on the board.

## Other repos

- `~/git/qmk-hid-host` is frozen (the user, 2026-12-24): read it for reference, change nothing.
- The old app is still the user's daily one, running at login, until phase 6. Ask before stopping, replacing or uninstalling it: the user types through it.
- The firmware, `~/git/qmk_firmware/keyboards/handwired/arcboard_mk22` and `../arcpedals_mk2`, is a fixed contract until phase 7. Read it, don't change it. The one exception is its `improvements.md`, the shared list of features and ideas: put an idea the user mentions there right away.

## Rules for the code

- **There is one kind of layer.** A base layer and an app layer differ only in when they apply. Never add a field, editor, packet path or fix for one kind only. If the firmware can't do it for one, declare the gap in the gaps table with the reason.
- **The keyboard is where the setup lives.** Saving means saving to the keyboard, on every computer, with no repo or folder needed. Local copies are backups or one-way exports, never a source.
- The app holds no keyboard knowledge. Names, checks and defaults come from the core through the API.
- OS-specific code goes only in `crates/os` and the Tauri shell.
- Until phase 6, files written to the keyboard must still work with the old host.

## Working here

- Don't commit or push unless asked.
- Treat the repo as public: no certificates or keys, no copies of the user's real layers, app layers or settings, no board serials. Test files are made up, or cleaned of text keycodes and names.
- Build outputs are temporary files, never committed.
- Code taken from qmk-hid-host may come from its upstream (MIT, Evgenii Vilkov): keep that notice with it.
- Diagnostics go to a file at a known path, in a format that can be parsed, so the user never has to copy screen output. The screen shows one line per job.
- Create any tools needed (or pull from other repos' claude-tools directories), keeping in mind that it's good token stewardship to automate locally wherever it makes sense.  Developer experience principles extend to AI agents.