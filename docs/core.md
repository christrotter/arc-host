# The core

`crates/model` says what a keyboard's setup is, `crates/wire` turns it into the keyboard's files and packets and back, and `crates/view` turns it into what the app shows. None does any I/O. Built in phase 1 (2026-12-24), with the changes of a save and the boards' own packets added in phase 2. What a setup consists of is in `data-model.md`, and what's done with all this in `service.md`; this page is how the core works, how it's checked, and where it differs from the old host.

## From files to packets

There are two ways a keyboard keeps its layers, by its firmware. `Board::has_layer_files` says which, and nothing above the engine has to know. The model is the same for both.

**Firmware 6.0** has one format for every layer (`layer-files.md` in the firmware):

| What | Where |
|---|---|
| a file for each layer, the keycodes and the list, to one `Setup`, and back | `wire::files`: `SetupFiles` |
| the files' container and names | `wire::layer_files` |
| a layer's cells, whatever turns it on, and their checksum | `wire::layer_cells` |
| a layer's packets, for a save and for an app switch | `wire::layers::SetLayer` |

**Before 6.0** there are three formats, which the rest of this page is mostly about:

| What | Where |
|---|---|
| `layers.json` and `profiles.json` to one `Setup`, and back | `wire::files`: `LayersFile`, `AppsFile` |
| names to numbers, for one board | `model::Lookup`, from the setup, `layer-names.json` and what the board says about itself |
| `layers.bin` | `wire::layers_bin` |
| an app layer's push | `wire::push` |
| a live edit | `wire::memory` for its cells, `wire::layers::LiveEdit` for its packets |

**For both:**

| What | Where |
|---|---|
| the pedals' part of a layer, from their firmware 2.0 | `wire::layer_cells`, as the keyboard's from 6.0 |
| before that, the pedals' block | `wire::pedals` |
| files on the keyboard, `_IDENT`, a keyboard's two halves | `wire::storage`, `wire::ident`, `wire::firmware` |
| a save's list of changes, and the setup as the API gives it | `wire::files`: `Change`, `apply`, `setup_json` |
| what the user does in the app, as changes, and what's left of them after a save | `wire::files`: `edit`, `as_written`, `not_there`, `rebase` |
| the keyboard's own settings, which are in its memory and not in a file | `wire::settings` |
| what's different in a backup, and what a later template changes | `wire::files`: `changes_to`, `upgrade` |
| a layer as the app draws it, and what there is to pick from | `view`: `look`, `about` |
| the heartbeat, the clock, meetings, the computer's volume, and what a board says by itself | `wire::signals` |

Whatever makes something for a board gives two things: what it made, and a list of what it left out and why (`Built`). One bad value never stops the rest.

## Rules

- **The boards get what the files say.** After an edit, write the files, read that text back, and make everything for the boards from that. Never make it straight from the edited setup: a few values are written differently from how they were set (a colour that's one of the pairs below, for one), so the keyboard would show one thing now and another once the files are read again.
- **A file keeps what this version doesn't know.** Each file's own document is kept as it was read, and writing changes only the values that mean something else now. So unknown fields, `homeBase` and how "the layer below's" was written all stay. `Setup::unread` lists what couldn't be read. To clear one of those, take it off that list, and the next write drops it from the file.
- **Before 6.0, a live edit is the difference between two states of the keyboard,** with the old files and with the new ones. With 6.0 a layer that changed is sent whole. `wire::memory::Memory` is what the keyboard has of its layers, kept the way its firmware does.
- **One cell that the keyboard doesn't take makes it refuse all of them,** in a file and in a live edit. `layers_bin::is_taken` has the firmware's rule.
- **A new field is one line** in the `fields!` list for layers or for parts. The code then doesn't compile until reading, writing, every packet and the every-field test handle it.
- **What the firmware can't do is in one table,** `GAPS` in `crates/wire/src/gaps.rs`: for which layers and which firmware, what, and why.

### Led numbers that aren't a colour

A colour is a hue and a saturation. **With 6.0, and on pedals with 2.0,** three pairs mean something else, on every layer and part: 255, 255 the layer below's, 254, 255 off, and 0, 0 the base effect. `WHITE` is white and `BLACK` is off, by name too.

**Before that** it depends on where they are:

| Numbers | Keys, dpads and wing panels; encoders of base layers | Encoders of app layers; pedals |
|---|---|---|
| 255, 255 | the layer below's | the layer below's |
| 254, 255 | off | a red |
| 0, 0 | the base effect; on an encoder, the template's colour | white |

QMK's `WHITE` and the template's `BLACK` are 0, 0, so by name they show the base effect on a key. Any other hue with no saturation, such as `[1, 0]`, is white everywhere.

The template in the firmware still means the base effect by `WHITE`. So the older files and templates are read with `with_real_colours`, which makes that the base effect by name, and a template is written with `with_white_as_numbers`. A setup looks the same after the move to 6.0.

## How it's checked

| What | How |
|---|---|
| Files, `layers.bin`, pushes, live edits and the pedals' block | `cargo test`, on four made-up setups in `crates/wire/tests/cases`. Each has the input files and `expected.json`, what the old host made from them |
| 6.0's files and cells | `cargo test`: every made-up setup there and back, and damaged files |
| 6.0's files against the firmware's own code | `ARC_KEYBOARD_FIRMWARE=<the firmware's mk22 folder> cargo test -p wire --test all firmware`. It builds the firmware's `layer_store.c` for the Mac, with the keyboard's parts and with the pedals'. **Run it after a change to `layer_cells` or `layer_files`** |
| Requests, and what's read in the replies | `crates/wire/tests/requests.json`: what the old host's own clients sent to a pretend board, and read in its answers |
| The same on real files and on random setups | `~/git/arc-host-spikes/reference/check.py real`, and `random`. On this Mac only, as it uses the user's files and a copy of the old host. **Run both after a change to `wire`;** they take 10 s each. `samples` makes `expected.json` and `requests.json` again |
| Every field on every kind of layer | `tests/all/every_field.rs`: a value arrives at the board, or a gap says why it doesn't |
| That a test would notice | `tools/mutate.py` breaks the code on purpose, in a copy |
| Keycode names and haptic effects | `tools/gen-tables.py` makes them from QMK's headers. Rerun it after updating QMK |
| Nothing private in the repo | `tools/check-private.py`, before a commit |

`ARC_HOST_CASES=<folder>` adds more cases to `cargo test`.

## Different from the old host on purpose

Everything else is the same, byte for byte, with firmware before 6.0. The old host can't use 6.0.

| What | Old host | arc-host |
|---|---|---|
| One value on an app layer's key can't be used | drops the key's other settings too | drops only that value |
| A name for a colour or a keycode | which names work depends on the kind of layer, and on pedals | every name works everywhere |
| A label or colour that the template has and `layers.json` doesn't | the template's stays | the layer's name, or white, as in the firmware's own generator. A wing panel's led is the layer below's |
| A keycode that the board lists, while the setup has its name stand for one that the board doesn't list (`DRG_TOG`) | the key stays as the factory made it | the board's own number is used |
| More than 255 settings on an app layer | the layer isn't sent | the first 255 are, and it says how many aren't |
| An app layer with the same name as a base layer | both are used | reported, kept in the file and not used |
| A live edit that removes an animation | shows once the files are saved | shows at once |
| A live edit of a text, macro or tap / hold keycode, together with a key that uses it | the key can run the old one until the files are saved | that key waits for the files |
| A label, a colour or a wing panel's led that the files had nothing for before | goes in a live edit even if it's what shows already | goes only if it changes something |
| A part of an app layer that only says "the layer below's" | takes one of the 255 settings | isn't sent |
| A colour set as one of the three pairs above | written as it is, so it means something else | written as the colour next to it |
| Order of names with letters outside ASCII in `profiles.json` | the old app's | by character, so lines can move once |

What's made for firmware before 6.0 still follows the old host byte for byte, as its tests compare it with what that made. It goes in one piece once that firmware isn't supported any more: `wire`'s `layers_bin.rs`, `memory.rs`, `push.rs` and `pedals.rs`, `files/apps.rs`, `engine`'s `Kept::Older` and what `keyboard.rs` does for it. `files/layers.rs` stays, as a firmware's template is a `layers.json`.
