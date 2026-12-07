---
version: 1
slug: "src-angular-app-app-component-html"
primary_target: "src-angular/app/app.component.html"
related_targets: ["src-angular/app/components"]
---

# Surface: Bridge Hero app shell and tabs

Scope: the whole desktop app UI (title bar, Browse, Setlists, Library, Video, Art, Lyrics, Tools, Settings). Visitor mode: Operate.
Audience and job: rhythm-game players at a desk monitor, in a dim room between play sessions, finding charts, pulling whole game setlists and keeping their library tidy. Constraints: daisyUI themes and custom theme JSON keep working (style through theme tokens), frameless window, zoom 0.3x to 3x, familiar controls.
Brief (pinned by the user, 2026-12-07): look more like a Guitar Hero user interface, stylish and not ugly, never the lined bar-chart aesthetic; the logo is just a pick.
Memorable moment: picking "Guitar Hero III" in Setlists: the title slams into the stage header, the starburst sticker pops with the song count, and the star-power tube fills as charts are found.

## Direction contract

THESIS: Bridge Hero is the front end of a rhythm game at desk scale: every screen opens like the game's song menu (a display title under a stage spot, a starburst count sticker) and its actions read like the button-prompt legend. It refuses the grey admin table with a purple accent, and it refuses ruled or segmented bars of any kind.

OWN-WORLD: Headliner theme: plum-black stage ground lit from above by a warm flame spot and a cool side fill; plates with chrome top edges; warm white text; flame orange (#ff7a1f) as the one action and the lit selection; star-power cyan for progress and owned; the five fixed fret colours (green, red, yellow, blue, orange) as the action grammar on fret keys. Type: Metal Mania for screen titles and the wordmark only, Barlow Condensed menu capitals for tabs, buttons, heads and labels, Barlow for reading. State is note gems: hit, half, owned star, miss, error.

STORY: The player always sees what a screen holds and how much (title and sticker), acts with the green-for-go, red-for-back grammar they know from the game, and watches work fill the star-power tube.

FIRST VIEWPORT: 44px title bar: pick mark and "Bridge Hero" wordmark left, menu-capital tabs with a lit underline under a soft pool of light, window controls right. Stage header across the content top: title at 2.375rem left, rotated starburst sticker with the headline count, figures right in menu capitals, a chrome rule with a glint under it that becomes the star-power tube while work runs. Below: the tab's work area on plates; the selected song row is a lit orange plate fading to the right; page-level batch actions sit in a bottom prompt bar with fret keys and one flame-orange primary.

FORM: Pinned by the brief (Guitar Hero-style front end), no concept roll; position 1 of 1; seed key: n/a (brief-pinned).

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance

## Cited adaptations

- Browse: the search field owns the top of the screen (it is the task's first action), so Browse has no stage header; its bottom prompt bar carries the result count, download figures and the star-power tube.
- Setlists: at the 940px minimum window the review replaces the game picker ("Change games" returns to it); the header keeps the selection's name and counts across both.
- Game tiles show the owned share as five gold stars next to the exact "N of M in library" numbers, never as a bar.
