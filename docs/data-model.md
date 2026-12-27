# Data model

The model in `crates/model`, and what the service adds to it (`crates/engine`). Both are built, and the code wins over this page. The file formats depend on the keyboard's firmware: from 6.0 there's one for every layer, and before that there are the old host's. How files and packets are made from the model is in `core.md`.

## The setup

A **setup** is everything the user configures that lives in files on one keyboard. The pedals have none of their own: their keys are parts of the keyboard's layers.

```mermaid
classDiagram
    direction TB

    class Setup {
        template: id, version
        app layers' place: label, colour
        unread: what couldn't be read
    }
    class Layer {
        name
        label
        colour
    }
    class When {
        <<one of>>
        Always
        Key turns it on
        Trackball moves
        App or site in front
    }
    class Match {
        <<one of>>
        bundleId
        name
        domain
        unknown kind, kept
    }
    class Settings {
        animation, with targets
        trackball: left, right, automouse
        haptics: keys, ring, upper, lower, when
    }
    class Part {
        id: L_R1_C1, L_RING, PEDAL_L_TOE
        kind: decides which fields it has
    }
    class Field {
        <<one of>>
        nothing: the layer below's
        a value
    }
    class Keycode {
        name
        kind: combo, modTap, macro, tapHold...
        led: default colour
        detail
    }
    class Preset {
        name
        effect
        period, depth, stagger
        colour, colour2
    }

    Setup "1" *-- "1..*" Layer : by name
    Setup "1" *-- "*" Keycode
    Setup "1" *-- "*" Preset
    Layer "1" *-- "1" When
    When "1" *-- "*" Match : app or site only
    Layer "1" *-- "1" Settings
    Layer "1" *-- "*" Part
    Settings "1" *-- "*" Field
    Part "1" *-- "*" Field
    Field ..> Keycode : by name
    Field ..> Preset : by name
```

- **A base layer and an app layer are the same type.** Only `When` differs.
- **The app shows a base layer's `When` but doesn't edit it.** It follows from which keys turn the layer on, and from the automouse for the mouse layer. An app layer's is edited: its list of apps and sites, and the page with the app's shortcuts.
- **A setting that a layer leaves out is the layer below's,** and past the bottom layer the keyboard's global setting. A pedal's is then what's built into the pedals. An led can also be off, or show the base effect. Reset is a different thing: it puts back the template's value.
- **A higher layer wins, and the keyboard says which is higher.** The order is part of its firmware, and the files list the layers in another one. All app layers share one place, just above the bottom layer, and at most one is on. A site match beats an app match.
- **Keycodes and presets are used by name.** Their numbers are worked out when packets are made, because they change with the firmware and the file.

### What each kind of part has

| Part | Keys | Leds | Animation | Haptic |
|---|---|---|---|---|
| Key, thumb, dpad direction | one | one | yes | effect, and when |
| Paddle, dpad press | one | none | no | effect, and when |
| Encoder | one per turn direction | still, and one per direction | on the still colour, plus a turn style (`sides`, `meter`). From firmware 6.7, `volume` is one more animation: a VU meter of the computer's volume in place of both, while its turns are volume keys. It has `colour`, `colour2` and `colour3` from quiet to loud, `brightness` (1-100%) and `dim` (0-100% of that, for the leds after the volume), and no period or depth. From firmware 6.8, `rest` is `dim` or `colour`: with `colour`, those leds are `restColour` at `restBrightness` (0-100%), or off when `restColour` is `___o___`. What's set for the other choice stays in the layer, so it's there when the user goes back. No setup has to define it | effect per direction |
| Pedal | one, no mk22 custom keycodes | one | yes | no |
| Wing panel logo, surround | none | one | no | no |

A field that a part doesn't have isn't offered on any layer. That's a fact about the hardware or firmware, not a gap between kinds of layer.

## Boards, saves and backups

```mermaid
classDiagram
    direction LR

    class Board {
        id: the left half's serial
        serial: of the half on USB
        device: mk22 or pedals
        firmware version
        features, from _IDENT
        active: yes or no
    }
    class GlobalSettings {
        brightness, CPI, haptics
        haptic motors: LRA or ERM, and what they need
        tapping term, hold mode
    }
    class Setup {
        see above
    }
    class FileVersion {
        name
        crc, size
        generation
        writer, time
    }
    class Save {
        list of changes
    }
    class Change {
        layer, part, field
        was
        now
    }
    class Backup {
        board id
        time
        the files as they were
    }

    Board "1" *-- "0..1" Setup : keyboards only
    Board "1" *-- "1" GlobalSettings : in its settings, not in a file
    Setup "1" ..> "1..*" FileVersion : stored as
    Save "1" *-- "1..*" Change
    Save ..> Setup : applied to what the keyboard holds now
    Backup "0..5" --> "1" Board : on the computer
```

- **A change carries the value it replaces.** If `was` still matches the keyboard, the change is applied. If not, the same field was changed elsewhere, and the app asks. The fields here are for a layer. A change to a keycode or preset names that instead, and covers all of it, as today's merge does.
- **A backup is only used by Restore,** never as a source.

## How it maps to the files

**Firmware 6.0** has a file for each layer, whatever turns it on. Its JSON has the names of the model: `name`, `when`, `settings` (the label is one of them) and `parts`, each part with its fields. The named keycodes and animations are in `keycodes`, and the template, the app layers' place and WLED's address in `setup`. The format is in the firmware's `layer-files.md`.

**Before 6.0,** `layers.json` and `profiles.json` become one `Setup` when read, and are split again when written.

| Model | Base layer, in `layers.json` | App layer, in `profiles.json` |
|---|---|---|
| Layer name | `name` (`_NAV`) | the profile's key (`VS Code`) |
| When | not stored: worked out from the bottom layer, the layer keys and the automouse | `match` |
| Settings | `animation`, `trackball`, `haptic` | the same names |
| Key | `keys`, by row and column | `slots.<part>.keycode` |
| Encoder's turns | `encoders` | `ccw`, `cw` |
| Led | `leds`, `dpad`, `pedalLeds`, `panelLeds` | `led` |
| Encoder's leds | `encoderLeds`: still, ccw, cw | `led`, `ccwLed`, `cwLed` |
| Animation | `ledAnims`, `dpadAnims`, `encoderAnims`, `pedalAnims` | `anim` |
| Turn style | `encoderTurns` | `turn` |
| Haptic | `haptics`, `encoderHaptics` | `haptic`, `ccwHaptic`, `cwHaptic` |
| Pedal's key | `pedalKeys` | `slots.PEDAL_*.keycode` |
| Inherit | `_______`, `___t___`, or the part left out | the field left out |
| Keycodes, presets | `keycodes`, `animations` | none: they use the ones in `layers.json` |

- **`_APP` in `layers.json`** (`"host": true`) isn't a layer in the model. It marks the app layers' place in the stack, and its label and colour are kept with the setup.
- **How "the layer below's" was written stays in the file's own document,** not in the model: a transparent cell or a missing part. So do fields that this version doesn't know. See "Rules" in `core.md`.
- **A colour or keycode can go by any name on any layer.** The firmware's names count first, then QMK's. In the files of firmware before 6.0, a name that the old host doesn't know there is written as its numbers.
- **Not in the setup, because it's worked out from it:** `layers.bin`, the profile packets and what the pedals get.
- **Only read:** `layers-factory.json` (the template Reset uses) and `layer-names.json`.

## Gaps

What the firmware or its files can't do for a layer is in one table, `GAPS` in `crates/wire/src/gaps.rs`: for which layers and which firmware, what, and why. The app shows the reason next to the setting. The ones that a user is most likely to meet:

| Layers | Can't be done |
|---|---|
| App layers | before 6.0: an encoder's led off, and more than 8 different animations (the other layers share 32). Before the pedals' 2.0: a pedal's led off |
| Base layers | a new layer, or another order. Before 6.0: a name for what an encoder does, and an animation on a key or a dpad whose colour is the layer below's. Before the pedals' 2.0: that on a pedal, and another colour for the lights between the pedals |
| Every layer | before 6.7: an encoder's leds showing the volume. A text, a macro or a tap / hold on a pedal. Before 6.0 also white by its name on a key, which shows the base effect |
