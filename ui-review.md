# UI review

A walk through the whole app with the user, one round at a time, to settle what stays, changes or goes. **The Keyboard page and its editors are built** (2026-12-31, the user's go-ahead), with the bars that every page shares. The rest waits until the review is done. Then each decision goes to `issues.md` or `improvements.md`.

Each round is a page on a private whiteboard with pictures, numbered findings and a table of the words on the screen: <https://claude.ai/artifact/EHbPvkwEgo2ixnKb5hXf7t>. Only the user closes a round. What's below is what the user decided, unless it says "Claude's".

| Round | State |
|---|---|
| 1. Global: what every page shares | closed 2026-12-27 |
| 2. Keyboard, with its editors | closed 2026-12-28 |
| 3. Keycodes | open since 2026-12-28, set aside by the user on 2026-12-31 for the Keyboard editors |
| 4. Devices, with firmware | |
| 5. Trackball | |
| 6. Insights | |
| 7. Logs | |
| 8. Settings | |

## 1. Global

### The top of the window

- **The top left only answers "do my devices work?"** (G1, G16, G19). A red, yellow or green icon for each keyboard, pedal set and WLED, side by side, in place of text. Pointing at them lists the devices, and a click opens Devices with that one highlighted.
- **A cleaning that's due has its own icon** next to them, like a car's check engine light (G1, G27). A click goes to Trackball. Other reasons can come later, such as a scan rate that has been low.
- **The service's status is at the top right** (G13): green with "running", or what's wrong, such as a crash, a failed update or a missing permission (G22). It has no Start button there, but links to that part of Settings (G14).
- **A global search** (G6), with results to click or go through with the arrow keys and Return.
- **Logs move into Insights, and the tab is called "Metrics"** (G2). The other tabs stay.

### The keyboard's title

- **The bar over the keyboard has its name and ID,** "ArcBoard mk22 (A0000000)", with a dot for whether it's connected (G18, G19). A click on it switches to another keyboard. The pedals' bar has theirs too.
- It's enough to handle two keyboards well. Most people have one.

### Saving

- **Undo, Redo, Load previous save and Save are in the middle at the top of the page,** with "Saved." or the number of unsaved changes beside them (2026-12-31). At the bottom nobody saw them, so the bottom bar goes (it was to be on every page, G3). They stay there while an editor is open.
- **The tabs are at the left,** right after the status (2026-12-31).
- **Undo and Redo work as everywhere on the computer** (2026-12-31): ⌘Z, and ⌘Y as well as ⇧⌘Z. The app has no ⌘Y yet.
- **Save is like saving a game** (G11, G12). The button lights up once something has changed. What's saved is on the keyboard, whatever happens to the computer. Undo goes back past saves (G10).
- **"Discard" becomes "Load previous save":** a list to scroll through, with the last 25 saves and their times. It takes the place of Backups on Devices, which has 5. Loading one gives unsaved changes. The list is per computer, as backups are today.
- **Save doesn't name the keyboard** (G20). The title above does.
- **The list of unsaved changes stays** (G9), as "Unsaved changes", with one change to discard at a time.
- **"Everything is on the keyboard" becomes "Saved."** (G15). If something is out of step it says "Sync issues, click here", which opens the logs.
- Later, maybe: settings in a repo of their own, with git, like QMK's userspaces. `CLAUDE.md` says that the keyboard is where the setup lives, so that would need a decision first.

### Broken things

- **They can't be saved** (G5, G7, G8). The save itself refuses, so it's the same for the window and the command line, and says which key and why. Today it only refuses a setup with no way to the bootloader or `_MGMT`, and lists the rest as problems.
- **Copying a layer leaves out what the new one can't have,** and says what that was. Today it comes along as a problem.
- **The count of problems goes.** What new firmware no longer has is marked on the key itself.

### Nothing plugged in, and the first run

- **"No devices detected"** when nothing's there, and "No keyboard plugged in." when only the pedals are (G17). The pedals then show on their own.
- **A picture of the back of the keyboard and the pedals** shows which port to use, as the split link's port looks the same.
- **Today's Welcome page goes** (G21, G22). A proper one is in `improvements.md`. All permissions are asked for at the first run, so nothing looks like it works and then fails without a word.

### Themes, and the menu bar's icon

- **Themes and palettes can't use the colours for status** (G23). The guide and tools for themes have to know them.
- **Settings lists only starred palettes, and those of the theme that's on** (G25). They can't be changed, only copied to one of the user's own. Managing colours and palettes moves up the list of priorities.
- **One picture of the keyboard in every theme** stays (G24). It becomes the 3D one (2026-12-31, see the Keyboard round).
- **The icon gets a new design,** still with fine, no keyboard and trouble. It's in `improvements.md`.
- **Its menu stays bare** (G26): Open, Update when there's one, Restart and Stop host service (or Start), and Quit.

### How things are said

- Short and direct, as the user wrote their rows below: "Save failed", "Reading device...", "Keep local changes." (G28). It's the "host service", never just "the service".
- One kind of apostrophe everywhere (G29).

### Going back, taking away and stopping

The words are Claude's, but for two that the user wrote (G4).

| Where | Now | What it does | Undo brings it back | New |
|---|---|---|---|---|
| Bottom bar | Undo / Redo | One step back or forward, also past a save | Yes, with Redo | Undo / Redo |
| Bottom bar | Discard | Drops everything that isn’t saved | Yes | Load previous save |
| List of unsaved changes | Take back | Drops that one change | Yes | Discard |
| List of unsaved changes, when another computer changed it too | Use theirs | Drops your change, keeps the other one | Yes | Use remote changes |
| Key editor, Keycodes, keyboard settings | Reset | Puts all of it back as it was made | Yes | Reset to default |
| Keycodes, one that was taken out | Put it back | The same as Reset, for a keycode that’s gone | Yes | Reset to default |
| Editors, on one value | Clear | Empties it, so it follows what’s below it | Yes | Clear setting (round 2) |
| Editors, for a whole layer or keycode | Remove… | Takes all of it away | Yes | Delete |
| Editors, a macro’s step, or an app a layer is for | Remove | Takes that one out | Yes | Remove |
| Devices, Backups | Bring it back | Loads an older setup as unsaved changes | Yes | Load this save |
| Devices, Firmware, a file you opened | Remove | Takes the file off the list | No | Remove |
| Devices, Firmware, while it gets ready | Stop | Stops the install | No | Cancel |
| Trackball, a cleaning | Remove | Takes that cleaning out of the history | No | Delete |
| Trackball, recordings | Delete recordings… | Deletes them, after asking | No | Delete recordings… |
| Settings, logs | Clear logs… then Delete them | Deletes them, after asking | No | Delete logs… |
| Settings, a palette of your own | Delete… | Deletes it, after asking | No | Delete… |
| Colours, one you’ve used | Right-click (only a tooltip says so) | Takes it off your list of colours | No | Remove, with a button you can see |
| Small forms: pick an app, a keycode, a date, a palette | Cancel | Closes it with nothing changed | Nothing to undo | Cancel |

### The words

"Remove" means that the text goes. Rows marked * are Claude's drafts, which the user accepted.

| What and where | Now | New |
|---|---|---|
| Top bar, status, starting | Connecting… | Connecting... * |
| Top bar, status, normal | Connected | remove (the icon says it. “Connected” only on hover) * |
| Top bar, status, no keyboard. Also the title on an empty page | Not plugged in | No devices detected * |
| Top bar, status, while it loads | Reading what’s on it… | Reading device... |
| Top bar, status, after a restart | Starting again… | Starting... |
| Top bar, status, other half’s firmware | Writing the other half’s firmware: leave the cable in | Writing split half: leave cable plugged in |
| Top bar, status, its own firmware | Getting its firmware | Getting firmware |
| Top bar, status, unknown trouble | Something’s wrong | Device error * |
| Top bar, status, another program has it | Not in use: {why} | Device in use by another app: {why} * |
| Top bar, status, service stopped | The service isn’t running | Host service not running |
| Top bar, status, one trackball due | {Left or right ball} is due for cleaning | {Left or right} trackball: cleaning due * |
| Top bar, status, both due | Both trackballs are due for cleaning | Both trackballs: cleaning due * |
| Top bar, status, with two keyboards | {serial}, in use: {status} | gone: see "The keyboard's title" |
| Top bar, status, the one you’re not using | {serial}, not in use: {status} | gone: see "The keyboard's title" |
| Top bar, status, tooltip | {status}. A click shows its page | {status} - click to see details |
| Top bar, button when the service has stopped. Also on the empty page | Start it | Start host service |
| Top bar, button for a newer version | Update to {version} | Update to latest version |
| Tabs | Keyboard, Keycodes, Devices, Trackball, Insights, Logs, Settings | Keyboard, Keycodes, Devices, Trackball, Metrics, Settings * |
| Empty page, under the title, no keyboard | Plug the keyboard in, and its layers are here. | No devices detected, or: No keyboard plugged in. |
| Empty page, under the title, service stopped | It’s what talks to the keyboard, also while this window is closed. | remove |
| Bottom bar, nothing to save | Everything is on the keyboard | Saved. |
| Bottom bar, unsaved changes | {3} changes | {3} unsaved changes * |
| Bottom bar, some need you to choose | {3} changes, {1} needs a decision | {3} unsaved changes, {1} conflict * |
| Box over the bottom bar, title | Not saved yet | Unsaved changes * |
| That box, button on each change | Take back | Discard * |
| That box, when another computer changed the same thing, first button | Keep mine | Keep local changes. |
| That box, when another computer changed the same thing, second button | Use theirs | Use remote changes. |
| Bottom bar, problems | {5} problems | remove (see "Broken things") * |
| Box with the problems, title | What doesn’t work | Problems |
| Bottom bar, button on a message | Dismiss | Dismiss * |
| Bottom bar, button | Undo | Undo * |
| Bottom bar, button | Redo | Redo * |
| Bottom bar, button | Discard | Load previous save * |
| Discard, tooltip | Takes back all that isn’t saved. Undo brings it back | remove |
| Bottom bar, main button | Save to the keyboard | Save to keyboard |
| Main button, when it needs a restart | Save and restart it | Save and restart |
| Main button, while it saves | Saving… | Saving... * |
| Main button, tooltip when it needs a restart | ⌘S. The keyboard can’t type for a few seconds then | ⌘S. Keyboard unavailable during restart... |
| Main button, tooltip with no keyboard | The keyboard isn’t there | No keyboard plugged in. |
| Main button, tooltip when you have to choose first | Not before the decision | remove |
| Message, a save failed | Not saved: {why} | Save failed: {why} |
| Message, a change while the service is stopped | Nothing can be changed while the service isn’t running. | Can’t make changes: host service not running. * |
| Welcome, title | Welcome to Arc Host | Welcome to Arc Host * |
| Welcome, first line | Your layers and settings are on the keyboard, so there’s nothing to bring over from another computer. | Your layers and settings are saved on the keyboard. Nothing to import. * |
| Welcome, block title | Your keyboard | Devices * |
| Welcome, another program has the keyboard | Another program has the keyboard. Quit that, and Arc Host takes over. | Keyboard in use by another app. Quit that app to continue. * |
| Welcome, no keyboard | Plug it in, and its layers are here. | No keyboard plugged in. * |
| Welcome, over the permissions | You don’t need the rest for typing or for apps’ layers. It’s on the Settings page too. | Arc Host needs these permissions to work properly. * |
| Welcome, last button | Show my keyboard | Get started * |
| Welcome, last button before the keyboard is ready | Not now | Skip for now * |
| Menu bar icon, menu | Open Arc Host | Open Arc Host * |
| Menu bar icon, menu | Update to {version}… | Update Arc Host to latest |
| Menu bar icon, menu | Quit Arc Host | Quit Arc Host * |

## 2. Keyboard, with its editors

### The page

- **The picture is the way in** (K1), and keys that come from the layer below stay dimmed (K5).
- **The keyboard gets about two thirds of the height, the pedals one third** (K3). The pedals stay on every layer.
- **What a key does shows next to it** (K2), not in the bar at the top left.
- **The marks on the keys get designed again and explained** (K4). It's a task of its own in `improvements.md`.
- **Whichever layer is on says so in the list,** app layer or not (K6).
- **The layer's name is there once** (K8), in the heading. The bars have the device's name and ID (G18).
- **Several keys at once** (K7): ⇧-click, maybe a box to drag around them, and ⌘C / ⌘V. The user doesn't need it often.

### The editors: done again, not patched

The user's direction (K9, K18): **the editor fills the window and shows a picture of the part that's being edited,** with settings laid out for that kind of part. It uses the width, so there's little to scroll. The keyboard may be covered meanwhile. The picture is a light 3D model of the keyboard, and the camera zooms in on the part. It's a task in `improvements.md`.

It covers K11, K12, K15, K17 to K20, K24 and K26. What's settled for it:

- **An encoder is drawn, with arrows for its turns** (K17), so that left and right can't be mistaken.
- **Tap and hold is a picture,** not text (K15).
- **"Default: {value}" takes the place of "the keyboard's setting"** (K11, K22).
- **The default is shown as picked, but dimmed** (K23), with "Clear setting" as a real button (K10). For yes or no there's no Clear: picking the default does that. Reset stays where it is.
- **Sliders have a handle to drag,** also while they follow the default (K21).
- **Trackball settings stay in all three places** (K22): the ball, the layer and the keyboard.
- **The app's shortcuts page stays,** at the bottom of the layer's settings (K25).

**Sketches from the user** (2026-12-31): a key, a dpad, an encoder, a trackball, and the keyboard's CAD file. They're in `~/Documents/arc-host-sketches/`, not in the repo. What they show:

- **A key and a dpad:** search at the top left, the keycode's name in the middle and record at the top right. Under them colours, the 3D picture on black, and haptics. Under those animations and reset.
- **An encoder:** seen from its axis, with an arrow for each turn. Each side has that turn's action, colour, animation and haptic. In the middle, the colour and animation at rest, and reset.
- **A trackball:** scroller or pointer, auto mouse, invert X and Y, and CPI on both sides of the ball.

**Working versions of them are in `app/sketches`** (its README says how to start it), with the 3D model made from the CAD file. What the user decided after trying the first ones (2026-12-31):

- **The 3D model replaces the flat picture everywhere,** the page with the whole keyboard too. The flat one goes.
- **A key's editor has the list always there on the left.** The version without it is dropped.
- **Nothing to set is below the model:** it's the lowest thing on every screen.
- **The camera comes in to face the part.** A thumb key is seen straight on its face, not from the top.
- **The ring encoder** is shown with its gear, the gear below and the grip on top, tilted 75° back. **A top encoder** is shown with its wheel, axle, bearing, board and encoder, tilted 30° forward.
- **Animations play on the model as they're set,** and fade from one to the next.
- **The caps look like the real ones,** with their own legends (many only have a bar), on the face of the thumb caps too.
- **A trackball has a speed for scrolling and one for pointing.** The firmware has one speed for each ball on a layer, and one for drag-scroll on all layers, so this needs an addition there.
- **A tool to try out what colours to print the keyboard in:** click a part of the model and change its colour.
- The model file stays out of the repo until the app needs it, for its size only. It's in since 2026-12-31 (the user), as `devices/arcboard_mk22.glb`. The CAD file isn't.
- The pedals come later in the same way, from photos and a STEP file of the user's.

Decided after trying the second version (2026-12-31):

- **Keep:** the camera flying to a part, LEDs changing colour as they're set, the "Palm rests" checkbox, the tooltip with what a part does, and the switch for the keycaps, which starts on "As printed".
- **The ring encoder's arrows are in front of it,** and **a top encoder is seen from outside,** not through the shell, tilted forward and a bit to the side.
- **The model's screens show what the keyboard's do:** the layer's name, and the moving sparkle.
- **The fins light up for the layer that's chosen.**
- **The trackball is straight below its settings,** not at the bottom. A low window cuts the ball off.

Decided after trying the third version (2026-12-31):

- **"Turn left" is right on both encoders:** the ring's front edge goes to the left, and a top encoder goes anticlockwise, seen from outside.
- **The ring encoder is tilted 45° back,** not 75°.
- **The CAD's screen trim isn't part of the keyboard** and stays out of the model.
- **The fins are always clear,** and only their leds colour them. The same goes for the diffuser of the led panel (Claude's).
- **The baseplate has a colour of its own.** It's the front plate's until it gets one, as on the real keyboard. It's the CAD's `mk22-backplate-v2`.
- **The led panel can be picked again.** From above the led tray lights up under the wing, and a click brings the camera face on to the insert with the mk22 logo. It has two colours: the logo, and around the logo. The logo reads the right way round on both wings.
- **Print colours** has copper, antique copper, silver, antique silver, gold and titanium, and keeps the colours that the user makes.

**The user approved the fourth version, which has all of that, without further notes** (2026-12-31). It's what to build once the review is done. Claude added these, not decided: both of a trackball's speeds as arcs beside the ball, "Off" and "Rotate 90°" for a trackball, and in the colour tool one half or one piece at a time, finishes, saved schemes and a list to copy.

**Claude's, inferred from the rest as the user asked, and not seen by the user yet** (2026-12-31):

- **A layer's settings** (sketches 11 and 12) are an editor like the others. The camera goes to the right half's screen and fins, as that's where the layer's name and colour show. "Trackballs" there says how each is set and opens its editor, in place of the same settings a second time.
- **The marks on the keys** (K4): a yellow dot for unsaved and a red triangle for a problem always show. A blue diamond for "not the default" and a purple wave for "own haptic" only show with "What they do", so that "As printed" looks like the real keyboard. The stripes go, as keys from the layer below are dimmed. The marks that are on show are explained at the bottom left, and the tooltip says them in words. A layer with unsaved changes has the dot in the list too.

### Built (2026-12-31)

The page, its editors, the marks, the words, and the tabs and Save buttons on every page. How it works is in `docs/app.md` and `docs/board-view.md`.

**The user tried it on their keyboard the same day:** the page, each kind of editor, saving and the layer's settings are right, and the marks are fine for now. Added from their notes: the box that counts the marks is in the middle, the wheel zooms to the pointer, and holding the middle button turns the keyboard until it's let go.

**Decided, but not in it yet:**

- "Load previous save" with the last 25 saves. The button is still "Discard".
- Broken things that can't be saved (G5). Until then the count of problems stays, as nothing else would say so.
- The icon for each device, and the bar with the keyboard's name (G16, G18).
- Several keys at once (K7), and the right-click menu on a layer (K27). Copy and Delete are in the layer's settings.
- Every installed app in the list for a new layer (K29). It has those that run, and recent ones.
- Separate speeds for scrolling and pointing, which needs firmware.
- The pedals in 3D, which needs their photos and STEP file.

### Before building it

Claude's, from reading the app's code (2026-12-31), and followed.

- **What's easy:** each page is on its own. Only the Keyboard page uses the flat picture (`app/ui/src/board/`) and the box for editing (`editor/Editor.tsx`), and the core gives the new page the same data. So it's replaced as a whole, with no switch between old and new.
- **The top bar and the Save buttons go first, on every page at once,** or the app would have two ways to save.
- **The inputs are shared** with Keycodes and Devices (`editor/Fields.tsx`). They change in place for all three, never as a second set.
- **The pedals stay flat until their model is there.** That's the one place where old and new show together.
- **The core keeps deciding what can be set.** The sketches have their settings written out, so their editors are a guide and not code to copy. The 3D scene can be moved over.
- **To find out first:** how fast the 3D is in the app's own web view (it was only tried in Chrome), arrow keys and spoken names for parts, which the flat picture has, and the app's content rules, which block loading a model file.
- **Needs the user:** the model file has to be in the app, and the repo is treated as public.
- **Left out until the firmware can:** separate speeds for scrolling and pointing.

### Lists, and adding a layer

- **The keycode list says when there's more** (K14): a row at the end of a group, such as "Show all 36". The user asked for a before and after, which is on the board, and closed the round without a remark on it. Search and Record stay (K13).
- **Haptics can be starred** (K16). Only starred ones show, with a way to see and search the rest. "Sharp click 100%" is starred to begin with.
- **Rename, Copy and Delete are in a right-click menu** on a layer in the list (K27).
- **"Point at it" becomes "Select the app"** (K28).
- **The list has every installed app,** with the open ones first (K29).
- **Base layers can't be added yet** (K30), and the app says so. The user wants that to be possible. It's in `improvements.md` ("the list of base layers as data") and needs firmware.

### The words

All are Claude's drafts, which the user accepted as they are, but for "Select the app", "Clear setting", "Default: {value}" and "Shortcuts page", which follow from the decisions above.

| What and where | Now | New |
|---|---|---|
| Side list, heading | Layers | Layers |
| Side list, heading | Apps | App layers |
| Side list, under the bottom layer. Also the page’s heading | Always, under the others | Always on |
| Side list, under the mouse layer | A trackball moves | On when a trackball moves |
| Side list, under a layer | Left thumb 2 held | Hold left thumb 2 |
| Side list, under a layer without a key | No key turns it on | No key assigned |
| Side list, under an app layer without an app | No app or site yet | No app assigned |
| Side list, no app layers | None yet. An app’s layer is on while the app is in front. | No app layers. |
| Side list, mark for the layer that’s on, tooltip | It’s on right now | Active |
| Side list, mark for trouble, tooltip | Something on it doesn’t work | Problem on this layer |
| Side list, button | Add an app | Add app layer |
| Heading, app layer | While in front: {Calculator} | Active in: {Calculator} |
| Heading, button | The layer’s settings | Layer settings |
| Board’s bar, after a key’s words | · not saved yet | · unsaved |
| Board’s bar, after a key’s words | · doesn’t work | · problem |
| A part with nothing on it | nothing | None |
| Editor, under its title | On {QWERTY}: {NAV while it’s held} · led {cyan} | {QWERTY} layer: {hold for NAV}, {cyan} LED |
| Layer’s settings, under the title | The layer itself | Layer settings |
| Editor, red button | Reset | Reset to default |
| That button, tooltip | Puts all of it back as it was made | remove |
| Editor, on each value | Clear | Clear setting |
| Clear, tooltip | Then it’s {white} | Default: {white} |
| Value that comes from another layer | from {QWERTY} | from {QWERTY} |
| Haptics and trackballs, nothing set | the keyboard’s setting | Default: {value} |
| Key editor, keycode | Keycode | Key |
| Search field | Search keys, or type a keycode | Search or type a keycode |
| Search field, second step of tap and hold | Search for the other key | Search for the tap key |
| Second step of tap and hold | {…}: now pick the other key | Now pick the tap key. |
| Search, nothing found | There’s no such keycode. | No match. |
| Button to press a key | Record | Record |
| That button, while it waits | Press a key | Press a key... |
| That button, tooltip | Press a key to use it. Esc stops | Esc to cancel |
| Keycode list, heading | Yours | Custom |
| Keycode list, heading | The keyboard’s own | Keyboard |
| Keycode list, heading | The firmware’s names | Firmware |
| Keycode list, MO | {NAV} while it’s held | Hold for {NAV} |
| Keycode list, LT | Another key when tapped, {NAV} when held | Tap for a key, hold for {NAV} |
| Keycode list, TG | {NAV} on or off | Toggle {NAV} |
| Keycode list, OSL | {NAV} for the next key | {NAV} for one key |
| Keycode list, TT | {NAV} while it’s held, or on or off with a few taps | Hold for {NAV}, multi-tap to toggle |
| Keycode list, TO | Switches to {NAV} | Switch to {NAV} |
| Keycode list, DF | {QWERTY} as the bottom layer, until a restart | Make {QWERTY} the bottom layer until restart |
| Led | Led | LED |
| Led, no colour set | the base effect | Default effect |
| Led of an encoder, no colour set | the template’s colour | Default colour |
| Colours, dashed box, tooltip | Leave it to the layer below | No colour (use layer below) |
| Colours, plus button, tooltip | Another colour | Custom colour |
| Custom colour, nothing picked | Pick one from it | Pick a colour |
| Custom colour, button | Keep it with the others | Save colour |
| Own colour, tooltip | Hue {12}, saturation {200}. Right-click forgets it | Hue {12}, saturation {200} |
| Animation | Plays {nothing} | Animation: {none} |
| Animation, there are none | The keyboard has no animations yet. | remove |
| Haptic | Feels like | Effect |
| Haptic | Plays | Triggers |
| Haptic, choices | when it’s pressed, both ways, when it’s let go | Press, Both, Release |
| Haptic, button | Pick one | Choose... |
| Haptic, button when there is one | Pick another | Change... |
| Haptic list, heading | Picked before | Recent |
| Encoder | Turned ⟲, Turned ⟳ | Turn left, Turn right |
| Encoder, leds | Still | At rest |
| Encoder | Shows a turn | Turn display |
| Encoder, choices | on the side it turns to, as a meter | Direction, Meter |
| Trackball | Moves | Controls |
| Trackball, choices | the pointer, the page, nothing | Pointer, Scroll, Off |
| Trackball | Turn for a scroll step | Scroll distance per step |
| Trackball | Left and right swapped | Invert horizontal |
| Trackball | Up and down swapped | Invert vertical |
| Trackball | Turned by a quarter | Rotate 90° |
| Trackball, heading | When either ball moves | Mouse layer |
| Trackball | Turns the mouse layer on | Turn on automatically |
| Trackball | Off again after | Turn off after |
| Trackball, choices | yes, no | On, Off |
| Layer’s settings | On when | Active when |
| Layer’s settings, plain layer | the keyboard’s layers and their order are part of its firmware | Set by firmware. |
| Layer’s settings, app layer | One of these is in front | In front: |
| Layer’s settings, app layer, button | Add an app or site | Add app or site |
| Layer’s settings, app layer | Its shortcuts are listed at | Shortcuts page |
| Layer’s settings | Label | Name on keyboard screen |
| Layer’s settings, label not set | from its name | Same as name |
| Layer’s settings, haptics | Keys play | Keys trigger on |
| Layer’s settings, button | Copy it for another app… | Copy to another app... |
| That button, tooltip | A new layer that starts with all of this | remove |
| Layer’s settings, button | Remove this layer | Delete layer |
| Add an app, under the title | Its layer is on while it’s in front | Active while the app is in front. |
| Add an app, search field | Search the apps that run, or type a site | Search apps or type a site |
| Add an app, button | Point at it | Select the app |
| That button, tooltip | Click on a window of the app. Esc stops | Click the app’s window. Esc to cancel. |
| Add an app, a browser | All of {Chrome}, whatever the site | All sites in {Chrome} |
| Add an app, heading | Sites that were in front | Recent sites |
| Add an app, nothing found | Nothing that runs is called that. | No match. |
