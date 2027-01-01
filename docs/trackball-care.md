# Trackball care: the "oil change light"

**Release 1, the recording, is built and has recorded on the user's keyboard since 2026-12-27; its checks (A90-A97) are still to do. Release 2, the graph, is built since the same day (the user: rather built and empty than put off). The light is a design.** The user picked raw motion, with the maths in the app, and said yes to release 1 that day. What's marked *estimate* or *proposed* hasn't been measured or decided.

Dirt in a trackball's bearings makes the ball harder to move, and that hurts the user's hand. This records how each ball moves, shows how that changes over weeks, and in the end says when to clean it.

**In short:**

- **The proof comes from the tracking data** (the user, 2026-12-27). The keyboard sends its raw ball motion and mouse clicks to the app, which keeps them, does all the maths and draws the graph. The user does nothing for it but work as usual.
- **How it feels isn't a measure.** It gets worse so slowly that the user notices when a cleaning is already urgent. The light has to come on well before that.
- **Four measures on one graph:** flick distance, time in slow movement, acceleration and deceleration. Each is compared with the same ball just after a cleaning.
- **It should also say how often to clean.** Cleaning by the calendar probably works. The data can say whether it's too often or too late.
- **Recording starts first.** The bearings are mostly clean now, and that's the state everything is compared with. Raw motion is kept for whole cycles, so the graph and better formulas can come later and still cover it.

## What must stay true

| | |
|---|---|
| The pointer | exactly as now. The recorder reads a copy of each report and never changes one |
| Scan rate | a few scans/s lower while a ball moves, of about 3,086 (*estimate*). Nothing while the balls are still or the setting is off |
| Storage | the app has the history. The keyboard keeps only the on/off setting |
| Privacy | motion, clicks and times only. No place on the screen, app, site or key is recorded, and nothing leaves the computer. Recordings are never in the repo, a backup or a folder copy |

## On the keyboard

Firmware 6.6.0. The user flashes both halves. The code is `motion.c` and `motion_packets.c`.

**Reading.** The keyboard already polls both sensors every 10 ms and gives each ball's report to `kb_ball_report_user`, before scrolling, axes and layers change it. The input test has that hook now, so it's shared: the input test goes first, and nothing is recorded while it runs. Mouse buttons are read at the same poll from QMK's mouse keys, so a click counts whether it came from a key, a combo or a macro.

**Sending.** A new packet, `_MOTION` (`0x1A`), from the keyboard to the app. Numbers are big-endian.

| Bytes | Motion (kind 1) | Button (kind 2) |
|---|---|---|
| 0-1 | product id | the same |
| 2 | `0x1A` | the same |
| 3 | 1 | 2 |
| 4 | format, 1 | the same |
| 5 | flags: `0x01` the left ball, `0x02` its half has the USB cable, `0x04` the last packet of this motion. The top four bits: how many readings, 1 to 5 | the buttons that are down, one bit each |
| 6 | packet number, to notice a lost one | the same count |
| 7 | the sensor's speed now, in hundreds of CPI | 0 |
| 8-11 | the first reading's time, in ms | the change's time, in ms |
| 12-31 | five readings of x and y, 2 bytes each | 0 |

- A packet goes out when it has five readings, when the ball has been still for 100 ms, or when the CPI changes or a reading comes late. That's about 20 a second for a moving ball, and none for a still one.
- **Only while the app is there,** by its heartbeat, as with the scan telemetry. QMK can wait up to 100 ms on a USB send that nobody reads, once, before it stops waiting. The telemetry carries that risk today. This adds more sends to the 2.5 s before a missing heartbeat is noticed, so it's a check on the board.
- **At most one packet per ms,** from a queue of 8. If that's full, motion is dropped and the packet number shows it. Losing some motion is harmless.

**The setting.** One byte: off (the default) or on. The user's block of settings is full, all 16 bytes, so it goes in the one spare byte beside the CPIs (`kb_unused`). `cpi_save_task` writes 0 to that byte whenever a CPI changes, so it has to learn to keep it. An older firmware ignores the byte, and clears it if a CPI is changed there.

**Saying that it can.** All 20 feature places in `_IDENT` are taken, so the scan telemetry's version goes from 1 to 2.

## In the app

**The setting** is "Record motion" on the Trackball page, with a switch for each ball. It waits for "Save to keyboard" like every setting, with a restart if the recording as a whole goes on or off. With older firmware the app says that it needs newer.

**The keyboard knows only on or off,** and sends both balls while either is recorded. Arc Host leaves the other one out. Which one it is goes in the setup file on the keyboard (`recordMotion`, `crates/wire/src/files/setup_files.rs`), so every computer has it. Both are recorded at first, as the ball that wasn't cleaned is the check for the one that was.

**What's kept,** in plain text files with a JSON object on each line, as the logs are. They're by the board's id, which is the left half's serial, so it's the same board whichever half has the cable.

```
~/Library/Application Support/arc-host/trackball/<board id>/
  recordings/2026-12-27.jsonl
  days.jsonl
  marks.jsonl
```

| | What | How long |
|---|---|---|
| `recordings/` | the raw motion, a file per day | until they're over 500 MB (*proposed*), then the oldest day goes |
| `days.jsonl` | each day's results per ball, with how many moves they come from and which version of the formulas made them | always |
| `marks.jsonl` | cleanings. An older file can also have `needed`, for when the user noticed that one was. That isn't shown or entered any more | always |

A line in a recording is one stretch of motion, or one change of the mouse buttons:

```json
{"time":"2026-12-27T14:03:11.250Z","at":840112,"ball":"right","cable":true,"cpi":600,"every":10,"xy":[[3,-1],[9,-4],[14,-6]],"lost":0}
{"time":"2026-12-27T14:03:11.930Z","at":840792,"buttons":1,"lost":0}
```

- `xy` has the sensor's counts, a pair for each reading, `every` so many ms as the keyboard's clock had it. A reading that comes late starts a new line, and so does another CPI.
- `at` is the keyboard's own clock in ms, for what came after what. `time` is the computer's, and a little less exact.
- `buttons` has those that are down from then on, one bit each. They're lines of their own, as a click often comes after the ball has stopped. `cable` says whether the ball's half has the USB cable, and `lost` how many packets are missing before the line or in it.
- The service adds the line once the ball stops, and splits one after 3,000 readings (30 s), so a crash loses one stretch at most.
- `days.jsonl` is written once a minute if there's something new. What a crash loses of it is worked out from the recording again. It has each ball's distance, the time that it moved and its stretches, the day's clicks, lost packets and firmware, and under `measures` what the flicks said, by bands of top speed.
- A cleaning that's entered on the day itself also keeps how far the ball had rolled that day by then (`mm`), so that doesn't count for the clean one.
- The graph reads only `days.jsonl` and `marks.jsonl`. Recordings are read a day at a time, to work out results.
- "Delete…" leaves the other two files.

**"Export…"** writes `days.jsonl` and `marks.jsonl` to a folder that the user picks, with the recordings too if they want them. Those two files can't be made again once the recordings are gone, and they're only on this computer.

A day with two hours of actual ball motion is about 4 MB (*estimate*), so a 45-day cycle is about 200 MB and the limit holds two cycles or more. The first week shows the real number. When the formulas change, days that still have a recording are worked out again. Older ones keep their results and the graph shows the break.

**Two computers.** Each has the history of its own use, and they aren't joined. That also keeps the comparison fair, as screens and pointer speeds differ. A cleaning has a date that can be set, so it can be entered on the second one too.

## The maths

It's simple arithmetic on a stretch of at most a few seconds, done by the service when the stretch ends. Counts become millimetres by the CPI (`counts / CPI × 25.4`). Speed is averaged over a few readings. The code is `motion.rs` (what a day says) and `wear.rs` (days against clean) in `crates/service/src`. The limits are from the user's first recordings (2026-12-27, 2.6 minutes of rolling), and are to be looked at again after a week. Changing one costs nothing: `FORMULAS` goes up by one, and the service works out each day again that still has its recording.

### Seeing a flick

A flick is one quick push: from almost still, the speed rises to a clear top and falls again. It counts when

- it reaches its top speed within 150 ms, and that's over 75 mm/s. It was going to be 100, but the first recordings have four flicks between 75 and 100 for every ten above it,
- there's one top, with no second push on the way down, and it's almost still (a tenth of the top) before and after,
- no button is held and no reading is missing.

At a reading every 10 ms, a flick of 200 ms has about 20 of them (*estimate*). That's plenty for its distance and for slowing down, and few for speeding up, so that one leans on having many flicks. Reading the sensor more often would sharpen it, but it would change the pointer, so it stays as it is.

### The four measures

| Measure | What's taken | With more friction | Expected to be |
|---|---|---|---|
| **Deceleration** | how quickly the speed falls after the top, from 90% to 30% of it, among flicks with about the same top speed | quicker | the best: the hand pushes no more by then |
| **Flick distance** | how far the ball rolls after its top speed, among flicks with about the same top speed | shorter | good |
| **Slow movement** | time under about 20 mm/s, in stretches of 100 ms or more, as a share of all the time the ball moves. Also seconds a day, and for each click | more | good, and closest to what the user sees: stopping short and creeping up |
| **Acceleration** | how quickly the speed rises, from 30% to 90% of the top, in the quickest tenth of the flicks | slower | the weakest: the hand can push harder to make up for it, and that push may be what hurts |

**Why "about the same top speed":** a plain average flick distance mostly says how far away things were on the screen that day. Among flicks that got equally fast, what's left is mostly the ball. The plain distance can be drawn too.

**The hand also brakes.** Once it stops pushing, a finger can only make the ball stop sooner than friction would, never later. So the gentlest fifth of the slowing-down flicks is the closest to a ball that rolls freely. It's a fifth measure, "Glide", which is off on the graph at first.

**How much is the hand's isn't known.** In the first recordings the ball stops about 80 ms after its top speed, so it hardly ever rolls out freely. If most of that is the finger, dirt shows less in slowing down and distance than hoped, and the first cleaning will tell.

**About as fast** is within a third: there are eight bands of top speed, and a day is compared band by band, so a day of harder flicks isn't taken for a cleaner ball. **Scrolling stays out:** a day counts only what was at the CPI that the ball moved most at, as the right ball has another one when it scrolls.

Three more could come from the same recordings at no cost, and aren't built: how far the first push gets towards the click, pushes per click, and time to click among moves of the same length. 

The ball that scrolls makes flicks as well, but at 100 CPI each count is a quarter of a millimetre, and its readings reach the USB half by the cable between the halves. Its lines will be rougher.

### From a day to a line

- A day's result is the median over its flicks, and a day with too few is left out: under 20 flicks, or under a minute of rolling for slow movement. So is the day of a cleaning, as it's half and half. The line is the median of 7 days.
- **It's compared with the first 7 days after a cleaning, never with last week.** A change this slow would hide from a comparison that moves along with it. For the first cycle it's the first 7 days of recording.
- Each is shown as a change in percent from clean, turned so that **up is always worse**.
- By days, or by the distance that the ball has rolled since the cleaning. If the lines of several cycles fit together better by distance, dirt comes from use, and the light should count that instead of days.

## Is it real?

There's no way to measure the friction by itself, and the user can't feel it in time. So the proof is in the cleanings: **a measure that's about dirt gets worse slowly, and jumps back when the ball is cleaned.** Little else does that.

| Check | What it rules out |
|---|---|
| **The jump:** the 7 days before a cleaning against the 7 after | a slow change in habits or work, which wouldn't jump that day |
| **Pretend cleanings:** the same sum on every other date there is. The real one has to stand out from all of them | luck, and measures that jump about anyway. It makes one real cleaning count for much more |
| **The other ball:** it has no jump on a day when only the first one was cleaned | a change in the keyboard, the app or the user |
| **The measures against each other:** most of the four move together | a formula that measures something else |
| **Other changes:** CPI, the half with the cable and the firmware are marked on the graph. macOS's pointer speed isn't yet | a setting taken for dirt |

- These rules are written before the results, as with this many measures one will look good by luck.
- One cleaning that stands out makes a measure **likely**, and a second one makes it **shown**. The light uses only those that are shown.
- All of it is worked out again from the recordings when a formula changes, so many can be tried at once on the same weeks.

**Left out,** with the reason: a daily rating, as the user notices too late. Tests of the ball with weights or by tilting, as they can't be done in real life (the user, 2026-12-27). Swapping bearings to compare, as it's 15 to 30 minutes each time (the user, the same day). Practice targets on a page, as everyday use gives far more moves without any effort.

## How often to clean

Each cycle gives one number: how many days, and how much rolling, until the measures were some percent worse than clean. That limit comes from the data too: well under where they stood when the user noticed.

- **Until then, clean by the calendar,** with a reminder. Nobody waits for a dirty ball to get worse for the sake of data. A cleaning at any moment is a result.
- **If the lines are still flat at a cleaning,** the next one can wait a week or two longer. If they were already well up, it should come sooner. So the interval finds its place without an urgent one.
- **A cleaning that isn't by the calendar says that the user noticed,** as they clean at once then (the user, 2026-12-31). The light has to come on before that, or it's no use.

## What the user sees

A page of its own, **Trackball**, beside Devices (the user, 2026-12-27). It's about the keyboard on show, as the other pages are, and has two tabs.

**Overview** (built): for each ball, the days and the distance since the last cleaning, and when the next is due. "Cleaned" enters today, with "Undo", and "Other date…" another day. "History" lists the cleanings, to remove a mistake. Below are the reminder, a switch for recording each ball, and "Export…" and "Delete…" for what's recorded.

**Experiments** (built) has the graph and what it's from. At its top: which ball if both are recorded, by days or by the distance rolled, and since the last cleaning or all of it. The numbers here are made up:

```
 [Right trackball | Left trackball]    [Days | Distance]    [Since cleaning | All]

 Change from clean
  +30% |                                                  ___---|
  +20% |                                    ____------            |
  +10% |                    ____-------                           |
    0% |====================                                      |=========
       Dec 28          Jan 11          Jan 25          Feb 8    Cleaned

 [Deceleration] [Flick distance] [Slow movement] [Acceleration]  Glide

 Measure           Days         Clean                        Now
 Deceleration        36   1,363 mm/s²                       +21%   [Open]
 Flick distance      38       12.4 mm   Calibrating, day 3 of 7   [Open]
```

- The measures are on one graph, each with its own line. A line can be hidden, and pointing at a day shows its values.
- "Open" shows one measure by itself: in its own unit, a dot for each day, and a typical flick from just after the cleaning under one from the last 7 days.
- A change of over 20% is yellow. A cleaning is a line with its name. A change of the firmware, the CPI or the half with the cable is a thin line, and is named below the graph.
- A line has a gap where there's nothing for over a week, and at a cleaning.
- What's there is this computer's.
- `arc wear SERIAL` prints the table.

**The light,** in release 3, shows on this page and on the menu bar icon. An icon on the keyboard's own screen would need more firmware, so that's for later.

## Releases

| | What's in it | Done when |
|---|---|---|
| **1. Record** (built) | the firmware, the setting, recordings, and the Trackball page with its cleanings, the reminder, the distance and what's been recorded | on the first day: the pointer feels the same, a ball rolled a measured distance reads right within 5%, clicks have the right times, and the scan rate has barely changed |
| **2. Show** (built) | flicks, the four measures, the Experiments tab with its graph, and the export | flicks that the user makes on purpose are found, and a week's numbers look sensible. It covers everything since release 1 |
| **3. The light** | the checks for whether it's real, the light, and how often to clean | a measure is shown to be real, and the light would have come on before the user noticed, and not in the first two weeks after a cleaning |

**It still takes two cleanings,** two to three months. If no measure stands out by then, the light stays a reminder, and this page says so.

**Tests without a board.** `sim::rolling` makes days of flicks and slow moves with a known friction: one that grows over weeks and drops at a cleaning, and one that never changes, where nothing may be found. A hand that pushes harder may not look like either. `ARC_PRETEND_WEEKS=1` gives the pretend keyboard such a history, to look at the page. The firmware's part is run on the computer, as its layers and sleep tests are.

**Checks on a board:** the pointer, scrolling and drag-scroll feel the same. Scans per second with the setting on and off, both balls moving. Quitting the service while a ball moves. Changing a CPI with the setting on, then restarting: it's still on. The cable in the other half.

## What was decided

The user said yes to release 1 (2026-12-27), with these as proposed. All but the first can still change without new firmware.

| | Proposed |
|---|---|
| 1. May the firmware change for this? | yes: one minor release, flashed once. The formulas never need another |
| 2. A cleaning at the start? | no: the bearings are mostly clean, so the first cycle has begun |
| 3. Days until the reminder | 45, as the bearings are still mostly clean after three to four weeks |
| 4. Limit for the recordings | 500 MB |
| 5. The setting's default | off, on each keyboard until it's turned on |
