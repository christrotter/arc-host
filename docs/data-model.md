# Data model

The model in `crates/model`, and what the service adds to it (`crates/engine`). Both are built, and the code wins over this page. Only the keyboard's global settings aren't handled yet. The file formats are the ones the keyboard has today (firmware 5.48.1) and stay as they are until phase 7. How files and packets are made from the model is in `core.md`.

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
| Encoder | one per turn direction | still, and one per direction | on the still colour, plus a turn style (`sides`, `meter`) | effect per direction |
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

## How it maps to today's files

`layers.json` and `profiles.json` become one `Setup` when read, and are split again when written.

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
- **A colour or keycode can go by any name on any layer.** The firmware's names count first, then QMK's. Until phase 6 a name that the old host doesn't know in that file is written as its numbers.
- **Not in the setup, because it's worked out from it:** `layers.bin`, the profile packets and the pedals' layer block.
- **Only read:** `layers-factory.json` (the template Reset uses) and `layer-names.json`.

## Gaps

What today's firmware or its files can't do for a layer is in one table, `GAPS` in `crates/wire/src/gaps.rs`: for which layers, what, and why. The app shows the reason next to the setting, and closing them is phase 7's work list. The ones that a user is most likely to meet:

| Layers | Can't be done |
|---|---|
| App layers | an encoder's or a pedal's leds off; more than 8 different animations (the other layers share 32) |
| Base layers | a name for what an encoder does; a new layer, or another order; an animation on a key, a dpad or a pedal whose colour is the layer below's |
| Every layer | a text, a macro or a tap / hold on a pedal; white by its name on a key, which shows the base effect |
