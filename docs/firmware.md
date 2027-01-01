# Firmware

How the app installs firmware, builds it, and gives a new board its first. Built in phase 5, on 2026-12-25. Building, and installing on both halves of a real keyboard, worked the same day. Both pedals followed the day after, with their bootloader started by hand. A new half has been tried on pretend boards only. The firmware's side is in its own `build-and-flash.md` and `bootloader.md`; the requests are in `service.md`.

A person presses the button each time. No test, tool or command does it. **It takes two clicks** (the user): "Install", then one question with the same button. That also says what would get lost, unless the page shows it already (`Remark::is_known`). Then the install has the page, with its steps (`Installing::way`). What the user has to do is there as "Action needed".

## Where builds come from

- **A firmware file** (`.arcfirmware`): one file with the keyboard's build, the pedals' newest one for each foot, and the record that `build.sh` made of its checks. The service still writes and reads them, but the app has no buttons for it since 2026-12-31, and doesn't list them: without the firmware folder there's no flashing (the user, the UI review). Nothing is downloaded (the user, 2026-12-25). It's JSON, and `flash::Release` reads it.
- **The firmware folder's archive,** on a computer where that's set (Settings, "Firmware folder"): the last builds, and those that are known to be good.

## Installing

The engine does it (`crates/engine/src/install.rs`), on one board that's named by its id:

1. It asks both halves what they have, and checks the build: the file against its record's checksum, whether it's for this board, and what becomes of the settings (`flash::check`). If there's something that the user hasn't been told, it stops there.
2. The half with the cable: its settings are read and kept in `flashes/`, its bootloader is started, and the file is copied to that bootloader's drive.
3. When the half is back, it has to say that it has the build. Settings that have moved are written back, and all are compared with what they were.
4. The other half gets it through the cable between the halves, from the keyboard itself (`other_half.rs`). From firmware 6.9.0 the first half sends what it runs, before its own files are read ("The fast loader", below). Older firmware gets the image as a file first. If its firmware is too old for that, or its settings have to be written back, the user moves the USB cable and it goes as the first one did.

- **The drive is found by its board,** never by its name: a keyboard's by the chip's serial, a pedal's by the USB port, as every RP2040 bootloader has the same serial.
- **Only what comes back counts.** A drive can vanish before the copy ends, and macOS then says that it failed, though it worked.
- **An install that was cut off goes on** when it's begun again: `flashes/` still has the settings, and a half that waits in its bootloader is found.
- **Pedals before 1.8.0 can't start their bootloader when they're asked to,** so the user does it, for each foot. Each foot has its own image. The install has to be begun first, which the page says: only a drive that comes after that is taken. A pedal that's in its bootloader without one is on the Devices page as "In bootloader", with the way out. It's known by its USB ids, since reading its drive would have macOS ask for the permission out of nowhere.
- **Every way it can end has its own words,** which begin with whether anything was written (`Stopped`).
- **Meanwhile** the keyboard and WLED show stripes, no app layer is sent and nothing is saved. The stripes on the keyboard end by themselves 10 s after the service stops telling it.
- **macOS asks for the bootloader's drive** the first time (`macos-permissions.md`).

### The fast loader

**Status:** built 2026-12-27 with firmware 6.9.0 (the user: "go for gold", 25 s for all of it). Tested on pretend boards here, and in an emulator of the chip in the firmware's repo. **The first time on a real keyboard,** the same day, by its log: 26.4 s for both halves, at the fast rate, with nothing damaged. The parts: 4.6 s to the first half's bootloader, 4.8 s to copy, 1.7 s until it was back, 14.2 s for the other half, and 0.8 s for the files. Before it, an install took 136 s by the log: 21 s for the first half, 34 s to put the image on it, and 81 s for the other half.

- **No image is put on the keyboard.** The first half has the same build and sends its own copy. The request has the checksum that it has to have. The half with the cable needs 6.9.0 for that and has it by then, so the first install of 6.9.0 already goes this way. The other half needs 5.13 or later, as before.
- **It doesn't wait for the keyboard's files.** Those take about 10 s after a flash. The half that the install waits for (`Desk::awaited`) does the install's work first (`Keeper::do_installs`), and the install ends once the files are read too.
- **A small program does the writing.** The first half puts it in the other one's memory, and it takes 1,000,000 baud, where the chip's own bootloader has 115,200. How it works, and what happens when the line is bad, is in the firmware's `build-and-flash.md`, "The fast loader".
- **If that program doesn't start** (status 19), nothing was erased. The user is told to unplug the cable and try again, and the next try goes the slow way (`Desk::slow_links`), until the service restarts.
- **The halves need a moment to meet** after the first one's start, as they swap versions once a second. The install waits up to 30 s for that, or 5 s if the build's link is another one (`Timing::flash_meet`): the fingerprint also changes when the halves can still talk. Only then is the USB cable asked for.
- **A try after a failure** doesn't wait 30 s for a half that has no firmware (`Seat::unfinished`).

**What to look for in the log** after an install (`service.jsonl`, or the Metrics page under "Logs", with "firmware" clicked). Each is a line of its own, and a `warning` if it isn't as it should be:

| Line | Fine | Look closer |
|---|---|---|
| `it's back, and the install goes on before its files are read` | once for the first half | missing: it waited for the files, about 10 s more |
| `asked again, as it has just started: …` | none, or one | several: the half is slow to answer after its start |
| `other half: bootloader: …` | `answered`, under 1 s | `no answer`: the other half never got to its bootloader |
| `other half: at … ms: goes at 1000000 baud` | once | `fell back to 115200`: the line is bad at the fast rate. It still works, about 30 s slower |
| `other half: at … ms: … again, …` | none, or one `hello` with no answer, as the loader is still starting (seen the first time) | what was sent again and why. A few are harmless |
| `other half: at … ms: sector … erased in … ms` | three, about 1 s each | over 2 s |
| `other half: method: …` | `fast`, `result 0 in phase 7` | anything else, or `on its own clock`, `it crashed` |
| `other half: times in ms: …` | the first time: bootloader 652, loader 442, hello 164, erase 2224, write 4465, check 337 | the one that's far off |
| `other half: back with it after … ms` | about 11 s, or up to 14 s with the wait for the first half's startup screen | `failed after … with status … in step …`: the statuses are in the firmware's `rom_link.c` |
| `it has the new firmware, after … s` | about 25 | |

`build-and-flash.md` has a table from each of these to what to suspect.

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
