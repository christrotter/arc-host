# Drawing the board

The keyboard and the pedals in the app are plain SVG, drawn by `app/ui/src/board/` from a device file (`app.md`). Phase 0 found the way (2026-12-24), and phase 3 built it.

## How it works

| File | |
|---|---|
| `geometry.ts` | a board's shapes at some size, from its device file. They don't depend on the layer or the theme |
| `outline.ts` | outlines, and their paths |
| `board.css` | its colours and its font |
| `legend.ts`, `measure.ts` | text that fits on its key |
| `moves.ts` | an animated led's colour at a moment |
| `focus.ts` | which part the arrow keys and Tab go to |
| `Board.tsx` | puts a layer on the shapes |

- **It's the same in every theme and palette** (the user, 2026-12-27), as `themes.md` says. Only light and dark differ.
- Each shape is one path.
- Each key, encoder, trackball or other part is one group with `role="button"`. Clicks, the arrow keys, Tab and a spoken name go by that.
- **A shape has a name and no colour.** `board.css` gives the name its colour, its own or from the group's `--led`. An animation only changes `--led`, 20 times a second, so no shape is drawn again.
- A led that's in stripes is filled with a gradient, and that moves.
- Lettering is ordinary text in the system's font, wrapped and shrunk to fit.

## Speed

The app's own window at 1080x760 on a 4K screen at 1x, with the user's 19 layers (2026-12-25, M3 Pro).

| | |
|---|---|
| Every led moving | 60 frames/s, slowest 19 ms |
| Pointing at another part every frame | 60 frames/s, slowest 23 ms |
| Resizing the window | 49-53 frames/s, slowest 32 ms |
| Switching layer, with the service's part of it | 30 ms, 46 at worst |

`app.md` has how long the window takes to open.
