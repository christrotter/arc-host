# Drawing the board

Found in phase 0 (2026-12-24): plain SVG in a Tauri 2.13.1 window, on macOS 27.0.1 and an M3 Pro. The code to start from is `board/ui/board.js` in `~/git/arc-host-spikes`. It has no window code in it, so it can be tested without one.

## How it works

- Every shape is an outline, worked out from the board's device file.
- For the 8-bit look, each outline becomes whole "art pixels". One is 3 points wide in a 1400-point window, and always a whole number of screen pixels.
- **An art pixel is filled when the shape touches it,** not when its centre is inside. The old app draws this way. The other rule makes led bars 2 pixels thick instead of 3.
- Each shape is one path, with its pixels joined into runs.
- Each key, encoder, trackball or other part is one group with `role="button"`. Click, tab and a spoken name come with it.
- Pointing at a part lights its edge. Each shape's colour is written on the shape itself, so the rule that lights it needs `!important`. Without it nothing lights, and nothing says so.
- A led's colour is its group's `color`, and theme colours are CSS variables. Animating the leds redraws no shapes.
- Lettering is ordinary text over the pixels (VT323), wrapped and shrunk to fit.
- With the art pixel step left out, the same code draws the smooth System look.

## Against the old app's images

At 1400 points wide, for QWERTY and NAV in dark and light: 93-94% of the art pixels are the same, and 95-96% are the same or close. Every letter counts as different, because the comparison draws none.

## Speed

| | 4K screen, 1x | Retina, 2x |
|---|---|---|
| Every led animating | 60 frames/s, none late | 60 frames/s, none late |
| Pointer crossing a new part every frame | 60 frames/s, none late | |
| Resizing the window | 54 frames/s, slowest frame 30 ms | 52 frames/s, slowest frame 26 ms |
| Switching layer | 16 ms, 25 at worst | |
| Opening, from launch | 0.45-0.47 s; up to 1 s the first time a new build runs | 0.49 s |
| Opening, when it was only hidden | 0.03-0.11 s | |
| Processor while animating (app, page, drawing) | 3%, 9%, 27% of a core | 4%, 9%, 26% |

## For phase 3

- Hide the window when it's closed, so opening it again isn't a launch. The test window had only the board in it, and a launch already used almost all of the 0.5 s limit.
- Redrawing the whole board at each step of a resize works, but keeps a core busy. The page's memory climbs meanwhile (60 to 275 MB over 150 redraws) and is given back within 6 s. Updating the paths in place would avoid both.
- `tools/check.sh` next to the code compares the drawing with the old app's images in about a second, with no window. Worth keeping as a test.
- Not tried: the pedals, the marks for app layers and haptics, the key editor, moving with the arrow keys.
