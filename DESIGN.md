---
name: Bridge Hero
description: A desktop chart downloader and library manager for rhythm-game players, lit like a venue marquee.
colors:
  night-street-ink: "#17181f"
  night-street-panel: "#111218"
  night-street-well: "#0b0c10"
  bone: "#ebe6da"
  bulb-amber: "#ffb12b"
  bulb-amber-ink: "#1d1304"
  marquee-red: "#d42a37"
  warning-orange: "#ff8a3d"
  error-red: "#ff5a5f"
  matinee-paper: "#f4f4f1"
  matinee-panel: "#e9e9e4"
  matinee-well: "#d9d9d2"
  matinee-ink: "#17181f"
  matinee-amber: "#c07a00"
  matinee-red: "#c8202f"
  matinee-error: "#c92a32"
typography:
  marquee-lg:
    fontFamily: "League Gothic, Barlow Condensed, Arial Narrow, sans-serif"
    fontSize: "2.5rem"
    fontWeight: 400
    lineHeight: 1
    letterSpacing: "0.045em"
  marquee-md:
    fontFamily: "League Gothic, Barlow Condensed, Arial Narrow, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 400
    lineHeight: 1
    letterSpacing: "0.045em"
  marquee-sm:
    fontFamily: "League Gothic, Barlow Condensed, Arial Narrow, sans-serif"
    fontSize: "1.0625rem"
    fontWeight: 400
    lineHeight: 1
    letterSpacing: "0.06em"
  title:
    fontFamily: "Barlow, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 600
    letterSpacing: "0.02em"
  body:
    fontFamily: "Barlow, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 400
  label:
    fontFamily: "Barlow, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 600
    letterSpacing: "0.02em"
  figure-label:
    fontFamily: "Barlow, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "0.6875rem"
    fontWeight: 600
    letterSpacing: "0.04em"
  mono:
    fontFamily: "Cascadia Mono, Consolas, ui-monospace, monospace"
rounded:
  field: "0.25rem"
  box: "0.375rem"
  pill: "999px"
spacing:
  xs: "0.25rem"
  sm: "0.5rem"
  md: "0.75rem"
  lg: "1rem"
  xl: "1.5rem"
components:
  marquee-plate:
    backgroundColor: "{colors.bone}"
    textColor: "{colors.night-street-ink}"
    rounded: "{rounded.box}"
    padding: "0.35rem 1rem"
    height: "3.25rem"
  marquee-plate-compact:
    backgroundColor: "{colors.bone}"
    textColor: "{colors.night-street-ink}"
    rounded: "{rounded.box}"
    padding: "0.25rem 1rem"
    height: "2.5rem"
  button-primary:
    backgroundColor: "{colors.bulb-amber}"
    textColor: "{colors.bulb-amber-ink}"
    rounded: "{rounded.field}"
    height: "2rem"
  segment-active:
    backgroundColor: "{colors.bone}"
    textColor: "{colors.night-street-ink}"
    rounded: "{rounded.field}"
    height: "2rem"
  panel:
    backgroundColor: "{colors.night-street-panel}"
    textColor: "{colors.bone}"
    rounded: "{rounded.box}"
  titlebar:
    backgroundColor: "{colors.night-street-panel}"
    textColor: "{colors.bone}"
    height: "40px"
  tab-link:
    typography: "{typography.title}"
    padding: "0 0.85rem"
  input-field:
    rounded: "{rounded.field}"
    height: "2rem"
---

# Design System: Bridge Hero

## Overview

**Creative North Star: "The Venue Marquee"**

Every screen of Bridge Hero is a night street outside a concert venue. The ground is blue-black ink in three close steps; text is bone. Above the content of each tab hangs one backlit letterboard plate, the marquee, carrying that screen's single headline: what is showing, how much of it there is, and how far along the work is. Slotted black condensed capitals sit on thin letter-track ribs, and a row of bulbs under the plate counts progress. Everything below the plate is ordinary, familiar desktop controls on the theme's tokens: dense tables, segmented filters, small buttons, one amber primary action.

The system is dense and operational. Players come to search, queue in bulk and tidy a library, so the surface stays quiet and tabular, and the marquee is the only theatrical element. Bulb amber is the one action and selection colour. State is carried by bulb shape as well as colour, so a missing song reads as missing in any theme and to anyone who cannot separate amber from red.

The marquee is built from theme tokens, never from fixed colours: plate = the theme's text colour, letters = its ground colour. In the dark default it is a bone plate with ink letters; in the light theme it reverses to an ink plate with paper letters. The app also ships Bridge's legacy daisyUI themes (dark, business, dim, night, sunset, synthwave, aqua, emerald, lemonade, nord, valentine, winter, aren, froogs) and accepts user custom theme JSON. Every component must follow those themes through tokens; the hex values in the frontmatter describe the two house themes, Marquee (default, dark) and Matinee (light), not constants to paste into components.

**Key Characteristics:**
- One reversed marquee plate per screen, at the top of every tab except Browse, where it is the compact status strip at the bottom.
- Marquee letters in League Gothic at three locked sizes; all other UI text in Barlow with tabular numerals.
- Bulb amber is the action and selection colour; red letters on the plate signal trouble.
- State is shape and colour together: lit, owned, half, hollow, struck.
- Flat tonal panels with 1px hairlines; the plate is the only lifted object.
- Everything themed through daisyUI tokens so every legacy and custom theme keeps working.

## Colors

A night-street palette: blue-black ink grounds, warm bone text, one amber bulb colour, and a marquee red kept for trouble. Matinee is the same venue in daylight.

### Primary
- **Bulb Amber** (`bulb-amber`; Matinee: `matinee-amber`): the action and selection colour. Primary buttons, lit bulbs, the active tab underline, selected game tiles (an inset 1.5px amber ring over a 9% amber wash), checked checkboxes, the owned-share bar, the focus ring, the text caret and the selection tint (45% amber). Text on amber is `bulb-amber-ink` in both house themes.

### Secondary
- **Marquee Red** (`marquee-red`; Matinee: `matinee-red`): the theme's secondary colour, used as red letters on the marquee plate for trouble (missing counts, failed counts, failed states). Not a button or decoration colour.

### Neutral
- **Night Street Ink** (`night-street-ink`; Matinee: `matinee-paper`): the page ground (base-100) and the marquee letter colour.
- **Night Street Panel** (`night-street-panel`; Matinee: `matinee-panel`): panels, the title bar, sticky table headers and the download bar (base-200).
- **Night Street Well** (`night-street-well`; Matinee: `matinee-well`): the deepest step (base-300), used for sticky group rows in tables and icon fallbacks.
- **Bone** (`bone`; Matinee: `matinee-ink`): text (base-content) and the marquee plate. Secondary text is bone at 62% (`muted`); section titles 70%; table headers 65%; hairlines 7 to 8%; row hover 5%; unlit bulbs and empty tracks 12 to 14%.

### Status
- **Error Red** (`error-red`; Matinee: `matinee-error`): error text, struck bulbs, errored bulbs in the progress row, low-free-space warnings.
- **Warning Orange** (`warning-orange`): the outlined "Check" badge on low-confidence matches and the update-check warning glyph.

### Named Rules
**The Token Reversal Rule.** The marquee plate is `base-content` and its letters are `base-100`, always through tokens, so it reverses correctly in every built-in, legacy and custom theme. Never give the plate a fixed colour.

**The One Bulb Colour Rule.** Amber (the theme's primary) is the only colour for action, selection and progress. A screen has one filled primary button for its main action; everything else is default, ghost or segmented.

**The Red Letters Rule.** Red belongs to trouble: red letters on the plate, error text, struck bulbs. Never decorate with it.

## Typography

**Display Font:** League Gothic (with Barlow Condensed, Arial Narrow)
**Body Font:** Barlow (with Segoe UI Variable Text, Segoe UI, system-ui)
**Label/Mono Font:** Cascadia Mono (with Consolas), for paths and technical values

**Character:** League Gothic is the letterboard: tall, condensed, uppercase capitals that only ever appear on the plate (plus the wordmark's "HERO" and icon-fallback initials). Barlow is a plain, slightly condensed grotesque that keeps dense tables readable. Both faces are self-hosted because the app runs offline in a webview.

### Hierarchy
- **Marquee Large** (400, 2.5rem, line-height 1, 0.045em, uppercase): the screen's headline on the plate.
- **Marquee Medium** (400, 1.5rem, line-height 1, 0.045em): the right-side figures on the plate (counts, sizes).
- **Marquee Small** (400, 1.0625rem, line-height 1, 0.06em): the compact Browse status strip.
- **Title** (600, 0.8125rem, 0.02em, 70% bone): section titles above groups; title-bar tabs use the same size at 0.01em.
- **Body** (400, 0.875rem): table cells, descriptions, toolbar counts. Secondary lines at 0.75rem in muted bone.
- **Label** (600, 0.75rem, 0.02em, 65% bone): sticky data-table headers.
- **Figure Label** (600, 0.6875rem, 0.04em, 70% opacity): the lowercase caption under each marquee figure ("charts found", "missing").

### Named Rules
**The Three Heights Rule.** Marquee letters come in exactly three fixed sizes (lg, md, sm). Never fluid, never a fourth size, never League Gothic off the plate except the wordmark and icon initials.

**The Counting Rule.** Numbers in tables, badges, counts, sizes and progress use tabular numerals so columns line up.

## Layout

Every tab sits in one page frame: a vertical stack with 0.75rem gaps and 0.75rem 1rem padding (no bottom padding), filling the window under a 40px title bar. The order is fixed: marquee plate and bulb row, a single toolbar row of filters and actions (wrapping when narrow), then a panel that takes the remaining height and scrolls internally. Spacing steps are 0.25rem, 0.5rem (the dominant gap), 0.75rem, 1rem and 1.5rem (between marquee title and figures).

Card grids (Setlists games) auto-fill columns at a 19rem minimum with 0.5rem gaps, grouped under section titles. Tables are dense (`table-sm`) with sticky headers; group rows stick below the header.

Narrow windows (minimum 940px): Browse drops its genre and year columns at 1100px before it would scroll sideways; Setlists' review replaces the game picker instead of sitting beside it ("Change games" returns), while the marquee keeps the selection's name and counts. The app supports zoom from 0.3x to 3x, so layouts use rem and flex, not fixed pixel heights for content.

## Elevation & Depth

Flat and tonal. Depth comes from the three ground steps (base-100, 200, 300) and 1px hairlines at 7 to 8% bone; the theme's daisyUI depth and noise are both 0. The marquee plate is the single lifted object on a screen: a soft drop and a 1px inner highlight, with a radial backlight brightest at the middle.

### Shadow Vocabulary
- **Marquee lift** (`box-shadow: 0 1px 0 color-mix(in oklab, var(--marquee-ink) 30%, transparent) inset, 0 6px 18px -8px rgb(0 0 0 / 0.45)`): the plate only.
- **Selection ring** (`box-shadow: inset 0 0 0 1.5px var(--color-primary)`): a picked game tile; an inset ring, not a lift.

### Named Rules
**The One Lit Object Rule.** Only the marquee casts a shadow and carries a backlight. Panels, cards and tables stay flat; selection is shown with an inset amber ring and wash, not elevation.

## Shapes

Gently squared. Fields, buttons and segmented selectors use a small 4px radius (`field`); panels, the marquee and tiles use 6px (`box`). Round forms are reserved for bulbs (6px row bulbs, 12px state glyphs), the scrollbar thumb and the owned-share track ends (2px). The plate's letter-track ribs are a repeating 1px line every 0.5rem at 9% of the letter colour.

## Components

### Buttons
- **Shape:** small radius (0.25rem); small (2rem) in toolbars, extra-small (1.5rem) inside rows; default size only for the screen's main commit action.
- **Primary:** amber with dark amber-ink text, a leading Bootstrap icon and a verb plus count ("Download 82 charts", "Find charts"). One per screen.
- **Ghost / Default:** secondary actions ("Clear", "Change games", "Open folder", "Search in Browse") are ghost; neutral actions like "Cancel" use the default button.
- **Disabled:** daisyUI's disabled treatment; a blocked primary explains why in its title.
- **Focus:** a 2px amber outline at 2px offset on every focusable element; inside daisyUI inputs and selects the wrapper draws the ring, not the inner field.

### Segmented Controls
- **Style:** daisyUI `join` of small buttons. The chosen segment reverses like the marquee (bone fill, ink text, no border).
- **Empty:** a segment with nothing to show is transparent and steps back to 45% opacity.
- **Content:** status filters carry their bulb glyph, label and a 60%-opacity tabular count.

### Cards / Containers
- **Corner Style:** 6px.
- **Background:** base-200 with a 1px hairline at 7% bone.
- **Shadow Strategy:** none (see Elevation).
- **Selected:** inset 1.5px amber ring over a 9% amber wash; a lit bulb replaces the hollow one.
- **Internal Padding:** 0.625rem in game tiles; 0.75rem to 1rem in bars inside panels.

### Inputs / Fields
- **Style:** daisyUI small inputs and selects on the theme tokens, 4px radius, with a leading search icon at 60% opacity.
- **Focus:** the amber focus ring on the wrapper; amber caret.

### Navigation
- **Title bar:** 40px, base-200, hairline bottom border, fully draggable. Wordmark left (the Bridge single-stroke "bridge" SVG in bone plus "HERO" in League Gothic, amber mixed 78% with the text colour so it keeps contrast on light grounds), tabs, a live download count with a lit bulb, then 46px window buttons.
- **Tabs:** Barlow 0.8125rem/600 at 62% bone; hover and active go to full bone; the active tab gets a 2px amber underline that scales in (180ms, ease-out-expo).
- **Window buttons:** 9% bone wash on hover; close turns to the platform close red (`#c42b1c`) with white glyph, the one fixed colour in the system.

### Marquee (signature)
The backlit letterboard. A bone plate (theme text colour) with ink letters (theme ground colour), 3.25rem tall (2.5rem compact), letter-track ribs, a radial backlight and the marquee lift. The title sits left in Marquee Large; figures sit right as a Marquee Medium number over a Figure Label caption, red when the figure is trouble. When the title changes each letter drops into its slot (220ms, 14ms stagger per letter).

Under the plate runs a row of 56 bulbs (6px, 2px apart). Idle, they rest as unlit sockets (the compact strip hides them). With a known total they light left to right in amber, with errors counted in error red from the end of the lit run; with an unknown total they chase in thirds (900ms stepped). The row is a `progressbar` with a label. Letter drops and the chase stop under reduced motion.

### Bulb State Glyphs (signature)
12px circles where shape carries the state and colour reinforces it: **lit** (filled amber) = official match, done or picked; **on** (filled, 58% bone) = plain presence in dense columns such as has art, has lyrics or a chart feature, so amber keeps meaning found, done or active; **owned** (amber dot in an amber socket ring) = already in the library; **half** (left half filled, amber ring) = fallback or in progress; **hollow** (55% bone ring) = missing or unpicked; **struck** (error-red ring with a diagonal bar) = error. Every glyph in a table carries an accessible label.

### Data Tables
Dense daisyUI tables with sticky base-200 headers in the Label style, a 5% bone hover wash, a 12% amber wash for selected rows, and tabular numerals. Sticky group rows sit on base-300 with a muted count. Deselected review rows step back.

## Do's and Don'ts

### Do:
- **Do** style every component through daisyUI theme tokens (`base-100/200/300`, `base-content`, `primary`, `secondary`, `error`, `warning`) and `color-mix` of them, so the legacy themes and custom theme JSON keep working.
- **Do** give every tab one marquee plate with its headline and figures, at the top (Browse: the compact strip at the bottom).
- **Do** use only the three marquee sizes: 2.5rem, 1.5rem, 1.0625rem.
- **Do** pair every state colour with a bulb shape (lit, owned, half, hollow, struck).
- **Do** keep one amber primary button per screen, labelled with a verb and a count.
- **Do** use tabular numerals for every count, size and column of numbers.
- **Do** respect `prefers-reduced-motion` for letter drops and bulb chases.

### Don't:
- **Don't** put a second plate, or any other reversed or backlit strip, on a screen.
- **Don't** give the marquee fixed colours; plate = `base-content`, letters = `base-100`.
- **Don't** set League Gothic at fluid or in-between sizes, or use it for body, buttons or labels.
- **Don't** signal state with colour alone, and don't use red for anything but trouble.
- **Don't** add shadows or elevation to panels, cards or tables; selection is an inset amber ring.
- **Don't** hard-code hex colours in components (the platform close-button red is the only exception).
