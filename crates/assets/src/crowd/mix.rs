//! Puts people together: which head goes with which clothes, how tall they are, and how
//! heavy.

use glam::Vec3;

use super::{Bone, Clothes, Dye, Feet, Look, Sex, Skirt, Wardrobe};

/// How many looks everybody has for the street, and how many for the beach.
const EACH: [usize; 2] = [7, 2];

/// Which numbers a skeleton has before the ribs of a skirt. Matches bones.rs in studio-play.
const SWING: usize = 26;

/// What nobody wears together, by parts of their names.
const NEVER: [[&str; 2]; 5] = [
    ["shirt-long", "board-shorts"],
    ["shirt-long", "joggers"],
    ["shirt-long", "cargo-shorts"],
    ["batik-shirt", "joggers"],
    ["football-jersey", "chinos"],
];

/// What only somebody of the story wears.
pub(super) const OWN: [&str; 18] = [
    "m-feather-shirt",
    "m-rider-jacket",
    "m-rider-jacket-old",
    "f-vest-blouse",
    "m-watchman-shirt",
    "m-club-polo",
    "m-undershirt",
    "m-dock-shorts",
    "m-linen-worn",
    "m-police-shirt",
    "f-police-shirt",
    "f-police-trousers",
    "m-kecak-hanoman",
    "m-kecak-ravana",
    "m-kecak-rama",
    "f-kecak-head",
    "f-kecak-dress",
    "m-kecak-cloth",
];

/// Whose fingers would reach into their own trousers beside the thighs, and how much further out
/// their hands hang, in metres.
const ASIDE: [(&str, f32); 2] = [("kadek", 0.030), ("rusli", 0.030)];

/// The trousers of the police, and their black boots.
const DARK: [u8; 3] = [31, 37, 56];
const BOOTS: [u8; 3] = [26, 26, 28];

/// Somebody of the story, made of what the wardrobe has.
struct Role {
    name: &'static str,
    /// Whose head they have. All but the guard, the one who sells guns and those who sing have one that nobody
    /// else has.
    head: &'static str,
    /// What they wear above and below, or nothing.
    wears: [&'static str; 2],
    feet: Feet,
    size: f32,
    build: f32,
    dyed: [Option<[u8; 3]>; 2],
    shoes: [u8; 3],
}

/// Somebody of the four who dance, in a costume that has a head, hands and feet of its own.
const fn dancer(name: &'static str, head: &'static str, wears: [&'static str; 2], size: f32) -> Role {
    Role { name, head, wears, feet: Feet::Own, size, build: 0.0, dyed: [None, None], shoes: [0; 3] }
}

/// One of the men around them, who wear nothing but a cloth around their hips.
const fn singer(name: &'static str, head: &'static str, size: f32, build: f32) -> Role {
    Role { name, head, wears: ["", "m-kecak-cloth"], feet: Feet::Bare, size, build, dyed: [None, None], shoes: [0; 3] }
}

const CAST: [Role; 25] = [
    Role {
        name: "bobby",
        head: "bobby",
        wears: ["m-feather-shirt", "m-chinos"],
        feet: Feet::Trainers,
        size: 0.985,
        build: 1.0,
        dyed: [Some([24, 92, 70]), Some([206, 200, 188])],
        shoes: [226, 224, 220],
    },
    Role {
        name: "udin",
        head: "udin",
        wears: ["m-rider-jacket", "m-chinos"],
        feet: Feet::Trainers,
        size: 0.965,
        build: -0.55,
        dyed: [None, Some([50, 58, 78])],
        shoes: [44, 45, 48],
    },
    Role {
        name: "tini",
        head: "tini",
        wears: ["f-vest-blouse", "f-linen-trousers"],
        feet: Feet::Strap,
        size: 0.90,
        build: 0.95,
        dyed: [None, Some([60, 58, 62])],
        shoes: [62, 44, 34],
    },
    Role {
        name: "nyoman",
        head: "nyoman",
        wears: ["m-batik-shirt", "m-chinos"],
        feet: Feet::Thong,
        size: 0.92,
        build: -0.5,
        dyed: [Some([110, 104, 96]), Some([108, 100, 84])],
        shoes: [62, 44, 34],
    },
    Role {
        name: "togar",
        head: "togar",
        wears: ["m-club-polo", "m-chinos"],
        feet: Feet::Trainers,
        size: 1.08,
        build: 0.75,
        dyed: [None, Some([30, 30, 34])],
        shoes: [30, 30, 32],
    },
    Role {
        name: "gede",
        head: "gede",
        wears: ["m-watchman-shirt", "m-chinos"],
        feet: Feet::Trainers,
        size: 0.965,
        build: -0.45,
        dyed: [None, Some([38, 42, 56])],
        shoes: [40, 38, 38],
    },
    Role {
        name: "guard",
        head: "southeastasian-m-short",
        // As Togar, who works at the other door of the club.
        wears: ["m-club-polo", "m-chinos"],
        feet: Feet::Trainers,
        size: 1.0,
        build: 0.1,
        dyed: [None, Some([34, 34, 38])],
        shoes: [38, 38, 40],
    },
    Role {
        name: "komang",
        head: "komang",
        wears: ["f-blouse", "f-midi-skirt"],
        feet: Feet::Strap,
        size: 0.87,
        build: 0.9,
        dyed: [Some([150, 74, 50]), Some([40, 38, 44])],
        shoes: [52, 74, 78],
    },
    Role {
        name: "kadek",
        head: "kadek",
        wears: ["m-rider-jacket-old", "m-jeans"],
        feet: Feet::Trainers,
        size: 0.97,
        build: -0.6,
        dyed: [None, Some([74, 92, 122])],
        shoes: [150, 144, 134],
    },
    Role {
        name: "rusli",
        head: "rusli",
        wears: ["m-undershirt", "m-dock-shorts"],
        // His rubber boots belong to the shorts: they have a picture of their own.
        feet: Feet::Bare,
        size: 1.01,
        build: 0.8,
        dyed: [None, None],
        shoes: [44, 58, 48],
    },
    Role {
        name: "lex",
        head: "lex",
        wears: ["m-linen-worn", "m-chinos"],
        // He has lost his shoes somewhere.
        feet: Feet::Bare,
        size: 1.05,
        build: -0.1,
        dyed: [None, Some([150, 142, 124])],
        shoes: [120, 96, 70],
    },
    // Who sells guns, for whom somebody of the streets has to do as well.
    Role {
        name: "alvaro",
        head: "southeastasian-m-long",
        wears: ["m-denim-shirt", "m-chinos"],
        feet: Feet::Trainers,
        size: 1.0,
        build: 0.3,
        dyed: [None, Some([46, 48, 54])],
        shoes: [58, 44, 34],
    },
    Role {
        name: "officer",
        head: "officer",
        wears: ["m-police-shirt", "m-chinos"],
        feet: Feet::Trainers,
        size: 1.02,
        build: 0.35,
        dyed: [None, Some(DARK)],
        shoes: BOOTS,
    },
    Role {
        name: "officer2",
        head: "officer2",
        wears: ["m-police-shirt", "m-chinos"],
        feet: Feet::Trainers,
        size: 0.985,
        build: -0.25,
        dyed: [None, Some(DARK)],
        shoes: BOOTS,
    },
    Role {
        name: "officer3",
        head: "officer3",
        wears: ["f-police-shirt", "f-police-trousers"],
        feet: Feet::Trainers,
        size: 0.95,
        build: -0.05,
        dyed: [None, Some(DARK)],
        shoes: BOOTS,
    },
    dancer("hanoman", "hanoman", ["m-kecak-hanoman", ""], 0.98),
    dancer("ravana", "hanoman", ["m-kecak-ravana", ""], 1.03),
    dancer("rama", "hanoman", ["m-kecak-rama", ""], 0.97),
    dancer("sita", "sita", ["f-kecak-head", "f-kecak-dress"], 0.93),
    singer("singer", "southeastasian-m-short", 0.97, 0.05),
    singer("singer2", "southeastasian-m-medium", 0.95, -0.35),
    singer("singer3", "southasian-m-short", 0.98, 0.45),
    singer("singer4", "southasian-m-medium", 0.96, -0.1),
    singer("singer5", "southeastasian-m-short", 0.94, 0.75),
    singer("singer6", "southeastasian-m-medium", 0.99, 0.2),
];

/// Whether a top and what is worn below it may go together. What only somebody of the story
/// wears goes with nothing but the rest of it.
pub(super) fn go_together(names: [&str; 2]) -> bool {
    !names.iter().any(|it| OWN.contains(it)) || CAST.iter().any(|it| it.wears == names)
}

/// Whether somebody of the story wears it, who is seen from closer by than anybody else.
pub(super) fn is_worn_by_cast(name: &str) -> bool {
    CAST.iter().any(|it| it.wears.contains(&name))
}

/// Whether only the police wear it.
pub(super) fn is_of_police(name: &str) -> bool {
    name.contains("-police-")
}

/// Whether it is only worn for the fire dance.
pub(super) fn is_of_show(name: &str) -> bool {
    name.contains("-kecak-")
}

/// Where it comes in the row of all garments. What was added later than the rest comes behind it, or everybody
/// in the streets would get another number, and with it another build.
pub(super) fn turn(name: &str) -> u8 {
    if is_of_show(name) { 2 } else { is_of_police(name).into() }
}

/// Whether it is the head of somebody of the story, whom nobody else ever looks like.
fn is_known(name: &str) -> bool {
    CAST.iter().any(|it| it.name == name)
}

/// Who of the story wears these together, if they have a head and hands of their own.
pub(super) fn wearer(names: [&str; 2]) -> Option<&'static str> {
    CAST.iter().find(|it| it.head == it.name && it.wears == names && !names.iter().any(|it| is_of_show(it))).map(|it| it.name)
}

/// A row of numbers by chance that is the same whenever it begins with the same seed.
struct Dice(u64);

impl Dice {
    fn draw(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut it = self.0;
        it = (it ^ (it >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        it = (it ^ (it >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        it ^ (it >> 31)
    }

    fn share(&mut self) -> f32 {
        (self.draw() >> 40) as f32 / (1u64 << 24) as f32
    }

    /// Most of all around the middle of -1 to 1.
    fn around(&mut self) -> f32 {
        self.share() + self.share() + self.share() - 1.5
    }

    /// Takes one of them out, at random.
    fn take<T>(&mut self, from: &mut Vec<T>) -> Option<T> {
        (!from.is_empty()).then(|| from.swap_remove((self.draw() >> 33) as usize % from.len()))
    }
}

impl Wardrobe {
    /// What an attire is called.
    pub fn name(&self, attire: usize) -> String {
        let it = &self.attires[attire];
        let names: Vec<&str> = [it.top, it.below].into_iter().flatten().map(|it| self.garments[it].name.as_str()).collect();
        names.join(" and ")
    }

    /// Shoes of a kind for a sex.
    pub fn shoes_for(&self, sex: Sex, feet: Feet) -> Option<usize> {
        self.shoes.iter().position(|it| it.sex == sex && it.feet == feet)
    }

    /// Somebody in one attire, `size` times as tall as the shared body, and as heavy as
    /// `build` says.
    pub fn look(&self, person: usize, attire: usize, shoes: usize, size: f32, build: f32) -> Look {
        let (head, worn, shod) = (&self.heads[person], &self.attires[attire], &self.shoes[shoes]);
        let body = &self.bodies[usize::from(head.sex == Sex::Female)];
        let lift = shod.lift;
        let place = |at: Vec3| at * size + Vec3::Y * lift;
        let mut bones: Vec<Bone> = body.bones.iter().map(|it| Bone { at: place(it.at), ..it.clone() }).collect();
        let number = |bones: &[Bone], name: &str| bones.iter().position(|it| it.name == name);
        bones.push(Bone { name: "Swing".into(), parent: number(&bones, "Head"), at: place(head.swing) });
        debug_assert_eq!(bones.len(), SWING + 1);
        let garments = [worn.top, worn.below].into_iter().flatten().map(|it| &self.garments[it]);
        let hanging = garments.clone().find(|it| it.skirt.is_some());
        for it in hanging.iter().flat_map(|it| &it.ribs) {
            bones.push(Bone { name: it.name.clone(), parent: number(&bones, &it.parent), at: place(it.at + build * it.heavier) });
        }
        let high = |it: f32| it * size + lift;
        // A heavy leg is about two centimetres thicker all around.
        let thick = |it: [f32; 2], more: f32| it.map(|it| (it + more * build) * size);
        Look {
            name: format!("{} in {}", head.name, self.name(attire)),
            sex: head.sex,
            cast: None,
            own: Clothes::default(),
            person,
            attire,
            shoes,
            wears: [worn.top, worn.below].map(|it| it.map(|it| self.garments[it].name.clone())),
            feet: shod.feet,
            swims: worn.swims,
            size,
            build,
            bones,
            skirt: hanging.and_then(|it| it.skirt).map(|it| Skirt { top: high(it.top), bend: high(it.bend), low: high(it.low), ..it }),
            lift,
            tall: high(head.tall),
            thigh: thick(body.thigh, 0.022),
            shin: thick(body.shin, 0.010),
            wide: (worn.wide.max(body.wide) + 0.040 * build.max(-0.5)) * size,
        }
    }

    /// Everybody in several attires, by chance, and behind them the people of the story. The
    /// same seed gives the same people.
    pub fn looks(&self, seed: u64) -> Vec<Look> {
        let mut dice = Dice(seed);
        let mut looks = Vec::new();
        let never = |attire: usize| {
            let name = self.name(attire);
            NEVER.iter().any(|pair| pair.iter().all(|it| name.contains(it))) || OWN.iter().any(|it| name.contains(it))
        };
        // Everything is worn about as often as everything else: first by whoever comes
        // first, and again only when all of it is out in the streets.
        let all = |sex: Sex, swims: bool| -> Vec<usize> {
            (0..self.attires.len()).filter(|&it| self.attires[it].sex == sex && self.attires[it].swims == swims && !never(it)).collect()
        };
        for sex in [Sex::Male, Sex::Female] {
            let heads: Vec<usize> = (0..self.heads.len()).filter(|&it| self.heads[it].sex == sex && !is_known(&self.heads[it].name)).collect();
            for (swims, each) in [false, true].into_iter().zip(EACH) {
                let mut left = Vec::new();
                for _ in 0..each {
                    for &person in &heads {
                        if left.is_empty() {
                            left = all(sex, swims);
                        }
                        let Some(attire) = dice.take(&mut left) else { continue };
                        let shoes = self.shoes_for(sex, self.feet(attire, swims, &mut dice));
                        let Some(shoes) = shoes.or_else(|| self.shoes.iter().position(|it| it.sex == sex)) else { continue };
                        // Women are a little shorter on average.
                        let mean = if sex == Sex::Male { 1.0 } else { 0.95 };
                        let size = (mean + 0.058 * dice.around()).clamp(0.87, 1.105);
                        let build = (0.73 * dice.around() + 0.08).clamp(-0.63, 0.94);
                        looks.push(self.look(person, attire, shoes, size, build));
                    }
                }
            }
        }
        looks.extend(CAST.iter().filter_map(|it| self.plays(it)));
        looks
    }

    /// Somebody of the story, if all that they need is there.
    fn plays(&self, role: &Role) -> Option<Look> {
        let person = self.heads.iter().position(|it| it.name == role.head)?;
        let worn = role.wears.into_iter().filter(|it| !it.is_empty()).collect::<Vec<_>>().join(" and ");
        let attire = (0..self.attires.len()).find(|&it| self.name(it) == worn)?;
        let shoes = self.shoes_for(self.heads[person].sex, role.feet)?;
        let [top, below] = role.dyed.map(|fabric| Dye { fabric, turn: 0.0 });
        let own = Clothes { top, below, shoes: role.shoes, ..Clothes::default() };
        let look = self.look(person, attire, shoes, role.size, role.build);
        let aside = ASIDE.iter().find(|it| it.0 == role.name).map_or(0.0, |it| it.1);
        Some(Look { name: role.name.into(), cast: Some(role.name.into()), own, wide: look.wide + aside, ..look })
    }

    /// What goes with an attire on the feet.
    fn feet(&self, attire: usize, swims: bool, dice: &mut Dice) -> Feet {
        let name = self.name(attire);
        let is = |names: &[&str]| names.iter().any(|it| name.contains(it));
        let luck = dice.share();
        if swims {
            return if luck < 0.6 { Feet::Bare } else { Feet::Thong };
        }
        // How many of a hundred wear trainers, and how many of the others flip-flops.
        let (trainers, thongs) = if is(&["dress", "kaftan", "sarong", "skirt", "jumpsuit"]) {
            (0.18, 0.35)
        } else if is(&["shorts"]) {
            (0.55, 0.7)
        } else {
            (0.86, 0.5)
        };
        if luck < trainers {
            Feet::Trainers
        } else if (luck - trainers) / (1.0 - trainers) < thongs {
            Feet::Thong
        } else {
            Feet::Strap
        }
    }
}
