//! For the film, Rafael drives a car along the road by himself. The autopilot does it for him,
//! from wherever on the way the next shot begins.

use glam::{Quat, Vec2, Vec3, vec2, vec3};

use super::place::Frame;
use crate::body::Riding;
use crate::math::{from_physics, heading_of, smoothing, to_physics};
use crate::{Autopilot, Play, STEP};

/// How he sits at the wheel.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct AtWheel {
    pub riding: Riding,
    /// He leans on the wheel with his forehead, and how far he does that now, from 0 to 1.
    pub bows: bool,
    bow: f32,
    /// How fast the car was a moment ago.
    speed: f32,
}

/// So far he leans ahead then, and so far down he looks, in radians.
const BOWS: (f32, f32) = (0.60, -0.62);

/// Between the eyes of whoever sits at a wheel, above the middle of the body of the car, if
/// nobody has been drawn there yet.
const HEAD: Vec3 = vec3(0.0, 0.6, 0.0);
/// As far as he looks out for others on his lane, and how far to both sides they are in his way.
const SEES: f32 = 70.0;
const ASIDE: f32 = 1.9;

impl Play {
    /// He drives a car all the way from one place to another. Returns whether there is one.
    pub(super) fn drive_along(&mut self, key: u32, from: Vec3, to: Vec2) -> bool {
        let Some(route) = self.way_between(from, to).filter(|it| !it.legs.is_empty()) else { return false };
        let whole = route.total();
        self.sit_in(key);
        self.autopilot = Some(Autopilot::new(route, "the story"));
        self.drive_on_from(whole, false)
    }

    /// The car that he drives is so many metres before the end of its way. As long as the road
    /// is still made there it only waits, and then it rolls on as fast as one drives there.
    pub(super) fn drive_on_from(&mut self, left: f32, rolls: bool) -> bool {
        let (Some(pilot), Some(index)) = (&mut self.autopilot, self.driving) else { return false };
        let roads = &self.around.land.roads;
        let Some((place, heading)) = pilot.route.before_end(roads, left) else { return false };
        pilot.go_on_from(left);
        let speed = if rolls { pilot.pace(roads, 0.0) } else { 0.0 };
        self.park(self.cars[index].key, Frame::standing(place, heading));
        self.hangs = !rolls;
        let car = &mut self.cars[index];
        car.speed = speed;
        if let Some(body) = self.around.world.bodies.get_mut(car.body) {
            body.set_linvel(to_physics(car.now.1 * Vec3::Z * speed), true);
        }
        self.person.put(place, heading);
        self.around.ground_now(place);
        self.around.follow(&[place]);
        if let Some(streets) = &mut self.streets {
            streets.begin_anew();
        }
        // Nothing has moved there: it is another picture.
        self.drawn.clear();
        true
    }

    /// His head turns to what he looks at, as far as somebody does that who drives, or back to
    /// the road. Bends push him outwards, and the brakes ahead.
    pub(crate) fn sit_at_wheel(&mut self, seconds: f32) {
        let head = self.head_at_wheel();
        let Some((car, head)) = self.driving.and_then(|it| self.cars.get(it)).zip(head) else {
            self.wheel = AtWheel::default();
            return;
        };
        let turns = -from_physics(self.around.world.bodies[car.body].angvel()).y;
        let own = car.now.1.inverse();
        let looks = self.expression.watches.map_or(Vec2::ZERO, |it| {
            let way = own * (it - head.place);
            let looks = vec2(way.x.atan2(way.z), way.y.atan2(way.x.hypot(way.z)));
            (0.85 * looks).clamp(vec2(-1.15, -0.55), vec2(1.15, 0.35))
        });
        let it = &mut self.wheel;
        it.bow += (f32::from(it.bows) - it.bow) * smoothing(seconds, 0.45);
        // Nobody notices what a cut to somewhere else does to the speed.
        let pushes = ((car.speed - it.speed) / seconds.max(1e-3)).clamp(-9.0, 9.0);
        it.speed = car.speed;
        let sways = vec2(-0.030 * pushes, 0.026 * turns * car.speed).clamp(Vec2::splat(-0.14), Vec2::splat(0.14));
        let sways = sways + Vec2::X * BOWS.0 * it.bow;
        it.riding.sways += (sways - it.riding.sways) * smoothing(seconds, 0.24);
        let looks = looks.lerp(vec2(0.0, BOWS.1), it.bow);
        it.riding.looks += (looks - it.riding.looks) * smoothing(seconds, 0.17);
    }

    /// How many metres are left on that way.
    pub fn left_to_drive(&self) -> Option<f32> {
        self.autopilot.as_ref().map(Autopilot::left)
    }

    /// Somebody of the traffic is so many metres ahead of the car that drives by itself, on the
    /// same lane.
    pub(crate) fn room_ahead(&self) -> Option<f32> {
        self.autopilot.as_ref()?;
        let car = &self.cars[self.driving?];
        let ahead = car.now.1 * Vec3::Z;
        let ahead = vec2(ahead.x, ahead.z).normalize_or(Vec2::Y);
        let away = |place: Vec3, half: f32| {
            let by = place - car.now.0;
            let flat = vec2(by.x, by.z);
            let on = flat.dot(ahead);
            // Further away it may still be on the lane beyond a bend, or not any more.
            let near = flat.perp_dot(ahead).abs() < ASIDE && (0.0..SEES).contains(&on) && by.y.abs() < 4.0;
            near.then_some(on - half - car.kind.body.z)
        };
        let others = self.traffic.iter().flat_map(|it| it.vehicles());
        others.filter_map(|it| away(it.place(), it.kind.body.z)).min_by(f32::total_cmp)
    }

    /// Between his eyes while he sits at a wheel, and where the car goes: as he sat there when he
    /// was drawn last, in the car as it stands now.
    pub(super) fn head_at_wheel(&self) -> Option<Frame> {
        let car = &self.cars[self.driving?];
        let (place, turn) = car.shown((self.behind / STEP).clamp(0.0, 1.0));
        let own = self.drawn.get(&car.key).zip(self.head()).map(|(then, (eyes, _))| then.inverse().transform_point3(eyes));
        let own = own.filter(|it| it.length() < 3.0).unwrap_or(HEAD);
        Some(Frame { place: place + turn * own, turn: Quat::from_rotation_y(std::f32::consts::PI - heading_of(turn * Vec3::Z)) })
    }
}
