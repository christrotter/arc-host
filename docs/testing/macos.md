# Checks on macOS

For people who try Arc Host on their own Mac. Do "Install it" first, then [the checks for every computer](any-os.md), which also say how to report, then the rest of this page.

You need macOS 13 or later.

## Install it

Get it from [the releases](https://github.com/christrotter/arc-host/releases) with M24, if there's one and your Mac has Apple silicon. Then do M3. Otherwise build it: this needs [Homebrew](https://brew.sh), and Xcode for the certificate.

- [ ] **M24. From a release.** Download the newest `.dmg` and open it. Drag Arc Host to Applications, and open it from there. If macOS says that it wasn't opened, go to System Settings > Privacy & Security, scroll down and click "Open Anyway". It says "Welcome to Arc Host". Under "Service" click "Start": within a few seconds it says "Running", and "Start at login" is checked. Skip M1, M2 and M4.
- [ ] **M29. Not from the disk image.** Only with M24, before you drag it. Open Arc Host right in the disk image's window and click "Start". The top of the window says to move it to the Applications folder first. Quit it, and go on with M24.
- [ ] **M1. Get a certificate, once.** macOS ties what you allow to it. In Xcode's settings, add your Apple account, then under its certificates add "Apple Development". A free account will do. `security find-identity -v -p codesigning` then lists it.
- [ ] **M2. Build it.** In Terminal:

  ```
  brew install node rust
  git clone https://github.com/christrotter/arc-host.git
  cd arc-host
  tools/bundle-macos.sh install
  ```

  The last lines start with `built` and `installed`. If it says that there's more than one certificate, put the name of one in front: `ARC_HOST_SIGN="…" tools/bundle-macos.sh install`.
- [ ] **M3. Quit the old app,** if you have it (qmk-hid-host). First save what it still has unsaved, then quit it from its menu. While it runs, Arc Host leaves the keyboard alone.
- [ ] **M4. Turn it on.** This also makes `arc` work in this Terminal window. Run the first line again in each new one.

  ```
  alias arc="$HOME/Applications/Arc\ Host.app/Contents/MacOS/arc"
  arc service on
  arc status
  ```

  It says "it runs, and it starts at login", and `arc status` shows your keyboard within a few seconds.

Now do A1 and A2 on [the other page](any-os.md), so there's a copy of your setup.

## The menu bar and the window

- [ ] **M5. The icon.** Open Arc Host from Applications in your home folder. There's an icon in the menu bar and none in the Dock. A click on it shows the window, and another hides it. A right-click has "Open Arc Host", "Restart host service", "Stop host service" and "Quit Arc Host".
- [ ] **M6. It shows how the keyboard is.** Unplug the keyboard: the icon changes. Plug it in: it changes back. Pointing at it says the same in words.
- [ ] **M7. The keyboard doesn't need the window.** Quit Arc Host from the icon. Layers for apps still come and go on the keyboard.
- [ ] **M8. The shortcuts.** In the window, ⌘S saves, ⌘Z undoes, ⇧⌘Z and ⌘Y redo, ⌘W closes the window and ⌘Q quits.
- [ ] **M21. The pages' shortcuts.** ⌘1 to ⌘5 show the five pages, and ⌘, shows Settings. With a firmware folder there's a sixth, Developer, at ⌘6. ⌥⌘← and ⌥⌘→ go to the page before and after. ⌘K goes to the search at the top. ⌘F goes to the search on the Metrics page, and to the one at the top on the others.
- [ ] **M22. Open logs folder.** On the Metrics page, click "Logs", then "Open logs folder": Finder shows the folder `arc-host`, with `service.jsonl` in it.
- [ ] **M9. Select an app.** Click "Add app layer", then "Select the app", then a window of another app. That app is picked, and its window doesn't react to the click. Do it again and press Esc: nothing is picked.

## Permissions

macOS should ask for something only right after you do the step here.

- [ ] **M10. Chrome's sites.** With Chrome open, go to the Settings page and click "Allow…" next to "Chrome". Allow it: the page says "Allowed". If you said no before, it opens System Settings instead, at the right list.
- [ ] **M11. A site's layer.** Click "Add app layer", type a site such as `github.com`, change a key's led on its layer and save. In Chrome, the led changes when you go to that site and when you switch to its tab, and changes back on any other site.
- [ ] **M12. The local network.** Only with a WLED strip. macOS asks once whether Arc Host may find devices on your network. Allow it: the strip shows the layer within a few seconds. Then do A129: "Find WLED" finds the strip, and macOS doesn't ask a second time.
- [ ] **M13. The meeting keys.** Only if your keyboard has them. On the Settings page, click "Allow…" next to "Accessibility", and allow it in System Settings. Back in the window it says "Allowed". Join a call in Zoom, Teams or Slack: the keys turn the microphone and the camera on and off, and their leds follow, also when you click in the app itself. On macOS 27.3 or later, write down each step that macOS shows you: that version hasn't been tried.
- [ ] **M14. Google Meet.** Do M10 first, and in Chrome turn on View > Developer > Allow JavaScript from Apple Events. The meeting keys work in a call there too.

## Sleep, restarts and updates

- [ ] **M15. The Mac sleeps.** Put it to sleep for a few minutes and wake it. `arc status` shows the keyboard as `ready`, and layers for apps still come and go.
- [ ] **M16. The screensaver key.** Only if your keyboard has one. It starts the screensaver.
- [ ] **M17. Restart the Mac.** If you have the old app, quit it after you log in, as it starts again by itself. Without opening Arc Host, layers for apps come and go. M10 and M13 still work, and macOS doesn't ask again.
- [ ] **M18. Update it.** In the arc-host folder, run `git pull`, then `tools/bundle-macos.sh install`. Quit and open Arc Host. It works as before, and macOS doesn't ask for anything again.

- [ ] **M23. Not at login.** On the Settings page, under "Service", uncheck "Start at login". It still says "Running", and layers for apps still come. Restart the Mac and log in, and wait a minute: there's no icon in the menu bar, and no layers for apps. Open Arc Host: under "Service" it says "Stopped". Click "Start": it says "Running", and "Start at login" is still unchecked. Check it, and restart the Mac once more: this time the icon and the layers for apps come by themselves.
- [ ] **M32. Stop, start and restart the service.** At the top of the Settings page, under "Service", click "Stop". Within a few seconds it says "Stopped", layers for apps no longer come, and "Start at login" is still checked. Wait a minute: it's still stopped. Click "Start": it says "Running", and layers for apps come again. Click "Restart": it says "Restarting…", then "Running", and the keyboard is connected again within a few seconds.

- [ ] **M33. The service from the menu bar.** Right-click the icon and click "Stop host service". Within a few seconds the window says "Host service not running" at the top right, and the menu has "Start host service" in place of the other two. Click that: it says "Running". Click "Restart host service": the keyboard is connected again within a few seconds.
- [ ] **M25. Update it from a file.** Only if you have a newer `.zip` of it. Change a key and don't save. On the Settings page, under "Updates", click "Install from file…" and pick the new file. Arc Host closes and opens again by itself, the time that's shown when you point at the version is newer, and your change is still there, unsaved. macOS doesn't ask for anything again.
- [ ] **M26. The wrong file.** Click "Install from file…" and pick any other file. It says that it isn't an Arc Host update, and nothing changes.
- [ ] **M28. Two keyboards, off and on.** Only with two keyboards. Plug both in and run `arc pick none` in Terminal. `arc status` says "in use" for one of them. On the Settings page, click "Restart" three times: after each, the same one is in use.
- [ ] **M30. Look for an update.** On the Settings page, under "Updates", click "Check now". It says "up to date" after the version, or that a newer one is available. Turn Wi-Fi off and click it again: it says that it couldn't look. Turn Wi-Fi on again.
- [ ] **M31. Get an update.** Only if there's a newer one. The top of the window says "Update to latest version", and the menu of the icon "Update Arc Host to latest". Change a key and don't save. Click either, then "Update" on the Settings page. Arc Host closes and opens again by itself, with the new version next to "Updates" and your change still there, unsaved. macOS doesn't ask for anything again. On the Logs page, under "What happened", there's a line "the app: updated to the build of …" with "Info" on, and it's gone with only "Error" on. (An update from 0.3.0 or older still has it as an error.)
- [ ] **M27. The icon after a restart.** Restart the Mac and log in. The icon is in the menu bar, and no window opens. A click on the icon shows the window.

## Going back

- [ ] **M19. Turn it off.** Do A32 on [the other page](any-os.md) first, if you want your setup back. Then run `arc service off`: "it doesn't run, and it doesn't start at login". Quit Arc Host from its icon. The keyboard still types.
- [ ] **M20. Back to the old app,** if you have it. Open it: it finds the keyboard and works as before.
