# Firmware

How the app installs firmware, builds it, and gives a new half its first. Built in phase 5, on 2026-12-25. Building, and installing on both halves of a real keyboard, worked the same day. Both pedals followed the day after, with their bootloader started by hand. A new half has been tried on pretend boards only. The firmware's side is in its own `build-and-flash.md` and `bootloader.md`; the requests are in `service.md`.

A person presses the button each time. No test, tool or command does it.

## Where builds come from

- **A firmware file** (`.arcfirmware`): one file with the keyboard's build, the pedals' newest one for each foot, and the record that `build.sh` made of its checks. "Save as a file…" writes one, and "Open a file…" on any computer keeps it there. Nothing is downloaded (the user, 2026-12-25). It's JSON, and `flash::Release` reads it.
- **The firmware folder's archive,** on a computer where that's set (Settings, "Firmware folder"): the last builds, and those that are known to be good.

## Installing

The engine does it (`crates/engine/src/install.rs`), on one board that's named by its id:

1. It asks both halves what they have, and checks the build: the file against its record's checksum, whether it's for this board, and what becomes of the settings (`flash::check`). If there's something that the user hasn't been told, it stops there.
2. The half with the cable: its settings are read and kept in `flashes/`, its bootloader is started, and the file is copied to that bootloader's drive.
3. When the half is back, it has to say that it has the build. Settings that have moved are written back, and all are compared with what they were.
4. The other half gets it through the cable between the halves, from the keyboard itself (`other_half.rs`). If its firmware is too old for that, or its settings have to be written back, the user moves the USB cable and it goes as the first one did.

- **The drive is found by its board,** never by its name: a keyboard's by the chip's serial, a pedal's by the USB port, as every RP2040 bootloader has the same serial.
- **Only what comes back counts.** A drive can vanish before the copy ends, and macOS then says that it failed, though it worked.
- **An install that was cut off goes on** when it's begun again: `flashes/` still has the settings, and a half that waits in its bootloader is found.
- **Pedals before 1.8.0 can't start their bootloader when they're asked to,** so the user does it, for each foot. Each foot has its own image. The install has to be begun first, which the page says: only a drive that comes after that is taken. A pedal that's in its bootloader without one is on the Devices page as "In the bootloader", with the way out. It's known by its USB ids, since reading its drive would have macOS ask for the permission out of nowhere.
- **Every way it can end has its own words,** which begin with whether anything was written (`Stopped`).
- **Meanwhile** the keyboard and WLED show stripes, no app layer is sent and nothing is saved. The stripes on the keyboard end by themselves 10 s after the service stops telling it.
- **macOS asks for the bootloader's drive** the first time (`macos-permissions.md`).

## Building

The service runs `./build.sh build` in the firmware folder, in the user's own shell, so it finds what a terminal would. All that it says is in `build.jsonl`, with that of the builds before it. For the pedals it's the folder next to it, `arcpedals_mk2`. It never runs anything there that flashes.

**A new template** is what the keyboard in use has saved, with the next version and a line in the template's `CHANGELOG.md`. The firmware's own `gen-layers.py` has to agree, or both files are put back as they were.

## A new half

For a half with nothing on it, not even a bootloader, on a computer with the firmware folder (`crates/service/src/bare.rs`). It needs `dfu-util` (`brew install dfu-util`) and the firmware's `tools/tinyuf2-build.py`, which finds the bootloader's source by itself.

- **Only an empty half is written,** or one that was begun here and cut off. So it can't be a keyboard that works. The old app could also wipe a half that has something on it, and give it a newer bootloader: this can't.
- **Only the chip's flash is written, never its option bytes,** which could lock the chip for good. Whatever goes wrong, the half can be begun again: its first bootloader is in the chip and can't be overwritten.
- **One chip at a time.** With two of them waiting, it says so and does nothing.
- What's written is read back and compared. It's done once the half is on USB with that firmware.

## Trying it without a board

`crates/service/examples/pretend.rs` makes a firmware folder at `FOLDER/firmware/arcboard_mk22`, with builds, a `build.sh` and a pretend `dfu-util`. Pick that folder on the Settings page. `bootloader keyboard`, `swap keyboard` (the cable goes to the other half) and `plug bare` are for the parts that a person does.

## Odd behaviour

Things a keyboard does that look like a fault but have an explanation. Real faults go in the issue lists.

### The paddles don't work, but every other key does

**The switch on the mainboard that says left or right is probably set to the wrong side.** Seen on 2026-12-26, on a right half with a new mainboard that was set to left: the input test took its keys, thumbs and dpad as the left half's, but not its three paddles.

- **Why:** the switch (pin B12) tells the firmware which half of the key table to use. The two halves use the same rows and columns for every key except the paddles: rows 7-9, column 4 on the left and column 3 on the right (`keyboard.json`). So on the wrong side the other keys still land on a key, though it's the other half's, and the paddles land where there is none.
- **How to tell:** the input test logs `left R7C3 went down, which isn't a key: a short?`, and the same for R8C3 and R9C3. It isn't a short. A left half set to right would give `right R7C4` to `R9C4` (from the code, not seen).
- **Which half's switch counts:** for keys, the one on the half with the USB cable. It puts its own keys on the side its switch says and the other half's on the opposite side, so a wrong switch there should stop both halves' paddles (from the code, not seen).
- **From firmware 6.1.0** the input test's line asks about the switch instead of a short. If both halves are set to the same side, both screens say `BOTH SET TO LEFT` (or `RIGHT`), and so do the window and the log.
- **What to do:** set the switch to the right side and restart that half, as it's read only at the start. The log's `selftest:` line then says `left (usb)` or `right (usb)`, whichever it now is.

Why the paddles are on different columns isn't written down anywhere. A broken paddle cable also stops all three (the firmware's issue 25), but then nothing is logged when they're pressed.
