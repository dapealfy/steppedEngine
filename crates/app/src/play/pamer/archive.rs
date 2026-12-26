//! What had been posted on Pamer before the player came to the island, and the promotions of its
//! businesses. All of the pictures were taken in the game; `scripts/make-pamer.py` has set the
//! promotions.

use super::Kind::{self, Promo};
use super::Kind::{Party, Ride, Trip};

pub struct Story {
    pub photo: &'static [u8],
    /// It moves: the file has several pictures.
    pub moves: bool,
    pub author: &'static str,
    pub place: &'static str,
    pub kind: Kind,
    pub caption: &'static str,
    /// What others have written below it, in that order.
    pub comments: &'static [(&'static str, &'static str)],
}

macro_rules! photo {
    ($image:literal, $author:literal, $place:expr, $kind:ident, $caption:literal, [$($who:literal: $words:literal),+]) => {
        story!($image, false, $author, $place, $kind, $caption, [$($who: $words),+])
    };
}

macro_rules! clip {
    ($image:literal, $author:literal, $place:expr, $kind:ident, $caption:literal, [$($who:literal: $words:literal),+]) => {
        story!($image, true, $author, $place, $kind, $caption, [$($who: $words),+])
    };
}

macro_rules! story {
    ($image:literal, $moves:literal, $author:literal, $place:expr, $kind:ident, $caption:literal, [$($who:literal: $words:literal),+]) => {
        Story {
            photo: include_bytes!(concat!("../../../../../assets/pamer/", $image, ".jpg")), moves: $moves,
            author: $author, place: $place, kind: $kind, caption: $caption, comments: &[$(($who, $words)),+],
        }
    };
}

const SELVA: &str = "La Selva";
const HIGHWAY: &str = "Jalan Tol Nirwana Mandara";
const GARUDA: &str = "Garuda Agung";

/// What people post about the first night in the old cinema of Macanraja, once it is over: the
/// newest first. The pictures were taken in the game, during that night.
pub const NIGHT: &[Story] = &[
    photo!("utara-hall", "nadia.sol", "Bioskop Utara", Party, "Six hours ago you could not move in here. A dead cinema in Macanraja, lamps, a DJ, and a man who says he is nobody.",
        ["sinta": "Wait, the old Utara? In Macanraja?", "nadia.sol": "That one. Hole in the roof and all.", "bagus.w": "Who was the DJ? My ears are still ringing.",
         "rio.kutara": "DJ Lex. My father used to dance to him.", "dewi": "When is the next one?", "ayuning": "The rice at the door was the best part."]),
    photo!("utara-front", "kadek.go", "Macanraja", Ride, "The road home at four in the morning. Twenty of us drove guests to the old cinema all night, five thousand a head. I even brought my grandmother.",
        ["dimas.go": "So that is where every rider was last night.", "ibu.yanti": "The lights went out and everybody cheered. Why?", "kadek.go": "Ask the rice cooker.",
         "raka.rolls": "Same again tomorrow?"]),
];

/// Whoever opens Pamer for the first time sees so many of them, and the others come one by one.
pub const FIRST: usize = 21;

/// The newest first.
pub const STORIES: &[Story] = &[
    photo!("friends", "ayuning", SELVA, Party, "We said one dance. That was an hour ago.",
        ["dewi": "Still here by the speakers!", "agung.k": "You said that last week too.", "lila.bay": "Keep me a spot, I'm parking.", "ayuning": "Hurry, they're playing our song!"]),
    clip!("opening", "pausbiru.club", "Nusa Tiga", Promo, "The island gets a new club. Paus Biru opens this Friday.",
        ["rio.kutara": "Finally something on this side of the bay.", "sinta": "First hundred get in free? I'm sleeping at the door.", "bagus.w": "Who's the DJ?", "pausbiru.club": "That's a surprise. Come and see.", "inta.m": "Friday it is."]),
    photo!("lotus", "nadia.sol", GARUDA, Trip, "Look up. Then look up a little higher.",
        ["bima.walks": "You got both in one shot!", "putri.lens": "What time was this? The light!", "nadia.sol": "Right before noon. Bring water.", "eka": "I've lived here all my life and never been. Shame on me."]),
    photo!("burger", "burgerbagong", "Kutara", Promo, "Tuesday is two-burger day. Bring a friend, or don't.",
        ["gilang": "I never bring a friend.", "wayan.b": "Next to the banyan tree, right?", "burgerbagong": "Right there. Follow the smell.", "tari": "See you in ten minutes."]),
    photo!("drive", "dimas.go", HIGHWAY, Ride, "Passenger seat today. Finally got the mountain in frame.",
        ["raka.rolls": "Best stretch of the highway.", "yoga.t": "Clear day! Usually it's all cloud up there.", "dimas.go": "Ten minutes later it was."]),
    clip!("salsa", "laselva", SELVA, Promo, "Salsa tonight. Come alone, leave with a dance partner.",
        ["nia.sun": "Who wants the first dance?", "adi.steps": "Me, but I count out loud.", "sari.nights": "Two cocktails for one? Say no more.", "laselva": "Until eleven. Don't be late."]),
    photo!("hero", "tugu.tales", "Bundaran Wira", Trip, "Everybody drives around him. Nobody ever stops to say hello.",
        ["made.s": "My grandfather helped to put him up there.", "tugu.tales": "Tell me more! I'd love to hear that.", "putu.r": "I always thought he was calling a taxi."]),
    photo!("cocktails", "sari.nights", SELVA, Party, "He remembered my order from last week.",
        ["lia.late": "Mine too. How does he do it?", "rama": "You order the same thing every night, Sari.", "sari.nights": "That's not the point."]),
    clip!("half", "terangbulan", "Kutara", Promo, "Half price on everything in the shop, for one day only.",
        ["ibu.yanti": "Even the rice cookers?", "terangbulan": "Even the rice cookers.", "ketut.jr": "Mum has already left the house.", "ayu.p": "Last time the queue went round the corner."]),
    photo!("monument", "putri.lens", "Monumen Genta Agung", Trip, "Found a gap in the trees on my morning walk.",
        ["lina.k": "The mountain peeking out!", "bayu": "Free on Sundays, by the way.", "putri.lens": "Good to know. The stairs are worth it."]),
    photo!("volcano", "yoga.t", HIGHWAY, Trip, "Rode over the water to get this one.",
        ["dimas.go": "Now you know why I keep taking that road.", "wulan": "Is that smoke or a cloud?", "yoga.t": "A cloud. I hope."]),
    clip!("merak_night", "merak.club", "Merak", Promo, "Follow the peacock.",
        ["nadia.sol": "Save a spot for two.", "aldi": "Shoes or no shoes this time?", "merak.club": "Shoes, Aldi.", "dewi": "Still the prettiest front on the island."]),
    photo!("bridge", "made.after", SELVA, Party, "Just got in. Meet me on the red bridge.",
        ["ayuning": "Coming through the gate now.", "made.after": "I can see you. Look up!"]),
    photo!("rice", "pakwayan.sawah", "Sawah Renaya", Trip, "Good rain, good year.",
        ["ibu.yanti": "Keep a sack for me, Pak.", "lila.bay": "So green it looks painted.", "pakwayan.sawah": "Painted with my back, girl."]),
    photo!("donuts", "donatdrama", "Kutara", Promo, "Six for the price of five. We can't count and we don't care.",
        ["tari": "The mint one. Always the mint one.", "gilang": "I came for one. I left with twelve.", "inta.m": "Are you open on Sunday?", "donatdrama": "Every day until they're gone."]),
    photo!("dancing", "nia.sun", SELVA, Party, "The shoes lasted about ten minutes.",
        ["adi.steps": "Worth every blister.", "nia.sun": "Ask me again tomorrow.", "rio.kutara": "Whose sandals are on the bar?"]),
    photo!("underpass", "raka.rolls", "Simpang Tugu Wira", Ride, "They finally cleaned the walls. Look at those carvings.",
        ["putu.r": "I only ever see brake lights down there.", "tugu.tales": "Every panel tells a story. Slow down once!", "raka.rolls": "The one behind me didn't agree."]),
    photo!("driver", "rydego", "Nirwana", Promo, "No boss, no desk. Go online whenever you like.",
        ["kadek.r": "No boss, but my mother.", "bagus.w": "How much on a rainy day?", "kadek.r": "Rainy days are the good ones."]),
    photo!("garuda", "bima.walks", GARUDA, Trip, "First glimpse from the steps. Worth the climb.",
        ["eka": "How many steps is that?", "bima.walks": "I stopped counting when I stopped breathing."]),
    photo!("front", "laselva", SELVA, Promo, "Through the arch and over the pond. See you tonight.",
        ["made.after": "I know that door.", "wulan": "Do I need to book?", "laselva": "Just come early."]),
    photo!("river", "lina.k", "Sungai Jernih", Trip, "My street, from the bridge. The kids were swimming a minute ago.",
        ["ketut.jr": "That was me! Send me the other one.", "ayu.p": "I miss that river."]),
    clip!("komodo", "komodoclub", "Komodo Club", Promo, "Full moon on Saturday. Three floors, one moon.",
        ["rama": "I still have glitter from the last one.", "sinta": "Free before ten, so I'll be there at nine.", "komodoclub": "Smart woman."]),
    photo!("waterfall", "langit.drone", "Air Terjun Selendang", Trip, "You hear it long before you see it.",
        ["bima.walks": "How do you get down there?", "langit.drone": "There's a path on the left. Wet shoes guaranteed.", "wulan": "Adding it to the list."]),
    photo!("surf", "ombakbaru", "Pantai Kutara", Promo, "Thirty percent off all lessons this week.",
        ["tari": "Do you teach people who are afraid of water?", "ombakbaru": "Half of our teachers were.", "yoga.t": "Stood up on day one. For one second."]),
    photo!("curve", "raka.rolls", HIGHWAY, Ride, "One more bend and we're at the coast.",
        ["dimas.go": "Windows down all the way.", "lina.k": "I can smell the salt from here."]),
    clip!("sunset", "tirtasenja", "Tirta Senja", Promo, "Good music, cold glasses, and the sun does the rest.",
        ["lia.late": "Before five? I get up at five.", "nia.sun": "Bring the big umbrella this time.", "tirtasenja": "We've got you."]),
    photo!("lounge", "lia.late", SELVA, Party, "Found the quiet room under the umbrellas.",
        ["sari.nights": "I'll bring the drinks.", "lia.late": "I'll be on the leather one. Asleep."]),
    photo!("boats", "nusakarang.boats", "Nusa Karang", Promo, "Kids sail for free on Sundays.",
        ["ibu.yanti": "Does a husband count as a kid?", "nusakarang.boats": "Only if he can swim."]),
    photo!("sundown", "wulan", "Pantai Ulukarang", Trip, "No filter. My phone just gave up.",
        ["eka": "Same sun, different balcony.", "putri.lens": "Leave it like that. It's perfect."]),
    photo!("crowd", "agung.k", SELVA, Party, "Everybody here can dance. Except me.",
        ["ayuning": "I saw you. It's true.", "agung.k": "Thanks for the support.", "adi.steps": "Come on Wednesday, I'll teach you."]),
    photo!("summer", "kacasurya", "Kutara", Promo, "Up to 70% off, until it rains.",
        ["rio.kutara": "It rained this morning.", "kacasurya": "That was a cloud. It doesn't count."]),
    photo!("villa", "sawahestate", "Canggala", Promo, "Stay two nights and the third one is on us.",
        ["nadia.sol": "Is that pool heated?", "sawahestate": "By the sun, all day long.", "gilang": "I'll take the terrace. Just the terrace."]),
    photo!("disco", "dewi", SELVA, Party, "They took my request. Third song in!",
        ["laselva": "Good taste, Dewi.", "aldi": "So that was you. My feet hurt."]),
    photo!("merak", "aldi", "Merak", Party, "They let me in with sandals. Once.",
        ["merak.club": "Never again.", "rama": "Legend."]),
];
