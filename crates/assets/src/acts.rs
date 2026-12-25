//! What actors do in films: telephoning, sitting on a bench, writing on a counter. The
//! scripts in scripts/character/acts make it out of recordings of real people, clips from
//! Tripo and postures that are set by hand, for two kinds of bones: "rafael", those of the
//! player in people.pack, and "crowd", those of the men in npcs.pack.
//!
//! An actor stands at 0 with the ground at 0, and looks along z with y up and x to his
//! left: what is at x = -0.10 lies 0.10 to his right. Nearly every act begins and ends as he
//! stands around, so that a third of a second is enough to go over into it. The others go
//! together: `sit_down`, `sit`, `sit_read`, `stand_up`; `lie_down`, `sleep`, `wake`;
//! `charge` or `tackle`, `beat`, `spent`, `hands`; `struck`, `down`; `read`, `lower`;
//! `chair`, `rise`; `eat`, `looks_up`; `table`, `lays`; `crossed`, `fingers`; `book`, `jots`;
//! `weighs`, `puts`; `perches`, `presses`. In
//! `phone`, `read`, `wait`, `search`, `talk` and `plead` the left arm just hangs, so that there
//! can be a bag in that hand; `pace`, `talk_both` and `plead_both` need both. What else there is
//! has its place around him, in metres, and the last column names the moments that `Act::mark`
//! knows and the things that `Act::holds` puts into his hands. What a hand has laid down is held
//! as well, at its place on the table, until the act is over:
//!
//! | act | what is where | marks, and things |
//! |---|---|---|
//! | `phone`, `read`, `sit_read`, `call` | | holds "phone" in his right hand |
//! | `lower` | | "away": the phone is in his pocket; holds "phone" until then |
//! | `take` | what he picks up lies 0.10 to his right and 0.36 ahead, and he looks at it afterwards as in `read` | "holds": he has it; holds "phone" from then on |
//! | `sit`, `sit_down`, `sit_read`, `stand_up` | a bench with its middle at z = -0.30 and its seat 0.44 high | `sit_down` "sits"; `stand_up` "off": he leaves the seat |
//! | `lie_down`, `sleep`, `wake` | the same bench, along x, with a bag for his head that is 0.15 high and has its middle 0.80 to his left, 0.45 up, at z = -0.30. His eyes are not among the bones | `lie_down` "sits", "lies"; `wake` "sits", "off" |
//! | `sign` | a counter 1.0 high that begins at z = 0.24, and the form of `studio_town::form` on it with its middle 0.04 to his right, 1.03 up and 0.50 ahead, its upper edge away from him | "writes", "written": in between, evenly, the tip of the pen is where `studio_town::form_pen` has it from 0 to 1; holds "pen", whose tip is at the lower end of its y |
//! | `wash` | the edge of the floor at z = 0.16, with water 0.12 below it; his feet reach 0.63 back | "dips": his hands go into the water, more than once; with that mark the game lets them splash and drip |
//! | `charge` | somebody stands 1.50 ahead with his back to him, and does `struck` from the mark "hit" on. He himself ends on his knees over them, 0.80 ahead of the place where they stood | "hit", "lands" |
//! | `tackle` | the same out of a run at 4.6 a second, with somebody 3.10 ahead of where it begins | "hit", "lands" |
//! | `beat`, `spent`, `hands` | that somebody in `down`, looking the same way, whose own place is 0.80 behind him; `hands` ends on his feet on their right side | `beat` "blow", more than once; `hands` "looks", "rises" |
//! | `struck`, `down` | he stays on his own place and falls ahead of it | `struck` "lands" |
//! | `floored` | he lies on his face ahead of his place, his head 1.6 ahead of it and turned to his left | "closes": his left hand closes in the earth |
//! | `dig` | the edge of the hoe goes into the ground 0.65 to 0.70 ahead of him, at the ground that he stands on | "hits", twice; holds "hoe" in both hands |
//! | `fells` | the head of somebody who stands 1.2 ahead with their back to him; he has the hoe above his own from 0.6 to 0.85 | "hits"; holds "hoe" |
//! | `leans` | the hoe stands by itself, 0.30 to his left and 0.27 ahead, and his left hand lies on its upper end | holds "phone" |
//! | `chair`, `rise` | a plastic chair with its middle at z = -0.28 and its seat 0.41 high; he pushes himself up on its arms | `rise` "off" |
//! | `pat`, `pat_left` | somebody 0.62 ahead who faces him; the hand that `pat` has for it is his right one | "pats", twice; "turns": he begins to turn away |
//! | `hug` | somebody 0.78 ahead who faces him and does the same: each takes a step, and later a step back | "holds", "lets go" |
//! | `offer` | somebody 1.1 ahead who faces him, and takes it from him at the mark "gives" | "gives" |
//! | `round` | | "points" |
//! | `count` | | holds "money" in his left hand |
//! | `light` | | "flame", "out": of the lighter; "takes": the cigarette goes from his lips, where it hangs on the head, into his right hand; "smoke": he breathes out; holds "cigarette", "lighter" |
//! | `greet` | | holds "sign", 0.40 wide and 0.28 high: both hands are on it, and it goes along with the right one |
//! | `eat`, `looks_up` | a stool with its middle at z = -0.30 and its seat 0.44 high; a table 0.75 high whose edge is at z = 0.16; on it the plate with its middle at x = 0, z = 0.37, which looks the same way as he does. His left forearm lies on the edge | `eat` "scoops", "bites", three times each: the spoon is full in between; holds "spoon" or "spoon.full" in his right hand |
//! | `table`, `lays` | the same stool and the same table with nothing on it. The three piles come to lie beside each other with their middle at x = 0, z = 0.28, the smallest notes on his left, and are pushed to z = 0.43 | `lays` "lays", three times: a pile is on the table; "pushes": he begins to push all three, for 0.75 seconds; holds "money.3", "money.2", "money.1" in his left hand, "note.1" to "note.3" in his right one, and on the table "notes.1", "notes.2", "notes" |
//! | `pays` | a board 1.036 high whose edge is at z = 0.24; the notes come to lie on it with their middle 0.055 to his right and 0.43 ahead | "lays", five times: another note is on the board; holds "money.small" in his left hand, one after the other "bill.1" to "bill.5" in his right one, and on the board "bills.1" to "bills.4", "bills" |
//! | `tags` | the boot of a car: its bumper from z = 0.11 on, its sill 0.705 high from z = 0.32 to 0.40, and three tags on the bags in it, 0.16 to his left and 0.18 and 0.51 to his right, 0.762 up and 0.61 to 0.63 ahead, leaning towards him; what he looks at last is 0.63 to his right, 0.685 up and 0.53 ahead | "turns", three times: a name is up at his eyes; holds "tag.YOSEP", "tag.ADI" and "tag.MARTEN", in his hand and where they lie |
//! | `sips` | the glass waits in front of his right breast, 1.19 to 1.30 up and 0.31 ahead; for the crowd it is made for the body of Pak Gede | "sips": the rim is at his lips, for 0.66 s; holds "glass" |
//! | `ticket`, `stows` | he has the ticket 1.265 up and 0.36 ahead. The middle of the edge of the pocket on his light blue shirt is 0.114 to his left, 1.31 up and 0.137 ahead | `stows` "away": nothing of it can be seen any more; holds "ticket" until then, while he folds it as "ticket.5" and so on up to "ticket.folded" |
//! | `pushes` | the lid of a boot, from 0.87 ahead on and 0.865 to 0.905 high, whose bumper ends 0.63 ahead; it goes 1.556 t² metres away from him, t seconds after "rolls". He ends 0.66 further ahead | "rolls": it gives way |
//! | `weighs`, `puts` | `puts` lays the parcel down with its middle 0.04 to his right, 0.60 up and 0.62 ahead, its front away from him; it is made for a boot whose bumper ends 0.115 ahead | `puts` "puts"; both hold "parcel" in his right hand |
//! | `turns` | the watch is 1.205 to 1.232 up and 0.34 ahead | "turns": it begins to go over; "reads": its back is up; holds "watch", which goes over between his fingers |
//! | `heaps` | the edge of a bed 0.20 behind him, its mattress 0.43 high. The five heaps are 0.30, 0.38, 0.455, 0.53 and 0.61 to his right, by turns 0.505 and 0.455 behind him, and all become one in the place of the first | "lays", five times; "sweeps", "swept"; holds "money" in his left hand, one after the other "bills.1.a" to "bills.1.e" in his right one, and on the bed "bills.5.a" to "bills.5.e" with those on them |
//! | `crossed` | made for the body of Ibu Komang, and right for others | |
//! | `fingers` | the same: out of her crossed arms and back into them, with whoever listens in front of her | "one", "two", "three" |
//! | `book`, `jots` | the same body, whoever is asked in front of her. The middle of the notebook is 1.10 up and 0.32 ahead, its lower edge towards her and 0.05 lower than the upper one | `jots` "writes", "written": in between, evenly, the tip of the pen is where `studio_town::notebook_pen` has it from 0 to 1; both hold "pen" and "notebook", which is "notebook.blank" in `book` |
//! | `tosses` | somebody who sits 1.50 ahead of her. The key leaves her hand 0.20 to her right, 0.88 up and 0.33 ahead | "throws"; holds "key" until then |
//! | `ducks` | made for the body of Pak Gede: a board 1.036 high whose edge is at z = 0.36. The shirt comes to lie on it with its middle 0.11 to his right and 0.555 ahead, its collar towards him | "up": he has the shirt; "puts": it lies on the board; holds "shirt" from "up" on |
//! | `tears` | the same body and board. The pad lies on it with its middle 0.06 to his left and 0.50 ahead, turned towards him, and the ticket goes from there to 0.03 to his right and 0.71 ahead | "tears": the ticket is off the pad; "pushes": it is on the board, and he pushes it for 0.7 seconds; holds "pad", "ticket" |
//! | `perches`, `presses` | made for the body of Lex: a bollard with its middle at z = -0.35 and its head 0.494 high | `presses` "presses": his finger has the key down; both hold "cassetteplayer", which lies across his lap with its keys to his right |
//! | `bawls` | made for the body of Rusli | "points", twice; "waves", three times: his arm is out to his right |
//! | `shutter` | a roller shutter at z = 0.42, whose lower edge is in his palms from "grips" to "up" | "grips", "up" |

use std::path::Path;
use std::sync::Arc;

use glam::Vec3;
use serde::{Deserialize, Serialize};

pub use crate::people::moves::Held;
use crate::people::moves::{RATE, Take, Way};
use crate::people::{Moves, Posture, many, only_bones};
use crate::{Pack, PackWriter};

pub const FILE: &str = "acts.pack";
/// Whose bones there are.
pub const RIGS: [&str; 2] = ["rafael", "crowd"];

/// Something that an actor does.
#[derive(Clone, Debug)]
pub struct Act {
    pub rig: &'static str,
    pub name: String,
    pub seconds: f32,
    /// Its end is its beginning again, so that it can go on for as long as one likes.
    pub circle: bool,
    moves: Arc<Moves>,
    take: usize,
}

impl Act {
    /// How they hold themselves so many seconds after the beginning. The turns are those
    /// that each kind of people expects: for the player every bone in the frame of its
    /// parent and the hips where they are, for the crowd how far every bone has turned
    /// against its parent since they stood relaxed, and how far the hips have moved. The
    /// bones of a skirt and of the ribs are the crowd's own, and not among them.
    pub fn at(&self, seconds: f32) -> Posture {
        self.moves.at(self.take, self.moment(seconds))
    }

    /// Where the place on the ground is by then that the posture is seen from, and how
    /// far it has turned to the left. Acts that stay where they are leave it at 0.
    pub fn way(&self, seconds: f32) -> (Vec3, f32) {
        self.moves.way(self.take, self.moment(seconds))
    }

    /// The same for all moments of the act, sixty a second.
    pub fn ways(&self) -> &[Way] {
        &self.moves.ways[self.about().moments.clone()]
    }

    /// Whether the left and the right foot are on the ground.
    pub fn down(&self, seconds: f32) -> [bool; 2] {
        self.moves.down[self.about().moments.start + self.moment(seconds) as usize].map(|it| it > 0)
    }

    /// Seconds until something on which something else hangs: a hand has got hold of
    /// something, or hits.
    pub fn mark(&self, name: &str) -> Option<f32> {
        self.marks().find(|it| it.0 == name).map(|it| it.1)
    }

    /// All of these moments, by name. Several may have the same one.
    pub fn marks(&self) -> impl Iterator<Item = (&str, f32)> {
        self.about().marks.iter().map(|(name, moment)| (name.as_str(), *moment as f32 / RATE))
    }

    /// What they have in their hands by then, and how it lies there: `turn` and `place` are
    /// in the frame of a bone as the game has it in the world.
    pub fn holds(&self, seconds: f32) -> impl Iterator<Item = &Held> {
        let moment = self.moment(seconds) as usize;
        self.about().holds.iter().filter(move |it| (it.moments[0]..=it.moments[1]).contains(&moment))
    }

    /// Everything that they have in their hands at one time or another.
    pub fn things(&self) -> impl Iterator<Item = &str> {
        self.about().holds.iter().map(|it| it.name.as_str())
    }

    fn about(&self) -> &Take {
        &self.moves.takes[self.take]
    }

    fn moment(&self, seconds: f32) -> f32 {
        let within = if self.circle { seconds.rem_euclid(self.seconds) } else { seconds.clamp(0.0, self.seconds) };
        within * RATE
    }
}

/// Everything that actors know how to do.
#[derive(Clone, Debug, Default)]
pub struct Acts {
    all: Vec<Act>,
}

#[derive(Serialize, Deserialize)]
struct Entry {
    rig: String,
    /// The names of the bones, in the order in which the turns come.
    bones: Vec<String>,
    takes: Vec<Take>,
    ways: usize,
    hips: usize,
    down: usize,
    turns: usize,
}

impl Acts {
    /// All acts in the library. There are none if nobody has prepared them.
    pub fn open(path: &Path) -> Result<Self, String> {
        let mut acts = Self::default();
        if !path.exists() {
            return Ok(acts);
        }
        let mut pack: Pack<Vec<Entry>> = Pack::open(path)?;
        for it in std::mem::take(&mut pack.about) {
            let damaged = || format!("the acts for {} are damaged in the library", it.rig);
            let moves = Moves {
                ways: many(pack.read(it.ways)?).ok_or_else(damaged)?,
                hips: many(pack.read(it.hips)?).ok_or_else(damaged)?,
                down: many(pack.read(it.down)?).ok_or_else(damaged)?,
                turns: many(pack.read(it.turns)?).ok_or_else(damaged)?,
                takes: it.takes,
            };
            let rig = RIGS.into_iter().find(|&rig| rig == it.rig);
            let (Some(rig), true) = (rig, moves.is_sound(it.bones.len())) else {
                return Err(format!("the acts for {} are damaged in the library", it.rig));
            };
            acts.learn(rig, moves);
        }
        Ok(acts)
    }

    pub fn find(&self, rig: &str, name: &str) -> Option<&Act> {
        self.of(rig).find(|it| it.name == name)
    }

    /// All that somebody with these bones can do.
    pub fn of(&self, rig: &str) -> impl Iterator<Item = &Act> {
        self.all.iter().filter(move |it| it.rig == rig)
    }

    fn learn(&mut self, rig: &'static str, moves: Moves) {
        let moves = Arc::new(moves);
        self.all.extend(moves.takes.iter().enumerate().map(|(take, it)| Act {
            rig,
            name: it.name.clone(),
            seconds: (it.moments.len() - 1) as f32 / RATE,
            circle: it.circle,
            moves: moves.clone(),
            take,
        }));
    }
}

/// Packs what scripts/character/acts/make.py has written, one file for each kind of bones.
pub fn prepare(from: &Path, to: &Path, tell: impl Fn(&str)) -> Result<(), String> {
    let mut writer = PackWriter::create(to)?;
    let mut entries = Vec::new();
    for rig in RIGS {
        let own = only_bones(&from.join(format!("{rig}.glb")))?;
        let names: Vec<&str> = own.moves.takes.iter().map(|it| it.name.as_str()).collect();
        let seconds = own.moves.ways.len() as f32 / RATE;
        tell(&format!("{rig}: {} acts of {seconds:.0} s: {}", names.len(), names.join(", ")));
        entries.push(Entry {
            rig: rig.into(),
            ways: writer.add(bytemuck::cast_slice(&own.moves.ways))?,
            hips: writer.add(bytemuck::cast_slice(&own.moves.hips))?,
            down: writer.add(bytemuck::cast_slice(&own.moves.down))?,
            turns: writer.add(bytemuck::cast_slice(&own.moves.turns))?,
            bones: own.bones.into_iter().map(|it| it.name).collect(),
            takes: own.moves.takes,
        });
    }
    writer.finish(entries)
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::*;

    /// Two bones with one animation of `count` moments, in which the first one turns and
    /// moves, as make.py writes it.
    fn file(folder: &Path, rig: &str, circle: bool) {
        let count = 7;
        let mut bytes: Vec<u8> = Vec::new();
        let mut views = Vec::new();
        let mut accessors = Vec::new();
        let mut add = |numbers: &[f32], width: usize| {
            let kind = ["SCALAR", "", "VEC3", "VEC4"][width - 1];
            views.push(serde_json::json!({"buffer": 0, "byteOffset": bytes.len(), "byteLength": numbers.len() * 4}));
            accessors.push(serde_json::json!({
                "bufferView": accessors.len(), "componentType": 5126, "count": numbers.len() / width, "type": kind,
                "min": vec![0.0; width], "max": vec![1.0; width],
            }));
            bytes.extend(numbers.iter().flat_map(|it| it.to_le_bytes()));
            accessors.len() - 1
        };
        let each = |of: &dyn Fn(f32) -> Vec<f32>| (0..count).flat_map(|it| of(it as f32)).collect::<Vec<f32>>();
        let clock = add(&each(&|it| vec![it / RATE]), 1);
        let hips = add(&each(&|it| vec![0.0, 1.0, 0.1 * it]), 3);
        let turns = add(&each(&|it| Quat::from_rotation_y(0.1 * it).to_array().to_vec()), 4);
        let still = add(&each(&|_| Quat::IDENTITY.to_array().to_vec()), 4);
        let ways = add(&each(&|it| vec![0.0, 0.0, 0.2 * it]), 3);
        let tracks = [(0, "translation", hips), (0, "rotation", turns), (1, "rotation", still), (2, "translation", ways), (2, "rotation", still)];
        let channels = [0, 1, 2, 3, 4].map(|it| serde_json::json!({"sampler": it, "target": {"node": tracks[it].0, "path": tracks[it].1}}));
        let json = serde_json::json!({
            "asset": {"version": "2.0"}, "scene": 0, "scenes": [{"nodes": [2]}],
            "nodes": [{"name": "Hips", "children": [1]}, {"name": "RightHand"}, {"name": "Way", "children": [0]}],
            "skins": [{"joints": [0, 1]}],
            "animations": [{
                "name": "wave",
                "samplers": tracks.map(|it| serde_json::json!({"input": clock, "output": it.2})),
                "channels": channels,
                "extras": {
                    "kind": "act", "circle": circle, "down": [[[0, 7]], [[2, 4]]], "marks": [["hit", 3]],
                    "holds": [{"name": "phone", "bone": 1, "turn": [0, 0, 0, 1], "place": [0, 0.1, 0], "moments": [2, 5]}],
                },
            }],
            "buffers": [{"byteLength": bytes.len()}], "bufferViews": views, "accessors": accessors,
        });
        let mut text = json.to_string().into_bytes();
        text.resize(text.len().next_multiple_of(4), b' ');
        let mut whole: Vec<u8> = Vec::new();
        whole.extend(b"glTF\x02\0\0\0");
        whole.extend((28 + text.len() as u32 + bytes.len() as u32).to_le_bytes());
        whole.extend((text.len() as u32).to_le_bytes());
        whole.extend(b"JSON");
        whole.extend(text);
        whole.extend((bytes.len() as u32).to_le_bytes());
        whole.extend(b"BIN\0");
        whole.extend(bytes);
        std::fs::write(folder.join(format!("{rig}.glb")), whole).unwrap();
    }

    #[test]
    fn acts_come_back_as_they_were_written() {
        let folder = std::env::temp_dir().join(format!("studio-acts-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        file(&folder, "rafael", false);
        file(&folder, "crowd", true);
        let pack = folder.join(FILE);
        prepare(&folder, &pack, |_| {}).unwrap();
        let acts = Acts::open(&pack).unwrap();
        assert_eq!(acts.of("rafael").count(), 1);
        assert!(acts.find("rafael", "swim").is_none());

        let once = acts.find("rafael", "wave").unwrap();
        assert!((once.seconds - 0.1).abs() < 1e-6 && !once.circle);
        // Between two moments, and after the end.
        assert!((once.at(2.5 / RATE).hips.z - 0.25).abs() < 1e-5);
        assert!(once.at(2.5 / RATE).turns[0].angle_between(Quat::from_rotation_y(0.25)) < 1e-3);
        assert!((once.at(9.0).hips.z - 0.6).abs() < 1e-5);
        assert!((once.way(3.0 / RATE).0.z - 0.6).abs() < 1e-5);
        assert_eq!(once.mark("hit"), Some(0.05));
        assert_eq!(once.mark("miss"), None);
        assert_eq!((once.down(0.0), once.down(3.1 / RATE)), ([true, false], [true, true]));
        let held = |at: f32| once.holds(at / RATE).map(|it| it.name.as_str()).collect::<Vec<_>>();
        assert_eq!((held(1.0), held(2.1), held(6.0)), (vec![], vec!["phone"], vec![]));

        let circle = acts.find("crowd", "wave").unwrap();
        assert!((circle.at(circle.seconds * 3.0 + 1.0 / RATE).hips.z - 0.1).abs() < 1e-4);
        assert!((circle.at(-1.0 / RATE).hips.z - 0.5).abs() < 1e-4);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn without_a_pack_there_are_no_acts() {
        let acts = Acts::open(Path::new("/nowhere/acts.pack")).unwrap();
        assert_eq!(acts.all.len(), 0);
    }
}
