//! Everything on wheels as others see it who have to mind it: a box on the ground that
//! goes somewhere.

use glam::{Vec2, Vec3, vec2};
use studio_core::right_of;

#[derive(Clone, Copy, Debug)]
pub struct Rolling {
    /// The number of the car.
    pub key: u32,
    pub place: Vec2,
    /// How high the ground is below it.
    pub level: f32,
    pub velocity: Vec2,
    pub ahead: Vec2,
    /// Half its width and half its length.
    pub half: Vec2,
    /// How fast it turns to the right, in radians a second.
    pub turns: f32,
    /// Whoever drives it brakes for people.
    pub minds: bool,
}

/// Whoever walks along it is so far away from it, and goes around it that far from its corners, in metres.
const BESIDE: f32 = 0.22;
const AROUND: f32 = 0.52;

/// Where somebody on foot goes first who wants to get from one place to another one: straight there, or to a
/// corner of what stands in the way, on the shortest way around all of that.
pub fn past(cars: &[Rolling], from: Vec2, to: Vec2) -> Vec2 {
    let clear = |a: Vec2, b: Vec2| !cars.iter().any(|it| it.blocks(a, b));
    if clear(from, to) {
        return to;
    }
    // From the end of the way back to its beginning, and always on from whichever corner is closest to the end.
    let free = |it: &Vec2| cars.iter().all(|car| car.out(*it, BESIDE).is_none());
    let mut open: Vec<(Vec2, f32)> = (cars.iter().flat_map(Rolling::corners).filter(free))
        .map(|it| (it, if clear(it, to) { it.distance(to) } else { f32::INFINITY }))
        .collect();
    let mut best = (to, f32::INFINITY);
    while let Some(index) = (0..open.len()).min_by(|a, b| open[*a].1.total_cmp(&open[*b].1)) {
        let (corner, left) = open.swap_remove(index);
        if left.is_infinite() {
            break;
        }
        // Whoever has got to a corner goes on to the next one, which is no further away from the end.
        let whole = from.distance(corner) + left;
        if whole < best.1 - 0.01 && clear(from, corner) {
            best = (corner, whole);
        }
        for it in &mut open {
            let whole = it.0.distance(corner) + left;
            if whole < it.1 && clear(it.0, corner) {
                it.1 = whole;
            }
        }
    }
    best.0
}

impl Rolling {
    /// Where it is after so many seconds, if it goes on like this.
    pub fn after(&self, seconds: f32) -> Self {
        let ahead = Vec2::from_angle(self.turns * seconds).rotate(self.ahead);
        Self { place: self.place + self.velocity * seconds, ahead, ..*self }
    }

    /// Whether two of them are in each other, or closer to each other than `apart`.
    pub fn meets(&self, other: &Self, apart: f32) -> bool {
        if (self.level - other.level).abs() > 1.4 {
            return false;
        }
        let axes = [self.ahead, right_of(self.ahead), other.ahead, right_of(other.ahead)];
        let between = other.place - self.place;
        axes.iter().all(|&axis| between.dot(axis).abs() < self.reach(axis) + other.reach(axis) + apart)
    }

    /// Half of how long it is along an axis.
    pub fn reach(&self, axis: Vec2) -> f32 {
        self.half.y * self.ahead.dot(axis).abs() + self.half.x * right_of(self.ahead).dot(axis).abs()
    }

    /// The shortest way out of it for something round that is in it.
    pub fn out(&self, place: Vec2, radius: f32) -> Option<Vec2> {
        let right = right_of(self.ahead);
        let own = vec2((place - self.place).dot(right), (place - self.place).dot(self.ahead));
        let nearest = own.clamp(-self.half, self.half);
        let away = own - nearest;
        let own = if away != Vec2::ZERO {
            // Outside of it, or next to one of its corners.
            let far = away.length();
            if far >= radius {
                return None;
            }
            away * ((radius - far) / far)
        } else {
            // Inside: out by its closest side.
            let left = self.half - own.abs();
            if left.x < left.y {
                vec2((left.x + radius).copysign(own.x), 0.0)
            } else {
                vec2(0.0, (left.y + radius).copysign(own.y))
            }
        };
        Some(right * own.x + self.ahead * own.y)
    }

    /// Where a place is as seen from it: to its right, and ahead of its middle. Whoever touches it stands
    /// right beside it.
    fn beside(&self, at: Vec2) -> Vec2 {
        let own = vec2((at - self.place).dot(right_of(self.ahead)), (at - self.place).dot(self.ahead));
        let near = self.half + BESIDE;
        let left = near - own.abs();
        match (left.x > 0.0 && left.y > 0.0, left.x < left.y) {
            (false, _) => own,
            (true, true) => vec2((near.x + 0.01).copysign(own.x), own.y),
            (true, false) => vec2(own.x, (near.y + 0.01).copysign(own.y)),
        }
    }

    /// Whether it stands in the way of whoever walks straight on from one place to another one.
    pub(crate) fn blocks(&self, from: Vec2, to: Vec2) -> bool {
        let (from, near) = (self.beside(from), self.half + BESIDE);
        let way = self.beside(to) - from;
        let span = |a: f32, way: f32, near: f32| {
            if way.abs() < 1e-4 {
                return if a.abs() < near { (0.0, 1.0) } else { (1.0, 0.0) };
            }
            let (one, two) = ((-near - a) / way, (near - a) / way);
            (one.min(two), one.max(two))
        };
        let (x, y) = (span(from.x, way.x, near.x), span(from.y, way.y, near.y));
        x.0.max(y.0).max(0.0) < x.1.min(y.1).min(1.0)
    }

    /// Where one goes around it.
    fn corners(&self) -> [Vec2; 4] {
        let (right, ahead) = (right_of(self.ahead) * (self.half.x + AROUND), self.ahead * (self.half.y + AROUND));
        [right + ahead, ahead - right, -right - ahead, right - ahead].map(|it| self.place + it)
    }

    /// How fast it moves at a place on it.
    pub fn at(&self, place: Vec2) -> Vec2 {
        self.velocity + right_of(place - self.place) * self.turns
    }
}

/// A wheel as somebody feels it who lies on the road: a disc that stands on the ground.
#[derive(Clone, Copy, Debug)]
pub struct Tread {
    /// Its middle, the way in which it rolls, and its axle, which points to the left.
    pub middle: Vec3,
    pub ahead: Vec3,
    pub axle: Vec3,
    pub radius: f32,
    /// Half its width.
    pub half: f32,
    pub velocity: Vec3,
}

impl Tread {
    /// By how much it has to rise to get over something round between two places, which is
    /// so thick, and where it touches that.
    pub fn lift(&self, [a, b]: [Vec3; 2], thick: f32) -> Option<(f32, Vec3)> {
        let [from, to] = [a - self.middle, b - self.middle];
        let reach = self.radius + thick;
        if from.length().min(to.length()) > reach + self.half + from.distance(to) {
            return None;
        }
        // Only what lies between its two sides.
        let wide = self.half + 0.4 * thick;
        let (x, y) = (from.dot(self.axle), to.dot(self.axle));
        let (mut first, mut last) = (0.0_f32, 1.0_f32);
        if (y - x).abs() > 1e-4 {
            let (one, two) = ((-wide - x) / (y - x), (wide - x) / (y - x));
            (first, last) = (first.max(one.min(two)), last.min(one.max(two)));
        } else if x.abs() > wide {
            return None;
        }
        if first > last {
            return None;
        }
        // The closest to below its middle, and both ends.
        let (p, q) = (from.dot(self.ahead), to.dot(self.ahead));
        let below = if (q - p).abs() > 1e-4 { (-p / (q - p)).clamp(first, last) } else { first };
        let up = self.ahead.cross(self.axle).normalize_or(Vec3::Y);
        let lifts = [first, below, last].map(|share| {
            let at = from.lerp(to, share);
            let far = at.dot(self.ahead);
            let high = (reach * reach - far * far).max(0.0).sqrt();
            (if far.abs() < reach { at.dot(up) + high } else { 0.0 }, self.middle + at)
        });
        lifts.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).filter(|it| it.0 > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whoever_wants_to_the_other_side_of_a_car_goes_around_it() {
        let (place, ahead, half) = (vec2(10.0, 5.0), vec2(0.6, 0.8), vec2(0.9, 2.2));
        let car = Rolling { key: 1, place, level: 0.0, velocity: Vec2::ZERO, ahead, half, turns: 0.0, minds: false };
        let right = right_of(ahead);
        let door = place - right * 1.4 + ahead * 0.3;
        for start in [right * 1.2, right * 1.0 - ahead * 2.0, right * 3.0 + ahead * 4.0, ahead * 2.5, ahead * -2.4] {
            let (mut at, mut walked) = (place + start, 0.0);
            while at.distance(door) > 0.05 && walked < 14.0 {
                at += (past(&[car], at, door) - at).clamp_length_max(0.05);
                walked += 0.05;
                assert!(car.out(at, 0.05).is_none(), "through the car at {at}");
            }
            assert!(at.distance(door) < 0.06, "from {start} he only gets to {at}");
        }
    }

    #[test]
    fn whoever_stands_between_several_cars_finds_the_way_out() {
        let car = |x: f32, z: f32, ahead: Vec2| Rolling { key: 1, place: vec2(x, z), level: 0.0, velocity: Vec2::ZERO, ahead, half: vec2(0.9, 2.2), turns: 0.0, minds: false };
        // Three sides of a yard, which is only open to the south.
        let cars = [car(-2.6, 0.0, Vec2::Y), car(2.6, 0.0, Vec2::Y), car(0.0, -2.6, Vec2::X)];
        let (goal, mut at, mut walked) = (vec2(0.5, -6.0), Vec2::ZERO, 0.0);
        while at.distance(goal) > 0.05 && walked < 25.0 {
            at += (past(&cars, at, goal) - at).clamp_length_max(0.05);
            walked += 0.05;
            assert!(cars.iter().all(|it| it.out(at, 0.05).is_none()), "through a car at {at}");
        }
        assert!(at.distance(goal) < 0.06, "he only gets to {at}");
    }

    #[test]
    fn a_wheel_rises_over_what_lies_below_it() {
        let wheel = Tread { middle: Vec3::Y * 0.3, ahead: Vec3::Z, axle: Vec3::X, radius: 0.3, half: 0.1, velocity: Vec3::ZERO };
        let rod = |x: [f32; 2], z: f32| wheel.lift([Vec3::new(x[0], 0.1, z), Vec3::new(x[1], 0.1, z)], 0.1).map_or(0.0, |it| it.0);
        // By all of its thickness right below, less before that, and not at all beside it.
        assert!((rod([-0.5, 0.5], 0.0) - 0.2).abs() < 1e-4);
        assert!((0.05..0.15).contains(&rod([-0.5, 0.5], 0.2)));
        assert_eq!(rod([-0.5, 0.5], 0.5), 0.0);
        assert_eq!(rod([0.2, 0.6], 0.0), 0.0);
        assert!(rod([0.05, 0.6], 0.0) > 0.19);
    }

    fn car(x: f32, y: f32, ahead: Vec2) -> Rolling {
        let half = vec2(0.9, 2.1);
        Rolling { key: 0, place: vec2(x, y), level: 0.0, velocity: ahead * 10.0, ahead, half, turns: 0.0, minds: false }
    }

    #[test]
    fn boxes_meet_when_they_touch_and_push_out_whoever_is_in_them() {
        let one = car(0.0, 0.0, Vec2::Y);
        // Side by side, nose to tail, and across.
        assert!(!one.meets(&car(1.95, 0.0, Vec2::Y), 0.1) && one.meets(&car(1.85, 0.0, Vec2::Y), 0.1));
        assert!(!one.meets(&car(0.0, 4.35, Vec2::Y), 0.1) && one.meets(&car(0.0, 4.25, Vec2::Y), 0.1));
        assert!(!one.meets(&car(0.0, 3.05, Vec2::X), 0.0) && one.meets(&car(0.0, 2.95, Vec2::X), 0.0));
        // In a second it is ten metres further.
        assert!(one.after(1.0).meets(&car(0.0, 12.0, Vec2::X), 0.0));

        for (place, way) in [
            (vec2(0.7, 0.3), vec2(0.5, 0.0)),
            (vec2(-1.1, 0.3), vec2(-0.1, 0.0)),
            (vec2(0.1, 2.0), vec2(0.0, 0.4)),
        ] {
            let out = one.out(place, 0.3).expect("a way out");
            assert!(out.distance(way) < 1e-4, "{place} goes {out} and not {way}");
            assert!(one.out(place + out * 1.001, 0.3).is_none());
        }
        assert!(one.out(vec2(1.21, 0.0), 0.3).is_none());
    }
}
