# Design system: Ink

Writer Aid takes its structure from **Material Design 3** (color roles, type scale, shape, state
layers, touch targets, motion, window classes) and dresses it in a custom theme, **Ink**: royal
fountain-pen ink on cool paper, a viridian second ink, a book face for prose. Deliberately not
cream-and-terracotta, not purple gradients, no emoji icons.

Specimen: run `python3 -m http.server 8000` at the repository root and open
`http://localhost:8000/design/specimen.html` (browsers block the external icon sprite on `file://`).

## Files

| Path | Role |
|---|---|
| `design/theme.toml` | Seed, palette overrides, status colors, every non-color token |
| `xtask/src/tokens.rs` | `cargo xtask tokens [--check]` writes `crates/ui/style/tokens.css` (generated) |
| `crates/ui/style/main.css` | Imports in cascade order: tokens, fonts, type, base, layout, components, navigation, inputs, containers, overlays, indicators, writing |
| `crates/ui/assets/` | `fonts/` (4 woff2 + OFL licenses) and `icons.svg` |
| `design/assets.sh` | Rebuilds fonts and sprite from pinned upstream revisions |
| `design/specimen.*`, `phone.html` | Every component in light and dark, plus 412 px phone screens |

Serve `style/` and `assets/` side by side (fonts load from `../assets/fonts/`), e.g. Trunk
`copy-dir` for both folders and `<link rel="stylesheet" href="style/main.css">`.

## Material 3 base vs Ink

| Topic | M3 baseline | Ink |
|---|---|---|
| Color | Dynamic color, tonal-spot variant | Seed `#2F50A8`; primary chroma 48 (not 36); neutrals hue 250, chroma 4/8 (cool paper); slate secondary; viridian tertiary instead of mauve |
| Type | Roboto, 15 roles | Same sizes and line heights; Literata for display, headline, title-large, prose; Atkinson Hyperlegible Next elsewhere; weights and tracking retuned |
| Shape | 4 / 8 / 12 / 16 / 28 px | 4 / 6 / 10 / 14 / 22 px; buttons and segments 10 px, not pills; nav indicators stay pills |
| Elevation | Neutral shadows | Ink-tinted shadows in light; tonal surfaces carry depth in dark |
| Motion | M3 easing, durations | Same curves, nothing over 400 ms, no overshoot |
| State layers | 8 / 10 / 10 / 16 % | Unchanged |
| Density | 48 dp targets | Unchanged on touch; `pointer: fine` gets 36 px controls and 40 px rows |
| Badges | Error red | Ink; red only for real errors |
| Added | | Status pies, thumb bar, sync chip, progress ring, prose, TK mark |

## Palette

Three seeds were tried with the same overrides. M3 fixes each role's tone, so contrast is equal for
all (white on primary 6.5:1, primary on paper 6.2:1); the choice was mood and how the hue holds up.

| Seed | Primary | Verdict |
|---|---|---|
| Blue-black `#2A4A86`, hue 267, chroma 38 | `#435d95` | Calm but dusty; reads as slate on a phone in daylight |
| Azure `#1F3B5C`, hue 257, chroma 48 | `#1560a5` | Crisp but generic: system-link, ballpoint blue |
| **Royal ink `#2F50A8`**, hue 273, chroma 48 | `#3f5aa9` | **Chosen**: reads as ink, stays blue in 1 px rings, never violet |

Also rejected: stock tonal-spot (dull `#405f90` with a mauve tertiary) and hue 280 (`#4153c4`, violet).

| Role | Light | Dark | Used for |
|---|---|---|---|
| primary | `#3f5aa9` | `#b4c5ff` | Filled buttons, links, focus ring, selection tint |
| primary-container | `#dbe1ff` | `#244290` | FAB |
| secondary-container | `#d9e3f4` | `#3e4755` | Selected nav item, row, chip, segment |
| tertiary / container | `#386663` / `#bbece8` | `#a0d0cb` / `#1f4e4b` | Viridian accents, avatars |
| surface | `#f9f9fc` | `#121316` | App background |
| surface-container-lowest | `#ffffff` | `#0c0e11` | The page under the editor |
| surface-container-low | `#f3f3f7` | `#1a1c1e` | Binder and inspector panes |
| on-surface | `#1a1c1e` | `#e2e2e5` | Text |
| outline-variant | `#c2c7cf` | `#42474e` | Hairlines between panes |
| error | `#ba1a1a` | `#ffb4ab` | Errors, sync conflicts |

Status colors `--wa-color-*` (Okabe-Ito hues, light / dark): idea `#b07900` / `#ffcc7e`, draft
`#007fb1` / `#83cfff`, revised `#8f4570` / `#e790bf`, final `#005e43` / `#2eb285`; Fix marks
`--wa-color-mark-fix` `#004a76` / `#53a4e7` (deep blue, far from Cut's error red).

## Type

| Face | Use | Axes kept | Weight |
|---|---|---|---|
| Literata, roman and italic | Prose, display, headline, title-large | opsz 7-72, wght 300-700 | 131 + 134 KB |
| Atkinson Hyperlegible Next | Interface | wght 200-800 | 38 KB |
| Atkinson Hyperlegible Mono | TK marks, code | wght 200-800 | 20 KB |

322 KB in all, subset to Basic Latin, Latin-1, Latin Extended-A, General Punctuation, € ™ −; the
narrow no-break space (U+202F, French « ») reuses the thin-space glyph. Prose: 19 px desktop, 18 px
phone, line height 1.65, measure 34 em, weight 400 light and 370 dark. In CSS use
`font: var(--wa-type-<role>)` with `--md-sys-typescale-<role>-tracking`, or `.wa-type-<role>`.

## Shape, space, motion

Corners `--md-sys-shape-corner-{none, extra-small, small, medium, large, extra-large, full}`; space
`--wa-space-1…8` (4, 8, 12, 16, 24, 32, 48, 64 px); elevation `--md-sys-elevation-level0…5`;
`--md-sys-motion-easing-*` and `-duration-*`; sizes `--wa-size-*` (target, control, row, rail,
navbar, topbar, panes, thumbbar); state `--md-sys-state-*`.

## Components

Classes are `wa-<block>`, `wa-<block>--<modifier>`, `wa-<block>__<part>`; state follows ARIA
(`aria-pressed`, `aria-selected`, `aria-current="page"`, `aria-expanded`, `:disabled`).

- Buttons `wa-btn--filled|tonal|outlined|text`, icon buttons `wa-icon-btn(--filled|tonal|outlined)`,
  FAB `wa-fab(--extended, --ink)`, segmented `wa-segmented > wa-segmented__btn`.
- Top app bar `wa-topbar`, navigation bar `wa-navbar`, rail `wa-rail`, tabs `wa-tabs`.
- Text field `wa-field > wa-field__box > input.wa-field__input[placeholder=" "] + .wa-field__label`
  (set `--wa-field-bg` on containers); switch `input.wa-switch[role=switch]`; `wa-chip--assist|filter`.
- `wa-list(--inset) > wa-list-item` (`--wa-depth` indents the binder), `wa-card`, `wa-avatar`,
  `wa-empty`, `<dialog class="wa-dialog">`, `wa-sheet` + `wa-scrim`, `wa-menu`, `wa-snackbar`.
- `wa-badge(--count, --error)`, `wa-status--idea|draft|revised|final`, `wa-status-tag`,
  `wa-progress` (`--wa-progress: 0…1`), `wa-sync--synced|syncing|offline|problem`.
- Writing: `wa-thumbbar`, `wa-prose(--indented)`, `wa-tk`.
- Icons: `<svg class="wa-icon" aria-hidden="true"><use href="assets/icons.svg#i-search"/></svg>`.

Shell `wa-app` with parts `__rail`, `__list`, `__main`, `__inspector`, `__nav`, `__fab` (panes are
`wa-pane` + `wa-pane__body`) and modifiers `--detail`, `--inspector`, `--focus`, `--keyboard`.
Compact < 600 px: one pane and the navigation bar. Medium 600-1023 px: rail, list and detail.
Expanded ≥ 1024 px: rail, binder, editor, and the inspector when asked. Safe areas use `env()`.
While the Android keyboard is open the app sets `--wa-keyboard-inset` and `wa-app--keyboard`:
the navigation bar and FAB step aside and the thumb bar rides on the keyboard.

## Icons

50 Material Symbols Rounded, weight 400, fill 0, 24 px grid, as `<symbol id="i-NAME">`: menu_book
bookmark article segment person location_on auto_stories sticky_note_2 inbox dashboard_customize
search add edit delete restore_from_trash history sync sync_problem cloud_done cloud_off lock
lock_open settings more_vert arrow_back close check chevron_right expand_more format_italic
format_bold format_quote horizontal_rule undo redo link title visibility visibility_off dark_mode
light_mode text_fields edit_note ios_share folder add_link account_tree calendar_view_week
keyboard_hide format_list_bulleted. Add one by listing it in `design/assets.sh`, then
`design/assets.sh icons`.

## Changing the theme

1. Edit `design/theme.toml`: the seed, `[color.palette]` hue and chroma, `[color.extended]`, `[tokens]`.
2. Run `cargo xtask tokens`. It refuses a text pair under 4.5:1 or a status color under 3:1.
3. Check the specimen in both themes. `cargo xtask tokens --check` fails while the CSS is stale.

Fonts and icons: `design/assets.sh [fonts|icons]` (needs curl, Python fonttools and brotli).

## Accessibility

- Text pairs reach at least 5.5:1 in both modes (on-surface 16.3:1 light, 14.4:1 dark); outlines 4.3:1.
- Status is triple-coded: hue, a clockwise fill (ring, half, three quarters, full) and a letter
  (I, D, R, F). Under simulated protanopia, deuteranopia and tritanopia (Machado 2009) the four
  stay at least ΔE2000 12.6 apart; each reaches 3:1 against the surface.
- 48 px touch targets, a 2 px ink focus ring with offset, `prefers-reduced-motion` stops motion,
  `forced-colors` keeps focus visible, type in rem follows the system text size.
- Atkinson Hyperlegible was drawn for low-vision readers; Literata for long reading on screens.

## Licenses

Literata, Atkinson Hyperlegible Next and Mono: SIL OFL 1.1, license beside each font; no Reserved
Font Names, so the subsets keep their names. Material Symbols: Apache-2.0. Sources pinned in
`design/assets.sh`.
