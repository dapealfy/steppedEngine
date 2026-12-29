//! What people write on Pamer: below their own pictures, and below those of others.

use studio_play::crowd::Outing;

use super::Kind;

/// Those who write something below what others post.
const OTHERS: [&str; 26] = [
    "dewi", "agung.k", "aldi", "eka", "lila.bay", "lina.k", "gilang", "wayan.b", "sinta", "rio.kutara", "tari", "putu.r", "bayu",
    "inta.m", "ketut.jr", "wulan", "rama", "ayu.p", "yoga.t", "made.s", "bagus.w", "ibu.yanti", "nia.sun", "raka.rolls", "kadek.r", "sari.nights",
];

const PARTY: [&str; 16] = [
    "On my way!", "Save me a dance.", "How late are you staying?", "Is there still a queue?", "You look so happy!", "That song again?",
    "Why does nobody tell me these things?", "I can hear this picture.", "Tell the bartender I said hi.", "Tomorrow is going to hurt.",
    "Wait, I'm there too! Where are you?", "Best outfit of the night.", "Ten minutes. Don't leave.", "Drink some water in between!",
    "I was asleep, and now I'm not.", "Who's that behind you?",
];
const RIDE: [&str; 14] = [
    "Ride safe!", "I know that road.", "Take me along next time.", "Eyes on the road!", "Nice bike. Is it new?", "Who's holding the handlebar?",
    "Fill it up before the hills.", "That helmet suits you.", "Where are you off to?", "Same road, other direction. I waved!",
    "Bring back some fruit.", "Watch out for the dogs by the temple.", "Smooth road today?", "One hand on the phone? Really?",
];
const STREET: [&str; 14] = [
    "Coffee? I'm two streets away.", "You look rested. Finally.", "I love that street in the morning.", "Call me when you're back.",
    "Nice shirt!", "Try the warung on the corner.", "Too hot to walk. Respect.", "Is that near the market?", "Say hi to your mum.",
    "New haircut?", "You walked? All of it?", "Smile a bit more!", "I just saw you! Turn around.", "Have a good one.",
];
const SIGHT: [&str; 14] = [
    "Love this shot.", "Take me there!", "What a view.", "Was it busy?", "I never get tired of it.", "The sky did its part too.",
    "Best with nobody around.", "Bring water, there's no shade.", "We went there with school.", "How far is it from the car park?",
    "This is my new wallpaper.", "Looks smaller on my phone.", "I should really go there again.", "You found the good corner.",
];
const CRASH: [&str; 18] = [
    "Is everybody okay?", "I heard that from my kitchen!", "Please drive slowly, people.", "Did somebody call for help?", "Third one this month on that road.",
    "That's going to be expensive.", "Glad they walked away.", "Traffic is stuck all the way back.", "My uncle can fix that bumper.",
    "Put the phone down and help them!", "They came out of nowhere, right?", "I take that road every day. Scary.", "Hope the driver is fine.",
    "Take the other way, everyone.", "Who had the green light?", "The road was wet, wasn't it?", "Oh no. That was a nice car.", "Everyone's fine, I was there. Just a big scare.",
];
const PROMO: [&str; 10] = [
    "Count me in.", "See you there!", "Is there parking?", "Tag your friends, I have none.", "Until when?", "My wallet says no. My heart says yes.",
    "Finally!", "Do you take cards?", "I'm bringing the whole office.", "Who's coming with me?",
];

fn pool(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Party => &PARTY,
        Kind::Promo => &PROMO,
        Kind::Ride => &RIDE,
        Kind::Street => &STREET,
        Kind::Trip => &SIGHT,
        Kind::Incident => &["Is everyone okay?", "My bus goes right past there.", "Please stay back.", "Anyone know what happened before this?", "I can see my shop!", "You should have called me.", "I was just there!", "That's my street.", "Did anyone call for help?", "I heard the shouting from upstairs."],
        Kind::Crash => &CRASH,
    }
}

/// Mixes up a number, always in the same way.
fn mixed(of: usize) -> usize {
    let it = (of as u64).wrapping_add(0x9e37_79b9_7f4a_7c15).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    ((it ^ (it >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb) >> 33) as usize
}

/// How many will write something below a post by themselves.
pub fn crowd(kind: Kind, seed: usize) -> usize {
    let least = match kind {
        Kind::Crash => 5,
        Kind::Party => 3,
        _ => 2,
    };
    least + mixed(seed) % 4
}

/// Who writes next below a post, and what: something that nobody has written there yet.
pub fn reply(kind: Kind, seed: usize, author: &str, so_far: &[(String, String)]) -> Option<(String, String)> {
    let (words, begin) = (pool(kind), mixed(seed.wrapping_mul(31) + so_far.len()));
    let fresh = |it: &&str| so_far.iter().all(|(_, words)| words != *it);
    let text = (0..words.len()).map(|it| words[(begin + it) % words.len()]).find(fresh)?;
    let quiet = |it: &&str| *it != author && so_far.iter().all(|(who, _)| who != *it);
    let who = (0..OTHERS.len()).map(|it| OTHERS[(begin / 7 + it) % OTHERS.len()]).find(quiet)?;
    Some((who.into(), text.into()))
}

/// What somebody writes below their own picture.
pub fn selfie(outing: Outing, turn: usize) -> &'static str {
    let words: &[&str] = match outing {
        Outing::Door(_) => &["Made it to the door!", "I'm outside. Where are you?", "Look who finally showed up.", "Meet me out front.", "Five more minutes and I'm in."],
        Outing::Party(_) => &["Just got here and I've already lost my friends.", "I can feel the bass in my shoes.", "One more song. I mean it this time.", "Everyone made it out tonight!", "Nobody wanted to come. Look at them now.", "Too loud to talk, so here's my face."],
        Outing::Ride => &["Two wheels and a full tank.", "Taking the long way home.", "Love this little bike.", "Just me and the road today.", "Wind did my hair.", "Late, but in a good mood."],
        Outing::Street => &["Took a wrong turn. Keeping it.", "Anyone nearby for coffee?", "Taking the scenic route.", "Walked all the way here.", "Day off. Finally.", "New shoes, same street."],
    };
    words[turn % words.len()]
}

pub fn sight(turn: usize) -> &'static str {
    ["I came for five minutes. I stayed an hour.", "Nobody told me it was this big.", "You have to stand here once.", "My neck hurts. Worth it.",
        "Every photo of it is too small.", "Showing my cousins around today.", "The light was just right.", "Still my favourite spot on the island."][turn % 8]
}

pub fn incident(what: studio_play::crowd::Incident, wet:bool, turn:usize, person:usize)->&'static str {
    use studio_play::crowd::Incident::*;
    let words:&[&str]=match what {
        Fight=>&["I looked up from my noodles and a punch went past.", "who swings first in broad daylight??", "This is why I make my brother walk me home.", "Can someone get between these two before somebody gets hurt?", "I was going to crop the fight out but that's the whole video", "Two fists and zero sense.", "Anybody recognise the guy throwing punches?", "My hands were shaking so badly I nearly dropped this."],
        Shove=>&["He actually put both hands on him.", "no way he just shoved him like that", "And here's where I decided to cross the road.", "Keep your hands to yourself. How hard is it?", "That push came out of nowhere.", "Please tell me they left it at that.", "Back up a bit, boys.", "One little push and the whole street stops."],
        Collision=>&["Someone's down. Give them room.", "I didn't see the impact. I heard it.", "Slow down. People walk here.", "That could have been any one of us.", "I've never been so glad I missed the light.", "If you know the family please check on them.", "How many more before we get a crossing?", "Taking the long way home after this."],
        Theft=>&["Wait. Whose ride was that?", "Somebody tell the owner which way they went.", "Got a few seconds of it before they took off.", "I thought they knew each other at first.", "Did anyone catch the plate?", "Checking my locks twice tonight.", "Owner's going to want this clip.", "that's one way to skip the taxi queue"],
        Argument=>&["I walked past twice. Still arguing.", "Volume up if you want the neighbourhood gossip.", "Mum, this is why I missed your call.", "Someone get these two a referee.", "No idea who started it. Both very committed.", "The pavement has a live show today.", "Can you two take this inside?", "I only came out for milk 😭"],
        Shooting=>&["Those were shots. Real ones.", "Everybody down here is running.", "I thought it was fireworks. It was not fireworks.", "I'm behind a parked car. Please stay away from this street.", "He just pulled out a gun in the middle of the day.", "My ears are still ringing.", "Somebody call the police, my hands won't stop shaking.", "Stay inside. All of you. I mean it."],
        Blast=>&["Something just blew up.", "The windows shook all the way up here.", "I felt that in my chest.", "What WAS that?", "Smoke everywhere. I can't see the end of the street.", "Every car alarm on the island is going off.", "I'm okay. I'm okay. Just very loud.", "Nobody go near there, please."],
        Trespass=>&["That gate is definitely closed to visitors.", "Someone's about to miss their flight.", "Security's got company.", "Wrong entrance, mate.", "Turns out those signs mean it.", "Airport queue just got interesting."],
    };
    let rain=&["All this in the pouring rain.", "sorry about the water on the lens", "We were all trying to stay dry and then this happened."];
    let n=(turn+mixed(person))%(words.len()+if wet {rain.len()}else{0});
    if n<words.len(){words[n]}else{rain[n-words.len()]}
}

pub fn crash(turn: usize) -> &'static str {
    ["This just happened right in front of me.", "Big bang, lots of glass. Drive carefully!", "Heard it before I saw it. Take another road.", "And that's why you keep your distance.",
        "Traffic is not moving. Now you know why.", "Somebody was in a hurry.", "Everybody out of the car, thank God.", "Five seconds earlier and that was me."][turn % 8]
}

/// What somebody is called there. It is always the same for the same person.
pub fn handle(woman: bool, person: usize) -> String {
    let names = if woman { ["putu", "sinta", "ayu", "lila", "inta", "dewi", "komang", "rani"] } else { ["adi", "ari", "eka", "bayu", "rio", "rama", "nyoman", "dito"] };
    let ends = ["_", ".id", ".m", ".s", "88", ".jpg", "_nirwana", ".w", "21"];
    format!("{}{}", names[person % names.len()], ends[person / names.len() % ends.len()])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn captions_cover_each_incident_without_repeating_the_first_six() {
        use studio_play::crowd::Incident::*;
        for what in [Fight,Shove,Theft,Collision,Argument,Trespass,Shooting,Blast] {
            for wet in [true,false] {
                let seen:std::collections::HashSet<_>=(0..6).map(|n|incident(what,wet,n,4)).collect();
                assert_eq!(seen.len(),6);
            }
        }
    }

    #[test]
    fn nobody_repeats_what_somebody_else_has_written() {
        for kind in [Kind::Party, Kind::Promo, Kind::Ride, Kind::Street, Kind::Trip, Kind::Crash, Kind::Incident] {
            for seed in 0..60 {
                let mut all: Vec<(String, String)> = Vec::new();
                for _ in 0..crowd(kind, seed) {
                    let next = reply(kind, seed, "dewi", &all).expect("there is enough to say");
                    assert!(next.0 != "dewi" && all.iter().all(|it| it.0 != next.0 && it.1 != next.1), "{next:?} in {all:?}");
                    all.push(next);
                }
            }
        }
    }
}
