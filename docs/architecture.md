# Architecture

The design from `plan.md`, as one picture. The core (`core.md`), the service and the command line (`service.md`) are built, and the app (`app.md`) has its keyboard page. The rest of the app, flashing and the browser extension aren't there yet. If this page and `plan.md` disagree, `plan.md` wins.

```mermaid
flowchart TB
    subgraph clients["Clients: hold no keyboard knowledge"]
        app["<b>App</b> · app/<br/>Tauri 2 shell, React UI<br/>window and tray"]
        cli["<b>Command line</b> · cli<br/>no flash command"]
        ext["<b>Browser extension</b><br/>later"]
    end

    subgraph service["Background service (Rust)"]
        api["<b>API</b> · service<br/>requests and events"]
        parts["<b>The rest</b> · service<br/>app in front, WLED,<br/>meeting keys, copies, logs"]
        engine["<b>Engine</b> · engine<br/>one session per board,<br/>app layers, saving, flashing"]
        subgraph core["Core: no I/O"]
            model["<b>model</b><br/>layers, parts, keycodes,<br/>templates, merging"]
            wire["<b>wire</b><br/>packets, layers.bin,<br/>profile push, files"]
            view["<b>view</b><br/>what the app shows,<br/>and what its edits mean"]
        end
        os["<b>OS layer</b> · os<br/>the same functions on each OS:<br/>macos now, windows and linux later"]
    end

    subgraph boards["Boards: firmware is a fixed contract until phase 7"]
        kb[("<b>Keyboards</b> · mk22<br/>the setup lives here")]
        pedals["<b>Foot pedals</b> · mk2"]
        sim["<b>Pretend boards</b> · sim<br/>for tests and trying things"]
    end

    subgraph computer["Computer"]
        macos["<b>macOS and other apps</b><br/>app in front, Chrome's site,<br/>picker, drives, sleep"]
        data[("<b>App data folder</b><br/>last 5 backups per board")]
        copy[("<b>Folder copy</b><br/>optional, for git history")]
    end
    wled["<b>WLED strip</b>"]

    app <-->|"Unix socket"| api
    cli <-->|"Unix socket"| api
    ext -.-> api
    api <--> engine
    api <--> parts
    parts <--> engine
    parts <--> os
    engine --> model
    engine --> wire
    api --> view
    engine <--> os
    os <---->|"raw HID"| kb
    os <---->|"raw HID"| pedals
    engine <-...-> sim
    os <--> macos
    app <-->|"running apps,<br/>the crosshair"| macos
    engine <-->|"back up, Restore"| data
    parts -->|"one way"| copy
    parts <-->|"HTTP"| wled

    classDef later stroke-dasharray: 5 5
    class ext,sim later
```

Dashed means later, or not a real board. The names after the dots are folders in `crates/`, apart from `app/` and the board versions.

## What the picture is meant to show

- **Only the service touches a board.** macOS starts it at login, with no window. Closing or crashing the app doesn't affect the keyboard.
- **The app asks the computer only for what's on its screen:** which apps run, and whose window the user clicks on to add an app. It does that through `crates/os` too. Both apps reach the service with `crates/client`.
- **The keyboard holds the setup.** A save goes from the app to the service as a list of changes, and the service applies them to what the keyboard holds now. Backups are read only by Restore. The folder copy isn't read back unless the user asks to restore from it.
- **The core does no I/O,** so all of it is tested without a keyboard.
- **A person starts every flash,** with a button in the app. The service refuses one from anywhere else.

The reasons are in `plan.md`: "Saving", "The pieces" and "One kind of layer". Where the service sits inside the app, and which permissions it needs, is in `macos-permissions.md`.
