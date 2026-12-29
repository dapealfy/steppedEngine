# Filming a scene

How the cutscenes are made, and the times between them when one plays, so that the next chapters can be written without touching the code. What the prologue tells is in [prologue.md](prologue.md), what the first chapter tells in [chapter-1.md](chapter-1.md); how Rafael speaks is in [voice-rafael.md](voice-rafael.md).

## The files

| File | What is in it |
| --- | --- |
| [prologue.json](../assets/story/prologue.json), [chapter-1.json](../assets/story/chapter-1.json) | The film, one file for every chapter: scenes, shots, who does what, what is heard, and what the player has to do in between. Every word it may use is explained at its place in [script.rs](../crates/play/src/story/script.rs). |
| [prologue-lines.json](../assets/story/prologue-lines.json), [chapter-1-lines.json](../assets/story/chapter-1-lines.json) | Every spoken line, which is its subtitle too, with a direction for the actor. `who` at the top says which name stands before it, always without a title: "Komang", not "Ibu Komang". |
| [known-lines.json](../assets/story/known-lines.json) | What those of the cast who stand around between two scenes answer when the player greets them, by who they are: `known_komang_news_1`. Whoever is new in it also needs a line in `KNOWS` in [chat.rs](../crates/play/src/story/chat.rs), which says since which part he knows them. |
| [marks.json](../assets/story/marks.json) | Names for places: `[east, height, south, heading]`, in metres and degrees clockwise from north. |
| `assets/library/story.pack` | The spoken lines, the music and the sounds, made by `prepare-assets -- story`. Without it the film runs with subtitles only. |
| `assets/library/acts.pack` | The recorded motions, made by `prepare-assets -- acts`. |
| [film.json](../assets/town/kecak/film.json) | The film of the fire dance at the temple, which is no part of the story: see [below](#the-film-of-the-fire-dance). |

A new chapter is a new pair of files, named in [play/story.rs](../crates/app/src/play/story.rs), and its parts stand in their order in [part.rs](../crates/play/src/story/part.rs). It may use the moods of the chapters before it, and no scene, errand or mood may be called the same as another one.

## A scene

A **scene** has a sun (`[degrees from north, degrees above the horizon]`, and `sun_to` where it goes), a `cast` with what everybody does at first, `extras` who only stand around, and **shots**. What he pays for in it stands in `pays`, as `[{ "what": "Ferry ticket", "rusos": 110000 }]`, and what he gets in it in `earns`, written the same way: the card about it comes up when the player has him again.

**Extras** stand `at` a place and `face` something, `walk` there and back, and do in turn what `does` lists. `"does": ["dance"]` lets them dance where they stand, each a little differently (by `luck`), all to the same beat of 138 in a minute, which is that of `bigroom`. With `until` they are gone by that shot, and with `from` they only come with it: that is how a hall fills between two shots. An **errand** is a time [when the player has him](#when-the-player-has-him).

`"quiet": true` keeps the people of the streets out of the picture. `"empty": true`, for a scene or for single shots, means that nobody at all is in the streets and no car: needed where Rafael drives by himself through people who cross the road.

A **shot** lasts for its `seconds`, and longer if somebody still speaks. Most of them need only this:

```json
{
  "about": "What one sees.", "seconds": 4,
  "eye": "rafael.head 0.42 0.06 -0.75", "eye_to": "rafael.head 0.40 0.06 -0.70", "look": "bobby.head", "lens": 40, "blur": 1,
  "does": [{ "who": "bobby", "at": 0.5, "act": "sneer", "gaze": "rafael.head", "mood": "sneer" }],
  "say": [{ "line": "field_4", "after": 0.6 }]
}
```

**Places** are written in three ways:

- `"1096 0.4 -2458"`: east, height above the sea, south. With a plus, `"1096 +1.6 -2458"`, the height counts from the ground.
- `"bobby.head 0.4 0.1 1.2"`: 0.4 m to the right of his head, 0.1 m above it, 1.2 m ahead of it. Somebody has `head` and `hand`; whatever drives has `mount`, which leans and shakes with it.
- `"rafael.head>bobby.head@0.5"`: half of the way from one to the other, looking from the first to the second.

**What somebody does:** `stand` (is there at once; with `"floor": true` on a floor as high as that place says, for behind the doors of houses that one can't go into), `face`, `walk` with a `pace`, `act` and `then` (a recorded motion and the one after it), `gaze`, `mood`, `holds`, and for Rafael `wears`, his black `singlet` or the light blue `shirt` that Gede gives him; he keeps that on until another scene says something else. With `at` it happens so many seconds after the shot began, with `on` at the beginning of a spoken line. A gaze turns the head, and the eyes go ahead of it. Everybody blinks by themselves; a mood with `stare` keeps the eyes open, for a line that is said straight into somebody's face. It goes on until somebody is told another one: `"gaze": "nothing"` ends it. In a scene nobody looks around or moves their hands by themselves, they only breathe; so give whoever waits something to look at, and later something else. That is needed for `sign`, `wash`, `sit_read`, `take`, `hands`, `eat`, `lays`, `pays`, `tags`, `stows`, `pushes`, `weighs`, `puts`, `turns`, `heaps`, `jots`, `ducks`, `tears` and `presses`, where he looks at what he does by himself, further down than a gaze can turn his head. Around every bite and every sip (`eat`, `sips`) a gaze lets go by itself and comes back afterwards, however often the motion goes round.

**Bobby's car** is `car`: `open` is the lid of its boot, `lit` its lamps, `stand` puts it somewhere on its wheels, and `glide` lets it roll there by itself in so many `seconds`, over the ground and down a ramp, with `"ease": "in"` from standing still and `"out"` to a stop. Where the water is deeper than half a metre it floats, and to a place below the water it sinks nose first: that is how it goes into the sea in `sink`. It stays where the film has put it until the scene is over.

**What a thing does:** `stand`, `glide` in so many `seconds`, `with` (it sticks to something, and with `face` it keeps looking at something), `lit` and `open` from 0 to 1, `away`. A `phone` is black until it is `lit`; then it shows a chat, or with `"page": "call"` that somebody is calling, with `"page": "call.MAMA"` one can read who, and with `"page": "missed.MAMA.41"` how often. What a prop is called may go on after a dot: `rucksack.red`, `.teal`, `.mustard` and `.olive` are colours, `.along` turns it across. A `lantern` burns and gives light, and there is a `sandal`.

At Ibu Komang's and at the harbour there are:

- `plate`: how full it is, is its `lit`, from 1 to 0, when a few grains and the bones are left. With `seconds` it empties slowly. It looks the same way as whoever eats from it, so give it his heading.
- `glass` of black tea, `glass.milk` with milk in it, `thermos`, `key`, and `spoon`, `spoon.full`.
- `notes`: three small piles on a table, sorted by size, fives, tens and twenties that make 100K; `notes.1` and `notes.2` are only the first ones, and `note.3` is the third one by itself. `bills.1` to `bills.5` are so many small notes that somebody has counted onto a board, 110K in all, `bill.1` to `bill.5` is each of them by itself, as it is in a hand before, and `bills.5.a`, `bills.5.b` and so on are heaps of five large notes, each one different. They look the same way as whoever has laid them there, and whoever sits across can read them. The notes themselves are drawn by `scripts/make-notes.py`.
- `notebook`: her list, in which `lit` from 0 to 1 writes *Just Rafael*; `notebook.blank` is without him.
- `ticket`, from flat (`ticket`) over half folded (`ticket.90`) to `ticket.folded`; and the `pad` that it is torn off.
- `shirt`, folded, with its collar away from whoever wants to read it.
- `watch`: Bobby's gold wristwatch with its bracelet open, which is stopped at 9:23; `ALWAYS ON TIME` is engraved on its back. `watch.flat` lies on something with its glass up.
- `tag.YOSEP`, a tag of cardboard with a name in handwriting, and `certificate`, a sheet that a school gives.
- `berth`: the ferry at the pier. It lies there at 0, gets out to sea with `open` and `seconds`, and is gone at 1. That is only so while the film shows it.

- `money.3`, `.2`, `.1`: a wad of all three kinds of notes, of the larger two, of the largest one; `money.small` is one of small notes only.

What hangs or is held stands upright: `key.flat`, `spoon.flat`, `ticket.flat` lie on something.

For the first night in the old cinema there are:

- `poster`: yellow paper, 0.42 m wide and 0.60 m high, on which Lex has painted MALAM INI · BIOSKOP UTARA · DJ LEX · 10K. It hangs where it stands, with its middle at that place; `poster.flat` lies on a floor. `poster.1` to `poster.6` are those that the player puts up.
- `bucket` with paste, which hangs from a hand by its handle, and `brush`, which is held like a pen.
- `speaker.1`, `speaker.2`: loudspeakers, 0.70 m high, which hang from a hand by a handle on their top and look the way of whatever they stand at.
- `desk`: the table that Lex plays at, 0.90 m high, with two record players and a mixer. Its cloth looks ahead, so whoever plays stands 0.65 m behind its middle. The small lamps of the mixer are on until `lit` is 0.
- `garland`: strings of lamps from wall to wall of the hall. It stands at `utara.lot`, the middle of the front of the cinema, and shines as far as it is `lit`, lamp by lamp and as one warm light in the middle of the hall.
- `coffees`: two iced coffees in a carrier that hangs from a hand. `litter`: the empty cups of a night, 7 m to both sides of where it lies and 9 m ahead and behind.
- `generator`, `torch`, `enamelpot`, `stool`: props that were there already.

Places in the old cinema are easiest told from `utara.lot`, the middle of its front: so many metres to the right as seen from the street, above its yard, and into the house. Its floor is 0.15 above the yard and its stage 0.90; the hall goes from 12.25 to 38.25 into the house and 9.25 to both sides, the stage begins at 33.6, and below the hole in its roof, 3.7 to the right and 25.6 in, the floor is wet. `gadai.lot` is the same for the pawnshop. Things look the way that a mark does: `utara.stage` looks at the hall, so what stands at `utara.stage 4.3 0 0.3` does too.

A place on a table is easiest told from whoever sits there, to his right, up and ahead: `{ "who": "plate", "stand": "rafael 0 0.75 0.37" }`. The thing then looks the same way as he does. What somebody lays down in a motion (`lays`, `pays`, `tags`, `ducks`, `tears`) lies there by itself until the motion is over. So that it stays there, let the thing `stand` at that place a little before the end; it is seen as soon as the hand has let go of its own. The places are in [acts.rs](../crates/assets/src/acts.rs).

**What is sharp** can go from one thing to another in the middle of a shot: let something that nobody sees glide there, `{ "who": "glow.focus", "at": 1.7, "glide": "bobby.head", "seconds": 1.3 }`, and give the shot `"focus": "glow.focus"`.

**Cars.** A `ride` brings somebody who takes Rafael along and is called `ride` from then on. With `drive` he drives Bobby's `car` himself, from one place to another; he keeps his lane, slows down for bends and for whoever is ahead of him. `"left": 3850` puts either of them on the road at once, so many metres before the end of the way, for the next shot. Behind the wheel he can `"act": "bow"`, with his forehead on it.

**Lamps of the film crew** are in the `cast` like everybody else, and nobody sees them, only their light: `glow.key` is warm and stands to the side of a face, `glow.fill` is the cold rest of the day and stands on the other side. For something in the story there are `glow.phone`, `glow.boot`, `glow.ember`, and `glow.headlights` and `glow.doorway`, which shine to where they `face`. In a dark car a `glow.fill` that goes along `with` the car, a metre in front of the windscreen, is enough to see a face. For a night in a hall there are `glow.hall`, warm, and `glow.red` and `glow.blue`; `glow.torch` shines to where it faces, and with `"with": "rafael -0.22 1.0 0.32"` and `"face": "rafael -0.2 0.3 9"` it is the torch in his left hand. How strong and how far each one is, is in `shine` in [things.rs](../crates/play/src/story/things.rs).

**What one hears:** `music` begins a piece, or ends it with `"play": "none"`; it can also be a list of such things, one after the other. `sounds` begin `at` a second of the shot, at the place `of` something, or without `of` as if they were all around; `"ends": true` stops one that goes round. `hush` makes the island's own sounds, its sea, its wind and its streets, so many decibels louder or softer until a shot says something else.

- At `level` 0 every piece of music and every sound is as loud as a film needs it, however loud its recording was: the voices have about -21 LUFS, music alone -25. Below somebody who speaks, music steps back by itself.
- The music is `gold waiting wall today road tomorrow` for the prologue and, since chapter 1, `nobody`, the same tune on a single guitar, for what Rafael has lost, and `rice`, which goes round, for Ibu Komang and her house. `gong` ends a chapter. `under` is one long, low note for the car that sinks, and can be faded out at any moment. `bigroom_tape` is Lex's piece out of his small cassette player; it goes round, and its tune opens at its second 20.9. `bigroom` is the same piece as it is on the record, for the hall when it is full. A piece that is not in the pack leaves the one before it playing. [score.py](../scripts/story/score.py) makes them.
- The sea at the harbour is as loud as somebody who speaks. Give its scenes a `hush` of -4 to -8 while people talk.
- The sounds are made by [effects.py](../scripts/story/effects.py), out of real recordings. `dawn` and `frogs` go round and lie under a whole scene, the morning at the harbour and a night by the sea; `frogs` begins softly, with crickets and one frog that tries a few times, so it can begin again after a silence. For the car that goes into the sea there are `brake`, `rolls` (its front wheels meet the water at its second 7), `splash` (the blow comes at once) and `gurgle`; for the pier `crate_1` and `crate_2`, a crate of fish set down on planks, and `cassette`, the key of Lex's player and its motor. In the old cinema `hall` goes round (wind over the hole in the roof, birds outside, a pigeon now and then); `clap` is Lex's one clap with the four seconds that the hall answers, and comes at its second 0.03, so it begins with the mark of the motion at 1.0; `wings` are three pigeons that it startles, half a second later; `cups` are two iced coffees put down. For the first night `brush` is a brush full of paste over a poster on a wall, `cord_1` a pull at the cord of a generator that coughs and dies, and `cord_2` the pull at which it catches and runs for seven seconds.
- `"meets": [17, 80]` lets a piece begin in its middle, so that its second 80 is heard just when shot 17 begins, however long the spoken lines before it are. If there is no such shot, it is when the scene ends.

**A title** has a `small` and a `large` line, begins `at` a second of the shot and stays for its `seconds`. `high` says where in the picture, from 0 at the top to 1 at the bottom, so that it does not cover what one should see. The large line has a letter of its own on an orange strip; everything else on the screen is in the letters of the game (`crates/app/fonts`). `"logo": 0.6` lets the name of the game appear in front of the picture so many seconds after a shot has begun.

## When the player has him

An **errand** has `steps`, one after the other, and once the last one is done the next part begins. What the player has to do stands in one small line at the lower edge of the picture, without a second one, and nothing pushes it aside. A key is only named where nobody could guess it, and in brackets: "Press [F] at your bed." shows it as a white cap with black letters. How something works, such as fishing, does not belong there but into the box at the upper left (`Display::hint` in `crates/app/src/play/story.rs`).

```json
{
  "id": "earn", "day": { "from": 8.5 }, "weather": true,
  "steps": [
    { "goal": "Take the scooter in the yard and earn 100K with RydeGo Driver on your phone.", "earns": 100000 },
    {
      "goal": "Go back to Warung Komang.", "to": "komang.front", "name": "Warung Komang", "within": 9,
      "needs": 100000, "without": "Ibu Komang wants 100K for the room. You have {}.",
      "writes": [{ "from": "Ibu Komang", "text": "The rice is ready. Don't be late." }]
    }
  ]
}
```

- **What ends a step:** he gets `to` a place, `within` so many metres (16 without it), or he has earned (`earns`) so much with RydeGo since it began. With `needs` he also has to have so much in his pocket; the line `without` tells whoever has less, and `{}` in it is what he has. With `"drives": true` he has to arrive at the wheel of Bobby's car, and reads `without` if he comes on foot. With `carries` he has to carry things from one place to another, one at a time: `{ "thing": "plasticcrate", "from": place, "to": place, "stacks": [a place for each one], "what": "Crates, Rusli", "pays": 20000, "costs": 20000, "counts": "{} of 6 crates are on the truck.", "fallen": "That one is lost.", "heard": "crate" }`; with `"held": "rafael 0 0.52 0.42"` he holds something tall lower than a crate. The things are called `plasticcrate.1` to `.6` and stand in the cast; he takes the last one first by walking up to them, holds it with both hands, walks slower, and loses it (and pays `costs`) if he runs or jumps. For each one that arrives he gets `pays` at the end. A step without any of that never ends: `roam` is one.
- **More ways to end a step.** With `"rides": true` he has to arrive with what the story has lent him: Pak Darma's pickup while he has it (`pickup` among the places: the ground below its middle, so its bed is at `pickup 0 1.01 -1.3`), or else the scooter from Ibu Komang's yard (`scooter`). With `fragile`, `{ "what": "A knock, loudspeakers", "costs": 50000, "knocked": "That was a hard knock. It costs you 50K.", "heard": "crate_2" }`, every hard knock on the way costs him that: a kerb, a wall, another car or a fall, but no brake. With `posts`, `{ "thing": "poster", "walls": [places], "name": "A wall for a poster", "counts": "Posters on walls: {} of 6.", "near": "The nearest wall is {} m away.", "heard": "brush", "act": "pastes" }`, he has to walk up to walls in any order; each of the places is where one stands in front of a wall, facing it, no more than 9 m away from it, and the thing hangs on whatever stands firm there. The map shows all that are left. With `pulls`, `{ "at": place, "times": 3, "apart": 1.3, "how": "Pull its cord three times: press F.", "counts": "Pulls at the cord: {} of 3", "early": "Not so fast.", "heard": "cord", "act": "yanks", "faces": place, "then": [deeds] }`, he has to stand there and press the key that gets him into a car so often, with so many seconds between two pulls; `then` happens at the last one, and one hears `cord_1` at each pull and `cord_2` at the last. With an `act` he does that motion at each pull, right at the place and turned to what he `faces`, and at each wall, 0.62 m in front of it.
- **`holds`** on a step is what he has in his hands from then on, as in a scene: `["coffees left"]`, and `[]` for nothing. On a scooter it lies behind him on the seat, one thing on top of the other.
- **`writes`** are messages that come up on his phone as a step begins, always in English. **`knows`** are people whose numbers he has from then on.
- **The sun** either stays where `sun` says, or gets to `sun_to` in so many seconds (`lasts`), or there is a `day`, and the clock of the game runs: a minute in two seconds, so a day and a night in 48 minutes ([day.rs](../crates/play/src/day.rs)). It begins at an hour (`from`), or goes on from the errand before if it is later than that already. Only what has to happen at night says `until`: it gets no later than that, and hours after midnight count on from 24, so 28.5 is half past four in the morning. A scene has its own light, and the errand after it begins at an hour that fits. With `weather` the clouds and the rain come and go.
- **`bed`** is where he lies down with F. He sleeps until it is dark or until the morning, and the game is saved.
- **`talks`** are said on the way: after so many metres (`driven`), with so many left (`left`), or because he `meets` somebody. Those stand there before he comes, with a `scooter` if one is given, and only appear where nobody sees them do it. `job.stop` is the place where he has to fetch something for RydeGo; what is to its right is on the side that is further from where he comes from.
- What he pays for in a scene he has to own before it: that is what `needs` in the step before is for. Whoever begins right at that scene from the menu has at least that much.

## Where to put the camera

- What the picture shows is about 25 × distance ÷ lens metres wide, and 10.4 × distance ÷ lens metres high.
- Over somebody's shoulder: `"A.head 0.42 0.06 -0.75"`, looking at `B.head`, lens 40. The other way round, from the same side of the two: `"B.head -0.42 0.06 -0.75"`, looking at `A.head`.
- A face: lens 50 to 58, about 1.7 m away. Only for a few words at a time.
- The camera always moves a little (`eye_to`), and rests when it matters. It is held by hand (`hand` above 0) only when somebody is angry or afraid.
- `blur` 1 makes everything unsharp that is not looked at. Wide pictures have 0 to 0.3.
- `stops` makes a shot brighter or darker than the eye would have it: half a stop more for faces after sunset.
- Through the windscreen of a car, `clear` up to 1 takes away what the glass mirrors, as a filter on the lens does.
- If the camera turns from something close to something far away, it turns evenly (`look`, `look_to`).
- If it shall only slide along something close, without turning, it looks at a place far behind it, some 40 m away, and `focus` says what is sharp.
- With a low sun everything throws long shadows, also what is outside of the picture: a truck that passes behind a wall puts all of it in the dark. Some degrees more (`sun` of the scene) help.
- The sun is in the picture where a shot looks at it: a white disc twice as wide as the real one, with a glow, so a long lens shows it large (`lens` 135: a fifth of the picture's height). Clouds hide it. The haze around a low sun is held back to gold instead of burning out to white, whatever the `stops` are, and far from the sun nothing changes.

## Looking at it

No window is needed. This writes many small pictures of one scene, side by side, and what one hears:

```
target/release/terrain-studio --screenshot sheet.png --story field --every 1.5 --size 640x268 --listen field.wav
```

`--during 20,34` shows only a part of it. The parts are `gold arrivals to_merak rental bike car door field after road call north harbour` in the prologue and `window hungry komang earn supper dark sink shelf pier rusli crates paid lex coffee utara half rent speakers gadai gently stage poster walls pot nine fuse rice nadia dawn yosep roam` in the first chapter. `--story gold..harbour` goes through all of them and writes one picture for each, `sheet-gold.png` and so on; the player is at once where he has to go, and `STORY_WAY=car` or `rental` lets Rafael get to Merak another way than by bike. If the variables `STORY_FILM`, `STORY_LINES` or `STORY_MARKS` name another file, it takes the place of the one that has the same name, so a change in the script can be looked at without building the app again.

Small pictures in slow motion hide a lot: a head that jerks, a hand that goes through something, a scene that stutters. So look at every scene once more as the player sees it, large and in real time: `STORY_LIVE`, `STORY_PACE`, and for the parts in which one plays `STORY_KEYS`, `STORY_AT` and `STORY_ROAMS`, are explained at the top of [sheet.rs](../crates/app/src/play/story/sheet.rs).

`terrain-studio --story field` opens the window and plays from there. In the app it is the menu *Story*.

## The film of the fire dance

Whoever buys a ticket at the temple on the cliff sees the dance as a film ([film.rs](../crates/play/src/kecak/film.rs)). Its shots stand in [film.json](../assets/town/kecak/film.json) and are written as those of the story, but nobody acts or speaks in them: they only have `about`, `seconds`, and what the camera does (`eye`, `past`, `eye_to`, `look`, `look_to`, `lens`, `lens_to`, `lag`, `ease`, `hand`, `blur`, `out`).

- `flies` is the flight from the counter, while the hours go by. `shows` are the shots of the show.
- **The seconds count from six o'clock.** The first shot begins with the show, and each of the others when those before it are over. A shot that gets longer therefore moves all that follow: take the same time away from the next one, or the kicks happen out of the picture. When who comes and goes is in [the code of the dance](../crates/play/src/crowd/kecak/), and `about` begins with the second at which its shot does.
- **Names of places:** `stage` is the middle of the stage, on its floor. Ahead of it is the gate, to its right the north, and the seats begin 12.4 m behind it. `rafael.head` is where his head is while he sits, and stands still; `rafael.face` goes along with him. `rama.head`, `sita.head`, `ravana.head` and `hanoman.head` are known while they are there: when one of them is gone the camera stays as it was. For the flight there is `here`, the camera of the game when it began, and `here.way`, which looks the same way up or down as that did.
- **To try something out** without a build: `KECAK_FILM=/path/to/film.json` before the command that starts the game.

## The recorded motions

Whoever has no recording for something does what people in the streets do instead (`wave`, `listen`, `film`, `watch`, `hair`, `around`). Every motion begins and ends as somebody stands around, so that one can follow another; where it needs a thing at a certain place, the exact measures are at the top of [acts.rs](../crates/assets/src/acts.rs). Whoever `walk`s stops a few centimetres beside his mark, so put him on it with `stand` at the next cut before his hands have to meet something there.

**Rafael**

| Motion | What one sees | How long, and when |
| --- | --- | --- |
| `phone` | speaks into the phone at his right ear | goes round |
| `read`, `sit_read` | reads what is on the phone, on his feet or on a bench | goes round |
| `lower` | takes the phone down and puts it away | 2.3 s, away at 1.35 |
| `take` | bends down, picks up a phone from the ground 0.36 m ahead and looks at it | 3.95 s, has it at 1.63 |
| `talk` | speaks with his hands | goes round |
| `plead` | begs, both palms open | goes round |
| `search` | looks around for somebody | 4.2 s |
| `wait` | a hand through his hair, and he turns around once; for once, not for longer | goes round |
| `pace` | hands on his hips, a few steps, a look at his watch | goes round |
| `still` | stands quite still | goes round |
| `sit_down`, `sit`, `stand_up` | a bench behind him, its seat 0.44 m high | 1.95 s; goes round; 1.95 s |
| `lie_down`, `sleep`, `wake` | the same bench, lying along it with his head on the bag | 6.27 s; goes round; 6.58 s |
| `sign` | writes on a counter 1 m high | goes round, writes from 1.7 to 5.3 |
| `charge` | runs at somebody 1.5 m ahead and throws them down | 1.67 s, hits at 0.77, on the ground at 1.37 |
| `tackle` | the same out of a run, with somebody 3.1 m ahead | 1.43 s, hits at 0.53, on the ground at 1.13 |
| `beat` | kneels over them and strikes | goes round, blows at 0.93, 2.13, 3.43, 4.73, 6.23 |
| `spent` | kneels there with no strength left | goes round |
| `hands` | looks at his hands and gets up | 8.2 s, looks at 0.95, rises at 4.55 |
| `wash` | on his knees at the edge of water, 0.16 m ahead of him and 0.12 m below him, he washes his hands: palm on palm in the water, the back of the left one, in again, then up along his right forearm. He looks at them by himself (`"gaze": "nothing"`), and they go up and down by 0.3 m, so the camera looks at a place and not at a hand. Drops, rings and drips come by themselves wherever his hands really are in water | goes round, 8 s; dips at 0.88 and 4.68, out again at 2.5 and 5.45 |
| `eat` | eats, hungry but not like a pig: a stool behind him with its seat 0.44 m high, a table 0.75 m high from 0.16 m ahead, and the `plate` on it 0.37 m ahead, turned the same way as he is | goes round, 8.4 s; scoops at 0.41, 3.17 and 6.19, bites at 1.27, 4.16 and 7.02 |
| `looks_up` | the same, but he has stopped and looks at whoever stands in front of him | goes round, 5 s |
| `table` | sits at the same table with nothing in front of him, his left forearm on the edge | goes round, 6 s |
| `lays` | out of `table` and back into it: lays three small piles of notes from his left hand onto the table, one beside the other, and pushes them away from him | 7 s; lays at 1.6, 2.85 and 4.1, pushes from 5.0 to 5.75 |
| `pays` | takes small notes out of his left pocket, counts five of them onto a board 1.04 m high that begins 0.24 m ahead, and looks up; the rest stays in his hand | 4.7 s; lays at 1.26, 1.82, 2.36, 2.9 and 3.48 |
| `tags` | bends over the boot of a car, his left hand on its sill, and lifts the names on three bags to his eyes, one after the other; then he looks at what lies to the right of them. It is made for the boot in `supper`: he stands at `komang.car -0.30 0 -2.56` and has all three tags himself. Beside him one of his arms is always in front of them, so film it as he sees it: `eye` from `komang.car -0.42 1.15 -2.06` to `0.24 1.14 -2.08`, `look` at `komang.car -0.09 -36 8.4`, `focus` on `komang.car -0.09 0.78 -1.95`, `lens` 24, `ease` `both` | 8.6 s; turns at 1.1, 2.75 and 4.4, looks to the right from 5.4 |
| `sips` | holds a glass of hot tea in front of his chest, blows on it and drinks one careful sip | goes round, 12 s; his hand rises at 2.65, sips at 4.4, the glass is down again at 6.7 |
| `ticket` | has the ticket in both hands in front of his chest and reads it; with a gaze he looks at whoever he speaks to. `stows` goes on from there | goes round, 6.7 s |
| `stows` | looks at the ticket that he has in both hands, folds it once, puts it into the pocket on the left of his chest, leaves his hand on it for a breath and looks up to his left. It is made for the light blue shirt. His right arm hides the pocket from his right, so film it from his front left and begin at his hands: `eye` from `rafael.chest -0.36 0.14 1.00` to `-0.62 0.17 1.42`, `look` from `rafael.chest 0.07 -0.02 0.33` to `-0.03 0.14 0.12`, `lens` 38, `ease` `both`. His hands are up from the first moment on, so he needs a `stand` in the same deed | 5 s; folds from 0.4 to 1.1, lets go of it at 2.45, away at 2.96, his hand leaves the pocket at 3.6 |
| `pushes` | pushes a car from behind, both hands flat on the lid of its boot: for two seconds nothing moves, then it gives way, he takes two short steps after it and stands there with his arms falling. It is made for Bobby's: the end of its bumper is 0.63 m ahead of him, and with the car at `sinks.stop 0 0 3.5` he stands at `sinks.stop 0.25 0 0.40`. From the mark on the car has to go as `glide` does with `"ease": "in"`, 1.56 m in the first second | 6.2 s; rolls at 2.1, his hands lose it at 2.5; ends 0.66 m further ahead |
| `weighs` | has a wrapped parcel on his right hand in front of his belly, looks at it and lets it sink and rise twice, as if he weighed it. He has the parcel himself | goes round, 5 s |
| `puts` | out of `weighs`: puts the parcel down in front of him, 0.60 m high and 0.62 m ahead, and lets go of it | 3 s, puts it down at 1.44 |
| `turns` | has a watch in both hands in front of his chest, reads its face, turns it over with his fingers and reads what is engraved on its back. He has the `watch` himself, and his hands are up from the first moment on, so he needs a `stand` in the same deed. What is on it can only be read from where he looks: seen from him, `eye` 0 1.44 0.24 and `look` 0 1.21 0.345 | 5.4 s; turns it at 1.55, reads the back from 2.45 |
| `heaps` | sits on the edge of a bed and counts five notes onto five heaps beside him, one onto each, with his hands on his knees he looks at them, and then he sweeps all of them into one with the side of his hand and leaves it there. He has all the money himself, and sits there from the first moment on, so he needs a `stand` in the same deed. It is made for his own bed: `komang.room.bed -0.25 0 0.465`, his back to it. Film it from his front right | 12 s; lays at 0.83, 1.89, 2.97, 4.22 and 5.66, sweeps from 9.1 to 10.05 (the marks `sweeps` and `swept`), his hand lies on them from 10.66 |
| `floored` | lies on his face, his head 1.6 m ahead of his place and turned to his left | goes round, 9 s; his left hand closes in the earth from 5.0 to 6.1 |
| `seats` | walks slowly down an aisle, straight ahead for 7.9 m, and counts the rows on both sides with a finger; his head goes before it | 6.1 s; counts at 0.95, 1.75, 2.6, 3.4, 4.3 and 5.1, first to his left |
| `deals` | shakes hands with somebody 0.94 m ahead, face to face, who does `deals` as well. Both have to begin at once | 3.3 s; hands meet at 0.86, let go at 2.36 |
| `pastes` | brushes paste over a poster on a wall 0.62 m ahead, once down its middle and once across, with a wide brush in his right hand; he has the `brush` himself. The player does it at each wall | 2.4 s; down from 0.58, across from 1.22, done at 1.74 |
| `yanks` | goes down in his knees in front of a generator whose side is 0.67 m ahead, takes the handle of its cord (0.12 m to his right, 0.60 m high, 0.56 m ahead, just above the edge of its top), pulls it up and back along his side and lets it run back in, his left hand on his knee. The player does it at each pull | 2.0 s; grips at 0.46, pulls from 0.60, the cord is out at 0.92 and back in at 1.46 |
| `gives` | takes large notes out of the right pocket of his trousers and holds them out to somebody 0.94 m ahead, who does `pockets`. Both have to begin at once, and the notes come with it | 3.2 s; has them at 0.5, they change hands at 1.62 |

**Everybody else**

| Motion | What one sees | How long, and when |
| --- | --- | --- |
| `call` | speaks into a phone | goes round |
| `greet` | holds up a card with a name | goes round |
| `welcome` | opens his arms | 3.7 s |
| `sell` | explains and praises | goes round |
| `offer` | holds something out | 2.7 s, gives it at 1.55 |
| `hug` | an embrace with somebody 0.78 m ahead who does the same | 4.3 s, holds at 1.17, lets go at 3.0 |
| `pat`, `pat_left` | pats somebody's shoulder and turns away, with the right hand or with the left one: take the hand on the side of the camera | 3.25 s, pats at 0.83 and 1.3, turns at 1.8 |
| `count` | counts banknotes | goes round |
| `crossed` | stands with her arms crossed below her chest, her weight on one leg; made for Ibu Komang | goes round, 8 s |
| `fingers` | out of `crossed` and back into it: counts three things on her fingers | 4.5 s; one at 0.42, two at 1.7, three at 3.0 |
| `book` | holds the open notebook on her arm and the pen ready, and looks at whoever stands in front of her; nothing is written yet | goes round, 8 s |
| `jots` | the same, and writes *Just Rafael*, stroke by stroke; then she looks up at him | goes round, 9 s; writes from 1.2 to 5.4, looks up from 6.3 to 7.7 |
| `tosses` | throws a key to somebody who sits 1.5 m ahead, out of her wrist | 1.7 s, throws at 0.72 |
| `ducks` | a board 1.04 m high from 0.36 m ahead: bends down behind it until hardly more than his cap shows, one hand on the board, and lays a folded shirt on it; made for Pak Gede | 5 s; has the shirt at 2.3, puts it down at 4.2 |
| `tears` | at the same board: tears a ticket off the pad and pushes it across | 3.8 s; tears at 1.12, pushes from 1.8 to 2.5 |
| `sips` | the same as Rafael's, made for Pak Gede. He drinks before him: if both begin in the same shot, they never do it at once | goes round, 12 s; his hand rises at 0.45, sips at 2.2, the glass is down again at 4.5 |
| `sneer` | laughs at somebody | goes round |
| `light` | lights a cigarette and breathes out | 6.2 s, flame at 1.45, smoke at 3.35 |
| `bar` | stands in the way with folded arms | goes round |
| `round` | points around the house with his thumb | 2.9 s, points at 0.78 |
| `chair`, `rise` | a plastic chair, its seat 0.41 m high | goes round; 2.13 s |
| `shutter` | pushes a roller shutter up | 5.55 s, grips at 1.55, up at 3.55 |
| `struck`, `down` | is thrown down from behind; lies on the ground | 1.9 s, on the ground at 0.58; goes round |
| `dig` | digs with a hoe, which goes into the ground 0.7 m ahead | goes round, 5.85 s as the sound `dig` does; strikes at 0.37 and 3.01 |
| `fells` | swings a hoe at the head of somebody 1.2 m ahead; slower (`tempo`) while they still speak | 1.35 s, raised from 0.6 to 0.85, hits at 1.02 |
| `leans` | telephones, and leans on the hoe with his left hand; it is a thing of its own, 0.30 m to his left and 0.27 ahead | goes round, 9 s |
| `perches` | sits on a bollard 0.49 m high, whose middle is 0.35 m behind him, with a cassette player across his lap and both hands on it, and looks out to sea; made for Lex, who has the player himself | goes round, 8 s |
| `presses` | out of `perches` and back into it: looks down, presses a key with one finger and looks up again | 4 s, presses at 1.1, looks up from 1.6 to 2.4 |
| `bawls` | stands with his legs apart and a hand on his hip, shouts at somebody ahead of him to his left and points at them twice, waves them along to his right three times and lets his arm fall; made for Rusli. Whoever he means stands 20 degrees to the left of where he faces | goes round, 6.7 s; points at 0.66 and 1.08, waves at 1.98, 2.7 and 3.42, his arm hangs from 4.1 on |
| `claps` | claps once, leaves his hands in the air and listens to the hall with his face up, first to his left and then to his right; made for Lex, as the next five | 6.6 s; claps at 1.02, listens until 5.1 |
| `airs` | glances up at the roof, and an open hand says that this belongs there | 2.6 s, points at 0.96 |
| `presents` | his arm goes slowly over the hall, from his left to his right | 4.6 s, from 0.95 to 2.75 |
| `heart` | lays a hand on his heart, looks down at it and lifts his shoulders | 4.2 s, lies at 0.8, shrugs at 2.35 |
| `deals` | the handshake with Rafael, who stands 0.94 m ahead and does `deals` too | 3.3 s, as Rafael's |
| `pockets` | takes the notes that Rafael `gives` him, weighs them in his hand without counting and puts them into his pocket | 5.2 s; has them at 1.62, weighs at 2.75, puts them away at 4.25 |

`board` is not a recording: with it Rafael gets into the car that he can drive, as the player does with F.
