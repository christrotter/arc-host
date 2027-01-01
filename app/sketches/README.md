# Sketches of the app's window

Working sketches for the redesign of the Keyboard page's editors (`ui-review.md`, round 2), in [Ladle](https://ladle.dev). They use the app's own controls and themes, with made-up layers. They never reach a keyboard, and nothing here is part of the app.

    npm install
    npm run dev        # http://localhost:5312

**The app has these editors now** (2026-12-31), and the keyboard in 3D is the app's own: `app/ui/src/model/` and `docs/board-view.md`. What's only here is the tool for print colours, and the key's editor with "New keycode". The rest is for trying the next idea.

- `src/paint.ts` and `src/Colours.tsx`: the tool for print colours. It keeps them in the browser.
- `src/Devices.tsx`: the Devices page and the Developer tab (round 4).
- `src/Trackball.tsx`: the Trackball page (round 5).
- `src/Metrics.tsx`: the Metrics page, with the graphs and the logs (round 6).
- `src/Settings.tsx`: the Settings page (round 8).
- `src/actions.tsx`: the short list of keycodes and the menu that makes one (round 3).
- `src/editors.tsx`: an editor for each kind of part. The model is always the lowest thing in it.
- `src/Editors.stories.tsx`: the list of sketches.
- `src/history.ts`: undo, redo and saves, for all that's set in the sketches of the window.
- `src/Marks.tsx`: the marks on the keys, and what they mean.
- `src/data.ts`: the made-up layers, and what's printed on the real caps.
