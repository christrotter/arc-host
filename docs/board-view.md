# Drawing the boards

The keyboard and the pedals are 3D models (`app/ui/src/model/`), on their page and in every editor (the user, 2026-12-31 and 2027-01-01).

**They're the same in every theme and palette, light and dark** (the user, 2026-12-27), as `themes.md` says. Only the user's print colours change one, for one keyboard, and only once they say so (the user, 2027-01-01).

## Both

| File | |
|---|---|
| `scene.ts` | what both have in common: the camera, the pointer, and drawing with three.js |
| `keyboard.ts`, `pedals.ts` | what each has of its own: its parts, where the camera goes for each, and its colours |
| `lights.ts`, `glow.ts` | what each led shows at a moment, and that from what the core says |
| `decal.ts` | the legends, as printed or as what the keys do |
| `screen.ts` | the keyboard's own screens, as the firmware's `ui.c` draws them |
| `coats.ts` | each piece's colour and finish, and how a new one goes on |
| `hand.ts` | what the user does to the camera: the wheel and the middle button |
| `focus.ts` | which part the arrow keys and Tab go to |
| `moves.ts` | an animated led's colour at a moment |
| `Model.tsx`, `Marks.tsx` | the picture in the page: its buttons, the tooltip, the marks and what they mean |

- **Each has one scene and one canvas for the whole window.** The page and an editor each hold it in turn, so the camera flies from one to the other, and the model is read once.
- **It draws only while something moves:** a flight, or a led. The sparkle on the screens draws 15 times a second for as long as it's in view.
- **The whole picture fits exactly** (the user, 2027-01-01): `placeFor` works out the camera's place from the shapes' own outer points. On the page the keyboard gets the height that its width needs, two thirds at most, and the pedals the rest, so there's no gap between them. Without the palm rests it needs less. Those two proportions are in `style.css` (`.devices > .model`), so another model or angle needs new ones.
- **The wheel zooms to the pointer, and the middle button turns it** (the user, 2026-12-31), on the page and in an editor. What's under the pointer stays there, and all the way out is the whole picture again. Once the button is let go the camera springs back, and the zoom stays. Another part or page starts without either.
- **A right click while the middle button is held locks it there, and a double click puts it all back,** the zoom too (the user, 2027-01-01). A locked picture is the same again after an editor or another page, until the app is quit. While it's locked a click waits 250 ms to see whether it's the first of two, so that a double click on a part opens nothing. A second button is a `mousedown` and no `pointerdown`.
- **Each part has a real button over it** (`.spots`), where the camera sees the part. Clicks, the arrow keys, Tab and a spoken name go by those.
- **Without WebGL** there's a list of the parts as buttons, so everything can still be set.
- **The models are made from the CAD files,** which aren't in the repo: `uv run --script tools/model.py KEYBOARD.step` (about half a minute) and `uv run --script tools/pedals-model.py PEDALS.step` (a few seconds). `tools/cad.py` reads both. Each has the right side, and the left one is its mirror image. Parts have the names from the device file.
- **The page may read it because `app/tauri.conf.json` has `'self'` under `connect-src`.** `tools/page.sh` leaves that rule out, so after a change to how it's read, look at the whole app too (`app.md`).
- **A dpad's chosen way has a line round it,** and so has its middle (the user, 2027-01-01). The one that's pointed at has a fainter one. The lines come from the pieces' own edges (`rimOf`), and the middle's is a circle, as it has no piece.

## The pedals

- **They're tilted back 30 degrees more than at first** (the user, 2027-01-01), so that one can look under the hoods.
- **The picture has the end with the pedals,** at the top of its room, and the feet fade out towards the heels. Their name is next to them, or over them where they're too wide for that. Turning or zooming it shows the rest.
- **A led shines through the slot in its pedal,** and the tunnels under the white hoods have the colour of the lights between the pedals (`posts` in the core's look).
- **A side's face can't be read from above,** so with "What they do" its text is on the rail over it. A click on that rail is a click on the pedal.
- **Nothing can be picked together,** as copying and pasting is for the keyboard's keys.
- **The colours are those of the photos in the pedals' `readme.md`.** "Print colours" doesn't have the pedals.
- **Nothing's drawn while an editor is over them.**

## Print colours

To work out what to print the keyboard in (the user, 2027-01-01): "Print colours" on the Keyboard page, in `app/ui/src/print/`.

- **`Print.tsx` fills the page as an editor does.** A click picks a piece, and its colour goes on both halves of its group, on one half, or on that piece alone. A drag turns the keyboard, and it stays turned until the page is closed.
- **`paint.ts` has the filaments, the metals, the schemes and the list to copy.** `coats.ts` has the groups and the rules: the narrowest colour counts, and a wider one takes the place of those that it covers. The baseplate has the front plate's until it gets its own.
- **What's tried out is only seen there.** "Use for my keyboard" has the keyboard that's on show drawn in it everywhere. `painted` has the two apart: `try` and `wear`.
- **It's kept in this computer's settings,** as `print` under `app`, and not on the keyboard: nothing of it changes what a keyboard does. Which colours are used goes by the keyboard's id.
- **Undo there is its own.** The window's would undo a change to a layer that can't be seen.
- With "Lights" on, the encoders have their leds' colour over their own, as on the real ones.

## Speed

In the app's web view (WebKit) on an M3 Pro, with the sketches' made-up layer (2026-12-31). The first number is for a window of 1080x790 at 1x and at 2x, the second for 3840x2100.

| | |
|---|---|
| Every led moving | 60 frames/s, slowest 19 ms; 60, slowest 22 ms |
| Pointing at another part every frame | 60 frames/s, slowest 18 ms; 60, slowest 21 ms |
| Flying to a key and back | 60 frames/s, slowest 22 ms; 60, slowest 22 ms |
| Resizing | 60 frames/s, slowest 19 ms; 59, slowest 30 ms |
| One picture, script only | 6 ms |

Leds are drawn about 23 times a second, as more can't be seen.

With the pedals in 3D too (2027-01-01, at 1080x760 and 2x): pointing at another pedal every frame has 60 frames/s, slowest 22 ms. Flying to one has 56, and the slowest is 70 ms, as the editor opens in it. Flying back has 60, slowest 18 ms.

`app.md` has how long the window takes to open.
