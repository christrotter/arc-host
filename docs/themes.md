# Themes

How to give Arc Host another look, for people and for LLMs. There are three choices on the Settings page, each on its own:

1. **Theme:** the look. Its letters, corners, buttons and pictures. A folder, as a Winamp skin was: the layout stays, and everything that's drawn can change, but for [the picture of the keyboard and the pedals](#the-boards-stay-as-they-are).
2. **Light or dark:** which way round the palette is used.
3. **Palette:** the colours. A name and three to five colours that go together. Any palette goes with any theme.

Neither a theme nor a palette needs code or a build.

**To have an LLM make a theme,** open it in this repo, give it a picture or some words, and say: "Read docs/themes.md and make a theme that looks like this". Name the palettes that you'd like with it, or leave them to the LLM. Pick the theme in Arc Host, on the Settings page, and watch it change as the LLM works.

| In a theme's folder | |
|---|---|
| `theme.json` | its name, fonts, shapes and palettes. The only one that's needed |
| `theme.css` | style rules, for what no name covers: pictures, gradients, glows |
| fonts, pictures | `ttf`, `otf`, `woff2`, `png`, `jpg`, `gif`, `webp`, `svg`, up to 8 MB each. Next to the other files, not in folders of their own |

Your own themes are in `~/Library/Application Support/arc-host/themes`, and your own palettes in `palettes` next to it. The app's are in `themes/` and `palettes/`, and are the examples: `system` is plain, `8-bit` has a font and square corners, and `art-deco-locomotives` has everything: fonts, a `theme.css` and four palettes.

## The boards stay as they are

**A theme never changes the picture of the keyboard or the pedals, and neither does a palette.** It's the same in all of them, as System has it: shapes, colours and letters. Only light and dark differ. The colours that the user picks with "Print colours" are their keyboard's, and no theme's (`board-view.md`).

- **The app sees to that:** no name in `theme.json` is for the boards, and rules in `theme.css` don't reach the picture. `tools/theme.mjs look` compares it with System's.
- **What's round it is yours:** the page behind the boards, the title bar over each (`.board-bar`), the list, the bars, buttons and boxes.
- **If the picture that you work from has a keyboard in it,** or lines, rivets or lights that would look good on one, use them in the window instead.

## Palettes

```json
{
  "$schema": "../themes/palette.schema.json",
  "name": "Brunswick green",
  "base": "#1b3a2f",
  "main": "#c8963e",
  "spark": "#a4312a",
  "paper": "#f3ead6"
}
```

| Colour | What it's for |
|---|---|
| `base` | tints the backgrounds, the lines and the text. A dark one is the background when it's dark |
| `main` | the main button, sliders and what's picked |
| `spark` | small accents, where a theme's own rules use it, such as a line next to what's picked. Something that stands out from `main`. In System and 8-bit nothing has it |
| `paper`, if you like | the background when it's light, and the tint of the text when it's dark. Without it, that's a pale tint of `base` |
| `second`, if you like | what's picked, if it's to be another colour than `main` |

- **The rest is worked out from these,** for light and for dark, and always so that text can be read. A colour stays as it is if it can be, and gets lighter or darker if it can't.
- **Each is `#rrggbb`,** or `keyboard-1` to `keyboard-3` for the keyboard's own colours, which change with it.
- **A colour that has to be exactly something** goes in `"light": { … }` or `"dark": { … }` in the palette, by the names in the schema. It isn't checked or moved, so seldom do it. `8-bit`'s "Classic" and `system`'s "macOS" are made like that.

Where one goes:

| | |
|---|---|
| in a theme's `theme.json` | `"palettes": { "brunswick-green": { "name": … } }`. The first is the one that the theme starts with |
| `palettes/` in this repo | for any theme. A file for each, and it comes with the app |
| `palettes` next to your own themes | your own, a file for each. "Copy and edit…" on the Settings page makes one, from any that's there or from colours that you paste. Give away the file, or copy one in there |

## Making one

1. **Make the folder:** `tools/theme.mjs new "Neon night"`, or with a theme to start from: `tools/theme.mjs new "Neon night" 8-bit`. It prints where it is. The app has it at once.
2. **Look at the picture first,** if there's one, and write down for yourself: the colour of the biggest area, of what lies on it, of the text and of the one or two things that stand out. Square or round? Thin lines or thick? Flat, raised or glowing? What kind of letters?
3. **Make the palettes first,** in `theme.json`: one from the picture, and any others that were asked for. Each does light and dark by itself. Then the names in `both`: the font and its sizes, then the shapes.
4. **Look at it:** `tools/theme.mjs look neon-night`. In about 20 seconds it takes a picture of every page, light and dark, in each of the theme's palettes, and lists the text that's hard to read or cut off. **Open the pictures.** At least `keyboard`, `editor` and `settings`, in both. To see that it goes with other palettes too, name one: `tools/theme.mjs look neon-night app:ink-and-paper`. `tools/theme.mjs list` has them all.
5. **Compare with what was asked for,** change it, and look again until it's right and the tool says `ok`.
6. **Only then `theme.css`,** for what's still missing.

`tools/theme.mjs check` only reads the files, which takes no time. On a screen that isn't Retina letters look different: `ARC_PAGE_SCALE=1 tools/theme.mjs look …`. `look` needs Rust, Node and Xcode's command line tools, and `check` only Node. Without them the app itself is enough: mistakes in your own themes are on the Settings page, under "Appearance" and "Theme".

While there's a mistake that a theme can't be worn with, the app goes on with how it was before.

## theme.json

```json
{
  "$schema": "../theme.schema.json",
  "name": "Neon night",
  "from": "system",
  "fonts": { "My Font": "MyFont.woff2" },
  "both": { "font": "'My Font', monospace", "radius": "2px", "line": "var(--accent)" },
  "palettes": {
    "neon": { "name": "Neon", "base": "#0d0221", "main": "#ff2a6d", "spark": "#05d9e8" }
  }
}
```

- **The colours for how things are can't be set:** `good`, `warn`, `danger`, and those of errors and warnings in the log. Green, yellow and red mean the same in every theme and palette. A theme's own rules can use them, as `var(--danger)`, for the same meaning only. So don't take a green, yellow or red light as decoration where it could be read as how a device is.
- **[`themes/theme.schema.json`](../themes/theme.schema.json) has every name,** with what it is. Read it before setting any.
- **`from` takes over everything of another theme,** its fonts, palettes and `theme.css` too. What's set here wins. Without it, the theme needs a palette of its own.
- **`light` and `dark` win over `both`.** They're only for what differs.
- **A colour in a theme is always made from others,** such as `var(--accent)` or `color-mix(in srgb, var(--base) 40%, black)`, so that it changes with the palette. One like `#ff2a6d` goes in a palette, and is left out here.
- **To make them from,** there are the names in the schema, and the palette's own: `--base`, `--main` and `--spark`, and `--paper` and `--second` if it has them, so write `var(--paper, var(--window))`. `--accent` is `--main` once it can be read, so take that for anything with a meaning, and `--main` for decoration.

## Text that can be read

This matters more than being true to the picture.

- **Contrast:** at least 4.5:1 for text, and 3:1 for hints. A palette sees to that, until a theme or an exact colour changes it. The tool measures it, also with a `theme.css`. It leaves out text that's over a picture or a gradient, so look at that yourself.
- **Size:** 13px for ordinary text and 11px for small, or more. A font that looks small needs bigger numbers. Check that nothing is cut off, and give the boxes that open more room with `box-width` if the letters are wide.
- **Pixel fonts:** their letters are only even at the size that they're drawn for, and at 2 or 3 times that. In between, `"smoothing": "none"` makes them ragged, which is what was wrong with 8-bit at first. Leave `smoothing` alone unless every size is one of those, and that on a screen that isn't Retina too. A font with thin or stepped strokes stays hard to read anyway: take another.
- **Only one weight in the font?** Then bold looks like the rest, so tell titles apart by their size. A font with many weights in one file has them all.

A font has to be free to pass on. For a theme in this repo, put its licence next to it.

## theme.css

Every rule in it wins over the app's own, however short. `[data-mode='dark'] .button` is for dark only. Colours are there as `var(--accent)`, and a file in the folder is `url("back.png")`. Nothing is loaded from the internet, `@import` does nothing, and fonts go in `theme.json`. A colour like `#ff2a6d` stays the same in every palette, so the tool says where there's one.

```css
.main { background: url("grid.png"); }
.button.main-one { box-shadow: 0 0 12px var(--accent); }
```

| Class | What it is |
|---|---|
| `.window` | all of it. In it `.top`, `.side` (the list), `.main` (the page) and `.changes` (Undo, Redo, "Load previous save" and Save, at the top of the page) |
| `.item`, `.item.on` | a line in the list, and the one that's picked. In it `.title`, `.words`, `.picture`, `.sign` |
| `.button`, and with it `.main-one`, `.danger`, `.small`, `.plain`, `.on` | buttons |
| `.segments`, with `button.on` | a choice in one row. The pages at the top are `.segments.tabs` |
| `.field-text`, `input[type='range']` | fields and sliders |
| `.sheet` | the editor, which fills the page. In it `.column`, `.stage` (the picture), `.section`, `.field`, `.swatch` |
| `.popover` | any box that opens, such as the list of unsaved changes |
| `.choices`, `.choice`, `.choice.on` | a list of keycodes |
| `.block`, `.rows`, `.note` | a part of a page, its lines, and less important text |
| `.log`, `.line` | the logs on the Metrics page. A line has to stay 22px high |
| `.model`, `.boards`, `.board-bar` | the keyboard in 3D, the pedals, and the bar over them. The pictures themselves stay as they are |

`app/ui/src/style.css` has the rest. The tool says if a class isn't there.

- **Change how things look, not where they are:** colours, borders, shadows, backgrounds. Don't hide or move anything, or change `display`, `position` or a height.
- **Backgrounds stay in the background** (the user, 2026-12-27): only very subtle patterns, in colours close to what they're on. Mix them from it, such as `color-mix(in srgb, var(--main) 15%, var(--window))`, and keep every part under about 1.5:1 against it, in light and in dark. Full `--main` or `--spark` is for small things that mean something, such as what's picked. If a pattern is what you see first in the pictures, it's too strong.
- **A picture as a background** can follow the palette too: make it only see-through or not, use it as a `mask`, and give what's behind it a colour. `thinking-machines` does it, with pictures that a script draws. Look at it in light and in dark, as what glows in one can look like a stain in the other. Use only pictures that are free to pass on.
- **Leave the top bar plain:** no lights or patterns behind the app's name and the pages.
- **Don't animate much.** The window can be open all day.

## Trying one of the app's before the next build

A theme that was made in this repo's `themes/` isn't in the installed app until it's built again. To try it before that, **copy it into your own themes folder, and delete the copy when you're done.** An LLM that made one there does the copying as its last step, and says how to delete it.

1. **Copy it,** with the same folder name:

   ```sh
   cp -R themes/neon-night ~/Library/Application\ Support/arc-host/themes/
   ```

   If there's one with that name already, look at what it is first: it may be somebody's own.
2. **Pick it** in Arc Host, on the Settings page. It's there without a restart.
3. **Change it in one place.** While the copy is there, it wins over the one in the repo, in the app and also in `tools/theme.mjs`, unless that's given a path: `tools/theme.mjs look themes/neon-night`. So change the one in the repo, and copy its files over again.
4. **Delete the copy** once it's been judged, and before the build that has the theme. Otherwise the app goes on using the old copy:

   ```sh
   rm -r ~/Library/Application\ Support/arc-host/themes/neon-night
   ```

   Pick another theme first if the installed app doesn't have this one yet.

## Giving it away

Zip the folder. Who gets it puts it in their own themes folder. A palette is one file, for the `palettes` folder. A theme with `from` needs that other theme there too, unless it's one of the app's.

To have it come with the app, move the folder to `themes/`, set `$schema` to `../theme.schema.json`, and run `tools/theme.mjs look` again: `npm test` in `app/ui` fails if something's wrong with one of the app's. It's in the next build.

## How it works

| | |
|---|---|
| `app/ui/src/theme/format.ts` | what a theme is, and what can be wrong with one or with a palette. The app, the tests and the tool all use it |
| `app/ui/src/theme/palette.ts` | what a palette is, and how every other colour is worked out from it |
| `app/ui/src/theme/wear.ts` | finds the app's themes and palettes, and puts one of each on the page. The names become CSS variables |
| `app/ui/src/board/board.css` | the picture of the boards, with colours and a font of its own. `wear.ts` puts a theme's rules in a scope that ends at it (a WebKit from before 2024 has no scopes, so there a rule could still reach it) |
| `app/ui/src/style.css` | the app's own rules, in a CSS layer (`app.css`), which is why a theme's always win. What isn't set is worked out in its `:root` |
| `app/src/themes.rs` | reads the user's folders, and saves a palette. The page asks once a second whether something has changed, only while one of them is on or the Settings page is open |
| `tools/theme.mjs`, `tools/theme-look.js` | the tool, and what it does in the page |

A new name goes in `:root` in `style.css` and in the schema. A test compares the two. Which palette goes with which theme is in the app's settings, under `palettes`: `theme:8-bit/amber`, `app:keyboard` or `yours:mine`.

Three colours are what's needed because the keyboard has three, so its own are a palette like any other. A test takes 600 palettes of random colours and checks that everything can be read in each.
