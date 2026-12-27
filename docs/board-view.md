# Drawing the board

The keyboard and the pedals in the app are plain SVG, drawn by `app/ui/src/board/` from a device file (`app.md`). Phase 0 found the way (2026-12-24), and phase 3 built it.

## How it works

| File | |
|---|---|
| `geometry.ts` | a board's shapes at some size, from its device file. They don't depend on the layer or the theme's colours |
| `outline.ts`, `pixels.ts` | outlines, and the same as big pixels |
| `legend.ts`, `measure.ts` | text that fits on its key |
| `moves.ts` | an animated led's colour at a moment |
| `focus.ts` | which part the arrow keys and Tab go to |
| `Board.tsx` | puts a layer on the shapes |

- For the 8-bit look, each outline becomes whole "art pixels". One is 3 points wide in a 1400-point window, and always a whole number of screen pixels.
- **An art pixel is filled when the shape touches it,** not when its centre is inside. The old app draws this way. The other rule makes led bars 2 pixels thick instead of 3.
- Each shape is one path, with its pixels joined into runs.
- Each key, encoder, trackball or other part is one group with `role="button"`. Clicks, the arrow keys, Tab and a spoken name go by that.
- **A shape has a name and no colour.** The style sheet gives the name its colour, from the theme and from the group's `--led`. An animation only changes `--led`, 20 times a second, so no shape is drawn again.
- A led that's in stripes is filled with a gradient, and that moves.
- Lettering is ordinary text over the pixels, in the theme's font, wrapped and shrunk to fit.
- With the art pixel step left out, the same code draws the smooth System look.

## Against the old app's images

From phase 0, at 1400 points wide, for QWERTY and NAV in dark and light: 93-94% of the art pixels are the same, and 95-96% are the same or close. Every letter counts as different, because the comparison draws none.

## Speed

The app's own window at 1080x760 on a 4K screen at 1x, with the user's 19 layers (2026-12-25, M3 Pro). Both looks are equally fast.

| | |
|---|---|
| Every led moving | 60 frames/s, slowest 19 ms |
| Pointing at another part every frame | 60 frames/s, slowest 23 ms |
| Resizing the window | 49-53 frames/s, slowest 32 ms |
| Switching layer, with the service's part of it | 30 ms, 46 at worst |

`app.md` has how long the window takes to open.
