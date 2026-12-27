# Checks on Windows

For people who try Arc Host on their own Windows computer. Do "Build it" first, then [the checks for every computer](any-os.md), which also say how to report, then the rest of this page.

You need Windows 11. There's no version to download yet, so it has to be built.

**Not on Windows yet:** layers for sites in Chrome, the meeting keys, updates from inside the app, and the Alt-Tab keycodes (`ALT_TAB`, `SFT_ALT_TAB`, `SUP_ALT_TAB`), which need new firmware. Skip the checks that are about those.

## Build it

- [ ] **W1. Build it.** Install [Rust](https://rustup.rs), [Node](https://nodejs.org) 26 and [Git](https://git-scm.com). In Git Bash, in the arc-host folder:

  ```
  (cd app/ui && npm ci && npm run build)
  cargo build --release -p service -p cli -p app
  ```

  `target\release` then has `arc-host.exe`, `arc-service.exe` and `arc.exe`. Keep the three together, and where they are: Windows starts them from there.
- [ ] **W2. Turn it on.** Quit any other program for the keyboard first. Open `arc-host.exe`. It says "Welcome to Arc Host". Under "Service" click "Start": within a few seconds it says "Running", and "Start at login" is "On".
- [ ] **W3. The keyboard is there.** Plug it in. The window shows its layers within a few seconds. Type for a minute: nothing's missed or doubled.

## The icon and the window

- [ ] **W4. The icon.** It's near the clock, maybe behind the arrow there. A click on it shows the window, and another hides it. A right-click has "Open Arc Host" and "Quit Arc Host".
- [ ] **W5. Only one.** Open `arc-host.exe` again while it runs. The window that's there comes to the front, and there's still one icon.
- [ ] **W6. The keyboard doesn't need the window.** Quit Arc Host from the icon. Layers for apps still come and go on the keyboard.
- [ ] **W7. The shortcuts.** In the window, Ctrl+S saves, Ctrl+Z undoes and Ctrl+Shift+Z redoes. Ctrl+1 to Ctrl+5 show the five pages, and Ctrl+, shows Settings. Ctrl+F goes to the search on Keycodes and on Logs.
- [ ] **W8. Where the window was.** Move the window and make it smaller, close it, and open it again from the icon. It's as you left it.

## Layers for apps

- [ ] **W9. Point at an app.** Click "Add an app", then "Point at it", then a window of another app. That app is picked, and its window doesn't react to the click. Do it again and press Esc: nothing is picked.
- [ ] **W10. An app's layer.** Pick an app such as Notepad, change a key's led on its layer and save. The led changes when Notepad comes to the front, and changes back with any other app.
- [ ] **W11. An app from the Store.** Do W10 with Calculator, which Windows runs inside another program.

## The keys

- [ ] **W12. Shortcuts that are another on Windows.** Only if your keyboard has them. `KC_CHRMBACK` goes back in Chrome, `KC_TAB_L` and `KC_TAB_R` go to the tab before and after, `KC_ALTARROW_L` moves by a word, `KC_MACLOCK` locks the computer, and `KC_MACSHOT` takes a picture of a part of the screen.
- [ ] **W13. The screensaver key.** Only if your keyboard has one, and a screen saver is picked in Windows's settings. It starts that.

## Sleep and restarts

- [ ] **W14. The computer sleeps.** Put it to sleep for a few minutes and wake it. The top of the window says that the keyboard is ready, and layers for apps still come and go.
- [ ] **W15. Restart the computer.** Sign in, and don't open anything. The icon is there, no window opens, and layers for apps come and go.
- [ ] **W16. Stop, start and off.** On the Settings page, under "Service", click "Stop": it says "Stopped", and layers for apps no longer come. Click "Start": it says "Running". Set "Start at login" to "Off": it says "Stopped". Restart the computer: neither the icon nor the layers come. Set it to "On" again.
