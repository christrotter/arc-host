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
| P3 | 1 | 2026-12-25 | bug | `Engine::stop`, `Desk::choose` and `settle` in `crates/engine` | **With two keyboards plugged in and none picked, stopping the service can change which one is in use.** `settle` still chooses while `is_closing`, so when the one in use is let go first, the other is "the only one" for a moment and is kept as `last` in `boards.json`. The next start then uses that one, and the user's keyboard has no app layer. Seen once in `service.jsonl`, when phase 4 was installed over phase 3: the other keyboard was in use for 0.25 s before the stop, and after the start. Phase 4 has the same code. It was P1, as it breaks layer switching, though only with two keyboards. **Fix built on 2026-12-26:** while the boards are let go, no other keyboard takes over or is remembered. Leaving them to the old app went the same way, so that has it too. The start had a fault like it, seen the same day: the boards are opened one after another, so the first one was "the only one" and was remembered. Now nobody is the only one until all that are plugged in have been opened. `letting_go_of_two_keyboards_changes_nothing` and `starting_with_two_keyboards_goes_on_with_the_last_one` failed before and pass now. Not covered: two keyboards that come to be plugged in one after the other, where the first is in use, as before. Seen on the keyboard: not yet (M28 in `docs/testing/macos.md`). The service that is stopped has to have the fix, so the update that brings it can still switch them | confirmed | open |

## Inbox

Added with `/idea`, not triaged: check it, give it an ID and a priority and move it into the table above (or the firmware's or wled-pipeline's `issues.md`). A fault in the old app goes in `plan.md`'s table of faults not to rebuild.

| Added | Issue | Attachments |
|---|---|---|
