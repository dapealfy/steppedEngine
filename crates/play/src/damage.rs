//! What crashes do to a car. Its metal bends where it is hit, glass and lamps
//! break, parts come loose, wheels stand crooked and the engine suffers. Small
//! bumps do next to nothing, and it takes some hard crashes to wreck a car.
//!
//! The metal bends like dough: a grid of nodes around the car knows how far each
//! place was pushed, and everything between them follows. So it works the same for
//! every car, whatever it was modelled from.

use std::f32::consts::FRAC_PI_2;
use std::sync::Arc;

use glam::{IVec2, Mat4, Quat, Vec2, Vec3, Vec4, Vec4Swizzles, ivec2, vec2, vec3};
use studio_assets::cars::{Class, Dents, NODES, NOTHING, Part, Role, node as number};

use crate::kinds::Kind;

/// How far the grid reaches beyond the body, in metres.
const AROUND: f32 = 0.14;
/// Slower than this, in metres a second, a car hits a wall without a dent, and so
/// much deeper is the dent for every metre a second more, in metres.
const TOUGH: f32 = 3.7;
const GIVES: f32 = 0.0205;
/// Metal bends over about so many times the depth of a dent behind it, and beside
/// it the dent gets so much shallower with every metre.
const BEHIND: f32 = 2.5;
const BESIDE: f32 = 1.15;
/// How far apart the rays are that feel the shape of what was hit, and how far they
/// reach out of the body.
const CELL: f32 = 0.12;
const REACHES: f32 = 0.7;
/// With less of the engine left than this, it no longer runs evenly.
const FAILING: f32 = 0.35;
/// A blow within so many seconds after another one in the same place belongs to it.
const TOGETHER: f32 = 0.15;
/// A crash that would have been as fast as this against a wall, in metres a second, is a hard one.
const HARD: f32 = 8.0;

/// What hits a car in one step of the physics, in the car's own frame.
#[derive(Clone, Copy, Debug)]
pub struct Blow {
    pub at: Vec3,
    /// How far back and how far ahead along the car they touch.
    pub along: [f32; 2],
    /// The way into the car.
    pub into: Vec3,
    /// What the metal has to take in, in joules.
    pub energy: f32,
    /// How hard it presses, in newton seconds, and how fast it slides along the car,
    /// in metres a second.
    pub press: f32,
    pub slides: f32,
}

/// How far it is from a place along a way to something, if it is closer than that.
pub type Reach<'a> = &'a dyn Fn(Vec3, Vec3, f32) -> Option<f32>;

/// A crash under way, which may take some steps.
#[derive(Clone, Copy, Debug)]
struct Impact {
    at: Vec3,
    into: Vec3,
    energy: f32,
    /// How deep its dent is so far, and how fast it would have been against a wall.
    depth: f32,
    speed: f32,
    /// Seconds since its last blow.
    rest: f32,
}

/// How a part is fixed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Hold {
    #[default]
    Firm,
    /// It swings on its hinge, or hangs from one side.
    Loose,
    /// It is gone.
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    /// From 0 for whole to 1 for gone: glass cracks before it falls out, and lamps
    /// go out.
    pub broken: f32,
    pub hold: Hold,
    /// How far it has swung out of its place, in radians, and how fast it swings.
    pub swing: f32,
    speed: f32,
    /// For a bumper: which end hangs down, 1 for the left and -1 for the right.
    side: f32,
    /// How long it has been dragged along, in seconds.
    dragged: f32,
}

/// A wheel that no longer stands as it should.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bent {
    /// Radians around the car's up, and how far its top leans to the left.
    pub steers: f32,
    pub leans: f32,
    /// Where it was pushed to, in metres.
    pub shift: Vec3,
    /// How much it holds the car back, from 0 to 1.
    pub drags: f32,
}

/// What others may want to show or let hear.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum News {
    /// How fast the crash would have been against a wall, in metres a second.
    Crash { at: Vec3, speed: f32 },
    /// A sheet of glass has burst.
    Glass { part: usize },
    Lamp { part: usize },
    /// Metal rubs along something, this hard, from 0 to 1, and this fast.
    Scrape { at: Vec3, hard: f32, slides: f32 },
    /// A part has fallen off.
    Off { part: usize },
}

#[derive(Clone)]
pub struct Damage {
    kind: &'static Kind,
    pub parts: Arc<[Part]>,
    pub dents: Dents,
    impacts: Vec<Impact>,
    /// What is left of the engine, from 1 for all of it to 0.
    pub engine: f32,
    /// Seconds for which it still misses, or since it last did.
    misses: f32,
    /// Seconds since it stopped for good.
    pub cold: f32,
    /// What all crashes together have done to it, wherever they hit it, and how many of them were
    /// hard: fire.rs says from where on it burns.
    pub harm: f32,
    pub hits: u32,
    pub bent: [Bent; 4],
    /// Which of its wheels are gone.
    pub lost: [bool; 4],
    /// How worn the blades of a helicopter are that have hit something, from 0 to 1, which is the end of them.
    pub rotor: f32,
    pub states: Vec<State>,
    /// How far the whole front and the whole back are pushed in, in metres.
    pub crushed: [f32; 2],
    luck: u32,
    pub news: Vec<News>,
}

impl Damage {
    /// A car without a scratch.
    pub fn none(kind: &'static Kind, parts: Arc<[Part]>) -> Self {
        let half = vec3(kind.body.x, 0.0, kind.body.z) + AROUND;
        let low = vec3(-half.x, -kind.body.y - AROUND, -half.z);
        let high = vec3(half.x, kind.roof() + AROUND, half.z);
        Self {
            kind,
            dents: Dents::none(low, high),
            impacts: Vec::new(),
            engine: 1.0,
            misses: 0.0,
            cold: 0.0,
            harm: 0.0,
            hits: 0,
            bent: [Bent::default(); 4],
            lost: [false; 4],
            rotor: 0.0,
            states: vec![State::default(); parts.len()],
            parts,
            crushed: [0.0; 2],
            luck: 77,
            news: Vec::new(),
        }
    }

    /// How far a place was pushed, and how worn the paint is there.
    pub fn at(&self, place: Vec3) -> Vec4 {
        self.dents.at(place)
    }

    /// How far the front was pushed against toes that are there, in metres.
    pub fn presses(&self, toes: Vec3) -> f32 {
        let front = self.kind.body.z.max(toes.z);
        let ahead = (0..=4).map(|step| toes.with_z(toes.z + (front - toes.z) * step as f32 / 4.0));
        let nearest = ahead.map(|it| it.z + self.at(it).z).fold(f32::MAX, f32::min);
        (toes.z - nearest).clamp(0.0, 0.45)
    }

    /// A number from 0 to 1.
    fn luck(&mut self) -> f32 {
        self.luck = self.luck.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((self.luck >> 8) & 0xff_ffff) as f32 / 16_777_216.0
    }

    /// Takes a blow. `own` feels for the body of the car, and `other` for what hit it.
    pub fn strike(&mut self, blow: &Blow, own: Reach, other: Reach) {
        self.scrape(blow);
        let known = self.impacts.iter().position(|it| {
            it.rest < TOGETHER && it.into.dot(blow.into) > 0.6 && it.at.distance(blow.at) < 1.6
        });
        let index = known.unwrap_or_else(|| {
            let Blow { at, into, .. } = *blow;
            self.impacts.push(Impact { at, into, energy: 0.0, depth: 0.0, speed: 0.0, rest: 0.0 });
            self.impacts.len() - 1
        });
        let before = self.impacts[index];
        let energy = before.energy + blow.energy;
        let speed = (2.0 * energy / self.kind.mass).sqrt();
        let depth = ((speed - TOUGH) * GIVES).max(0.0);
        self.impacts[index] = Impact { energy, speed, rest: 0.0, depth: before.depth, ..before };
        if speed < TOUGH || speed - before.speed < 0.3 {
            return;
        }
        if depth - before.depth > 0.004 {
            self.dent(blow.at, blow.into, depth - before.depth, own, other);
            self.impacts[index].depth = depth;
        }
        self.wreck(blow, before.speed, speed);
        self.news.push(News::Crash { at: blow.at, speed });
    }

    /// Takes the blow of something that gave way, such as a small tree: the metal is pushed
    /// in by `depth` at most, in the shape of what was hit, and no more breaks than what
    /// lies right there.
    pub fn brush(&mut self, blow: &Blow, depth: f32, own: Reach, other: Reach) {
        if depth > 0.004 {
            self.dent(blow.at, blow.into, depth, own, other);
            self.wreck(blow, 0.0, 0.0);
        }
    }

    /// Paint comes off where something rubs along the car.
    fn scrape(&mut self, blow: &Blow) {
        let rubs = blow.press * blow.slides / self.kind.mass;
        if rubs < 0.15 {
            return;
        }
        let worn = (0.22 * rubs).min(0.26);
        let reach = 0.2;
        let mut changed = false;
        let step = self.dents.step;
        self.each(blow.at - reach - step, blow.at + reach + step, |place, node| {
            let near = 1.0 - ((place - blow.at) / (reach + 0.1)).length();
            if near > 0.0 && node.w < 1.0 {
                node.w = (node.w + worn * near).min(1.0);
                changed = true;
            }
        });
        self.dents.version += u32::from(changed);
        self.news.push(News::Scrape { at: blow.at, hard: (0.4 * rubs).min(1.0), slides: blow.slides });
        // Mirrors stick out, and whatever slides past takes them along.
        for part in 0..self.parts.len() {
            let it = self.parts[part];
            let [back, front] = blow.along;
            let beside = (back - 0.6..front + 0.6).contains(&it.middle().z) && it.middle().x * blow.at.x > 0.0;
            if it.role == Role::Mirror && beside && blow.into.x.abs() > 0.6 && blow.slides > 3.0 {
                self.drop_off(part);
            }
        }
    }

    /// Calls something for every node in a box, with where it was in the new car.
    fn each(&mut self, low: Vec3, high: Vec3, mut then: impl FnMut(Vec3, &mut Vec4)) {
        let most = Vec3::from(NODES.map(|it| it as f32 - 1.0));
        let Dents { low: first, step, nodes, .. } = &mut self.dents;
        let from = ((low - *first) / *step).ceil().clamp(Vec3::ZERO, most);
        let to = ((high - *first) / *step).floor().clamp(Vec3::ZERO, most);
        let nodes = Arc::make_mut(nodes);
        for z in from.z as usize..=to.z as usize {
            for y in from.y as usize..=to.y as usize {
                for x in from.x as usize..=to.x as usize {
                    let place = *first + *step * vec3(x as f32, y as f32, z as f32);
                    then(place, &mut nodes[number(x, y, z)]);
                }
            }
        }
    }

    /// Pushes the metal in by up to `depth`, in the shape of what was hit.
    fn dent(&mut self, at: Vec3, into: Vec3, depth: f32, own: Reach, other: Reach) {
        // Rays along the blow, on a grid across it that covers the whole car.
        let out = -into;
        let aside = if out.y.abs() > 0.8 { Vec3::X } else { Vec3::Y.cross(out).normalize() };
        let aside = (aside - out * aside.dot(out)).normalize();
        let up = out.cross(aside);
        let Dents { low, step, .. } = self.dents;
        let middle = low + 0.5 * step * Vec3::from(NODES.map(|it| it as f32 - 1.0));
        let half = middle - low;
        let extent = |way: Vec3| way.abs().dot(half);
        let count = ivec2((extent(aside) / CELL).ceil() as i32, (extent(up) / CELL).ceil() as i32);
        let side = 2 * count + 1;
        let size = (side.x * side.y) as usize;
        let place = |index: usize| {
            let cell = ivec2(index as i32 % side.x, index as i32 / side.x) - count;
            cell.as_vec2() * CELL
        };
        let hit = vec2((at - middle).dot(aside), (at - middle).dot(up));
        // How far out the body reaches in each cell, how deep the dent is there
        // already, and how far away from that is what it hits.
        let mut faces = vec![f32::NAN; size];
        let mut depths = vec![0.0_f32; size];
        let mut gaps = vec![f32::MAX; size];
        let far = extent(out) + 0.2;
        for index in 0..size {
            let flat = place(index);
            let ray = middle + aside * flat.x + up * flat.y;
            let Some(away) = own(ray + out * far, into, 2.0 * far) else { continue };
            faces[index] = far - away;
            depths[index] = self.at(ray + out * faces[index]).xyz().dot(into).max(0.0);
            if let Some(gap) = other(ray + out * (faces[index] - 0.5), out, 0.5 + REACHES) {
                gaps[index] = (gap - 0.5).max(0.0) + depths[index];
            }
        }
        // It touches first where the metal still sticks out the most.
        let first = gaps.iter().copied().fold(f32::MAX, f32::min);
        let near = |index: usize| gaps[index] - first;
        let covered = (0..size).filter(|&it| gaps[it] < f32::MAX && near(it) < 0.5 * depth).count() as f32;
        let faced = faces.iter().filter(|it| !it.is_nan()).count().max(1) as f32;
        // What is narrow, such as a pole, goes in deeper than a wall.
        let depth = depth * (1.4 - 0.45 * (covered / faced).min(1.0).sqrt());
        // Something thin may lie between all rays, but it did hit.
        let there = self.at(at).xyz().dot(into).max(0.0);
        let mut hard = vec![(hit, there + depth)];
        let pushed = (0..size).filter(|&it| gaps[it] < f32::MAX && near(it) < depth);
        hard.extend(pushed.map(|it| (place(it), depths[it] + depth - near(it))));
        // The metal beside it follows, less the further away it is.
        let seed = self.luck() * 64.0;
        let mut goals = vec![0.0_f32; size];
        for index in 0..size {
            let flat = place(index);
            let goal = hard.iter().map(|&(from, deep)| deep - BESIDE * flat.distance(from)).fold(0.0, f32::max);
            let uneven = 0.72 + 0.56 * bumps(flat / 0.34 + seed);
            goals[index] = depths[index] + (goal - depths[index]).max(0.0) * uneven;
        }
        // Cells beside the car take over the face of the nearest one on it.
        let known: Vec<(Vec2, f32)> = (0..size).filter(|&it| !faces[it].is_nan()).map(|it| (place(it), faces[it])).collect();
        for (index, face) in faces.iter_mut().enumerate().filter(|it| it.1.is_nan()) {
            let flat = place(index);
            let nearest = known.iter().min_by(|a, b| a.0.distance_squared(flat).total_cmp(&b.0.distance_squared(flat)));
            *face = nearest.map_or(0.0, |it| it.1);
        }
        let look = |values: &[f32], flat: Vec2| {
            let at = (flat / CELL + count.as_vec2()).clamp(Vec2::ZERO, (side - 1).as_vec2());
            let first = at.floor().min((side - 2).max(IVec2::ZERO).as_vec2());
            let f = at - first;
            let first = first.as_ivec2();
            let value = |x: i32, y: i32| values[((first.y + y).min(side.y - 1) * side.x + (first.x + x).min(side.x - 1)) as usize];
            let above = value(0, 0) * (1.0 - f.x) + value(1, 0) * f.x;
            let below = value(0, 1) * (1.0 - f.x) + value(1, 1) * f.x;
            above * (1.0 - f.y) + below * f.y
        };
        let kind = self.kind;
        for (index, node) in Arc::make_mut(&mut self.dents.nodes).iter_mut().enumerate() {
            let place = low + step * whole(index);
            let from = place - middle;
            let flat = vec2(from.dot(aside), from.dot(up));
            let goal = look(&goals, flat);
            let behind = look(&faces, flat) - from.dot(out);
            let share = (1.0 - behind.max(0.0) / (BEHIND * goal + 0.25)).max(0.0);
            let push = goal * share * share - node.xyz().dot(into);
            if push <= 0.0 {
                continue;
            }
            let most = limits(kind, place);
            let shift = (node.xyz() + into * push).clamp(-most, most);
            // What pushes it in scratches it a little as well.
            *node = shift.extend((node.w + 0.5 * push).min(1.0));
        }
        self.smooth();
        self.dents.version += 1;
    }

    /// Takes the sharpest kinks out of what was bent.
    fn smooth(&mut self) {
        let before = self.dents.nodes.clone();
        let [w, h, l] = NODES;
        for (index, node) in Arc::make_mut(&mut self.dents.nodes).iter_mut().enumerate() {
            let [x, y, z] = [index % w, index / w % h, index / (w * h)];
            let around = [
                number(x.saturating_sub(1), y, z),
                number((x + 1).min(w - 1), y, z),
                number(x, y.saturating_sub(1), z),
                number(x, (y + 1).min(h - 1), z),
                number(x, y, z.saturating_sub(1)),
                number(x, y, (z + 1).min(l - 1)),
            ];
            let mean = around.iter().map(|&it| before[it]).sum::<Vec4>() / 6.0;
            *node = before[index].lerp(mean, 0.3);
        }
    }

    /// Breaks what a blow breaks. It was as fast as `before` so far, and is `speed` now.
    fn wreck(&mut self, blow: &Blow, before: f32, speed: f32) {
        // The closer to the engine, the worse.
        let (ahead, engine) = (blow.at.z / self.kind.body.z, self.kind.engine);
        let front = 0.22 + 0.78 * smooth(engine - 0.45, engine + 0.15, ahead) * (-blow.into.z).max(0.4);
        let loss = |speed: f32| ((speed - 4.0).max(0.0) / 28.0).powf(1.6);
        self.engine = (self.engine - front * (loss(speed) - loss(before))).max(0.0);
        self.harm += loss(speed) - loss(before);
        self.hits += u32::from(before < HARD && speed >= HARD);

        for (index, bent) in self.bent.iter_mut().enumerate() {
            let place = self.kind.wheels[index];
            // Where the wheel is held, a little inside of it.
            let inside = place - Vec3::X * place.x.signum() * 0.1;
            let push = self.dents.at(inside).xyz();
            let much = smooth(0.05, 0.28, push.length());
            let side = place.x.signum();
            *bent = Bent {
                // Pushed back, a wheel turns outwards, pushed in, its top leans in.
                steers: (0.42 * (-push.z).max(0.0) * side - 0.3 * push.x).clamp(-0.13, 0.13),
                leans: (1.1 * push.x - side * 0.35 * push.z.abs()).clamp(-0.24, 0.24),
                shift: (push * vec3(0.5, 0.0, 0.85)).clamp_length_max(0.28),
                drags: much,
            };
        }

        for part in 0..self.parts.len() {
            let it = self.parts[part];
            if self.states[part].hold == Hold::Off {
                continue;
            }
            let corners = (0..8).map(|corner| {
                let pick = |bit: usize, low: f32, high: f32| if corner >> bit & 1 == 0 { low } else { high };
                vec3(pick(0, it.low.x, it.high.x), pick(1, it.low.y, it.high.y), pick(2, it.low.z, it.high.z))
            });
            let pushed: Vec<(Vec3, f32)> = corners.map(|at| (at, self.at(at).xyz().length())).collect();
            let most = pushed.iter().map(|it| it.1).fold(self.at(it.middle()).xyz().length(), f32::max);
            // The shock gets weaker on its way through the car.
            let away = blow.at.distance(blow.at.clamp(it.low, it.high));
            let shock = speed * (-away / 1.6).exp();
            let state = &mut self.states[part];
            match it.role {
                Role::Pane if state.broken < 1.0 => {
                    // A windscreen is glued in, and only bursts in a very hard crash.
                    let glued = it.middle().z > 0.0 && it.high.x - it.low.x > 0.9;
                    let hurt = if glued { (shock - 4.0) / 11.0 + 4.0 * (most - 0.02) } else { (shock - 1.0) / 6.4 + 8.0 * (most - 0.03) };
                    if hurt >= 1.0 {
                        state.broken = 1.0;
                        self.news.push(News::Glass { part });
                    }
                }
                Role::Lamp if state.broken < 1.0 && (most > 0.065 || shock > 8.5) => {
                    state.broken = 1.0;
                    self.news.push(News::Lamp { part });
                }
                Role::Mirror if most > 0.05 || shock > 9.0 => self.drop_off(part),
                Role::FrontBumper | Role::BackBumper => {
                    let hung = state.hold == Hold::Loose;
                    if most > 0.34 || (hung && shock > 7.0 && before == 0.0) {
                        self.drop_off(part);
                    } else if most > 0.13 && !hung {
                        let worst = pushed.iter().max_by(|a, b| a.1.total_cmp(&b.1));
                        state.side = worst.map_or(1.0, |it| if it.0.x > 0.0 { 1.0 } else { -1.0 });
                        state.hold = Hold::Loose;
                    }
                }
                Role::Flap if most > 0.32 => self.drop_off(part),
                Role::Bonnet | Role::Boot | Role::Flap if most > 0.10 && state.hold == Hold::Firm => {
                    state.hold = Hold::Loose;
                    state.speed = 1.5;
                }
                Role::Door if most > 0.24 => self.drop_off(part),
                Role::Door if most > 0.12 => state.hold = Hold::Loose,
                _ => {}
            }
        }
        self.crushed = [1.0, -1.0].map(|end| self.crush(end));
    }

    /// How far the whole front (1) or back (-1) of the body was pushed in: as far as
    /// the part of it that still sticks out the most.
    fn crush(&self, end: f32) -> f32 {
        let body = self.kind.body;
        let mut least = f32::MAX;
        for x in -4..=4 {
            for y in -1..=1 {
                let place = vec3(0.21 * x as f32 * body.x, 0.7 * y as f32 * body.y, end * body.z);
                least = least.min(-end * self.at(place).z);
            }
        }
        least.max(0.0)
    }

    fn drop_off(&mut self, part: usize) {
        if self.states[part].hold == Hold::Off {
            return;
        }
        self.states[part].hold = Hold::Off;
        if let Role::Wheel(which) = self.parts[part].role {
            self.lost[usize::from(which).min(3)] = true;
        }
        self.news.push(News::Off { part });
        // What is on it goes as well: its glass bursts, and a mirror falls on its own.
        for other in 0..self.parts.len() {
            let it = self.parts[other];
            if it.on == NOTHING || usize::from(it.on) != part || it.role == Role::Rotor || self.states[other].hold == Hold::Off {
                continue;
            }
            let news = match it.role {
                Role::Pane => News::Glass { part: other },
                Role::Lamp => News::Lamp { part: other },
                _ => {
                    self.drop_off(other);
                    continue;
                }
            };
            if self.states[other].broken < 1.0 {
                self.news.push(news);
            }
            self.states[other] = State { broken: 1.0, hold: Hold::Off, ..State::default() };
        }
    }

    /// Whether a helicopter has nothing left that carries it.
    pub fn has_lost_rotor(&self) -> bool {
        self.rotor >= 1.0
    }

    /// The blades above it break off, and fly away in one piece. Those at its tail only stop.
    pub fn loses_rotor(&mut self) {
        self.rotor = 1.0;
        for part in 0..self.parts.len() {
            let it = self.parts[part];
            if it.role != Role::Rotor || it.axis.y.abs() < 0.5 {
                continue;
            }
            if it.on == NOTHING {
                self.drop_off(part);
            } else {
                // Nothing is left of the disc into which they blur.
                self.states[part].hold = Hold::Off;
            }
        }
    }

    /// A bullet comes in there, that way, and does so much harm as the numbers of the weapons count. Glass cracks,
    /// and bursts with the next one, lamps go out, the paint comes off around the place, and the engine suffers if
    /// it is there. Returns whether it has gone through glass, to whoever sits behind that.
    pub fn pierce(&mut self, at: Vec3, way: Vec3, harm: f32) -> bool {
        let far = |it: &Part| at.distance(at.clamp(it.low, it.high));
        let hit = |it: &Damage, role: Role, close: f32| {
            let there = (0..it.parts.len()).filter(|&part| it.parts[part].role == role && it.states[part].hold != Hold::Off);
            let there = there.map(|part| (part, far(&it.parts[part]))).filter(|found| found.1 < close);
            there.min_by(|a, b| a.1.total_cmp(&b.1)).map(|found| found.0)
        };
        if let Some(part) = hit(self, Role::Lamp, 0.05).filter(|it| self.states[*it].broken < 1.0) {
            self.states[part].broken = 1.0;
            self.news.push(News::Lamp { part });
            return false;
        }
        if let Some(part) = hit(self, Role::Mirror, 0.05) {
            self.drop_off(part);
            return false;
        }
        if let Some(part) = hit(self, Role::Pane, 0.11).filter(|_| at.y > 0.55 * self.kind.body.y) {
            let whole = self.states[part].broken < 1.0;
            self.states[part].broken = (self.states[part].broken + 0.16 * harm).min(1.0);
            if whole && self.states[part].broken >= 1.0 {
                self.news.push(News::Glass { part });
            }
            return true;
        }
        // The nodes of the grid are further apart than a bullet is wide.
        let reach = self.dents.step + 0.06;
        self.each(at - reach, at + reach, |place, node| {
            let near = 1.0 - ((place - at) / reach).length();
            if near > 0.0 {
                *node = (node.xyz() + way * 0.012 * near).extend((node.w + 0.8 * near).min(1.0));
            }
        });
        self.dents.version += 1;
        let ahead = at.z / self.kind.body.z - self.kind.engine;
        if ahead.abs() < 0.42 {
            // Some of them end in the bonnet or in a tyre.
            let much = harm * (0.5 + self.luck());
            self.engine = (self.engine - 0.020 * much).max(0.0);
            self.harm += 0.012 * much;
            self.hits += 1;
        }
        false
    }

    /// It explodes: all of its glass bursts, its bonnet and its mirrors fly off, and so may a wheel or two
    /// and whatever else is hinged to it or bolted on.
    pub fn burst(&mut self) {
        for part in 0..self.parts.len() {
            // How likely it is that it does not stay on the car.
            let chance = match self.parts[part].role {
                Role::Bonnet => 1.0,
                Role::Boot | Role::Flap => 0.7,
                Role::Door | Role::FrontBumper | Role::BackBumper => 0.4,
                Role::Pane | Role::Lamp => {
                    if self.states[part].broken < 1.0 {
                        self.states[part].broken = 1.0;
                        self.news.push(News::Glass { part });
                    }
                    continue;
                }
                Role::Mirror => 1.0,
                // Two of them at most, and never one of a scooter, which would have nothing to lie on.
                Role::Wheel(_) if self.kind.class == Class::Car && self.lost.iter().filter(|it| **it).count() < 2 => 0.35,
                _ => continue,
            };
            if self.luck() < chance {
                self.drop_off(part);
            } else if self.states[part].hold == Hold::Firm && !matches!(self.parts[part].role, Role::Wheel(_)) {
                self.states[part].hold = Hold::Loose;
            }
        }
        if self.kind.class == Class::Aircraft {
            self.loses_rotor();
        }
        self.engine = 0.0;
    }

    /// Lets what is loose swing for a step, in a car that goes this fast ahead and
    /// feels this acceleration, gravity included, both in its own frame.
    pub fn swing(&mut self, ahead: f32, pull: Vec3, dt: f32) {
        for impact in &mut self.impacts {
            impact.rest += dt;
        }
        self.impacts.retain(|it| it.rest < TOGETHER);
        for part in 0..self.states.len() {
            if self.states[part].hold != Hold::Loose {
                continue;
            }
            let role = self.parts[part].role;
            let crushed = self.at(self.parts[part].middle()).xyz().length();
            let (luck, wind) = (self.luck(), 0.3 * ahead * ahead);
            let state = &mut self.states[part];
            let (sin, cos) = state.swing.sin_cos();
            // The least and the most that it opens, and what turns it.
            let (least, most, turns) = match role {
                Role::Bonnet => {
                    let lift = wind * (sin + 0.06).powi(2) * ahead.signum();
                    (0.05 + 0.4 * crushed, 1.25, 1.5 * (pull.y * cos + pull.z * -sin) + lift)
                }
                Role::Boot => (0.04 + 0.4 * crushed, 1.2, 1.5 * pull.y * cos - wind * sin * sin),
                // It falls down behind, until it hangs from its hinges.
                Role::Flap => (0.05 + 0.4 * crushed, 1.7, -1.5 * (pull.y * sin + pull.z * cos)),
                Role::FrontBumper | Role::BackBumper => (0.0, 0.24, -0.9 * pull.y * cos),
                Role::Door => (0.05, 1.1, -1.2 * pull.z * cos - 0.6 * wind * sin),
                _ => (0.0, 0.0, 0.0),
            };
            state.speed = (state.speed + turns * dt) * (1.0 - 1.4 * dt);
            state.swing += state.speed * dt;
            let mut off = false;
            let mut drags = None;
            if state.swing < least {
                (state.swing, state.speed) = (least, -0.3 * state.speed);
            } else if state.swing > most {
                state.swing = most;
                match role {
                    // The road beats against what hangs down on it.
                    Role::FrontBumper | Role::BackBumper => {
                        state.speed = -0.35 * state.speed - 0.08 * ahead.abs().min(20.0) * luck;
                        if ahead.abs() > 5.0 {
                            state.dragged += dt;
                            drags = Some(state.side);
                        }
                        off = state.dragged > 5.0;
                    }
                    Role::Bonnet => {
                        // Thrown against the windscreen by the wind.
                        off = state.speed > 4.0;
                        state.speed *= -0.3;
                    }
                    _ => state.speed *= -0.3,
                }
            }
            if let Some(side) = drags {
                let it = self.parts[part];
                let at = vec3(if side > 0.0 { it.high.x } else { it.low.x }, it.low.y, it.middle().z);
                self.news.push(News::Scrape { at, hard: 0.1, slides: ahead.abs() });
            }
            if off {
                self.drop_off(part);
            }
        }
    }

    /// Somebody lowers what closes the bed of a pickup at its back, from 0 for shut to 1 for level, unless a crash
    /// has loosened it.
    pub fn lower_flap(&mut self, share: f32) {
        for (part, state) in self.parts.iter().zip(&mut self.states) {
            if part.role == Role::Flap && state.hold == Hold::Firm {
                state.swing = FRAC_PI_2 * share;
            }
        }
    }

    /// How a part has moved from its place, in the car's frame. Windows, lamps and
    /// mirrors go along with the door that they are on.
    pub fn moved(&self, part: usize) -> Mat4 {
        match self.parts[part].on {
            NOTHING => self.swung(part),
            holder => self.swung(holder.into()) * self.swung(part),
        }
    }

    fn swung(&self, part: usize) -> Mat4 {
        let (it, state) = (&self.parts[part], &self.states[part]);
        if state.swing == 0.0 {
            return Mat4::IDENTITY;
        }
        let (low, high) = (it.low, it.high);
        let (pivot, turn) = match it.role {
            Role::Bonnet => (vec3(0.0, high.y, low.z), Quat::from_rotation_x(-state.swing)),
            Role::Boot => (vec3(0.0, high.y, high.z), Quat::from_rotation_x(state.swing)),
            Role::Flap => (vec3(0.0, low.y, high.z), Quat::from_rotation_x(-state.swing)),
            Role::FrontBumper | Role::BackBumper => {
                let firm = if state.side > 0.0 { low.x } else { high.x };
                (vec3(firm, high.y, it.middle().z), Quat::from_rotation_z(-state.side * state.swing))
            }
            Role::Door => return self.door(part, state.swing),
            _ => return Mat4::IDENTITY,
        };
        let pivot = pivot + self.at(pivot).xyz();
        Mat4::from_translation(pivot) * Mat4::from_quat(turn) * Mat4::from_translation(-pivot)
    }

    /// The same front hinge for a working door and one loosened by a crash.
    pub fn door(&self, part: usize, angle: f32) -> Mat4 {
        let it = &self.parts[part];
        let side = it.middle().x.signum();
        let x = if side > 0.0 { it.high.x } else { it.low.x };
        let hinge = vec3(x, 0.0, it.high.z);
        let hinge = hinge + self.at(hinge).xyz();
        Mat4::from_translation(hinge) * Mat4::from_rotation_y(-side * angle) * Mat4::from_translation(-hinge)
    }

    /// How high a bonnet buckles in its middle once the front is pushed in, in metres.
    pub fn fold(&self, part: usize) -> f32 {
        let it = &self.parts[part];
        if it.role != Role::Bonnet {
            return 0.0;
        }
        let [front, back] = [it.high.z, it.low.z].map(|z| self.dents.at(it.middle().with_z(z)).z);
        (0.6 * (back - front - 0.06)).clamp(0.0, 0.2)
    }

    /// Whether the engine misses beats at this moment.
    pub fn misses(&self) -> bool {
        self.misses > 0.0
    }

    /// How much of its power the engine gives in a step. A bad one misses beats.
    pub fn pulls(&mut self, dt: f32) -> f32 {
        if self.engine <= 0.0 {
            self.cold += dt;
            return 0.0;
        }
        self.misses -= dt;
        if self.engine < FAILING && self.misses < -0.4 && self.luck() < dt * (1.0 + 5.0 * (FAILING - self.engine)) {
            self.misses = 0.08 + 0.3 * self.luck();
        }
        let left = 0.35 + 0.65 * smooth(0.0, 0.7, self.engine);
        if self.misses > 0.0 { 0.1 * left } else { left }
    }
}

/// Which node it is across, up and along.
fn whole(index: usize) -> Vec3 {
    let [w, h, _] = NODES;
    vec3((index % w) as f32, (index / w % h) as f32, (index / (w * h)) as f32)
}

/// The furthest that a place can be pushed: far at both ends, little around the
/// people inside.
fn limits(kind: &Kind, place: Vec3) -> Vec3 {
    let ends = smooth(0.42, 0.95, place.z.abs() / kind.body.z);
    let high = smooth(kind.body.y, kind.roof(), place.y);
    vec3(0.24 - 0.10 * high, 0.15 + 0.08 * ends, 0.13 + (0.46 - 0.2 * high) * ends)
}

fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let x = ((value - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// Uneven numbers from 0 to 1 that change softly from place to place.
fn bumps(at: Vec2) -> f32 {
    let cell = at.floor();
    let f = at - cell;
    let f = f * f * (3.0 - 2.0 * f);
    let value = |x: f32, y: f32| {
        let n = (cell.x + x) * 127.1 + (cell.y + y) * 311.7;
        (n.sin() * 43_758.547).rem_euclid(1.0)
    };
    let above = value(0.0, 0.0) * (1.0 - f.x) + value(1.0, 0.0) * f.x;
    let below = value(0.0, 1.0) * (1.0 - f.x) + value(1.0, 1.0) * f.x;
    above * (1.0 - f.y) + below * f.y
}
