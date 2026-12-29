//! The helicopter of the police. From the fourth level on one comes and flies in circles above him, or
//! above where they look for him. Roofs, bridges and tunnels hide him from it, and at night it only sees
//! what its searchlight falls on. Whoever wants to get rid of it has to get out of its sight, since hardly
//! anything on wheels is faster for long.

use std::f32::consts::{PI, TAU};

use glam::{Mat4, Quat, Vec2, Vec3, Vec3Swizzles, vec3};
use studio_assets::cars::{CarPose, Class, Dents, rotors};
use studio_core::Lamp;

use super::units::{must_be, somewhere};
use super::{Known, Out, Patrol, Police};
use crate::Play;
use crate::car::{ROTOR, TAIL};
use crate::crowd::Luck;
use crate::math::{heading_of, smoothing, turn_between, way_of};

/// From which level on it comes, and after how many seconds, from so far away.
const FROM: usize = 4;
const COMES: f32 = 8.0;
const AWAY: f32 = 420.0;
/// It flies so high above everything, and in such wide circles around him, in metres, and goes around in
/// so many seconds.
const HIGH: f32 = 40.0;
const AROUND: f32 = 30.0;
const TURN: f32 = 24.0;
/// How fast it flies at most by the level, in metres a second, and how fast it gets faster and slower.
const FAST: [f32; 2] = [32.0, 41.0];
const PUSH: f32 = 8.0;
/// From so far away it sees him by day, and at night if he is no further than that from where its light
/// falls. That moves on so fast, in metres a second, while it looks for him, over a circle that is so wide.
const SEES: f32 = 105.0;
const LIT: f32 = 8.5;
const SWEEPS: f32 = 17.0;
const COMBS: f32 = 17.0;
/// How wide its light is, in radians to every side, and how far it reaches.
const WIDE: f32 = 0.115;
const SHINES: f32 = 150.0;
/// It shoots at him only at the last level, once in so many seconds.
const SHOOTS: f32 = 0.55;
/// How bad it is to take a helicopter that belongs to somebody, and after how many seconds in it whoever
/// works there has called them.
pub(super) const STOLEN: f32 = 3.0;
const CALLED: f32 = 7.0;
/// Where its light sits, and where whoever shoots leans out, in its own frame.
const LIGHT: Vec3 = vec3(0.31, -0.92, 1.82);
const DOOR: Vec3 = vec3(-0.95, 0.30, -0.15);
/// The number that it is drawn with.
const KEY: u32 = u32::MAX - 911;

pub(super) struct Flight {
    pub place: Vec3,
    velocity: Vec3,
    heading: f32,
    /// How far its nose points down, and how far it leans to its right, in radians.
    leans: Vec2,
    turned: f32,
    /// How far around him it is, and where its light falls.
    around: f32,
    spot: Vec3,
    /// Where it looks for him, for how many seconds it still does once it is there, and whether it has not
    /// looked yet where he must be.
    goal: Vec2,
    looks: f32,
    trails: bool,
    shoots: f32,
}

impl Flight {
    fn sets_off(play: &Play, known: &Known, luck: &mut Luck) -> Self {
        let from = known.middle + Vec2::from_angle(luck.between(0.0, TAU)) * AWAY;
        let place = vec3(from.x, play.land().ground(from).max(known.place.y) + 1.6 * HIGH, from.y);
        let to = (known.place - place).with_y(0.0).normalize_or(Vec3::Z);
        let spot = vec3(from.x, play.land().ground(from), from.y);
        Self { place, velocity: to * FAST[0], heading: heading_of(to), leans: Vec2::ZERO, turned: 0.0, around: 0.0, spot, goal: known.middle, looks: 0.0, trails: true, shoots: 3.0 }
    }

    /// Whether it sees him there.
    pub fn sees(&self, play: &Play, feet: Vec3) -> bool {
        let far = self.place.distance(feet);
        // Nobody overlooks another helicopter in the air, with its lamps on.
        let lit = !play.dark || play.flies() || self.spot.distance(feet) < LIT;
        far < SEES && lit && play.around.land.roads.tunnel_at(feet + Vec3::Y).is_none() && play.is_clear(self.place - Vec3::Y * 1.6, feet)
    }

    fn turn(&self) -> Quat {
        Quat::from_rotation_y(PI - self.heading) * Quat::from_rotation_x(self.leans.x) * Quat::from_rotation_z(self.leans.y)
    }

    fn go_on(&mut self, play: &Play, known: &Known, luck: &mut Luck, seconds: f32) {
        self.turned = (self.turned + TAU * ROTOR * seconds) % (TAU * 1000.0);
        self.around = (self.around + TAU / TURN * seconds) % TAU;
        let land = play.land();
        let here = self.place.xz();
        if known.seen {
            (self.looks, self.trails) = (0.0, true);
        } else if self.looks <= 0.0 || self.goal.distance(known.middle) > known.reach {
            let first = std::mem::take(&mut self.trails);
            self.looks = if first { 10.0 } else { luck.between(4.0, 8.0) };
            self.goal = if first { must_be(known) } else { known.middle.lerp(somewhere(known, luck), 0.7) };
        } else if here.distance(self.goal) < 2.0 * AROUND {
            self.looks -= seconds;
        }
        // Around him, or around where it looks, or far away once it is over.
        let middle = if known.seen { known.place.xz() + known.velocity * 0.8 } else { self.goal };
        let to = if known.over { here + (here - known.place.xz()).normalize_or(Vec2::X) * 200.0 } else { middle + Vec2::from_angle(self.around) * AROUND };
        let ahead = here + self.velocity.xz() * 1.6;
        let ground = [here, ahead, to].into_iter().map(|it| land.ground(it).max(land.sea.unwrap_or(f32::MIN))).fold(f32::MIN, f32::max);
        // Houses below it as well, as far as they are there.
        let below = play.surface_below(self.place).map_or(ground, |it| it.y);
        // Whoever flies himself is followed up there, a little above him.
        let follows = if known.seen && known.flies { known.place.y - 0.55 * HIGH } else { f32::MIN };
        let level = ground.max(below - 0.45 * HIGH).max(follows) + HIGH * if known.over { 1.8 } else { 1.0 };
        let fast = FAST[known.level.clamp(FROM, 5) - FROM];
        let flat = ((to - here) * 0.55 + if known.seen { known.velocity } else { Vec2::ZERO }).clamp_length_max(fast);
        let wish = vec3(flat.x, ((level - self.place.y) * 0.6).clamp(-7.0, 9.0), flat.y);
        let push = ((wish - self.velocity) * 1.4).clamp_length_max(PUSH);
        self.velocity += push * seconds;
        self.place += self.velocity * seconds;
        // Its nose leads the way while it is fast, and else it looks at him.
        let going = self.velocity.xz();
        let looks_to = if going.length() > 11.0 { going } else { self.spot.xz() - self.place.xz() };
        let facing = heading_of(vec3(looks_to.x, 0.0, looks_to.y).normalize_or(way_of(self.heading)));
        let turns = (1.6 * turn_between(self.heading, facing)).clamp(-1.0, 1.0);
        self.heading += turns * seconds;
        let nose = way_of(self.heading);
        let right = vec3(-nose.z, 0.0, nose.x);
        let leans = Vec2::new(0.007 * self.velocity.dot(nose) + 0.028 * push.dot(nose), 0.036 * push.dot(right) + 0.010 * turns * going.length());
        self.leans += (leans.clamp(Vec2::splat(-0.34), Vec2::splat(0.34)) - self.leans) * smoothing(seconds, 0.45);
        // Its light goes to him at once, and else over the ground.
        let sweep = self.goal + Vec2::from_angle(2.7 * self.around) * COMBS * (4.0 * self.around).sin();
        let shines = if known.seen { known.place } else { vec3(sweep.x, land.ground(sweep), sweep.y) };
        let moves = shines - self.spot;
        self.spot += moves.clamp_length_max(if known.seen { 3.0 * SWEEPS + known.velocity.length() } else { SWEEPS } * seconds);
        if self.spot.distance(self.place) > SHINES {
            self.spot = self.place - Vec3::Y * HIGH + nose * 12.0;
        }
    }

    fn shown(&self) -> Patrol {
        Patrol { out: Out::Helicopter, place: self.place.xz(), heading: self.heading }
    }
}

impl Police {
    /// Sends the helicopter, lets it fly, and lets it leave.
    pub(super) fn tend_flight(&mut self, play: &mut Play, known: &Known, seconds: f32) {
        let wanted = !known.over && known.level >= FROM;
        match &mut self.flight {
            None if wanted && play.has_helicopter() => {
                self.takes_off += seconds;
                if self.takes_off > COMES {
                    self.flight = Some(Flight::sets_off(play, known, &mut self.luck));
                }
            }
            None => self.takes_off = 0.0,
            Some(it) => {
                it.go_on(play, known, &mut self.luck, seconds);
                if known.over && it.place.distance(known.place) > AWAY {
                    self.flight = None;
                    return;
                }
                it.shoots = if known.level == 5 && known.seen && !known.gives_up() { it.shoots - seconds } else { 1.5 };
                let near = it.place.distance(known.place) < 85.0;
                if it.shoots <= 0.0 && near && it.sees(play, known.place) {
                    it.shoots = SHOOTS * self.luck.between(0.7, 1.4);
                    let from = it.place + it.turn() * DOOR;
                    self.shoots(play, from, known);
                }
            }
        }
    }

    /// Whoever flies above him sees him there.
    pub(super) fn sees_from_above(&self, play: &Play, feet: Vec3) -> bool {
        self.flight.as_ref().is_some_and(|it| it.sees(play, feet))
    }

    pub(super) fn flown(&self) -> Option<Patrol> {
        self.flight.as_ref().map(Flight::shown)
    }

    /// The number of a helicopter that he has taken, once somebody tells them of it.
    pub(super) fn misses_helicopter(&mut self, play: &Play, seconds: f32) -> Option<u32> {
        let car = play.driving.map(|it| &play.cars[it]).filter(|it| it.kind.class == Class::Aircraft)?;
        let before = self.stolen.filter(|it| it.0 == car.key).map_or(CALLED, |it| it.1);
        // Once they know of it, they do not hear of it again.
        self.stolen = Some((car.key, before - seconds));
        (before > 0.0 && before <= seconds).then_some(car.key)
    }
}

impl Play {
    /// The make of their helicopter, if there is one.
    fn has_helicopter(&self) -> bool {
        self.makes.iter().any(|it| it.kind.class == Class::Aircraft && it.kind.police)
    }

    /// Whether he is in the air with a helicopter.
    pub(crate) fn flies(&self) -> bool {
        self.driving.is_some_and(|it| self.cars[it].is_airborne())
    }

    /// Where it is, and how fast it flies there, for whoever hears it.
    pub(crate) fn overhead(&self) -> Option<(Vec3, Vec3)> {
        self.police.flight.as_ref().map(|it| (it.place + Vec3::Y * 2.5, it.velocity))
    }

    /// Draws it.
    pub(crate) fn show_flight(&self, cars: &mut Vec<CarPose>, moved: &mut dyn FnMut(u32, Mat4) -> Mat4) {
        let Some(it) = &self.police.flight else { return };
        let Some(make) = self.makes.iter().find(|it| it.kind.class == Class::Aircraft && it.kind.police) else { return };
        // Between two frames of the physics it is as far as the picture is.
        let now = Mat4::from_rotation_translation(it.turn(), it.place);
        cars.push(CarPose {
            key: KEY,
            model: make.model,
            paint: make.kind.paints[0],
            now,
            before: moved(KEY, now),
            parts: rotors(&make.parts, it.turned, it.turned * TAIL),
            dents: Dents::none(-make.kind.body, make.kind.body),
            lamps: [1.0, 1.0, 0.0, 0.0],
            shades: 0.0,
            clear: 0.0,
            burnt: Vec2::ZERO,
            siren: 1.0,
        });
    }

    /// Its searchlight, which only burns at night.
    pub(crate) fn searchlight(&self) -> Option<Lamp> {
        let it = self.police.flight.as_ref()?;
        let from = it.place + it.turn() * LIGHT;
        let way = (it.spot + Vec3::Y * 0.8 - from).normalize_or(Vec3::NEG_Y);
        Some(Lamp { cone: Some((way, WIDE)), starts: 0.0, ends: 2.0, haze: 1.0, ..Lamp::new(from, Lamp::WHITE * 26.0, SHINES) })
    }
}
