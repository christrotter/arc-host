# Fixed issues

Issues moved here from `issues.md` once fixed. Entries keep their ID, and their text describes the problem as it was found.

- The status gives the date or commit, and what was done if it isn't obvious.
- Behaviour and protocol fixes only move here after the user confirms them on the keyboard.
- If a problem comes back, add a new entry to `issues.md` that refers to the old ID.

| ID | Found | Type | Where | Issue | Confidence | Status |
|---|---|---|---|---|---|---|
| 1 | 2026-12-25 | bug | `Engine::stop`, `Desk::choose` and `settle` in `crates/engine` | **With two keyboards plugged in and none picked, stopping the service can change which one is in use.** `settle` still chooses while `is_closing`, so when the one in use is let go first, the other is "the only one" for a moment and is kept as `last` in `boards.json`. The next start then uses that one, and the user's keyboard has no app layer. Seen once in `service.jsonl`, when phase 4 was installed over phase 3: the other keyboard was in use for 0.25 s before the stop, and after the start. Phase 4 has the same code. It was P1, as it breaks layer switching, though only with two keyboards. **Fix built on 2026-12-26:** while the boards are let go, no other keyboard takes over or is remembered. Leaving them to the old app went the same way, so that has it too. The start had a fault like it, seen the same day: the boards are opened one after another, so the first one was "the only one" and was remembered. Now nobody is the only one until all that are plugged in have been opened. `letting_go_of_two_keyboards_changes_nothing` and `starting_with_two_keyboards_goes_on_with_the_last_one` failed before and pass now. Not covered: two keyboards that come to be plugged in one after the other, where the first is in use, as before. | confirmed | fixed 2026-12-26 (8d61d77, 9e6784a), confirmed by the user on two real keyboards |
