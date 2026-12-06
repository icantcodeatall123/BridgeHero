# Rock Band DLC catalog: build report (`rbdlc.json`)

Built 2026-12-05. The output has **2,901 entries**, which is every row in Wikipedia's complete Rock Band DLC list (Nov 20 2007 to Jan 25 2024). No row was added from another source, and no row was dropped.

## 1. Counts

| Era | Rule (by release date) | Count |
|---|---|---|
| rb1 | before 2008-09-14 | 207 |
| rb2 | 2008-09-14 to 2010-10-25 | 934 |
| rb3 | 2010-10-26 to 2015-10-05 | 665 |
| rb4 | 2015-10-06 onward | 1,095 |
| **Total** | | **2,901** |

| Year | Total | rb1 | rb2 | rb3 | rb4 |
|---|---|---|---|---|---|
| 2007 | 32 | 32 | | | |
| 2008 | 341 | 175 | 166 | | |
| 2009 | 434 | | 434 | | |
| 2010 | 426 | | 334 | 92 | |
| 2011 | 321 | | | 321 | |
| 2012 | 202 | | | 202 | |
| 2013 | 44 | | | 44 | |
| 2014 | 0 | | | | |
| 2015 | 85 | | | 6 | 79 |
| 2016 | 177 | | | | 177 |
| 2017 | 135 | | | | 135 |
| 2018 | 127 | | | | 127 |
| 2019 | 124 | | | | 124 |
| 2020 | 106 | | | | 106 |
| 2021 | 112 | | | | 112 |
| 2022 | 110 | | | | 110 |
| 2023 | 115 | | | | 115 |
| 2024 | 10 | | | | 10 |

There were no releases in 2014. Weekly DLC stopped on 2013-04-02 and came back on 2015-01-12.

The era rule agrees exactly with Wikipedia's three compatibility tables, with 0 mismatches:
- "Playable in all games" has 1,141 rows, all with rb1/rb2 dates.
- "Rock Band 3 onwards only" has 665 rows, all rb3.
- "Rock Band 4 only" has 1,095 rows, all rb4.

## 2. Sources

**Primary source: English Wikipedia.** It was fetched through the MediaWiki API (`action=parse`) on 2026-12-05.
- List of downloadable songs for the Rock Band series (rev 1386315902). Its "Complete list of available songs" section holds the 3 tables above.
- The 16 year pages:

| Page | Revision |
|---|---|
| 2007 | 1330017935 |
| 2008 | 1386307614 |
| 2009 | 1373083400 |
| 2010 | 1373083341 |
| 2011 | 1373605144 |
| 2012 | 1373083466 |
| 2013 | 1373083648 |
| 2015 | 1372920202 |
| 2016 | 1373081208 |
| 2017 | 1389024848 |
| 2018 | 1384569033 |
| 2019 | 1339306949 |
| 2020 | 1355764602 |
| 2021 | 1380356016 |
| 2022 | 1355608056 |
| 2023–24 | 1369435739 |

There is no 2014 page.

**Cross-check sources:**
- **A. Rock Band Fandom wiki.** These are its own "YYYY in downloadable songs" pages, fetched through the Fandom API. The pages started as a copy of Wikipedia but have been edited separately since. They cover 2007 to 2021-07-15, with 2,568 rows. Several pages are out of date:
  - 2015 stops in early November 2015.
  - 2021 stops in July 2021.
  - There are no 2022–24 pages.
  - The Fandom page "Rock Band Downloadable Content" just repeats the 2007–2017 pages, so it was not counted twice.
- **B. Harmonix's official blog** (harmonixmusic.com/blog). I crawled all 113 index pages and fetched 604 Rock Band 4-era posts (Sep 2015 to Jan 2024). This includes every "DLC Week of M/D" post and the monthly "DLC announced" posts. It covers the RB4 era only; the blog has no weekly DLC posts before 2015.
- **C. rbdb.online's song database.** The site no longer resolves, so I used the Internet Archive snapshot of `apiV1/all.php` from 2016-11-26. It has 2,341 songs, with titles and artists taken from in-game metadata. 1,855 of them are not on-disc songs. It covers DLC that worked in RB4, up to Nov 2016.

**Sources I tried and did not use:**
- rockband.scorehero.com is behind a JavaScript bot check.
- A community Google Sheet that turned up in search gives only per-game counts and no per-song data.

## 3. How the data was parsed

- I wrote a small Node.js parser (`<tr>`/`<td>` tokenizer that handles rowspan and colspan), run from a scratch folder. It removes `<sup class="reference">` footnote markers but records which footnote each row carries.
- **Checks on the parse:**
  - Main list tables: 1,141 + 665 + 1,095 = **2,901** data rows.
  - The 16 year-page tables add up to the same **2,901**, and the counts per year match the main list's counts per release year.
  - Compared row by row (title, artist, year, pack, date), the main list and the year pages are **identical**, with 0 differences.
  - All 2,901 dates parsed ("Mon D, YYYY" format); all 2,901 years are 4-digit numbers; no field is empty.
- **The pages' own "Songs released" infobox numbers are out of date** and do not match the tables. The tables are what I used.

| Page | Infobox number | Table rows |
|---|---|---|
| Main list | 2,784 | 2,901 |
| 2009 | 435 | 434 |
| 2010 | 425 | 426 |
| 2012 | 205 | 202 |
| 2013 | 41 | 44 |
| 2016 | 173 | 177 |
| 2018 | 125 | 127 |
| 2019 | 125 | 124 |
| 2021 | 110 | 112 |

All other years match. The 2012/2013 gap is three Rock Band Blitz songs, "These Days", "Death on Two Legs" and "One Week". They used to be listed under 2012-08-28 and now appear under their 2013 standalone DLC dates. The Fandom 2012 page still shows them the old way.

## 4. Field rules and changes I made

- **title** is the quoted title plus any parenthetical that is part of the DLC's own name. These are kept: `(Live)`, `(Live at Leeds)`, `(Live: Drop in the Park)`, `(Live from MTV Unplugged)`, `(Live at Reading)`, `(Original Version)`, `(Vault Edition)`, `(Take 2)`, `(South Park Version)`, `(RB3 Version)`, `(Remix)`, and in-title `(ft. …)`. rbdb's in-game metadata confirms these appear in the in-game titles.
- **I removed Wikipedia's own annotations, which are not part of any in-game title.** rbdb's in-game names and the Fandom list both leave them out.
  - `(Cover Version)`: 21 titles. Example: `"Fortunate Son" (Cover Version)` becomes `Fortunate Son`, while the 2010 master stays `Fortunate Son (Original Version)`.
  - `(Rock Band Re-Record)`: 17 titles (Jimmy Buffett ×3, Devo ×2, Styx ×3, Anvil ×2, Night Ranger ×2, Snoop Dogg ×3, EMF, Collective Soul).
  - `(Rock Band Mix)`: 5 titles (Snoop Dogg).
  - `(Alternate Studio Version)`: 1 title (James Gang "Walk Away").
  - The app therefore cannot tell from the title that these 44 tracks are covers or re-recordings. The `artist` field is always the original artist.
- `[Original Version]` became `(Original Version)` on 2 Iron Maiden titles, to match the in-game naming and the rest of the list.
- A stray trailing quote was fixed on `"Last Train to Clarksville" (Cover Version)"`.
- A curly apostrophe was made straight in Smash Mouth "Can't Get Enough of You Baby" (the only one in the list).
- **artist** is exactly as Wikipedia lists it. That includes `ft.` credits, "Styx/REO Speedwagon", "Elton John - Dua Lipa" and "Bachman–Turner Overdrive" with an en dash.
- **pack** is the "Single / Pack name" column; "Single" becomes `null`.
- **released** is Wikipedia's date, which by its stated convention is the first release on Xbox Live. PlayStation, Wii and European dates sometimes differ by a few days.
- **Duplicates:** there are none on artist + title + released. Rows for the same song released again on a different date are kept separately (24 songs, 48 rows):
  - 12 earlier DLC re-released in the RB4 "30-Song Mega Pack" (2016-04-05). They come from Harmonix 01, Freezepop 01, Rock Band Free 01 and singles.
  - 6 Queen "(RB3 Version)" re-releases (2010-12-07).
  - CCR, Rush and Iron Maiden covers alongside their original or Vault versions.
  - HourCast "Freakshow": Schick promo in 2011, store release in 2021.
  - The Barbazons "Bad Catholics": free promo 2015-11-11, store release 2016-08-09.
- **Sort order:** released, then artist, then title (case-insensitive).

## 5. Rows I included but flagged

All of these are in Wikipedia's regular DLC tables.

- **185 Rock Band Network songs re-released as official RB4 DLC.** Wikipedia's footnote reads "previously released as part of the Rock Band Network". By year: 2017: 10, 2018: 41, 2019: 56, 2020: 38, 2021: 30, 2023: 10. You asked to keep official ports like these.
- **3 "updated versions" of earlier RBN songs** in the Schick Promo Pack (2011-02-01): HourCast "Freakshow", Johnny Cooper "Don't Feel Like That Anymore", The Gracious Few "Appetite". These were only available through codes on Schick razor packaging.
- **"Rock Band Network Megamix 01"** by "Various Artists" (2010-08-31). This is a free medley made by Harmonix, not a real song, and the app may want to skip it when downloading.
- **44 songs only available with Rock Band Rivals** (the expansion itself or its Dec/Jan/Mar updates). Example: Steve Pardo "Super Beat Sports Big Baos Battle".
- **1,002 rows Wikipedia marks "no longer available for purchase".** They were still released DLC, so they stay.
- **Left out, as they are not DLC:** on-disc setlists, game exports (RB1/RB2/RB3/Lego/Green Day/Blitz), retail Track Packs, and RBN-only songs.

## 6. Differences between sources, and what I chose

In every case I kept Wikipedia's version.

### 6A. Wikipedia compared with the Fandom wiki (2007 to 2021-07-15)

After the clean-up in section 4, the 2,568 Fandom rows break down like this:
- 2,493 match a Wikipedia row exactly.
- 71 match a Wikipedia row but differ in spelling or date (listed below).
- 4 have no exact match, but each is a differently formatted copy of a Wikipedia row:
  - Fandom keeps "(Rock Band Re-Record)" on Devo "Girl U Want" and "Through Being Cool".
  - Fandom has "Anaïs Croze" where Wikipedia has "Anaïs".
  - Fandom has "Avicii feat. Aloe Blacc" where Wikipedia has "Avicii", for "Wake Me Up" (2016-12-29).

There are 49 Wikipedia rows inside Fandom's date range with no exact Fandom match:
- 4 are the counterparts of the format variants above.
- 3 are the Schick Promo Pack songs, and 1 is the RBN Megamix 01. Fandom leaves all 4 out.
- **41 are releases from 2015-11-09 to 2015-12-29**, which Fandom's out-of-date 2015 page is missing:
  - Audioslave, Godsmack and Linkin Park.
  - The Barbazons promo.
  - Ed Sheeran, Saint Raymond, Vance Joy and Walk the Moon.
  - Van Halen Hits 01 (6 songs).
  - Off the Charts 01 and 02 (10 songs).
  - Between the Buried and Me, Opeth and Symphony X.
  - U2 Essentials 01 (8 songs).
  - The 12/29 singles.

  Harmonix's weekly posts confirm all 41 except the free Barbazons promo (see 6B).
- The remaining 288 Wikipedia rows are dated after 2021-07-15, beyond what Fandom covers. Harmonix's blog checks those instead.

The 71 differences:

**Release date (5):**

| Song | Wikipedia | Fandom | Note |
|---|---|---|---|
| Foo Fighters "These Days" | 2013-01-08 | 2012-08-28 | Fandom uses the Rock Band Blitz soundtrack date |
| Queen "Death on Two Legs (Dedicated to...)" | 2013-02-05 | 2012-08-28 | same |
| Barenaked Ladies "One Week" | 2013-02-19 | 2012-08-28 | same |
| Harry Styles "Adore You" | 2020-07-16 | 2020-07-14 | Harmonix's weekly post agrees with Wikipedia |
| Of Monsters and Men "Wars" | 2020-07-16 | 2020-07-14 | same |

**Title wording (13), Wikipedia then Fandom:**

| Wikipedia | Fandom |
|---|---|
| "Shhh...." | "Shhh..." (rbdb's in-game title agrees with Wikipedia) |
| "Pigs in Zen" | "Pig's in Zen" |
| "Icarus - Borne on Wings of Steel (Live)" | "…Borne on the Wings…" |
| "All Star" | "All-Star" |
| "The Perfect Crime #2" | "# 2" |
| "California über alles" | "California Über Alles" |
| "A Tout le Monde" | "À Tout le Monde" |
| "Awful, Beautiful Life (RB3 Version)" | no comma |
| "Ridin' the Storm Out" | "Riding the Storm Out" |
| "You're Gonna Hear From Me" | "You're Gonna Hear It From Me" |
| "I Don't Wanna Be a Soldier Mama" | "I Don't Want To Be a Soldier Mama" |
| "5 Minutes Alone" | "Five Minutes Alone" |
| "2112: Overture, The Temples of Syrinx" | "…The Temple of Syrinx" |

**Title capitalization only (6):**
- Lookin' Out / out My Back Door
- Ridin' in / In My Chevy
- That's tha / Tha Homie
- Rain Is / is a Good Thing
- Fly by / By Night
- Come On / on Eileen

**Fandom formatting error (12):** Fandom has a stray footnote letter "a" at the end of all 12 Green Day *21st Century Breakdown* album titles.

**Artist names (21), Wikipedia then Fandom:**
- Panic! at the Disco / Panic at the Disco
- Old 97's / Old 97s
- James Gang / The James Gang
- WAR / War
- The J. Geils Band / J. Geils Band
- All-American Rejects / The All-American Rejects (×2; Wikipedia itself is inconsistent across the two rows)
- DragonForce / Dragonforce
- fun. / Fun.
- Babymetal / BABYMETAL
- Fitz and the / The Tantrums
- Jocelyn & / and Chris Arndt
- iwrestledabearonce / Iwrestledabearonce
- Sleeping With / with Sirens (×2)
- ORION / Orion
- AWOLNATION / Awolnation
- Falling In / in Reverse
- Mutemath / Mute Math (×2)
- P!nk / Pink

**"ft." against "feat." (14):** Robin Thicke, The Chainsmokers, Sia (×2), The Weeknd, Macklemore & Ryan Lewis, Seether, Jeff Williams (×3), AJR, Lil Nas X, Post Malone, Breaking Benjamin.

### 6B. Wikipedia compared with Harmonix's official blog (RB4 era, 1,095 rows)

**Do Wikipedia's songs appear in Harmonix's posts?** 1,083 of 1,095 rows were found by title and artist in an official post dated 3 days after to 45 days before the Wikipedia date. The other 12 rows are all accounted for:
- Linkin Park "Rebellion (ft. Daron Malakian)" and Pierce the Veil "King for a Day (ft. Kellin Quinn)": the posts write them without "(ft. …)". Found.
- The Barbazons "Bad Catholics" (2015-11-11): a free promo that no post mentions. Its 2016-08-09 store release is in the posts.
- Freezepop "Sprode" (30-Song Mega Pack): the post calls it "Super-Sprøde". rbdb's in-game title is "Sprode".
- Steve Pardo "Super Beat Sports Big Baos Battle" (2017-11-07, free): mentioned only in a 2018 roundup post.
- 30 Seconds to Mars "Rescue Me": the post says "Thirty Seconds to Mars".
- Andrew W.K. "Music Is Worth Living For": it sits in the "Week of 12/27/2018" post, but the 12/20 post says it came out early on 12/20. That agrees with Wikipedia's 2018-12-20.
- blink-182 "Anthem Part Two": the post says "Anthem Part 2".
- John Denver "Take Me Home, Country Roads" (2021-02-04): no weekly post. Harmonix's 2021 year-end blog confirms a February 2021 release, as "Take Me Home (Country Roads)".
- Hall & Oates "Rich Girl": the post says "Daryl Hall & John Oates".
- "The Maine, Taking Back Sunday, and Charlotte Sands": the post says "The Maine w/ Taking Back Sunday and Charlotte Sands".
- Billy Idol "White Wedding (Part 1)": the post says "White Wedding – Pt. 1".

**Release dates:** 925 rows were checked against the date in the title of a "DLC Week of M/D" post. There is no real disagreement. The 85 rows that are off are all explained:
- 2015–16 posts are titled with the Monday while the songs came out on the Tuesday.
- 2015-11-04 was a Wednesday release in the "Week of 11/2" post.
- The New Year's Eve 2016 pack came out 12/23 on Sony Europe and 12/29 on Xbox. Wikipedia uses 12/29.
- For the 30-Song Mega Pack and the Ozzfest meets Knotfest 2016 pack, the posts give PlayStation dates or contradict themselves.
- The Andrew W.K. early release described above.

**Are any of Harmonix's songs missing from Wikipedia?** I pulled 974 distinct `Artist – "Title"` list lines out of the DLC posts. Every one is in Wikipedia. The only differences are these spellings (Wikipedia kept):

| Wikipedia | Harmonix post |
|---|---|
| Sprode | Super-Sprøde |
| Synthesized | Synthesized (Inside Your Mind Mix) |
| Ace of Spades '08 | Ace of Spades |
| Stan Bush "The Touch" | "The Touch 2007" |
| Anthem Part Two | Anthem Part 2 |
| White Wedding (Part 1) | White Wedding – Pt. 1 |

### 6C. Wikipedia compared with rbdb.online (Nov 2016 snapshot)

All 1,855 non-disc rbdb entries match a Wikipedia row, so rbdb has no songs that Wikipedia lacks. Its differences, Wikipedia then rbdb:
- Mutemath / Mute Math (×2)
- TRUSTCompany / Trust Company
- "ft." / "feat." (Maroon 5, fun.)
- Platero y Tú "Hay Poco Rock N Roll" / "Hay Poco Rock & Roll"
- Elton John "Don't Let the Sun Go Down on Me" / "Don't Let the Sun Go Down"
- Pantera "Cowboys from Hell (Live from Monsters in Moscow Festival)" / "Cowboys From Hell (Live From Monsters In Moscow)"
- Juanes "Fíjate Bien": rbdb's copy contains a stray soft hyphen.

rbdb also dates "Moves Like Jagger" and "We Are Young" to the Blitz soundtrack (2012-08-28). Wikipedia gives their standalone DLC dates (2013-01-08 and 2012-12-30).

## 7. Limits

- Wikipedia is the only complete list. Coverage by the other sources:
  - 2007–2021 rows: checked against Fandom.
  - 2007 to Nov 2016 rows that work in RB4: checked against rbdb.
  - 2015–2024 rows: checked against Harmonix's own posts.
  - RB3-era rows (2010–2013) have only Fandom and rbdb, both of which come partly from fan-maintained data.
- The `year` field (the song's original year) was not checked against another source.
- Wii-only availability, platform-only packs and regional differences are not part of the schema and were ignored.
