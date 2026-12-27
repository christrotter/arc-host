# What's new

Each version of the app, the newest first. `tools/release.sh` puts a version's part on its release, and the app shows it before an update. So it's written for the people who use the app: a line for each thing that they'd notice.

## Next

- There's a new page, "Trackball". A bearing with dirt in it makes a ball harder to move, so slowly that it's hard to notice. The page has when you cleaned each ball, how far it has rolled since, and a reminder after 45 days, or as many as you pick.
- It can also record how the balls move, to find out later when a cleaning is really due: Devices, the keyboard, "Record trackball motion". It's off until you turn it on, stays on your computer, and has no places on the screen, apps or keys in it. It needs firmware 6.6 on both halves.
- "Experiments" on that page has a graph of what's recorded: how quickly each ball loses speed, how far a flick goes, how much of the time it creeps, and how quickly it gets going, all against when it was clean. It needs a week to learn what clean is. Which of them show dirt has to be found out, over a cleaning or two.
- "Export history…" there saves it all to a folder.
- There's another new page, "Insights": graphs of how many scans your keyboard does, over an hour, a day, or all the time that Arc Host has seen it, with your saves, firmware installs and errors marked. Drag or scroll to look closer, down to single seconds for the last few days. It also has what's in your logs from before this version, and "Export history…" saves it for a spreadsheet.
- The 8-bit theme has new lettering that's easy to read.
- The keyboard and the pedals look the same in every theme and palette, as in System. 8-bit doesn't draw them in big pixels any more.
- A theme and its colours are two choices now: Settings, "Look", "Palette". Any palette goes with any theme, light and dark. "Customize…" makes one of your own, also from colours that you paste. "Keyboard palette" is one of them now, as "The keyboard’s own".
- There's a new theme, "Art deco locomotives", with four palettes.
- And another, "Industrial supercomputer": a machine room with perforated doors and status lights, also with four palettes.
- And "Thinking Machines supercomputer": behind the keyboard, faint and out of focus, stand black cubes full of small lights. It has four palettes too.
- You can have themes of your own, with your fonts, pictures and palettes: Settings, "Look", "Show the folder". What you change in one shows at once. How to make one, also with an LLM from a picture, is in [docs/themes.md](https://github.com/christrotter/arc-host/blob/main/docs/themes.md).
- The Settings page starts with "Service", which has "Start", "Stop" and "Restart", and whether it starts at login. "This app", with the updates, is right below it.
- A keyboard with ERM haptic motors can be set to them: Devices, the keyboard, "Haptics", "Motors". It needs firmware 5.50 on both halves.
- When the keyboard falls asleep, a WLED strip goes over to its sparkle led by led, in the time that the keyboard takes. It needs firmware 6.4, and WLED 16 for led by led; an older one fades.
- An encoder that changes the volume can show it: click the encoder and pick "volume" under "Animation". Its leds are a VU meter, green, yellow and red: bright up to the volume and dimmer after that. The three colours, the brightness and how dim can be changed. It needs firmware 6.7 on both halves. With 6.8, the leds after the volume can also be one colour, such as white, or off.
- Installing firmware on both halves is much faster from firmware 6.9: about half a minute, where it took over two. The first install of 6.9 has it already.
- With two keyboards plugged in, the one that's not in use can be changed too: click it on the Devices page. The top of the window and the save button say which one it is.

## 0.3.0

- The Logs page has buttons for "Error", "Warn", "Info" and "Debug", and for what a line is about, such as layers, firmware or WLED. It starts with only errors and warnings.
- Earlier firmware builds stay in the logs. Before, each new one replaced the last.
- Settings, "Logs", has how many files are kept, how big they get, extra debug lines, and "Clear logs…".

## 0.2.0

- Arc Host looks for updates once a day, and installs one with a click. Settings, "This app", has it.
- The first time it's opened on a Mac, it shows what to turn on.
- The icon in the menu bar is there after you log in.
- Firmware can be installed on the keyboard and the pedals, from the Devices page.
- With two keyboards plugged in, the one in use stays the same when Arc Host starts again.
