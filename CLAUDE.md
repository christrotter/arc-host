# arc-host

The app, background service and flashing for the arcboard mk22 keyboard and arcpedals mk2. It's a rewrite of `~/git/qmk-hid-host` on the same keyboard protocol.

**Read `plan.md` first.** It has the decisions, the phases and their state, and where every packet and file format is defined. Keep it current in the same change as the work. Keep this file short: detail goes in `plan.md` or a page in `docs/`, one per subject.

## Hardware safety

- **Never flash the keyboard or the pedals, or ask one to enter its bootloader,** even when asked to "flash". A person does it. Get it ready, say so, and stop.
- **Never restart the host (the app or its service) during a live flash** (the user, 2026-12-27), and that includes installing or updating it. Tell the user and pause until the flash is complete.
- **Name a board by its USB serial** for anything that changes it (wipe, settings, files, layers), never "the first mk22". Several can be plugged in.
- **Don't touch the board the old host is using** (`active` in `~/Documents/qmk-hid-host/usb-devices.json`) unless the user says so. Test on the pretend keyboard, then on a bench board.
- **Background work keeps the keyboard at 1,000 scans/s or more** in every second; 800 only in a burst of 1-2 s. Going slower is fine, going under isn't.
- A passing test or a clean build doesn't show that hardware behaviour works. Say what needs checking on the board.

## Other repos

- `~/git/qmk-hid-host` is frozen (the user, 2026-12-24): read it for reference, change nothing.
- Both Macs have left the old app (the user, 2026-12-26). It can still be installed, with its login item: ask before stopping or removing it.
- The firmware, `~/git/qmk_firmware/keyboards/handwired/arcboard_mk22` and `../arcpedals_mk2`, is a fixed contract until phase 7. Read it, don't change it. The one exception is their `improvements.md` (see "Issues and ideas").

## Rules for the code

- **There is one kind of layer.** A base layer and an app layer differ only in when they apply. Never add a field, editor, packet path or fix for one kind only. If the firmware can't do it for one, declare the gap in the gaps table with the reason.
- **The keyboard is where the setup lives.** Saving means saving to the keyboard, on every computer, with no repo or folder needed. Local copies are backups or one-way exports, never a source.
- The app holds no keyboard knowledge. Names, checks and defaults come from the core through the API.
- OS-specific code goes only in `crates/os` and the Tauri shell. **A feature that needs some gets its section in `docs/other-os.md` in the same change** (the user, 2026-12-27), so that an agent on another OS can build it from that page: what the person sees, what the OS's function promises, how macOS does it, what's suggested for the others, and how to tell that it works.
- What's made for firmware before 6.0 (files, `layers.bin`, pushes) stays byte for byte as it is, for as long as Arc Host works with that firmware. It's the way back from 6.0.

## Issues and ideas

This repo has the one inbox and the one list of ideas for all the mk22 repos (the user, 2026-12-26). The workflow is the same in each, with the same skills (`/idea`, `/ok-whats-next`, `/log-triage`, `/commit-improvements`, in `~/.claude/skills/`).

- `issues.md`: this repo's open issues, P1 first. The firmware's, the pedals' and wled-pipeline's are in their own. Mention any open P1 when starting work here, and check it before changing a subsystem. **Read its header before adding, fixing or closing one.**
- `issues-fixed.md`: fixed ones. A behaviour or protocol fix moves there only after the user confirms it on the keyboard.
- `wont-do.md`: changes decided against, and why. Read it, and the old host's, before proposing or starting a fix.
- `improvements.md`: the **Inbox** `/idea` adds to, the **Ideas** for every mk22 repo, and arc-host's own features. Its header says how to sort the Inbox and what to do with a finished idea. Add an idea the user mentions, or one you suggest that they don't reject, to its Ideas right away, and update it in the same change when a feature is added, changed or removed. A finished feature of another repo goes in that repo's `improvements.md`. After editing one, end the reply by offering `/commit-improvements`.
- Keep diffs to what was asked. Log other problems in `issues.md` and mention them instead of fixing them. Don't work through that list unless asked.

## Working here

- Don't commit or push unless asked.
- **All tests pass before a commit,** not only before a push, which is too late (the user, 2026-12-27): run `tools/test.sh` on what's being committed, whatever the change is. If something fails, say so and don't commit.
- **GitHub's Mac runners are a bottleneck** (the user, 2026-12-26): waiting for one can take long, and a run adds about 7 minutes. Do as much as possible here before a push or a release. GitHub's run confirms it, it isn't where to find problems.
  - `tools/test.sh` has passed before the commit, and `tools/release.sh VERSION --try` passes before a release.
  - GitHub's computers are slow, so a new or changed test with a clock also has to pass slowed down here: several copies of its test program at once under `taskpolicy -b` (`-c utility` for `cli`, whose save tests measure speed). Tests wait for what they need, never for a fixed time.
  - If a run fails, look for others of the same kind and fix them all before pushing again. Put changes together in one push.
- Treat the repo as public: no certificates or keys, no copies of the user's real layers, app layers or settings, no board serials. Test files are made up, or cleaned of text keycodes and names. `tools/check-private.py` looks for them: run it before a commit.
- Build outputs are temporary files, never committed.
- **Keep the testers' checklists current, in the same change as the work.** `docs/testing/any-os.md` has what's the same everywhere, and `docs/testing/macos.md` what depends on the OS; another OS gets its own page with its first build. Add, change or remove a check whenever what a person sees or does changes, or when something needs a real board or computer to be sure of. In the reply, name the checks that changed.
  - The readers are people on their own computers who don't know the code. One check is one thing to do and what they should see, in the words that are on the screen, copied from the code.
  - Numbers (A1, M1) are never reused, as reports refer to them. New ones go on from the highest, in the section where they fit.
  - No check flashes a board or starts its bootloader.
- **Whenever you mention a check by its number (A54, M31), print its instructions too, in full, with a link to its line** (the user, 2026-12-26), such as `[any-os.md:101](docs/testing/any-os.md#L101)`. The user shouldn't have to look it up.
- Code taken from qmk-hid-host may come from its upstream (MIT, Evgenii Vilkov): keep that notice with it.
- Diagnostics go to a file at a known path, in a format that can be parsed, so the user never has to copy screen output. The screen shows one line per job.
- **A new look is a theme, never code:** `docs/themes.md` is the guide. Neither a theme nor a palette changes the picture of the keyboard and the pedals: there's one, as System has it (the user, 2026-12-27). `tools/theme.mjs look THEME` takes the pictures and finds text that's hard to read.
- Create any tools needed (or pull from other repos' claude-tools directories), keeping in mind that it's good token stewardship to automate locally wherever it makes sense.  Developer experience principles extend to AI agents.