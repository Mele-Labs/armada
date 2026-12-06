# Themes

**What it is:** The colours Bridge is drawn in: Dark, Light, a catalogue of terminal colour schemes it ships, and the themes mods add.

---

**Kind:** Concept.

## What a theme is

> **Rule.** A theme is one `[data-theme="<id>"]` block that redefines semantic tokens, and nothing else.
> Why: a component reads a token, so a theme re-skins it with no rule of its own and no hex.

| Source | Id | Where the block lives | Loaded |
|---|---|---|---|
| Dark | `dark` | `packages/tokens/src/*.css`, the defaults | With the stylesheet |
| Light | `light` | `packages/tokens/src/light.css` | With the stylesheet |
| Catalogue | `catalogue:<slug>` | `packages/tokens/themes/css/<slug>.css` | When chosen |
| A mod | The mod's name | The mod's `theme.css` | When chosen, and only while the mod is enabled |

**The theme goes on `<html>`.** Every token file that aliases or mixes another declares on `:root, [data-theme]`, so an alias re-resolves on whichever element carries a theme.
A themed `<div>`, as a story draws one, is light all the way down.

**Bridge reads a `ThemeSource`** (`classic-final:packages/surfaces/settings/src/theme-source.tsx`): the mods, the catalogue and the active id, with `setActive`.
Settings, the Mods surface and the renderer's loader (`classic-final:apps/desktop/src/renderer/src/theme.tsx`) read the same source.
The mock runs on an in-memory one.
Bridge runs on `fleet-themes.ts`, which takes the mod list from `list_mods` and `mods.changed` and keeps the choice in Fleet's `theme` preference, so it is the same on every window and survives a relaunch.
A mod's CSS is not held: the loader asks for it when the theme is drawn and adopts the `css` that `validate_mod` returned.
`docs/concepts/mods.md` says what each answer of the list comes to.

## The preview strip

**Each theme in the Theme field is drawn with a strip of eight colours** after its name, and the closed field shows the chosen theme's.
They are the theme's ground (`--bg-base`), a surface (`--bg-raised`), its text (`--fg-default`), its accent and four status hues (`--status-completed-success`, `-completed-failed`, `-awaiting-review`, `-running`), read from the theme's own tokens.
`packages/tokens/themes/swatch.mjs` names the eight, and that is the one place that does.

| Theme | Where its strip comes from |
|---|---|
| Catalogue | `swatch` on its entry in `index.json`, written by `generate.mjs`, so the list is drawn without reading any theme's CSS |
| Dark, Light | `built-in.json`, written by `generate.mjs` from `tokens.json` and `light.css` |
| A mod | The `css` of `validate_mod`, over Dark's values for any token the sheet does not declare; the same strip, in neutral, until Fleet has checked it |

A value that is not a plain colour, such as a `var()`, is not painted: that token keeps Dark's. `generate.mjs --check` fails on a stale `index.json` or `built-in.json`.

## What the loader refuses

| Input | Result |
|---|---|
| CSS that is empty, does not parse, has a rule that is neither the theme's own `[data-theme="<id>"]` nor a bare `:root` or `[data-theme]`, or contains `@import` | Dark, and the source is told Dark |
| An id that is not offered, or a mod that is off, invalid or fails `validate_mod` | Dark |
| A catalogue file that cannot be read, or a source that throws | Dark |
| `?nomods` on the page, set by main for `--no-mods` | No mod's theme is loaded or listed; Dark, Light and the catalogue remain |

**The CSS is adopted as a constructable stylesheet, not written as a `<style>` element.** The window's CSP is `default-src 'self'`, which refuses an inline `<style>`; `adoptedStyleSheets` is CSSOM and leaves the policy as it is (`classic-final:docs/practices/bridge.md`, Security posture).

## The catalogue

**The schemes are Ghostty colour-scheme files**, the collection `mbadolato/iTerm2-Color-Schemes` publishes in its `ghostty/` directory.
`packages/tokens/themes/ghostty/` holds the ones Bridge ships, copied at commit `31756e77934045c66b28f59463ddb2870606d7ca`, and `popular.txt` names them.

```
node packages/tokens/themes/generate.mjs            # css/ and index.json from ghostty/ and popular.txt
node packages/tokens/themes/generate.mjs --check    # fails if they are stale or a theme is flagged
node packages/tokens/themes/generate.mjs --all <dir>   # every scheme in <dir> into more/, not checked in
```

`more/` is ignored by git and read by Bridge the same way as `css/`. `<dir>` is the `ghostty/` directory of a sparse checkout of the collection.

**A hand-made theme is a file in `packages/tokens/themes/house/<slug>.css`.** It opens with two comments, `title: <Title>` and `tone: dark` or `light`, and holds its own block, `[data-theme="catalogue:<slug>"]`.
`generate.mjs` copies it into `css/` as written and lists it in `index.json` with its strip, read over Dark's values for any token it leaves out, so it is offered and drawn as any scheme-derived theme is.
Dusk is one: a theme in the picker like the rest, and not a mod.

**Each theme is loaded when chosen.** `index.json` is read up front, one title and tone per theme; each theme's CSS is a file of its own and a chunk of its own in the build.

### The mapping

A scheme has 16 palette colours, a background and a foreground. Colours are mixed in OKLab; a colour that must read is moved along its own lightness, keeping hue and chroma.

| Bridge token | From |
|---|---|
| `--bg-base` | The background |
| `--bg-sunken`, `--bg-raised`, `--bg-overlay`, `--bg-hover`, `--border-*` | The background mixed toward the foreground; the sunken well toward black in a dark scheme, cards toward white in a light one |
| `--fg-default` | The foreground |
| `--fg-muted`, `--fg-subtle` | The foreground mixed toward the background, as far as 4.5:1 allows |
| `--accent` | The first of palette 12, 4, 6, 14, 5, 13 with colour in it that reads as text |
| `--status-completed-failed`, `-completed-success`, `-awaiting-review`, `-running`, `-rejected` | Palette 1, 2, 3, 4, 5 |
| `--status-escalated` | Palette 1 and 3, half and half |
| `--status-not-started`, `--status-killed` | The foreground mixed toward the background |
| `--operator` | The accent and palette 5, half and half |
| `--you` | Palette 3 and 2, seven parts to three, moved in lightness until `--fg-inverse` reads on it |
| `--tool-look`, `--tool-change`, `--tool-run` | Palette 6, 5, 3 |
| `--diff-*` | Palette 2 and 1 on a tint of the background |

**Dark or light is the background's luminance**, above 0.179, where black and white text tie. A light theme also takes Light's shadows and scrim; a dark one keeps the defaults.

### What is measured

| Pair | Floor |
|---|---|
| `--fg-default`, `--fg-muted`, `--fg-subtle`, `--accent` on each of five grounds | 4.5:1 |
| Each status hue as text on its own 12% tint, on each ground | 4.5:1 |
| Tool colours on the well and on hover | 4.5:1 |
| `--fg-inverse` on `--you` | 4.5:1 |
| A scheme's foreground on its own background | 3:1, under which the theme is flagged and not shipped |

A colour moved to pass is listed in its theme's header comment. A flagged theme fails `--check` and `classic-final:apps/desktop/src/main/themes.test.ts`.

## Where the schemes come from

**The collection is MIT licensed** and the copyright notice is `packages/tokens/themes/LICENSE-iTerm2-Color-Schemes`.
Its licence states that the licence for each theme belongs to that theme's author.
The collection's `CREDITS.md` names the author of each scheme and does not state a licence for each.

**The themes are listed on cmuxthemes.com**, which names no source and states no licence. Its theme pages print Ghostty configuration, and its names match the collection's.

| Theme | Author, from the collection's credits | Upstream licence |
|---|---|---|
| Catppuccin | The Catppuccin team | MIT |
| Gruvbox | morhetz | MIT/X11, per the project's README |
| Nord, Nord Light | The Nord project | MIT |
| Rosé Pine | The Rosé Pine project | MIT |
| Tokyo Night | folke | Apache-2.0 |
| Kanagawa | rebelot | MIT |
| Everforest | sainnhe; ported for iTerm2 by others | MIT |
| Material, Material Ocean | stoeffel; fr3fou after kaicataldo | MIT |
| Nightfox, Carbonfox, Dayfox | EdenEast | MIT |
| Solarized | Ethan Schoonover | MIT |
| GitHub | GitHub, ported by apcamargo | MIT |
| Ayu | alebcay; Mirage from the VS Code theme | MIT |
| Night Owl, Light Owl | sdras; ported by zasdaym and praveenpuglia | MIT |
| Oxocarbon | Nyoom Engineering | MIT |
| Horizon | jolaleye | MIT |
| One Half | sonph | MIT |
| Flexoki | kepano | MIT |

**Not shipped, for want of a licence found:** the Monokai schemes, Dracula+ and the Atom One schemes, whose ports state no licence of their own.
The rest of the collection is not in the repository; `generate.mjs --all` makes it on a machine that wants it.

## Open questions

- **[catalogue-scheme-licences]** Is a scheme's palette, colours read out of a file, covered by its author's licence at all?
  The collection's licence leaves each theme's to its author, and a scheme whose port states none is not shipped (Dracula+, Atom One).
  What decides it: whether a palette is covered by its author's licence at all, which would settle whether the ports that were left out may return on the licence of the theme they port.
