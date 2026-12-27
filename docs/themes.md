# Themes

How to give Arc Host another look, for people and for LLMs. A theme is a folder, as a Winamp skin was: the layout stays, and everything that's drawn can change. It needs no code and no build.

**To have an LLM make one,** open it in this repo, give it a picture or some words, and say: "Read docs/themes.md and make a theme that looks like this". Pick the theme in Arc Host, on the Settings page, and watch it change as the LLM works.

| In the folder | |
|---|---|
| `theme.json` | its name, colours, fonts and shapes. The only one that's needed |
| `theme.css` | style rules, for what no name covers: pictures, gradients, glows |
| fonts, pictures | `ttf`, `otf`, `woff2`, `png`, `jpg`, `gif`, `webp`, `svg`, up to 8 MB each. Next to the other files, not in folders of their own |

Your own themes are in `~/Library/Application Support/arc-host/themes` ("Show the folder" on the Settings page). The app's are in `themes/`, and are the examples: `system` is plain, `8-bit` has a font, a pixel board and a `theme.css`, and `keyboard-palette` starts from `8-bit` and only changes colours.

## Making one

1. **Make the folder:** `tools/theme.mjs new "Neon night"`, or with a theme to start from: `tools/theme.mjs new "Neon night" 8-bit`. It prints where it is. The app has it at once.
2. **Look at the picture first,** if there's one, and write down for yourself: the colour of the biggest area, of what lies on it, of the text and of the one or two things that stand out. Square or round? Thin lines or thick? Flat, raised or glowing? What kind of letters?
3. **Set the names** in `theme.json`: the backgrounds and text first, then `accent` and `selection`, then the shapes. Do light and dark. If the look only has one of them, make the other from the same colours, as the user can pick either.
4. **Look at it:** `tools/theme.mjs look neon-night`. In about 20 seconds it takes a picture of every page, light and dark, and lists the text that's hard to read or cut off. **Open the pictures.** At least `keyboard`, `editor` and `settings`, in both.
5. **Compare with what was asked for,** change it, and look again until it's right and the tool says `ok`.
6. **Only then `theme.css`,** for what's still missing.

`tools/theme.mjs check` only reads the files, which takes no time. On a screen that isn't Retina letters look different: `ARC_PAGE_SCALE=1 tools/theme.mjs look …`. `look` needs Rust, Node and Xcode's command line tools, and `check` only Node. Without them the app itself is enough: mistakes in your own themes are on the Settings page, under "Your own themes".

While there's a mistake that a theme can't be worn with, the app goes on with how it was before.

## theme.json

```json
{
  "$schema": "../theme.schema.json",
  "name": "Neon night",
  "from": "system",
  "board": { "pixels": false, "legend": 11 },
  "fonts": { "My Font": "MyFont.woff2" },
  "both": { "font": "'My Font', monospace", "radius": "2px" },
  "light": { "window": "#f4f0ff" },
  "dark": { "window": "#0d0221", "accent": "#ff2a6d" }
}
```

- **[`themes/theme.schema.json`](../themes/theme.schema.json) has every name,** with what it is and what it's made from if it's left out. Read it before setting any.
- **`from` takes over everything of another theme,** its fonts and `theme.css` too. What's set here wins. It can be left out if the names that are "Needed" are all set, for light and for dark.
- **`light` and `dark` win over `both`.**
- **Values are what CSS takes.** One can be made from others: `"line": "color-mix(in srgb, var(--accent) 40%, var(--window))"`.
- **`--keyboard-1` to `--keyboard-3`** are the keyboard's own colours, which change with it.
- **The boards' colours are worked out from the others.** Look before setting any. `cap` should stay dark, as the leds are seen on it.

## Text that can be read

This matters more than being true to the picture.

- **Contrast:** at least 4.5:1 for text, and 3:1 for hints. The tool measures it, also with a `theme.css`. It leaves out text that's over a picture or a gradient, so look at that yourself.
- **Size:** 13px for ordinary text and 11px for small, or more. A font that looks small needs bigger numbers. Check that nothing is cut off, and give the editor more room with `box-width` if the letters are wide.
- **Pixel fonts:** their letters are only even at the size that they're drawn for, and at 2 or 3 times that. In between, `"smoothing": "none"` makes them ragged, which is what was wrong with 8-bit at first. Leave `smoothing` alone unless every size is one of those, and that on a screen that isn't Retina too. A font with thin or stepped strokes stays hard to read anyway: take another.
- **Only one weight in the font?** Set `bold` to that weight. The browser makes up a bold otherwise, which smears.

A font has to be free to pass on. For a theme in this repo, put its licence next to it.

## theme.css

Every rule in it wins over the app's own, however short. `[data-mode='dark'] .button` is for dark only. Colours are there as `var(--accent)`, and a file in the folder is `url("back.png")`. Nothing is loaded from the internet, `@import` does nothing, and fonts go in `theme.json`.

```css
.top { background: linear-gradient(var(--sidebar), var(--window)); }
.main { background: url("grid.png"); }
.button.main-one { box-shadow: 0 0 12px var(--accent); }
```

| Class | What it is |
|---|---|
| `.window` | all of it. In it `.top`, `.side` (the list), `.main` (the page) and `.foot` |
| `.item`, `.item.on` | a line in the list, and the one that's picked. In it `.title`, `.words`, `.picture`, `.sign` |
| `.button`, and with it `.main-one`, `.danger`, `.small`, `.plain`, `.on` | buttons |
| `.segments`, with `button.on` | a choice in one row. The pages at the top are `.segments.tabs` |
| `.field-text`, `input[type='range']` | fields and sliders |
| `.popover` | the editor, and any box that opens. In it `.section`, `.field`, `.swatch` |
| `.choices`, `.choice`, `.choice.on` | the list of keycodes |
| `.block`, `.rows`, `.note` | a part of a page, its lines, and less important text |
| `.log`, `.line` | the Logs page. A line has to stay 22px high |
| `.boards`, `.board`, `.board-bar` | the keyboard and the pedals, each one, and the bar over it |
| `.part`, with `.lit`, `.changed`, `.open`, `.faint` | a key or the like on a board: its led is on, this layer changes it, it's open, it's the layer below's |

`app/ui/src/style.css` has the rest. The tool says if a class isn't there.

- **Change how things look, not where they are:** colours, borders, shadows, backgrounds. Don't hide or move anything, or change `display`, `position` or a height.
- **A shape on a board gets its colour from `--paint`,** not `fill`: `.shell { --paint: … }`. `--led` is what the keyboard shows, so leave that as it is.
- **Don't animate much.** The window can be open all day.

## Giving it away

Zip the folder. Who gets it puts it in their own themes folder. A theme with `from` needs that other theme there too, unless it's one of the app's.

To have it come with the app, move the folder to `themes/`, set `$schema` to `../theme.schema.json`, and run `tools/theme.mjs look` again: `npm test` in `app/ui` fails if something's wrong with one of the app's. It's in the next build.

## How it works

| | |
|---|---|
| `app/ui/src/theme/format.ts` | what a theme is, and what can be wrong with one. The app, the tests and the tool all use it |
| `app/ui/src/theme/wear.ts` | finds the app's themes and puts one on the page. The names become CSS variables |
| `app/ui/src/style.css` | the app's own rules, in a CSS layer (`app.css`), which is why a theme's always win. What isn't set is worked out in its `:root` |
| `app/src/themes.rs` | reads the user's folder. The page asks once a second whether something has changed, only while one of them is on or the Settings page is open |
| `tools/theme.mjs`, `tools/theme-look.js` | the tool, and what it does in the page |

A new name goes in `:root` in `style.css` and in the schema. A test compares the two.
