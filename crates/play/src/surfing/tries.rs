//! Tries it out: somebody who presses keys as players do, at every beach, on many waves, and once all of it from the
//! rack on the beach to the swim after a fall.

use std::sync::Arc;

use glam::{Vec2, vec2, vec3};
use studio_core::surf::{SPOTS, Spot};
use studio_core::{HeightField, Network, Swell};
use studio_town::Settled;
use studio_town::beach::{Camp, CampKind};

use super::judge::{End, Judge, Move, Records};
use super::ride::{News, Ride, Sea, Stance, Wants, Why};
use crate::STEP;
use crate::crowd::Luck;
use crate::land::Land;
use crate::math::{heading_of, turn_between, way_of};
use crate::{Controls, Play, Start};

/// The sea in front of one of the beaches, whose bed goes down evenly.
fn beach(spot: &'static Spot) -> Land {
    let (size, count) = (8192.0, 1025);
    let cell = size / (count - 1) as f32;
    let heights = (0..count * count).map(|index| {
        let at = vec2((index % count) as f32 * cell - 0.5 * size, (index / count) as f32 * cell - 0.5 * size);
        -0.036 * spot.own(at).y.clamp(-60.0, 900.0)
    });
    Land {
        heights: Arc::new(HeightField::new(size, count, heights.collect())),
        roads: Arc::new(Network::default()),
        settled: Arc::new(Settled::default()),
        sea: Some(0.0),
        pools: Vec::new(),
        swell: Swell { waves: Vec::new(), coasts: true },
    }
}

/// How a ride went.
#[derive(Debug, Default)]
struct Told {
    caught: bool,
    /// How far it had broken past him as he got up, and how many seconds he was on his feet, and those on the open face.
    curl: f32,
    stood: f32,
    open: f32,
    along: f32,
    top: f32,
    tube: f32,
    lands: usize,
    end: Option<End>,
    why: Option<Why>,
    score: f32,
    moves: Vec<Move>,
    lines: Vec<String>,
}

/// Somebody waits at `right` along the shore, so many metres further out than a usual wave breaks there, for the
/// wave of that number. Once it is `early` seconds away they paddle, they stand up as soon as they can, and
/// then press what `keys` says, which is told how many seconds they have been on their feet.
fn surfs(land: &Land, spot: &'static Spot, number: i32, (right, further, early): (f32, f32, f32), keys: &mut dyn FnMut(f32, &Ride) -> Wants) -> Told {
    let peel = if right < spot.peak { spot.peels[0] } else { spot.peels[1] };
    let out = spot.breaks - spot.speed * (right - spot.peak).abs() / peel + further;
    let place = spot.world(vec2(right, out));
    let comes = |time: f32| spot.roller(number, time).at;
    let mut time = number as f32 * spot.period - 60.0;
    while comes(time) > out + spot.speed * 5.0 {
        time += STEP;
    }
    let mut ride = Ride::new(vec3(place.x, 0.0, place.y), heading_of(vec3(spot.way().x, 0.0, spot.way().y)), Vec2::ZERO);
    let (mut judge, mut records, mut told) = (Judge::default(), Records::default(), Told::default());
    let mut on_feet: Option<f32> = None;
    for step in 0..60 * 90 {
        time += STEP;
        let sea = Sea { land, time };
        let mut wants = Wants::default();
        if let Some(since) = &mut on_feet {
            *since += STEP;
            wants = keys(*since, &ride);
        } else {
            if comes(time) - spot.own(ride.at()).y < early * spot.speed {
                wants.way = spot.way();
            }
            wants.hops = ride.is_caught();
        }
        let news = ride.go_on(&sea, &wants);
        if let Some(it) = ride.wave.filter(|_| ride.stands()) {
            let moment = ride.moment().unwrap();
            if ride.stance == Stance::Stands || matches!(ride.stance, Stance::Flies { .. }) {
                judge.sees(&moment, STEP);
                told.top = told.top.max(vec2(ride.velocity.x, ride.velocity.z).length());
                told.tube = told.tube.max(ride.covered);
                told.open += if moment.white < 0.4 { STEP } else { 0.0 };
            }
            if step % 15 == 0 {
                told.lines.push(format!(
                    "{:5.2} s: right {:6.1}, ahead {:5.2} of {:4.2}, curl {:6.1}, white {:.2}, tube {:.2}, speed {:4.1} along {:4.1} climbs {:5.2}, depth {:.1}, slope {:.2}, y {:.2}, off {:.2}{}",
                    on_feet.unwrap_or(0.0), it.own.x, it.face.ahead, it.face.high, it.face.passed, it.face.white, it.face.tube,
                    vec2(ride.velocity.x, ride.velocity.z).length(), moment.along, moment.climbs, ride.depth,
                    it.spot.slope(ride.at(), ride.depth, time).length(), ride.place.y, ride.seen.tilt.x,
                    if ride.covered > 0.0 { " in the tube" } else { "" },
                ));
            }
        }
        told.why = news.iter().find_map(|it| if let News::Falls(_, why) = it { Some(*why) } else { None });
        for it in news {
            match it {
                News::Caught => told.caught = true,
                News::Rises => {
                    on_feet = Some(0.0);
                    let curl = ride.wave.map_or(-9.0, |it| it.face.passed);
                    judge.begins(spot.high, curl);
                    told.curl = curl;
                }
                News::Lands { seconds, turned } => {
                    told.lands += 1;
                    judge.lands(seconds, turned);
                }
                News::Ends(end) => {
                    told.stood = on_feet.unwrap_or(0.0);
                    told.along = ride.wave.map_or(0.0, |it| (it.own.x - right).abs());
                    told.moves = judge.moves();
                    told.end = Some(end);
                    told.score = judge.ends(end, spot, &mut records);
                    return told;
                }
                News::Ashore | News::Falls(..) => return told,
                _ => {}
            }
        }
    }
    told
}

/// Many of them, at places as players find them. Prints how it went, and returns that.
fn many(spot: &'static Spot, name: &str, keys: &mut dyn FnMut(f32, &Ride) -> Wants) -> Vec<Told> {
    let land = beach(spot);
    let mut luck = Luck::new(3);
    let tells = std::env::var("TELLS").is_ok_and(|it| format!("{} {name}", spot.name).contains(&it));
    let all: Vec<Told> = (0..60)
        .map(|index| {
            let place = (spot.peak + luck.between(-40.0, 40.0), luck.between(0.0, 40.0), luck.between(1.8, 3.4));
            let told = surfs(&land, spot, 700 + index, place, keys);
            if tells {
                println!(
                    "  {} at {place:.1?}: caught {}, curl {:.1}, stood {:.1} s, open {:.1} s, {:.0} m along, top {:.1} m/s, tube {:.1}, {:?}, score {}, {:?}",
                    700 + index, told.caught, told.curl, told.stood, told.open, told.along, told.top, told.tube, told.end, told.score, told.moves
                );
                if std::env::var("LINES").is_ok_and(|it| it == (700 + index).to_string()) {
                    told.lines.iter().for_each(|it| println!("      {it}"));
                }
            }
            told
        })
        .collect();
    let caught: Vec<&Told> = all.iter().filter(|it| it.caught).collect();
    let mean = |of: &dyn Fn(&Told) -> f32| caught.iter().map(|it| of(it)).sum::<f32>() / caught.len().max(1) as f32;
    let ends = |end: End| caught.iter().filter(|it| it.end == Some(end)).count();
    let best = caught.iter().map(|it| it.score).fold(0.0, f32::max);
    println!(
        "{:9} {name:10} caught {:2} of {}, stood {:4.1} s, open {:4.1} s, along {:3.0} m, top {:4.1}, tubes {:2}, over {:2}, gone {:2}, falls {:2} {:?}, score {:.1}, best {best:.1}, moves {:.1}, lands {:.1}",
        spot.name, caught.len(), all.len(), mean(&|it| it.stood), mean(&|it| it.open), mean(&|it| it.along), mean(&|it| it.top),
        caught.iter().filter(|it| it.tube > 0.5).count(), ends(End::Out), ends(End::Gone), ends(End::Falls), [Why::Lip, Why::Foam, Why::Landing].map(|why| caught.iter().filter(|it| it.why == Some(why)).count()), mean(&|it| it.score), mean(&|it| it.moves.len() as f32), mean(&|it| it.lands as f32),
    );
    all
}

fn nothing(_: f32, _: &Ride) -> Wants {
    Wants::default()
}

fn mean(all: &[Told], of: impl Fn(&Told) -> f32) -> f32 {
    all.iter().map(of).sum::<f32>() / all.len() as f32
}

/// All kinds of players at one beach. Everybody gets onto nearly every wave there, and whoever only stands stays on it for
/// a while and seldom falls. Whoever goes up to the lip and down again gets more for that.
fn all_kinds(spot: &'static Spot) {
    let calm = many(spot, "nothing", &mut nothing);
    // From the trough up to the lip and back again.
    let lips = many(spot, "lips", &mut |since, ride| {
        let at = since % 2.6;
        let steer = if at < 1.2 { 0.0 } else if at < 1.9 { ride.side } else if at < 2.2 { -ride.side } else { 0.0 };
        Wants { steer, ..Wants::default() }
    });
    for all in [&calm, &lips] {
        assert!(all.iter().filter(|it| it.caught).count() * 10 >= all.len() * 9, "{} lets them go", spot.name);
    }
    let falls = calm.iter().filter(|it| it.end == Some(End::Falls)).count();
    assert!(mean(&calm, |it| it.stood) > 15.0 && falls * 3 < calm.len(), "{falls} falls at {}", spot.name);
    assert!(mean(&lips, |it| it.score) > mean(&calm, |it| it.score) + 0.5, "nobody has to do anything at {}", spot.name);
    many(spot, "cuts", &mut |since, ride| {
        let at = since % 5.0;
        let steer = if at < 2.6 { 0.0 } else if at < 3.9 { -ride.side } else if at < 4.4 { ride.side } else { 0.0 };
        Wants { steer, ..Wants::default() }
    });
    many(spot, "airs", &mut |since, ride| {
        let ahead = ride.wave.map_or(9.0, |it| it.face.ahead / it.face.high);
        let up = since % 4.0 > 2.0 && ride.stance == Stance::Stands;
        Wants { steer: if up { ride.side } else { 0.0 }, hops: up && ahead < 0.42, ..Wants::default() }
    });
    many(spot, "spins", &mut |since, ride| {
        let ahead = ride.wave.map_or(9.0, |it| it.face.ahead / it.face.high);
        let up = since % 4.0 > 2.0 && ride.stance == Stance::Stands;
        let whirls = matches!(ride.stance, Stance::Flies { turned, .. } if turned.abs() < 5.9);
        Wants { steer: if up { ride.side } else if whirls { -ride.side } else { 0.0 }, hops: up && ahead < 0.42, ..Wants::default() }
    });
    many(spot, "back", &mut |_, _| Wants { weight: -1.0, ..Wants::default() });
    let mut out = 0.0;
    many(spot, "tubes", &mut |since, ride| {
        if since < 0.05 {
            out = 0.0;
        }
        if ride.covered > 1.6 {
            out = since + 4.0;
        }
        Wants { weight: if since < out { 1.0 } else if ride.covered > 0.0 { 0.0 } else { -1.0 }, ..Wants::default() }
    });
    many(spot, "ahead", &mut |_, _| Wants { weight: 1.0, ..Wants::default() });
    let mut luck = Luck::new(9);
    let (mut keys, mut next) = (Wants::default(), 0.0);
    many(spot, "anything", &mut |since, _| {
        if since < 0.05 || since > next {
            next = since + luck.between(0.15, 0.9);
            let mut one = || (luck.between(-1.5, 1.5)).round().clamp(-1.0, 1.0);
            keys = Wants { steer: one(), weight: one(), ..Wants::default() };
            keys.hops = luck.chance(0.2);
            return keys;
        }
        Wants { hops: false, ..keys }
    });
}

#[test]
fn all_kinds_of_players_at_the_long_beach() {
    all_kinds(&SPOTS[0]);
}

#[test]
fn all_kinds_of_players_where_one_learns_it() {
    all_kinds(&SPOTS[1]);
}

#[test]
fn all_kinds_of_players_on_the_reef() {
    all_kinds(&SPOTS[2]);
}

/// Out from the beach to where the waves begin to break, and how long that takes.
#[test]
fn he_paddles_out_through_the_waves() {
    for spot in &SPOTS {
        let land = beach(spot);
        for (hurries, ducks) in [(false, false), (false, true), (true, false), (true, true)] {
            let mut took = Vec::new();
            for start in 0..8 {
                let place = spot.world(vec2(spot.peak + 6.0 * start as f32 - 20.0, 25.0));
                let mut time = 3000.0 + 1.7 * start as f32;
                let mut ride = Ride::new(vec3(place.x, 0.0, place.y), heading_of(vec3(-spot.way().x, 0.0, -spot.way().y)), Vec2::ZERO);
                let (mut seconds, mut dives, mut deepest) = (0.0, 0, 0.0_f32);
                while spot.own(ride.at()).y < spot.breaks + 15.0 && seconds < 400.0 {
                    (time, seconds) = (time + STEP, seconds + STEP);
                    let sea = Sea { land: &land, time };
                    // Which wave comes: the next one further out.
                    let comes = ride.wave.map_or(99.0, |it| if it.face.high > 0.5 { it.face.ahead } else { 99.0 });
                    let wants = Wants { way: -spot.way(), hurries, hops: ducks && (2.0..5.5).contains(&comes) && !ride.is_below(), ..Wants::default() };
                    dives += ride.go_on(&sea, &wants).iter().filter(|it| **it == News::Ducks).count();
                    deepest = deepest.min(ride.place.y);
                    assert!(ride.place.is_finite() && ride.place.y.abs() < 6.0, "{ride:?}");
                }
                took.push((seconds, dives, deepest));
            }
            let mean = took.iter().map(|it| it.0).sum::<f32>() / took.len() as f32;
            println!("{:9} hurries {hurries:5} ducks {ducks:5}: {mean:.0} s, {took:.0?}", spot.name);
            assert!(mean < 130.0, "it takes {mean} s at {}", spot.name);
        }
    }
}

/// What he does out there, in one word.
fn doing(play: &Play) -> &'static str {
    match &play.surfing.board {
        _ if play.is_down() => "falls",
        super::Board::None => "without",
        super::Board::Carried => "carries",
        super::Board::Ridden(ride) if ride.stands() => "rides",
        super::Board::Ridden(_) => "paddles",
        super::Board::Loose(..) if play.person.swims => "swims",
        super::Board::Loose(..) => "left it",
    }
}

/// All of it, by the keys: he takes a board at the rack, runs into the sea, paddles out, waits for a wave, rides it,
/// falls, swims, gets on again, and paddles back to the beach, where he puts the board down.
#[test]
fn he_takes_a_board_and_surfs_with_it() {
    let Ok(people) = studio_assets::people::open(&studio_assets::library_folder().join("people.pack")) else { return };
    let Some(somebody) = people.into_iter().next() else { return };
    let spot = &SPOTS[0];
    let mut land = beach(spot);
    let at = spot.world(vec2(spot.peak + 4.0, -14.0));
    let foot = vec3(at.x, land.ground(at), at.y);
    let mut settled = Settled::default();
    settled.camps.push(Camp { kind: CampKind::Boards, foot, inland: spot.way(), steep: 0.036, seed: 3, life: 0.5 });
    land.settled = Arc::new(settled);
    let start = spot.world(vec2(spot.peak + 2.0, -13.0));
    let sea = heading_of(vec3(-spot.way().x, 0.0, -spot.way().y));
    let mut play = Play::new(land, Start::Standing { feet: vec3(start.x, 14.0 * 0.036, start.y), facing: sea });
    assert!(play.embody(0, somebody.rig));
    play.time = 5000.0;
    let step = |play: &mut Play, controls: &Controls| {
        play.time += STEP;
        play.update(STEP, controls);
        std::thread::sleep(std::time::Duration::from_micros(60));
        let shown = play.shown();
        assert!(shown.people.iter().all(|it| it.bones.iter().flatten().all(|it| it.is_finite())), "{}", doing(play));
        assert!(shown.mesh.corners.iter().all(|it| it.position.iter().all(|it| it.is_finite())));
        let view = play.view();
        assert!(view.eye.is_finite() && view.eye.distance(play.person.feet) < 12.0, "{} is at {}, the camera at {}", doing(play), play.person.feet, view.eye);
        let level = crate::water::surface(&play.around.land, view.eye, play.time).unwrap_or(-9.0);
        assert!(view.eye.y > level + 0.3, "{}: the camera is at {} below {level}", doing(play), view.eye);
    };
    for _ in 0..240 {
        step(&mut play, &Controls::default());
    }
    println!("starts at {:.1}, {}: {:?}", play.person.feet, doing(&play), play.surf_line());
    assert!(play.surf_line().is_some_and(|it| it.0.contains("take a surfboard")), "{:?}", play.surf_line());
    let (mut before, mut line) = ("", String::new());
    let (mut rode, mut fell, mut swam, mut again, mut most) = (0.0_f32, false, false, false, 0.0_f32);
    let mut bones: Option<Vec<glam::Vec3>> = None;
    let mut jumps = 0;
    for tick in 0..60 * 240 {
        let mut controls = Controls { go: vec2(0.0, 1.0), run: true, ..Controls::default() };
        let (waits, comes) = match &play.surfing.board {
            super::Board::Ridden(ride) => ride.wave.map_or((false, 99.0), |it| (super::outside(it.spot, it.own) > 14.0, it.face.ahead / it.spot.speed)),
            _ => (false, 99.0),
        };
        let caught = matches!(&play.surfing.board, super::Board::Ridden(it) if it.is_caught());
        // Where the player turns the camera: out to sea, or to the beach once a wave comes.
        let mut looks = sea;
        match doing(&play) {
            "without" => controls.fish = tick % 60 == 30,
            "paddles" if again => looks = sea + std::f32::consts::PI,
            "paddles" if caught => (looks, controls.jump) = (sea + std::f32::consts::PI, true),
            "paddles" if waits && comes < 3.0 => looks = sea + std::f32::consts::PI,
            "paddles" if waits || rode > 0.0 && comes < 0.0 => controls.go = Vec2::ZERO,
            "rides" => {
                rode += STEP;
                // At first by itself, and then into the lip until he falls.
                controls.go = if rode < 9.0 { Vec2::ZERO } else { vec2(0.0, -1.0) };
                looks = play.follow.aim.x;
            }
            "falls" => controls.go = Vec2::ZERO,
            "swims" => controls.enter = tick % 60 == 30,
            "carries" if again => (controls.run, looks) = (false, sea + std::f32::consts::PI),
            _ => {}
        }
        let now = doing(&play);
        fell |= now == "falls";
        swam |= fell && now == "swims";
        again |= swam && now == "paddles";
        if again && now == "carries" && play.person.wet(&play.around.land) == 0.0 {
            controls.fish = true;
        }
        controls.look.x = turn_between(play.follow.aim.x, looks) * 0.2;
        step(&mut play, &controls);
        // No bone of him jumps from one step to the next.
        let shown = play.shown();
        if let (Some(him), Some(body)) = (shown.people.first(), &play.body) {
            let joints: Vec<_> = body.joints_of(&(him.now, him.bones.clone())).iter().map(|it| it.place).collect();
            if let Some(old) = &bones {
                let far = joints.iter().zip(old).map(|(a, b)| a.distance(*b)).fold(0.0, f32::max);
                if far > 0.45 {
                    jumps += 1;
                    println!("    {:.2} s: a bone jumps by {far:.2} m, from {before} to {}", tick as f32 * STEP, doing(&play));
                }
                most = most.max(far);
            }
            bones = Some(joints);
        }
        let said = play.surf_line().map_or(String::new(), |it| it.0);
        if doing(&play) != before || said != line {
            let table = play.surf_table();
            println!("{:6.2} s {:8} at {:.1} own {:.0}, depth {:.1}: {said}  {:?}", tick as f32 * STEP, doing(&play), play.person.feet, spot.own(vec2(play.person.feet.x, play.person.feet.z)), -play.around.land.ground(vec2(play.person.feet.x, play.person.feet.z)), table.map(|it| (it.ride, it.last)));
            (before, line) = (doing(&play), said);
        }
        if again && doing(&play) == "left it" {
            break;
        }
    }
    println!("rode {rode:.1} s, fell {fell}, swam {swam}, again {again}, a bone moved {most:.2} m at most, {jumps} jumps, looks {:.1}", way_of(play.person.facing));
    assert!(rode > 5.0 && fell && swam && again);
    assert_eq!(doing(&play), "left it");
    assert!(play.pocket.surfing.rides >= 1 && play.pocket.surfing.best[0] > 0.5);
    assert_eq!(jumps, 0);
}
