# Known issues

A running tally of open problems in arc-host, most important first. Listing one isn't a request to fix it. Unbuilt work isn't an issue: that's in `plan.md`. The old host's faults aren't either: they're in `plan.md`, "Faults in the old host not to rebuild".

This repo is public: no board serials, real layers or settings, and no names from the user's apps or tabs in a row.

## Priority

Every row has a priority, and the table is always sorted by it: P1 first, then by ID within a priority. A new row goes in its place, not at the end. Re-rank a row (and move it) whenever its evidence changes: a symptom seen for the first time, a recurrence, a fix built and waiting for a check.

| Priority | Meaning | What to do |
|---|---|---|
| P1 | seen, and breaks something used every day (layer switching, typing, saving), loses data or settings, writes something wrong to the keyboard, or leaves the service down | fix next. Mention every open P1 to the user when starting work in this repo |
| P2 | seen, but with a workaround or rarely hit; or not seen yet, but would break a core path (connecting, app layers, saving to the keyboard, flashing) or be hard to diagnose when it happens | fix soon. Mention it when working on that subsystem |
| P3 | minor or cosmetic symptom, misleading logs, a fix built and waiting for a check, or a likely problem with no symptom | fix when working nearby |
| P4 | cleanup or docs with no effect on behaviour, or platforms not supported yet | whenever convenient |

Rank on what's known, not what's feared: a row's priority can't rest on a symptom its text doesn't record. When torn between two, pick the higher and say why in the text. The user's ranking overrides Claude's.

## Adding an entry

- `/idea` leaves unsorted issues, for any of the repos, in the Inbox in `improvements.md`. Sorting one means checking it as below, adding it to the `issues.md` of the repo with the fault, and deleting it from the Inbox.
- Add one when you notice a problem outside the current task. Check the code first, including the functions it calls, and look for an existing entry in all three files (`issues.md`, `issues-fixed.md`, `wont-do.md`).
- IDs are never reused: a new one is one more than the highest in all three files, starting at 1. They are separate from the other repos' IDs. From another repo, write `arc #7` for one of these; here, write `old #7` for qmk-hid-host's, `mk22 #7` for the keyboard firmware's, `pedals #7` for the pedals' and `wled #7` for wled-pipeline's.
- Reference symbols rather than line numbers, since lines move.
- The Issue text says what goes wrong and whether it has been seen (when, and in what: a log, the keyboard, only the code), and the next step: what would confirm it, or the fix if it's known. Mark anything inferred. New evidence goes into the existing row with its date, not a new row.
- Type: `bug`, `perf`, `protocol` (the packet and file contract with the firmware), `cleanup` or `docs`.
- Confidence: `confirmed` (seen directly in the code), `likely` (reasoned from the code, not tested), or `reported` (from the docs or the user, not rechecked). This rates the problem as described. A suspected effect or cause beyond that is marked as such in the text.

## Fixing an entry

Before changing code for an issue, tell the user:

- **Hypothesis:** what is wrong, the mechanism, and what symptom it causes. If there's no observed symptom, say so.
- **Data:** what supports it (code, logs, a measurement, something the user saw) and where it came from. Mark anything inferred or not rechecked. A row here is a lead, not evidence. For a claim that something is missing (a check, timeout or guard), read the functions it calls, into the crates if needed, before believing it.
- **Why it's like this now:** check `git log -S` and the docs for why the current code was chosen. If nothing explains it, say that.
- **Test:** what to check, on the pretend keyboard or a real one, and what result would show the hypothesis is wrong.

If the change affects behaviour (tasks, channels, HID, packets, files on the keyboard, timing) and there's no symptom or the data is thin, stop there and ask before editing. For simple cleanup and docs issues, a sentence or two is enough.

- Change one thing at a time, so a test has one explanation.
- If a change fails, undo it and report what was observed separately from what's guessed. Don't try another value without a new hypothesis.

## Closing an entry

- Status is `open`; only open issues stay here. When one is fixed, move its row to `issues-fixed.md` with the date or commit, dropping the Priority column. A behaviour or protocol fix moves only after the user confirms it on the keyboard: a clean build or a passing test isn't confirmation.
- When a change is rejected, add an entry with its ID to `wont-do.md` with the user's agreement, then delete its row here. Reopen one only if its "look again if" condition is met or the user asks.

## Open

| Priority | ID | Found | Type | Where | Issue | Confidence | Status |
|---|---|---|---|---|---|---|---|
| P3 | 2 | 2026-12-26 | bug | `pedals::Keeper::work` in `crates/engine` | **The pedals' other foot can stay "not seen yet".** The feet's serials are asked for once, right after the pedals are plugged in. If the feet haven't found each other by then, the Devices page says "Left foot: not seen yet" until the pedals or the service start again, though it has that foot's firmware. Seen on the user's pedals after both were flashed to 1.8.0; it was right after the service's restart. Nothing else is known to go wrong: the pedals are known by the USB serial, and an install copes with a foot that isn't known. Next: ask again with `ask_builds` for as long as the other one is missing, as the keyboard's `Keeper` does, with a test on pretend pedals whose feet meet late | confirmed | open |
| P3 | 3 | 2026-12-26 | bug | `note` in `crates/service/src/api.rs`, `app/src/update.rs` | **A finished update is logged as an error.** The app says "updated to the build of …" with the API's `note`, and the service logs every note as `error`, so the Logs page shows it among the errors that it starts with. Seen in the user's log on 2026-12-26 at 14:18 UTC. **Fix built on 2026-12-26:** `note` takes a level, and this one is `info`. To check: the first update that's made from a version with the fix (M31 in `docs/testing/macos.md`) | confirmed | open |
| P3 | 4 | 2026-12-26 | bug | `wait_for_storage` in `crates/engine/src/keyboard.rs`, `Files::info` | **A keyboard that's still starting is shown as having trouble.** Three times in `service.jsonl`: 2026-12-25 19:06, 2026-12-26 01:17 and 01:28 UTC (0.1.0), each within 0.3 s of a keyboard appearing, once during an install: "its storage isn't there", a `warning`. From the code: right after it starts the firmware refuses every file request with `NO_STORAGE`, `info` too, until its file thread runs (`storage_hid_receive`). `wait_for_storage` is made to wait for the storage, but only does so if `info` is answered; a refusal ends the start as a failure. So the app shows trouble, and the service starts over after a second (`Again`). Nothing says in the log that it came right, though the 01:28 install went on and finished. No other effect known. Seen ten more times on 2026-12-27 between 00:14 and 00:41 UTC, while keyboards were flashed and plugged in, with firmware 6.3.0 too. The pretend keyboard answers `info` while it starts, so no test sees it. Next: treat `NoStorage` from `info` as "not yet" there, with a limit so a keyboard without storage still says so, and let the pretend keyboard refuse it at first | likely | open |
| P3 | 5 | 2026-12-26 | bug | `what_went_wrong_can_be_tried_again` in `crates/engine/tests/all/install.rs`; `this_half` and `half` in `crates/engine/src/install.rs` | **An install test failed once on a busy computer.** After the cable was moved, the second pretend half wasn't ready within `flash_return` (9 s in the tests, 90 s for real), so the install ended with `NotBack("it doesn't answer")`. Seen once, on the `phase-7` branch with two slowed copies of the engine's tests; it didn't come back in 24 more slowed runs of that test nor in 30 of all install tests, and 4 slowed runs of `main` passed. Inferred: in the tests each answer has 30 ms, and a start that misses one begins again, so a starved computer can use up the 9 s. A wait that never ends in the engine isn't ruled out. Not seen in the app. Next: the test now prints the boards and the last events when it happens, which tells the two apart. | likely | open |
| P3 | 6 | 2026-12-26 | bug | `useFeel` in `app/ui/src/editor/Fields.tsx` | **A keyboard buzzes once by itself after it gets firmware 6.3.** `service.jsonl` has "tries a motor with SHARP_CLICK_100" at 00:17:21 and 00:22:44 UTC on 2026-12-27, each about 0.2 s after a keyboard was ready again on its new firmware. From the code: the page plays a motor whenever the field's `feel` changes, and with 6.3 it goes from nothing to the motor's values without the user having touched it. They're the values that the keyboard has, so no harm is known. The same is likely when a save or another computer changes them. **Fix built on 2026-12-26:** only a change that the user makes in that field is played, so undo isn't any more. On a pretend keyboard that came back with 6.3 the old page played once by itself and the new one didn't, and both played once for a drag. To check on a board: the next keyboard that goes from before 6.3 to it, with the Devices page open | confirmed | fix built, waiting for a check |
| P3 | 7 | 2026-12-26 | bug | the "macOS" palette in `themes/system`, `.item.on .words` in `app/ui/src/style.css` | **Some text is faint in the System theme.** Measured with `tools/theme.mjs look system`, which wants 4.5:1: the second line of the layer that's picked has 3.0:1 (white at 80% on macOS's blue), the red "!" next to a layer 3.6:1 when light and 3.1:1 when dark, and white on macOS's own blue 4.0:1. The last is how macOS has it. Nobody has said that it's hard to read. Next, if it's wanted: no fading on the picked line, and another red for each of light and dark, as 8-bit has. Until then the tool doesn't say `ok` for this theme | confirmed | open |
| P3 | 8 | 2026-12-27 | bug | `the_strip_shows_what_the_keyboard_does` in `crates/service/tests/all/lights.rs` | **A WLED test failed once on a busy computer.** The strip never got the layer's colour within the test's wait ("this never happened: the layer's colour"). Seen once in `tools/test.sh`, while several pages were being drawn beside it (`tools/theme.mjs look`). With nothing else running, all 52 of the service's tests passed after that, and this one 6 more times. Not seen in the app. Inferred: a starved computer, as in #5. That the first look can be lost as the strip connects isn't ruled out. Next: run several slowed copies of it (`taskpolicy -b`), and have it print what the strip was sent when it fails. | likely | open |
| P3 | 9 | 2026-12-27 | bug | `a_save_is_never_half_done` in `crates/engine/tests/all/saves.rs` | **A save test failed once, and why isn't known.** After the cable was cut off during a save and the keyboard had gone to the second computer, that one's save failed with "it didn't answer" (the `second.engine.save` that's unwrapped). Seen once, in `tools/test.sh`, in the `layer_files` program. Right after it, it passed 8 times alone, 5 times with its whole program, in 4 copies at once under `taskpolicy -b`, and in another whole `tools/test.sh`, on a busier computer. Not seen in the app. Inferred: a starved computer, as in #8, but the slowed copies don't show it, so a real fault after a cut-off save isn't ruled out. Next: have the test say at which packet and how it was cut off when the second save fails, and look at that case. | likely | open |
