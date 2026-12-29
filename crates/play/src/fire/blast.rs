//! What an explosion does, of a car or of a grenade: it throws everybody close by, on their feet or on whatever
//! they ride, pushes and dents the cars around it, lets those right beside it blow up a moment later, and tears
//! loose parts off the car itself. Drivers who are further away race off.

use super::*;
use crate::water::{Splasher, Spray, Stuff};

/// How far it throws whoever stands on their feet and whoever rides something, who falls more easily, and
/// how far it pushes cars, in metres from where the car or somebody ends.
const THROWS: f32 = 10.0;
const UNSEATS: f32 = 14.0;
const PUSHES: f32 = 10.0;
/// So close to it drivers brake for a moment, in metres, and up to so far away they want to get away from there.
const STARTLES: f32 = 17.0;
const HEARD: f32 = 95.0;
/// What stands with no more than so many metres between it and the exploding car explodes as well, so many
/// seconds later, and up to so many follow the first one like that. The next one after those burns first,
/// as any car does. Whatever is further away does not.
const CATCHES: f32 = 2.3;
const NEXT: [f32; 2] = [0.10, 0.33];
const LINKS: u32 = 5;
/// What a grenade does to whatever stands no further from it than the first number, in metres: that goes up so many
/// seconds later. Right beside it the tank is torn open. A little further away the car burns first, and whoever is
/// quick gets out of it.
const TEARS: [(f32, [f32; 2]); 2] = [(4.2, [0.03, 0.14]), (6.8, [2.4, 4.6])];
/// How fast it throws whoever stands right beside it and pushes a car of 1200 kg there, how fast
/// that would have had to hit a wall to be dented as much, and how fast the exploding car itself
/// goes up, all in metres a second.
const FLIES: f32 = 9.5;
const SHOVES: f32 = 5.5;
const DENTS: f32 = 13.0;
const LIFTS: f32 = 5.0;
/// Those that go up within so many seconds after a large ball of fire and no further than so many metres
/// away share it with that one, and have only a smaller one of their own.
const SHARES: (f32, f32) = (1.2, 8.5);
const SMALL: f32 = 0.52;
/// How large the ball of fire of something is that has no fuel in it, and how much dust it throws up.
const DRY: f32 = 0.42;
const DUST: usize = 26;
/// How much burning fuel it leaves around it, and for how long the last of it burns, in seconds.
const PUDDLES: usize = 5;
const FUEL: [f32; 2] = [5.0, 13.0];
/// What the next car has suffered from an explosion never adds up to more than this, or one of
/// them would set the whole street on fire after all.
pub(super) const SPARED: f32 = 0.8;
/// How bad it is for somebody, as if a car had hit them at so many metres a second: whom it only just
/// reaches, and who is right beside it. Whoever rides something wears a helmet.
const HURTS: [f32; 2] = [5.0, 17.0];
/// How many black marks on the ground there are at most. The oldest makes room for a new one.
const MARKS: usize = 12;

/// An explosion while it happens: where, and how strong, which is 1 for that of a car.
#[derive(Clone, Copy)]
struct Bang {
    at: Vec3,
    strong: f32,
}

impl Bang {
    /// How fast it throws somebody whose chest is there and whom it reaches within so many metres, how fast
    /// they turn, and how much of it gets to them, from 0 to 1.
    fn throws(&self, chest: Vec3, reach: f32) -> Option<(Vec3, Vec3, f32)> {
        let away = self.at.distance(chest) - 0.7;
        let share = 1.0 - (away / (reach * self.strong.sqrt())).clamp(0.0, 1.0);
        if share <= 0.0 {
            return None;
        }
        let out = (chest - self.at).with_y(0.0).normalize_or(Vec3::X);
        let fast = FLIES * self.strong.sqrt() * (0.35 + 0.65 * share);
        Some((out * 0.85 * fast + Vec3::Y * 0.52 * fast, Vec3::Y.cross(out) * 0.30 * fast, share))
    }

    /// How much room there is between another car and the one that explodes, which reaches so far to its
    /// sides, up and ahead from `own`.
    fn room(&self, car: &Car, (own, half): ((Vec3, Quat), Vec3)) -> f32 {
        let (place, turn) = car.now;
        let inside = turn.inverse() * (self.at - place);
        let nearest = inside.clamp(-car.kind.body, car.kind.body);
        // From there back to what is closest of the car that explodes.
        let back = own.1.inverse() * (place + turn * nearest - own.0);
        back.distance(back.clamp(-half, half))
    }

    /// Pushes another car away. Returns what its metal has to take in, if it feels anything of it.
    fn shakes(&self, around: &mut Surroundings, car: &Car) -> Option<Blow> {
        let (place, turn) = car.now;
        let inside = turn.inverse() * (self.at - place);
        let nearest = inside.clamp(-car.kind.body, car.kind.body);
        let share = self.strong * (1.0 - inside.distance(nearest) / PUSHES).max(0.0).powf(1.4);
        if share <= 0.0 || car.kind.class == Class::Boat {
            return None;
        }
        let out = (place - self.at).with_y(0.0).normalize_or(Vec3::X);
        // A heavy one hardly moves.
        let speed = SHOVES * share * (1200.0 / car.kind.mass).clamp(0.4, 1.6);
        if let Some(body) = around.world.bodies.get_mut(car.body) {
            let push = (out + Vec3::Y * 0.4) * speed * car.kind.mass;
            // Low on the side that it comes from, which goes up a little.
            let there = place + turn * vec3(nearest.x, 0.3 * nearest.y, nearest.z);
            body.apply_impulse_at_point(to_physics(0.5 * push), to_physics(there), true);
            body.apply_impulse(to_physics(0.5 * push), true);
        }
        let fast = DENTS * share;
        Some(Blow {
            at: nearest,
            along: [nearest.z - 0.5, nearest.z + 0.5],
            into: (turn.inverse() * out).normalize_or(Vec3::X),
            energy: 0.5 * car.kind.mass * fast * fast,
            press: 0.0,
            slides: 0.0,
        })
    }
}

/// Bends the metal of a car on the side that an explosion has pressed against.
fn press(around: &mut Surroundings, car: &mut Car, blow: &Blow) {
    let Some(shape) = around.world.colliders.get(car.collider).map(|it| it.shared_shape().clone()) else { return };
    let hull = |from: Vec3, way: Vec3, most: f32| {
        let ray = Ray::new(to_physics(from), to_physics(way));
        shape.cast_ray(&Pose::IDENTITY, &ray, most, true)
    };
    // The air presses on all of that side alike.
    let air = |_: Vec3, _: Vec3, _: f32| Some(0.5);
    let (harm, hits) = (car.damage.harm, car.damage.hits);
    car.damage.strike(blow, &hull, &air);
    (car.damage.harm, car.damage.hits) = (car.damage.harm.min(SPARED).max(harm), hits);
    car.fit_shape(around);
}

impl Play {
    /// It blows up: what is loose flies off it, everybody close by is thrown away from it, and so is
    /// whoever still sits in it.
    pub(super) fn explode(&mut self, index: usize) {
        let here = self.focus().0;
        let car = &mut self.cars[index];
        let (key, (place, turn), half, link) = (car.key, car.now, car.kind.body, car.fire.link);
        let bang = Bang { at: place, strong: if car.kind.class == Class::Scooter { 0.5 } else { 1.0 } };
        let strong = bang.strong;
        car.fire.stage = Stage::Burnt { since: 0.0 };
        car.locked = true;
        car.damage.burst();
        // The tank is at its back, on its left, and that goes up first.
        let up = Vec3::Y * LIFTS * strong.sqrt() * self.splasher.between(0.85, 1.15);
        let tips = turn * vec3(self.splasher.between(0.7, 1.4), self.splasher.between(-0.5, 0.5), self.splasher.between(0.3, 1.1));
        if let Some(body) = self.around.world.bodies.get_mut(car.body) {
            body.set_linvel(body.linvel() + to_physics(up), true);
            body.set_angvel(body.angvel() + to_physics(tips), true);
        }
        let moves = Motion::of(&self.around, car.body);
        let mut news = std::mem::take(&mut car.damage.news);
        news.push(News::Crash { at: vec3(0.0, 0.0, 0.2 * half.z), speed: 26.0 * strong });
        for &it in &news {
            if let News::Off { part } = it {
                let out = (car.damage.parts[part].middle() - Vec3::Y * 0.6 * half.y).normalize_or(Vec3::Y);
                // A wheel goes further along the ground than into the air, and rolls away.
                let is_wheel = matches!(car.damage.parts[part].role, Role::Wheel(_));
                let steep = if is_wheel { [2.0, 5.0] } else { [4.5, 10.5] };
                let flies = turn * out * self.splasher.between(4.0, 9.5) + Vec3::Y * self.splasher.between(steep[0], steep[1]);
                let wild = |splasher: &mut Splasher| splasher.between(-8.0, 8.0);
                let spin = vec3(wild(&mut self.splasher), wild(&mut self.splasher), wild(&mut self.splasher));
                self.litter.fling(&mut self.around, car, part, (moves.velocity + strong * flies, spin));
                if self.splasher.luck() < 0.6 {
                    self.litter.light(self.splasher.between(2.5, 8.0));
                }
            }
            crash::throw(&mut self.splasher, car, &moves, it);
        }
        if let Some(hearing) = &mut self.hearing {
            hearing.crash(car, &news);
            hearing.blast(place, strong);
        }
        self.feels.blast(place.distance(here), strong);
        self.wreck = crate::crowd::Wreck::of(car, &news, self.time).or(self.wreck);
        self.spreads(bang, Some((index, half)), link);

        // Whoever did not get out in time.
        let car = &self.cars[index];
        self.exits.retain(|it| it.key != key);
        if let (Some(traffic), Some(streets)) = (&mut self.traffic, &mut self.streets)
            && traffic.has_driver(car)
        {
            traffic.take_over(key);
            let flies = turn * vec3(-3.5, 5.0, 0.5) * strong.sqrt();
            streets.throw_out(&mut self.around, key, (car.body, half), (flies, turn * vec3(0.0, 0.0, 3.0)), 24.0);
        }
        self.leave_marks(bang, Some(link));
    }

    /// Something explodes there that is not a car, such as a grenade.
    pub(crate) fn blow_up(&mut self, place: Vec3, strong: f32) {
        let bang = Bang { at: place, strong };
        if let Some(hearing) = &mut self.hearing {
            hearing.blast(place, strong);
        }
        self.feels.blast(place.distance(self.focus().0), strong);
        self.spreads(bang, None, 0);
        self.leave_marks(bang, None);
        for _ in 0..DUST {
            let wild = |splasher: &mut Splasher| splasher.between(-1.0, 1.0);
            let way = vec3(wild(&mut self.splasher), self.splasher.between(0.1, 1.5), wild(&mut self.splasher));
            let (size, lasts) = (self.splasher.between(0.35, 0.95), self.splasher.between(1.2, 3.2));
            let velocity = way * self.splasher.between(2.0, 6.5);
            self.splasher.thrown.push(Spray { stuff: Stuff::Dust, place, velocity, size, lasts, level: f32::MIN, fine: 0.0 });
        }
    }

    /// What it does to everybody and everything around it. `own` is the car that explodes, with half of its size.
    fn spreads(&mut self, bang: Bang, own: Option<(usize, Vec3)>, link: u32) {
        let (place, strong) = (bang.at, bang.strong);
        let index = own.map(|it| it.0);
        let (turn, half) = own.map_or((Quat::IDENTITY, Vec3::ZERO), |(index, half)| (self.cars[index].now.1, half));
        // Those of the traffic that it reaches are cars like all others from now on, and their drivers brake.
        if let Some(traffic) = &mut self.traffic {
            self.cars.extend(traffic.startle(&mut self.around, place.xz(), STARTLES * strong.sqrt()));
        }
        self.scares_drivers(place, HEARD * strong.sqrt());
        // First whoever is on their feet, or it would throw riders twice, and those before it pushes what
        // they ride.
        if let Some(streets) = &mut self.streets {
            streets.blast(&mut self.around, place, THROWS * strong.sqrt(), FLIES * strong.sqrt());
        }
        self.blow_riders_off(bang);
        self.blow_him_away(index, bang);
        for other in (0..self.cars.len()).filter(|it| Some(*it) != index) {
            let car = &mut self.cars[other];
            let blow = bang.shakes(&mut self.around, car);
            let room = bang.room(car, ((place, turn), half));
            // In how many seconds it explodes as well, if it does.
            let soon = match index {
                Some(_) => (room < CATCHES * strong.sqrt()).then_some(NEXT),
                None => TEARS.iter().find(|it| room < it.0).map(|it| it.1),
            };
            let spared = self.story.as_ref().is_some_and(|it| it.needs(car.key));
            let goes_on = soon.is_some() && !spared && car.kind.class != Class::Boat && !car.fire.is_burnt();
            // What explodes right after it needs no dents before that.
            if let Some(blow) = blow.filter(|_| !(goes_on && link < LINKS) && !car.fire.is_burnt()) {
                self.fires.blows.retain(|it| it.0 != car.key || it.1.energy > blow.energy);
                if !self.fires.blows.iter().any(|it| it.0 == car.key) {
                    self.fires.blows.push((car.key, blow));
                }
            }
            if !goes_on {
                continue;
            }
            if let Some(soon) = soon.filter(|_| link < LINKS) {
                let lasts = self.splasher.between(soon[0], soon[1]);
                if car.fire.is_done_in(lasts) {
                    // It blows up even sooner by itself.
                    continue;
                }
                car.fire = Fire { stage: Stage::Burns { since: 0.0, lasts }, link: link + 1, ..Fire::default() };
            } else if car.fire.stage == Stage::Cold {
                car.fire.stage = Stage::Smoulders { left: self.splasher.between(SMOULDERS[0], SMOULDERS[1]) };
            }
            self.traffic.iter_mut().for_each(|it| it.gives_up(car.key));
        }
    }

    /// Bends one of the cars that explosions have pressed against. That takes a while, so each has its turn.
    pub(super) fn bend_next(&mut self) {
        let Some((key, blow)) = (!self.fires.blows.is_empty()).then(|| self.fires.blows.remove(0)) else { return };
        if let Some(car) = self.cars.iter_mut().find(|it| it.key == key && !it.fire.is_burnt()) {
            press(&mut self.around, car, &blow);
        }
    }

    /// What it leaves there: the ball of fire that one sees, burning fuel and a black mark on the ground. With a car
    /// comes how many have exploded right before it, and nothing else has any fuel.
    fn leave_marks(&mut self, bang: Bang, link: Option<u32>) {
        let (place, strong) = (bang.at, bang.strong);
        let away = place.distance(self.view().eye);
        self.fires.shakes = (strong * (1.0 - away / 85.0).max(0.0).powi(2), 0.0);
        let below = self.surface_below(place + Vec3::Y * 0.5).filter(|it| place.y - it.y < 3.0);
        let ground = below.unwrap_or(place - Vec3::Y * 0.5);
        // How steep it is there. A bridge is level.
        let land = |by: Vec3| self.around.land.ground((place + by).xz());
        let slope = |way: Vec3| 0.25 * (land(2.0 * way) - land(-2.0 * way));
        let on_land = (ground.y - land(Vec3::ZERO)).abs() < 0.6;
        let up = if on_land { vec3(-slope(Vec3::X), 1.0, -slope(Vec3::Z)).normalize() } else { Vec3::Y };
        self.fires.count += 1;
        let key = self.fires.count;
        let shares = |it: &Blast| it.ball == 1.0 && it.since < SHARES.0 && it.place.distance(place) < SHARES.1;
        let ball = if link.is_none() { DRY } else if self.fires.blasts.iter().any(shares) { SMALL } else { 1.0 };
        self.fires.blasts.push(Blast { key, place, ground, up, ball, strong, since: 0.0, link: link.unwrap_or(0) });
        if below.is_none() {
            return;
        }
        let luck = self.splasher.luck();
        self.fires.scorches.push(Scorch { place: ground, reach: 6.8 * strong.sqrt() * (0.9 + 0.2 * luck), luck });
        if self.fires.scorches.len() > MARKS {
            self.fires.scorches.remove(0);
        }
        if ball < 1.0 {
            return;
        }
        for index in 0..PUDDLES {
            let round = Quat::from_rotation_y(TAU * (index as f32 + self.splasher.between(-0.3, 0.3)) / PUDDLES as f32);
            let there = place + round * Vec3::X * strong.sqrt() * self.splasher.between(2.3, 5.2);
            let reach = strong.sqrt() * self.splasher.between(0.35, 0.8);
            let lasts = self.splasher.between(FUEL[0], FUEL[1]);
            if let Some(on) = self.surface_below(there + Vec3::Y).filter(|it| (it.y - ground.y).abs() < 1.2) {
                // Far from the numbers of the cars and of loose parts.
                let key = 0x00c0_0000 + 4 * (8 * key + index as u32);
                self.fires.puddles.push(Puddle { key, place: on, reach, since: 0.0, lasts });
            }
        }
    }

    /// Whoever rides a scooter close by does not stay on it, and it falls over.
    fn blow_riders_off(&mut self, bang: Bang) {
        for index in 0..self.cars.len() {
            let car = &self.cars[index];
            let chest = car.now.0 + Vec3::Y * 0.7;
            if car.kind.class != Class::Scooter || Some(index) == self.driving || self.is_walled(bang.at + Vec3::Y * 0.6, chest) {
                continue;
            }
            if let Some((flies, spin, share)) = bang.throws(chest, UNSEATS) {
                self.throws_rider(index, (flies, spin), HURTS[0] + (HURTS[1] - HURTS[0]) * share);
            }
        }
    }

    /// Whoever rides the scooter with that index is thrown off it that fast, and it falls over. That is as bad for
    /// them as a car that hits them at `hurt` metres a second.
    pub(crate) fn throws_rider(&mut self, index: usize, (flies, spin): (Vec3, Vec3), hurt: f32) {
        let (Some(traffic), Some(streets)) = (&mut self.traffic, &mut self.streets) else { return };
        let car = &mut self.cars[index];
        if !traffic.has_driver(car) {
            return;
        }
        traffic.take_over(car.key);
        self.exits.retain(|it| it.key != car.key);
        car.topple_to((car.now.1.inverse() * flies).x > 0.0);
        let went = Motion::of(&self.around, car.body).velocity;
        if !streets.throw_out(&mut self.around, car.key, (car.body, car.kind.body), (0.8 * went + flies, spin), hurt) {
            // Nobody was drawn there.
            streets.get_out(&mut self.around, (car.key, car.body), car.now.0, flies, true);
        }
    }

    /// The same for the player, who may sit in the car with that index, if it is one, ride something or stand there.
    fn blow_him_away(&mut self, index: Option<usize>, bang: Bang) {
        let (place, strong) = (bang.at, bang.strong);
        if let Some(car) = index.map(|it| &self.cars[it]) {
            let turn = car.now.1;
            let aboard = self.boarding.as_ref().is_some_and(|it| it.key == car.key && it.active());
            if self.driving == index || aboard {
                // Out by the door that he uses.
                let flies = turn * vec3(-3.8, 0.0, 0.4) + Vec3::Y * 5.2;
                self.hurl(index.filter(|_| self.driving == index), (flies * strong.sqrt(), turn * vec3(0.4, 0.0, 3.2)));
                // Nobody survives that.
                self.is_hurt(1.0);
                return;
            }
        }
        let rides = self.driving.filter(|it| self.cars[*it].kind.class == Class::Scooter);
        if rides.is_none() && (self.driving.is_some() || self.is_aboard()) {
            return;
        }
        let (chest, reach) = rides.map_or((self.person.feet + Vec3::Y * 1.1, THROWS), |it| (self.cars[it].now.0 + Vec3::Y * 0.7, UNSEATS));
        if self.is_walled(place + Vec3::Y * 0.6, chest) {
            return;
        }
        let Some((flies, spin, share)) = bang.throws(chest, reach) else { return };
        let mut went = Vec3::ZERO;
        if let Some(own) = rides {
            let car = &mut self.cars[own];
            car.topple_to((car.now.1.inverse() * flies).x > 0.0);
            went = 0.8 * Motion::of(&self.around, car.body).velocity;
        }
        self.hurl(rides, (went + flies, spin));
        self.is_hurt(0.15 + 0.7 * share);
    }
}

#[cfg(test)]
mod tests;
