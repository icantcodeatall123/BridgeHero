# Rock Band on-disc setlists: compilation report

Generated 2026-12-05. Files: `rb1.json`, `rb2.json`, `rb3.json`, `rb4.json`, `rb4rivals.json`, `lrb.json`, `tbrb.json`, `gdrb.json`, `rbacdc.json`, `rbb.json`, `rbtp1.json`, `rbtp2.json`, `rbtpcr.json`, `rbtpcountry.json`, `rbtpcountry2.json`, `rbtpmetal.json`.

## Summary

| id | game | disc | of which bonus | dlc | entries without `year` |
|---|---|---:|---:|---:|---:|
| rb1 | Rock Band | 72 (45 main + 13 bonus + 5 Wii-only + 9 Europe-only) | 13 | 0 | 13 (bonus songs) |
| rb2 | Rock Band 2 | 84 | 9 | 0 | 0 |
| rb3 | Rock Band 3 | 83 | 0 | 0 | 0 |
| rb4 | Rock Band 4 | 65 | 0 | 0 | 0 |
| rb4rivals | Rock Band Rivals | 44 | 0 | 0 | 0 |
| lrb | LEGO Rock Band | 45 | 0 | 0 | 0 |
| tbrb | The Beatles: Rock Band | 44 entries (45 songs) | 0 | 29 | 0 |
| gdrb | Green Day: Rock Band | 44 entries (47 songs) | 0 | 6 | 0 |
| rbacdc | AC/DC Live: Rock Band Track Pack | 18 | 0 | 0 | 18 |
| rbb | Rock Band Blitz | 25 | 0 | 0 | 0 |
| rbtp1 | Rock Band Track Pack Volume 1 | 20 | 0 | 0 | 0 |
| rbtp2 | Rock Band Track Pack Volume 2 | 20 | 0 | 0 | 0 |
| rbtpcr | Rock Band Track Pack: Classic Rock | 20 | 0 | 0 | 0 |
| rbtpcountry | Rock Band Country Track Pack | 21 | 0 | 0 | 0 |
| rbtpcountry2 | Rock Band Country Track Pack 2 | 21 | 0 | 0 | 0 |
| rbtpmetal | Rock Band Metal Track Pack | 20 | 0 | 0 | 0 |
| **Total** | | **646** | | **35** | |

Grand total: 681 entries.

## Method and conventions (apply to every file)

- **Primary source:** Wikipedia. I parsed the raw wikitext (`action=raw`), not a rendered summary. **Second source:** the Rock Band Fandom wiki, read as wikitext through its API. For every game, every song in the primary list matched a song in the second source. The only differences were in formatting, and they are listed below.
- **Independent third check:** I also checked against archived official or press setlists (Harmonix blog and forum posts, press releases, IGN, EW, GameStop). Every title was found on those pages; the only misses were typos or abbreviations on the official pages, listed per game. No independent official list could be fetched for RB4 (the Harmonix and GameSpot pages are JS-rendered or blocked) or for AC/DC. Those two rely on Wikipedia and Fandom only, and the two agree completely.
- **No entry rests on a single source.** The Fandom setlists may be partly derived from Wikipedia, which is why the archived official lists were added as an independent check.
- **Text form:** artist and title follow Wikipedia's display text. Curly quotes are straightened.
  - RB1 marks covers "(Cover)". That marker is removed from the title, and the artist is the original artist (Sweet, The Outlaws, Mountain, Black Sabbath, Iron Maiden, Rush, Aerosmith, Blur).
  - A title's own parentheticals are kept, such as "(Vault Edition)", "(Live)" and "(Keep 'Em Separated)".
  - Medleys and mash-ups are kept as one entry, the way the game presents them.
- **Ordering:**
  - In-game order is used where a source gives one: LEGO tiers, Beatles story chapters, Green Day career venues and sets.
  - Everything else is alphabetical by title. The sort ignores case, diacritics and leading punctuation, but not a leading "The".
  - RB1 is grouped first (main, then bonus, then Wii extras, then European extras), each group alphabetical. Its in-game tiers differ by instrument, so there is no single tier order.
- **year:** taken from the primary list when it gives an exact year, otherwise left out.
  - Track-pack years, and the RB1 Wii and European extras, come from Wikipedia's yearly *"… in downloadable songs for the Rock Band series"* lists (Harmonix metadata). All 122 track-pack songs and 14 RB1 extras were matched there by title and artist.
  - RB3 years are "as listed in Rock Band 3", per a Wikipedia note.
  - These years can reflect the recording used rather than the first release (see the notes on Classic Rock and RB3).
- **section:**
  - `null` unless the game has a structure: LEGO tier, Beatles venue, Green Day venue and set, or the Rivals grouping.
  - RB1 also uses it to label the regional extras: "Wii version extra" and "European version extra".
- **dlc:** filled only for tbrb and gdrb. It is empty for rb1–rb4, as instructed, and for every other game.

---

## rb1 — Rock Band (2007)

- **Counts:** disc 72, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_songs_in_Rock_Band
  - https://rockband.fandom.com/wiki/Rock_Band_Setlist
  - https://en.wikipedia.org/wiki/List_of_downloadable_songs_for_the_Rock_Band_series (years for the extras)
  - IGN "Complete Licensed Track List" (archived)
- **Decision, regional extras:** I included the 5 Wii-version and 9 European-version extra songs with `section` labels, so the app can filter them out.
  - They are on those versions' discs only. The NA PS3, 360 and PS2 disc has 58 songs: 45 main and 13 bonus.
  - All 14 were also sold as regular DLC (the European nine in NA on 2008-05-20), so they will overlap with the general Rock Band DLC catalog.
  - **If the app wants only the 58-song NA disc, drop `section != null`.**
- **Bonus songs:** the 13 bonus songs are `bonus: true`. Wikipedia gives only decades for them ("2000s" or "1990s"), so `year` is left out.
- **Kept Wikipedia's form where Fandom differs:** "Dead on Arrival" (Fandom "Dead On Arrival"), "Should I Stay or Should I Go", "Train Kept A-Rollin'" (Fandom "Train Kept A Rollin'"), "Coheed and Cambria" (Fandom "Coheed & Cambria"), "Honest Bob and the Factory to Dealer Incentives" (Fandom "Honest Bob & the Factory-To-Dealer Incentives"), "Kiss" (Fandom "KISS"), and "Smashing Pumpkins" (no "The", per the RB1 credit).
- **IGN** writes "Green Grass & High Tides".
- **Covers:** Run to the Hills and Tom Sawyer are covers here; their master recordings exist as separate regular DLC. Enter Sandman, Paranoid, Run to the Hills and Monsoon were never exportable to other games.
- **Year:** "Beetlebum" (Blur cover) has year 1997 from the DLC list, where it is titled "Beetlebum (Cover Version)".

## rb2 — Rock Band 2 (2008)

- **Counts:** disc 84, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_songs_in_Rock_Band_2
  - https://rockband.fandom.com/wiki/Rock_Band_2_Setlist
  - Official Harmonix "Official Rock Band 2 Set List!" forum post (archived), which has 84 numbered entries, all matched
- **bonus:true:** the 9 Harmonix-staff band songs, the ones later given out as "Rock Band Free 01". In RB2 they are mixed into the main list rather than unlocked separately.
- **"Chop Suey":** kept as both wikis list it; the song's real title is "Chop Suey!".
- **Official-list typos and short forms; Wikipedia kept:**
  - "Ace of Spades" vs "Ace of Spades '08" (the 2008 re-recording)
  - "Bodhitsattva"
  - "The Trees" vs "The Trees (Vault Edition)"
  - "The Libyans – Neighborhood" vs "Libyans – Welcome to the Neighborhood"
  - "White Wedding Pt. I" vs "White Wedding (Part 1)"
  - "Round & Round"
- **"Lump" artist:** "Presidents of the United States of America", without "The", as Wikipedia lists it.
- **Not included:** the 20 free post-launch RB2 songs (redeemed with a code), because they belong to the DLC catalog.

## rb3 — Rock Band 3 (2010)

- **Counts:** disc 83, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_songs_in_Rock_Band_3
  - https://rockband.fandom.com/wiki/Rock_Band_3_Setlist
  - Harmonix "Rock Band 3 Full Setlist" blog (archived)
- **Fandom:** "Walking on the Sun". Kept "Walkin' on the Sun", the real title.
- **Official blog:**
  - "The Beast & the Harlot": kept "Beast and the Harlot", the band's actual title and Wikipedia's.
  - Typos: "Everbody Wants to Rule the World" and "Jerry Was a Racecar Driver".
- **Years follow the in-game data:**
  - "I Got You (I Feel Good)" is 1974. Harmonix calls it an "alternate studio version"; the original is from 1965.
  - "Good Vibrations (Live)" is 1968.

## rb4 — Rock Band 4 (2015)

- **Counts:** disc 65, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_songs_in_Rock_Band_4
  - https://rockband.fandom.com/wiki/Rock_Band_4_setlist
- **Title differences, Wikipedia kept:**
  - "Knock Em Down" (Duck & Cover); Fandom has "Knock 'Em Down".
  - "No One Like You" (Scorpions) is the 2011 re-recording; Fandom titles it "No One Like You (2011 Re-record)".
  - "Ain't Messin 'Round" had curly quotes in the source.
- **Not included:** pre-order bonus songs, which are DLC.

## rb4rivals — Rock Band Rivals (2016)

- **Counts:** disc 44, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_songs_in_Rock_Band_4#Rivals_expansion_songs
  - https://www.harmonixmusic.com/blog/rock-band-rivals-round-up (official Harmonix, "complete list … as of 10/10/19")
- **Interpretation:** Rivals is a digital expansion with no songs on a disc. The physical "Rivals Bundle" is the RB4 disc plus an expansion code.
  - "Included songs" here means the 44 free songs exclusive to Rivals owners.
  - Wikipedia's 44 and Harmonix's 44 match one-to-one.
  - The PS Store description says "over 35 additional free songs", written at launch; the list kept growing to 44.
- **`section` uses Harmonix's grouping:**

  | Group | Songs |
  |---|---:|
  | Automatically in song library | 24 |
  | Discover: KROQ Locals Only Pack | 5 |
  | Discover: ReverbNation and Firefly Music Festival Pack | 5 |
  | Discover: ReverbNation Pack 01 | 4 |
  | Free Rivals download (individual songs) | 6 |

  Some of these were added in 2017–2018, which is why their years are later than the expansion.
- **Excluded:**
  - The 10 Rivals pre-order songs and 2 Amazon pre-order songs, which were later sold as regular DLC. The pre-order 10: Happy Song, Safe and Sound, Save Tonight, Sweater Weather (The Neighbourhood), Little Talks, Happy, Closing Time, Chandelier, Feel Invincible, King of the World. The Amazon 2: One More Night, 3AM.
  - 17 songs Harmonix lists as free to ALL Rock Band 4 players, not Rivals-exclusive: the 10th Anniversary Pack (10), the 4th Anniversary pack (4), Permaband ×2, and Steve Pardo. These belong in the general DLC catalog.
- **Wikipedia and Harmonix differ; Wikipedia kept:**
  - "S.O.M.P" vs Harmonix "S.O.M.P." Harmonix is probably right; consider switching.
  - "Never Let 'Em Hold Ya Back!" vs "Never Let 'Em Hold Ya Back"
  - Capitalisation: "No Place for Me", "Hurry Up (& Wait for You)", "I Hear the Dead"
  - Artist: "Jocelyn and Chris Arndt" vs "Jocelyn & Chris Arndt"
  - Artist: "Jeff Williams feat. Casey Lee Williams" vs "… ft. …"
  - Artist: "Hunny" vs "HUNNY"

## lrb — LEGO Rock Band (2009)

- **Counts:** disc 45, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_songs_in_Lego_Rock_Band
  - https://rockband.fandom.com/wiki/Lego_Rock_Band_Setlist
  - Harmonix/WBIE full track-list press release (archived)
- **DLC:** there is no LEGO-exclusive DLC. The in-game LEGO store sold only a filtered, family-friendly part of the regular Rock Band catalog (confirmed by Wikipedia and contemporary press), so `dlc` is empty. The `lrbdlc` icon in `index.json` would therefore point at a subset of the general catalog.
- **Ordering:** by Wikipedia's 7 tiers (`section` "Tier N: Name"), alphabetical within each tier, because no source gives the order inside a tier. "Out Of This World" is written "Out of This World".
- **Press-release short forms; Wikipedia kept:** "Rooftops", "Short & Sweet", "Make Me Smile", "Steve Harly".
- **Fandom capitalisation:** "Accidentally In Love", "Life is a Highway".

## tbrb — The Beatles: Rock Band (2009)

- **Counts:** disc 44 entries (45 songs), dlc 29.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_songs_in_The_Beatles:_Rock_Band
  - https://rockband.fandom.com/wiki/The_Beatles:_Rock_Band_Setlist
  - Harmonix "The Beatles Rock Band Out Tomorrow" forum post (archived)
- **Ordering:** Story-mode order, taken from Wikipedia's hidden venue sort keys (chapter.song). The chapters run Cavern Club → Ed Sullivan → Shea → Budokan → Abbey Road Studios '66–67 / '67–68 / '68–69 → Rooftop → "The End" (encore). `section` is the venue.
- **Sgt. Pepper medley:** "Sgt. Pepper's Lonely Hearts Club Band / With a Little Help from My Friends" is **one entry**. Harmonix counts it as two songs, but it can only be played back-to-back as a single track. Split it if the app needs 45 rows.
- **Love mash-up:** "Within You Without You / Tomorrow Never Knows" is the mash-up from *Love*, with year 2006. The DLC "Within You Without You" is the original song, so it is not a duplicate.
- **"The End":** unlocked by finishing Story mode, but part of the main setlist, so `bonus: false`.
- **DLC (29 entries):**

  | Pack | Released | Entries |
  |---|---|---:|
  | null ("All You Need Is Love") | 2009-09-09 | 1 |
  | Abbey Road | 2009-10-20 | 9 |
  | Sgt. Pepper's Lonely Hearts Club Band | 2009-11-17 | 8 |
  | Rubber Soul | 2009-12-15 | 11 |

  - Release dates match between Wikipedia and Fandom.
  - "All You Need Is Love" was Xbox 360-only at launch; it reached Wii on 2010-02-16 and PS3 on 2010-03-04.
  - The Abbey Road entries include its medley segments and the full "Abbey Road Medley". On PS3 and 360 those six could only be bought with the whole album; on Wii they were also sold individually.
  - All TBRB DLC was delisted on 2016-05-05.
- **Official forum post typo:** "Ticket to Tide".
- **Fandom:** "(reprise)" in lower case; Wikipedia's "(Reprise)" kept.

## gdrb — Green Day: Rock Band (2010)

- **Counts:** disc 44 entries (47 songs, 3 two-song medleys), dlc 6.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_songs_in_Green_Day:_Rock_Band
  - https://rockband.fandom.com/wiki/List_of_songs_in_Green_Day:_Rock_Band
  - https://en.wikipedia.org/wiki/2009_in_downloadable_songs_for_the_Rock_Band_series
  - EW exclusive track list (archived)
- **Ordering:** career order (The Warehouse → Milton Keynes → The Fox Theater, by set and position), from Wikipedia's sort keys. Fandom's keys are identical.
- **DLC:** the 6 *21st Century Breakdown* songs from the general-catalog packs "Green Day 01" and "Green Day 02", which also play in GDRB with venue support.
  - **These will overlap with the general Rock Band DLC catalog.**
  - Not included: "Oh Love", "Still Breathing" and "Father of All...", which do not work in GDRB.
- **Date conflict:** for Green Day 01, the GDRB list says 2009-07-09 but the 2009 DLC list says 2009-07-07. I used **2009-07-07**: the 7th was a Tuesday, the usual Xbox Live release day, and the 9th a Thursday, the usual PSN day.
- **Spelling:** "¡Viva La Gloria!" as the GDRB list has it; the DLC list has "¡Viva la Gloria!".
- **EW typo:** "Sassafrass Roots".

## rbacdc — AC/DC Live: Rock Band Track Pack (2008)

- **Counts:** disc 18, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_Rock_Band_track_packs#AC/DC_Live:_Rock_Band_Track_Pack
  - https://rockband.fandom.com/wiki/AC/DC_Live:_Rock_Band_Track_Pack
- **Titles:** "(Live)" is part of every title, as the game shows it (Fandom has an editor note saying so). This also keeps them apart from the studio "Let There Be Rock" on RB2.
- **No `year`:**
  - Wikipedia gives only decades (1970s, 80s or 90s, by original song).
  - Fandom gives "1990s" for every song, which is the recording.
  - The recording is *Live at Donington*, 1991, released 1992.
- **Ordering:** alphabetical. The concert running order is not an in-game tier order.

## rbb — Rock Band Blitz (2012)

- **Counts:** disc 25, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/Rock_Band_Blitz#Soundtrack
  - https://rockband.fandom.com/wiki/Rock_Band_Blitz_Setlist
  - Harmonix "Full Rock Band Blitz Setlist Announced!" blog (archived)
- **Harmonix announcement wording; Wikipedia and Fandom kept:**
  - "Metal Health (Bang Your Head)" vs "Bang Your Head (Metal Health)"
  - "Death on Two Legs" vs "Death on Two Legs (Dedicated To...)"
- **Also on RB2:** "Give It Away" and "Spoonman" are on the RB2 disc too; Blitz has updated charts.
- **Artist forms are as listed:** "All-American Rejects" (no "The"), "P!nk", "fun. feat. Janelle Monáe", "Maroon 5 feat. Christina Aguilera".

## rbtp1 — Rock Band Track Pack Volume 1 (2008)

- **Counts:** disc 20, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_Rock_Band_track_packs#Rock_Band_Track_Pack_Vol._1
  - https://rockband.fandom.com/wiki/Rock_Band_Track_Pack_Vol._1
  - The Wikipedia DLC lists
  - Harmonix "Track Pack coming to Wii and PS2" post (archived): 20/20 found
- **Artist:** "Thirty Seconds to Mars"; Fandom and the DLC list have "30 Seconds to Mars".
- **Overlap:** all 20 are also regular DLC (2007–2008).

## rbtp2 — Rock Band Track Pack Volume 2 (2008)

- **Counts:** disc 20, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_Rock_Band_track_packs#Rock_Band_Track_Pack_Vol._2
  - https://rockband.fandom.com/wiki/Rock_Band_Track_Pack_Vol._2
  - The DLC lists
  - GameStop product page (archived)
- **Fandom:** "Why Do You Love Me?" (with "?"); Wikipedia's "Why Do You Love Me" kept.
- **"Girl U Want":** this is the Devo re-recording, titled "Girl U Want (Rock Band Re-Record)" in the DLC list. The plain title is kept.
- **GameStop typo:** "You Got Another Thing Comin'".

## rbtpcr — Rock Band Track Pack: Classic Rock (2009)

- **Counts:** disc 20, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_Rock_Band_track_packs#Rock_Band_Track_Pack:_Classic_Rock
  - https://rockband.fandom.com/wiki/Rock_Band_Track_Pack:_Classic_Rock
  - The DLC lists
  - Harmonix forum announcement (archived)
- **Fandom:** "Siouxsie & the Banshees" and some capitalisation differences.
- **Uncertain years:** both Dead Kennedys songs ("California Über Alles", "Holiday in Cambodia") carry **1987** from Harmonix's metadata. That is the year of the compilation recording; the songs first came out in 1979 and 1980.

## rbtpcountry — Rock Band Country Track Pack (2009)

- **Counts:** disc 21, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_Rock_Band_track_packs#Rock_Band_Country_Track_Pack
  - https://rockband.fandom.com/wiki/Rock_Band_Country_Track_Pack
  - The DLC lists
  - Harmonix "Full Set List and Details" forum post (archived): 21/21 found
- **Debuts:** 13 songs first appeared on this disc and became regular DLC between December 2009 and February 2010.

## rbtpcountry2 — Rock Band Country Track Pack 2 (2011)

- **Counts:** disc 21, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_Rock_Band_track_packs#Rock_Band_Country_Track_Pack_2
  - https://rockband.fandom.com/wiki/Rock_Band_Country_Track_Pack_2
  - The 2011 DLC list
  - Harmonix "Country Track Pack 2 in Stores" blog (archived): 21/21 found
- **"Party for Two (With Billy Currington)" (Shania Twain):** the duet credit stays in the title, as Wikipedia, Fandom and the DLC list all show it.
- **Capitalisation:** "Rain is a Good Thing" as Wikipedia has it; the DLC list has "Rain Is a Good Thing".
- **Fandom:** "Awful Beautiful Life", without the comma.
- **DLC versions:** the disc songs were released on 2011-11-08 as separate "(RB3 Version)" DLC.

## rbtpmetal — Rock Band Metal Track Pack (2009)

- **Counts:** disc 20, dlc 0.
- **Sources:**
  - https://en.wikipedia.org/wiki/List_of_Rock_Band_track_packs#Rock_Band_Metal_Track_Pack
  - https://rockband.fandom.com/wiki/Rock_Band_Metal_Track_Pack
  - The DLC lists
  - Harmonix "Metal Track Pack ships today" forum post (archived)
- **Fandom:** "3's and 7's"; "3's & 7's" kept.
- **Official post:** "Killed by Death"; kept "Killed by Death '08", the 2008 re-recording, which is also its DLC title.
- **Debuts:** 6 songs first appeared on this disc and became DLC on 2010-01-26.
