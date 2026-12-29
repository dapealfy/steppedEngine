//! What drivers see, and what they make of it: how fast the road lets them go, how far
//! they keep from whoever is in front of them, when they stop, and who goes first
//! where roads meet.

use glam::Vec2;
use studio_core::{Light, RoadKind, right_of};

use super::fright::Flight;
use super::path::{Gate, Map, Path, Spot, makes_room};
use super::vehicle::Vehicle;

/// How soon a driver gets faster and slows down when nothing hurries them, and how hard
/// the brakes are, in metres a second, every second.
const QUICK: f32 = 1.9;
const EASY: f32 = 2.0;
const HARD: f32 = 7.5;
/// How far they stay behind something: a car that waits as well, and one that nobody is
/// in, so that they still get around it, in metres.
const BEHIND: f32 = 1.9;
const CLEAR: f32 = 5.2;
/// How much room they leave beside something, in metres.
const BESIDE: f32 = 0.24;
/// Where everybody waits for everybody, somebody goes first after so many seconds.
const STUCK: f32 = 2.0;
/// Whoever brings somebody stops behind something that stands less than so many metres before
/// the end of their way, and not beside it: the passenger could not get out there.
const LAST: f32 = 15.0;
/// It takes so many metres to get around something, on each side of it.
const AROUND: f32 = 9.0;
/// How gently somebody stops at the kerb who has a passenger, in metres a second, every second,
/// and over how many of the last metres they let go of the brakes.
pub const SOFTLY: f32 = 1.35;
const LETS_GO: f32 = 1.3;
/// They only pull out from the kerb if whoever comes from behind needs so many seconds more.
const GAP: f32 = 3.4;
/// Whoever stands on the road for longer than so many seconds does not go on by themselves. Those
/// who have a passenger see that sooner.
const SEES: [f32; 2] = [3.5, 1.6];
/// Whoever drives for their life: how soon they get faster and slower and how hard they brake, how close they stay behind
/// others in metres and in seconds, and how soon they see that something does not go on by itself.
const RACES: Temper = Temper { quick: 4.6, easy: 4.0, hard: 9.0, behind: 1.2, apart: 0.35, sees: 0.4 };
/// How much faster than others they go on a road, and in the bends of a junction.
const FASTER: [f32; 2] = [1.55, 1.35];
/// They turn round in the road once they are as slow as this, and are so fast in that bend, in metres a second.
const TURNS: f32 = 4.5;
const ROUND: f32 = 3.6;
/// For so many seconds they wait until nobody comes. After that they only mind who is in their way on the first metres: the
/// others will brake.
const WAITS: f32 = 1.3;
const DARES: f32 = 6.0;

/// Something on the road, as drivers see it.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub place: Vec2,
    pub level: f32,
    pub ahead: Vec2,
    /// Half its width and half its length.
    pub half: Vec2,
    pub velocity: Vec2,
    /// It stands there, and will not move on by itself.
    pub rests: bool,
    pub person: bool,
    /// Somebody who is on their way across the road.
    pub crosses: bool,
    /// Whoever has called somebody who drives for others, and stands at the kerb for them.
    pub guest: bool,
}

/// How somebody drives: how soon they get faster and slower, and how hard they brake at most, in metres a second, every
/// second, how far they stay behind others, in metres and in seconds, and how soon they see that somebody stands there for
/// longer.
struct Temper {
    quick: f32,
    easy: f32,
    hard: f32,
    behind: f32,
    apart: f32,
    sees: f32,
}

impl Temper {
    fn of(it: &Vehicle) -> Self {
        if it.flight().is_some() {
            return RACES;
        }
        Self { quick: QUICK, easy: EASY, hard: HARD, behind: BEHIND, apart: it.apart, sees: if it.hired.is_some() { SEES[1] } else { SEES[0] } }
    }
}

impl Thing {
    /// One has to get around it: somebody chats at the edge of a road without a pavement, or
    /// something has been left there.
    fn stays(&self) -> bool {
        self.rests || self.person && self.velocity.length() < 0.3
    }
}

/// All that a driver can see.
pub struct Sight<'a> {
    pub map: &'a Map<'a>,
    pub vehicles: &'a [Vehicle],
    /// What they could drive into. The vehicles come first, in the same order.
    pub things: &'a [Thing],
    pub time: f32,
}

/// Around something: `by` metres to the right between two places on the path.
#[derive(Clone, Copy, Debug)]
pub struct Swerve {
    pub by: f32,
    pub from: f32,
    pub to: f32,
    pub before: f32,
    pub behind: f32,
}

/// What a driver decides to do.
#[derive(Clone, Copy, Debug)]
pub struct Plan {
    /// How fast to get faster, in metres a second, every second.
    pub push: f32,
    /// Which of the junctions ahead they no longer stop for.
    pub goes: Option<usize>,
    pub swerve: Option<Swerve>,
    /// Now is the moment to turn round in the road.
    pub turns: bool,
    /// 1 for right and -1 for left.
    pub blinks: f32,
    /// They wait before a junction, and whether that is because of a red light, or because there
    /// is no room behind it.
    pub held: bool,
    pub red: bool,
    pub full: bool,
    /// Who of the traffic keeps them from getting faster.
    pub whom: Option<u32>,
    /// What they mind most right now, for finding faults.
    pub why: &'static str,
}

impl Plan {
    /// Something that lets them get faster only so much, or not at all.
    fn mind(&mut self, push: f32, why: &'static str) {
        self.mind_them(push, why, None);
    }

    /// The same for somebody of the traffic.
    fn mind_them(&mut self, push: f32, why: &'static str, whom: Option<u32>) {
        if push < self.push {
            (self.push, self.why, self.whom) = (push, why, whom);
        }
    }
}

/// Something that a path leads through.
#[derive(Clone, Copy, Debug)]
struct Touch {
    /// How far along the path it begins, in metres, and how far to the right of the path
    /// it reaches on both sides.
    at: f32,
    low: f32,
    high: f32,
    /// How fast it goes the same way.
    along: f32,
}

/// Decides for one of them what to do next.
pub fn decide(sight: &Sight<'_>, index: usize) -> Plan {
    let me = &sight.vehicles[index];
    let (speed, front, temper) = (me.speed, me.front(), Temper::of(me));
    let brakes = speed * speed / (2.0 * temper.easy);
    let mut plan =
        Plan { push: 0.0, goes: None, swerve: None, turns: false, blinks: 0.0, held: false, red: false, full: false, whom: None, why: "road" };
    if me.parks() {
        return Plan { push: -EASY, red: true, why: "parks", ..plan };
    }
    match me.flight() {
        Some(Flight::Leaves) => return Plan { push: -temper.hard, red: true, why: "leaves", ..plan },
        Some(Flight::Turns) => {
            let turns = speed < TURNS && is_free_to_turn(sight, index);
            return Plan { push: if turns { 0.0 } else { -temper.hard }, turns, red: true, why: "turns", ..plan };
        }
        Some(Flight::Races) | None => {}
    }
    let races = me.flight().is_some();

    // As fast as the road and its bends allow.
    let mut free = f32::MAX;
    for it in me.path.between(me.at, me.at + brakes + 12.0) {
        let most = it.most * if races { faster(sight.map, me, it) } else if it.way.is_some() { me.haste } else { 1.0 };
        free = free.min((most * most + 2.0 * temper.easy * (it.at - me.at).max(0.0)).sqrt());
    }
    plan.push = if speed > free { ((free - speed) * 1.8).max(-1.8 * temper.easy) } else { temper.quick * me.haste * (1.0 - (speed / free).powi(4)) };
    let left = me.path.length() - front - 1.0;
    if me.path.ends && me.hired.is_some() {
        plan.mind(draw_up(speed, left), "stops");
        plan.blinks = if left < 34.0 { -1.0 } else { 0.0 };
    } else if me.path.ends {
        plan.mind(halt(speed, left), "end");
    }
    if me.hired.as_ref().is_some_and(|it| it.sets_off) {
        plan.blinks = 1.0;
        if speed < 0.5 && is_passed(sight, index) {
            plan.mind(-EASY, "gap");
        }
    }

    // Junctions ahead.
    let mut line = f32::MAX;
    for (number, gate) in me.path.gates.iter().enumerate() {
        let left = gate.at - front;
        let shows = gate.at.min(gate.from) - me.at < 38.0 && me.at < gate.to;
        if shows && gate.turn.abs() > 0.6 && plan.blinks == 0.0 {
            plan.blinks = gate.turn.signum();
        }
        if gate.going {
            continue;
        }
        if left > brakes + 16.0 {
            break;
        }
        let waits = waits_at(sight, index, gate, left);
        if let Some(why) = waits {
            let (why, whom) = match why {
                Why::Red => ("red", None),
                Why::Full(whom) => ("full", whom),
                Why::Others(whom) => ("others", Some(whom)),
            };
            plan.mind_them(halt(speed, left), why, whom);
            line = gate.at;
            plan.held = left < 6.0 || speed < 1.0;
            (plan.red, plan.full) = (why == "red", why == "full");
            break;
        }
        // From here on it is too late to stop.
        if left < speed * speed / (2.0 * 2.6) + 0.8 {
            plan.goes = Some(number);
        }
        break;
    }

    // Whatever is in the way.
    let look = front + (2.4 * speed + brakes + 9.0).max(14.0);
    let mut around: Option<(Touch, usize)> = None;
    for (number, thing) in sight.things.iter().enumerate() {
        if number == index || (thing.level - me.place().y + me.kind.ride()).abs() > 2.6 {
            continue;
        }
        let away = thing.place.distance(me.flat());
        if away > look - me.at + 12.0 + 3.0 * thing.velocity.length() {
            continue;
        }
        let width = me.kind.body.x;
        if thing.guest && me.hired.is_some() && thing.place.distance(me.path.at(me.path.nearest(thing.place, me.at, look)).place) > width + 0.2 {
            continue;
        }
        let still = thing.velocity.length() < 0.3;
        let beside = if thing.person && me.hired.is_some() && is_off_the_road(sight.map, me, thing) {
            // Whoever stands on the pavement is no reason to stop short of the kerb.
            0.0
        } else if still && !thing.person {
            me.beside(BESIDE)
        } else {
            BESIDE
        };
        if let Some(it) = touch(&me.path, thing, thing.place, me.at - 1.0, look, width + beside)
            && it.at > front - 0.8
        {
            let gap = it.at - front;
            let whom = sight.vehicles.get(number).map(|it| it.key);
            if it.along < -0.4 && thing.half.x > 0.4 {
                // Somebody comes the other way on a road where there is only room for both
                // if both make some.
                if let Some(swerve) = make_room(sight, me, &it) {
                    plan.swerve = Some(swerve);
                    plan.mind(((4.0 - speed) * 1.2).max(-3.0), "narrow");
                } else {
                    plan.mind_them(follow(me, gap * 0.55, 0.0, temper.behind), "oncoming", whom);
                }
                continue;
            }
            let rests = thing.rests && still;
            let stay = if rests && !thing.person { CLEAR } else if thing.person { 2.6 } else { temper.behind };
            if still && gap > 1.0 {
                plan.mind_them(halt(speed, gap - stay), "stands", whom);
            } else {
                plan.mind_them(follow(me, gap, it.along.max(0.0), stay), "follows", whom);
            }
            if thing.stays() && around.is_none_or(|(other, _)| it.at < other.at) {
                around = Some((it, number));
            }
            continue;
        }
        // Where both will be soon. Those of the traffic settle that at junctions.
        let moves = thing.velocity.length() > 0.4 && (thing.crosses || !thing.person) && number >= sight.vehicles.len();
        if !moves {
            continue;
        }
        let steps = if thing.person { 9 } else { 8 };
        for step in 1..=steps {
            let time = 0.35 * step as f32;
            let there = thing.place + thing.velocity * time;
            let Some(it) = touch(&me.path, thing, there, me.at - 1.0, look, width + 0.4) else { continue };
            // Nobody goes from a standstill while somebody walks past their bumper.
            let mine = front + speed.max(1.6) * time;
            let long = 2.0 * me.kind.body.z;
            if it.at > front - 0.5 && it.at < mine + 1.4 && it.at + 2.0 * thing.half.y > mine - long - 0.8 {
                plan.mind(halt(speed, it.at - front - 1.6), "crosses");
                break;
            }
        }
    }
    if let Some((touch, thing)) = around
        && plan.swerve.is_none()
    {
        plan.swerve = get_around(sight, index, &touch, thing, line);
    }

    // Those beside them, where two lanes become one.
    for (number, other) in sight.vehicles.iter().enumerate() {
        if number != index
            && !other.held
            && other.flat().distance_squared(me.flat()) < 16.0 * 16.0
            && other.ahead().dot(me.ahead()) > 0.9
            && let Some(push) = lets_in(me, other)
        {
            plan.mind_them(push, "merges", Some(other.key));
        }
    }
    plan.push = plan.push.clamp(-temper.hard, temper.quick * 1.2);
    if races {
        plan.blinks = 0.0;
    }
    plan
}

/// How many times as fast as usual somebody drives for their life at a place on their path. Between the islands of a toll
/// gate they are no faster than others: its barrier would not be open yet.
fn faster(map: &Map<'_>, me: &Vehicle, spot: &Spot) -> f32 {
    let Some(way) = spot.way else { return FASTER[1] };
    if map.junctions.is_at_toll(map.roads, way, spot.place) { 1.0 } else { FASTER[0] * (0.5 + 0.5 * me.haste) }
}

/// Whether nobody would be in the way of somebody who turned round in the road right now.
fn is_free_to_turn(sight: &Sight<'_>, index: usize) -> bool {
    let me = &sight.vehicles[index];
    let (mut path, needs) = (me.path.clone(), me.needs());
    let far = if me.fright.is_some_and(|it| it.since > WAITS) { DARES } else { 5.0 * needs.0 };
    path.turn_back(sight.map, me.at, needs) && runs_into(sight, index, &path, me.at + far, ROUND, &[]).is_none()
}

/// Whether something is beside the road on which one gets there, and not on it.
fn is_off_the_road(map: &Map<'_>, me: &Vehicle, thing: &Thing) -> bool {
    let spot = me.path.at(me.path.nearest(thing.place, me.at, me.at + 60.0));
    let Some(road) = spot.way.map(|it| &map.roads.ways[it]) else { return false };
    road.course.nearest(thing.place).is_some_and(|(along, across)| across.abs() > road.half_at(along) - 0.05)
}

/// How to get faster or slower to stop within so many metres, neither early nor late.
fn halt(speed: f32, left: f32) -> f32 {
    if left < 0.12 {
        return if speed < 0.4 { -2.5 } else { -(speed * speed / 0.5).clamp(3.0, HARD) };
    }
    let needs = speed * speed / (2.0 * left);
    if needs > 1.55 {
        return -needs * 1.06;
    }
    // No faster than one can still stop from without a hurry.
    ((2.0 * 1.5 * left).sqrt() - speed) * 2.2
}

/// The same at the kerb, so softly that nobody feels when it stands.
fn draw_up(speed: f32, left: f32) -> f32 {
    if left < 0.05 {
        return if speed < 0.5 { -1.2 } else { -(speed * speed / 0.5).clamp(1.2, HARD) };
    }
    let share = LETS_GO / (left + LETS_GO);
    let wanted = left * (2.0 * SOFTLY / (left + LETS_GO)).sqrt();
    2.0 * (wanted - speed) - SOFTLY * (1.0 - share * share)
}

/// Whether somebody comes from behind who would have to brake if one pulled out now. The longer
/// one waits, the smaller the gap that will do.
fn is_passed(sight: &Sight<'_>, index: usize) -> bool {
    let me = &sight.vehicles[index];
    let (ahead, gap) = (me.ahead(), GAP * (1.0 - me.waits / 15.0).clamp(0.3, 1.0));
    sight.things.iter().enumerate().any(|(number, thing)| {
        let there = thing.place - me.flat();
        let (along, aside) = (there.dot(ahead), there.dot(right_of(ahead)));
        let pace = thing.velocity.dot(ahead);
        let behind = -along - me.tail() - thing.half.y;
        number != index
            && !thing.person
            && (thing.level - me.place().y + me.kind.ride()).abs() < 2.6
            && (-1.0..5.0).contains(&aside)
            && along < me.nose() + 2.0
            && (behind < 1.0 && along > -9.0 && pace > 0.5 || pace > 2.0 && behind < pace * gap)
    })
}

/// How to keep behind somebody who goes `lead` metres a second, `gap` metres ahead: the
/// intelligent driver model (Treiber, Hennecke and Helbing 2000).
fn follow(me: &Vehicle, gap: f32, lead: f32, stay: f32) -> f32 {
    let (speed, Temper { quick, easy, apart, .. }) = (me.speed, Temper::of(me));
    let wanted = stay + (speed * apart + speed * (speed - lead) / (2.0 * (quick * easy).sqrt())).max(0.0);
    quick * (1.0 - (wanted / gap.max(0.2)).powi(2))
}

/// How to get slower so that somebody who drives beside them gets in front, where there is
/// only room for one of them further on, if the other one gets there first.
fn lets_in(me: &Vehicle, other: &Vehicle) -> Option<f32> {
    let reach = me.kind.body.x + other.kind.body.x + 0.2;
    let far = 36.0;
    // Both find the same place, whoever of them looks.
    let mut best: Option<(f32, f32, f32)> = None;
    for p in me.path.between(me.front(), me.front() + far) {
        for q in other.path.between(other.front(), other.front() + far) {
            let (mine, theirs) = (p.at - me.front(), q.at - other.front());
            if best.is_none_or(|it| mine + theirs < it.0) && p.place.distance_squared(q.place) < reach * reach {
                best = Some((mine + theirs, mine.max(0.0), theirs.max(0.0)));
            }
        }
    }
    let (_, mine, theirs) = best?;
    let (soon, sooner) = (mine / me.speed.max(2.0), theirs / other.speed.max(2.0));
    if (sooner, other.key) > (soon, me.key) {
        return None;
    }
    // So much of a gap there will be, and there should be.
    let gap = mine - theirs - other.nose() - other.tail() + (other.speed - me.speed) * soon;
    let lacks = BEHIND + 0.5 * me.speed - gap;
    (lacks > 0.0).then(|| (-2.0 * lacks / (soon * soon).max(0.5)).max(-0.7 * HARD))
}

/// Where a path leads through something that is at a place, if it does between two places
/// on the path. `wide` is half of what the car takes up, with the room beside it.
fn touch(path: &Path, thing: &Thing, place: Vec2, from: f32, to: f32, wide: f32) -> Option<Touch> {
    let long = thing.half.y - thing.half.x;
    let circles: &[f32] = if long > 0.3 { &[-1.0, 0.0, 1.0] } else { &[0.0] };
    let reach = wide + thing.half.x;
    let mut found: Option<Touch> = None;
    for &share in circles {
        let middle = place + thing.ahead * (long * share);
        // The first stretch of the path that comes close enough, and its closest place.
        let mut best: Option<(f32, f32, f32, Vec2)> = None;
        let mut spots = path.between(from, to);
        let Some(mut a) = spots.next() else { continue };
        for b in spots {
            let way = b.place - a.place;
            let length = way.length_squared().max(1e-4);
            let t = ((middle - a.place).dot(way) / length).clamp(0.0, 1.0);
            let apart = middle - (a.place + way * t);
            let away = apart.length();
            if away < reach {
                if best.is_none_or(|it| away < it.0) {
                    let ahead = way / length.sqrt();
                    best = Some((away, a.at + (b.at - a.at) * t, apart.dot(right_of(ahead)), ahead));
                }
            } else if best.is_some() {
                break;
            }
            a = b;
        }
        let Some((_, at, aside, ahead)) = best else { continue };
        // Its round end reaches less far towards those who pass on one side of it.
        let beside = (aside.abs() - wide).max(0.0);
        let at = at - (thing.half.x * thing.half.x - beside * beside).max(0.0).sqrt();
        let (low, high) = (aside - thing.half.x, aside + thing.half.x);
        let along = thing.velocity.dot(ahead);
        found = Some(found.map_or(Touch { at, low, high, along }, |it: Touch| {
            let first = if at < it.at { (at, along) } else { (it.at, it.along) };
            Touch { at: first.0, low: it.low.min(low), high: it.high.max(high), along: first.1 }
        }));
    }
    found
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Why {
    Red,
    /// There is no room behind the junction, because of somebody of the traffic.
    Full(Option<u32>),
    /// Somebody else goes first.
    Others(u32),
}

/// Whether somebody cannot go on before one goes on oneself: they stand because of somebody who
/// stands because of somebody else, and so on, who waits for one.
fn waits_for(sight: &Sight<'_>, me: &Vehicle, other: &Vehicle) -> bool {
    let mut them = other;
    for _ in 0..16 {
        if them.speed > 0.3 {
            return false;
        }
        let Some(whom) = them.whom else { return false };
        if whom == me.key {
            return true;
        }
        let Some(next) = sight.vehicles.iter().find(|it| it.key == whom) else { return false };
        them = next;
    }
    false
}

/// Whether somebody has to wait before a junction whose line is `left` metres ahead.
fn waits_at(sight: &Sight<'_>, index: usize, gate: &Gate, left: f32) -> Option<Why> {
    let me = &sight.vehicles[index];
    let speed = me.speed;
    // Whoever drives for their life only minds who is in the middle of it already.
    let races = me.flight().is_some();
    if let Some(light) = gate.light.filter(|_| !races) {
        match light.at(sight.time).0 {
            Light::Red => return Some(Why::Red),
            Light::Yellow if left > speed * speed / (2.0 * 3.3) => return Some(Why::Red),
            _ => {}
        }
    }
    let front = me.front();
    // Nobody stops in the middle of it because the road behind it is full. What has been left
    // there will not move on: one has to get around it.
    let room = gate.to + me.nose() + me.tail() + 1.2;
    let stuck = |other: &Vehicle| me.waits > STUCK && waits_for(sight, me, other);
    if !races && sight.map.junctions.nodes[gate.node].arms.len() > 2 && me.waits < 25.0 {
        let full = sight.things.iter().enumerate().position(|(number, thing)| {
            number != index
                && !thing.person
                && !thing.rests
                && thing.velocity.length() < 1.2
                && thing.place.distance(me.flat()) < room - me.at + 6.0
                && touch(&me.path, thing, thing.place, gate.from + 1.0, room, me.kind.body.x + me.beside(BESIDE)).is_some_and(|it| it.at > gate.from)
                && !sight.vehicles.get(number).is_some_and(stuck)
        });
        if let Some(number) = full {
            return Some(Why::Full(sight.vehicles.get(number).map(|it| it.key)));
        }
    }
    // The longer somebody waits, the smaller the gap that will do.
    let patience = (1.0 - me.waits / 16.0).clamp(0.15, 1.0);
    let mine = |far: f32| if races { reaches(me, far, RACES.quick, 14.0) } else { reaches(me, far, 1.8, 8.0) };
    for (number, other) in sight.vehicles.iter().enumerate() {
        if number == index || other.place().distance(me.place()) > 90.0 {
            continue;
        }
        let Some(theirs) = other.path.gates.iter().find(|it| it.node == gate.node) else { continue };
        let Some(meets) = meets((me, gate), (other, theirs)) else { continue };
        let begins = other.front();
        let inside = theirs.going && begins > theirs.at - 1.0;
        let red = theirs.light.is_some_and(|it| it.at(sight.time).0 == Light::Red);
        if !inside && red && other.flight().is_none() {
            continue;
        }
        let pace = other.speed;
        let long = other.nose() + other.tail();
        let past = if meets.joins { meets.theirs[0] + long + 1.5 } else { meets.theirs[1] + long } - begins;
        if past <= 0.0 {
            continue;
        }
        let to = reaches(other, meets.theirs[0] - begins, if other.held { 0.8 } else { 1.8 }, 9.0);
        let gone = reaches(other, past, 1.5, 8.0);
        let enters = mine(meets.mine[0] - front);
        let leaves = if meets.joins {
            // They will be right behind, and need time to get as slow.
            let own = (speed * speed + 3.6 * (meets.mine[0] - front).max(0.0)).sqrt();
            enters + 0.6 + (pace - own).max(0.0) / 2.4
        } else {
            mine(meets.mine[1] + me.nose() + me.tail() - front)
        };
        // Behind them there is room again by the time that one gets there.
        if enters > gone + 0.5 || stuck(other) {
            continue;
        }
        if inside || theirs.going {
            return Some(Why::Others(other.key));
        }
        if races {
            continue;
        }
        let away = theirs.at - begins;
        let first = if other.hired.is_some() != me.hired.is_some() {
            // Whoever has a passenger is let through.
            other.hired.is_some()
        } else if theirs.rank != gate.rank {
            theirs.rank < gate.rank
        } else {
            // Whoever gets there first goes first.
            let (a, b) = (mine(left), reaches(other, away, 1.8, 8.0));
            if (a - b).abs() > 0.35 { b < a } else { other.key < me.key }
        };
        // Those who stand there because of something else do not count.
        let stands = other.held && pace < 0.3 && other.waits > 1.2;
        if !first || stands && (other.full || theirs.rank == gate.rank && me.waits > other.waits) {
            continue;
        }
        if to < leaves + 1.1 * patience {
            return Some(Why::Others(other.key));
        }
    }
    None
}

/// How long it takes somebody to get so much further, in seconds, getting faster up to
/// `most` where the bends of their way allow that.
fn reaches(it: &Vehicle, far: f32, quick: f32, most: f32) -> f32 {
    if far <= 0.0 {
        return 0.0;
    }
    let most = most.max(it.speed);
    let (mut at, mut speed, mut time) = (it.at, it.speed, 0.0);
    let mut go = |to: f32, allowed: f32| {
        let long = to - at;
        if long > 0.0 {
            let gets = (speed * speed + 2.0 * quick * long).sqrt().min(allowed).max(0.4);
            time += long / (0.5 * (speed + gets)).max(0.3);
            (at, speed) = (to, gets);
        }
    };
    let end = it.at + far;
    for point in it.path.between(it.at, end) {
        go(point.at, most.min(point.most));
    }
    go(end, most);
    time
}

/// Where the ways of two cars through a junction get too close to each other: from where
/// to where on both of their paths.
struct Meeting {
    mine: [f32; 2],
    theirs: [f32; 2],
    /// From there on both take the same lane.
    joins: bool,
}

fn meets((a, one): (&Vehicle, &Gate), (b, two): (&Vehicle, &Gate)) -> Option<Meeting> {
    // Those who come along the same road follow each other.
    if one.way == two.way && one.forward == two.forward {
        return None;
    }
    let reach = a.kind.body.x + b.kind.body.x + 0.5;
    let mut found: Option<Meeting> = None;
    // A bend may begin before the junction and end behind it.
    for p in a.path.between(one.from - 4.0, one.to + 9.0) {
        for q in b.path.between(two.from - 4.0, two.to + 9.0) {
            if p.place.distance_squared(q.place) < reach * reach {
                let it = found.get_or_insert(Meeting { mine: [p.at; 2], theirs: [q.at; 2], joins: false });
                it.joins = p.ahead.dot(q.ahead) > 0.95;
                it.mine = [it.mine[0].min(p.at), it.mine[1].max(p.at)];
                it.theirs = [it.theirs[0].min(q.at), it.theirs[1].max(q.at)];
            }
        }
    }
    found.map(|it| Meeting {
        mine: [it.mine[0] - 1.0, it.mine[1] + 1.0],
        theirs: [it.theirs[0] - 1.0, it.theirs[1] + 1.0],
        joins: it.joins,
    })
}

/// Over to the edge of a narrow road, for somebody who comes the other way.
fn make_room(sight: &Sight<'_>, me: &Vehicle, touch: &Touch) -> Option<Swerve> {
    let meet = me.front() + 0.5 * (touch.at - me.front());
    let spot = me.path.at(meet);
    let away = makes_room(sight.map.roads, spot.way?, me.kind.body.x)?;
    let by = -away - spot.aside;
    // The path already leads there, or it is too late.
    if by > -0.12 {
        return None;
    }
    let before = (meet - me.at - 3.0).clamp(3.5, 11.0);
    Some(Swerve { by, from: meet - 3.0, to: meet + 9.0, before, behind: 11.0 })
}

/// Around something that stands in the way, and around what stands beside and behind it,
/// if nobody comes the other way.
fn get_around(sight: &Sight<'_>, index: usize, touched: &Touch, thing: usize, line: f32) -> Option<Swerve> {
    let me = &sight.vehicles[index];
    // One first has to see that it does not move on.
    let sees = Temper::of(me).sees;
    if touched.at - me.front() > 30.0 || (sight.things[thing].person && me.waits < sees) || touched.at > line {
        return None;
    }
    if me.hired.is_some() && me.path.ends && me.path.length() - touched.at < LAST {
        return None;
    }
    let spot = me.path.at(touched.at);
    // In a bend through a junction there is at least as much room as on the road before it.
    let before = || me.path.gates.iter().find(|it| touched.at < it.to + AROUND).map(|it| it.way);
    let way = spot.way.or_else(before)?;
    if sight.map.junctions.is_at_toll(sight.map.roads, way, spot.place) {
        return None;
    }
    let road = &sight.map.roads.ways[way];
    let wide = me.kind.body.x;
    let edge = road.half - wide - 0.12;
    let middle = if road.median > 0.0 {
        -road.median - 0.4 - wide
    } else if road.kind == RoadKind::Highway && !road.one_way {
        // Nobody gets over the barrier in its middle.
        -0.6 - wide
    } else {
        edge
    };
    let long = |it: &Thing| 2.0 * it.half.y.max(it.half.x);
    let mut known = vec![thing];
    let (mut from, mut to) = (touched.at, touched.at + long(&sight.things[thing]));
    let (mut low, mut high) = (touched.low, touched.high);
    for _ in 0..4 {
        // To the right of it or to its left, whichever is less of a detour.
        let end = me.path.at(to);
        let last = if end.way == spot.way { end.aside } else { spot.aside };
        let fits = |by: &f32| spot.aside + by > -edge && spot.aside.max(last) + by < middle;
        let mut ways: Vec<f32> = [high + wide + 0.42, low - wide - 0.42].into_iter().filter(fits).collect();
        ways.sort_by(|a, b| a.abs().total_cmp(&b.abs()));
        // So close behind it one has to turn sharply.
        let before = (from - me.at - 0.3).clamp(3.6, AROUND);
        let mut also = None;
        for by in ways {
            let swerve = Swerve { by, from: from - 0.3, to: to + me.tail() * 0.6, before, behind: AROUND };
            match in_the_way(sight, index, &swerve, &known) {
                None => return Some(swerve),
                Some(it) if sight.things[it].stays() => also = also.or(Some(it)),
                Some(_) => {}
            }
        }
        let also = also?;
        let other = &sight.things[also];
        let it = touch(&me.path, other, other.place, me.at, to + 40.0, 2.0 * road.half)?;
        (from, to) = (from.min(it.at), to.max(it.at + long(other)));
        (low, high) = (low.min(it.low), high.max(it.high));
        known.push(also);
    }
    None
}

/// Who or what else is where such a detour leads by the time that one gets there.
fn in_the_way(sight: &Sight<'_>, index: usize, swerve: &Swerve, except: &[usize]) -> Option<usize> {
    let me = &sight.vehicles[index];
    let mut path = me.path.clone();
    path.swerve(swerve.by, (swerve.from, swerve.to), (swerve.before, swerve.behind));
    runs_into(sight, index, &path, swerve.to + swerve.behind, me.speed.max(4.0), except)
}

/// The same for another path, up to a place on it, for somebody who is as fast as `pace`.
fn runs_into(sight: &Sight<'_>, index: usize, path: &Path, last: f32, pace: f32, except: &[usize]) -> Option<usize> {
    let me = &sight.vehicles[index];
    let (first, ahead) = (me.at, me.ahead());
    sight.things.iter().enumerate().position(|(number, thing)| {
        if number == index || except.contains(&number) || (thing.level - me.place().y + me.kind.ride()).abs() > 2.6 {
            return false;
        }
        // Those who follow will wait.
        let there = thing.place - me.flat();
        if there.dot(ahead) < 0.0 && there.dot(right_of(ahead)).abs() < me.kind.body.x + 0.5 {
            return false;
        }
        if there.length() > last - first + 70.0 {
            return false;
        }
        let steps = ((last - first) / pace / 0.4).ceil() as usize + 1;
        (0..=steps).any(|step| {
            let time = 0.4 * step as f32;
            let there = thing.place + thing.velocity * time;
            let own = me.at + pace * time;
            let long = me.kind.body.z;
            touch(path, thing, there, own - long - 2.0, own + long + 2.5, me.kind.body.x + 0.2).is_some()
        })
    })
}
