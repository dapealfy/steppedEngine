# The radio

Five stations play in every car, on every scooter and boat, in the helicopters, and in the car of a RydeGo driver.
They go on while nobody listens, so whoever turns to one lands in the middle of a song.

| Station | What it plays | Its own songs so far |
|---|---|---|
| Ombak FM | Indie, surf & salty guitars | A Thousand Years |
| Kopi Pagi | Acoustic, folk & slow mornings | Cherubs |
| Nirwana 101 | Pop hits & island news | I'm Letting Go |
| Tokek Malam | House, hip hop & night drives | none yet |
| Santai FM | Santai Dulu, the island podcast | one episode of five minutes, with half a minute of lofi after it |

A station with fewer than three songs of its own borrows some of the others, its own ones first. That ends by itself
once it has three. Santai FM is `alone` in the list: it borrows nothing, and nobody borrows from it.

## To add a song

1. Put the file (MP3, FLAC or OGG) into `assets/downloads/radio/`. That folder is not in the repository. What was made
   for the game may lie beside the list instead, in `assets/radio/`, as the podcast does.
2. Add an entry under `songs` in [radio.json](../assets/radio/radio.json): `file`, `title`, `artist`, the `stations`
   that play it by their ids (`ombak`, `kopi`, `nirwana`, `tokek`), and `credit` if its licence wants one on the
   screen. `source` is only for people.
3. `cargo run --release --bin prepare-assets -- radio`

The game needs no build for that, only a new start. How loud a song is and where its silence ends is measured, so
nothing has to be set by hand. A licence that wants credit also gets a section in
[MUSIC_CREDITS.md](../MUSIC_CREDITS.md).

## The podcast on Santai FM

Jojo and Maya talk about the island. What they say stands in `assets/radio/santai/1.txt` to `6.txt`: all six episodes
are written, and **1 is on the air**. Of 2 only Maya has to be spoken again, about 980 credits: her first voice
was robotic and noisy, the user said. Jojo's side of it is good and lies in `assets/radio/santai/takes/2-jojo.mp3`.
3 to 6 need both, about 2,400 credits each. An episode goes on the air like this:

1. `python3 scripts/radio/podcast.py sides 3` shows what each of the two has to say. Eleven v4 speaks each side in one
   go, with the voices that stand at the top of that script.
2. `python3 scripts/radio/podcast.py join 3 JOJO.mp3 MAYA.mp3` cuts both sides into their lines and puts them together
   as `assets/radio/santai/3.mp3`. It says which lines were not heard as they are written.
3. Two entries at the end of `songs` in [radio.json](../assets/radio/radio.json), as those of episode 1: the episode, and
   a break, for which `lofi-b.mp3` is still free. They play in the order of the list.
4. `cargo run --release --bin prepare-assets -- radio`

## To add a station

It needs an entry under `stations` in the same file and a sign: a function in
[make-radio.py](../scripts/make-radio.py) with the same name as its id, and that name in `SIGNS` in
[radio.rs](../crates/app/src/play/radio.rs). Then the game has to be built. Without a sign its name stands on a plain
square.

## How it is used

| | Keys | Controller |
|---|---|---|
| Next station | tap R | tap the pad to the left |
| Choose one | hold R, then Q and E, the mouse or the arrow keys | hold the pad to the left, then LB and RB or the right stick |

"Radio off" is the last place in the row, and then it is off in every vehicle. What he has turned to in a car stays
on there. Police cars have it off until he turns it on.

It is silent in films, while the story has music of its own, in a car that burns, and under water. While somebody
speaks, on the phone as well, it is 9 dB quieter.

## Where it is in the code

- `crates/assets/src/radio.rs` packs the songs as they are into `assets/library/radio.pack`, and `reel.rs` unpacks one
  piece by piece.
- `crates/play/src/radio.rs` knows what every station plays now and which one is on where. The numbers for how loud it
  is are at its top: `LEVEL` and `DUCKS`.
- `crates/sound/src/radio.rs` plays that, 1.2 seconds ahead of what one hears, on a thread of its own.
- `crates/app/src/play/radio.rs` is the row on the screen.
- `scripts/radio/podcast.py` puts the podcast together.
