# Architecture

The design from `plan.md`, as one picture. The core is built (`core.md`), the rest isn't yet. If this page and `plan.md` disagree, `plan.md` wins.

```mermaid
flowchart TB
    subgraph clients["Clients: hold no keyboard knowledge"]
        app["<b>App</b> · app/<br/>Tauri 2 shell, React UI<br/>window and tray"]
        cli["<b>Command line</b> · cli<br/>no flash command"]
        ext["<b>Browser extension</b><br/>later"]
    end

    subgraph service["Background service (Rust)"]
        api["<b>API</b> · service<br/>requests and events"]
        engine["<b>Engine</b> · engine<br/>one session per board,<br/>sync, push, flashing"]
        subgraph core["Core: no I/O"]
            model["<b>model</b><br/>layers, parts, keycodes,<br/>templates, merging"]
            wire["<b>wire</b><br/>packets, layers.bin,<br/>profile push, files"]
        end
        os["<b>OS layer</b> · os<br/>one interface: macos now,<br/>windows and linux later"]
    end

    subgraph boards["Boards: firmware is a fixed contract until phase 7"]
        kb[("<b>Keyboards</b> · mk22<br/>the setup lives here")]
        pedals["<b>Foot pedals</b> · mk2"]
        sim["<b>Pretend boards</b> · sim<br/>tests only"]
    end

    subgraph computer["Computer"]
        macos["<b>macOS and other apps</b><br/>app in front, Chrome's site,<br/>picker, drives, sleep"]
        data[("<b>App data folder</b><br/>last 5 backups per board")]
        copy[("<b>Folder copy</b><br/>optional, for git history")]
    end

    app <-->|"Unix socket"| api
    cli <-->|"Unix socket"| api
    ext -.-> api
    api <--> engine
    engine --> model
    engine --> wire
    engine <--> os
    engine <---->|"raw HID"| kb
    engine <---->|"raw HID"| pedals
    engine <-...-> sim
    os <--> macos
    engine <-->|"back up, Restore"| data
    engine -->|"one way"| copy

    classDef later stroke-dasharray: 5 5
    class ext,sim later
```

Dashed means later, or used only in tests. The names after the dots are folders in `crates/`, apart from `app/` and the board versions.

## What the picture is meant to show

- **Only the service touches a board or asks the OS anything.** macOS starts it at login, with no window. Closing or crashing the app doesn't affect the keyboard.
- **The keyboard holds the setup.** A save goes from the app to the service as a list of changes, and the service applies them to what the keyboard holds now. Backups are read only by Restore. The folder copy isn't read back unless the user asks to restore from it.
- **The core does no I/O,** so all of it is tested without a keyboard.
- **A person starts every flash,** with a button in the app. The service refuses one from anywhere else.

The reasons are in `plan.md`: "Saving", "The pieces" and "One kind of layer". Where the service sits inside the app, and which permissions it needs, is in `macos-permissions.md`.
