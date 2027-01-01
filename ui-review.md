# UI review

A walk through the whole app with the user, one round at a time, to settle what stays, changes or goes. **The Keyboard page and its editors are built** (2026-12-31, the user's go-ahead), with the bars that every page shares. The review is done (2026-12-31), and the user said to build the rest, Settings first.

Each round is a page on a private whiteboard with pictures, numbered findings and a table of the words on the screen: <https://claude.ai/artifact/EHbPvkwEgo2ixnKb5hXf7t>. Only the user closes a round. What's below is what the user decided, unless it says "Claude's".

| Round | State |
|---|---|
| 1. Global: what every page shares | closed 2026-12-27, built 2026-12-31 but for what's under "Not in it yet" there |
| 2. Keyboard, with its editors | closed 2026-12-28, built 2026-12-31 but for what needs firmware and the pedals in 3D |
| 3. Keycodes | closed 2026-12-31, built the same night: the tab is gone, and the key's editor took over |
| 4. Devices, with firmware | closed 2026-12-31, built the same night |
| 5. Trackball | closed 2026-12-31, built the same night |
| 6 and 7. Metrics: Insights and Logs | closed 2026-12-31, built the same night |
| 8. Settings | closed 2026-12-31, built the same night |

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

### Not in it yet

- The picture of the back of the keyboard and the pedals. It needs photos of the real ports.
- A proper Welcome page, and the menu bar icon's new design. Both are in `improvements.md`.
- Settings in a repo of their own, which was a maybe.

What was settled while building it (Claude's, the user left small details to Claude):

- Only what the changes break holds up a save. What was broken before, such as by new firmware, is marked on its key.
- What holds it up is in the same box as the unsaved changes, and the count says "1 problem" meanwhile.
- "Arc Host" stays at the top left. Words beside the icons are only there when something isn't normal.
- The search is ⌘K, and ⌘F too on a page without one of its own.
- "Permission missing" is yellow, as most of it works without.
- The colours for status (G23) are `good`, `warn`, `danger` and those of errors and warnings in the log. A theme or palette that sets one is told that it can't.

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
- **A trackball has a speed for scrolling and one for pointing.** Built 2027-01-01, for keyboard firmware 6.15 on. With an older one there's one "Speed", as before.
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

**The colour tool is built** (2027-01-01), as "Print colours" on the Keyboard page. The user decided that it opens from there, and that the keyboard's picture takes the colours only with "Use for my keyboard". Not seen by the user in the app yet. Claude's: Undo and Redo, "My keyboard" among the schemes, and that it's kept on the computer.

**Claude's, inferred from the rest as the user asked, and not seen by the user yet** (2026-12-31):

- **A layer's settings** (sketches 11 and 12) are an editor like the others. The camera goes to the right half's screen and fins, as that's where the layer's name and colour show. "Trackballs" there says how each is set and opens its editor, in place of the same settings a second time.
- **The marks on the keys** (K4): a yellow dot for unsaved and a red triangle for a problem always show. A blue diamond for "not the default" and a purple wave for "own haptic" only show with "What they do", so that "As printed" looks like the real keyboard. The stripes go, as keys from the layer below are dimmed. The marks that are on show are explained at the bottom left, and the tooltip says them in words. A layer with unsaved changes has the dot in the list too.

### Built (2026-12-31)

The page, its editors, the marks, the words, and the tabs and Save buttons on every page. How it works is in `docs/app.md` and `docs/board-view.md`.

**The user tried it on their keyboard the same day:** the page, each kind of editor, saving and the layer's settings are right, and the marks are fine for now. Added from their notes: the box that counts the marks is in the middle, the wheel zooms to the pointer, and holding the middle button turns the keyboard until it's let go.

**Decided, but not in it yet:**

- Separate speeds for scrolling and pointing, from firmware 6.15 (built 2027-01-01).
- The pedals in 3D, which needs their photos and STEP file.

**What was settled while building the last of it** (Claude's, 2026-12-31):

- Several keys: ⇧-click or a box, then a bar with Edit, Copy, Paste and Reset to default. Edit opens the editor for all of them. Copied keys can be pasted on another layer.
- Rename in the right-click menu changes the name on the keyboard's screen, as that's the one in the list. It's there for the keyboard's own layers too. Only app layers can be deleted.
- "Show all" at the end of a keycode group (K14) went with the short list of round 3, which says how many more there are.

### Before building it

Claude's, from reading the app's code (2026-12-31), and followed.

- **What's easy:** each page is on its own. Only the Keyboard page uses the flat picture (`app/ui/src/board/`) and the box for editing (`editor/Editor.tsx`), and the core gives the new page the same data. So it's replaced as a whole, with no switch between old and new.
- **The top bar and the Save buttons go first, on every page at once,** or the app would have two ways to save.
- **The inputs are shared** with Keycodes and Devices (`editor/Fields.tsx`). They change in place for all three, never as a second set.
- **The pedals stay flat until their model is there.** That's the one place where old and new show together.
- **The core keeps deciding what can be set.** The sketches have their settings written out, so their editors are a guide and not code to copy. The 3D scene can be moved over.
- **To find out first:** how fast the 3D is in the app's own web view (it was only tried in Chrome), arrow keys and spoken names for parts, which the flat picture has, and the app's content rules, which block loading a model file.
- **Needs the user:** the model file has to be in the app, and the repo is treated as public.
- **Separate speeds for scrolling and pointing** came later, with firmware 6.15.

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

## 3. Keycodes

**The Keycodes tab goes, and all of it is done in the key's editor** (the user, 2026-12-31, C1). That settles the other findings of the round too. Sketch 13 in `app/sketches` shows it, and the user is happy with it. It's built (2026-12-31).

- **About the first 10 keycodes are listed, with no long scrolling list.** Search finds the rest.
- **A "New keycode" button is at the bottom right, under the list.** Everything below it is blank, as under the right column.
- **The button opens a menu over the search.** Once the keycode is saved, it's put on the key, and search finds it.
- **Esc doesn't keep anything: it drops what isn't saved yet,** in a new keycode and in one that's being edited. ✕ and Cancel do the same (Claude's).
- **Keycodes stay things that people make and name, as in QMK.** Claude had proposed that the app makes them behind the scenes. The user turned that down: it isn't what people who know QMK expect.
- **A change to a keycode is for every key that has it.** Keycodes have no versions. Those are an idea for later, in `improvements.md`.
- **A keycode can have a default LED** (C16). Without one, it sets nothing about the LED.

What the sketch adds, which the user saw and had no remarks on (Claude's):

- The menu has a name, a type, what that type needs, a description and the default colour. The types are the nine there are now, with QMK's names. A name that's taken can't be saved.
- A key's own colour goes before its keycode's default. A new default shows at once on every key that has none of its own. Today a key gets a copy of the colour when it's given the keycode (C17).
- A key that has a named keycode gets an "Edit keycode" button beside "New keycode". It opens the same menu, with "Delete". The menu says how many keys have it.
- Hold has the short list too, without "New keycode". It's hidden while the key has a named keycode, which has its own hold.

Not sketched: encoders and pedals. An encoder's turns have the same list and button. Pedals only take plain QMK keycodes, so they have no "New keycode".

What was settled while building it (Claude's, the user left small details to Claude):

- QMK's own keycodes and the keyboard's have "Edit keycode" too, as they can have a description and a default colour. Without the tab there would be no other way to those.
- A new keycode without a name is called after what it does: `HELLO`, `LGUI_Z`, `TD_ESC`. The field shows which name it will be.
- The column gets wider while the menu is open, and a macro's steps are in it as in the sketch, with "Key down" and "Key up" beside the sketch's three.
- While the menu is open, Undo, Discard and Save to keyboard wait.
- A new default colour goes to every key with that keycode that has no colour of its own, or that still has the old default. The firmware has a colour for each key and none for a keycode, so each key has a copy.
- A keycode that the board's template has and the user deleted can't be brought back by itself any more. Undo does, and so does a backup.

The round's wording table was for the tab. Its drafts for the types and their settings still count: the user had no remarks on them, and the sketch uses most of them.

## 4. Devices

The user's answers of 2026-12-31. Sketches 14 and 15 in `app/sketches` show them. **It's built** (2026-12-31), except editing a template on the Keyboard page. Installs have been tried on the pretend keyboard only.

- **Far fewer words, with QMK's own terms as the start** (D2, D8). It's the main remark on this page: descriptions go wherever the control says enough.
- **Three tabs: Firmware, Config, Other** (D1). Firmware is the first, as that's what the page is mostly for. Backups are under it. Config was "Settings", and Other was "About", with the demos in it.
- **Haptic is a tab of its own in Config** (D5). It's tuned over a week or so, then rarely touched. The haptic chip has more settings than the firmware offered, and the user wanted those too: an LRA's drive, sample, blanking and dissipation time came with firmware 6.17 (2027-01-01). The auto-calibration time didn't, as the firmware stops the calibration at each start, on purpose, so it would do nothing. The starred haptics are side by side, one for each kind of part (D7).
- **What belongs to the hardware has its own heading,** and Reset leaves it alone without a note (D8).
- **Recording trackball motion is switched on the Trackball page** (D4).
- **USB belongs on the right half,** for the best trackball performance, and that has to be easier to see (D3). Both the app and the keyboard's own screen say so when it's on the left. The screen does from firmware 6.14.
- **The folder for backups is one setting for all devices** (D9). Backups happen by themselves.
- **Template shows only updates** (D10).
- **Demos are buttons without descriptions** (D11): "All animations" and "Rainbow wave". One stays pressed while it runs. A click on it or any key on the keyboard ends it.
- **Firmware:** "What can be installed on it", "Save as a file…" and "Open a file…" go (D12, D15). It says what's installed, and an older one has a yellow "Install older version" (D12, D13).
- **It takes two intentional clicks to install,** always: "Install", then one prompt (the user, after the first sketch). There's no text in between (D14). The install then fills the page with its steps, and that's where it asks for what the user has to do.
- **Without the firmware folder there's no flashing.** Getting firmware from a GitHub release is an idea for later, in `improvements.md`.
- **Backups are in two places,** to try it: under the firmware, and as "Load previous save" at the top.
- **Building stays in the app** (D16). A template is for a kind of device, not for one device: it's the factory firmware that's then customized. So it leaves the device's page.
- **A Developer tab, only while there's a firmware folder** (D16). It has building and templates.
- **Looking after a device isn't developer work** (the user, about that tab). So "New board" stays with the devices (Claude's reading). Its text: "Use this to set up a new board. Process adds the bootloader and firmware." (D22)
- **About is a table with both halves,** mainly to tell devices of one kind apart (D17). The list of features goes (D18).
- **"Find WLED"** if one macOS prompt is enough. It has to work on Windows too, and on Linux later (D19). The page's notes go (D20).
- **The pedals' page stays as it is for now** (D23).

What's Claude's in the sketch, with no remark from the user:

- A template is edited on the Keyboard page, like a keyboard. It can be copied from a device, and "New version…" releases it.
- The one prompt before an install also says if something would get lost, such as settings that go back to default, or if a check failed.
- Permissive hold is On or Off. QMK has no name for the other mode (its docs say "default"), and the firmware has these two only.
- Without a firmware folder, Devices has no Firmware tab, so it opens on Config. The backups are then only at the top.

### The words

Claude's drafts in QMK's terms, as the user asked for. They closed the round without a remark on them.

| What and where | Now | New |
|---|---|---|
| List, a second keyboard | {serial}, in use / not in use | Active / Not active |
| List and page | New half | New board |
| Keyboard not in use, button | Use this one | Use this keyboard |
| Keyboard not in use, note | Another keyboard is in use, so this one gets no app layers. You can still change and save everything on it. The Keyboard and Keycodes pages show this one now. | remove |
| Settings, under the title | They count where a layer or a keycode says nothing else. | remove |
| Settings, heading | Keys | Tapping |
| Settings | Counts as held | Permissive hold |
| Settings, choices | after its time, also with another key tapped meanwhile | Off, On |
| Settings | Held after | Tapping term |
| Settings | One-shot keys wait | One-shot timeout |
| Settings, note | Each half has these for itself. The ones of the half with the cable count, and those are here. | USB is on the left half. Use the right half for best trackball performance. |
| Settings | Moving the pointer | Pointer CPI |
| Settings | Scrolling with the left one / right one | Scroll CPI, Drag scroll CPI |
| Settings | Record trackball motion | Record trackball motion |
| Settings, note | For the Trackball page. Only how far the balls roll and when a mouse button is pressed is kept, on this computer. Reset and backups leave this as it is. | remove |
| Settings, old firmware | Its firmware can’t. It can from 6.6 on, on both halves. | Requires firmware 6.6 |
| Haptics | Motors, Motor | Motor |
| Haptics, note | Which kind is in the keyboard, on both halves. An LRA shakes and an ERM spins. Set to the wrong one, they hardly move. Reset and backups leave this as it is. | remove |
| Haptics | Brakes | Brake factor |
| Haptics | Corrects itself | Loop gain |
| Haptics, choices | gently, medium, strongly, very strongly, not at all | Low, Medium, High, Very high, Off |
| Haptics | Spins up in | Rise time |
| Haptics | Longer push at the start | Overdrive time offset |
| Haptics | Longer braking | Brake time offset |
| Haptics, note | Each change plays on both halves at once, and keys feel like that for half a minute. Save to keep it. To go back to a motor’s own values, pick it above. | remove |
| Haptics, old firmware | Its firmware is for LRA motors only. From 5.50 on it can be set to ERM ones. | Requires firmware 5.50 |
| Save note | The keyboard starts again when this is saved, and can’t type for a few seconds then. | remove (the button says “Save and restart”) |
| Backups, button | From a folder… | Load from folder… (in Settings) |
| Backups, on each row | as it is now / {3} things are different / can’t be read | Current / blank / Can’t be read |
| Template, under the title | Your setup was made from {name} | remove |
| Template, under the title | Your setup doesn’t say what it was made from | remove |
| Template, button | Upgrade to {1.3.0} | Update |
| Template | Its firmware has a later version. {4} things that you haven’t touched come along. | {4} settings change |
| Template | You’ve changed these {2} as well. Say which one stays: | You changed {2} of them. Keep yours or use new: |
| Template, choices | Yours, The new one | Yours, New |
| Demo, title | Demo | Demo |
| Demo, under the title | On the keyboard, the pedals and WLED, until a key is pressed | remove |
| Demo | All of its animations, one after another | All animations (the button) |
| Demo | From left to right over every led of both halves, to see that they all work | Rainbow wave (the button) |
| Demo, why not | It needs firmware 6.12 on both halves | Requires firmware 6.12 |
| Demo, buttons | Start it, Stop it | remove (the button stays pressed) |
| Firmware, under the title | What can be installed on it | {6.12.0} installed / {6.13.0}, up to date |
| Firmware, on a row | Built {date}, known to be good | Built {date}, tested |
| Firmware, buttons | Open a file…, Save as a file…, Install… | Install / Install older version |
| Firmware, nothing there | None yet. A firmware file ends in .arcfirmware. | No firmware. |
| Firmware, wrong file | That file has nothing for the keyboard. | remove |
| Before an install, while it looks | Checking it… | remove |
| Before an install | It’s older than the firmware that’s on the board. | remove (the button says it) |
| Before an install | The board has this firmware already. | Installed |
| Before an install | The keyboard can’t be used while this runs, which takes a few minutes. Its layers and settings are kept. Leave the cable in, unless this page says otherwise. | remove |
| Before an install | You’ll move the USB cable to the other half: {why}. | remove (asked during the install) |
| Before an install, buttons | Install it, Not now | remove |
| During an install, title | Installing on the keyboard | Installing {6.13.0} |
| During an install, title, when you have to do something | Your turn | Action needed |
| During an install | Checking the left half, and keeping what it’s set to. | Back up settings |
| During an install | Starting the bootloader of the left half. | Bootloader, left half |
| During an install | Copying the firmware to the left half. Leave the cable in. | Flash, left half |
| During an install | The keyboard writes the firmware of the right half. Leave the cable in. | Flash, right half |
| During an install | Waiting for the left half to start with it. Leave the cable in. | Verify |
| During an install | Now plug the USB cable into the right half. | Plug the USB cable into the right half. |
| During an install, button | Stop | Cancel |
| After an install, titles | Installed / Not all installed on the keyboard | {6.13.0} installed / Install incomplete |
| After an install, buttons | Try again…, Dismiss | Try again, Done |
| Build, under the title | Makes new firmware for the keyboard, from the firmware folder. Nothing is installed | remove |
| Build, buttons | Build it, Stop | Build, Cancel |
| Build, result | Built. It’s in the list above. / Nothing was built: {why} | {6.13.0} built / Build failed: {why} |
| New template, under the title | Makes this keyboard’s layers what new firmware starts a keyboard with. It’s {1.2.0} now | {1.2.0} |
| New template | What has changed | What changed |
| New template, button | Make it the template | Create |
| New template, note | What isn’t saved to the keyboard yet doesn’t come along. | remove |
| About, title | About it | About |
| About | Plugged in: its left half | USB: Connected |
| About, a half that hasn’t answered | not seen yet | Not detected |
| About | Features, with their versions | remove |
| Pedals, note | What each pedal does, and its led, is on the Keyboard page with every layer. There’s nothing to set for the pedals as a whole. | leave for now |
| Pedals, in the bootloader, state | In the bootloader | In bootloader |
| Pedals, in the bootloader | One of the pedals is in its bootloader, but nothing is being installed. Unplug the pedals and plug them in again: they come back as they were. | Unplug the pedals and plug them back in. |
| WLED, state | No address yet / It answers | Not set up / Connected |
| WLED, title of the block | Where it is | Address |
| WLED, under the title | The keyboard keeps this, so every computer finds it | remove |
| WLED, button, while it runs | Asking… | Testing... |
| WLED, note | A strip with WLED shows the layer that’s on, the meeting keys and the trackball’s modes, and sleeps when the keyboard does. | remove |
| New half, state | For one with nothing on it | remove |
| New half, text | For half of a keyboard that was just made, with nothing on it. It gets a bootloader and firmware. A half with something on it is left as it is. | Use this to set up a new board. Process adds the bootloader and firmware. |
| New half, button | Begin | Start |
| New half, step | Plug the new half in. Hold its BOOT button, press and let go of reset, and let go of BOOT. | Plug in the new half. Hold BOOT, press and release RESET, then release BOOT. |
| New half, button to go on | Write it | Install |

## 5. Trackball

The user's answers of 2026-12-31. Sketch 16 in `app/sketches` shows them. **All of it is built** (2026-12-31). What Claude decided while building it: which ball is recorded is kept in the setup file on the keyboard, only if it's exactly one, and changing it needs no restart. "Undo" takes back only the cleaning that the last click entered. "Needed" that was entered earlier stays in the file, and isn't shown.

- **The tab stays, and so do the graphs** (E1, E8). This is an experiment, so the page is for that. Another layout comes later, once it's over.
- **The shape of a flick and the 31 days of numbers stay too** (E12, E13), for the same reason.
- **"Cleaned" enters today with one click,** and Undo takes it back. Another day is under "Other date…" (E2).
- **Recording is one block** (E3): a switch for each ball, what's kept, Export and Delete. Its text: "Captures distance rolled and mouse button clicks."
- **A "History" under each ball** takes the place of "What you've entered" (E4).
- **"Since the last cleaning" and its description go** (E5).
- **"Reminder" becomes "Reminder Schedule",** without its description (E6).
- **"It needs cleaning" goes** (E7). When the user notices that, they clean the ball at once.
- **Both balls are recorded, and each has its own switch** (E10, and the user after the sketch). The left ball is the check for the right one: if only the right one was cleaned and only its measures drop, it's the cleaning (`docs/trackball-care.md`).
- **A number in place of "About as when it was clean"** (E11), such as +1%, in yellow over 20%.
- **The words are checked against QMK's** (the user). See below.

What's Claude's in the sketch:

- The reminder keeps its choices: Off, 30, 45, 60 and 90 days.
- With one ball recorded, the graph has no choice of ball. Cleanings and the reminder are for both balls either way, as those only count days.
- The switches wait for "Save to keyboard". No new firmware is needed: with one ball off the keyboard still sends both, and the app doesn't keep that ball's. With both off, the keyboard's own setting goes off too.
- With both off, the graphs still show what was recorded before.

"It needed cleaning" went from `docs/trackball-care.md` too. It was to help find the limit for the light. A cleaning that isn't by the calendar says the same, as the user cleans at once.

### The words

Checked against `pointing_device.md` and `mouse_keys.md` in QMK's docs:

- "Glide" is QMK's: a cursor glides to a stop after a flick. Claude's draft was "Coasting".
- "Acceleration" and "Deceleration" are QMK's for mouse keys. So are "motion" and "flick" for pointing devices.
- "Drag" is out. QMK people know it from drag scroll, and the measures aren't all about friction either. So the graph's title isn't "Drag since cleaning".

| Where | Now | New |
|---|---|---|
| Page, tabs | Overview, Experiments | no change |
| Overview, heading and text | Since the last cleaning, and a line about dirt in a bearing | remove |
| Each ball, state | Cleaned {18} days ago, on {Dec 13} | Cleaned {18} days ago |
| Each ball, state | No cleaning entered yet | Never cleaned |
| Each ball | {91.0 m} rolled since then | {91 m} rolled |
| Each ball | It’s due in {27} days / It’s due today / It was due {3} days ago | Due in {27} days / Due today / {3} days overdue |
| Each ball, button | I cleaned it…, then Cleaned that day | Cleaned, then Undo |
| Each ball, button for another day | the same | Other date… |
| Each ball, button | It needs cleaning, with its tooltip | remove |
| Each ball | What you’ve entered | History |
| Reminder, title | Reminder | Reminder Schedule (the user's) |
| Reminder, text | Counts from the last cleaning… | remove |
| Recording, title | Recording | Record motion |
| Recording, text | How far the balls roll, and when a mouse button is pressed… | Captures distance rolled and mouse button clicks. (the user's) |
| Recording, state and button | Recording, Not recording, Turn it on…, Its setting… | Right trackball, Left trackball (a switch for each) |
| Recording, row | On this computer: {52} days, {Nov 1 to Dec 30}, {8.4 MB} | {52} days, {8.4 MB} |
| Recording, buttons | Delete recordings…, then Delete them, Keep them | Delete…, then Delete, Cancel |
| Recording, before deleting | The cleanings, each day’s results and the graph stay… | Keeps cleanings and graphs. Can’t be undone. |
| Export | Export history…, then Only those…, With the recordings, {8.4 MB}… | Export…, then Results only…, With recordings ({8.4 MB})… |
| Graph, choices | Days, Distance rolled | Days, Distance |
| Graph, title | Compared with clean | Change from clean |
| Graph, text | Up is worse. Each line is the middle of 7 days… | remove |
| Measure | Slowing down | Deceleration |
| Measure | Speeding up | Acceleration |
| Measure | Rolling out | Glide |
| Measures | Flick distance, Slow movement | no change |
| Measures, text | Among flicks that got about as fast… | remove |
| Measures, column | When clean | Clean |
| Measures, state | About as when it was clean / {20}% worse than when it was clean | +{1}% / +{20}% |
| Measures, state | Learning what clean is, {3} of 7 days | Calibrating, day {3} of 7 |
| Measures, note | It isn’t known yet which of these are about dirt… | remove |
| One measure, button | All measures | Back |
| One measure, graph | A typical flick, and two sentences | Typical flick. Dashed: clean. Solid: now. |
| Days, title and text | What there is, and how many days | Recorded days |
| Days, column | Lost, with its tooltip | Lost packets |

## 6. Metrics

Insights and Logs together (G2). The user's answers of 2026-12-31. Sketch 17 in `app/sketches` shows them. **All of it is built** (2026-12-31). What Claude decided while building it: time in use and time per app layer are counted from then on, each second that the keyboard is there and awake, as the log would count whole nights; scrolling over a graph scrolls the page, and with ⌘ it zooms; what's counted is shown per second, so that it means the same at any zoom.

- **Both ways to join them** (F1): the tabs Graphs and Logs, and also a log under the graph, with only the lines of the time that's shown.
- **Only the scan rate shows at first.** The other graphs are under "Details" (F3).
- **Only the line, with red bars where it's under 1,000** (F4). The blue band goes.
- **A click on a mark goes to its line in the log** (F6).
- **Which marks show is picked with checkboxes** (F8).
- **The descriptions go** (F2). The help for zooming is a tooltip.
- **The tab gets all that the data has** (F11). See below.
- **Logs have the newest line at the top** (the user). Today it's at the bottom.
- **The logs are called Service, Builds and Save tests** (F12). Older files of one kind aren't listed by themselves.
- **Search leaves only the lines that match** (F14). Esc brings the others back.
- **The table of each second goes** (F16). Its file stays.
- **"Show the file" becomes "Open logs folder"** (F17).
- **Left as they are for now:** times in the graphs and logs (F7), the rows of numbers (F9), the export's own row (F10), and the buttons for tags (F13). The sketch has all times in 24 hours, which isn't meant as a change.

### What the data has

| Shown | Where it's from | How far back today |
|---|---|---|
| Longest scan, Flash time, Pages written, Sectors erased, Raw HID packets | `scans/`, each minute | no limit |
| Longest flash operation, Idle time, Reads, Data read, Cache hits, Split transactions | `telemetry.csv`, each second | until its 10 files are full, about five days of a connected keyboard (from the lines in a full file) |
| Per day: seconds under 1,000, time in use | `scans/` | no limit |
| Per day: saves, save time, reconnects, errors, WLED dropouts | `service.jsonl` | until its files are full |
| Time per app layer | `service.jsonl`, at the level Debug | the same |
| Per day: distance rolled, mouse clicks | `trackball/`, if it records | no limit. The raw recordings have a limit of 500 MB |

- **As much is kept as fits in 250 MB** (the user, 2026-12-31). Nothing is kept for good, so the minutes in `scans/`, which are today, count too. Logs have 250 MB of their own.
- **How that space is used is Claude's:** each second as far back as it fits, then each minute. When it's full, the oldest seconds go first, and the minutes of those days stay. Each second with all columns is about 9 MB a day, and each minute about 0.15 MB. So 250 MB has each second of the last three weeks or so, and each minute of a year before that.
- `scans/` gets more columns, and a file with each day's counts is new. Each second moves from the logs to the metrics' space. `/log-triage` reads `telemetry.csv`, so it has to follow. All of it is in the service, without new firmware.
- Keys pressed a day came on 2027-01-01, with firmware 6.16: only how many, never which.
- Nothing here leaves the computer.

### The words

Checked against QMK's docs. "Scan rate", "raw HID" and "split transaction" are QMK's, and so is "flash" for putting firmware on a keyboard. QMK's docs also use "flash" for the chip that settings are on, as here in "Flash time".

| Where | Now | New |
|---|---|---|
| Tab and title | Insights, Logs | Metrics, with the tabs Graphs and Logs |
| Graph, description | How often the keyboard looks at its keys… | remove |
| Graph, help | Drag over a part to see it closer, or scroll… | Drag to zoom. Double-click to reset. (a tooltip) |
| Graph, title | Scans in a second | Scan rate |
| Graph, title | Longest scan | no change |
| Graph, title | Storage, in each second | Flash time |
| Graph, on the line | should stay over 1,000 | Minimum: 1,000 |
| Graph, over its top | up to {3.6 ms}, off the top | Peak: {3.6 ms} |
| New graphs | (new) | Longest flash operation, Idle time, Pages written, Sectors erased, Reads, Data read, Cache hits, Raw HID packets, Split transactions |
| Marks | Saves, Firmware installs, Errors, App layers | Saves, Flashes, Errors, App layers |
| A mark, when pointed at | saved, {1.2 s} / an install: {6.13.0} / no app layer | Saved ({1.2 s}) / Flashed {6.13.0} / No app layer |
| Nothing yet | Nothing yet. A keyboard that’s in use says each second how it’s doing… | No data yet. |
| No data in the time shown | The keyboard wasn’t in use here then | No data. |
| Numbers, title and text | In numbers, and what the line and the band are | Summary |
| Numbers | Those right after it starts are normal | remove |
| Numbers | Storage: {32.3 ms} in each second, on average | Flash time: {32.3 ms} per second |
| Export, title and text | Copies. Each minute since the first… | Export |
| Export, button | Export history… | Export… |
| Logs, names | What happened / Builds / Save tests | Service / Builds / Save tests |
| Logs, a name | The keyboard, each second | remove |
| Logs, button | Show the file | Open logs folder |
| Logs, levels | Error, Warn, Info, Debug | no change |
| Logs, none there | None yet. | No logs. |
| Logs, search | {2} of {14} / none | No match. (only what matches is left) |
| Logs, hidden lines | Nothing here. The levels and tags above hide {8} lines. | {8} hidden by filters. |

## 8. Settings

The user's answers of 2026-12-31. Sketch 18 in `app/sketches` shows them. **All of it is built** (2026-12-31). "Extra debug" is over the log.

- **Three tabs: General, Appearance, Data** (H1). General has the service, updates and permissions. Data has the folders and how much is kept.
- **"Start at login" is a checkbox that does only that** (H2). Starting and stopping is for the three buttons. They're always there, and those that can't be used are grey (H7).
- **Updates are one block** (H3): the version, "Check now", "Check daily" and "Install from file…".
- **The bar with Save isn't on Settings and Metrics,** unless there are unsaved changes (H4).
- **Each theme has a small picture** (H5).
- **Mode: Auto, Light, Dark** (H6).
- **Only starred palettes and the theme's own are listed** (H8, G25).
- **Only Claude writes themes** (H9). So the page has nothing about a themes folder (Claude's reading). Themes in that folder still work, and one with a mistake still says so.
- **One list of permissions,** each with what it's for (H10), and a shorter help for Google Meet (H12).
- **The switch for meeting keys goes** (H11). The user would never turn them off.
- **One list of folders** (H13).
- **Logs have one limit, and metrics have their own: 250 MB each** (H14, and the user). The limit for logs is for all of them together (Claude's reading).
- **"Extra debug" moves to Metrics, over the log** (H15). "Delete logs…" stays here.
- **"On this computer" becomes "Log storage total"** (H16).

What's Claude's in the sketch: a smaller limit of 50 or 100 MB can be picked for each, and the small pictures are drawn from each theme's own colours.

When this is built: the app reads no more than 8 MB of a log's file, so logs stay in several files, which the Logs tab shows as one.

### The words

Checked against QMK's docs. Nearly all here is about the computer, so there's little that QMK has a word for. macOS's own words are used for its permissions.

| Where | Now | New |
|---|---|---|
| Service, title | Service | no change |
| Service, description | Runs in the background, also while this window is closed… | remove |
| Service, login | Start at login. Off also stops it now, and On starts it | Start at login (a checkbox) |
| App, title | This app | Updates |
| App, version and state | Version {0.3.0}, built {2026-01-02 03:04:05} ({abc1234}). This is the newest version | {0.3.0}, up to date (the rest is a tooltip) |
| App, button | Check for updates | Check now |
| App, switch | Look for updates. Once a day, on GitHub. Nothing is installed by itself | Check daily (a checkbox) |
| App, from a file | Another version. An older one, or one that isn’t on GitHub | remove |
| App, button | Update from a file… | Install from file… |
| Look, title | Look | the tab Appearance |
| Look, light or dark | Light or dark: As the computer, Light, Dark | Mode: Auto, Light, Dark |
| Palettes, groups | With this theme, Yours, For any theme, From other themes | remove |
| Palettes, buttons | Customize… Makes one of your own from it | Show all…, Copy and edit… |
| Palettes, making one | Bring colours in | Paste colours |
| Palettes, making one | It needs at least three colours, such as #1f3d36 | Requires 3 colours, e.g. #1f3d36 |
| Palettes, making one | Its name, Leave out | Name, Remove |
| Themes, your own | Your own themes…, Show the folder | remove |
| Permissions, title | Sites, Meeting keys | Permissions |
| Permission, Chrome | So a layer can be on while a site is in front, and not only an app | Layers for sites, Google Meet |
| Permission, Accessibility | The keys that turn the microphone and the camera on and off in a call | Mute and camera keys in Zoom, Teams, Slack |
| Permission, states | Allowed, Not allowed, Not asked yet, Open Chrome to see | Allowed, Not allowed, Not allowed, Chrome isn’t running |
| Permission, help | In macOS’s settings, under Privacy & Security and then {Accessibility}, turn on Arc Host. | System Settings > Privacy & Security > {Accessibility}: turn on Arc Host. |
| Google Meet, help | needs Chrome above, and in Chrome’s menu View, Developer, Allow JavaScript from Apple Events | In Chrome: View > Developer > Allow JavaScript from Apple Events |
| Folders, title | Copies in a folder, Firmware folder, each with a description | Folders: Backups, Firmware |
| Folders, buttons | Pick one…, Pick it…, Pick another…, Show it, Stop | Choose…, Open, Remove |
| Logs, text | What happened, each build, and each second of the keyboard… | remove |
| Logs, size | Files of each, A file is full at, With fewer, the oldest are deleted right away | Max size: 50 MB, 100 MB, 250 MB |
| Logs, size now | On this computer: {13.9 MB} in {3} files | Log storage total {13.9 MB} (the user's) |
| Metrics, size now | (new) | Metrics storage total {88.4 MB} |
| Logs, debug | Extra debug lines, What the app asks for, what the keyboard says | Extra debug (on Metrics, under Logs) |
| Logs, button | Clear logs…, then Delete them, Keep them | Delete logs…, then Delete, Cancel |
