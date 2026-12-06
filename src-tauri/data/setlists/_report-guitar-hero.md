# Guitar Hero setlist dataset: research report

Generated on 2026-12-05. The data covers 16 games, one JSON file each, in `src-tauri/data/setlists/`.

## Method

- **Primary source:** English Wikipedia ("List of songs in ..." pages, or the game article where no list page exists). Raw wikitext was fetched and the tables were parsed by script.
- **Second source:** the Guitar Hero Fandom wiki (guitarhero.fandom.com): each game's `/Setlist` page and the `Downloadable Content` page, fetched through the MediaWiki API. The output was compared with it by script, song by song.
- **Third source, spot check:** Gaming Nexus, on the GH5 National Anthem pack.
- **Two-source check:** every song in every output list (disc and DLC) is listed by both Wikipedia and Fandom. A few use a different spelling in one source; those are listed per game below. No song is backed by one source only.
- **Caveat:** many Fandom tables were clearly copied from, or kept in sync with, Wikipedia. Their agreement confirms the transcription, but it is not fully independent evidence.

## Conventions

- **Artist and title:** Wikipedia's form is used.
  - For WaveGroup and Steve Ouimette covers, the original artist is used.
  - "(as made famous by ...)" and "(inspired by ...)" credits are removed.
  - Version tags outside the real title are stripped: (Live), (Cover), (Co-Op), (... Remix), (GH Version), (Vault Version), (Pop Mix). Every stripped tag is listed per game.
  - Parentheticals that belong to the title are kept, e.g. "Sowing Season (Yeah)", "Damned If I Do Ya (Damned If I Don't)", "Love Bites (So Do I)".
- **year:** Wikipedia's year, with two exceptions.
  - Songs that Wikipedia itself documents as re-recorded for the game get their original release year. Each override is listed below.
  - Live recordings keep the year Wikipedia gives, which can be the year of the live recording rather than the studio original.
- **section:**
  - The in-game tier or venue name as Wikipedia gives it. Where a game has separate guitar and band careers, the guitar (single-player) career is used, except Guitar Hero: Metallica and Band Hero, whose Wikipedia tables only give the band career.
  - "Encore" markers are removed.
  - Boss battles get " (Boss Battle)".
  - Co-op-only songs (GH3) get the prefix "Co-op Career: ".
  - Platform- or region-exclusive songs say so in parentheses.
  - The disc list is ordered by Wikipedia's tier sort keys; bonus songs come last.
- **bonus:** true for store, Vault or unlockable bonus songs. Boss battles and co-op-only songs are false, and their section names them.
- **released:** the date Wikipedia displays (ISO format). Where its hidden sort key disagrees, the displayed text wins; every such case is listed. Singles have `pack: null`.
- **Duplicates:** no list has a duplicate (artist + title). Some songs appear in both the disc and DLC lists of one game, by design: the GH3 Boss Battle Pack and the World Tour co-op duels.

## Counts

| id | Game | disc | of which bonus | dlc |
|---|---|---:|---:|---:|
| gh1 | Guitar Hero | 47 | 17 | 0 |
| gh2 | Guitar Hero II | 74 | 26 | 24 |
| gh80s | Guitar Hero Encore: Rocks the 80s | 30 | 0 | 0 |
| gh3 | Guitar Hero III: Legends of Rock | 73 | 25 | 68 |
| gha | Guitar Hero: Aerosmith | 42 | 11 | 0 |
| ghwt | Guitar Hero World Tour | 86 | 0 | 158 |
| ghm | Guitar Hero: Metallica | 52 | 0 | 0 |
| ghsh | Guitar Hero Smash Hits | 48 | 0 | 0 |
| gh5 | Guitar Hero 5 | 85 | 0 | 164 |
| bh | Band Hero | 65 | 0 | 9 |
| ghvh | Guitar Hero: Van Halen | 47 | 0 | 0 |
| ghwor | Guitar Hero: Warriors of Rock | 93 | 0 | 84 |
| ghl | Guitar Hero Live | 42 | 0 | 0 |
| ghot | Guitar Hero: On Tour | 31 | 1 | 0 |
| ghotd | Guitar Hero On Tour: Decades | 35 | 3 | 0 |
| ghotmh | Guitar Hero On Tour: Modern Hits | 40 | 0 | 0 |
| **total** | | **890** | | **507** |

Grand total: **1397** entries (890 disc + 507 DLC).

## gh1: Guitar Hero (2005)

- **Counts:** disc 47 (bonus 17), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero>, <https://guitarhero.fandom.com/wiki/Guitar_Hero/Setlist>

**Notes and decisions**

- Disc = 30 career songs (6 tiers) + 17 store bonus songs. No DLC exists for this game.
- All 30 career songs are WaveGroup covers; the original artist is used, per the dataset rules.
- Not included: "Graveyard Shift" (Gurney) and "Trippolette" (Andrew Buch). Both are on the disc but Wikipedia says they can only be reached with a cheat device (GameShark, Action Replay and similar), so they are not normally playable.
- Bonus song "The Breaking Wheel" is credited to "Artillery" as in both sources (the band later renamed itself Breaking Wheel).

**Overrides and normalisations applied**

- Override title for "Take it Off": 'Take it Off' -> 'Take It Off' (capitalisation as used by Fandom and the Wikipedia GH2 DLC table).
- Override title for "Fire it Up": 'Fire it Up' -> 'Fire It Up' (capitalisation as used by Fandom).

**Version tags stripped from titles:** "Spanish Castle Magic" (instrumental).

**Comparison with Fandom**

- Song count (disc): Fandom 47 vs output 47.
- (disc) Same song, different title or credit: used Joan Jett & the Blackhearts - "I Love Rock 'n Roll"; Fandom has Joan Jett & the Blackhearts - "I Love Rock & Roll".
- (disc) Same song, different title or credit: used Judas Priest - "You've Got Another Thing Comin'"; Fandom has Judas Priest - "You Got Another Thing Comin'".
- (disc) Title spelling: used "Thunder Kiss '65" (Wikipedia); Fandom has "Thunder Kiss 65".
- (disc) Artist for "Spanish Castle Magic": used "The Jimi Hendrix Experience"; Fandom has "Jimi Hendrix".
- Capitalisation-only differences (Wikipedia form used): "Smoke on the Water" vs Fandom "Smoke On The Water"; "More Than a Feeling" vs Fandom "More Than A Feeling"; "Symphony of Destruction" vs Fandom "Symphony Of Destruction"; "Ace of Spades" vs Fandom "Ace Of Spades"; "Behind the Mask" vs Fandom "Behind The Mask"; "Fly on the Wall" vs Fandom "Fly On The Wall".

## gh2: Guitar Hero II (2006)

- **Counts:** disc 74 (bonus 26), DLC 24.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero_II>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_II/Setlist>, <https://guitarhero.fandom.com/wiki/Downloadable_Content>

**Notes and decisions**

- Disc = 48 career songs (the Xbox 360 setlist; the PS2 has 40) + 26 bonus songs (24 on both platforms plus 2 Xbox 360-only).
- Xbox 360-only career songs: "Billion Dollar Babies"; "Dead!"; "Hush"; "Life Wasted"; "Possum Kingdom"; "Rock and Roll, Hoochie Koo"; "Salvation"; "The Trooper". Xbox 360-only bonus songs: "Drink Up" and "Kicked to the Curb" (the section says so). Platform exclusivity comes from the Wikipedia tier columns and Fandom's PS2?/Xbox 360? columns.
- Sections and order use the Xbox 360 tier layout. The PS2 tiers differ for many songs.
- DLC = the 24 Xbox 360 downloadable songs. This includes "Guitar Hero Track Pack 1-4" (12 Guitar Hero 1 songs re-released as Xbox Live downloads for GH2). They are real downloadable content for this game, not retail track-pack discs, so they are kept. Remove them if your "track-pack re-releases are not DLC" rule was meant to cover them.
- Pack "Guitar Hero Indie Label Pack" is the first of two indie packs (Wikipedia hides a sort suffix " I"). The second is "Guitar Hero Indie Label Pack II".
- "Stop" is the GH2 title in both sources (the real title is "Stop!", which Smash Hits uses).

**Comparison with Fandom**

- Song count (disc): Fandom 74 vs output 74.
- Song count (dlc): Fandom 24 vs output 24.
- (disc) Title spelling: used "Rock and Roll, Hoochie Koo" (Wikipedia); Fandom has "Rock and Roll Hoochie Koo".
- Year differences (Wikipedia, or a documented original year, used): "Rock and Roll, Hoochie Koo": 1973 (used) vs Fandom 1970; "Beast and the Harlot": 2006 (used) vs Fandom 2005; "Six": 2006 (used) vs Fandom 2005.
- Capitalisation-only differences (Wikipedia form used): "Sweet Child o' Mine" vs Fandom "Sweet Child O' Mine"; "Ex's And Oh's" vs Fandom "Ex's and Oh's".

## gh80s: Guitar Hero Encore: Rocks the 80s (2007)

- **Counts:** disc 30 (bonus 0), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/Guitar_Hero_Encore:_Rocks_the_80s>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_Encore:_Rocks_the_80s/Setlist>

**Notes and decisions**

- Disc = 30 career songs (6 tiers). The game has no bonus songs and no DLC.
- Most songs are WaveGroup covers; the original artist is used.
- Both sources list Poison's song as "Ain't Nothin' But a Good Time" for this game, so that is used. The real title is "Nothin' but a Good Time", which ghsh.json uses.

**Comparison with Fandom**

- Song count (disc): Fandom 30 vs output 30.
- Year differences (Wikipedia, or a documented original year, used): "I Wanna Rock": 1984 (used) vs Fandom 2004.

## gh3: Guitar Hero III: Legends of Rock (2007)

- **Counts:** disc 73 (bonus 25), DLC 68.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero_III:_Legends_of_Rock>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_III:_Legends_of_Rock/Setlist>, <https://guitarhero.fandom.com/wiki/Downloadable_Content>

**Notes and decisions**

- Disc = 42 single-player career entries (39 songs + 3 boss battles) + 6 co-op-career-only songs + 25 bonus songs (24 store bonus songs + "Through the Fire and Flames") = 73.
- Boss battles are listed with "(Boss Battle)" in the section: "Guitar Battle vs. Tom Morello", "Guitar Battle vs. Slash", and the Lou battle. Wikipedia lists the Lou battle as "The Devil Went Down to Georgia" (Steve Ouimette, "inspired by The Charlie Daniels Band"); Fandom lists it as "Guitar Battle vs. Lou". The Wikipedia title is used and the "inspired by" credit is dropped from the artist.
- Co-op-only songs have sections such as "Co-op Career: 1. Getting a Band Together".
- DLC = 68 entries, including the "Boss Battle Pack" (3 playable versions of the boss songs, which also appear in the disc list) and the 11-song "Death Magnetic" album. Death Magnetic also appears in ghwt.json because it was released for both games. "Halo Theme MJOLNIR Mix" was Xbox 360-only and "The End Begins (to Rock)" was PS3-only (Wikipedia notes).
- Artist for "The End Begins (to Rock)": "Gerard Marino" (Wikipedia, the composer) was used; Fandom has "God of War II". Treat this one as uncertain: the game may display the source title instead.
- "Putting Holes in Happiness" is the Nick Zinner remix; the remix tag was stripped from the title.

**Overrides and normalisations applied**

- Override year for "Anarchy in the U.K.": 2007 -> 1976 (Wikipedia lists 2007, the year of the re-recording made for GH3; original single 1976).
- Override year for "Cult of Personality": 2007 -> 1988 (Wikipedia lists 2007, the year of the re-recording made for GH3; original release 1988).

**Version tags stripped from titles:** "Putting Holes in Happiness" (Nick Zinner Remix); "Rock of Ages" (Live); "Photograph" (Live); "Problems" (Live at Brixton).

**Comparison with Fandom**

- Song count (disc): Fandom 73 vs output 73.
- Song count (dlc): Fandom 68 vs output 68.
- (disc) Same song, different title or credit: used Steve Ouimette - "The Devil Went Down to Georgia"; Fandom has Steve Ouimette / ("Inspired by The Charlie Daniels Band") - "Guitar Battle vs. Lou".
- (dlc) Artist for "The Devil Went Down to Georgia": used "Steve Ouimette"; Fandom has "Steve Ouimette / ("As made famous by Charlie Daniels Band")".
- (dlc) Artist for "The End Begins (to Rock)": used "Gerard Marino"; Fandom has "God of War II".
- Year differences (Wikipedia, or a documented original year, used): "The Seeker": 1970 (used) vs Fandom 1971; "Anarchy in the U.K.": 1976 (used) vs Fandom 2007; "Cult of Personality": 1988 (used) vs Fandom 2007; "Helicopter": 2004 (used) vs Fandom 2005; "Dream On": 1973 (used) vs Fandom 2007.
- Capitalisation-only differences (Wikipedia form used): "Hit Me with Your Best Shot" vs Fandom "Hit Me With Your Best Shot"; "Rock You Like a Hurricane" vs Fandom "Rock You Like A Hurricane"; "I Am Murloc" vs Fandom "I am Murloc".

## gha: Guitar Hero: Aerosmith (2008)

- **Counts:** disc 42 (bonus 11), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero:_Aerosmith>, <https://guitarhero.fandom.com/wiki/Guitar_Hero:_Aerosmith/Setlist>

**Notes and decisions**

- Disc = 31 career entries (6 tiers, including the "Guitar Battle vs. Joe Perry" boss battle) + 11 Vault songs = 42. The game has no DLC.
- The Vault includes "Joe Perry Guitar Battle", the unlocked play version of the boss track. Wikipedia's prose says "41 songs", which counts the boss track once, but both tables list both entries, so both are kept.
- There are two "Walk This Way" entries: Aerosmith featuring Run-D.M.C. (1986, career) and the 1975 Aerosmith original (Vault). They differ by artist, so neither is a duplicate.
- Covers (original artist used): "All Day and All of the Night" (The Kinks) and "All the Young Dudes" (Mott the Hoople) are WaveGroup covers. "Hard to Handle" (The Black Crowes) and "Personality Crisis" (New York Dolls) are Steve Ouimette covers.
- Artist for "Always on the Run": "Lenny Kravitz and Slash" (Wikipedia) was used; Fandom has "Lenny Kravitz feat. Slash".
- Wikipedia says four Aerosmith songs were re-recorded for the game, and it gives their original years. Fandom gives the re-recording years (2007/2008). The Wikipedia years were kept.

**Overrides and normalisations applied**

- Override title for "Guitar Battle vs Joe Perry": 'Guitar Battle vs Joe Perry' -> 'Guitar Battle vs. Joe Perry' (punctuation as on Fandom and in GH3 naming style).
- Normalised section name "2. First Taste Of Success (Max's Kansas City)" -> "2. First Taste of Success (Max's Kansas City)" for "No Surprize" (inconsistent spelling in source).

**Comparison with Fandom**

- Song count (disc): Fandom 42 vs output 42.
- (disc) Artist for "Always on the Run": used "Lenny Kravitz and Slash"; Fandom has "Lenny Kravitz feat. Slash".
- Year differences (Wikipedia, or a documented original year, used): "Make It": 1973 (used) vs Fandom 2008; "Movin' Out": 1973 (used) vs Fandom 2008; "Dream On": 1973 (used) vs Fandom 2007; "Mama Kin": 1973 (used) vs Fandom 2008.
- Capitalisation-only differences (Wikipedia form used): "Always on the Run" vs Fandom "Always On The Run".

## ghwt: Guitar Hero World Tour (2008)

- **Counts:** disc 86 (bonus 0), DLC 158.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero_World_Tour>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_World_Tour/Setlist>, <https://guitarhero.fandom.com/wiki/Downloadable_Content>

**Notes and decisions**

- Disc = 84 songs + 2 guitar duels (Ted Nugent, Zakk Wylde; section marked "(Boss Battle)") = 86, all on-disc with no bonus songs. Sections use the Guitar career venues.
- DLC = 158 songs, matching Wikipedia's statement that 152 of the 158 World Tour DLC songs are forward-compatible. This includes:
  - "Death Magnetic" (11 songs). Released 2008-09-12 for GH3 and available to World Tour at launch, so it appears in both gh3.json and ghwt.json.
  - The "Boss Battle Track Pack" (co-op versions of the two duels; the "(Co-Op)" tag was stripped).
- "Hillbilly Deluxe (song)" is a Wikipedia link-text error; it is "Hillbilly Deluxe" (as on Fandom).
- Spelling choices: "Foxy Lady" (Wikipedia) was used over "Foxey Lady" (Fandom; the US release spelling). "Chalk Dust Torture" (Wikipedia) was used over "Chalkdust Torture" (Fandom).
- Release date for the Country Rock Track Pack: Wikipedia's displayed text says 2009-01-08 but its hidden sort key says 2009-01-09. 2009-01-08 was used.
- Years overridden for songs re-recorded for the game: Kick Out the Jams, Overkill and Pretty Vacant (see the year overrides below).

**Overrides and normalisations applied**

- Override year for "Kick Out the Jams": 2008 -> 1969 (Wikipedia lists 2008, the year the instruments were re-recorded for the game; original release 1969).
- Override year for "Pretty Vacant": 2007 -> 1977 (Wikipedia lists 2007, the year of the re-recording used in the game; original release 1977).
- Override year for "Overkill": 2008 -> 1979 (Wikipedia lists 2008, the year of the re-recording made for the game; original release 1979).
- Override title for "Hillbilly Deluxe (song)": 'Hillbilly Deluxe (song)' -> 'Hillbilly Deluxe' (Wikipedia link-text artefact; Fandom lists "Hillbilly Deluxe").

**Version tags stripped from titles:** "About a Girl" (Unplugged Live); "On the Road Again" (Live); "Demolition Man" (Live); "Sweet Home Alabama" (Live); "Purple Haze" (Live); "Jessie's Girl" (Cover); "Ted Nugent Guitar Duel" (Co-Op); "Zakk Wylde Guitar Duel" (Co-Op); "Fire" (Live at Woodstock); "Low" (Travis Barker Remix); "Carolina" (Live); "Foxy Lady" (Live at Woodstock); "Cadillac Solitario" (Live); "Sample in a Jar" (Live); "Down with Disease" (Live); "Chalk Dust Torture" (Live).

**Comparison with Fandom**

- Song count (disc): Fandom 86 vs output 86.
- Song count (dlc): Fandom 158 vs output 158.
- (dlc) Same song, different title or credit: used Jimi Hendrix - "Foxy Lady"; Fandom has Jimi Hendrix - "Foxey Lady".
- (disc) Artist for "The Kill": used "Thirty Seconds to Mars"; Fandom has "30 Seconds to Mars".
- (disc) Artist for "The Wind Cries Mary": used "The Jimi Hendrix Experience"; Fandom has "Jimi Hendrix".
- (disc) Title spelling: used "Re-Education (Through Labor)" (Wikipedia); Fandom has "Re-Education Through Labor".
- (dlc) Title spelling: used "Chalk Dust Torture" (Wikipedia); Fandom has "Chalkdust Torture".
- Year differences (Wikipedia, or a documented original year, used): "You're Gonna Say Yeah!": 2006 (used) vs Fandom 2005; "One Way or Another": 1978 (used) vs Fandom 1979; "Kick Out the Jams": 1969 (used) vs Fandom 2008; "Lazy Eye": 2006 (used) vs Fandom 2007; "Pretty Vacant": 1977 (used) vs Fandom 2007; "Sweet Home Alabama": 1973 (used) vs Fandom 1974; "Scream Aim Fire": 2008 (used) vs Fandom 2007; "Overkill": 1979 (used) vs Fandom 2008; "Rock and Roll Band": 1976 (used) vs Fandom 1978; "Hot Blooded": 1978 (used) vs Fandom 1976; "Jessie's Girl": 1981 (used) vs Fandom 1978; "No Rain": 1992 (used) vs Fandom 1981; "1979": 1995 (used) vs Fandom 1996; "Por la Boca Vive el Pez": 2006 (used) vs Fandom 2008; "Commotion": 1969 (used) vs Fandom 1975; "What Have You Done": 2007 (used) vs Fandom 2008; "Carolina": 2001 (used) vs Fandom 2008; "We Are the Champions": 1977 (used) vs Fandom 1978; "Fat Bottomed Girls": 1978 (used) vs Fandom 1979; "Debaser": 1989 (used) vs Fandom 2008; "Monkey Gone to Heaven": 1989 (used) vs Fandom 2008; "The Sad Punk": 1991 (used) vs Fandom 2008; "Panic Switch": 2009 (used) vs Fandom 2008; "On Broken Glass": 2009 (used) vs Fandom 2008; "Dez Moines": 2009 (used) vs Fandom 2008; "Stop and Stare": 2007 (used) vs Fandom 2008; "Everything's Magic": 2007 (used) vs Fandom 2008; "Look Good in Leather": 2009 (used) vs Fandom 2008; "The Touch": 2007 (used) vs Fandom 2008; "The Bitter End": 2003 (used) vs Fandom 2008; "Cadillac Solitario": 1989 (used) vs Fandom 2008; "Adrenalina": 2007 (used) vs Fandom 2008; "Number with No Name": 2009 (used) vs Fandom 2008; "Shimmer & Shine": 2009 (used) vs Fandom 2008; "Fly One Time": 2009 (used) vs Fandom 2008; "Sample in a Jar": 1994 (used) vs Fandom 2008; "Down with Disease": 1995 (used) vs Fandom 2008; "Chalk Dust Torture": 1994 (used) vs Fandom 2008; "Linoleum": 1994 (used) vs Fandom 1991; "NJ Legion Iced Tea": 2009 (used) vs Fandom 2008; "Bomb the World": 2009 (used) vs Fandom 2008; "I Am the Arsonist": 2009 (used) vs Fandom 2008; "Cherry Cola": 2006 (used) vs Fandom 2008; "I Only Want You": 2004 (used) vs Fandom 2008; "All the World Is Mad": 2009 (used) vs Fandom 2008; "Young Cardinals": 2009 (used) vs Fandom 2008; "The Martyr": 2009 (used) vs Fandom 2008; "I'm Shipping Up to Boston": 2005 (used) vs Fandom 2008; "New Wave": 2007 (used) vs Fandom 2008; "Camel's Night Out": 1996 (used) vs Fandom 2008; "The Silence Is Deafening": 2009 (used) vs Fandom 2008; "Nothing All the Time": 2009 (used) vs Fandom 2008; "I'll Never Know": 2009 (used) vs Fandom 2008; "Dueling Banjos": 2009 (used) vs Fandom 2008.
- Capitalisation-only differences (Wikipedia form used): artist "Eagles" vs Fandom "The Eagles"; "Por la Boca Vive el Pez" vs Fandom "Por La Boca Vive El Pez".

## ghm: Guitar Hero: Metallica (2009)

- **Counts:** disc 52 (bonus 0), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero:_Metallica>, <https://guitarhero.fandom.com/wiki/Guitar_Hero:_Metallica/Setlist>

**Notes and decisions**

- Disc = 49 songs on all platforms + 3 Death Magnetic songs on the PS2/Wii discs only (Broken, Beat & Scarred; Cyanide; My Apocalypse; section "9. The Stone Nightclub (PS2/Wii disc only)") = 52.
- Sections are band-career tiers; Wikipedia gives no single-player tiers.
- DLC = empty. Wikipedia: "no new downloadable content was released for the game". Death Magnetic tracks bought for GH3 or World Tour on PS3/360 carry over; they are listed under gh3 and ghwt.
- Ace of Spades and Evil were re-recorded for the game; their original years are used.
- "Dyers Eve" (the official title, used by Wikipedia) was kept; Fandom has "Dyer's Eve".

**Overrides and normalisations applied**

- Override year for "Ace of Spades": 2008 -> 1980 (Wikipedia lists 2008, the year of the re-recording made for the game; original release 1980).
- Override year for "Evil": 2008 -> 1983 (Wikipedia lists 2008, the year of the re-recording made for the game; original release 1983).

**Version tags stripped from titles:** "Turn the Page" (Live); "Mommy's Little Monster" (Live).

**Comparison with Fandom**

- Song count (disc): Fandom 52 vs output 52.
- (disc) Title spelling: used "Dyers Eve" (Wikipedia); Fandom has "Dyer's Eve".
- Year differences (Wikipedia, or a documented original year, used): "Ace of Spades": 1980 (used) vs Fandom 2008; "Evil": 1983 (used) vs Fandom 2008.
- Capitalisation-only differences (Wikipedia form used): "Fight Fire With Fire" vs Fandom "Fight Fire with Fire".

## ghsh: Guitar Hero Smash Hits (2009)

- **Counts:** disc 48 (bonus 0), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/Guitar_Hero_Smash_Hits>, <https://guitarhero.fandom.com/wiki/Guitar_Hero:_Smash_Hits/Setlist>

**Notes and decisions**

- Disc = 48 re-charted songs from GH1, GH2, Encore, GH3 and Aerosmith (master recordings). No DLC exists for this game.
- "Cowboys from Hell" and "Unsung" are live recordings; the "(Live)" and "(Live in Chicago)" tags were stripped. "Cult of Personality" (the GH3 re-recording) uses its original year, 1988. "Freya" is a re-recording; Wikipedia's year, 2006, was kept.

**Overrides and normalisations applied**

- Override year for "Cult of Personality": 2007 -> 1988 (Wikipedia lists 2007, the year of the GH3 re-recording reused here; original release 1988).

**Version tags stripped from titles:** "Unsung" (Live in Chicago); "Cowboys from Hell" (Live).

**Comparison with Fandom**

- Song count (disc): Fandom 48 vs output 48.
- (disc) Same song, different title or credit: used Joan Jett and the Blackhearts - "I Love Rock 'n Roll"; Fandom has Joan Jett and the Blackhearts - "I Love Rock & Roll".
- Year differences (Wikipedia, or a documented original year, used): "Cult of Personality": 1988 (used) vs Fandom 2007.

## gh5: Guitar Hero 5 (2009)

- **Counts:** disc 85 (bonus 0), DLC 164.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero_5>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_5/Setlist>, <https://guitarhero.fandom.com/wiki/Downloadable_Content>, <https://www.gamingnexus.com/FullNews/Get-select-National-Anthems-for-free-for-Guitar-Hero-5Band-Hero/Item18086.aspx>

**Notes and decisions**

- Disc = 85 songs. GH5 has no unlockable bonus songs; all songs are in career.
- DLC = 164 songs, the shared GH5/Band Hero library. It includes the 9 Band Hero-focused songs, which also appear in bh.json. Imports and exports from earlier games are not DLC and are excluded.
- Excluded: "Marcha Real (GH version)" (Steve Ouimette). Fandom lists it in the National Anthem Track Pack with the release date "Unreleased"; Wikipedia does not list it. Gaming Nexus (June 8, 2010) names only five anthems: England, France, Italy, Germany and the USA.
- National anthems: the "(GH Version)" tag was stripped, giving "God Save the Queen", "La Marseillaise" and so on. The artist is Steve Ouimette.
- Uncertain year: Spacehog "In the Meantime". Wikipedia gives 2007 and Fandom gives 1996 (the song first came out in 1995/96). The game may use a later recording, so Wikipedia's 2007 was kept. Check this if original years matter.
- Release dates where Wikipedia's displayed text and hidden sort key disagree: the OneRepublic pack (text 2009-12-10, key 12-12) and Pop 1 Track Pack (text 2010-06-29, key 06-22). The displayed text was used both times; the Pop 1 date also matches the date in the URL of the guitarhero.com announcement that Fandom cites (2010-06-29).
- "Damned If I Do Ya (Damned If I Don't)" keeps its parenthetical, which is part of the real title. Fandom shortens it to "Damned If I Do Ya".

**Version tags stripped from titles:** "Woman From Tokyo" ('99 Remix); "Lithium" (Live); "No One to Depend On" (Live); "Lust for Life" (Live); "Do You Feel Like We Do?" (Live); "Scatterbrain" (Live); "The Spirit of Radio" (Live); "Prodigal Son" (Live); "You Gotta Move" (Live); "Under My Thumb" (Live); "I'm Free" (Live); "(I Can't Get No) Satisfaction" (Live); "Show Me the Way" (Live); "Sweet Home Alabama" (Live); "God Save the Queen" (GH Version); "Il Canto degli Italiani" (GH Version); "La Marseillaise" (GH Version); "Lied der Deutschen" (GH Version); "The Star-Spangled Banner" (GH Version); "Damned If I Do Ya (Damned If I Don't)" (Live).

**Comparison with Fandom**

- Song count (disc): Fandom 85 vs output 85.
- Song count (dlc): Fandom 165 vs output 164.
- (dlc) Same song, different title or credit: used All Time Low - "Damned If I Do Ya (Damned If I Don't)"; Fandom has All Time Low - "Damned If I Do Ya".
- (dlc) Listed on Fandom but not used: Steve Ouimette - "Marcha Real".
- (disc) Title spelling: used "Wannabe in L.A." (Wikipedia); Fandom has "Wannabe In LA".
- (disc) Title spelling: used "Saturday Night's Alright for Fighting" (Wikipedia); Fandom has "Saturday Night's Alright (For Fighting)".
- (dlc) Title spelling: used "From the Blue/Point of No Return/T.T.R.T.S" (Wikipedia); Fandom has "From the Blue/Point of No Return/TTRTS".
- (dlc) Artist for "Attack": used "Thirty Seconds to Mars"; Fandom has "30 Seconds To Mars".
- (dlc) Artist for "From Yesterday": used "Thirty Seconds to Mars"; Fandom has "30 Seconds To Mars".
- (dlc) Artist for "Kings and Queens": used "Thirty Seconds to Mars"; Fandom has "30 Seconds To Mars".
- (dlc) Title spelling: used "The Take Over, the Breaks Over" (Wikipedia); Fandom has "The Take Over, The Break's Over".
- (dlc) Title spelling: used "Dear Maria, Count Me In" (Wikipedia); Fandom has "Dear Maria Count Me In".
- (dlc) Artist for "Just Dance": used "Lady Gaga featuring Colby O'Donis"; Fandom has "Lady Gaga (feat. Colby O'Donis)".
- Year differences (Wikipedia, or a documented original year, used): "Shout It Out Loud": 1976 (used) vs Fandom 2007; "In the Meantime": 2007 (used) vs Fandom 1996; "Ring of Fire": 1963 (used) vs Fandom 1987; "Everything Is Everything": 2005 (used) vs Fandom 2004; "Plush": 1993 (used) vs Fandom 1992; "Crazy Little Thing Called Love": 1979 (used) vs Fandom 1980; "Southtown": 2000 (used) vs Fandom 1999; "Boom": 2002 (used) vs Fandom 2001.
- Capitalisation-only differences (Wikipedia form used): "All Along the Watchtower" vs Fandom "All Along The Watchtower"; "Sympathy for the Devil" vs Fandom "Sympathy For The Devil"; artist "Queen and David Bowie" vs Fandom "Queen & David Bowie"; "Sex on Fire" vs Fandom "Sex On Fire"; "Send a Little Love Token" vs Fandom "Send A Little Love Token"; "Dancing with Myself" vs Fandom "Dancing With Myself"; "You Give Love a Bad Name" vs Fandom "You Give Love A Bad Name"; "In the Meantime" vs Fandom "In The Meantime"; "You and Me" vs Fandom "You And Me"; "Make It wit Chu" vs Fandom "Make It Wit Chu"; "Sultans of Swing" vs Fandom "Sultans Of Swing"; "Hungry Like the Wolf" vs Fandom "Hungry Like The Wolf"; "Lonely Is the Night" vs Fandom "Lonely Is The Night"; "Bring the Noise 20XX" vs Fandom "Bring The Noise 20XX"; "Ring of Fire" vs Fandom "Ring Of Fire"; "Bullet with Butterfly Wings" vs Fandom "Bullet With Butterfly Wings"; "We're an American Band" vs Fandom "We're An American Band"; "No One to Depend On" vs Fandom "No One To Depend On"; "Six Days a Week" vs Fandom "Six Days A Week"; artist "Tom Petty and the Heartbreakers" vs Fandom "Tom Petty & The Heartbreakers"; "2 Minutes to Midnight" vs Fandom "2 Minutes To Midnight"; "Lust for Life" vs Fandom "Lust For Life"; "Done with Everything, Die for Nothing" vs Fandom "Done With Everything, Die For Nothing"; "The Spirit of Radio" vs Fandom "The Spirit Of Radio"; "Somewhere in the World It's Midnight" vs Fandom "Somewhere In The World It's Midnight"; "How to Handle a Rope" vs Fandom "How To Handle A Rope"; "Show Me the Way" vs Fandom "Show Me The Way"; "Lay It on the Line" vs Fandom "Lay It On The Line"; "I Was Made for Lovin' You" vs Fandom "I Was Made For Lovin' You"; "A Classic Case of Transference" vs Fandom "A Classic Case Of Transference"; "All the Right Moves" vs Fandom "All The Right Moves"; "Harder to Breathe" vs Fandom "Harder To Breathe"; "The Kids Don't Stand a Chance" vs Fandom "The Kids Don't Stand A Chance"; "Twilight of the Thunder God" vs Fandom "Twilight Of The Thunder God"; "Kings and Queens" vs Fandom "Kings And Queens"; "Sooner or Later" vs Fandom "Sooner Or Later"; "Until the End" vs Fandom "Until The End"; "Give Me a Sign" vs Fandom "Give Me A Sign"; "Losing a Whole Year" vs Fandom "Losing A Whole Year"; "All the Small Things" vs Fandom "All The Small Things"; "Requiem for a Dying Song" vs Fandom "Requiem For A Dying Song"; "We Got the Beat" vs Fandom "We Got The Beat"; "This Ain't a Scene, It's an Arms Race" vs Fandom "This Ain't A Scene, It's An Arms Race"; "Into the Void" vs Fandom "Into The Void"; "Take the Money and Run" vs Fandom "Take The Money And Run"; "Livin' on the Edge" vs Fandom "Livin' On The Edge"; "Love in an Elevator" vs Fandom "Love In An Elevator"; "Between the Lines" vs Fandom "Between The Lines"; "Welcome to My Nightmare" vs Fandom "Welcome To My Nightmare"; "Somebody to Love" vs Fandom "Somebody To Love"; "Sound of Madness" vs Fandom "Sound Of Madness"; "The Taste of Ink" vs Fandom "The Taste Of Ink"; "The Bird and the Worm" vs Fandom "The Bird And The Worm"; "Pork and Beans" vs Fandom "Pork And Beans"; "Island in the Sun" vs Fandom "Island In The Sun"; "Symphony of Destruction" vs Fandom "Symphony Of Destruction"; "Youth of the Nation" vs Fandom "Youth Of The Nation".

## bh: Band Hero (2009)

- **Counts:** disc 65 (bonus 0), DLC 9.
- **Sources:** <https://en.wikipedia.org/wiki/Band_Hero>, <https://guitarhero.fandom.com/wiki/Band_Hero/Setlist>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_5/Setlist>

**Notes and decisions**

- Disc = 65 console songs, in the order of Wikipedia's career "Order" column. The Nintendo DS version of Band Hero has a different setlist (45 songs across regions) and is not included.
- DLC = the 9 songs Wikipedia says were "released with specific focus on Band Hero". All 9 also appear in the Fandom GH5/Band Hero DLC table. Band Hero has no DLC library of its own: every GH5 DLC song (gh5.json, 164) is playable in Band Hero, and those songs are not repeated here.
- "Love Story" (Pop Mix) and "I Want You to Want Me" (Live): the version tags were stripped.

**Version tags stripped from titles:** "Love Story" (Pop Mix); "I Want You to Want Me" (Live).

**Comparison with Fandom**

- Song count (disc): Fandom 65 vs output 65.
- Song count (dlc): Fandom 165 vs output 9.
- (disc) Title spelling: used "Oh, Pretty Woman" (Wikipedia); Fandom has "Oh Pretty Woman".
- (dlc) Artist for "Just Dance": used "Lady Gaga featuring Colby O'Donis"; Fandom has "Lady Gaga (feat. Colby O'Donis)".
- Year differences (Wikipedia, or a documented original year, used): "Hang Me Up to Dry": 2007 (used) vs Fandom 2006; "She Will Be Loved": 2004 (used) vs Fandom 2002; "Walking on Sunshine": 1985 (used) vs Fandom 1983; "Kung Fu Fighting": 1974 (used) vs Fandom 1976; "Black Horse and the Cherry Tree": 2005 (used) vs Fandom 2006; "Gasoline": 2008 (used) vs Fandom 2007.
- Capitalisation-only differences (Wikipedia form used): "Hang Me Up to Dry" vs Fandom "Hang Me Up To Dry"; "Do You Really Want to Hurt Me" vs Fandom "Do You Really Want To Hurt Me"; "Bring Me to Life" vs Fandom "Bring Me To Life"; "Lips of an Angel" vs Fandom "Lips Of An Angel"; artist "The Go-Go's" vs Fandom "Go-Go's"; "I Heard It Through the Grapevine" vs Fandom "I Heard It Through The Grapevine"; "Pictures of You" vs Fandom "Pictures Of You"; "Take Back the City" vs Fandom "Take Back The City"; "Love Is a Battlefield" vs Fandom "Love Is A Battlefield"; "In a Big Country" vs Fandom "In A Big Country"; "I Want You to Want Me" vs Fandom "I Want You To Want Me"; "Walking on Sunshine" vs Fandom "Walking On Sunshine"; "Angels of the Silences" vs Fandom "Angels Of The Silences"; "Take a Picture" vs Fandom "Take A Picture"; "Turn Off the Light" vs Fandom "Turn Off The Light"; "Picture to Burn" vs Fandom "Picture To Burn"; "You Belong with Me" vs Fandom "You Belong With Me"; "Black Horse and the Cherry Tree" vs Fandom "Black Horse And The Cherry Tree"; "Just a Girl" vs Fandom "Just A Girl"; artist "The Mighty Mighty Bosstones" vs Fandom "Mighty Mighty Bosstones"; "Harder to Breathe" vs Fandom "Harder To Breathe".

## ghvh: Guitar Hero: Van Halen (2009)

- **Counts:** disc 47 (bonus 0), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/Guitar_Hero:_Van_Halen>, <https://guitarhero.fandom.com/wiki/Guitar_Hero:_Van_Halen/Setlist>

**Notes and decisions**

- Disc = 47 songs (25 Van Halen songs + 3 Eddie Van Halen guitar solos + 19 guest acts); sections are Guitar career venues. No DLC was released for this game.
- "Hang 'Em High": the curly apostrophe in Wikipedia was changed to a straight one.

**Comparison with Fandom**

- Song count (disc): Fandom 47 vs output 47.
- No differences in titles, artists or years.

## ghwor: Guitar Hero: Warriors of Rock (2010)

- **Counts:** disc 93 (bonus 0), DLC 84.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero:_Warriors_of_Rock>, <https://guitarhero.fandom.com/wiki/Guitar_Hero:_Warriors_of_Rock/Setlist>, <https://guitarhero.fandom.com/wiki/Downloadable_Content>

**Notes and decisions**

- Disc = 93 songs (Quest mode chapters, including the 7-part "2112" and the 3 Megadeth "Battle With The Beast" songs). DLC = 84 songs.
- Section names were normalised: Wikipedia spells "7. Lars Umlaut" once without umlauts. The encore markers on the Megadeth tier were removed.
- "Cherry Bomb" was re-recorded for the game; its original year, 1976, is used. "No More Mr. Nice Guy" (also re-recorded) already has its original year, 1973, on Wikipedia.
- Fandom gives re-recording or live years for several songs where Wikipedia gives original years (Graduate, Renegade, Pour Some Sugar on Me, (You Can Still) Rock in America, Sharp Dressed Man, Free Ride, Move It On Over). Wikipedia was used.
- "Speeding" is listed as "(Vault Version)"; the tag was stripped.
- The Slash DLC songs keep the artist credits as the game shows them, e.g. "Slash (With M. Shadows)".

**Overrides and normalisations applied**

- Override year for "Cherry Bomb": 2010 -> 1976 (Wikipedia lists 2010, the year of the re-recording made for Warriors of Rock; original release 1976).
- Normalised section name "7. Lars Umlaut" -> "7. Lars Ümlaüt" for "Ties That Bind" (inconsistent spelling in source).
- Normalised section name "10. Battle With The Beast Battle" -> "10. Battle With The Beast" for "This Day We Fight!" (inconsistent spelling in source).
- Normalised section name "10. Battle With The Beast Final" -> "10. Battle With The Beast" for "Sudden Death" (inconsistent spelling in source).

**Version tags stripped from titles:** "Re-Ignition" (Live); "Paranoid" (Live); "Sharp Dressed Man" (Live); "Move It On Over" (Live); "Call Me the Breeze" (Live); "Pour Some Sugar on Me" (Live); "Speeding" (Vault Version).

**Comparison with Fandom**

- Song count (disc): Fandom 93 vs output 93.
- Song count (dlc): Fandom 84 vs output 84.
- (disc) Title spelling: used "Holy Wars... The Punishment Due" (Wikipedia); Fandom has "Holy Wars… The Punishment Due".
- (dlc) Title spelling: used "Was It Worth It?" (Wikipedia); Fandom has "Was It Worth It".
- Year differences (Wikipedia, or a documented original year, used): "Cherry Bomb": 1976 (used) vs Fandom 2010; "Graduate": 1997 (used) vs Fandom 2009; "Free Ride": 1972 (used) vs Fandom 1997; "No More Mr. Nice Guy": 1973 (used) vs Fandom 2010; "Sharp Dressed Man": 1983 (used) vs Fandom 2007; "Move It On Over": 1978 (used) vs Fandom 1995; "Call Me the Breeze": 1974 (used) vs Fandom 1976; "Renegade": 1978 (used) vs Fandom 2009; "Pour Some Sugar on Me": 1987 (used) vs Fandom 2009; "(You Can Still) Rock in America": 1983 (used) vs Fandom 2009.
- Capitalisation-only differences (Wikipedia form used): "Theme from Spiderman" vs Fandom "Theme From Spiderman"; artist "Ramones" vs Fandom "The Ramones"; "Tones of Home" vs Fandom "Tones Of Home"; "Listen to Her Heart" vs Fandom "Listen To Her Heart"; artist "Tom Petty and the Heartbreakers" vs Fandom "Tom Petty & The Heartbreakers"; "Burnin' for You" vs Fandom "Burnin' For You"; artist "The Edgar Winter Group" vs Fandom "Edgar Winter Group"; "Money for Nothing" vs Fandom "Money For Nothing"; "Rockin' in the Free World" vs Fandom "Rockin' In The Free World"; "Children of the Grave" vs Fandom "Children Of The Grave"; "2112 Pt. 2 – The Temples of Syrinx" vs Fandom "2112 Pt. 2 – The Temples Of Syrinx"; "Hard to See" vs Fandom "Hard To See"; "Feels Like the First Time" vs Fandom "Feels Like The First Time"; artist "George Thorogood and the Destroyers" vs Fandom "George Thorogood & The Destroyers"; "Call Me the Breeze" vs Fandom "Call Me The Breeze"; "Pour Some Sugar on Me" vs Fandom "Pour Some Sugar On Me"; "(You Can Still) Rock in America" vs Fandom "(You Can Still) Rock In America"; "Setting Fire to Sleeping Giants" vs Fandom "Setting Fire To Sleeping Giants"; "Black Widow of La Porte" vs Fandom "Black Widow Of La Porte"; "Fury of the Storm" vs Fandom "Fury Of The Storm"; "If You Want Peace... Prepare for War" vs Fandom "If You Want Peace... Prepare For War"; "Fell on Black Days" vs Fandom "Fell On Black Days"; "Burden in My Hand" vs Fandom "Burden In My Hand"; "Blow Up the Outside World" vs Fandom "Blow Up The Outside World"; "Burning in the Skies" vs Fandom "Burning In The Skies"; "Waiting for the End" vs Fandom "Waiting For The End"; "Wretches and Kings" vs Fandom "Wretches And Kings"; "Nothing to Say" vs Fandom "Nothing To Say"; artist "Slash (With M. Shadows)" vs Fandom "Slash (With M.Shadows)"; "Welcome to the Black Parade" vs Fandom "Welcome To The Black Parade"; "What's the Frequency, Kenneth?" vs Fandom "What's The Frequency, Kenneth?"; "Sex and Candy" vs Fandom "Sex And Candy"; "Rock and Roll All Nite" vs Fandom "Rock And Roll All Nite"; "We've Got a Situation Here" vs Fandom "We've Got A Situation Here"; "Downfall of Us All" vs Fandom "Downfall Of Us All"; "Head Like a Hole" vs Fandom "Head Like A Hole"; "Wings of a Butterfly" vs Fandom "Wings Of A Butterfly"; "Parade of the Dead" vs Fandom "Parade Of The Dead"; "World on Fire" vs Fandom "World On Fire"; "She's a Genius" vs Fandom "She's A Genius"; "Sad to Know" vs Fandom "Sad To Know"; "Savor the Kill" vs Fandom "Savor The Kill"; "Beyond the Life You Know" vs Fandom "Beyond The Life You Know".

## ghl: Guitar Hero Live (2015)

- **Counts:** disc 42 (bonus 0), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_Guitar_Hero_Live>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_Live/Setlist>

**Notes and decisions**

- Disc = the 42 on-disc GH Live songs only (GHTV excluded). Order and show/venue come from Fandom's sort keys, because the Wikipedia table has no in-game order. Section = show and stage, e.g. "Rock the Block: The Ledges".
- Featured artists were moved from the title into the artist field: "Bangarang (ft. Sirah)" became Skrillex featuring Sirah, "Bangarang". "King for a Day (ft. Kellin Quinn)" became Pierce the Veil featuring Kellin Quinn, "King for a Day".
- DLC = empty. GH Live had no traditional DLC; all post-launch songs went to GHTV.

**Overrides and normalisations applied**

- Moved featured artist out of title: "Bangarang (ft. Sirah)" -> artist "Skrillex featuring Sirah", title "Bangarang".
- Moved featured artist out of title: "King for a Day (ft. Kellin Quinn)" -> artist "Pierce the Veil featuring Kellin Quinn", title "King for a Day".

**Comparison with Fandom**

- Song count (disc): Fandom 42 vs output 42.
- (disc) Same song, different title or credit: used Skrillex featuring Sirah - "Bangarang"; Fandom has Skrillex - "Bangarang (ft. Sirah)".
- (disc) Same song, different title or credit: used Pierce the Veil featuring Kellin Quinn - "King for a Day"; Fandom has Pierce the Veil - "King for a Day (ft. Kellin Quinn)".

## ghot: Guitar Hero: On Tour (2008)

- **Counts:** disc 31 (bonus 1), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_the_Guitar_Hero:_On_Tour_series>, <https://guitarhero.fandom.com/wiki/Guitar_Hero:_On_Tour/Setlist>

**Notes and decisions**

- Disc = 31 songs, the union of two regional discs. The NA/UK/AUS/JPN/NL version has 25 career songs + 1 bonus; the European version replaces some of them. Songs that are not on the North American disc have "(European version only)" in the section.
- Several songs are covers; the "(Cover)" tags were stripped and the original artist kept.

**Version tags stripped from titles:** "Black Magic Woman" (Cover); "Hit Me with Your Best Shot" (Cover); "I Know a Little" (Cover); "Jet Airliner" (Cover); "La Grange" (Cover); "Pride and Joy" (Cover); "Rock and Roll All Nite" (Cover); "Youth Gone Wild" (Cover).

**Comparison with Fandom**

- Song count (disc): Fandom 31 vs output 31.
- (disc) Title spelling: used "I Am Not Your Game Boy" (Wikipedia); Fandom has "I Am Not Your Gameboy".
- Year differences (Wikipedia, or a documented original year, used): "Rock the Night": 1986 (used) vs Fandom 1985.

## ghotd: Guitar Hero On Tour: Decades (2008)

- **Counts:** disc 35 (bonus 3), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_the_Guitar_Hero:_On_Tour_series>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_On_Tour:_Decades/Setlist>

**Notes and decisions**

- Disc = 35 songs, the union of the North American, European and UK/NL/Australian versions. Songs missing from the North American version have the regions they appear in, in the section. Sections are the decade tiers (1. Modern ... 5. 1970s, then Bonus).
- Fandom's artist names for several European-version songs end in a stray "e" ("Finleye", "Survivore" and so on). This is a typo on Fandom; Wikipedia's names are used.
- "Sweet Home Alabama" is the live version; Wikipedia gives 1976.

**Overrides and normalisations applied**

- Override title for "We Are The Champions": 'We Are The Champions' -> 'We Are the Champions' (capitalisation, matching the GH World Tour DLC listing).

**Version tags stripped from titles:** "Sweet Home Alabama" (Live).

**Comparison with Fandom**

- Song count (disc): Fandom 35 vs output 35.
- (disc) Artist for "Diventerai Una Star": used "Finley"; Fandom has "Finleye".
- (disc) Artist for "Estrella Polar": used "Pereza"; Fandom has "Perezae".
- (disc) Artist for "Ready, Set, Go!": used "Tokio Hotel"; Fandom has "Tokio Hotele".
- (disc) Artist for "Everything is Everything": used "Phoenix"; Fandom has "Phoenixe".
- (disc) Artist for "You Can't Stop Me": used "Guano Apes"; Fandom has "Guano Apese".
- (disc) Artist for "Some Might Say": used "Oasis"; Fandom has "Oasise".
- (disc) Artist for "Eye of the Tiger": used "Survivor"; Fandom has "Survivore".
- Capitalisation-only differences (Wikipedia form used): "Crushcrushcrush" vs Fandom "crushcrushcrush"; "The Take Over, the Breaks Over" vs Fandom "The Take Over, The Breaks Over"; "I Believe in a Thing Called Love" vs Fandom "I Believe In A Thing Called Love"; "Everything is Everything" vs Fandom "Everything Is Everything"; "You Give Love a Bad Name" vs Fandom "You Give Love A Bad Name"; "Eye of the Tiger" vs Fandom "Eye Of The Tiger"; "One Way or Another" vs Fandom "One Way Or Another"; "Rock and Roll Band" vs Fandom "Rock And Roll Band"; "We Are the Champions" vs Fandom "We Are The Champions".

## ghotmh: Guitar Hero On Tour: Modern Hits (2009)

- **Counts:** disc 40 (bonus 0), DLC 0.
- **Sources:** <https://en.wikipedia.org/wiki/List_of_songs_in_the_Guitar_Hero:_On_Tour_series>, <https://guitarhero.fandom.com/wiki/Guitar_Hero_On_Tour:_Modern_Hits/Setlist>

**Notes and decisions**

- Disc = 40 songs, the union of the North American, European and UK versions. Region-exclusive songs are marked in the section.

**Comparison with Fandom**

- Song count (disc): Fandom 40 vs output 40.
- Year differences (Wikipedia, or a documented original year, used): "Always Where I Need to Be": 2008 (used) vs Fandom 2007; "The Metal": 2006 (used) vs Fandom 2005.
