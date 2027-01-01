# Drawing the boards

The keyboard is a 3D model (`app/ui/src/model/`), on its page and in every editor (the user, 2026-12-31). The pedals are still plain SVG (`app/ui/src/board/`) from their device file (`app.md`). They get a model later, and `board/` goes then.

**It's the same in every theme and palette** (the user, 2026-12-27), as `themes.md` says. Only the user's print colours change it, for one keyboard, and only once they say so (the user, 2027-01-01). For the pedals only light and dark differ.

## The keyboard

| File | |
|---|---|
| `scene.ts` | the model, its camera, and drawing it, with three.js |
| `lights.ts`, `glow.ts` | what each led shows at a moment, and that from what the core says |
| `decal.ts` | the legends, as printed or as what the keys do |
| `screen.ts` | the keyboard's own screens, as the firmware's `ui.c` draws them |
| `coats.ts` | each piece's colour and finish, and how a new one goes on |
| `hand.ts` | what the user does to the camera: the wheel and the middle button |
| `Model.tsx`, `Marks.tsx` | the picture in the page: its buttons, the tooltip, the marks and what they mean |

- **There's one scene and one canvas for the whole window.** The page and an editor each hold it in turn, so the camera flies from one to the other, and the model is read once.
- **It draws only while something moves:** a flight, or a led. The sparkle on the screens draws 15 times a second for as long as it's in view.
- **The wheel zooms to the pointer, and the middle button turns the keyboard** (the user, 2026-12-31), on the page and in an editor. What's under the pointer stays there, and all the way out is the whole picture again. Once the button is let go the camera springs back, and the zoom stays. Another part or page starts without either.
- **Each part has a real button over it** (`.spots`), where the camera sees the part. Clicks, the arrow keys, Tab and a spoken name go by those, as on the pedals.
- **Without WebGL** there's a list of the parts as buttons, so everything can still be set.
- **The model is made from the keyboard's CAD file,** which isn't in the repo: `uv run --script tools/model.py KEYBOARD.step` (about half a minute). It has the right half, and the left one is its mirror image. Parts have the names from the device file.
- **The page may read it because `app/tauri.conf.json` has `'self'` under `connect-src`.** `tools/page.sh` leaves that rule out, so after a change to how it's read, look at the whole app too (`app.md`).

## Print colours

To work out what to print the keyboard in (the user, 2027-01-01): "Print colours" on the Keyboard page, in `app/ui/src/print/`.

- **`Print.tsx` fills the page as an editor does.** A click picks a piece, and its colour goes on both halves of its group, on one half, or on that piece alone. A drag turns the keyboard, and it stays turned until the page is closed.
- **`paint.ts` has the filaments, the metals, the schemes and the list to copy.** `coats.ts` has the groups and the rules: the narrowest colour counts, and a wider one takes the place of those that it covers. The baseplate has the front plate's until it gets its own.
- **What's tried out is only seen there.** "Use for my keyboard" has the keyboard that's on show drawn in it everywhere. `painted` has the two apart: `try` and `wear`.
- **It's kept in this computer's settings,** as `print` under `app`, and not on the keyboard: nothing of it changes what a keyboard does. Which colours are used goes by the keyboard's id.
- **Undo there is its own.** The window's would undo a change to a layer that can't be seen.
- With "Lights" on, the encoders have their leds' colour over their own, as on the real ones.

## The pedals

| File | |
|---|---|
| `geometry.ts` | a board's shapes at some size, from its device file. They don't depend on the layer or the theme |
| `outline.ts` | outlines, and their paths |
| `board.css` | its colours and its font |
| `legend.ts`, `measure.ts` | text that fits on its key |
| `moves.ts` | an animated led's colour at a moment |
| `focus.ts` | which part the arrow keys and Tab go to |
| `Board.tsx` | puts a layer on the shapes |

- Each shape is one path.
- Each key, encoder, trackball or other part is one group with `role="button"`. Clicks, the arrow keys, Tab and a spoken name go by that.
- **A shape has a name and no colour.** `board.css` gives the name its colour, its own or from the group's `--led`. An animation only changes `--led`, 20 times a second, so no shape is drawn again.
- A led that's in stripes is filled with a gradient, and that moves.
- Lettering is ordinary text in the system's font, wrapped and shrunk to fit.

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

`app.md` has how long the window takes to open.
