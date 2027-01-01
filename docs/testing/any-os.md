# Checks for every computer

For people who try Arc Host on their own computer, with their own keyboard. Start with the page for your system, as it has the installing, then come back here:

- [macOS](macos.md)
- Windows and Linux: there's no version to test yet

You need an arcboard mk22 with firmware 5.48 or later. The pedals (firmware 1.7 or later), a second keyboard, a second computer and a WLED strip are optional: skip the checks that need what you don't have.

**These checks never flash anything.** If something asks you to flash a board or start its bootloader, stop and report it.

## How to report

Do the checks in any order. Each is one thing to do and what you should see. For each that goes differently, send whoever asked you to test:

1. its number, such as A7
2. what you saw instead, with a picture if it's on the screen
3. your system's version, and what `git rev-parse --short HEAD` prints in the arc-host folder

Don't post the logs in public: they have your keyboard's serial and the names of your apps.

## Before you start

- [ ] **A1. Find your keyboard's serial.** Run `arc status`. The line that starts with `keyboard` has the version, then the serial, and says `ready`. Use that serial wherever `SERIAL` is below.
- [ ] **A2. Keep a copy of your setup.** The app only keeps the last 5, and testing uses those up.

  ```
  mkdir ~/arc-before
  arc settings folder ~/arc-before
  ls ~/arc-before/*
  arc settings folder none
  ```

  `ls` shows `setup.json`. If your keyboard has firmware before 6.0, it shows `layers.json` instead, and `profiles.json` if you have layers for apps. If it shows nothing, wait a few seconds and run it again before the last line. To put your setup back at any time: `arc restore SERIAL ~/arc-before/FOLDER`, with the name of the folder in there.

## Not tried on a real keyboard yet: do these first

- [ ] **A3. Pull the cable during a save.** Change a key's LED, click "Save to keyboard", and pull the cable out while the bar under the buttons at the top still moves. Plug it in again and wait until the dot before the keyboard's name, over its picture, is green. The led has the old colour or the new one, and all the other keys work as before. If it has the old one, your change is still there at the top as unsaved, and saving it works. Do this three times.

  If the keyboard shows a layout that isn't yours, leave it plugged in for a minute with Arc Host running. It should put that right by itself. Report it either way.
- [ ] **A4. The speed during a save.** Run `arc savetest SERIAL` and don't unplug anything for two minutes. The last line is `passed`. It changes the top left key's colour and puts it back.

## The window

- [ ] **A5. Your keyboard is there.** Open Arc Host. At the top left there's a green icon of a keyboard, and at the top right "Running". Over the picture is the keyboard's name with its serial, after a green dot, and the picture has your own colours. At the top right, click "What they do": the keys have what they do on them. Click "As printed": they look like the real ones.
- [ ] **A6. Every layer.** Click through the list on the left. Each layer's keys and leds match what the keyboard does on that layer.
- [ ] **A7. How it looks.** On the Settings page, under "Appearance", try each "Theme": System, 8-bit, Art deco locomotives, Industrial supercomputer and Thinking Machines supercomputer, each with the "Mode" Light and Dark. The small picture of each theme looks like it. Look at every page. All text can be read, and nothing is cut off or overlaps. In 8-bit the letters look like an old computer's, but are even and easy to read, on the computer's own screen and on another one if you have it. In Thinking Machines supercomputer there are big cubes with lights behind the keyboard, blurred and so faint that they don't draw the eye. They stay where they are when the page scrolls, and other pages don't have them. The picture of the keyboard and the pedals is the same in all five, with Light and with Dark. Only the page behind it and the names at its upper left change.
- [ ] **A135. The search.** Press ⌘K (Ctrl on other systems) and type what one of your keys does. It's in the list with its layer. Go to it with the arrow keys and press Return: that layer shows, with the key's settings open. Search for `backup`: it leads to the Settings page. Search for `zzzz`: it says "No match.". Esc closes it.
- [ ] **A136. How your devices are.** Point at the icons at the top left: a list says how each device is. Click the one of the keyboard: the Devices page opens with it. Unplug the keyboard: with nothing else plugged in, the Keyboard page says "No devices detected", and with the pedals "No keyboard plugged in".
- [ ] **A137. Two keyboards on show.** Only with a second keyboard plugged in. Click the keyboard's name over its picture. Both are listed with their serials, and one says "Active". Click the other one: the picture, the layers and the name are that one's.
- [ ] **A78. A theme of your own.** In the folder with Arc Host's data (on a Mac `~/Library/Application Support/arc-host`), make a folder `themes` if there's none. Make a folder `mine` in it, and in it a text file `theme.json` with this line: `{ "name": "Mine", "from": "8-bit", "palettes": { "pink": { "name": "Pink", "base": "#20202a", "main": "#ff2a6d", "spark": "#ffd000" } } }`. Within two seconds "Mine" is next to "Theme". Pick it: "Pink" is picked next to "Palette", and what's picked on the page is pink. Change `#ff2a6d` to `#00aaff` in the file and save it: it turns blue by itself. Take away the last `}`: the look stays, and a red line that starts with "mine:" says what's wrong. Pick another theme and delete the folder `mine`: it's off the list.
- [ ] **A79. Palettes.** On the Settings page, under "Appearance" and "Palette", click "Show all…" and then a few of them, with Light and with Dark. The colours of the window change, and its letters and shapes stay. The picture of the keyboard and the pedals on the Keyboard page doesn't change. All text can be read. Pick another theme and then the first one again: it still has the palette that you gave it. Click the star next to one, then "Show starred": only the theme's own, the one that's on and those with a star are left.
- [ ] **A80. A palette of your own.** On the Settings page, under "Appearance" and "Palette", click "Copy and edit…". Click the colour next to "Main" and pick another: the window changes as you pick. Type a name next to "Name" and click "Save as new". It's in the list with a star, and picked. Quit Arc Host and open it again: it's still on. Click "Edit…", change "Spark" and click "Cancel": it's as you saved it. Click "Edit…", "Delete…" and then the red button: it's off the list, and the theme has its first palette again.
- [ ] **A81. Colours from somewhere else.** Click "Copy and edit…" and paste `264653 e76f51 f4f1de 2a9d8f` next to "Paste colours". The window has these colours: dark blue-green, orange, cream and green. Paste only `264653`: it says "Requires 3 colours, e.g. #1f3d36". Click "Cancel": the colours are what they were.
- [ ] **A82. The keyboard's own colours.** On the Settings page, under "Appearance" and "Palette", pick "The keyboard’s own". Press the key on the keyboard that changes its sparkle colours, if you have one: the window's colours change with it.
- [ ] **A146. Print colours.** On the Keyboard page, click "Print colours". Click a keycap in the picture and then "Orange" (point at a colour to see its name): all the finger keycaps are orange, on both halves. Click "Only this piece" and then "Red": just that one is red. Press ⌘Z twice (Ctrl on other systems): the keycaps are as before. Drag in the picture: the keyboard turns.
- [ ] **A147. Your keyboard in other colours.** In "Print colours", click "Navy and gold", then "Use for my keyboard", and press Esc. The keyboard in the picture is blue with golden trackballs, also after you quit Arc Host and open it again. The leds on the keyboard itself haven't changed. To put it back, click "Print colours", "Default" and "Use for my keyboard".
- [ ] **A148. Schemes and the list.** In "Print colours", change a few colours, type a name next to "Save scheme" and click that. Click "Default" and then your name: your colours are back. Click "Copy the list" and paste it into a text editor: each part is there with its colour. Click the × next to your name: it's gone.
- [ ] **A8. The size.** Make the window as small and as big as it goes. The keyboard stays whole, and so do the four pedals of each foot: only the heel ends fade out at the bottom. There's no wide gap between the keyboard and the pedals. Untick "Palm rests": the two come closer together or the keyboard gets bigger, and nothing overlaps.
- [ ] **A9. Close and open.** Close the window and open it again. It's there at once, on the same layer.

## Changing things

Save after each one with "Save to keyboard", in the middle at the top. It's done when "Saved." is next to it. A click on a part opens its editor, and Esc or the × closes it.

- [ ] **A10. A key, by searching.** Click a key, search for `volume`, pick one and save. The key does that.
- [ ] **A11. A key, by pressing.** Click a key, click "Record", press a key and save. The key types what you pressed.
- [ ] **A12. An LED.** Pick a colour for a key: it has it in the picture too. Save. The LED on the keyboard has it within a second. Try a key on each half.
- [ ] **A13. An encoder.** Click an encoder and set another key under "Turn left" and under "Turn right", and save. Turning it does that, each way, and the arrows in the picture point the way you turn it.
- [ ] **A14. A haptic.** Click a key, click "Choose..." under "Haptic" and move slowly over the list. You feel each one in that half. Click the star at one, close the list and open it again: that one is under "Starred". Pick one and save: the key plays it.
- [ ] **A15. A trackball.** Click the trackball that moves the pointer, drag the handle of "Pointer speed" ("Speed" with keyboard firmware before 6.15) beside the ball far to one side and save. The pointer is clearly faster or slower.
- [ ] **A142. A speed for scrolling.** Only with keyboard firmware 6.15 or newer. Click the trackball that scrolls, drag the handle of "Scroll speed" beside the ball far to one side and save. Scrolling is clearly faster or slower. Then pick "Pointer" under "Controls" and save: that ball moves the pointer, at its own "Pointer speed". Put both back.
- [ ] **A143. The cable in the left half.** Only with keyboard firmware 6.14 or newer. Put the USB cable in the left half. Its screen says "USB IS BEST IN THE RIGHT HALF, FOR TRACKBALLS" on yellow for about 20 seconds. Put the cable back in the right half: neither screen says it.
- [ ] **A16. An animation.** Give a key a colour and an animation, and save. The led moves on the keyboard as it does in the window.
- [ ] **A113. The mouse layer's colour.** Only with keyboard firmware 6.11 or newer. Show the mouse layer, click "Layer settings", pick another "Colour" and save. Move a trackball that moves the pointer: the mouse light, one of the four rows of indicator lights, comes on in that colour on both halves, and fades out after you stop.
- [ ] **A17. A pedal.** Click a pedal, give it another key and save. The pedal does that.
- [ ] **A149. The pedals in the picture.** Only with the pedals. On the Keyboard page, each pedal's slot and what's under the eight white hoods have the colours of your real ones on that layer. Click "What they do": what each pedal does is on it, and for the ones at the sides it's on the black rail next to them. Point at such a rail: a box says what that pedal does. Scroll over the pedals, then hold the middle button and move: they come closer and turn, and turn back once you let go.
- [ ] **A150. Locking the view.** Only with a mouse that has a middle button. On the Keyboard page, hold the middle button over the keyboard and move: it turns. Still holding it, click the right button, then let go of both: it stays as it is. Click a key and close its settings: the keyboard is still turned. Double-click anywhere on it: it goes back to how it was, and nothing opens. Do the same with the pedals, if you have them.
- [ ] **A18. Reset.** On a part that you changed, click "Reset to default" and save. It's as it was made, in the window and on the keyboard.
- [ ] **A19. Undo.** Make three changes without saving. "Undo" three times takes them back one by one, and "Redo" brings them back. Make them again, click "Load previous save" and pick the one with "(current)": they're all gone. Do it once more with an editor open: the buttons are there too, and Undo leaves the editor open.
- [ ] **A117. Every kind of part.** Click a key, a thumb key, the dpad, a ring, a top encoder, a trackball, the LED panel on the outer side of a half, and a pedal. Each time the picture comes closer to that part, and the settings beside it are for that part. The keyboard and the pedals you see there look like your own. Report what's wrong or hard to make out.
- [ ] **A151. The dpad's five parts.** Click a way of a dpad: it has a white line round it. Move the pointer over the other three and the middle: each gets a fainter line. Click each of them: the white line goes there, and the name over the picture is the same way, or "press" for the middle.
- [ ] **A118. One key for a tap and a hold.** Click a key that types a letter. In the middle, click "Hold", pick "Tap for a key, hold for ⇧" from the list, and save. Tapped, the key types its letter, and held it's Shift. Click "Hold" again, then "Remove hold", and save: it only types its letter.
- [ ] **A134. Nothing broken gets saved.** Click a key, type `KC_NOPE` into the search and press Return: it isn't taken. Then copy a layer that has a key for a layer (such as "Hold for NAV") with "Copy to another app..." in its settings. If the copy can't have something, a message that starts with "Not copied." says what. "Save to keyboard" works either way. Delete the copy and save.
- [ ] **A119. The marks.** Change a key and don't save. It has a yellow dot in the picture, and so has its layer in the list. A box below the keyboard, in the middle, says "Unsaved". Click "What they do": there may also be blue diamonds, "Not the default", and purple waves, "Own haptic". Point at a key with one: the box next to it says the same.
- [ ] **A120. Without the mouse.** On the Keyboard page, press Tab until a key has a ring round it. The arrow keys go to the keys next to it, Return opens one, and Esc closes it with the ring where it was.
- [ ] **A121. It stays smooth.** Point at many keys, open a few and close them, and change the window's size, with a layer whose LEDs move. The picture never gets stuck, and the computer's fan stays as it was.
- [ ] **A122. Zoom.** On the Keyboard page, point at a key and scroll: the picture comes closer, and that key stays under the pointer. Point at another key and scroll on: it goes there. Scroll all the way back: the whole keyboard is there, in the middle. Do it in a key's editor too, with the pointer on the picture.
- [ ] **A123. Turn it.** Hold the middle mouse button on the keyboard and move the mouse: the keyboard turns, and you can look at it from the sides and from low down. Let go: it springs back to where it was. No editor opens.
- [ ] **A138. Several keys at once.** On the Keyboard page, hold ⇧ and click three keys: each has a blue outline, and a bar over the keyboard says "3 selected". Click "Edit" and pick an LED colour: all three get it, and one "Undo" takes it back from all. Press Esc to go back, and Esc again: nothing is selected. Press the mouse button beside the keys and drag a box over a few: those are selected.
- [ ] **A139. Copy and paste keys.** Select two keys with ⇧-click and press ⌘C. Click another layer in the list and press ⌘V: the same two keys have the same there. Undo it. Press Esc, select one key and press ⌘C, then select three others and press ⌘V: all three are like it. Undo it.

## Layers for apps

- [ ] **A20. Add one.** Click "Add app layer" and pick an app that's open, such as a text editor: the open ones are at the top. Give one key another keycode and another colour, and save.
- [ ] **A140. Every app is there.** Click "Add app layer" and search for an app that isn't open: it's in the list with its picture. Pick it, and open that app: its layer has the "on" sign. Undo it.
- [ ] **A141. A layer's menu.** Right-click an app's layer in the list. Click "Rename...", type another name and press Return: the list and the heading have it. Right-click it again and click "Delete layer": it's gone. "Undo" twice brings it back as it was. Right-click one of the keyboard's own layers: there's no "Delete layer".
- [ ] **A21. It comes and goes.** Switch to that app: the led changes at once, the key does the new thing, and the layer has an "on" sign in the list. Switch to another app: both are as before.
- [ ] **A22. Switch quickly.** Go back and forth between the two apps ten times, fast. The keyboard ends on the right layer.
- [ ] **A33. Copy a layer.** Open "Layer settings" on any layer, click "Copy to another app..." and pick an app. The new layer has the same keys and colours. Save, and it's on while that app is in front.
- [ ] **A23. Remove it.** Open "Layer settings" on that layer, click "Delete layer" and save. The app has no layer of its own any more.

## Firmware 6.0

Only if the line that starts with `keyboard` in `arc status` has 6.0.0 or later. Do these first, right after the keyboard got it.

- [ ] **A60. Everything looks and works as before.** Go through your layers on the keyboard, and hold each layer key in turn. The colours on both halves, and what the keys do, are as they were before the new firmware. Only this may differ: a led that has an animation, but gets its colour from the layer below, now moves.
- [ ] **A61. Without Arc Host.** Quitting the app isn't enough, as its service keeps running. Run `arc service off`: after about 10 seconds "APPSENSE" on the keyboard's screen is red. Unplug the keyboard and plug it in. After about 5 seconds your own keys and colours are there. Then run `arc service on`: "APPSENSE" is green again.
- [ ] **A62. Pull the cable right after a save.** Change a key and a led on each half and save. As soon as the top says "Saved.", pull the cable out, and plug it in again. All the changes are there.
- [ ] **A63. A key that's held during a switch.** You need an app with a layer of its own, where one key does something else (A20). Hold that key, switch to the app with the mouse and let the key go. It did only what it did when you pressed it, and nothing keeps repeating. Press it again: now it does the app's.
- [ ] **A64. White.** Give a key the colour white and save. The led is white, on the keyboard as in the window.
- [ ] **A65. An animation on the colour from below.** On a layer that you get to with a key, pick a part whose colour is the layer below's, give it an animation and no colour, and save. While that layer is on, the led moves in the colour from below.
- [ ] **A66. An app layer's encoder, off.** On an app's layer, set an encoder's led to off and save. While that app is in front it's dark, and otherwise as before.
- [ ] **A67. Reset on the keyboard itself.** Only after A2, as it puts your own layers back as they were made. Give a key that you can spare the keycode `LAYERS_RESET` and save, then press it. With Arc Host open, wait until the dot before the keyboard's name is green again. The keyboard's own layers are as they were made, in the window and on the keyboard, and your layers for apps are still there. Then put your setup back with `arc restore`, as in A2.
- [ ] **A68. Start with the layers it was made with.** Unplug the keyboard. On the half that the cable goes in, hold the second thumb key, the one after Backspace or Space, while you plug it in. It has the layers that it was made with, and no app's layer comes on. Unplug it and plug it in without holding anything: yours are back.

### Firmware 6.7 on the keyboard

Only if the line that starts with `keyboard` in `arc status` has 6.7.0 or later, on both halves. Use an encoder that turns the computer's volume up and down, such as the left ring as the keyboard is made.

- [ ] **A86. The leds show the volume.** Click that encoder, pick "volume" under "Animation" and save. Its leds are a VU meter: about half of them are green, then come yellow ones, and the last are red. On a ring the green begins at the left, and on a top encoder at the bottom. Set the computer's volume to half: the first half of the leds are bright, and the others have their colour too, but dimmer.
- [ ] **A87. They follow it.** After A86. Turn the encoder, then move the volume on the computer itself: the bright part goes along both times, without a wait that you notice. At the loudest all of the leds are bright. Mute the computer: all are dim, and still green, yellow and red. Unmute it: the bright part is back.
- [ ] **A88. Another output.** After A86, and only if you have headphones or a second speaker. Switch the sound to that: the leds show its volume. (A screen that has no volume of its own shows none, and the encoder looks as it did before A86.)
- [ ] **A89. Only while it changes the volume.** After A86. Hold a layer key, or switch to an app with a layer, where that encoder does something else: its leds look as they did before, and the volume is back after that. Click an encoder that doesn't change the volume: there's no "volume" among its animations.
- [ ] **A100. Its colours and brightness.** After A86. Click the encoder. Under "Animation" there's "Quiet", "Louder" and "Loudest", each with a colour, then "Brightness" and "Dimmed to, after the volume". Pick another colour for all three, move "Dimmed to, after the volume" far down, and save: the leds have the new colours, and those after the volume are much dimmer.
- [ ] **A101. One colour after the volume.** After A86, and only with firmware 6.8.0 or later on both halves. Click the encoder. Under "After the volume" pick "one colour" and save: the leds that the volume doesn't reach are white. Pick another colour under "In" and save: they have it. Pick the black one, "off", and save: they're off, and "Brightness after the volume" is gone. Pick "their own colours, dimmed" and save: they're dim green, yellow and red again.

### Firmware 6.6 on the keyboard

Only if the line that starts with `keyboard` in `arc status` has 6.6.0 or later, on both halves.

- [ ] **A90. Turn recording on.** On the Trackball page, under "Record motion", tick "Right trackball" and "Left trackball" and click "Save and restart". Once it's back, roll a ball: within a few seconds "No recordings." is "1 day" with a size, and the box of that trackball says how far it has rolled.
- [ ] **A133. One trackball only.** After A90. Under "Record motion", clear "Left trackball". The button says "Save to keyboard", without a restart: click it. Roll both balls: only the right one's distance goes up. Unplug the keyboard and plug it in: "Left trackball" is still clear. Tick it again and save.
- [ ] **A91. The pointer feels as it did.** After A90. Move the pointer slowly and fast, scroll with the left ball, drag something, and scroll with the right ball if you have a key for that. All of it is as it was before you turned recording on.
- [ ] **A92. The distance is right.** After A90. Measure how wide the right ball is, in millimetres, and times 0.0314 that's how many metres ten full turns are (a ball of 34 mm: 1.07 m). On the Trackball page, click "Experiments" and note what "Right trackball" has for today. Turn the right ball ten full turns in one direction, as steadily as you can; a dot on it helps to count. What's added is right to within about 5 cm for each metre.
- [ ] **A93. Clicks.** After A90, with "Experiments" open. Press the key for the left mouse button ten times: "Clicks" for today goes up by ten within a few seconds. Then roll both balls for a minute: "Lost packets" for today stays 0, or goes up by a few at most.
- [ ] **A94. The speed while it records.** After A90. Run `arc watch 15` and roll both balls all the time until it ends. In the lines with `"event":"telemetry"`, note the numbers after `"scans"`. On the Trackball page, clear both boxes under "Record motion", save, and do the same again. The numbers are about the same both times, and all are over 1000. Tick both again and save.
- [ ] **A95. It stays on.** After A90. On the keyboard's own screens, change a trackball's speed ("R BALL", under `MOUSE`). Unplug the keyboard and plug it in: on the Trackball page both boxes under "Record motion" are still ticked. Put the speed back.
- [ ] **A96. The cable in the other half.** After A90. Plug the cable into the other half and roll both balls. On "Experiments", both go up for today.
- [ ] **A97. Stop the service while a ball moves.** After A90. On the Settings page, under "Service", click "Stop" while you keep rolling a ball with the other hand. Go on for ten seconds, then type a few words: the pointer and the keys work all the time. Click "Start": the Trackball page is there again, with what it had.

### Firmware 2.0 on the pedals

Only if the line that starts with `pedals` in `arc status` has 2.0.0 or later.

- [ ] **A69. The pedals work as before.** Press each pedal on both feet, on your bottom layer and while you hold each layer key in turn. They do what they did before the new firmware, and their colours are as they were. Only the lights between the pedals may differ: they have the layer's colour as the window shows it.
- [ ] **A70. A pedal's led, off.** On an app's layer, set a pedal's led to off and save. While that app is in front the led is dark, and otherwise as before.
- [ ] **A71. The cable on the other foot.** Give a pedal on each foot another key and save. Wait 5 seconds, then plug the cable into the other foot. Both pedals still do what you set.
- [ ] **A72. A layer's colour.** Give a layer that you get to with a key another colour in "Layer settings", and save. Hold its key: the lights between the pedals have the new colour, on both feet.
- [ ] **A73. The pedals as they were made.** Unplug the pedals. On the foot that the cable goes in, hold the pedal on the right down while you plug it in. The pedals do what they were made with, and an app's layer changes nothing on them. Unplug them and plug them in without holding anything: yours are back.

### Firmware 6.1 on the keyboard

- [ ] **A74. Both halves set to the same side.** Only if you can easily get at the small left/right switch on a half's mainboard. Unplug the keyboard, move the switch of the half that the USB cable goes in, and plug it in. Within 15 seconds both screens say "BOTH SET TO" and "LEFT" or "RIGHT", with which switch to check, and the top of the window says that both halves are set to that side. Unplug it, move the switch back, and plug it in: all is as before.

## Your own keycodes

In the editor of a key, on the Keyboard page. Save to the keyboard after each one, as before.

- [ ] **A34. A new one that types text.** Click a key that you can spare, then "New keycode" under the list. Type a few words under "Text" and click "Add to this key". The key types the words. It was called after them, and a search in another key's list finds it.
- [ ] **A35. A tap and a hold.** Make one of the type "Tap dance: tap, hold, double tap" the same way. Under "Tap", type `esc` and press Return. Under "Hold", click the red dot and press a key. Click "Add to this key" and save: both work.
- [ ] **A36. Change it for all its keys.** Put the keycode from A34 on a second key, by searching for it. Click "Edit keycode", change the text and pick a "Default colour", and click "Save" in the menu. Both keys type the new words and have that colour, but for a key that you had given a colour yourself. The menu says "On 2 keys. A change here changes them all."
- [ ] **A37. Delete it.** Click "Edit keycode", then the red "Delete". It's off all keys that had it.
- [ ] **A125. Esc drops it.** Click "New keycode", type a text, and press Esc. The list is back, and nothing is unsaved. Do it again with "Edit keycode" and change something first: nothing has changed. "Cancel" and ✕ do the same.
- [ ] **A126. A macro.** Make one of the type "Macro: keys, text, pauses". Click "Record keys", press three keys, and press Esc. Add a text with "+ Text". Drag a step by its dots to another place. Put it on a key and save: the key does the steps in the order they're listed in.

## The keyboard itself

On the Devices page, with "ArcBoard mk22" picked. It has three tabs: "Firmware" (only if you build firmware yourself), "Config" and "Other".

- [ ] **A38. A setting that restarts it.** Not tried on a real keyboard yet. On "Config", move "Tapping term", then click "Save and restart". The keyboard says "Starting again…" and is back within about ten seconds, with the new value. All keys work as before.
- [ ] **A56. The kind of haptic motor.** Only if you know which kind your keyboard has. On "Config", click "Haptic". Under "Hardware", set "Motor" to that kind, "LRA" or "ERM" (with firmware 6.3 or newer, the motor with that in its name), then click "Save and restart". Once it's back, press a key on each half: both halves buzz. If it can't be set, a line under it says "Requires firmware 5.50".
- [ ] **A57. The motor stays as it is.** After A56, with "ERM" set, or the motor with that in its name. On "Config", under "General", move "Tapping term" and don't save. Click "Reset to default": "Tapping term" goes back, and under "Haptic" the motor is still what you set.
- [ ] **A76. What the motors need.** Only with keyboard firmware 6.3 or newer. On "Config", click "Haptic". Under "Hardware", "Motor" has the motor by its name, and under it "Rated voltage" and a few more. Move "Rated voltage" all the way down, then "Peak voltage" too: after each, both halves buzz once, and after the second it's softer than before. Press some keys: they're softer too. Do nothing for a minute, then press a key: it's as strong as it was. The motor is now called "Custom LRA" or "Custom ERM". (An ERM has no "Peak voltage".)
- [ ] **A77. The motor's own values come back.** After A76. Pick the motor that you had, above "Rated voltage": "Rated voltage" is what it was, and there's nothing left to save.
- [ ] **A145. An LRA's timing.** Only with keyboard firmware 6.17 or newer, and a motor with "LRA" in its name. On "Config", click "Haptic". Under "Hardware" there are also "Drive time", "Sample time", "Blanking time" and "Dissipation time". Set "Drive time" to "3.6 ms": both halves buzz once, and the motor is now called "Custom LRA". Pick the motor that you had: "Drive time" says "Auto", and there's nothing left to save.
- [ ] **A39. Load a previous save.** Save two changes, one after the other. Click "Load previous save" at the top: there's a list of saves with their times, and one says "(current)". Click the one before it. At the top there are unsaved changes, and a click on them lists what it changes. Nothing is saved yet. Click "Load previous save" again and pick the one with "(current)": the unsaved changes are gone. Load the older one again and save: the keyboard is as it was then.
- [ ] **A40. Load from a folder.** On the Settings page, under "Data", click "Load from folder…" and pick the one from A2. A click on the unsaved changes at the top lists what's different. If nothing is, the top says so.
- [ ] **A41. The demo.** On "Other", click "All animations": the leds go through the animations, and the button stays pressed. With keyboard firmware 6.12 or newer the coloured and white keys breathe, pulse, blink, show moving stripes and then a rainbow, about 6 seconds each. Press a key: they stop, and the button isn't pressed any more.
- [ ] **A114. The rainbow wave.** Only with keyboard firmware 6.12 or newer on both halves. On "Other", click "Rainbow wave": every led on both halves is lit, and a rainbow moves from left to right over both. Watch for a led that stays dark or misses a colour. Click "Rainbow wave" again: the keyboard looks as before.
- [ ] **A115. A demo on a keyboard that sleeps.** Only with keyboard firmware 6.12 or newer on both halves. Leave the keyboard alone for 15 minutes, until its screens are off, and use the mouse or another keyboard to click "All animations" on "Other". The keyboard wakes and shows them. Click it again: the keyboard goes back to sleep.
- [ ] **A116. A demo on the keyboard that's not active.** Only with two keyboards. On the Devices page, click the one that says "Not active", then "Other" and "All animations": only that keyboard shows them. The other one, the pedals and WLED stay as they are.
- [ ] **A42. A later template.** Only if there's a box "Template" with an "Update" button, on the first of the tabs. Click it and look at the list of unsaved changes at the top. Your own changes aren't in it, unless you picked "New" for them.
- [ ] **A127. The cable's side.** Plug the cable into the left half. On "Config", a yellow box says "USB is on the left half. Use the right half for best trackball performance." On "Other", under "About", "USB" says "Connected" under "Left half". Move the cable to the right half: the yellow box is gone, and "Connected" is under "Right half".
- [ ] **A128. Haptics side by side.** On "Config", click "Haptic". "Keys", "Rings", "Upper encoders" and "Lower encoders" are next to each other, each with your starred haptics. Move the pointer over them: you feel each one. Pick another one for "Keys" and save: the keys have it, and the rings don't.
- [ ] **A83. It falls asleep slowly.** Only with keyboard firmware 6.4 or newer on both halves. Press the key that has `UI_SLEEP`, and let go of all keys (on the layers that the keyboard is made with, it's where S is on the `_MGMT` layer). The screens go dark at once. Over about 10 seconds the leds of both halves go out one by one, here and there, each fading softly, and slow twinkles take their place. No led jumps or flashes. Wait until all have changed, and press a key: the normal lights fade in over about 2 seconds. Do it again and press a key after about 5 seconds: the leds that had gone come back, and the others stay as they are.
- [ ] **A84. The pedals fall asleep with it.** Only with pedal firmware 2.2 or newer on both feet, and keyboard firmware 6.4 or newer. Do A83 and look at the pedals: their leds change one by one in the same 10 seconds, and fade in again when you press a key on the keyboard.

## The trackballs

On the Trackball page. These need no special firmware.

- [ ] **A98. A cleaning, and the reminder.** Under "Right trackball", click "Cleaned": it says "Cleaned today" and "Due in 45 days". Click "Undo" there: it's as it was. Click "Other date…", pick a day two months ago and click "Cleaned". It says how many days ago that was, and in yellow how many days overdue it is. At the top of the window there's a yellow icon of a ball, and both that and the menu bar's icon say "Right trackball: cleaning due" when you point at them. Set "Reminder Schedule" to "Off": the yellow icon is gone. Set it back to "45 days". Click "History", then "Remove" next to that day: it says "Never cleaned". If you really cleaned a ball, enter that day now.
- [ ] **A99. Delete the recordings.** Only if you did A90, and you don't want to keep what was recorded. On the Trackball page, click "Delete…", then "Cancel": nothing changes. Click it again and then "Delete": it says "No recordings.", and "Experiments" still has each day.
- [ ] **A102. The graph.** Only if recording has been on for a day in which you used the right ball for a few minutes. On the Trackball page, click "Experiments". Under "Change from clean" there's a graph, and each measure under "Measures" has at least 1 day and says "Calibrating" with which of 7 days it is. Point at the graph: a box has that day and its numbers. Click "Slow movement" below it: that line goes, and comes back with another click.
- [ ] **A103. One measure.** After A102. Next to "Deceleration", click "Open": there's a dot for each day, and "Typical flick" as a curve that goes up and down again. Click "Back": the first graph is back.
- [ ] **A104. Export the history.** On the Trackball page, click "Export…", then "With recordings (…)…" and pick your Desktop. A window with your files shows the new folder, "Trackball history" with today's date. In it are `days.jsonl` and a folder `recordings`. Delete it when you've looked.

## Metrics: Graphs

On the Metrics page, under "Graphs". These need no special firmware.

- [ ] **A105. The graphs.** Use the keyboard with Arc Host running for at least ten minutes, then open the page. There's one graph, "Scan rate". Click "Hour": the line goes up to now. Click "Details" and turn on "Longest scan" and "Flash time": two more graphs come under it. Point at one: a line is at the same moment in all three, with that time next to "Scan rate" and each graph's number at its right. Click the ✕ of one: it goes.
- [ ] **A106. Closer, and back.** After A105. Drag over a part of a graph: all of them show only that part, and its times are next to "All". Hold Shift and drag: they move in time. Hold ⌘ and scroll: they zoom in and out around the pointer. Scroll without ⌘: the page scrolls. Double-click a graph: what was there before is back.
- [ ] **A107. A save is on them.** Change a key and save, then click "Hour" on this page. There's a small triangle in the colour of "Saves" near the right end of the graph. Point at it: next to "Scan rate" it says "Saved" and how long it took. Click it: in the log below, the line "saved" of that moment is picked. Turn off "Saves" above the graph: its triangles go. Turn it on again: they're back.
- [ ] **A108. In another look.** On the Settings page, under "Appearance", set "Mode" to "Light" and to "Dark", and pick another "Theme". Each time, look at this page: the lines and all the words on the graphs can be read. Put your own look back.
- [ ] **A109. Export the metrics.** At the bottom, click "Export…" and pick your Desktop. A window with your files shows the new folder, "Scan history" with today's date. In it is a file for each month, and a spreadsheet opens it. Delete the folder when you've looked.
- [ ] **A110. No dips each minute.** Only with keyboard firmware 6.10 or newer on both halves (on the Devices page, "Other" says which one each has, under "About"). Leave Arc Host running for an hour after that firmware went on, and save nothing in the last ten minutes. Open this page, click "Hour", turn on "Flash time" under "Details", then drag over the last ten minutes: "Flash time" has no tall spikes that come back every minute or so, and "Scan rate" has no deep dips at the same moments.
- [ ] **A130. The log of that time.** After A107. Under the graph, "Log" has the same times as the graph, with the newest line at the top. Drag over a part of the graph that has the save: only the lines of that part are left.
- [ ] **A131. Each day.** Further down, "Per day" has a bar for each of the last 14 days, with the day's number below it. Pick "Saves" in its list: "Today" has at least the saves that you made since midnight. Pick "Distance rolled" and "Time in use" too: each has a number for today, or "No data". Point at a bar: it says the day and its number.
- [ ] **A144. Keys a day.** Only with keyboard firmware 6.16 or newer. Under "Per day" pick "Keys pressed" and remember today's number. Press ten keys one after another in another window, wait 15 seconds and open Metrics again: today has about ten more, as the keys that you pressed in between count too. Nothing anywhere says which keys they were.
- [ ] **A132. Time per app layer.** Use an app that has a layer for a few minutes, with Arc Host open on this page. Its name is in "Time per app layer", and its time goes up. Leave the keyboard until it sleeps, and for ten minutes more: no time there went up by those ten minutes.

## Metrics: Logs, and settings

- [ ] **A43. The logs.** On the Metrics page, click "Logs". "Service" is picked. Click "Debug", so that all four levels are on. Switch between two apps that have a layer: new lines come in at the top by themselves. Search for `layer`: only lines with that in them are left, and it's marked. Press Esc: the others are back. Click a line: all of it is shown below.
- [ ] **A49. Levels.** Go to another page and back to "Logs". "Error", "Warn" and "Info" are on, and there are no lines with a blue edge. Click "Info": the lines with a green edge go, and below it says how many are "hidden by filters". Click it again: they're back.
- [ ] **A50. Tags.** Turn on all four levels, then click "layers" next to them: only lines about layers are left, and "All" is off. Click "boards" too: lines about either are there. Click "All": every line is back, and the other two are off.
- [ ] **A51. How much is kept.** On the Settings page, under "Data", "Metrics storage total" and "Log storage total" each have a size, a bar and a "Max size", which is 250 MB. Pick "100 MB" for both (less deletes the oldest if there's more than that), quit Arc Host and open it again: they're as you set them. Put them back.
- [ ] **A52. Extra debug.** On the Metrics page, under "Logs", set "Extra debug" to "Keyboard", turn on "Debug" and hold a layer key: a line that starts with "it says Layer" comes. Set it to "Off" again.
- [ ] **A54. The self-test in the log.** On the keyboard's own screens, run the self-test: "SELFTEST", under `DIAG`. On the Metrics page, under "Logs", click "haptic": within a few seconds there are two new lines that start with "selftest:", one for each half, and each ends with "all ok". If one ends with "FAILED", say what it says.
- [ ] **A75. What the chips say.** Only with keyboard firmware 6.2 or newer (on the Devices page, "Other" says which one it has, under "About"). Do A54. With "All" on next to the levels, there are also six new lines that start with "chip:": "haptic", "ball" and "flash" for each half. None ends with "FAULT". If one does, copy that line into your report.
- [ ] **A55. Beside qmk console.** Only if you have the `qmk` command. On the Metrics page, under "Logs", click "boards". Run `qmk console` in Terminal: within 5 seconds there's one new line, "someone started qmk console". Stop it with Ctrl-C: within 5 seconds there's "qmk console closed, resuming logging".
- [ ] **A53. Delete the logs.** Only if you don't need them for a report. On the Settings page, under "Data", click "Delete logs…", then "Delete". The size next to "Log storage total" goes down, the one of the metrics stays, and on the Metrics page, under "Logs", only new lines are left.
- [ ] **A44. Backups in a folder.** On the Settings page, under "Data", click "Choose…" next to "Backups" and pick an empty folder. Your setup is written there within a few seconds, and again after each save. Click "Open": the folder is shown. Click "Remove": it says "Not set", and the files are still there.
- [ ] **A48. A folder that isn't it.** On the Settings page, under "Data", click "Choose…" next to "Firmware" and pick any other folder. The top says that it isn't the keyboard's firmware folder, and it still says "Not set".

- [ ] **A124. The Save buttons.** With nothing unsaved, go to the Settings page: there's no "Save to keyboard" on it. Change a key on the Keyboard page and go back to Settings: now it's there, with "1 unsaved change". Click "Load previous save" and pick the one with "(current)": it goes.

## Cables and computers

- [ ] **A24. Change something while it's unplugged.** Unplug the keyboard and change a key. "Save to keyboard" is grey. Plug it in: your change is still there and can be saved.
- [ ] **A111. Plugged in, without a fuss.** Unplug the keyboard, wait five seconds and plug it in. Within about ten seconds the icon of the keyboard at the top is green and there are no words beside it, and before that it never says that the storage isn't there. On the Metrics page, under "Logs", click "boards": there's no new line "its storage isn't there" from that time.
- [ ] **A25. Quit with an unsaved change.** Change a key, quit Arc Host without saving and open it again. The change is still there as unsaved.
- [ ] **A26. The other half.** Save a change and wait a minute. Move the cable to the keyboard's other half. The change is there too.
- [ ] **A27. Two keyboards.** Plug in a second keyboard. On the Devices page both are listed, each with the first 8 characters of its serial. One says "Active" and the other "Not active". Click that one, then "Use this keyboard": they change places.
- [ ] **A58. Change the one that's not active.** Only with two keyboards. On the Devices page, click the one that says "Not active". The top of the window names it and says "not active", and its "Config" and "Other" are there. On "Config", move "Tapping term", then click "Save and restart" at the top. That keyboard starts again with the new value. The other one can type all the time, and still says "Active".
- [ ] **A59. The layers of the one that's not active.** After A58, go to the Keyboard page. The top still names the one that's not active. Change a key there and save: the key does that on that keyboard, and not on the other. On the Devices page, click the one that says "Active": the Keyboard page has that one's layers again.
- [ ] **A28. Two computers.** Save a change on one computer, then move the keyboard to a second one with Arc Host. The change is there.
- [ ] **A29. The same key on two computers.** On the first, change a key and don't save. Move the keyboard to the second, set the same key to something else and save. Move it back and save on the first. The top says "1 unsaved change, 1 conflict". Click it: "Keep local changes" and "Use remote changes" each do what they say.

## WLED

Only with a WLED strip.

- [ ] **A46. Its address.** On the Devices page, click "WLED". Type a wrong address and click "Test": it says why it doesn't work. Type the right one and click "Test": it says what it found. Save, and it says "Connected" at the top of that page. At the top of the window there's a green icon of a light bulb. "Open" shows the strip's own page in your browser.
- [ ] **A129. Find it.** On the same page, click "Find WLED". It says "Searching...", and within a few seconds your strip is under the address. Click it: it's in the field. Click "Test": it says what it found.

- [ ] **A30. It follows the keyboard.** Switch layers: the strip changes with the keyboard. When the keyboard goes to sleep and wakes up, so does the strip.
- [ ] **A112. It shows the mouse layer only when it's locked on.** Move a trackball, then stop: the mouse's part of the strip stays dark. Press the key that keeps the mouse layer on (`AM_Toggle`): that part pulses slowly in red-purple. Press it again: it goes dark.
- [ ] **A85. The strip falls asleep slowly.** Only with keyboard firmware 6.4 or newer and WLED 16 or newer. Put the keyboard to sleep as in A83. Over about 10 seconds the strip's lights change one by one to slow twinkles. Wait until they all have, and press a key: what the strip showed before fades in over about 2 seconds.
- [ ] **A31. It comes back.** Unplug the strip's power for a minute and plug it in. Within a few seconds of starting, it shows the layer again.

## When you're done

- [ ] **A32. Put your setup back.** Run `arc restore SERIAL ~/arc-before/FOLDER`. Your own keys and colours are back.
