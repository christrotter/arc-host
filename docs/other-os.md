# Arc Host on another OS

For whoever builds a part of Arc Host for Windows or Linux, a person or an agent. Only macOS is written. This page says what each OS has to supply, what that promises to the rest of the program, how macOS does it, and what's known about the others. The plan for Windows as a whole is in `plan.md`, "Windows (on hold)".

**What's marked "suggested" comes from knowing the OS's interfaces. Nobody has built or tried it.** Correct this page when you do.

## Where it goes

- Code for one OS is in `crates/os` and the app's Tauri shell, nowhere else. `crates/model/tests/os_code.rs` fails otherwise.
- `crates/os/src/macos/` is macOS's module. Another OS gets its own folder next to it with **the same functions**, and `crates/os/src/lib.rs` picks one (`use macos as this`). What they share, such as `App` and `Known`, is in `lib.rs`.
- The rest of the program calls `os::…` and never asks which OS it's on. If a function can't do its job on an OS, it says so with what it returns (`None`, `NotFound`, an error that a person can read), and the feature is quiet there.
- The firmware, the packets, the files, the setup and the page are the same everywhere. If you want to change one of those for your OS, something's wrong: ask first.
- What a tester checks on your OS goes on its own page, `docs/testing/<os>.md`, as `macos.md` is for macOS.

## What to build, by function

The comment on each function in `crates/os/src/macos/` is its full promise. Read it first. This is the list, and what's easy to miss.

| Functions | What for | macOS | Suggested |
|---|---|---|---|
| `watch_front` | the app in front, for app layers | `front.rs`, a notification from AppKit on the main thread | Windows: `SetWinEventHook` with `EVENT_SYSTEM_FOREGROUND`. Linux: X11's `_NET_ACTIVE_WINDOW`; Wayland has no common way |
| `watch_volume` | encoders that show the volume | `volume.rs` | "The volume" below |
| `site`, `BROWSER`, `allow_site` | a layer for a site | `events.rs`, an Apple Event to Chrome | a browser extension with native messaging |
| `allow_control`, `show_privacy` | permissions, for the meeting keys | `events.rs`, `docs/macos-permissions.md` | an OS without such a permission says `Yes` |
| `running_apps`, `installed_apps`, `app_with_id`, `app_with_name`, `app_at`, `pick_app` | picking an app for a layer | `apps.rs`, `crosshair.rs` | "The installed apps" below |
| `open_address`, `reveal` | showing an address or a file | `apps.rs` | |
| `keep_frame`, `pick_file`, `pick_folder` | the window | `window.rs` | |
| `login` | the service starts at login, and stops and starts ("Start at login" below) | `login.rs`, launchd | Windows: a normal program started at sign-in, not a Windows Service, which can't see the app in front. Linux: a systemd user unit |
| `update` | a new version takes the old one's place | `update.rs`, `docs/releases.md` | |
| `Bootloaders` | finding a board's bootloader drive by its USB serial | `drives.rs`, `docs/firmware.md` | It must never pick a drive that it isn't sure of |
| `in_shell`, `end_group`, `installed` | building the firmware | `shell.rs` | |
| `Stop`, `is_running`, `time` | small things | `process.rs` | |
| `folders`, `computer_name`, `start_screensaver`, `OS` | small things | `mod.rs` | Windows' folders are in `plan.md` |
| `find_on_network` | "Find WLED" | `mod.rs`, macOS's own `dns-sd` | "Finding WLED" below |
| `Hid` | USB | `usb.rs`, not macOS's alone: it uses `hidapi` | hidapi has Windows and Linux too. Linux needs a udev rule before a user may open the board |
| `Listener`, `Connection`, `SOCKET` | the service's API | `socket.rs`, a Unix socket | Linux: as it is. Windows: a named pipe |

## By feature

One section for each feature that needs more than the table says. A new feature with OS code gets its section in the same change, with: what the person sees, what the function promises, how macOS does it and what was learned, what's suggested for the others, and how to tell that it works.

### Start at login

**What the person sees.** A checkbox, "Start at login", on the Settings page. It only says what happens at the next login: unchecking it doesn't stop the service, and checking it doesn't start it. Start, Stop and Restart are buttons of their own.

**What the functions promise.** `login::set_at_login` changes only that. `login::status` says `On`, `NotAtLogin` (it can run now, and isn't started at the next login), `Off` (never turned on here, or off with `arc service off`), `NeedsUser` or `NotFound`. `login::start` and `restart` leave the choice as it is. `login::may_run` is asked by the service and by the app's icon when they start, and they end at once if it says no.

**How macOS does it.** `SMAppService` has no such switch: taking the service out of the login items ends it. So it stays in them, and a file `not-at-login` in the service's folder holds the login in which it may run: the computer's `kern.bootsessionuuid` and the login session's number (`getaudit_addr`). launchd starts the service at the next login, it finds another login in the file, and ends without an error, so launchd leaves it. "Start" writes the login of now into the file.

**For the others.** Windows: the entry for sign-in (the `Run` key or a task) can be taken away without ending the program, so `may_run` is always true. Linux: `systemctl --user disable` without `--now` does the same.

**How to tell that it works.** Check M23 in `docs/testing/macos.md`.

### The volume

**What the person sees.** An encoder whose turns are volume keys has one more animation to pick, "volume". Its leds are then a VU meter, green, yellow and red: bright up to the volume and dimmer after that, in whatever colours and brightness the user has set.

**What's the same on every OS.** The keyboard draws the bar (`volume_leds.c`, from firmware 6.7), and gets one number from the computer, 0 to 255, and whether it's muted (`wire::signals::volume`). The engine sends it on each change and every 2 s, as the keyboard forgets it after 5. The volume keys are standard USB ones that every OS knows.

**What the OS supplies.** One function, `watch_volume(hear)`:

- It runs on a thread of its own and never returns.
- It calls `hear` once at the start, then only when the level or the mute has changed.
- `level` is **what the OS's own slider shows,** as 0 to 255, not decibels and not the sound's power. At half on the slider, half of the leds are lit.
- Muted is `is_muted`, with the level left as it is.
- `None` is an output without a volume that the OS can set, such as some screens over HDMI, or no output at all. The encoder then looks as it does without the animation.
- It follows the **default output.** When the user goes from speakers to headphones, it says the headphones' volume.
- A person turning the encoder watches the leds, so a change should get there within about 50 ms. Use the OS's notifications. Reading it again every 2 s is only for outputs that don't say.
- It only reads. It never sets the volume, and needs no permission.

**macOS** (`crates/os/src/macos/volume.rs`): CoreAudio. The default output is `dOut` on the system object. Its volume is `vmvc`, the "virtual main volume", which is the menu bar's slider also for outputs that only have a volume per channel. That property is AudioToolbox's, so the program links it. `mute` is missing on some outputs, which counts as not muted. Listeners go on all three, and move along when the default output changes. They're called on a thread of CoreAudio's, so they only wake the function's own.

**Windows** (suggested): `IMMDeviceEnumerator::GetDefaultAudioEndpoint(eRender, eConsole)`, then its `IAudioEndpointVolume`: `GetMasterVolumeLevelScalar` (the slider, 0 to 1; not `GetMasterVolumeLevel`, which is decibels) and `GetMute`. `RegisterControlChangeNotify` says when it changes, and `IMMNotificationClient::OnDefaultDeviceChanged` when the output does. Don't call the endpoint from inside those callbacks: wake the thread.

**Linux** (suggested): PulseAudio's client library, which PipeWire answers too: subscribe to sinks and the server, and read the default sink. The slider is the volume over `PA_VOLUME_NORM`. It can be more than 100%, which is 255 here. With several channels, take the loudest, as `pavucontrol` does.

**How to tell that it works.** A test next to the code compares it with what the OS says in another way (macOS's asks AppleScript). It only reads, and passes where there's no output, as on GitHub's computers. Then A86 to A89 in `docs/testing/any-os.md`, on a keyboard.

### Finding WLED

**What the person sees.** "Find WLED" next to the address on WLED's page (Devices). For 3 seconds it says "Searching...", then there's a button with the address of each strip on the local network. A click puts it in the field.

**What the function promises.** `find_on_network("_wled._tcp", wait)` looks for `wait` and gives each address once, such as `wled-desk.local`. None is an empty list and not an error. The service asks for it, not the app's window, so the OS asks for its permission once, for the same program that talks to the strip.

**How macOS does it.** WLED announces itself over Bonjour (mDNS) as `_wled._tcp`. `dns-sd -B` lists what's there until it's stopped, a line for each. The strip's name with `.local` behind it is its address, as WLED uses the same name for both.

**For the others** (suggested). Windows 10 and later: `DnsServiceBrowse` in `dnsapi.dll`, and Windows itself resolves `.local` names. Linux: `avahi-browse -t -p _wled._tcp`, if Avahi runs.

**How to tell that it works.** Check A129 in `docs/testing/any-os.md`, and for macOS's question M12 in `macos.md`.

### The installed apps

**What the person sees.** "Add app layer" and "Copy to another app..." list every app on the computer: those that were in front lately, then those that run, then the rest by name. A search leaves what fits.

**What the function promises.** `installed_apps` gives each app once, with its id, the name that people know and a picture, by name. The id is the same that `watch_front` gives for it, or its layer would never come on. An app that never has a window isn't there. It may take a moment: the page shows those that run first.

**How macOS does it.** It looks for `.app` in `/Applications`, `/System/Applications` and the user's own `Applications`, up to three folders deep, as Utilities and some makers have a folder. It takes 0.16 s with their pictures. One with `LSBackgroundOnly` is left out.

**For the others.** Windows: the shortcuts in both Start menu folders, and packaged apps from `shell:AppsFolder`. The id has to be worked out from what the shortcut starts. Linux: the `.desktop` files in `$XDG_DATA_DIRS/applications`, without those with `NoDisplay`. (Suggested, untested.)

**How to tell that it works.** Check A140 in `docs/testing/any-os.md`, with an app that doesn't run.
