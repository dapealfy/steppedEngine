//! Those whom the police send. As long as one of them is far away nobody sees more of them than a dot on
//! the map, which follows the roads. Close to him they are there, in a car or on two wheels, and drive to
//! where they look for him. An officer gets out of it as soon as he is on foot or has to stop, runs after
//! him, and goes back to it once he drives on.

use std::f32::consts::TAU;

use glam::{Vec2, Vec3, Vec3Swizzles, vec2};
use studio_assets::cars::Class;

use super::cover::{SHUNS, comes_by};
use super::trail::Trail;
use super::{HOLDS, Known, Out, Patrol, SEES, heads, shots};
use crate::crowd::{Luck, Officer, Order, clear_between};
use crate::math::{from_physics, to_physics, way_of};
use crate::traffic::{Goal, Sits, is_lost};
use crate::Play;

/// How far apart the places on a way are, in metres.
pub(crate) const EVERY: f32 = 4.0;
/// They set off so far away from where they are sent to, along the roads, and go so fast as long as they are far
/// away, in metres a second.
const FROM: [f32; 2] = [130.0, 210.0];
const TRAVELS: f32 = 17.0;
/// So close to him they are there for real, if nobody sees them come, or from here on even then. They do
/// not come closer than the last one without that, and beyond the second one they are far away again.
const THERE: f32 = 125.0;
const BACK: f32 = 235.0;
const SHOWS: f32 = 92.0;
const WAITS: f32 = 62.0;
/// They drive so fast while nobody knows where he is, and so much faster for every level. First they look
/// for him where he must be so many seconds after they have seen him last.
const SEARCHES: [f32; 2] = [10.5, 1.8];
const FLED: f32 = 5.0;
/// From so close they come straight at him if they can, and stop so many metres before him if he stands.
/// An officer gets out from so far, from further away if he runs, and from the last one on if they get no
/// closer than that.
const STRAIGHT: f32 = 46.0;
const STOPS: f32 = 8.0;
const GETS_OUT: f32 = 17.0;
const RUNS_AFTER: f32 = 27.0;
const WALKS: f32 = 70.0;
/// A car needs so much room to both sides of its middle to go straight on, nothing that is higher than that
/// before it, and no edge in the ground.
const WIDE: f32 = 1.15;
const LOW: f32 = 0.45;
const EDGE: f32 = 0.45;
/// An officer runs back to the car as soon as he is so far away, or further if it could not get closer
/// anyway, or so fast.
const RUNS_BACK: [f32; 2] = [38.0, 85.0];
const TOO_FAST: f32 = 4.5;
/// An officer who gets no further for so many seconds tries another way for so many. Whoever drives is
/// jammed once they have got no further than that in so many seconds. If nobody sees them there they begin
/// anew on the road beside them.
const STUCK: f32 = 2.5;
const DETOUR: f32 = 1.6;
const JAMMED: (f32, f32) = (8.0, 6.0);
/// For so many seconds an officer looks around on foot where they were sent to. From the second level on they
/// also have time for the way there from where their car stands, as long as it is not further than that.
const LOOKS_AROUND: f32 = 11.0;
const COMBS: f32 = 90.0;

pub(super) enum Stage {
    /// Somewhere along a way on the roads, so many metres from its beginning, and for so many
    /// seconds it has waited for nobody to look.
    Far { line: Vec<Vec3>, along: f32, waits: f32 },
    /// In the car with that number, or close to it.
    Near(u32),
    /// Without a car.
    OnFoot,
}

pub(super) struct Unit {
    pub bike: bool,
    pub stage: Stage,
    /// Where they are, and which way they face.
    pub place: Vec3,
    heading: f32,
    /// The car that they have just lost, by its number.
    pub lost: Option<u32>,
    /// The officer who has got out, by their number in the street, and whether that was because the car
    /// got no closer to him.
    pub officer: Option<u32>,
    walked: bool,
    /// Where they look for him as long as nobody sees him, whether an officer gets out there, and for
    /// how many seconds they go on with that on foot.
    goal: Vec2,
    walks: bool,
    around: f32,
    /// They have not looked yet where he must be: they have just come, or have driven after him.
    trails: bool,
    /// Where they stand on the way to him, or where their car does, for how many seconds, and for how
    /// many more an officer tries another way.
    stood: (Vec3, f32),
    detour: f32,
    /// The way that an officer takes around walls.
    trail: Trail,
    /// An officer aims at him, seconds until the next shot, and where one has just come from.
    aims: bool,
    shoots: f32,
    pub fires: Option<Vec3>,
    /// Seconds until they think about where to go again, and for which an officer has tried to get
    /// in or out.
    thinks: f32,
    tries: f32,
    /// The way for which the last goal was found.
    planned: Vec2,
    dismissed: bool,
}

impl Unit {
    /// Another one of them sets off, somewhere on the roads around the place where they look for him.
    pub fn sets_off(play: &Play, known: &Known, bike: bool, luck: &mut Luck) -> Option<Self> {
        let feet = known.place.xz();
        for _ in 0..6 {
            let away = luck.between(FROM[0], FROM[1]);
            let from = known.middle + Vec2::from_angle(luck.between(0.0, TAU)) * away;
            let Some((_, start)) = play.closest_stop(from) else { continue };
            if start.distance(feet) < THERE || start.distance(known.middle) < 0.6 * away {
                continue;
            }
            let ground = play.land().ground(start);
            let Some(line) = play.lanes_between(vec3_at(start, ground), known.middle) else { continue };
            let (place, heading) = (line[0], heads(line[0], line[1]));
            let stage = Stage::Far { line, along: 0.0, waits: 0.0 };
            return Some(Self {
                bike,
                stage,
                place,
                heading,
                lost: None,
                officer: None,
                walked: false,
                goal: known.middle,
                walks: true,
                around: 0.0,
                trails: true,
                stood: (Vec3::ZERO, 0.0),
                detour: 0.0,
                trail: Trail::default(),
                aims: false,
                shoots: 0.0,
                fires: None,
                thinks: 0.0,
                tries: 0.0,
                planned: known.middle,
                dismissed: false,
            });
        }
        None
    }

    /// Nobody looks for him any more.
    pub fn is_dismissed(&mut self) {
        (self.dismissed, self.thinks) = (true, 0.0);
    }

    pub fn key(&self) -> Option<u32> {
        if let Stage::Near(key) = self.stage { Some(key) } else { None }
    }

    /// Their car is not theirs any more, or nobody can drive it.
    fn loses_it(&mut self) {
        (self.lost, self.stage) = (self.key(), Stage::OnFoot);
    }

    pub fn is_on_foot(&self) -> bool {
        self.officer.is_some()
    }

    pub fn shown(&self) -> Patrol {
        let out = match self.stage {
            _ if self.officer.is_some() => Out::OnFoot,
            _ if self.bike => Out::Scooter,
            _ => Out::Car,
        };
        Patrol { out, place: self.place.xz(), heading: self.heading }
    }

    /// For finding faults: what they are up to.
    pub fn tell(&self) -> String {
        let stage = match &self.stage {
            Stage::Far { line, along, waits } => format!("far, {along:.0} m along {} places, waits {waits:.1}", line.len()),
            Stage::Near(key) => format!("in {key}"),
            Stage::OnFoot => "without a car".to_owned(),
        };
        let officer = self.officer.map_or(String::new(), |it| format!(", officer {it} ({})", self.trail.tell()));
        let what = if self.bike { "bike" } else { "car" };
        let looks = format!("goal {:.0}, walks {}, tries {:.1}, looks around {:.1}", self.goal, self.walks, self.tries, self.around);
        format!("{what} at {:.1}, {stage}{officer}, {looks}", self.place)
    }

    /// Where their siren is, and how fast. An officer who gets out switches it off.
    pub fn wails(&self, play: &Play) -> Option<(Vec3, Vec3)> {
        if self.is_on_foot() {
            return None;
        }
        let above = self.place + Vec3::Y * if self.bike { 1.0 } else { 1.6 };
        match self.stage {
            Stage::Far { waits, .. } => Some((above, if waits > 0.0 { Vec3::ZERO } else { way_of(self.heading) * TRAVELS })),
            Stage::Near(key) => {
                let car = play.cars.iter().find(|it| it.key == key)?;
                let velocity = play.around.world.bodies.get(car.body).map_or(Vec3::ZERO, |it| from_physics(it.linvel()));
                Some((above, velocity))
            }
            Stage::OnFoot => None,
        }
    }

    /// Where they look from, and how far they see.
    pub fn watches(&self, play: &Play) -> Option<(Vec3, f32)> {
        if self.is_on_foot() {
            return Some((self.place, SEES[1]));
        }
        let car = play.cars.iter().find(|it| Some(it.key) == self.key())?;
        Some((car.now.0 - Vec3::Y * car.kind.ride(), SEES[0]))
    }

    /// All of it is gone at once.
    pub fn vanishes(self, play: &mut Play) {
        if let Some((number, streets)) = self.officer.zip(play.streets.as_mut()) {
            streets.dismiss(number);
        }
        if let Stage::Near(key) = self.stage && play.driving.is_none_or(|it| play.cars[it].key != key) {
            play.let_go_of(key);
            play.take_away(key);
        }
    }

    /// An officer who is close enough to hold him does, as long as he does not run and nobody fights.
    /// Whoever sits in something whose doors have no room to open is held there.
    pub fn holds(&self, play: &Play, known: &Known) -> bool {
        let within_reach = !known.drives || play.is_shut_in();
        let Some(number) = self.officer.filter(|_| known.seen && within_reach && known.can_be_held()) else { return false };
        let Some(streets) = &play.streets else { return false };
        let near = |it: &Officer| it.up && it.feet.distance(known.place) < HOLDS;
        !streets.is_fighting() && streets.officer(number).is_some_and(|it| near(&it))
    }

    /// Nobody of them is left who could do anything, or they have left.
    pub fn is_gone(&mut self, play: &mut Play, known: &Known) -> bool {
        match self.stage {
            Stage::Far { .. } => known.over,
            Stage::OnFoot => self.officer.is_none(),
            Stage::Near(key) => {
                let Some(car) = play.cars.iter().find(|it| it.key == key) else { return self.officer.is_none() };
                let far = car.now.0.distance(known.place);
                let unseen = far > 70.0 && !play.is_in_sight(car.now.0) || far > 170.0;
                if known.over && unseen && self.officer.is_none() {
                    play.let_go_of(key);
                    play.take_away(key);
                    self.stage = Stage::OnFoot;
                    return true;
                }
                self.officer.is_none() && !play.is_let_drive(key)
            }
        }
    }

    /// `tries` is how much all of them together may still look for ways around walls in this step.
    pub fn go_on(&mut self, play: &mut Play, known: &Known, luck: &mut Luck, tries: &mut usize, seconds: f32) {
        self.thinks -= seconds;
        if matches!(self.stage, Stage::Far { .. }) {
            return self.travels(play, known, luck, seconds);
        }
        if let Some(number) = self.officer {
            if self.key().is_some_and(|key| play.has_taken(key)) {
                self.loses_it();
            }
            let officer = play.streets.as_ref().and_then(|it| it.officer(number));
            match officer.filter(|it| !it.gone) {
                Some(it) => {
                    (self.place, self.heading) = (it.feet, it.heading);
                    if it.up {
                        self.leads(play, known, &it, luck, tries, seconds);
                    }
                }
                None => self.officer = None,
            }
            return;
        }
        let Stage::Near(key) = self.stage else { return };
        let Some(index) = play.cars.iter().position(|it| it.key == key) else { return self.stage = Stage::OnFoot };
        let car = &play.cars[index];
        (self.place, self.heading) = (car.now.0 - Vec3::Y * car.kind.ride(), car.heading());
        let far = self.place.distance(known.place);
        let lost = is_lost(car);
        if play.is_slain(key) {
            // Somebody has shot whoever sits there, and nobody comes from here any more.
            return self.loses_it();
        }
        if !play.is_let_drive(key) {
            // Whoever sat there has just got out, or somebody has thrown them out.
            self.officer = play.streets.as_ref().and_then(|it| it.whose(key));
            let way = if known.level > 1 { self.place.xz().distance(known.middle).min(COMBS) } else { 0.0 };
            (self.thinks, self.tries, self.around) = (0.0, 0.0, LOOKS_AROUND + way / Order::SEARCHES);
            self.trail = Trail::default();
            if play.traffic.as_ref().is_none_or(|it| it.drivers.of(key).is_none()) {
                // Their car is lost as well.
                self.loses_it();
            }
            return;
        }
        if play.boards(key) {
            return;
        }
        self.stood = if self.place.distance(self.stood.0) > JAMMED.0 { (self.place, 0.0) } else { (self.stood.0, self.stood.1 + seconds) };
        let jammed = self.stood.1 > JAMMED.1;
        if !known.over && (far > BACK || jammed && far > SHOWS && !play.is_in_sight(self.place)) {
            // Nobody needs to see them there.
            let Some(line) = play.lanes_between(self.place, known.middle) else { return };
            play.let_go_of(key);
            play.take_away(key);
            (self.place, self.heading) = (line[0], heads(line[0], line[1]));
            self.stage = Stage::Far { line, along: 0.0, waits: 0.0 };
            return;
        }
        let arrived = jammed || play.traffic.as_ref().and_then(|it| it.drivers.of(key)).is_some_and(|it| it.is_there(&play.cars[index]));
        // Whoever is on foot is caught on foot.
        let walks = known.is_slow() || !known.drives;
        let close = known.seen && walks && (far < if known.is_slow() { GETS_OUT } else { RUNS_AFTER } || arrived && far < WALKS);
        let looks = !known.seen && self.walks && arrived;
        if play.cars[index].speed.abs() < 1.0 && !known.over && (close || looks || lost) {
            self.tries += seconds;
            (self.walks, self.walked) = (false, far > RUNS_AFTER);
            play.gets_somebody_out(key, self.tries > 1.5);
            return;
        }
        self.tries = 0.0;
        if self.thinks <= 0.0 {
            self.thinks = luck.between(0.35, 0.55);
            self.drives(play, known, luck, key, arrived);
        }
    }

    /// Far away, along the roads. Once it is close enough it is there.
    fn travels(&mut self, play: &mut Play, known: &Known, luck: &mut Luck, seconds: f32) {
        let feet = known.place.xz();
        let Stage::Far { line, along, waits } = &mut self.stage else { return };
        let far = self.place.xz().distance(feet);
        let near = far < THERE;
        let seen = near && play.is_in_sight(self.place);
        let begins = near && (!seen || far > SHOWS && *waits > 1.0) && play.around.carries(self.place) && play.around.is_ready(self.place);
        if begins && play.is_free_road(self.place) && let Some(key) = play.puts_patrol(self.bike, self.place, self.heading) {
            self.stage = Stage::Near(key);
            (self.goal, self.planned) = (Vec2::INFINITY, Vec2::INFINITY);
            return self.drives(play, known, luck, key, false);
        }
        *waits = if near { *waits + seconds } else { 0.0 };
        if far > WAITS || !near {
            *along += TRAVELS * seconds;
        }
        let at = *along / EVERY;
        let index = at as usize;
        let over = index + 1 >= line.len();
        if !over {
            let (from, to) = (line[index], line[index + 1]);
            (self.place, self.heading) = (from.lerp(to, at.fract()), heads(from, to));
        }
        // On to the next place where he may be, or to where he is seen now.
        let moved = known.seen && self.planned.distance(feet) > 30.0;
        if over || moved && self.thinks <= 0.0 || *waits > 7.0 {
            self.thinks = 1.5;
            self.planned = if known.seen { feet } else { somewhere(known, luck) };
            if let Some(way) = play.lanes_between(self.place, self.planned) {
                self.stage = Stage::Far { line: way, along: 0.0, waits: 0.0 };
            }
        }
    }

    /// Decides where the car goes, now that they have arrived or not.
    fn drives(&mut self, play: &mut Play, known: &Known, luck: &mut Luck, key: u32, arrived: bool) {
        let means = known.means();
        let feet = known.place.xz();
        let here = self.place.xz();
        if known.over {
            // Back to where they came from, or anywhere that is far away from him.
            if arrived || self.planned.distance(here) < 40.0 || self.dismissed {
                self.dismissed = false;
                (self.planned, self.stood.1) = (here + (here - feet).normalize_or(Vec2::X) * 350.0, 0.0);
                self.follows(play, key, 11.0);
            }
            return;
        }
        if !known.seen {
            let there = (arrived || here.distance(self.goal) < 22.0) && !self.walks;
            if there || self.goal.distance(known.middle) > known.reach + 30.0 || self.planned != self.goal {
                // First to where he went, and from there on around it.
                let first = std::mem::take(&mut self.trails) || here.distance(known.middle) > 0.8 * known.reach;
                self.goal = if first { must_be(known) } else { somewhere(known, luck) };
                self.walks = first && known.fled.length() < TOO_FAST || luck.chance(0.4);
                (self.planned, self.stood.1) = (self.goal, 0.0);
                self.follows(play, key, SEARCHES[0] + SEARCHES[1] * known.level as f32);
            }
            return;
        }
        (self.goal, self.trails) = (feet, true);
        let far = here.distance(feet);
        let speed = if self.bike { means.speed.min(24.0) } else { means.speed };
        let lead = feet + known.velocity * (far / speed.max(1.0)).min(1.2);
        if far < STRAIGHT && play.is_free_way(self.place, known.place) {
            let goal = if !known.drives && !known.is_slow() && far < GETS_OUT {
                Goal::Stops
            } else if !known.drives || known.is_slow() {
                Goal::Straight { to: feet, most: speed.min(4.0 + 0.4 * far), stops: STOPS }
            } else if means.rams && !self.bike {
                Goal::Straight { to: lead, most: speed, stops: 0.0 }
            } else {
                // Right behind him.
                Goal::Straight { to: lead, most: speed.min(known.velocity.length() + 0.5 * far), stops: 7.0 }
            };
            play.sends(key, goal);
            self.planned = Vec2::INFINITY;
        } else if self.planned.distance(feet) > 6.0 + 0.12 * far {
            self.planned = feet;
            self.follows(play, key, speed);
        }
    }

    /// Along the roads to what is planned. If none of them gets any closer to it, straight there, or not at
    /// all if something is in the way: they are there then, and get out.
    fn follows(&mut self, play: &mut Play, key: u32, most: f32) {
        let line = play.lanes_between(self.place, self.planned).map(|it| it.into_iter().map(|it| it.xz()).collect());
        let to = vec3_at(self.planned, play.land().ground(self.planned));
        let goal = match line {
            None if play.is_free_way(self.place, to) => Goal::Straight { to: self.planned, most: 0.5 * most, stops: STOPS },
            line => Goal::Road { line: line.unwrap_or_default(), most },
        };
        play.sends(key, goal);
    }

    /// Tells an officer on foot what to do.
    fn leads(&mut self, play: &mut Play, known: &Known, officer: &Officer, luck: &mut Luck, tries: &mut usize, seconds: f32) {
        // Straight there with that order, or first around what stands between.
        let mut goes = |play: &Play, trail: &mut Trail, to: Vec3, straight: Order, pace: f32| {
            let around = trail.next(&play.around, officer.feet, to, tries, seconds);
            Some(around.map_or(straight, |at| Order::Passes(at, pace)))
        };
        // Whoever has just seen him does not give up at once.
        self.around = if known.seen { self.around.max(LOOKS_AROUND) } else { self.around - seconds };
        let far = officer.feet.distance(known.place);
        self.aims = !known.over && shots::aims(play, known, officer, self.aims);
        if self.aims {
            self.shoots -= seconds;
            if self.shoots <= 0.0 {
                self.shoots = shots::rests(known.level) * luck.between(0.75, 1.35);
                self.fires = Some(shots::muzzle(play, officer));
            }
            return self.tells(play, officer.number, Some(Order::Aims));
        }
        self.shoots = shots::AIMS + luck.between(0.0, 0.5);
        let door = self.key().and_then(|key| Some((key, play.way_into(key)?)));
        let away = match known.seen {
            true => known.drives && !known.is_slow() && known.velocity.length() > TOO_FAST || far > RUNS_BACK[usize::from(self.walked)],
            false => self.around <= 0.0,
        };
        if let Some((key, door)) = door.filter(|it| (away || known.over) && it.1.distance(officer.feet) < 90.0) {
            if door.xz().distance(officer.feet.xz()) < 0.45 && (door.y - officer.feet.y).abs() < 1.5 {
                if play.gets_somebody_in(key, officer.number, None) {
                    (self.officer, self.thinks) = (None, 0.0);
                    self.planned = Vec2::INFINITY;
                    self.goal = Vec2::INFINITY;
                }
                return;
            }
            let order = goes(play, &mut self.trail, door, Order::Returns(door.xz()), Order::RETURNS);
            return self.tells(play, officer.number, order);
        }
        if known.over {
            // Without a car they go on like everybody else.
            self.tells(play, officer.number, None);
            self.officer = None;
            return;
        }
        let to = known.middle - officer.feet.xz();
        let arrives = to.length() < 6.0 || self.around < 0.4 * LOOKS_AROUND;
        let on_the_way = if known.seen { far > 2.0 * HOLDS } else { !arrives };
        if on_the_way {
            self.stood = if officer.feet.distance(self.stood.0) > 0.5 { (officer.feet, 0.0) } else { (self.stood.0, self.stood.1 + seconds) };
            if self.stood.1 > STUCK {
                self.goal = officer.feet.xz() + Vec2::from_angle(luck.between(0.0, TAU)) * 6.0;
                (self.stood.1, self.detour) = (0.0, DETOUR);
                if self.trail.leads() {
                    // That was no way.
                    self.trail = Trail::default();
                }
            }
        }
        self.detour -= seconds;
        if self.detour > 0.0 {
            return self.tells(play, officer.number, Some(Order::Searches(self.goal)));
        }
        if known.seen {
            let cuffs = far < HOLDS && known.can_be_held() && !known.drives;
            let pace = known.means().pace;
            let order = if cuffs { Some(Order::Cuffs) } else { goes(play, &mut self.trail, known.place, Order::Chases(pace), pace) };
            return self.tells(play, officer.number, order);
        }
        if !arrives {
            // To where he was seen last.
            let middle = vec3_at(known.middle, play.land().ground(known.middle));
            let order = goes(play, &mut self.trail, middle, Order::Searches(known.middle), Order::SEARCHES);
            return self.tells(play, officer.number, order);
        }
        if self.thinks <= 0.0 {
            // From there on around it, but not too far for their legs.
            self.thinks = luck.between(2.5, 5.0);
            let here = officer.feet.xz();
            let somewhere = (0..8).map(|_| {
                let near = here + Vec2::from_angle(luck.between(0.0, TAU)) * luck.between(4.0, 14.0);
                near + (known.middle - near).clamp_length_max(8.0)
            });
            // Never where he hides, nor right past it.
            let is_far = |it: &Vec2| !known.hides || comes_by(here, *it, known.place.xz()) > SHUNS;
            self.goal = somewhere.into_iter().find(is_far).unwrap_or(known.middle);
            self.tells(play, officer.number, Some(Order::Searches(self.goal)));
        }
    }

    fn tells(&self, play: &mut Play, number: u32, order: Option<Order>) {
        if let Some(streets) = &mut play.streets {
            streets.order(number, order);
        }
    }
}

/// Where he must be if he has gone on for a moment as he did when he was seen last.
pub(super) fn must_be(known: &Known) -> Vec2 {
    known.middle + (known.fled * FLED).clamp_length_max(0.7 * known.reach)
}

/// Anywhere within where they look for him.
pub(super) fn somewhere(known: &Known, luck: &mut Luck) -> Vec2 {
    known.middle + Vec2::from_angle(luck.between(0.0, TAU)) * known.reach * luck.share().sqrt()
}

fn vec3_at(place: Vec2, level: f32) -> Vec3 {
    Vec3::new(place.x, level, place.y)
}

impl Play {
    /// Puts a patrol on the road there, which is on its way already, and returns its number.
    fn puts_patrol(&mut self, bike: bool, place: Vec3, heading: f32) -> Option<u32> {
        let make = self.patrol_make(if bike { Class::Scooter } else { Class::Car })?;
        let ground = self.surface_below(place + Vec3::Y * 2.5).filter(|it| (it.y - place.y).abs() < 2.0)?;
        let paint = self.makes[make].kind.paints[0];
        let key = self.put(make, ground, heading, paint);
        let car = self.cars.last_mut()?;
        car.ridden = bike;
        if let Some(body) = self.around.world.bodies.get_mut(car.body) {
            body.set_linvel(to_physics(way_of(heading) * 9.0), true);
        }
        self.traffic.as_mut()?.drivers.add(key);
        self.streets.as_mut()?.enlists(key);
        Some(key)
    }

    /// Whether a car can go straight on from somewhere to where it stops before somebody: no wall and no tree
    /// stands there, and nothing on the ground between them would throw somebody off a motorbike that does not
    /// stop in time.
    fn is_free_way(&self, from: Vec3, to: Vec3) -> bool {
        let way = to - from;
        let before = |far: f32| to - way * (far / way.length().max(1.0)).min(0.5);
        let stops = before(STOPS);
        let side = way.with_y(0.0).normalize_or(Vec3::X).cross(Vec3::Y) * WIDE;
        self.is_clear(from, to)
            && [-1.0, 0.0, 1.0].into_iter().all(|it| clear_between(&self.around, from + side * it + Vec3::Y * 0.8, stops + side * it + Vec3::Y * 0.8))
            && self.is_even(from, before(1.5))
    }

    /// Whether the ground from one place to another has no edge that would throw somebody off a motorbike: no
    /// low wall, no flower bed and no stairs. Every two metres it may get so much steeper, or less steep.
    fn is_even(&self, from: Vec3, to: Vec3) -> bool {
        let count = (from.distance(to) / 2.0).ceil().max(1.0) as usize;
        let ground = (0..=count).map(|it| self.surface_below(from.lerp(to, it as f32 / count as f32) + Vec3::Y * 1.6));
        let Some(ground) = ground.collect::<Option<Vec<Vec3>>>() else { return false };
        ground.windows(2).all(|it| clear_between(&self.around, it[0] + Vec3::Y * LOW, it[1] + Vec3::Y * LOW))
            && ground.windows(3).all(|it| (it[2].y - 2.0 * it[1].y + it[0].y).abs() < EDGE)
    }

    /// Whether there is room for a car there.
    pub(crate) fn is_free_road(&self, place: Vec3) -> bool {
        self.rolling().iter().all(|it| it.place.distance(vec2(place.x, place.z)) > 7.0 || (it.level - place.y).abs() > 3.0)
    }

    pub(crate) fn sends(&mut self, key: u32, goal: Goal) {
        if let Some(traffic) = &mut self.traffic {
            traffic.drivers.send(key, goal);
        }
    }

    /// Whether he sits in something on wheels that he cannot be dragged out of.
    fn is_shut_in(&self) -> bool {
        let car = self.driving.map(|it| &self.cars[it]);
        car.is_some_and(|it| Self::beside_driver(it).is_some() && self.way_out(it).is_none())
    }

    /// Whether somebody of the police sits in the car with that number.
    pub(crate) fn is_let_drive(&self, key: u32) -> bool {
        self.traffic.as_ref().is_some_and(|it| it.drivers.drives(key))
    }

    /// Whether whoever sits at the wheel of the car with that number is dead.
    pub(crate) fn is_slain(&self, key: u32) -> bool {
        self.traffic.as_ref().is_some_and(|it| it.is_slain(key))
    }

    /// Whether the player has it now.
    pub(crate) fn has_taken(&self, key: u32) -> bool {
        self.driving.is_some_and(|it| self.cars[it].key == key)
    }

    /// Whether somebody is on their way into it or out of it.
    pub(crate) fn boards(&self, key: u32) -> bool {
        self.traffic.as_ref().and_then(|it| it.drivers.of(key)).is_some_and(|it| it.sits == Sits::Boards)
    }

    /// Nobody drives the car with that number any more.
    pub(crate) fn let_go_of(&mut self, key: u32) {
        if let Some(traffic) = &mut self.traffic {
            traffic.drivers.remove(key);
        }
        self.exits.retain(|it| it.key != key);
    }
}
