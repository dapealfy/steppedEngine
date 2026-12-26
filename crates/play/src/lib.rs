//! Play: physics around the player, the person, the car and the cameras that
//! follow them. No window and no interface: the app hands in what the player
//! presses and draws what this returns. Playing changes nothing in the scene.
//!
//! Physics runs at a fixed 60 steps a second, and what moves is drawn between
//! the last two steps, so motion stays smooth at any frame rate.

mod autopilot;
mod body;
mod car;
mod crash;
pub mod crowd;
mod damage;
mod door;
mod expression;
mod figure;
mod follow;
mod harbour;
mod hearing;
mod keys;
mod kinds;
mod land;
mod loose;
mod math;
mod moving;
pub mod owned;
mod parked;
mod person;
pub mod notice;
pub mod phone;
pub mod pocket;
pub mod purse;
mod ride;
mod rolling;
mod rydego;
pub mod service;
mod speech;
mod stand_in;
pub mod story;
mod ticket;
mod traffic;
mod water;
mod yard;

use std::collections::HashMap;
use std::f32::consts::PI;
use std::sync::Arc;
use std::time::Instant;

use glam::{Mat4, Quat, Vec2, Vec3, vec2, vec3};
use rapier3d::prelude::*;
use studio_assets::cars::{CarPose, Class};
use studio_assets::people::{PersonPose, Rig};
use studio_core::{BuildingKind, right_of};
use studio_town::Mesh;

pub use autopilot::{Autopilot, Event, Happening, Route, Trip};
pub use car::Pedals;
pub use crowd::Mien;
pub use figure::Clothes;
pub use follow::View;
pub use hearing::{CarNoise, Heard, Noise, Placing, Rice, Spoken, sound_names};
pub use keys::keys;
pub use kinds::Make;
pub use land::{Land, Obstacle, PLANTS_REACH};
pub use ride::{Gaze, Ride, Rides, Stage};
pub use speech::Speech;
pub use stand_in::STAND_IN;
pub use traffic::Directions;
pub use water::{Dip, Spray, Stuff, Wet};

use body::Body;
use car::Car;
use expression::Expression;
use follow::Follow;
use crash::Motion;
use damage::News;
use land::Surroundings;
use loose::Litter;
use math::{from_physics, heading_of, to_physics, way_of};
use person::{DEEP, Person, RUN, WALK};
use water::Splasher;

/// How much slower he walks with something heavy in his hands.
const LOADED: f32 = 0.8;
/// So far to the right of his eyes and above them the player looks past the helmet of whoever
/// drives him on a scooter, in metres. The left of a vehicle is its x.
const PAST_HELMET: Vec3 = vec3(-0.17, 0.08, 0.0);

/// Further from the player than this nothing disturbs the water, in metres.
const WAVES: f32 = 60.0;

/// Physics steps per second, and the length of one.
pub const RATE: f32 = 60.0;
pub const STEP: f32 = 1.0 / RATE;

/// What the player does in a frame, with keys or a gamepad.
#[derive(Clone, Copy, Debug, Default)]
pub struct Controls {
    /// Right and ahead, from -1 to 1: walking, or steering and the pedals.
    pub go: Vec2,
    /// Radians to turn the view, right and up.
    pub look: Vec2,
    /// The triggers of a gamepad, from 0 to 1.
    pub throttle: f32,
    pub brake: f32,
    /// A stick steers at once; keys turn the steering wheel bit by bit.
    pub stick: bool,
    pub run: bool,
    /// Held: the handbrake. Pressed in this frame: a jump.
    pub space: bool,
    pub jump: bool,
    /// Pressed in this frame: get in or out of a car, and put a new car in front, or a boat
    /// where there is water.
    pub enter: bool,
    pub new_car: bool,
}

/// Something that moves, as it was drawn in this frame and in the one before:
/// from its own frame into the world, and a box around it in its own frame.
#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub now: Mat4,
    pub before: Mat4,
    pub low: Vec3,
    pub high: Vec3,
}

/// What is drawn of Play in a frame.
pub struct Shown {
    /// The player, on foot or in a car. Without a rig there is a simple
    /// figure instead, and how it moved.
    pub people: Vec<PersonPose>,
    pub mesh: Mesh,
    pub movers: Vec<Mover>,
    /// The cars, and what has come off them.
    pub cars: Vec<CarPose>,
    /// What they do to the water.
    pub wet: Wet,
}

/// For the line at the bottom of the screen.
#[derive(Clone, Copy, Debug, Default)]
pub struct Status {
    /// East and south, at the same interpolated pose as the drawn actor.
    pub place: Vec2,
    /// Clockwise from north, independent of the orbit camera.
    pub heading: f32,
    /// The surroundings are still being made.
    pub loading: bool,
    pub driving: bool,
    /// Kilometres an hour.
    pub speed: f32,
    pub reverse: bool,
}

/// Where Play begins.
pub enum Start {
    /// On foot, where the camera looks, or right below it in a night club.
    Looking { eye: Vec3, forward: Vec3 },
    /// In a car at the beginning of a route, which the autopilot drives.
    Drive { route: Route, name: String },
    /// In a car that stands below the camera, and faces the same way.
    Riding { eye: Vec3, forward: Vec3 },
    /// On foot, without a car, looking along a heading: where a story begins.
    Standing { feet: Vec3, facing: f32 },
}

/// Physics time per step, in milliseconds.
#[derive(Clone, Copy, Debug, Default)]
pub struct Timing {
    pub steps: u32,
    pub total: f32,
    pub most: f32,
}

impl Timing {
    fn add(&mut self, ms: f32) {
        self.steps += 1;
        self.total += ms;
        self.most = self.most.max(ms);
    }

    pub fn average(&self) -> f32 {
        self.total / self.steps.max(1) as f32
    }
}

pub struct Play {
    around: Surroundings,
    person: Person,
    clothes: Clothes,
    body: Option<Body>,
    /// Which of his outfits he has on, and how many of them the library has.
    pub outfit: usize,
    pub outfits: usize,
    expression: Expression,
    /// The cars, scooters and boats that there are. Each new one is the next of them that
    /// fits there.
    makes: Vec<Make>,
    /// How many of them have been put on land and into the water so far.
    placed: [usize; 2],
    harbour: harbour::Harbour,
    parked: parked::Parked,
    cars: Vec<Car>,
    litter: Litter,
    driving: Option<usize>,
    boarding: Option<door::Boarding>,
    /// Others who are getting out of their cars.
    exits: Vec<door::Boarding>,
    follow: Follow,
    /// What is looked at instead, for pictures.
    watched: Option<View>,
    /// Seconds that the physics has yet to catch up with.
    behind: f32,
    started: bool,
    /// Presses that wait for the next step.
    jump: bool,
    enter: bool,
    new_car: bool,
    pub autopilot: Option<Autopilot>,
    pub timing: Timing,
    /// How each mover was drawn in the frame before.
    drawn: HashMap<u32, Mat4>,
    /// Where the first car stands, once the ground there is known, and whether
    /// the player sits in it.
    first_car: Option<(Vec3, f32)>,
    riding: bool,
    /// What time it is for the waves of the sea, in seconds. The renderer has to
    /// draw them at the same time.
    pub time: f32,
    splasher: Splasher,
    /// The beat of the music in the club.
    beat: hearing::Beat,
    /// Only away while it listens.
    hearing: Option<hearing::Hearing>,
    /// Where the car that the player drives was dry for the last time.
    dry: Vec3,
    /// Everybody else who is out in the streets, and who drives there.
    streets: Option<crowd::Streets>,
    traffic: Option<traffic::Traffic>,
    /// Whoever has been called to take the player somewhere.
    fare: Option<ride::Fare>,
    /// He has just tried to take a scooter that is locked.
    asks: bool,
    /// He has something heavy in both hands, and walks slowly with it.
    pub(crate) carrying: bool,
    /// What goes on at the pump of a gas station.
    service: service::Service,
    /// Seconds until somebody looks again where his own cars are.
    fleet_rest: f32,
    /// The car that he drives waits where it is until there is a road below it.
    hangs: bool,
    wheel: story::AtWheel,
    /// What a crash does to the player on a scooter.
    thrown: crowd::Thrown,
    /// How many cars there have been so far.
    keys: u32,
    /// The last crash that people take pictures of.
    wreck: Option<crowd::Wreck>,
    /// Only away while it moves on.
    story: Option<story::Story>,
    /// How far the shutter of the ticket window in the harbour of Macanraja is open, from 0 to
    /// 1. The story moves it.
    pub ticket_window: f32,
    /// What stands in that harbour.
    yard: yard::Yard,
    /// Doors of buildings that turn, and what else moves about them.
    moving: moving::Moving,
    /// His phone, his money, and the work that he does with both. Only away while it moves on.
    pub pocket: pocket::Pocket,
    /// What the player sees through the camera of that phone, while it is on.
    finder: Option<pocket::Finder>,
    /// The picture before this one has nothing to do with it. Whoever draws it takes that back.
    pub cuts: bool,
}

impl Play {
    pub fn sheltered(&self) -> bool {
        follow::clear(&self.around, self.view().eye, Vec3::Y, 30.0, None) < 30.0
    }

    pub fn set_wetness(&mut self, wetness: f32) {
        self.around.wetness = wetness.clamp(0.0, 1.0);
    }

    pub fn new(land: Land, start: Start) -> Self {
        let land = Arc::new(land);
        let mut around = Surroundings::new(land.clone());
        let moving = moving::Moving::new(&land);
        let hearing = Some(hearing::Hearing::new(&land));
        let riding = matches!(start, Start::Drive { .. } | Start::Riding { .. });
        let (feet, facing, first_car, autopilot) = match start {
            Start::Looking { eye, forward } if let Some((feet, gate)) = in_a_club(&land, eye) => {
                let facing = heading_of(forward);
                (feet, facing, Some(on_foot(&land, gate, facing).1), None)
            }
            Start::Looking { eye, forward } => {
                let hit = land.heights.raycast(eye, forward, 3000.0);
                let below = vec3(eye.x, land.ground(vec2(eye.x, eye.z)), eye.z);
                let place = hit.unwrap_or(below);
                // Whoever looks at the sea begins on its shore.
                let shore = ashore(&land, place);
                let way = if shore == place { forward } else { place - shore };
                let facing = heading_of(way);
                let (feet, car) = on_foot(&land, shore, facing);
                (feet, facing, Some(car), None)
            }
            Start::Drive { route, name } => {
                let (place, heading) = Autopilot::start(&land.roads, &route);
                let pilot = Autopilot::new(route, &name);
                (place, heading, Some((place, heading)), Some(pilot))
            }
            Start::Riding { eye, forward } => {
                let place = vec3(eye.x, land.ground(vec2(eye.x, eye.z)), eye.z);
                let heading = heading_of(forward);
                (place, heading, Some((place, heading)), None)
            }
            Start::Standing { feet, facing } => (feet, facing, None, None),
        };
        around.ground_now(feet);
        around.follow(&[feet]);
        let mut follow = Follow::new(facing);
        follow.walking(&around, feet, 1.0);
        Self {
            around,
            person: Person::new(feet + Vec3::Y * 0.05, facing),
            clothes: Clothes::default(),
            body: None,
            outfit: 0,
            outfits: 1,
            expression: Expression::new(None),
            makes: vec![Make::stand_in()],
            placed: [0; 2],
            harbour: harbour::Harbour::default(),
            parked: parked::Parked::default(),
            cars: Vec::new(),
            litter: Litter::default(),
            driving: None,
            boarding: None,
            exits: Vec::new(),
            follow,
            watched: None,
            behind: 0.0,
            started: false,
            jump: false,
            enter: false,
            new_car: false,
            autopilot,
            timing: Timing::default(),
            drawn: HashMap::new(),
            first_car,
            riding,
            time: 0.0,
            beat: hearing::Beat::default(),
            splasher: Splasher::default(),
            hearing,
            dry: feet,
            streets: None,
            traffic: None,
            fare: None,
            asks: false,
            carrying: false,
            service: service::Service::default(),
            fleet_rest: 0.0,
            hangs: false,
            wheel: story::AtWheel::default(),
            thrown: crowd::Thrown::default(),
            keys: 0,
            wreck: None,
            story: None,
            ticket_window: 1.0,
            yard: yard::Yard::default(),
            moving,
            pocket: pocket::Pocket::new(),
            finder: None,
            cuts: false,
        }
    }

    /// Says which cars there are, before Play begins. Each new one is the next of them.
    pub fn bring(&mut self, makes: Vec<Make>) {
        if !makes.is_empty() {
            self.makes = makes;
        }
    }

    /// Lets the first car be the one whose name ends like this, for pictures. If that is a
    /// boat, and the player begins at its helm, it lies off the closest beach.
    pub fn begin_with(&mut self, name: &str) {
        if let Some(first) = self.makes.iter().position(|it| it.kind.name.to_lowercase().ends_with(&name.to_lowercase())) {
            self.makes.rotate_left(first);
        }
        let middle = self.focus().0;
        if self.riding && self.makes[0].kind.class == Class::Boat {
            self.first_car = self.closest_berth(vec2(middle.x, middle.z)).or(self.first_car);
        }
    }

    /// Moves everything on by `seconds`, in steps of the physics.
    pub fn update(&mut self, seconds: f32, controls: &Controls) {
        let pressed = controls;
        let still = Controls::default();
        // While the story has him, the player only watches.
        let controls = if self.story.as_ref().is_some_and(|it| it.leads()) { &still } else { controls };
        self.jump |= controls.jump;
        self.enter |= controls.enter;
        self.new_car |= controls.new_car;
        self.follow.turn(self.turns_slower(controls.look));
        self.expression.go_on(seconds);
        let (focus, velocity) = self.focus();
        self.around.follow(&[focus, focus + velocity * 2.0]);
        if !self.started {
            if !self.around.is_ready(focus) {
                self.follow.walking(&self.around, self.person.feet, seconds);
                return;
            }
            self.begin();
        }
        if self.story.as_ref().is_some_and(|it| it.prepares()) && !self.around.is_ready(focus) {
            // Nobody falls through ground that isn't there yet.
            self.move_story(seconds, pressed);
            return;
        }
        self.behind = (self.behind + seconds).min(0.2);
        while self.behind >= STEP {
            let started = Instant::now();
            self.tick(controls);
            self.timing.add(started.elapsed().as_secs_f32() * 1000.0);
            self.behind -= STEP;
        }
        if self.story.as_ref().is_some_and(|it| it.leads()) {
            self.stand_up();
        }
        self.get_back_up(controls, seconds);
        self.aim(seconds);
        if let Some(body) = self.body.as_mut().filter(|_| self.driving.is_none()) {
            body.draw(self.behind / STEP);
        }
        // Whoever rides along sits where that is by now before a camera looks at them.
        self.move_ride(seconds);
        self.sit_at_wheel(seconds);
        self.move_story(seconds, pressed);
        self.move_streets(seconds);
        self.tend_pocket(controls, seconds);
        if let Some(body) = &mut self.body {
            body.told = self.story.as_ref().is_some_and(|it| it.leads());
        }
    }

    /// Gives the person the looks and the moves of somebody from the library, whom
    /// the renderer knows by a number. Returns whether they know all the moves.
    pub fn embody(&mut self, model: usize, rig: Arc<Rig>) -> bool {
        self.expression = Expression::new(Some(&rig));
        self.can_fall(&rig);
        self.body = Body::new(model, rig);
        self.body.is_some()
    }

    pub fn has_body(&self) -> bool {
        self.body.is_some()
    }

    /// What the player's face shows: how loud he speaks, what his brows and the corners of his
    /// mouth do, and how far his eyes are held shut, which is 1 while he sleeps. He blinks by himself.
    pub fn face_mut(&mut self) -> Option<&mut Mien> {
        self.body.is_some().then_some(&mut self.expression.mien)
    }

    /// Lets his eyes stay on a place in the world, such as those of somebody he talks to, and on
    /// his feet he turns his head to it. Without one his eyes wander.
    pub fn watch_with_eyes(&mut self, place: Option<Vec3>) {
        self.expression.watches = place;
        if let Some(body) = &mut self.body {
            body.watches = place;
        }
    }

    /// Lets his lips form the words that he says, as [`Speech::at`] knows them. Without that they form
    /// sounds that are made up. How far his mouth opens is up to the `voice` of his [`Mien`].
    pub fn form_lips(&mut self, sound: Option<Vec2>) {
        self.expression.says = sound;
    }

    /// Between his eyes, and how his head is turned, as he was drawn last. He looks along its z, and
    /// its x is his left.
    pub fn head(&self) -> Option<(Vec3, Quat)> {
        self.expression.eyes
    }

    /// One step of somebody on foot. Returns how the legs stood before it, how fast they
    /// were, and whether they stood on the ground.
    fn walk(&mut self, controls: &Controls, jump: bool) -> (f32, Vec3, bool) {
        let feet = self.person.feet;
        let told = self.story.as_mut().and_then(|it| it.wish(feet));
        let asked = self.approach_car().or_else(|| self.approach_ride()).or(told).unwrap_or_else(|| self.wish(controls));
        let mut wish = asked;
        let mut velocity = self.person.velocity;
        if let Some(streets) = &mut self.streets {
            streets.bump(self.person.feet, &mut wish, &mut velocity);
        }
        self.pocket.bump(self.person.feet, &mut wish, &mut velocity);
        let Some(mut body) = self.body.take() else {
            self.person.velocity = velocity;
            let before = (self.person.stride, velocity, self.person.grounded);
            let out = self.person.gets_free(&self.around, STEP);
            self.person.step(&self.around, wish + out, jump, STEP);
            return before;
        };
        let out = self.person.gets_free(&self.around, STEP);
        let push = velocity - self.person.velocity + vec3(out.x, 0.0, out.y);
        let (falls, stood) = (self.person.velocity, self.person.grounded);
        let slower = self.person.wades(&self.around.land);
        let free = self.person.free_way(&self.around, wish);
        let step = body.step(&self.person, (asked, free), jump, slower);
        self.person.go(&self.around, step, vec2(push.x, push.z), STEP);
        body.settle(&self.person, |at| self.surface_below(at + Vec3::Y * 0.6).map(|it| it.y));
        // Sounds and splashes come when a leg is as far ahead as it goes: the left one a
        // quarter round before the right one stands below the hips.
        let before = match body.landed {
            [true, _] => 1.5 * PI,
            [_, true] => 0.5 * PI,
            _ => PI,
        };
        let steps = body.landed != [false; 2];
        self.person.stride = before + if steps { 0.1 } else { 0.0 };
        self.body = Some(body);
        (before - if steps { 0.1 } else { 0.0 }, falls, stood)
    }

    /// The place that the surroundings follow, and how fast it moves.
    fn focus(&self) -> (Vec3, Vec3) {
        match self.driving.and_then(|index| self.cars.get(index)) {
            Some(car) => {
                let velocity = self.around.world.bodies.get(car.body).map_or(Vec3::ZERO, |it| from_physics(it.linvel()));
                (car.now.0, velocity)
            }
            None => match (&self.first_car, self.started) {
                (Some((place, _)), false) if self.riding => (*place, Vec3::ZERO),
                _ => (self.person.feet, self.person.velocity),
            },
        }
    }

    /// Once the surroundings are there: people and cars stand on them.
    fn begin(&mut self) {
        // Queries only see what was made after one step.
        self.around.world.step();
        if let Some((place, heading)) = self.first_car.take() {
            let afloat = self.makes[0].kind.class == Class::Boat;
            match self.afloat(place).filter(|_| afloat) {
                Some(level) => self.add_boat(level, heading),
                None => {
                    let ground = self.surface_below(place + Vec3::Y * 2.5).unwrap_or(place);
                    self.add_car(ground, heading);
                }
            }
            if self.riding {
                self.driving = Some(self.cars.len() - 1);
                self.follow.aim = Vec2::new(heading, -0.2);
            } else {
                self.park_scooter(place, heading);
            }
        }
        let feet = self.surface_below(self.person.feet + Vec3::Y * 2.0).unwrap_or(self.person.feet);
        self.person.put(feet, self.person.facing);
        self.started = true;
    }

    /// The next one for dry land or for the water, and its colour. The first one of all is the
    /// first one on land as well, whatever it is.
    fn next_make(&mut self, boats: bool) -> (usize, [u8; 3]) {
        let class = |it: usize| self.makes[it].kind.class;
        let first = usize::from(!boats);
        let mut fit: Vec<usize> = (first..self.makes.len()).filter(|&it| (class(it) == Class::Boat) == boats).collect();
        if !boats {
            // The scooter comes early, so that nobody has to wait for it.
            let scooter = fit.iter().position(|&it| class(it) == Class::Scooter).map(|at| fit.remove(at));
            fit.splice(0..0, [0].into_iter().chain(scooter));
        }
        let count = &mut self.placed[usize::from(boats)];
        let (own, rounds) = (*count % fit.len().max(1), *count / fit.len().max(1));
        // Neither the next of them nor the same again later has the same colour.
        let make = fit.get(own).copied().unwrap_or(0);
        let paints = self.makes[make].kind.paints;
        let paint = paints[(*count + rounds) % paints.len()];
        *count += 1;
        (make, paint)
    }

    fn add_car(&mut self, ground: Vec3, heading: f32) {
        let (make, paint) = self.next_make(false);
        self.put(make, ground, heading, paint);
    }

    /// Puts the next boat into the water, whose surface is there.
    fn add_boat(&mut self, level: Vec3, heading: f32) {
        let (make, paint) = self.next_make(true);
        let deep = self.makes[make].kind.hull.map_or(0.0, |it| it.draft);
        self.put(make, level - Vec3::Y * deep, heading, paint);
    }

    /// Puts one of a make somewhere, and returns its key.
    fn put(&mut self, make: usize, ground: Vec3, heading: f32, paint: [u8; 3]) -> u32 {
        let mut car = Car::new(&mut self.around, &self.makes[make], ground, heading, paint);
        self.keys += 1;
        car.key = self.keys;
        self.cars.push(car);
        self.keys
    }

    /// A scooter stands behind the first car, closer to the edge of the road, and turned a
    /// little towards it, so that one can ride off past the car.
    fn park_scooter(&mut self, car: Vec3, heading: f32) {
        if !self.makes.iter().skip(1).any(|it| it.kind.class == Class::Scooter) {
            return;
        }
        let (ahead, left) = (way_of(heading), way_of(heading - 0.5 * PI));
        let long = self.cars.last().map_or(2.2, |it| it.kind.body.z);
        let spots = [0.8, 0.2, -0.6].map(|aside| car - ahead * (long + 4.0) + left * aside);
        let body = self.cars.last().map_or(RigidBodyHandle::invalid(), |it| it.body);
        if let Some(ground) = spots.into_iter().find_map(|it| self.free_spot(it, body)) {
            self.add_car(ground, heading + 0.3);
        }
    }

    /// The surface of the water at a place, if it is deep enough there for every boat, and
    /// not so deep that nobody could wade to one.
    fn afloat(&self, place: Vec3) -> Option<Vec3> {
        let land = &self.around.land;
        let level = land.water_around(place)?;
        let at = vec2(place.x, place.z);
        let deep = [Vec2::ZERO, vec2(1.2, 0.0), vec2(-1.2, 0.0), vec2(0.0, 1.2), vec2(0.0, -1.2)];
        deep.iter().all(|it| level - land.ground(at + *it) > 0.55).then_some(place.with_y(level))
    }

    /// Water for a boat ahead of somebody on foot, if there is some.
    fn water_ahead(&self) -> Option<Vec3> {
        let ahead = way_of(self.person.facing);
        (0..10).map(|it| self.person.feet + ahead * (3.0 + it as f32)).find_map(|it| {
            let ground = self.around.land.ground(vec2(it.x, it.z));
            self.afloat(it.with_y(ground))
        })
    }

    fn tick(&mut self, controls: &Controls) {
        // Nobody does anything of that while he lies on the road.
        let up = !self.is_down();
        let jump = std::mem::take(&mut self.jump) && up;
        let enter = std::mem::take(&mut self.enter) && up;
        let new_car = std::mem::take(&mut self.new_car) && up;
        let clock = (self.time - self.behind, STEP);
        let room = self.room_ahead();
        for (index, there) in self.hold_up().into_iter().enumerate() {
            if !there {
                continue;
            }
            let boards = self.boarding.as_ref().filter(|it| it.active() && it.key == self.cars[index].key).map(|it| it.is_upright());
            let others = |car: &Car| car.kind.class == Class::Scooter && self.traffic.as_ref().is_some_and(|it| it.has_driver(car));
            self.cars[index].ridden = boards.unwrap_or_else(|| Some(index) == self.driving || others(&self.cars[index]));
            let pedals = if self.boarding.as_ref().is_some_and(|it| it.key == self.cars[index].key) {
                let speed = self.cars[index].speed;
                Pedals { handbrake: true, brake: f32::from(speed > 0.65), throttle: f32::from(speed < -0.65), ..Pedals::default() }
            } else if Some(index) == self.driving {
                match &mut self.autopilot {
                    Some(pilot) => pilot.pedals(&self.around.land.roads, &self.cars[index], clock, room),
                    // Without fuel the engine does nothing.
                    None if self.cars[index].fuel <= 0.0 && service::tank(self.cars[index].kind).is_some() => Pedals { throttle: 0.0, ..pedals_of(controls) },
                    None => pedals_of(controls),
                }
            } else {
                let driver = self.traffic.as_ref().and_then(|it| it.pedals(&self.cars[index]));
                driver.unwrap_or_else(Pedals::held)
            };
            if Some(index) == self.driving
                && let Some(hearing) = &mut self.hearing
            {
                hearing.pedals = pedals;
            }
            self.cars[index].drive(&mut self.around, pedals, STEP);
            self.cars[index].swim(&mut self.around, pedals, &mut self.splasher, clock);
        }
        self.tend_tank(controls.space);
        self.tend_fleet();
        self.thinks_better(controls.go);
        if up && self.driving.is_none() && !self.is_aboard() && !self.boarding.as_ref().is_some_and(|it| it.active()) {
            // Whoever comes along faster than the ground is made waits for it, and doesn't fall.
            self.around.ground_now(self.person.feet);
            let before = self.walk(controls, jump && self.boarding.is_none());
            water::paddle(&self.around.land, &self.person, before, &mut self.splasher, clock.0);
            if let Some(hearing) = &mut self.hearing {
                hearing.walk(&self.around, &self.person, before, clock.0);
            }
        }
        self.move_traffic(clock.0);
        self.knock_down();
        let before: Vec<Motion> = self.cars.iter().map(|it| Motion::of(&self.around, it.body)).collect();
        self.remember(&before);
        self.around.world.step();
        crash::crash(&mut self.around, &mut self.cars, &before);
        // What has got no place or speed any more has been put back and stands still now. This
        // never should happen, so it says what it was.
        for &lost in self.around.world.quarantine().bodies() {
            let world = &self.around.world;
            let body = &world.bodies[lost];
            let kind = body.colliders().first().and_then(|&it| world.colliders.get(it)).map(|it| it.user_data);
            let driven = self.driving.is_some_and(|it| self.cars[it].body == lost);
            eprintln!("lost its place: {:?} of kind {kind:?} at {}, driven: {driven}", body.body_type(), math::from_physics(body.translation()));
        }
        for (car, before) in self.cars.iter_mut().zip(&before) {
            car.settle(&self.around);
            car.shake(&self.around, before, STEP);
        }
        self.litter.settle(&mut self.around, STEP);
        if let Some(hearing) = &mut self.hearing {
            hearing.land(self.litter.landed.iter().copied());
        }
        self.break_apart(&before);
        self.fall_about(&before);
        self.throw_off();
        self.settle_traffic();
        self.tend_yard();
        self.moving.go_on(&mut self.around, self.person.feet, STEP);
        if let Some(car) = self.driving.map(|index| &self.cars[index])
            && car.soaked.share() == 0.0
            && car.contact().iter().all(|it| it.0)
            && self.around.land.water_around(car.now.0).is_none()
        {
            self.dry = car.now.0 - Vec3::Y * car.kind.ride();
        }
        if let (Some(pilot), Some(index)) = (&mut self.autopilot, self.driving) {
            pilot.check(&self.around.land.roads, &self.cars[index]);
        }
        let busy = self.boarding.is_some();
        self.board();
        self.let_out();
        self.tend_ride();
        let lies_down = self.story.as_ref().is_some_and(|it| it.screen.sleeps || it.screen.acts);
        if enter && !busy && (self.is_at_locked_scooter() || lies_down) {
            self.asks = true;
        } else if enter && !busy && self.autopilot.is_none() && !self.asks_for_ride() {
            self.get_in_or_out();
        }
        if new_car && self.driving.is_none() && self.boarding.is_none() && !self.is_aboard() {
            let ahead = way_of(self.person.facing);
            let across = (self.person.facing + 0.5 * PI).rem_euclid(2.0 * PI);
            let place = self.person.feet + ahead * 4.5 + Vec3::Y * 2.5;
            let boats = self.makes.iter().any(|it| it.kind.class == Class::Boat);
            if let Some(level) = self.water_ahead().filter(|_| boats) {
                self.add_boat(level, across);
            } else if let Some(ground) = self.surface_below(place) {
                self.add_car(ground, across);
            }
        }
        self.tend_boats();
        self.park_at_shops();
    }

    /// What crashes did in the last step: parts fall off, splinters and sparks fly.
    fn break_apart(&mut self, before: &[Motion]) {
        for (car, moves) in self.cars.iter_mut().zip(before) {
            let news = std::mem::take(&mut car.damage.news);
            for &it in &news {
                if let News::Off { part } = it {
                    self.litter.drop(&mut self.around, car, part, moves);
                }
                crash::throw(&mut self.splasher, car, moves, it);
            }
            if let Some(hearing) = &mut self.hearing {
                hearing.crash(car, &news);
            }
            if let Some(wreck) = crowd::Wreck::of(car, &news, self.time) && !self.wreck.is_some_and(|it| wreck.is_less_than(&it)) {
                self.wreck = Some(wreck);
            }
            crash::smoke(&mut self.splasher, car, moves, STEP);
        }
    }

    /// Where somebody on foot wants to go, as east and south, as long as their speed.
    fn wish(&self, controls: &Controls) -> Vec2 {
        let level = |heading: f32| vec2(way_of(heading).x, way_of(heading).z);
        if self.finder.is_some_and(|it| it.selfie.is_some()) {
            // He looks into the lens in front of him, and that way he goes: `hold_phone` turns him.
            return level(self.person.facing) * controls.go.y.max(0.0) * WALK;
        }
        let ahead = level(self.follow.aim.x);
        let go = controls.go.clamp_length_max(1.0);
        let way = ahead * go.y + right_of(ahead) * go.x;
        // Nobody runs who looks through a lens. With a load he does not walk as fast as without.
        way * if controls.run && self.finder.is_none() { RUN } else if self.carrying { LOADED * WALK } else { WALK }
    }

    /// The highest surface below a place, if there is one within 60 m.
    fn surface_below(&self, place: Vec3) -> Option<Vec3> {
        let ray = Ray::new(to_physics(place), Vector::new(0.0, -1.0, 0.0));
        let filter = QueryFilter::only_fixed().exclude_sensors();
        let (_, distance) = self.around.world.cast_ray(&ray, 60.0, true, filter)?;
        Some(place - Vec3::Y * distance)
    }

    /// How far it is from a place to the next wall, or to anything else that stands firm, that
    /// way and no further than `most`.
    pub(crate) fn wall_ahead(&self, from: Vec3, way: Vec3, most: f32) -> Option<f32> {
        let ray = Ray::new(to_physics(from), to_physics(way.normalize_or(Vec3::Z)));
        let filter = QueryFilter::only_fixed().exclude_sensors();
        self.around.world.cast_ray(&ray, most, true, filter).map(|it| it.1)
    }

    /// Where somebody can stand beside a car, if anywhere.
    fn free_spot(&self, spot: Vec3, car: RigidBodyHandle) -> Option<Vec3> {
        let feet = self.surface_below(spot + Vec3::Y * 1.2)?;
        if (feet.y - spot.y).abs() > 2.5 {
            return None;
        }
        if self.around.land.water_around(feet).is_some_and(|level| level - feet.y > 0.9 * DEEP) {
            return None;
        }
        let capsule = Capsule::new_y(0.6, 0.26);
        let middle = Pose::from_translation(to_physics(feet + Vec3::Y * 0.92));
        let filter = QueryFilter::default().exclude_rigid_body(car).exclude_sensors();
        let queries = self.around.world.query_pipeline_with_filter(filter);
        let blocked = queries.intersect_shape(middle, &capsule).next().is_some();
        (!blocked).then_some(feet + Vec3::Y * 0.02)
    }

    /// Points the camera, between the last two steps.
    fn aim(&mut self, seconds: f32) {
        let share = self.behind / STEP;
        let along = self.follow_ride(seconds);
        // Out of his own eyes, as far as he looks at his phone there.
        let seat = self.pocket.nears().and_then(|(_, near)| Some((self.eyes_aboard()?, near)));
        // Behind somebody on a saddle he looks past their helmet.
        let seat = seat.map(|((eyes, turn, right), near)| {
            let past = if right == 0.0 && self.is_carried() { turn * PAST_HELMET } else { Vec3::ZERO };
            ((eyes + past, turn, right), near)
        });
        let hips = self.falls_at(share);
        let crossing = self.boarding.as_mut().filter(|it| it.active()).and_then(|door| {
            let car = self.cars.iter().find(|car| car.key == door.key)?;
            let phase = door.phase(share);
            if door.camera_in_car != (phase >= 0.48) {
                self.follow.face(car.heading());
                door.camera_in_car = !door.camera_in_car;
            }
            Some((&*door, car, phase))
        });
        let riding = match crossing {
            Some((door, car, _)) => door.camera_in_car.then_some(car),
            None => self.driving.and_then(|index| self.cars.get(index)),
        };
        match riding {
            Some(car) => {
                let body = &self.around.world.bodies[car.body];
                let velocity = from_physics(body.linvel());
                // Clockwise seen from above is the negative way around up.
                let yaw = -body.angvel().y;
                self.follow.driving(&self.around, (car.kind, car.body), car.shown(share), velocity, yaw, seconds);
                if let Some(((eyes, turn, _), near)) = seat.filter(|_| crossing.is_none()) {
                    self.follow.sit_in(eyes, heading_of(turn * Vec3::Z), near);
                }
            }
            None if along => {
                if let Some(((eyes, turn, _), near)) = seat {
                    self.follow.sit_in(eyes, heading_of(turn * Vec3::Z), near);
                }
            }
            None => match hips {
                Some(hips) => self.follow.falling(&self.around, hips, seconds),
                None => {
                    let (feet, _) = self.person.shown(share);
                    self.follow.walking(&self.around, feet, seconds);
                    if let Some((eyes, near)) = self.pocket.nears() {
                        self.follow.lean_in(pocket::own_eyes(feet, eyes, self.follow.aim.x), near);
                    }
                }
            },
        }
        if let Some((door, car, phase)) = crossing {
            let (place, turn) = car.shown(share);
            let target = place + turn * (door.outside + vec3(-door.side * 0.32, 0.97, 0.40));
            self.follow.boarding(&self.around, target, car.heading(), door.side, phase);
        }
        let eye = self.follow.view().eye;
        if let Some(level) = water::surface(&self.around.land, eye, self.time) {
            self.follow.stay_above(level + 0.4);
        }
    }

    /// How he goes: his legs, which take a step with every half turn, and how fast that is.
    pub fn steps(&self) -> (f32, f32) {
        (self.person.stride, self.person.pace)
    }

    pub fn view(&self) -> View {
        self.watched.or(self.finder.map(|it| it.view)).unwrap_or_else(|| self.follow.view())
    }

    /// Looks at everything from there instead of from behind the player, for pictures.
    pub fn watch(&mut self, eye: Vec3, target: Vec3) {
        let way = (target - eye).normalize_or(Vec3::NEG_Z);
        self.watched = Some(View { eye, heading: math::heading_of(way), pitch: way.y.asin(), fov: 0.96 });
    }

    /// Somebody of the story stands there, for pictures. False if nobody has that name.
    pub fn poses(&mut self, name: &str, place: Vec2, heading: f32) -> bool {
        self.streets.as_mut().is_some_and(|it| it.poses(&self.around, name, place, heading))
    }

    /// The person and the cars, as they are in this frame.
    pub fn shown(&mut self) -> Shown {
        let share = self.behind / STEP;
        let mut mesh = Mesh::default();
        let (mut people, mut movers) = (Vec::new(), Vec::new());
        let mut drawn = HashMap::new();
        let land = self.around.land.clone();
        let mut dips = Vec::new();
        let outfit = self.outfit.min(self.outfits.saturating_sub(1));
        let mut around = self.focus().0;
        // The middle of what he would hold in each hand on his feet.
        let mut hands = [None; 2];
        let mut moved = |key: u32, now: Mat4| {
            drawn.insert(key, now);
            self.drawn.get(&key).copied().unwrap_or(now)
        };
        let crossing = self.boarding.as_ref().filter(|it| it.active());
        let phase = crossing.map_or(1.0, |it| it.phase(share));
        let riding = crossing.and_then(|it| self.cars.iter().position(|car| car.key == it.key)).or(self.driving);
        self.expression.hat = self.wears_helmet();
        let on_foot = self.person.shown(share);
        let tumbles = self.body.as_ref().filter(|_| riding.is_none()).and_then(|it| self.tumbles_as(it.frame(on_foot.0, on_foot.1), share));
        if let Some((now, bones)) = tumbles
            && let Some(body) = &self.body
        {
            people.push(self.expression.wear(body.model + outfit, [now, moved(0, now)], bones));
            dips.extend(water::dips_of_person(&land, on_foot, &self.person, self.time));
            around = on_foot.0;
        } else if let Some((now, bones)) = self.rides_as().cloned()
            && let Some(body) = &self.body
        {
            people.push(self.expression.wear(body.model + outfit, [now, moved(0, now)], bones));
        } else if (riding.is_none() || self.body.is_none() && phase < 0.55) && !self.is_aboard() {
            let (feet, facing) = self.person.shown(share);
            let person = &self.person;
            if let Some(body) = &self.body {
                if let Some((now, bones)) = self.acted(body.frame(feet, facing), &body.bones) {
                    let posed = body.joints_of(&(now, bones.clone()));
                    hands = [0, 1].map(|side| body.grip(&posed, side));
                    people.push(self.expression.wear(body.model + outfit, [now, moved(0, now)], bones));
                }
            } else {
                figure::person(&mut mesh, feet, facing, person.stride, person.pace, &self.clothes);
                let frame = Mat4::from_rotation_translation(Quat::from_rotation_y(PI - facing), feet);
                let (low, high) = figure::person_box();
                movers.push(Mover { now: frame, before: moved(0, frame), low, high });
            }
            dips.extend(water::dips_of_person(&land, (feet, facing), person, self.time));
            around = feet;
        }
        let mut cars = Vec::new();
        for (index, car) in self.cars.iter().enumerate() {
            let (place, turn) = car.drawn(share);
            let (key, now) = (car.key, Mat4::from_rotation_translation(turn, place));
            if riding == Some(index) && let Some(body) = &self.body {
                let (feet, facing) = self.person.shown(share);
                let standing = body.frame(feet, facing);
                let rider = if let Some(heave) = crossing.and_then(|it| it.heaves(share)) {
                    body.heaves(car, now, &heave, standing)
                } else if let Some(shove) = crossing.and_then(|it| it.shoves(share)) {
                    body.shoves(car, now, &shove, standing)
                } else if car.kind.class == Class::Car {
                    body.driver(car, now, &self.wheel.riding, crossing.map(|it| (it, it.haul(share))), phase, standing)
                } else {
                    let (place, turn) = car.shown(share);
                    body.rider(car, [now, Mat4::from_rotation_translation(turn, place)], crossing, phase, standing)
                };
                if let Some((now, bones)) = rider {
                    people.push(self.expression.wear(body.model + outfit, [now, moved(0, now)], bones));
                }
            }
            let mut parts = car.parts();
            self.open_doors(car, &mut parts, share);
            cars.push(CarPose {
                key,
                model: car.model,
                paint: car.paint,
                now,
                before: moved(key, now),
                parts,
                dents: car.damage.dents.clone(),
                lamps: self.traffic.as_ref().filter(|_| Some(index) != self.driving).and_then(|it| it.lamps(car)).unwrap_or_else(|| car.lamps(Some(index) == self.driving)),
                shades: car.shades,
                // Whoever looks out of it does that through clear glass.
                clear: f32::from(Some(index) == self.driving && self.follow.is_within()),
            });
            if Some(index) == self.driving {
                around = place;
            }
            // The others far away make no waves that anybody could see.
            if place.distance(around) < WAVES {
                let wheels = car.wheels().map(|it| it.0);
                dips.extend(water::dips_of_car(10 * key, &land, car.kind, (place, turn), wheels, self.time));
            }
        }
        if let Some(traffic) = &self.traffic {
            cars.extend(traffic.poses(share, &mut moved));
        }
        if self.finder.is_some_and(|it| it.selfie.is_none()) || self.finder.is_none() && self.follow.is_within() {
            // The player looks out of his eyes, or stands with his back to a wall in a corner. He
            // still throws a shadow.
            people.iter_mut().for_each(|it| it.unseen = true);
            hands = [None; 2];
        }
        self.show_ride(&mut cars, &mut mesh, &mut moved);
        self.show_helmets(&mut mesh, &mut moved);
        cars.extend(self.litter.poses(share, &mut moved));
        self.drawn = drawn;
        ticket::shutter(&mut mesh, &land, vec2(around.x, around.z), self.ticket_window);
        self.moving.show(&mut mesh, &land, vec2(around.x, around.z));
        if let Some(mut story) = self.story.take() {
            story.build(self, &mut mesh, &mut movers);
            dips.extend(story.dips(&land, self.time));
            self.story = Some(story);
        }
        let mut pocket = std::mem::take(&mut self.pocket);
        pocket.build(self, hands, &mut mesh, &mut movers);
        self.pocket = pocket;
        // Behind a boat there is more to see than ahead of it.
        let around = vec2(around.x, around.z) - self.harbour.trail;
        // The deepest of them makes the longest waves.
        let deepest = dips.iter().max_by(|a, b| a.depth.total_cmp(&b.depth)).map_or(around, |it| it.middle);
        let wet = Wet {
            around,
            bed: land.water(deepest).map_or(2.0, |level| level - land.ground(deepest)),
            current: land.current(deepest),
            dips,
            sprays: std::mem::take(&mut self.splasher.thrown),
        };
        Shown { people, mesh, movers, cars, wet }
    }

    pub fn land(&self) -> &Land {
        &self.around.land
    }

    pub fn status(&self) -> Status {
        let car = self.driving.and_then(|index| self.cars.get(index));
        let share = self.behind / STEP;
        let (place, heading) = match car {
            Some(car) => {
                let (place, turn) = car.shown(share);
                (place, heading_of(turn * Vec3::Z))
            }
            None => self.person.shown(share),
        };
        Status {
            place: vec2(place.x, place.z),
            heading,
            loading: !self.started,
            driving: car.is_some(),
            speed: car.map_or(0.0, |it| it.speed.abs() * 3.6),
            reverse: car.is_some_and(|it| it.in_reverse()),
        }
    }

    /// Where the trees and rocks around the player should be grown anew, if they should.
    pub fn plants_wanted(&self) -> Option<Vec2> {
        self.around.plants_wanted(self.focus().0)
    }

    /// The trees and rocks that grow around a place, for bumping into.
    pub fn set_plants(&mut self, place: Vec2, obstacles: &[Obstacle]) {
        self.around.set_plants(place, obstacles);
        if let Some(hearing) = &mut self.hearing {
            hearing.set_trees(obstacles);
        }
    }

    /// How many colliders stand around the player.
    pub fn colliders(&self) -> usize {
        self.around.count()
    }

    /// Whether the autopilot has arrived, or given up.
    pub fn arrived(&self) -> bool {
        self.autopilot.as_ref().is_some_and(|it| it.trip.finished)
    }
}

/// What the keys or the gamepad do to a car.
fn pedals_of(controls: &Controls) -> Pedals {
    let ahead = controls.go.y;
    Pedals {
        throttle: ahead.max(0.0).max(controls.throttle),
        brake: (-ahead).max(0.0).max(controls.brake),
        steer: controls.go.x,
        handbrake: controls.space,
        smooth_steering: controls.stick,
        ..Pedals::default()
    }
}

/// The place itself if one can stand there, and otherwise the closest dry one.
fn ashore(land: &Land, place: Vec3) -> Vec3 {
    let middle = vec2(place.x, place.z);
    if land.water(middle).is_none_or(|level| level - land.ground(middle) < 0.5 * DEEP) {
        return place;
    }
    let dry = |at: Vec2| land.heights.contains(at.x, at.y) && land.water(at).is_none();
    for ring in 1..400 {
        let count = (8 + 2 * ring).min(96);
        for step in 0..count {
            let way = Vec2::from_angle(step as f32 / count as f32 * 2.0 * PI);
            let at = middle + way * (4.0 * ring as f32);
            if dry(at) {
                // A little further up, where the waves don't reach.
                let further = at + 5.0 * way;
                let at = if dry(further) { further } else { at };
                return vec3(at.x, land.ground(at), at.y);
            }
        }
    }
    place
}

/// Where somebody stands who looks around in a night club, and the street in front of it.
fn in_a_club(land: &Land, eye: Vec3) -> Option<(Vec3, Vec3)> {
    let clubs = land.settled.lots.iter().filter(|it| it.kind == BuildingKind::NightClub);
    clubs.map(studio_town::club::Stand::of).find_map(|it| {
        let feet = studio_town::club::standing(it.own(eye))?;
        Some((it.matrix().transform_point3(feet), it.origin - 4.0 * it.into))
    })
}

/// Where somebody starts on foot near a place, and where their car stands: on
/// the nearest road if there is one within 60 m, on its left lane.
fn on_foot(land: &Land, place: Vec3, facing: f32) -> (Vec3, (Vec3, f32)) {
    let flat = vec2(place.x, place.z);
    let mut found = None;
    'search: for ring in 0..=12 {
        let radius = ring as f32 * 5.0;
        let around = if ring == 0 { 1 } else { 8 + ring * 4 };
        for step in 0..around {
            let angle = step as f32 / around as f32 * 2.0 * PI;
            let at = flat + radius * Vec2::from_angle(angle);
            if let Some(near) = land.roads.at(at)
                && near.edge < 0.0
                && !land.roads.ways[near.way].river
                && !land.roads.ways[near.way].path
            {
                found = Some(near);
                break 'search;
            }
        }
    }
    let Some(near) = found else {
        let right = way_of(facing + 0.5 * PI);
        return (place, (place + right * 4.0, facing));
    };
    let road = &land.roads.ways[near.way];
    let at = road.course.at(near.along);
    // The person stands at the edge of the road, and the car on its left lane
    // a few metres along it, facing the way the person looks.
    let toward = Vec3::new(at.ahead.x, 0.0, at.ahead.y);
    let forwards = toward.dot(way_of(facing)) >= 0.0;
    let ahead = if forwards { at.ahead } else { -at.ahead };
    let side = if forwards { -1.0 } else { 1.0 };
    let edge = at.place + right_of(at.ahead) * side * (road.half - 0.6);
    let feet = Vec3::new(edge.x, at.height, edge.y);
    let there = road.course.at(beside_junctions(land, near.way, near.along, if forwards { 1.0 } else { -1.0 }));
    let lane = there.place + right_of(there.ahead) * side * (0.5 * road.half).min(1.8);
    let heading = heading_of(Vec3::new(ahead.x, 0.0, ahead.y));
    (feet, (Vec3::new(lane.x, there.height, lane.y), heading))
}

/// Where the first car stands on a road, with a scooter behind it: some metres ahead of somebody,
/// or behind them, but not where others cross.
fn beside_junctions(land: &Land, way: usize, along: f32, toward: f32) -> f32 {
    let length = land.roads.ways[way].course.length;
    let crossed: Vec<[f32; 2]> = (land.roads.junctions(way).iter())
        .filter(|it| traffic::is_open(&land.roads.ways[it.with]))
        .map(|it| [it.from as f32 - 4.0, it.to as f32 + 5.0])
        .collect();
    let free = |at: &f32| {
        let (back, front) = (at - toward * 8.0, at + toward * 3.0);
        let (low, high) = (back.min(front), back.max(front));
        low > 1.0 && high < length - 1.0 && crossed.iter().all(|it| high < it[0] || low > it[1])
    };
    let steps = (0..12).map(|it| 9.0 + 4.0 * it as f32);
    let found = steps.flat_map(|it| [it, -it]).map(|it| along + toward * it).find(free);
    found.unwrap_or(along + 9.0 * toward).clamp(0.0, length)
}

impl Play {
    /// For pictures of dents: throws the car that is driven against something unseen,
    /// at a speed in metres a second. It goes `aside` radians to the left of where it
    /// looks, against a pole or a wall. Returns what takes that away again.
    pub fn crash_test(&mut self, speed: f32, aside: f32, pole: bool) -> impl FnOnce(&mut Self) + use<> {
        self.autopilot = None;
        let obstacle = self.driving.map(|index| {
            let car = &self.cars[index];
            let (place, turn) = car.now;
            let own = Quat::from_rotation_y(aside);
            let (way, body) = (turn * own, car.kind.body);
            let reach = (own * Vec3::Z * body).abs().element_sum() + 0.35;
            let (shape, thick) = if pole {
                (ColliderBuilder::cylinder(3.0, 0.11), 0.11)
            } else {
                (ColliderBuilder::cuboid(4.0, 3.0, 0.5), 0.5)
            };
            let world = &mut self.around.world;
            world.bodies[car.body].set_linvel(to_physics(way * Vec3::Z * speed), true);
            let at = place + way * Vec3::Z * (reach + thick);
            world.insert_collider(shape.position(math::pose(at, way)).collision_groups(land::firm()), None)
        });
        move |play| {
            if let Some(obstacle) = obstacle {
                play.around.world.remove_collider(obstacle);
            }
        }
    }

    /// Where the soles of the person are.
    pub fn feet(&self) -> Vec3 {
        self.person.feet
    }

    /// One line about what the person does, for finding faults.
    pub fn tell_of_person(&self) -> String {
        self.body.as_ref().map_or_else(String::new, Body::tell)
    }

    /// One line about every car, for finding faults.
    pub fn debug(&self) -> String {
        self.cars
            .iter()
            .map(|car| {
                let body = &self.around.world.bodies[car.body];
                let contact = car.contact();
                let flat = vec2(car.now.0.x, car.now.0.z);
                let touching: Vec<u128> = self
                    .around
                    .world
                    .narrow_phase
                    .contact_pairs()
                    .filter(|it| it.has_any_active_contact())
                    .flat_map(|it| [it.collider1, it.collider2])
                    .filter_map(|it| self.around.world.colliders.get(it))
                    .filter(|it| it.parent() != Some(car.body))
                    .map(|it| it.user_data)
                    .collect();
                let pairs = format!("{touching:?}");
                let active = self.around.world.active_bodies().count();
                format!(
                    "active {active} enabled {} dynamic {} dt {} ground {:.2} pairs {} car at {:.2?} speed {:.2} linvel {:.2?} mass {:.0} sleeping {} wheels {:?} grounds {:?}",
                    body.is_enabled(),
                    body.is_dynamic(),
                    self.around.world.integration_parameters.dt,
                    self.around.land.ground(flat),
                    pairs,
                    car.now.0,
                    car.speed,
                    from_physics(body.linvel()),
                    body.mass(),
                    body.is_sleeping(),
                    contact,
                    car.grounds().map(|it| it.is_some()),
                )
            })
            .collect::<Vec<_>>()
            .join("\n")
    }
}
