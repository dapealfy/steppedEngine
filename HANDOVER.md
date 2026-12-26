# Handover: chapter 1

For a new conversation with Claude. Written on 2026-12-24, brought up to date on the morning of 2026-12-25 and, by a session in the cloud, later that day.

**To start, the user only has to say:** "Read HANDOVER.md and go on with chapter 1."

Read in this order: this file, then [docs/chapter-1.md](docs/chapter-1.md) (the script, with every spoken line), [docs/filming.md](docs/filming.md) (how a scene is made without touching the code) and [docs/voice-rafael.md](docs/voice-rafael.md) (how Rafael speaks). [STORY.md](STORY.md) is the whole story, [PROGRESS.md](PROGRESS.md) has all commands, measurements and known problems. What the user likes and does not like is in the memory of this project and loads by itself.

## What the user asked for

In their own words, on 24 December:

- "once youre done with it, continue with the chapter 1 story, please create anything needed (places, things to use, wear, holds), look for free assets but if theres none, utilize meshy ai (dont use tripo, the credit is exhausted already) and please just create one asset for each things you need so its cheaper"
- "make the money system, it should called as rusos rather than rupiah, so then make rydego really reflect with the money.. i think we should utilize some rydego side mission as well tho to get money"
- "for the phone, i want it to be activated by using up arrow on keyboard, and we can move between menu using wasd (when phone is activated) and i need rafael to hold his phone when we activate the phone.. make the phone ui looks like ios"
- "in the phone there will be camera app, contact app, pamer app (make it still in development for now), rydego app, settings (to change the phone wallpaper), club manager (should be there when its chapter 2.. so the club can be managed in this app)"
- "the phone should not display like iphone yaa.. i dont want iphone, just ios like, and the phone should just a simple 18:9 phone with bezel over the top and bottom"
- "anyway for money system, please make it as K in the suffix, so let say 50,000K 200K, something like that"
- "check and test everything in a new session instead, lets move to a new convo"
- Later that day, about what stands on the screen: "please remove the F to get on and stuff, also the text should be smaller, and only one.. the text currently have title and subtitle i just want a subtitle"
- On 25 December, after playing part A: "this animation is weird, fix it on the cutscene" (he washed his hands at the pier), "the camera position when on car or bike should be first person when opening phone, and when being a passenger in rydego should be in first person as well", "lights from streetlight, car, bike should reflect on whatever, npc, trees, and stuff so it feels like a real source of light, what i mean is shadow, theres no shadow", "i dont like the money design, it looks so fake, use like real money looks instead, we can use similar but different indonesian rupiah", "the rain in the game come too often, we should make it at least 1 time in 2 in game days and it should only happen for 2-5 min", "please add sun in the game, it should be like real sun seen on earth, you can follow watch dogs 2 design of sun", "i need a message app, so every message i can see it from there", "i take rydego bike right, but in the contacts i have bu tini as well which should not be the case", "please remove the km/h when inside the vehicle", "the minimap should me hidden as well unless the player set a marker or running the rydego driver, and it should show together with the money balance when tapping down arrow", and "regardless of the character.. the whole story should use english only ... but the one we made already no need to change.. only for the story after chapter 1 part A".
- About the plane in the first scene: "we can skip the step, just moving on with other first.. i let u know when to start the plane fix". **Leave the plane alone until the user says so.**

## Where things stand

| What | State |
| --- | --- |
| The prologue with all corrections of 24 December | **in the game.** The user has not said anything about this version yet |
| Money with a K, the phone, RydeGo rides and jobs | **in the game, looked at and repaired,** and since then made anew after the user's wishes: see below |
| Places of chapter 1 | **in the game**: Warung Komang with a room behind it, the cinema Bioskop Utara, the pawnshop Gadai Jaya and the boat ramp where the car sinks. Looked at by day and night, walked through, measured (22 to 35 ms a frame) |
| Chapter 1, part A: the ticket, the warung, the first jobs, the room | **in the game**, from `window` to `supper`. The user played it on 25 December and sent the corrections above. Whoever isn't in `npcs.pack` yet is played by somebody similar: `STAND_INS` in [actor.rs](crates/play/src/crowd/actor.rs) |
| What the user asked for on 25 December | **in the game:** the hand-washing at the pier (a low step at the water, calm sea there), first person with the phone out in vehicles, also as a passenger, the Messages app, only the driver he rode with in his contacts, no km/h, the small map only with a mark of his own, a RydeGo job or the down arrow, rain about once in two days of the game for two to five minutes, a sun in the sky, lamps and headlights that throw shadows, new banknotes. |
| Chapter 1, part B, mission 4: the car in the sea | **in the game**, parts `dark`, `sink` and `shelf`. Whoever had reached the old end `free` goes on at `dark` |
| Chapter 1, part B, mission 5: crates on the pier | **in the game**, parts `pier`, `rusli`, `crates`, `paid` and `lex` |
| Chapter 1, part B, mission 6 and part C | written: [docs/chapter-1.md](docs/chapter-1.md) and [chapter-1-lines.json](assets/story/chapter-1-lines.json). Not filmed; their places stand |
| Voices | Gede, Ibu Komang and Kadek speak Indonesian in part A. From mission 4 on everybody speaks English: all 42 lines of missions 4 to 6 are recorded (Rafael, Rusli and Lex; `sink`, `shelf`, `pier`, `lex` and `utara`). Nobody has listened to them yet, and whoever recorded them did not trust `pier_1`, `pier_4`, `sink_1`, `utara_1` and `utara_13`. Darma, Nadia and Yosep's mother are only described in [cast.py](scripts/voices/cast.py) |
| What to do, on the screen | one small line at the lower edge, and no keys. Those are written where the mouse rests on "Play" and in the "Story" menu of the studio |

## Done: check and test everything

Done in the evening of 24 December. Every row was looked at in the running game. With the new phone and the places in, the app's tests, those of the picture, packs, sound and tools, those of the changed code and clippy pass. **The large run of all tests of the island, the houses and Play was stopped by the user and has not run since**: ask before starting it.

```
cargo test --release --lib --no-fail-fast -p studio-core -p studio-town -p studio-play        # not run since the phone came in
cargo test --release --no-fail-fast -p terrain-studio --bins
cargo test --release --no-fail-fast -p studio-render -p studio-assets -p studio-sound -p studio-mcp
cargo clippy --release --workspace --all-targets
```

| What | Found and repaired |
| --- | --- |
| Ordering a ride | The driver often did not come: long red lights, and cars that the player had left standing blocked everybody. Now they drive around those, look for a free place at the kerb, don't wait forever at a light, and write if they can't get closer. 16 of 16 arrive in 17 to 30 s. Riding by bike and by car, paying, skipping with Space and getting off work |
| Phone | Made anew after the user's wishes: he holds it in his hand and one sees it through his eyes, its thumb rests on the side button, the arrow keys do everything, W A S D walk and drive on, holding down puts it away. RydeGo and RydeGo Driver are two apps with maps of their own, any place can be chosen on the large map, and whatever comes in is a small card at the bottom right. Money, wallpaper and pictures are kept after a restart |
| Camera | The selfie showed his arm and not his face, and in a car the roof: repaired on foot, in cars, at night. The album could not be opened at all: the right arrow does it. The new click still has to be heard by the user |
| RydeGo jobs | At the harbour, where the prologue ends, and far away from shops there was never any work: it looks further away now, says how far each stop is, and in the mountains that there is none. People walk up to his vehicle to hand it over |
| Money | 80K for the scooter, 18K and 54K to Merak. If he has not enough he is told the price and how to earn it; before, nothing happened. Always whole thousands, with a sign of their own |
| Walking | After a pause he sometimes stood still with the key held down (3 of 216 ways to go on): gone. In small rooms the camera went into the walls: it comes closer now |
| Signs | Burger 55K, ice cream 35K, rental 80K / 200K / 400K, harbour 2K / 3K / 6K / 15K: all of them are there and can be read |
| End of the prologue | The help line with its arrow is there, and no longer runs into the line below it |
| Speed | 26 ms by day, 29.5 ms at night, 22 to 35 ms at the new places; the phone in his hand costs nothing that one could measure |

Small things that are known: in the scene where Bobby digs, his left forearm is slightly inside his belly; there are small round clouds in the harbour scene; white shoes are bright at night; nothing can be bought in the store yet.

## Then: parts B and C of chapter 1

First ask what the user thinks of part A. Then make part B simple, let the user play it, and make it better afterwards: the user prefers that to a long wait.

### What part A has left behind

- **Parts.** They stand in one table in [part.rs](crates/play/src/story/part.rs), with id, title, what comes next and what he wears. `roam` is playing without a mission, at the end of what there is; whatever comes next goes in before it. A saved game that says `free` goes on at `dark`. Every chapter has a film and a file of lines of its own, [chapter-1.json](assets/story/chapter-1.json) for this one.
- **Errands with steps** ([errand.rs](crates/play/src/story/errand.rs)): arriving, earning, having enough; messages while he is on his way; somebody he `meets`; going to bed, which lets the night pass and saves. Scenes pay with `pays`. All words of the files are in [docs/filming.md](docs/filming.md).
- **Places.** Their marks are in [marks.json](assets/story/marks.json): `harbour.*`, `komang.*`, `utara.*`, `gadai.*` and `sinks.*`. What opens, shuts or is lit in them is a member of the cast with a number from 0 to 1, as `{"who": "letters.utara", "stand": "utara.front", "lit": 1}`:

| Name | Without the story |
| --- | --- |
| `door.komang` | opens by itself for whoever comes within 1.5 m |
| `door.utara`, `door.utara.back` | shut: nobody gets into the cinema unless the story opens them |
| `letters.utara` | dark |
| `shutter.gadai` | open; one gets through above 0.8 |
| `berth` | the ferry lies at the pier; with `open` it leaves, and at 1 it is gone |

### What is missing for them

1. **In the story engine:** steps that count jobs, several places in any order, and talking to somebody he looks for. Made on 25 December: Bobby's car rolls into the sea and sinks (`glide` of `car`), he carries things with both hands and can drop them (`carries` in a step), and a step can ask for Bobby's car (`drives`). [docs/filming.md](docs/filming.md) has the words.
2. **Voices.** Listen to the first samples of each new person before all lines are spoken. It needs the whole Mac while it speaks. Rafael's own voice never changes and he never whispers. Never use the voices of macOS.

```
target/speech/bin/python scripts/voices/story.py target/speech/model --minutes 5.5
target/speech/bin/python scripts/voices/story.py --choose
target/release/prepare-assets story
```

3. **People:** Rusli, Pak Darma, Yosep's mother, Lex and Nadia. For movements see `scripts/character/acts/make.py`, for clothes and faces `scripts/character/npcs/cast.py` with `cast.json`: Ibu Komang and Kadek are made from people in the streets there. Everybody with a name must also stand in `CAST` in [crowd.rs](crates/assets/src/crowd.rs), and everybody who speaks in `CAST` of [cast.py](scripts/voices/cast.py). The tables in [docs/chapter-1.md](docs/chapter-1.md#what-it-needs) list all of them, and the movements and things.
4. **Scenes,** written as JSON, looked at as sheets of small pictures, corrected, and only then with sound. Part A is the example.

The copies of the conversations before are still in `/private/tmp/claude-501/s/331023426196/scratchpad` and take up a lot of room. Ask the user before deleting them.

## Meshy

Meshy is there as a plugin (the skill `meshy-3d-generation`) and, since 25 December, as a connector of its own. It has not been used yet: no model was made, and nothing was spent. Rusli and Lex are made from the people of the streets.

- The user wants it cheap: **one model for each thing, no variants**, and only what cannot be found for free or built in Blender. **Never Tripo**, its credit is used up.
- Look at the balance first, and tell the user what is going to be made and what it costs before the first model.
- Likely candidates, after everything else has been tried: the faces of **Lex** and **Nadia Sol**, who are Europeans and seen from very close, and Nadia's short silver dress. Rusli and Pak Darma can be made from the people in the streets, as Ibu Komang, Kadek and Pak Gede were.
- A thing goes into the game with `scripts/props/make.py add NAME FILE.glb high=1.2 turn=90`, then `prepare-assets props`. For people see the top of `scripts/character/npcs/models.py`.
- Write every model into [ASSETS.md](ASSETS.md) and `assets/sources.json`: where it comes from and what one may do with it.

## How to work here

- **Build:** `CARGO_INCREMENTAL=0 cargo build --release -p terrain-studio`. **Play from a part:** `target/release/terrain-studio --story door`. **Pictures of a scene:** `target/release/terrain-studio --screenshot sheet.png --story field --every 1.5 --size 640x268`. More in [PROGRESS.md](PROGRESS.md#commands).
- **The Mac has 8 GB of memory and one GPU.** Never run two heavy things at once, and only measure speed when nothing else runs and the Mac is cool: when hot it draws at two thirds of its speed.
- **Others work in the same folder:** other Claude sessions, Codex and the user's own game. Never `git stash`, `reset` or `checkout` files, never close the user's game, and do not build a half-finished state into the shared `target`. Nothing is committed since milestone 9, and nobody asked for it.
- **Tools from the last conversation** are in `assets/downloads/handover/tools` (git ignores that folder). `zsh assets/downloads/handover/tools/setup.sh FOLDER` puts them into a folder outside of the project:
  - `sync` makes copies of the project that need no room on the disk, for working and building beside each other, and merges them back line by line.
  - `heavy` lets heavy jobs wait for each other.
  - `film/look.sh`, `try.sh`, `live.sh`, `pace.sh` make sheets of pictures of scenes and measure their speed; `film/patches/lib.py` replaces exact pieces of text in files.
  - `motions/acts.py` shows recorded movements from several sides.
- The session "Car model replacement from Sketchfab" stopped in the middle; its unfinished work is in this folder as well.
- Tests and lint run once, at the end of a piece of work. Every picture is looked at before the user is told that something is right, people from the side as well.

## Rules of the user that are easy to forget

- Money is called rusos and is written with a K: 200K, 268K, 50,000K, always whole thousands. Never Rs or Rp. On the screen the K has two lines at its sides: in the code `written` in [purse.rs](crates/play/src/purse.rs) does that, and texts of the film get it by themselves; spoken lines say the number in words. What he has shows only when it changes, on the phone, and after a tap on the down arrow.
- The phone is worked with the arrow keys alone, so that he can walk on meanwhile. All that is written on it is in English. Only what does something is on it: no numbers of people, no settings without use.
- Whatever comes in (messages, calls, orders) is a small card at the bottom right, never a whole page.
- Names are invented; no real place on Bali and no real brand is named or shown.
- Nothing marks the way in the world. Only the map shows where to go. A mission begins when one arrives, or finds the person indoors.
- Everything that is said has a subtitle. **From chapter 1, mission 4 on, everybody in the story speaks English**, whoever they are; what was made before (the prologue and part A, where Rafael speaks Indonesian with Indonesians) stays, and so do the voices of people in the streets.
- With the phone out he looks through his own eyes: on his feet, at a wheel, on a saddle and as a passenger of RydeGo. Without it the camera stays behind the vehicle. No speed is shown. The small map is only there with a mark of his own, during a RydeGo job, and for a few seconds after a tap on the down arrow, together with his money. Every message can be read again in the Messages app.
- Lamps throw shadows, the sun is a small blinding disc, and it rains about once in two days of the game, for two to five minutes.
- Banknotes look like real money, in the manner of rupiah notes, but of an invented bank.
- At least 25 frames a second everywhere.
- People move like real people: no crouching, no fidgeting, no weightless walking.
- Answer the user in short, simple English.

## Made in the cloud on 25 December

A session without the Mac did this. It had no `npcs.pack`, no club, no voices and no graphics card, so **what is marked with a star still has to be looked at or heard on the Mac.**

| What | State |
| --- | --- |
| Pamer | **in the game**, with a Home and a Feed tab, photos and short clips, and comments that the player only reads. People around him upload selfies, sights and crashes with pictures taken in the running game \*; an archive and the promotions of the island's businesses lie in `assets/pamer`, all made from pictures of the game. See the entry in [PROGRESS.md](PROGRESS.md) and [pamer.rs](crates/app/src/play/pamer.rs) |
| Underpass at the airport | The physics cut the ground elsewhere than the picture did: a ledge across the lanes stopped cars, and behind it one fell through. Both follow the same rule now, and a test moves boxes as large as a car and a truck along every lane (`land/tunnel_tests.rs`) |
| Flicker and wrong shadows on the prologue's car | Two causes found and repaired, see "Shadows on a car" in [PROGRESS.md](PROGRESS.md). \* Tests prove that the shadow maps keep still; nobody has seen the ride. In films all four maps are drawn in every frame now, so measure one with `STORY_PACE` |
| Movements of mission 6 | Nine acts: Lex `claps`, `airs`, `presents`, `heart`, `deals`, `pockets`, Rafael `seats`, `deals`, `gives`. Where the two stand is in `scripts/character/acts/deal.py`; [docs/filming.md](docs/filming.md) lists them. \* Only seen on simple figures. After fetching these files run `prepare-assets acts` |
| Sounds of mission 6 | `clap`, `wings`, `hall`, `cups` in `scripts/story/effects.py`. \* Checked by their numbers only. Make them with `scripts/story/score.py clap wings hall cups`, then `prepare-assets story` |
| Kadek's armpits, Udin's collar and cuffs, Ibu Komang's clothes, Rusli's stubble | **not begun**: their models are only on the Mac |

## The rest of chapter 1, made in the cloud on 25 December

The user asked: "Film mission 6 and go on with chapter 1, without new voice lines … we need all things finish in chapter 1." So missions 6 to 9 can be played from Lex's message to the end of the chapter, **with subtitles only where nothing is recorded**. The session had no `npcs.pack`, no voices and no graphics card: it could look at empty rooms and things, **not at a single scene with its people, and it heard nothing.** Everything below has to be looked at on the Mac.

The parts, in their order after `lex` (`terrain-studio --story NAME` begins at one):

| Part | What it is |
| --- | --- |
| `coffee` | A message from an unknown number. Fetch two iced coffees at Warung Komang, bring them to the cinema |
| `utara` | Scene, lines `utara_1` to `15` (recorded): the clap, the hole in the roof, the seats, half of everything, a handshake |
| `half`, `rent` | Bring 250K to Lex (over at once for whoever has it); scene with `utara_16`, `17`, he pays 250K |
| `speakers`, `gadai` | Go to the pawnshop; scene with `gadai_1` to `15`: the gold under glass, Bobby's watch, the telephone |
| `gently` | Drive Pak Darma's pickup with the loudspeakers to the cinema; every hard knock costs 50K |
| `stage` | Carry both loudspeakers from the pickup onto the stage, as the crates |
| `poster`, `walls` | Scene with `poster_1` to `4`; put up six posters on six walls in any order, all on the map, and come back |
| `pot` | Scene with `poster_5` to `7`: Ibu Komang and her pot; the strings of lamps come on |
| `nine` | Scene with `night_1` to `9`: three guests, the call to Kadek, a headlight, the hall full, the lights go out |
| `fuse`, `rice` | With a torch to the fuse box beside the stage; scene with `rice_1` to `6`: Ibu Komang's rice cooker took the house down |
| `nadia`, `dawn` | Scenes with `nadia_1` to `7` and `dawn_1` to `7`; he gets 1,175K |
| `yosep` | Scene with `yosep_1` to `6`, then black with `last_1`, `2`, the gong, and "End of Chapter 1" |
| `roam` | He wakes in his room, and Macanraja is his |

**What the engine has learned** ([docs/filming.md](docs/filming.md) explains the words): steps that end on the scooter (`rides`), with knocks that cost money (`fragile`), with things put up at several places in any order (`posts`), with pulls at something (`pulls`), and things in his hands from a step on (`holds`); scenes that pay him (`earns`); extras who dance and who only come with a later shot; the scooter from the yard stands where the story needs it and carries what he had in his hands; six riders' scooters in front of the cinema on its night. New things are a poster, a bucket and a brush, two loudspeakers, Lex's desk, strings of lamps, two iced coffees and the cups of a night ([gig.rs](crates/town/src/gig.rs)), all built in code: no model was bought.

**All lines of missions 7 to 9 are English now** (`gadai_*`, `poster_5` to `7`, `night_4` to `9`, `yosep_*`), as the user wants it from mission 4 on. None of missions 7 to 9 is recorded: their length is guessed from their text.

**What is missing, in the order in which it matters:**

1. **Nobody has seen it.** Every camera was placed by the measures of the buildings and never looked through with people in the picture. Look at each scene with `--screenshot sheet.png --story utara --every 1.5` and so on, and expect to move cameras. In the cloud every scene was looked at once, in small pictures every five seconds, with Rafael alone in them. Seen and good: the hall with its screen, stage and puddle; Rafael walking, counting the seats and looking up at the roof; the gold and the watch through the bars of the pawnshop; the desk on the stage, the strings of lamps lit and dark, the headlight in the street; the cups at dawn; the generator, where he bends down in the light of his torch and pulls three times, and the count goes up. Cameras that cut off heads in `utara`, `rent`, `gadai` and `poster` were moved, and those new places have not been looked at again. The foyer has pillars: the camera of `poster` may need another place. Every shot that looks at somebody who was not there (Lex, Darma, Komang, Nadia) could not be judged at all. The poster walls were not looked at: that run was lost when the machine restarted.
2. **People without looks or movements of their own.** Pak Darma and Nadia are played by somebody from the streets (`GUESTS` in [actor.rs](crates/play/src/crowd/actor.rs)); Yosep's mother and Ratna are only heard. There is no dog. Rafael brushes a poster onto a wall (`pastes`) and pulls the cord (`yanks`) with movements of his own, made in the cloud and seen there only from behind: run `prepare-assets acts` to have them. Nobody has a movement for: painting a poster on the floor, playing records at the desk, looking through a magnifying glass, lying on the stage with a hand held out (Lex lies as somebody who was knocked down), laying the watch on the counter. They stand and speak instead.
3. **Sounds that are written and not made:** `brush` for a poster, `cord_1` and `cord_2` for the generator, and `bigroom`, the big version of Lex's piece from the same record as `bigroom_tape`. Make them with `scripts/story/score.py brush cord_1 cord_2 bigroom`, then `prepare-assets story`; until then the first three are silent and the cassette version plays on. In the cloud the three sounds ran with another recording in place of the waterfall, which was not there, so only their lengths and levels are known: **nobody has heard them.** There is no sound of a crowd in the dark, of the bell over the pawnshop's door, or of the generator running on.
4. **Voices** for missions 7 to 9, and for Pak Darma, Nadia, Yosep's mother.
5. **The six walls** (`poster.1` to `poster.6` in marks.json) are places on the pavement in front of four shophouses, a villa, a house and a cottage. The poster hangs on whatever stands firm within 9 m ahead, found when he gets there. Nobody has seen where that is at each of them: if one hangs oddly, move its mark.
6. **Money:** he needs 250K for the hall and has about 120K after the crates, so he has to drive for RydeGo before `rent`. The riders' 5K a head are not counted anywhere: his half is a fixed 1,175K.
7. The riders do not ride into the yard: one headlight comes along the street, and then the hall is full.

## What the user said after playing chapter 1, and what was made of it (25 December, evening)

The user played all of chapter 1 and found that it made no sense in places. This is on the branch `claude/chapter-1-sense-and-garage`, with a pull request against `main`.

| What the user said | What is there now |
| --- | --- |
| The man at the boat gives him a shirt out of nowhere | Somebody left it on the boat, and in a bloody one the harbour police would not let him off (`window_9`) |
| Ibu Komang is kind without a reason; why does she have a scooter? | Her son works in Canggala and has not come home for two years: his room is empty, his scooter rusts, and an empty room pays nothing (`table_13`) |
| The first 100K take too long | The first evening needs 50K from RydeGo; the room still costs 100K, which he has with what is left of the prologue |
| Why would the pier trust him? | Ibu Komang writes that Rusli takes anybody with two arms, and that rent is due |
| Who is Lex, and why half? | Lex writes that Rusli gave him the number and that he needs somebody who carries. In the hall: he has a bad back, no friends under fifty, and needs the other 250K (`lex_12`, `utara_11`) |
| The walls for the posters are hard to find | A pale outline shows where each belongs once he is within 45 m, and the goal says how far the nearest wall is |
| Two loudspeakers at once at the pawnshop, one by one in the cinema | Pak Darma lends his pickup with both on its bed (`gadai_14`); he carries them in one after the other |
| The generator is awkward and not funny | It is gone. The lights go out because Ibu Komang has plugged in her rice cooker (`rice_1` to `6`) |
| Nothing on Pamer about the night | Two posts appear once the night is over (`NIGHT` in `pamer/archive.rs`). Their pictures are from the game but small and without people: take them again on the Mac |
| Fuel, gas stations that work, repairs there | What he drives burns fuel; a pump fills the tank while he stands there and can pay; holding the handbrake there has the car mended ([service.rs](crates/play/src/service.rs)) |
| Own vehicles, at most three cars and one bike, a Bengkel app | Bengkel on the phone sells used ones, brings, mends, fills and buys back; they stand where he left them ([owned.rs](crates/play/src/owned.rs), [bengkel.rs](crates/app/src/play/phone/bengkel.rs)) |
| A clothing store | **Not made.** Rafael has two outfits in the library, and nothing can dye them. It needs either new outfits as models (ask the user, and say what Meshy costs) or a colour for his clothes in `people.wgsl` |

**Lines that changed and have to be spoken again on the Mac:** `window_9`, `table_13`, `lex_12`, `utara_11`. New and unspoken: `rice_1` to `6`, and all of missions 7 to 9.

**Not seen at all:** the Bengkel pages on the phone (they compile, and tests press through them), the line about fuel at the lower edge of the screen, the pickup with the loudspeakers on it (the library in the cloud has no Suryaka Semut, so those two tests end early there), the outlines of the posters, the scene `rice`.

## Open after the morning of 25 December

- **Nobody has listened** to the English voices of Rafael, Rusli and Lex, to the ten new sounds of missions 4 and 5 (frogs, hand brake, rolling, splash, gurgle, crates, cassette player and others) or to the music `under`. Only the user can judge them.
- **Lamp shadows** were only looked at in still pictures; edges may shimmer when head lamps move. They cost 2.5 to 4 ms a frame at night (measured: lane 24.7 to 27.9 ms, harbour gate 26.4 to 29.0 ms, night drive on Jalan Raya Kemenangan 30.3 to 34.3 ms). Cheaper: `SHADES = 2` in [lamps.rs](crates/render/src/lamps.rs), a shorter `TURNS`, and the two array sizes in `light.wgsl`.
- **People:** Rusli and Lex are made from people of the streets, no model was bought. `npcs.pack` grew from 250 to 341 MB. Kadek has ragged holes at the back of his armpits when he reaches for the handlebar; Udin's collar and cuffs have holes (a mended jacket lies in `assets/downloads/handover/udin-jacket`, not in the pack); Ibu Komang has no kebaya and no apron; Rusli's stubble looks like white dashes closer than a metre.
- **Small flaws seen in the films:** in `window` the third note shows its front in his hand and its back on the counter (a patch that nobody has seen in the game lies in `assets/downloads/handover/bill-by-itself.patch`). In `sink` a few fingertips are inside the parcel for a moment. In `lex` his hands hide much of the cassette player from the front. Dark rocks awash in the sea north of the pier look like stepped blocks through a long lens; they are rocks, not a fault of the water.
- **Missions 6 to 9 are in the game** since the cloud session of 25 December, simple first: see "The rest of chapter 1" below. None of it has been seen with its people, and missions 7 to 9 have no voices yet.
- **The big test run** of the libraries `core`, `town` and `play`, which the user stopped on 24 December, has still not been run whole. Run on 25 December: the app's tests, `render`, `assets`, `sound`, `mcp`, the story, phone, RydeGo, pocket, body, camera and ride tests of `play`, the harbour tests of `town`, and clippy.
- **Meshy** is connected and unused.
- **Disk:** old copies of an earlier conversation lie in `/private/tmp/claude-501/s/331023426196/scratchpad` (about 127 GB). Ask the user before deleting them.
