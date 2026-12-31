# Drawing the boards

The keyboard is a 3D model (`app/ui/src/model/`), on its page and in every editor (the user, 2026-12-31). The pedals are still plain SVG (`app/ui/src/board/`) from their device file (`app.md`). They get a model later, and `board/` goes then.

**It's the same in every theme and palette** (the user, 2026-12-27), as `themes.md` says. For the pedals only light and dark differ.

## The keyboard

| File | |
|---|---|
| `scene.ts` | the model, its camera, and drawing it, with three.js |
| `lights.ts`, `glow.ts` | what each led shows at a moment, and that from what the core says |
| `decal.ts` | the legends, as printed or as what the keys do |
| `screen.ts` | the keyboard's own screens, as the firmware's `ui.c` draws them |
| `coats.ts` | what each piece is made of |
| `hand.ts` | what the user does to the camera: the wheel and the middle button |
| `Model.tsx`, `Marks.tsx` | the picture in the page: its buttons, the tooltip, the marks and what they mean |

- **There's one scene and one canvas for the whole window.** The page and an editor each hold it in turn, so the camera flies from one to the other, and the model is read once.
- **It draws only while something moves:** a flight, or a led. The sparkle on the screens draws 15 times a second for as long as it's in view.
- **The wheel zooms to the pointer, and the middle button turns the keyboard** (the user, 2026-12-31), on the page and in an editor. What's under the pointer stays there, and all the way out is the whole picture again. Once the button is let go the camera springs back, and the zoom stays. Another part or page starts without either.
- **Each part has a real button over it** (`.spots`), where the camera sees the part. Clicks, the arrow keys, Tab and a spoken name go by those, as on the pedals.
- **Without WebGL** there's a list of the parts as buttons, so everything can still be set.
- **The model is made from the keyboard's CAD file,** which isn't in the repo: `uv run --script tools/model.py KEYBOARD.step` (about half a minute). It has the right half, and the left one is its mirror image. Parts have the names from the device file.
- **The page may read it because `app/tauri.conf.json` has `'self'` under `connect-src`.** `tools/page.sh` leaves that rule out, so after a change to how it's read, look at the whole app too (`app.md`).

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
