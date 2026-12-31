# Sketches of the app's window

Working sketches for the redesign of the Keyboard page's editors (`ui-review.md`, round 2), in [Ladle](https://ladle.dev). They use the app's own controls and themes, with made-up layers. They never reach a keyboard, and nothing here is part of the app.

    npm install
    npm run dev        # http://localhost:5312

The 3D model isn't in the repo, as it's made from the keyboard's CAD file. To make it (needs `uv`):

    uv run --script model/convert.py ~/Documents/arc-host-sketches/mk22.step

- `src/scene.ts`: the keyboard in 3D. There's one for the whole window, and it draws only while something moves. The screens' sparkle does for as long as they're in view, 15 times a second.
- `src/lights.ts`: what a led shows at a moment, with its animations and fades.
- `src/decal.ts`: the legends on the caps.
- `src/screen.ts`: the keyboard's own screen, as the firmware's `ui.c` draws it.
- `src/paint.ts` and `src/Colours.tsx`: the tool for print colours. It keeps them in the browser.
- `src/editors.tsx`: an editor for each kind of part. The model is always the lowest thing in it.
- `src/Editors.stories.tsx`: the list of sketches.
- `src/history.ts`: undo, redo and saves, for all that's set in the sketches of the window.
- `src/data.ts`: the made-up layers, and what's printed on the real caps.
