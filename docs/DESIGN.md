# Design

The desktop app and the browser pages share one look. This page says what it
is made of, so a new screen in either app can match the rest without copying
from a neighbour.

## Colour

The values live once, in [`design-tokens.json`](design-tokens.json). The
desktop reads them as `ui::theme::tokens`; the pages read them as custom
properties in the `:root` block of `console.css` and in the default theme of
`theme.js`. Tests on both sides fail if either app drifts from the file, so a
colour change is one edit to the JSON and one to each app.

| Token | Value | What it is for |
| --- | --- | --- |
| `amber` | `#ff9f1c` | Identity and intent: the logo, the current page or row, the one primary action on a screen, focus rings. |
| `teal` | `#2ec4b6` | Live data: values read out of the running game, the frame around the live picture, "server up". |
| `ink` | `#f7f3ec` | Body text. |
| `dim` | `#96a0b4` | Labels, hints, captions, shortcut keys. |
| `on-accent` | `#10141f` | Text on an amber fill. |
| `surface` | `#121726` | Panels, cards, menus. |
| `ground` | `#06090f` | The page behind the panels (web). |
| `rule` | `#24304a` | Hairlines and borders (web). |
| `success`, `warning`, `danger` | `#3ddc97`, `#ffc24d`, `#e55a5a` | Status messages and toasts only, never decoration. |

Two rules keep a screen readable:

- **One accent.** Amber is the only colour that means "this one" or "do
  this". A screen fills at most one control with it. Teal is not a second
  accent: it marks what the game is doing, not what the user can press.
- **Status colours stay in status.** Green, yellow and red are for messages
  about something that happened. A button is not green because it is good.

Other themes (Verdant and Cobalt on the desktop; Midnight, Game Boy, Ember and
Orchid on the web) swap these values but keep the roles. The default theme on
both is called Amber and uses the table above.

On the web, every page puts the stored theme on itself with `mountTheme()`
from `theme.js` (`/play` directly, the others through `page.js`), so the
palette picked on `/play` is the one every page wears. Page stylesheets take
their colours from the custom properties, never from fixed hex values;
`tests/page_shell.rs` and `tests/design_tokens.rs` check both.

## Type

| Role | Desktop | Web |
| --- | --- | --- |
| Display: the logo, titles, section labels | the built-in pixel font | Silkscreen |
| Body | the built-in pixel font | Inter |
| Data: frame rate, game codes, addresses | the built-in pixel font | IBM Plex Mono |

The desktop has one bitmap face, so its hierarchy comes from size, colour and
case. On the web, the pixel face is for short labels only; prose stays in Inter.

## Panels

A panel is a `surface` fill with a one-pixel border: `teal` on the desktop,
`rule` with 12 px corners on the web. The selected row of a list or menu is
filled `amber` with `on-accent` text. A shortcut key sits beside the action it
triggers, in `dim`, so the menus also teach the keyboard.
