---
name: Bridge Hero
description: A rhythm-game front end at desk scale for finding, downloading and keeping Clone Hero charts.
colors:
  headliner-stage: "#16121a"
  headliner-wing: "#100d13"
  headliner-pit: "#0a080c"
  headliner-warm-white: "#f3ede6"
  headliner-flame: "#ff7a1f"
  headliner-flame-ink: "#1e0b01"
  headliner-encore-red: "#e8343f"
  headliner-star-power: "#38c8ff"
  headliner-star-power-ink: "#02121c"
  headliner-amp-plum: "#2b2430"
  headliner-info: "#4a9bff"
  headliner-success: "#2ccb64"
  headliner-warning: "#ffcf3a"
  headliner-error: "#ff4a4a"
  soundcheck-stage: "#f5f1ec"
  soundcheck-wing: "#ebe5de"
  soundcheck-pit: "#ddd5cb"
  soundcheck-ink: "#1c161d"
  soundcheck-flame: "#c5460b"
  soundcheck-flame-ink: "#fff7f1"
  soundcheck-encore-red: "#c41f2b"
  soundcheck-star-power: "#0a7fb5"
  soundcheck-info: "#1f62c9"
  soundcheck-success: "#17853f"
  soundcheck-warning: "#9a6a00"
  soundcheck-error: "#c42a2a"
  fret-green: "#2ccb64"
  fret-red: "#ff4a4a"
  fret-yellow: "#ffcf3a"
  fret-blue: "#4a9bff"
  fret-orange: "#ff8a1f"
  window-close-red: "#c42b1c"
typography:
  display:
    fontFamily: "Metal Mania, Barlow Condensed, serif"
    fontSize: "2.375rem"
    fontWeight: 400
    lineHeight: 1
    letterSpacing: "0.01em"
  display-sm:
    fontFamily: "Metal Mania, Barlow Condensed, serif"
    fontSize: "1.625rem"
    fontWeight: 400
    lineHeight: 1
    letterSpacing: "0.01em"
  wordmark:
    fontFamily: "Metal Mania, Barlow Condensed, serif"
    fontSize: "1.3125rem"
    fontWeight: 400
    lineHeight: 1
    letterSpacing: "0.01em"
  figure:
    fontFamily: "Barlow Condensed, Barlow, Arial Narrow, sans-serif"
    fontSize: "1.5rem"
    fontWeight: 700
    lineHeight: 1
    letterSpacing: "0.01em"
  sticker:
    fontFamily: "Barlow Condensed, Barlow, Arial Narrow, sans-serif"
    fontSize: "1.1875rem"
    fontWeight: 800
    lineHeight: 1
    letterSpacing: "0.01em"
  headline:
    fontFamily: "Barlow Condensed, Barlow, Arial Narrow, sans-serif"
    fontSize: "1.25rem"
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: "0.05em"
  song-title:
    fontFamily: "Barlow Condensed, Barlow, Arial Narrow, sans-serif"
    fontSize: "1.0625rem"
    fontWeight: 700
    lineHeight: 1.15
    letterSpacing: "0.01em"
  tab:
    fontFamily: "Barlow Condensed, Barlow, Arial Narrow, sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 700
    lineHeight: 1
    letterSpacing: "0.06em"
  section-title:
    fontFamily: "Barlow Condensed, Barlow, Arial Narrow, sans-serif"
    fontSize: "0.875rem"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "0.06em"
  column-head:
    fontFamily: "Barlow Condensed, Barlow, Arial Narrow, sans-serif"
    fontSize: "0.8125rem"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "0.06em"
  label:
    fontFamily: "Barlow Condensed, Barlow, Arial Narrow, sans-serif"
    fontSize: "0.75rem"
    fontWeight: 600
    lineHeight: 1
    letterSpacing: "0.07em"
  body:
    fontFamily: "Barlow, Segoe UI Variable Text, Segoe UI, system-ui, sans-serif"
    fontSize: "0.9375rem"
    fontWeight: 400
    lineHeight: 1.55
  mono:
    fontFamily: "Cascadia Mono, Consolas, ui-monospace, monospace"
    fontSize: "0.8125rem"
    fontWeight: 400
rounded:
  row: "6px"
  field: "6px"
  box: "10px"
  tile: "12px"
  pill: "999px"
spacing:
  page-x: "16px"
  page-y: "12px"
  stack: "12px"
  bar-x: "12px"
  figure-gap: "24px"
components:
  button-primary:
    backgroundColor: "{colors.headliner-flame}"
    textColor: "{colors.headliner-flame-ink}"
    typography: "{typography.tab}"
    rounded: "{rounded.field}"
  button-plate:
    backgroundColor: "{colors.headliner-stage}"
    textColor: "{colors.headliner-warm-white}"
    typography: "{typography.tab}"
    rounded: "{rounded.field}"
  input-well:
    backgroundColor: "{colors.headliner-pit}"
    textColor: "{colors.headliner-warm-white}"
    typography: "{typography.body}"
    rounded: "{rounded.field}"
  prompt-bar:
    backgroundColor: "{colors.headliner-wing}"
    textColor: "{colors.headliner-warm-white}"
    rounded: "{rounded.box}"
    padding: "6px 12px"
    height: "48px"
  panel:
    backgroundColor: "{colors.headliner-stage}"
    textColor: "{colors.headliner-warm-white}"
    rounded: "{rounded.box}"
  data-row:
    textColor: "{colors.headliner-warm-white}"
    typography: "{typography.song-title}"
    rounded: "{rounded.row}"
  starburst:
    backgroundColor: "{colors.headliner-flame}"
    textColor: "{colors.headliner-flame-ink}"
    typography: "{typography.sticker}"
    size: "68px"
  tab-link:
    textColor: "{colors.headliner-warm-white}"
    typography: "{typography.tab}"
    height: "44px"
    padding: "0 12.8px"
  star-power-tube:
    backgroundColor: "{colors.headliner-star-power}"
    rounded: "{rounded.pill}"
    height: "10px"
---

# Design System: Bridge Hero

## Overview

**Creative North Star: "The Headliner's Song Menu"**

Bridge Hero is dressed as the front end of a rhythm game, scaled for a desk monitor in a dim room. Every screen opens like the game's song menu: a Metal Mania title lands under a warm stage spot, a rotated starburst sticker announces the screen's headline count, figures sit on the right in condensed menu capitals, and a chrome rule with a glint runs underneath, turning into a glowing star-power tube while work runs. Actions read like the game's button legend: menu-capital labels, each with a small fret key in the controller's fixed colours. State is drawn as note gems, never as words alone.

The material is a stage at night: a plum-black ground lit from above by a flame-orange spot and from the side by a cool star-power fill, with plates (panels, rows, bars) lifted off it by a lit chrome top edge and a soft fall-off shadow. Flame orange is the one action and the lit selection; star-power cyan is progress and ownership. Density is that of a working tool: long song lists in plate rows, filter wells, a bottom prompt bar per screen.

Everything is drawn from daisyUI theme roles (`--color-*`) through `color-mix`, so the house themes Headliner (default, dark) and Soundcheck (light, the same stage with the house lights up), the twelve built-in daisyUI themes and imported custom theme JSON all keep working. Only the five fret colours and the platform close-button red are fixed. The look is Guitar Hero-like but original: no franchise logos, fonts, mascots or artwork, and never the ruled or segmented bar-chart aesthetic.

**Key Characteristics:**
- A stage header on every screen except Browse (title, starburst count, figures, chrome rule or star-power tube).
- Three voices: Metal Mania for screen titles and the wordmark only, Barlow Condensed menu capitals for everything that labels or commands, Barlow for reading.
- Plates with chrome top edges on a spot-lit ground; inputs sunk into wells.
- Fret keys as the action grammar; note gems as the state grammar.
- One flame-orange primary per prompt bar; the selected row is a lit orange plate fading right.
- Theme-role colour everywhere; fixed colour only for fret keys and the window close button.

## Colors

A night stage: near-black plum grounds, warm white letters, one hot action colour, one cool progress colour, and the five controller frets. Every token below is a daisyUI theme role; the hex values are the two house themes. Components must reference the role (`var(--color-primary)`, `var(--color-base-100)`), never the hex.

### Primary
- **Flame** (`--color-primary`; Headliner `headliner-flame`, Soundcheck `soundcheck-flame`): the one action per bar (the primary button), the lit selection (selected row, picked game card, active segment, active tab underline and pool of light), focus rings, caret, checked checkboxes and toggles, the starburst sticker, the warm spot over the stage, the lit end of the header rule. Its ink (`--color-primary-content`) sets text on it.

### Secondary
- **Encore Red** (`--color-secondary`): only the faint bottom footlight of the stage gradient (7%). It carries no UI meaning; do not promote it to an action colour.

### Tertiary
- **Star Power** (`--color-accent`): progress (the star-power tube fill and its glow), the cool side fill on the stage, and the "owned" star gem. Nothing else.

### Neutral
- **Stage** (`--color-base-100`): the app ground and the base of plates and dialogs.
- **Wing** (`--color-base-200`): prompt bars and sticky table heads.
- **Pit** (`--color-base-300`): the body behind the stage, the title bar foot, and the mix for wells.
- **Warm White / Ink** (`--color-base-content`): text, and the source of every derived neutral: hairline (9%), plate (4.5% over stage), plate-hi (7%), row fill (3.5%), muted text (62 to 72%), chrome trim-hi (16%).
- **Amp Plum** (`--color-neutral`): daisyUI's neutral role, left to daisyUI components.
- **Status roles** (`--color-success`, `--color-warning`, `--color-error`, `--color-info`): success is the hit gem; warning is the half gem and the gold game-tile stars; error is the error gem, the red tube segment for failures, trouble titles and alert wells; info is left to daisyUI.

### Fixed colours (the only ones)
- **Fret keys** (`fret-green`, `fret-red`, `fret-yellow`, `fret-blue`, `fret-orange`, declared on `:root` as `--fret-*`): the controller's colours, identical in every theme because the player knows them from the guitar. They appear only on fret keys.
- **Window Close Red** (`window-close-red`, with white glyph): the platform convention for the close button's hover. Nowhere else.

### Named Rules
**The Theme Role Rule.** Every colour except the frets and the close-button red is a `var(--color-*)` role or a `color-mix` of roles. A hex in a component is a bug, because custom theme JSON must restyle the whole app.

**The One Flame Rule.** A prompt bar carries at most one flame-orange primary button; everything else is a plate button with a fret key. Orange elsewhere means "selected" or "here", never a second action.

**The Star Power Rule.** Cyan means work done or owned: the tube fill and the owned star. It is not a link colour or a decoration.

**The House Lights Rule.** On light themes flame orange is pulled toward the ink before it carries small text (the wordmark's "Hero" is 85% primary, 15% base-content). Primary at full strength is for fills, rings and large marks.

## Typography

**Display Font:** Metal Mania (with Barlow Condensed, serif)
**Menu Font:** Barlow Condensed 600/700/800 (with Barlow, Arial Narrow)
**Body Font:** Barlow 400/500/600/700 and 400 italic (with Segoe UI Variable Text, Segoe UI, system-ui)
**Mono Font:** Cascadia Mono (with Consolas)

All faces are self-hosted through Fontsource; the app runs offline.

**Character:** Metal Mania is the rock-poster shout reserved for the stage; Barlow Condensed in bold capitals is the game's menu voice; Barlow is calm reading text under both. Counts, sizes and table figures use tabular numerals everywhere.

### Hierarchy
- **Display** (Metal Mania 400, 2.375rem, line-height 1, 0.01em): the stage-header screen title, single line with ellipsis, raised by a 2px under-drop and a soft pit-coloured halo. Slams in (320ms, expo out: scale 1.12, blur 3px to rest) whenever the title changes. Turns error red when the screen is in trouble.
- **Display Small** (Metal Mania 400, 1.625rem): the compact stage header variant.
- **Wordmark** (Metal Mania 400, 1.3125rem): "Bridge Hero" in the title bar, "Hero" in flame.
- **Figure** (Barlow Condensed 700, 1.5rem, tabular): header figures, right-aligned over a Label caption.
- **Sticker** (Barlow Condensed 800, 1.1875rem; 0.9375rem past four digits): the starburst count, with a 0.625rem 700 uppercase caption.
- **Headline** (Barlow Condensed 700, 1.25rem, uppercase, 0.05em, line-height 1.1): empty-state titles.
- **Song Title** (Barlow Condensed 700, 1.0625rem, 0.01em, line-height 1.15): song names in lists and game names on cards (1.1875rem), in the item's own casing, never forced to capitals.
- **Tab** (Barlow Condensed 700, 0.9375rem, uppercase, 0.06em): title-bar tabs; buttons use the same voice at 0.05em (0.06em at xs/sm).
- **Section Title** (Barlow Condensed 700, 0.875rem, uppercase, 0.06em, 72% ink): headings for groups of content inside a screen.
- **Column Head** (Barlow Condensed 700, 0.8125rem, uppercase, 0.06em, 62% ink): sticky table heads.
- **Label** (Barlow Condensed 600 to 700, 0.75rem, uppercase, 0.07em, 62% ink): figure captions, the sort strip's "Sort".
- **Body** (Barlow 400, 0.9375rem, line-height 1.55, max 46ch in empty states): sentences, prompt-bar status (70% ink, with counts in Barlow Condensed 700 1rem at full ink).

### Named Rules
**The Three Voices Rule.** Metal Mania is for the screen title and the wordmark, nothing else. Anything that labels or commands is a Barlow Condensed menu capital. Anything you read as a sentence is Barlow.

**The Own Casing Rule.** Names of songs, artists and games keep their own casing in the condensed bold song voice; only UI labels go to capitals.

## Layout

A frameless desktop window, 940px minimum width, zoomable from 0.3x to 3x. A 44px title bar (pick and wordmark left, tabs, a drag spacer, a downloads chip, window controls right) sits over the stage. Each screen is a column (`page`: 12px top, 16px sides, 12px gap between blocks): stage header, the tab's work area on plates, and a bottom prompt bar (min 48px tall, 6px by 12px padding) holding a status sentence left and the screen's actions right.

The stage header row is at least 72px tall so the starburst never overhangs the rule; figures push to the right with 24px gaps. Browse is the cited exception: its search field owns the top, and its bottom prompt bar carries the count, download figures and the tube.

Card grids fill columns of at least 19rem with 12px gaps. Lists are tables of plate rows separated by 3px of ground. Below 1100px wide Browse drops its genre and year columns before it scrolls sideways; at the minimum window Setlists' review replaces the game picker. Below 760px tall, empty states tighten so their content opens without scrolling. A 1900px `3xl` breakpoint exists for very wide windows.

## Elevation & Depth

Depth is theatrical but soft: plates lift off a spot-lit ground with a lit chrome top edge (`inset 0 1px 0` of 16% ink) and a long, tight fall-off shadow below; wells sink with an inner top shadow. The ground itself carries light (three radial gradients: a warm flame spot from above at 17%, a cool star-power fill from the top right at 7%, a faint encore-red footlight at 7%). Glows belong to lit things only: the active tab, the primary button, the tube fill, a picked card.

### Shadow Vocabulary
- **Plate** (`inset 0 1px 0 var(--trim-hi), 0 12px 28px -18px rgb(0 0 0 / 0.7)`): panels and game cards (cards use 10px 24px).
- **Dialog** (`inset 0 1px 0 var(--trim-hi), 0 24px 60px -20px rgb(0 0 0 / 0.8)`): modal boxes.
- **Prompt bar** (`inset 0 1px 0 var(--trim-hi), 0 -10px 24px -18px rgb(0 0 0 / 0.6)`): casts upward onto the work area.
- **Plate button** (`inset 0 1px 0 var(--trim-hi), 0 1px 2px rgb(0 0 0 / 0.35)`).
- **Primary button** (`inset 0 1px 0 rgb(255 255 255 / 0.4), inset 0 -1px 0 rgb(0 0 0 / 0.25), 0 6px 16px -8px` primary at 80%): a glassy flame key with a coloured glow.
- **Well** (`inset 0 1px 3px rgb(0 0 0 / 0.35)`): inputs and selects; focus adds a 3px flame ring at 20%.
- **Tube** (`inset 0 1px 2px rgb(0 0 0 / 0.6), 0 1px 0 var(--trim-hi)`), fill glow `0 0 10px` accent at 55%.
- **Raised lettering** (text-shadow `0 2px 0` pit-to-black, `0 8px 18px` pit at 80%): display titles only.

### Named Rules
**The Chrome Edge Rule.** Every raised surface gets a 1px lit top edge from the theme ink; that edge, not a border colour, is what says "plate".

**The Lit Things Glow Rule.** Coloured glow is reserved for what is active or running. Resting plates cast only neutral shadow.

## Shapes

Gently rounded plates (10px box radius) holding 6px-radius fields, buttons and row ends; pills (999px) for tubes, gems, counts and scrollbar thumbs. Three silhouettes break the rectangle on purpose: the guitar-pick logo (flame face, chrome rim, sheen, nothing inside), the 32-point starburst sticker rotated -8deg, and the fret key (a 11 by 15px key, 6px top corners, 4px bottom corners). The empty-state tile is a 12px-radius sleeve tilted -4deg. Hairlines (9% ink) divide structure (table head, sort strip, shelf-title trail) but never subdivide a quantity.

## Components

### Buttons
Menu capitals on metal plates.
- **Shape:** 6px radius (`--radius-field`), Barlow Condensed 700 uppercase 0.05em, 0.45rem icon gap.
- **Plate (default):** plate-hi fill with a 5% ink top gradient, hairline border, chrome top edge. Hover deepens to 11% ink over stage. Leads with a fret key.
- **Primary:** flame fill with a white glass gradient on the top half, glassy edges and a flame glow; hover lightens 10% toward white. Carries a Bootstrap icon or nothing, not a fret key. Disabled drops gradient, shadow and text shadow.
- **Disabled:** fret keys inside grey out (grayscale, 50%).
- **Danger:** a plate button with a red fret; on hover its text and border turn error red. Deletion is always "Move to Recycle Bin".

### Fret Keys (signature)
A small glossy controller key in front of a button label: white top gloss, vertical light-to-dark gradient of its fret colour, dark 1px inset rim. The colour is grammar, as shipped:
- **Green:** go, add, start (the batch action while it is not yet the lit primary; adding a folder).
- **Red:** back, cancel, delete, change games.
- **Yellow:** filters, select all/none, show all, more options.
- **Blue:** folders and locations.
- **Orange:** redo actions: retry, refresh, regenerate, try again.

### Note Gems (signature)
13px circular state marks; shape carries the state, colour reinforces it.
- **Hit:** a lit success-green note with a white cap.
- **On:** a smaller 10px neutral dot (55% ink) for plain presence in dense columns.
- **Owned:** a star-power cyan five-point star.
- **Half:** a warning-gold ring half filled (fallback or in progress).
- **Miss:** an empty 50% ink socket.
- **Error:** an error ring struck through diagonally.

### Stage Header (signature)
Display title (slams in on change), the starburst sticker (flame 32-point star with a darker rim and a faint white inner ring, 68px, -8deg, pops in over 420ms from -30deg at 40% scale whenever the count changes), header figures, and under it the chrome rule: 2px, flame at the title end fading through 30% and 8% ink to nothing, with a soft white-flame glint 9rem in. While work runs the rule is replaced by the star-power tube.

### Star-Power Tube (signature)
Progress, never segmented. A 10px pill well (8px small) with an inset shadow; a cyan fill with a glassy top highlight and a bright leading edge; a red error segment follows the good fill for failures. Unknown totals sweep a 32% fill back and forth (1.1s, alternate). Under reduced motion the sweep becomes a full, 45% opacity fill.

### Prompt Bar
The screen's button legend: a 10px-radius wing-coloured plate with a 6% ink top gradient, chrome edge and an upward shadow. Left: a status sentence in body text with counts in bold menu figures. Right: plate buttons with fret keys and at most one primary.

### Inputs / Fields
- **Style:** sunk wells (pit 72% over stage), hairline border, inner top shadow, 6px radius.
- **Focus:** border goes 70% flame and a 3px 20% flame ring appears; the inner field draws no second outline. Caret is flame.
- **Checkboxes and toggles:** checked in flame.
- **Segmented controls (join):** flat segments; the chosen one is a lit menu item (22% flame over stage, 55% flame rim, full ink text).

### Data Tables (song lists)
Rows are separate plates (3.5% ink fill, 6px ends, 3px apart). Sticky heads in column-head capitals on wing with a hairline under. Hover tints rows 9% flame. The **selected row** is a lit orange plate: a flame band at 34% fading to 12% at mid-row and 5% at the end, with a 55% flame top edge (brighter on hover). Song titles use the song-title voice. Rows already in the library sit at 55% opacity (80% on hover).

### Sort Strip
One sort control for every list: a 3% ink band between hairlines, a "Sort" label, a segmented field choice and a direction toggle.

### Cards (game picker)
Plates with chrome edge, 10px radius, padding about 13px. Hover strengthens the border. Picked: a flame ring, the same fading flame band as the selected row and a flame glow; its round pick mark fills flame with a check. The owned share shows as five gold (warning) stars beside exact "N of M in library" text.

### Empty State
A centred sleeve: a 80px well tile tilted -4deg holding one Bootstrap icon at 45% ink, a headline-voice title, and a body sentence up to 46ch.

### Navigation (title bar)
A 44px bar, wing-to-pit gradient with a hairline foot. Brand: the 24px pick (tilts -10deg and grows 8% on hover) and the wordmark. Tabs: menu capitals at 58% ink, 88% on hover; the active tab is full ink with a soft flame text glow, a 3px flame underline that scales in from the centre (220ms) and a radial pool of flame light rising from it. Window controls are 46px wide plain glyph buttons; close turns platform red on hover.

## Do's and Don'ts

### Do:
- **Do** open every screen except Browse with the stage header: Metal Mania title, an optional starburst count, figures right, the chrome rule that becomes the star-power tube.
- **Do** colour everything through daisyUI roles and `color-mix`, and check the result in Headliner, Soundcheck and at least one legacy theme.
- **Do** lead every plate button with a fret key in its grammar colour (green go, red back or delete, yellow filter or select, blue folders, orange redo).
- **Do** keep one flame-orange primary per prompt bar, carrying an icon or nothing rather than a fret.
- **Do** draw state as note gems and progress as the star-power tube.
- **Do** keep song, artist and game names in their own casing in the condensed bold song voice.
- **Do** honour reduced motion: the title slam and sticker pop stop, the tube sweep becomes a still fill.

### Don't:
- **Don't** use ruled, segmented, dotted or stepped bars for progress or quantities; use the tube, gems, stars or exact numbers.
- **Don't** use Metal Mania for anything but screen titles and the wordmark.
- **Don't** put a hex colour in a component; only the five frets and the close-button hover are fixed.
- **Don't** use flame orange for a second action, a link or decoration; it means the one action or the lit selection.
- **Don't** add franchise logos, fonts, mascots or artwork, or anything inside the pick.
- **Don't** give resting plates hard offset shadows or coloured glows; the hard 2px drop belongs to display lettering only.
- **Don't** put small text in full-strength primary on a light theme.
