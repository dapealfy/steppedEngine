//! Hot gas that moves by itself: a box of air made of cells, in which heat rises, burning fuel
//! swells, and whirls keep turning. It goes on step by step as in "Stable Fluids" (Stam 1999),
//! carries heat and soot along without blurring them much (Selle 2008), and finds the pressure
//! that keeps the air together on several grids, each half as fine as the one before.

use std::sync::Mutex;
use std::thread;

use glam::{Vec3, Vec4, vec3, vec4};

/// How the gas behaves.
#[derive(Clone, Copy, Debug, Default)]
pub struct Laws {
    /// How fast something of heat 1 rises, and how much soot holds that back, in metres a second
    /// for every second.
    pub lifts: f32,
    pub weighs: f32,
    /// How much whirls that are too small for the cells are helped along.
    pub whirls: f32,
    /// Which share of its fuel burns in a second, and what 1 of it becomes: heat, soot, and so many
    /// times its room.
    pub burns: f32,
    pub heats: f32,
    pub soots: f32,
    pub swells: f32,
    /// Which share of the heat is lost in a second, of the soot, and of how fast it all moves.
    pub cools: f32,
    pub thins: f32,
    pub calms: f32,
    /// How much of the air around it 1 of the fuel needs: without any left it does not burn until more
    /// is mixed into it.
    pub breathes: f32,
    /// How much of the heat that it would lose something in the middle keeps, because the soot around
    /// it lets nothing out, and how much of that light a metre of soot swallows.
    pub keeps: f32,
    pub darkens: f32,
    /// Which share of the difference between a cell and those around it goes in a step: ripples that are
    /// as short as the cells themselves are none of the gas.
    pub smooths: f32,
}

pub struct Gas {
    pub size: [usize; 3],
    /// Metres from one cell to the next.
    pub cell: f32,
    /// How fast it moves, in metres a second.
    pub flow: Vec<Vec4>,
    /// How much heat, soot and fuel there is in every cell, and how much of its air is used up.
    pub stuff: Vec<Vec4>,
    /// Where in the box that was in the beginning, in metres, or since somebody asked for that anew.
    pub from: Vec<Vec4>,
    /// The same again, for whoever asks for it anew at other times. Empty unless somebody does.
    pub other: Vec<Vec4>,
    /// Whether the ground is right below the box. Everything goes out through its other sides.
    pub grounded: bool,
    /// By how much its room grows in a second.
    swells: Vec<f32>,
    /// How much of what glows in a block of eight cells gets out of all the soot, from 0 to 1.
    open: Vec<f32>,
    grids: Vec<Grid>,
}

/// The pressure on one of the grids, and what it has to undo there. There is none right at the
/// border of the box: beyond it a cell counts as the opposite of the one inside. Only the ground
/// pushes back: there it counts as the same.
struct Grid {
    size: [usize; 3],
    grounded: bool,
    pressure: Vec<f32>,
    goal: Vec<f32>,
    spare: Vec<f32>,
}

/// Works out a field slice by slice, several at the same time.
pub fn fill<T: Send>(field: &mut [T], slice: usize, work: impl Fn(usize, &mut [T]) + Sync) {
    let slices = Mutex::new(field.chunks_mut(slice).enumerate());
    let cores = thread::available_parallelism().map_or(1, usize::from);
    thread::scope(|scope| {
        for _ in 0..cores.saturating_sub(1).max(1) {
            scope.spawn(|| {
                loop {
                    let next = slices.lock().expect("no other thread panics").next();
                    let Some((index, slice)) = next else { break };
                    work(index, slice);
                }
            });
        }
    });
}

/// What a field holds at a place between its cells, counted in cells.
pub fn between(field: &[Vec4], [w, h, d]: [usize; 3], at: Vec3) -> Vec4 {
    let (index, f) = corner([w, h, d], at);
    let row = |index: usize| field[index].lerp(field[index + 1], f.x);
    let slice = |index: usize| row(index).lerp(row(index + w), f.y);
    slice(index).lerp(slice(index + w * h), f.z)
}

/// The first of the eight cells around a place, and how far away from it that is.
fn corner([w, h, d]: [usize; 3], at: Vec3) -> (usize, Vec3) {
    let most = vec3(w as f32, h as f32, d as f32) - 1.001;
    let at = at.clamp(Vec3::ZERO, most);
    let first = at.floor();
    ((first.z as usize * h + first.y as usize) * w + first.x as usize, at - first)
}

impl Gas {
    pub fn new(size: [usize; 3], cell: f32) -> Self {
        let count = size.iter().product();
        let mut grids = Vec::new();
        let mut own = size;
        while grids.is_empty() || own.iter().all(|it| *it >= 6) {
            let count = own.iter().product();
            grids.push(Grid { size: own, grounded: false, pressure: vec![0.0; count], goal: vec![0.0; count], spare: vec![0.0; count] });
            if own.iter().any(|it| it % 2 == 1) {
                break;
            }
            own = own.map(|it| it / 2);
        }
        let mut it = Self {
            size,
            cell,
            flow: vec![Vec4::ZERO; count],
            stuff: vec![Vec4::ZERO; count],
            from: Vec::new(),
            other: Vec::new(),
            grounded: false,
            swells: vec![0.0; count],
            open: Vec::new(),
            grids,
        };
        it.from = it.places();
        it
    }

    /// Where every cell is, in metres: what `from` is as long as nothing has moved.
    pub fn places(&self) -> Vec<Vec4> {
        (0..self.flow.len()).map(|index| (self.place(index) * self.cell).extend(0.0)).collect()
    }

    /// The same with the ground right below it.
    pub fn on_the_ground(size: [usize; 3], cell: f32) -> Self {
        let mut it = Self::new(size, cell);
        it.grounded = true;
        it.grids.iter_mut().for_each(|grid| grid.grounded = true);
        it
    }

    /// Where a place in the box is, in metres, that is told in shares of its size.
    pub fn at(&self, share: Vec3) -> Vec3 {
        let [w, h, d] = self.size.map(|it| it as f32);
        share * vec3(w, h, d) * self.cell
    }

    fn slice(&self) -> usize {
        self.size[0] * self.size[1]
    }

    /// Where a cell is, counted in cells.
    fn place(&self, index: usize) -> Vec3 {
        let [w, h, _] = self.size;
        vec3((index % w) as f32, (index / w % h) as f32, (index / (w * h)) as f32)
    }

    /// Changes every cell by itself, which is told where it is in metres.
    pub fn each(&mut self, work: impl Fn(Vec3, &mut Vec4, &mut Vec4) + Sync) {
        let (slice, cell, size) = (self.slice(), self.cell, self.size);
        let mut both: Vec<(&mut [Vec4], &mut [Vec4])> = self.flow.chunks_mut(slice).zip(self.stuff.chunks_mut(slice)).collect();
        fill(&mut both, 1, |z, it| {
            for (flow, stuff) in it {
                for (index, (flow, stuff)) in flow.iter_mut().zip(stuff.iter_mut()).enumerate() {
                    let at = vec3((index % size[0]) as f32, (index / size[0]) as f32, z as f32);
                    work((at + 0.5) * cell, flow, stuff);
                }
            }
        });
    }

    /// Lets it go on for so many seconds.
    pub fn step(&mut self, seconds: f32, laws: &Laws) {
        /// Nothing goes further than so many cells in a step.
        const FURTHEST: f32 = 6.0;
        if laws.keeps > 0.0 {
            self.look_out(laws.darkens);
        }
        self.burn(seconds, laws);
        self.whirl(seconds, laws);
        if laws.smooths > 0.0 {
            self.smooth(laws.smooths);
        }
        let (slice, most) = (self.slice(), FURTHEST * self.cell / seconds);
        fill(&mut self.flow, slice, |_, it| it.iter_mut().for_each(|it| *it = it.clamp_length_max(most)));
        self.hold_together();
        let carried = |it: &Self, field: &[Vec4]| it.carried(field, seconds);
        if !self.other.is_empty() {
            self.other = carried(self, &self.other);
        }
        let (flow, stuff, from) = (carried(self, &self.flow), carried(self, &self.stuff), carried(self, &self.from));
        (self.flow, self.stuff, self.from) = (flow, stuff, from);
        // Whatever gets to the border leaves the box.
        let (size, grounded) = (self.size, self.grounded);
        let border = |index: usize| {
            let at = [index % size[0], index / size[0] % size[1], index / (size[0] * size[1])];
            let first = |axis: usize| if grounded && axis == 1 { usize::MAX } else { at[axis] };
            let near = (0..3).map(|axis| first(axis).min(size[axis] - 1 - at[axis])).min().unwrap_or(0);
            (near as f32 / 4.0).min(1.0)
        };
        let slice = self.slice();
        fill(&mut self.stuff, slice, |z, it| it.iter_mut().enumerate().for_each(|(index, it)| *it *= border(z * slice + index)));
    }

    /// Finds out how much of the light from every place gets out of the soot around it.
    fn look_out(&mut self, darkens: f32) {
        let [w, h, d] = self.size.map(|it| it / 2);
        let (full, slice) = ([self.size[0], self.slice()], w * h);
        let stuff = &self.stuff;
        let mut soot = vec![0.0_f32; slice * d];
        fill(&mut soot, slice, |z, it| {
            for (own, soot) in it.iter_mut().enumerate() {
                let first = 2 * (z * full[1] + (own / w) * full[0] + own % w);
                let four = |at: usize| stuff[at].y + stuff[at + 1].y + stuff[at + full[0]].y + stuff[at + full[0] + 1].y;
                *soot = 0.125 * (four(first) + four(first + full[1])) * darkens * 2.0 * self.cell;
            }
        });
        // Along each axis there and back, from what each of them has passed already.
        let mut open = vec![0.0_f32; slice * d];
        let soot = &soot;
        let along = |line: &mut [f32], first: usize, step: usize, count: usize, base: usize| {
            for back in [false, true] {
                let mut deep = 0.0;
                for it in 0..count {
                    let at = first + step * if back { count - 1 - it } else { it };
                    deep += 0.5 * soot[at];
                    line[at - base] += (-deep).exp() / 6.0;
                    deep += 0.5 * soot[at];
                }
            }
        };
        fill(&mut open, slice, |z, it| {
            (0..h).for_each(|y| along(it, z * slice + y * w, 1, w, z * slice));
            (0..w).for_each(|x| along(it, z * slice + x, w, h, z * slice));
        });
        (0..slice).for_each(|own| along(&mut open, own, slice, d, 0));
        self.open = open;
    }

    /// Fuel becomes heat, soot and room, and heat rises.
    fn burn(&mut self, seconds: f32, laws: &Laws) {
        let slice = self.slice();
        // The block that a cell of a slice belongs to.
        let (open, wide, [w, h, _]) = (&self.open, self.size[0], self.size.map(|it| it / 2));
        let block = |z: usize, own: usize| (z / 2 * h + own / wide / 2) * w + own % wide / 2;
        let burns = 1.0 - (-laws.burns * seconds).exp();
        let [thins, calms] = [laws.thins, laws.calms].map(|it| (-it * seconds).exp());
        let mut all: Vec<_> = self.stuff.chunks_mut(slice).zip(self.flow.chunks_mut(slice)).zip(self.swells.chunks_mut(slice)).collect();
        fill(&mut all, 1, |z, it| {
            for ((stuff, flow), swells) in it {
                for (own, ((stuff, flow), swells)) in stuff.iter_mut().zip(flow.iter_mut()).zip(swells.iter_mut()).enumerate() {
                    let air = (1.0 - stuff.w).clamp(0.0, 1.0);
                    let burnt = if stuff.x > 0.04 { stuff.z.max(0.0) * burns * air } else { 0.0 };
                    let heat = (stuff.x + burnt * laws.heats).max(0.0);
                    let shows = open.get(block(z, own)).map_or(1.0, |it| 1.0 - laws.keeps * (1.0 - it));
                    // What is very hot glows its heat away sooner.
                    let heat = heat * (-laws.cools * shows * (0.35 + 0.65 * heat.min(1.5)) * seconds).exp();
                    let used = if laws.breathes > 0.0 { stuff.w + burnt * laws.breathes } else { 0.0 };
                    *stuff = vec4(heat, (stuff.y.max(0.0) + burnt * laws.soots) * thins, stuff.z - burnt, used);
                    *swells = burnt / seconds * laws.swells;
                    *flow *= calms;
                    flow.y += (laws.lifts * heat - laws.weighs * stuff.y) * seconds;
                }
            }
        });
    }

    fn smooth(&mut self, share: f32) {
        let ([w, h, d], slice) = (self.size, self.slice());
        let flow = &self.flow;
        let mut smooth = vec![Vec4::ZERO; flow.len()];
        fill(&mut smooth, slice, |z, it| {
            for (own, it) in it.iter_mut().enumerate() {
                let (x, y, index) = (own % w, own / w, z * slice + own);
                let side = |there: bool, step: isize| flow[if there { (index as isize + step) as usize } else { index }];
                let across = side(x > 0, -1) + side(x + 1 < w, 1);
                let up = side(y > 0, -(w as isize)) + side(y + 1 < h, w as isize);
                let along = side(z > 0, -(slice as isize)) + side(z + 1 < d, slice as isize);
                *it = flow[index].lerp((across + up + along) / 6.0, share);
            }
        });
        self.flow = smooth;
    }

    /// Turns every whirl a little faster than it does by itself (Fedkiw 2001).
    fn whirl(&mut self, seconds: f32, laws: &Laws) {
        let ([w, h, d], slice) = (self.size, self.slice());
        let inside = |at: [usize; 3]| at[0] > 0 && at[1] > 0 && at[2] > 0 && at[0] + 1 < w && at[1] + 1 < h && at[2] + 1 < d;
        let steps = [1, w, slice];
        let flow = &self.flow;
        let half = 0.5 / self.cell;
        let mut turns = vec![Vec4::ZERO; flow.len()];
        fill(&mut turns, slice, |z, it| {
            for (own, turn) in it.iter_mut().enumerate() {
                if inside([own % w, own / w, z]) {
                    let index = z * slice + own;
                    let [x, y, z] = steps.map(|it| (flow[index + it] - flow[index - it]) * half);
                    let curl = vec3(y.z - z.y, z.x - x.z, x.y - y.x);
                    *turn = curl.extend(curl.length());
                }
            }
        });
        let (turns, push) = (&turns, laws.whirls * self.cell * seconds);
        fill(&mut self.flow, slice, |z, it| {
            for (own, flow) in it.iter_mut().enumerate() {
                let at = [own % w, own / w, z];
                if at.iter().zip([w, h, d]).all(|(at, size)| *at > 1 && at + 2 < size) {
                    let index = z * slice + own;
                    let [x, y, z] = steps.map(|it| turns[index + it].w - turns[index - it].w);
                    let toward = vec3(x, y, z).normalize_or_zero();
                    *flow += (toward.cross(turns[index].truncate()) * push).extend(0.0);
                }
            }
        });
    }

    /// Takes from the flow what would press it together or tear it apart, apart from what swells.
    fn hold_together(&mut self) {
        let ([w, h, d], slice, cell) = (self.size, self.slice(), self.cell);
        let below = if self.grounded { -1.0 } else { 1.0 };
        let (flow, swells) = (&self.flow, &self.swells);
        fill(&mut self.grids[0].goal, slice, |z, it| {
            for (own, goal) in it.iter_mut().enumerate() {
                let (x, y, index) = (own % w, own / w, z * slice + own);
                let side = |there: bool, step: isize| if there { flow[(index as isize + step) as usize] } else { flow[index] };
                let across = side(x + 1 < w, 1).x - side(x > 0, -1).x;
                // Nothing goes through the ground.
                let up = side(y + 1 < h, w as isize).y - if y > 0 { flow[index - w].y } else { below * flow[index].y };
                let along = side(z + 1 < d, slice as isize).z - side(z > 0, -(slice as isize)).z;
                *goal = (0.5 * (across + up + along) / cell - swells[index]) * cell * cell;
            }
        });
        for _ in 0..2 {
            relax(&mut self.grids);
        }
        let pressure = &self.grids[0].pressure;
        fill(&mut self.flow, slice, |z, it| {
            for (own, flow) in it.iter_mut().enumerate() {
                let (x, y, index) = (own % w, own / w, z * slice + own);
                let side = |there: bool, step: isize| if there { pressure[(index as isize + step) as usize] } else { -pressure[index] };
                let slope = vec3(
                    side(x + 1 < w, 1) - side(x > 0, -1),
                    side(y + 1 < h, w as isize) - if y > 0 { pressure[index - w] } else { -below * pressure[index] },
                    side(z + 1 < d, slice as isize) - side(z > 0, -(slice as isize)),
                );
                *flow -= (slope * (0.5 / cell)).extend(0.0);
            }
        });
    }

    /// A field after the flow has carried it along: from where it was, corrected by what that would
    /// become on its way back, and never beyond what was around there.
    fn carried(&self, field: &[Vec4], seconds: f32) -> Vec<Vec4> {
        let (size, slice, far) = (self.size, self.slice(), seconds / self.cell);
        let way = |index: usize| self.flow[index].truncate() * far;
        let mut there = vec![Vec4::ZERO; field.len()];
        fill(&mut there, slice, |z, it| {
            for (own, it) in it.iter_mut().enumerate() {
                let index = z * slice + own;
                *it = between(field, size, self.place(index) - way(index));
            }
        });
        let there = &there;
        let mut result = vec![Vec4::ZERO; field.len()];
        fill(&mut result, slice, |z, it| {
            for (own, it) in it.iter_mut().enumerate() {
                let index = z * slice + own;
                let place = self.place(index);
                let back = between(there, size, place + way(index));
                let (first, _) = corner(size, place - way(index));
                let around = [0, 1, size[0], size[0] + 1].map(|it| first + it);
                let around = around.into_iter().flat_map(|it| [field[it], field[it + slice]]);
                let (low, high) = around.fold((Vec4::MAX, Vec4::MIN), |(low, high), it| (low.min(it), high.max(it)));
                *it = (there[index] + 0.5 * (field[index] - back)).clamp(low, high);
            }
        });
        result
    }
}

/// Brings the pressure on a grid closer to what it has to be, with the help of all coarser ones.
fn relax(grids: &mut [Grid]) {
    let Some((own, coarser)) = grids.split_first_mut() else { return };
    let ([w, h, d], grounded) = (own.size, own.grounded);
    let slice = w * h;
    if coarser.is_empty() {
        (0..24).for_each(|_| own.smooth());
        return;
    }
    (0..2).for_each(|_| own.smooth());
    // What is still missing.
    let (pressure, goal) = (&own.pressure, &own.goal);
    fill(&mut own.spare, slice, |z, it| {
        for (at, left) in it.iter_mut().enumerate() {
            let (x, y, index) = (at % w, at / w, z * slice + at);
            let side = |there: bool, step: isize| if there { pressure[(index as isize + step) as usize] } else { -pressure[index] };
            let below = if y == 0 && grounded { pressure[index] } else { side(y > 0, -(w as isize)) };
            let sum = side(x > 0, -1) + side(x + 1 < w, 1) + below + side(y + 1 < h, w as isize) + side(z > 0, -(slice as isize)) + side(z + 1 < d, slice as isize);
            *left = goal[index] - (sum - 6.0 * pressure[index]);
        }
    });
    let next = &mut coarser[0];
    let [cw, ch, _] = next.size;
    let left = &own.spare;
    next.pressure.fill(0.0);
    fill(&mut next.goal, cw * ch, |z, it| {
        for (at, goal) in it.iter_mut().enumerate() {
            let first = (2 * z * h + 2 * (at / cw)) * w + 2 * (at % cw);
            let four = |index: usize| left[index] + left[index + 1] + left[index + w] + left[index + w + 1];
            // The mean of eight, times four because the cells are twice as wide.
            *goal = 0.5 * (four(first) + four(first + slice));
        }
    });
    relax(coarser);
    let next = &coarser[0];
    let [cw, ch, cd] = next.size;
    fill(&mut own.pressure, slice, |z, it| {
        for (at, pressure) in it.iter_mut().enumerate() {
            // Three quarters of the closest one, and a quarter of the next, along each axis.
            let pair = |at: usize, most: usize| {
                let own = at / 2;
                let next = if at % 2 == 1 { own + 1 } else { own.wrapping_sub(1) };
                if next < most { (own, next, [0.75, 0.25]) } else { (own, own, [0.75, -0.25]) }
            };
            let ((x, next_x, share_x), (y, next_y, mut share_y), (z, next_z, share_z)) = (pair(at % w, cw), pair(at / w, ch), pair(z, cd));
            if grounded && at < w {
                share_y = [0.75, 0.25];
            }
            let value = |x: usize, y: usize, z: usize| next.pressure[(z * ch + y) * cw + x];
            let row = |y: usize, z: usize| share_x[0] * value(x, y, z) + share_x[1] * value(next_x, y, z);
            let sheet = |z: usize| share_y[0] * row(y, z) + share_y[1] * row(next_y, z);
            *pressure += share_z[0] * sheet(z) + share_z[1] * sheet(next_z);
        }
    });
    (0..2).for_each(|_| own.smooth());
}

impl Grid {
    /// Every cell gets closer to the mean of its neighbours (Jacobi).
    fn smooth(&mut self) {
        const FAST: f32 = 0.86;
        let [w, h, d] = self.size;
        let slice = w * h;
        let (pressure, goal) = (&self.pressure, &self.goal);
        fill(&mut self.spare, slice, |z, it| {
            for (y, out) in it.chunks_exact_mut(w).enumerate() {
                let at = z * slice + y * w;
                let row = &pressure[at..at + w];
                let inside = y > 0 && y + 1 < h && z > 0 && z + 1 < d;
                let beyond: Vec<f32> = if inside { Vec::new() } else { row.iter().map(|it| -it).collect() };
                let near = |there: bool, first: usize| if there { &pressure[first..first + w] } else { &beyond[..] };
                let below = if y == 0 && self.grounded { row } else { near(y > 0, at.wrapping_sub(w)) };
                let above = near(y + 1 < h, at + w);
                let before = near(z > 0, at.wrapping_sub(slice));
                let behind = near(z + 1 < d, at + slice);
                let goal = &goal[at..at + w];
                for x in 0..w {
                    let left = if x > 0 { row[x - 1] } else { -row[x] };
                    let right = if x + 1 < w { row[x + 1] } else { -row[x] };
                    let sum = left + right + below[x] + above[x] + before[x] + behind[x];
                    out[x] = row[x] + FAST * ((sum - goal[x]) / 6.0 - row[x]);
                }
            }
        });
        std::mem::swap(&mut self.pressure, &mut self.spare);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Laws =
        Laws { lifts: 0.0, weighs: 0.0, whirls: 0.0, burns: 0.0, heats: 0.0, soots: 0.0, swells: 0.0, cools: 0.0, thins: 0.0, calms: 0.0, breathes: 0.0, keeps: 0.0, darkens: 0.0, smooths: 0.0 };
    const AIR: Laws = Laws { lifts: 9.0, ..NOTHING };

    /// A box with a ball of heat in it.
    fn heated(fuel: f32) -> Gas {
        let mut gas = Gas::new([32, 48, 32], 0.05);
        gas.each(|at, _, stuff| {
            let away = at.distance(vec3(0.8, 0.6, 0.8));
            if away < 0.25 {
                *stuff = vec4(1.0, 0.5, fuel, 0.0);
            }
        });
        gas
    }

    /// The middle of the heat, and how far from there it is on average, in metres.
    fn middle(gas: &Gas) -> (Vec3, f32) {
        let own = |index: usize| gas.place(index) * gas.cell;
        let whole: f32 = gas.stuff.iter().map(|it| it.x).sum();
        let at = gas.stuff.iter().enumerate().map(|(index, it)| own(index) * it.x).sum::<Vec3>() / whole;
        (at, gas.stuff.iter().enumerate().map(|(index, it)| own(index).distance(at) * it.x).sum::<f32>() / whole)
    }

    #[test]
    fn heat_rises_and_stays_together() {
        let mut gas = heated(0.0);
        let (before, wide) = middle(&gas);
        (0..30).for_each(|_| gas.step(0.02, &AIR));
        let (after, wider) = middle(&gas);
        assert!(after.y - before.y > 0.1, "it rose by {} m", after.y - before.y);
        assert!((after - before).with_y(0.0).length() < 0.02 && wider < 1.8 * wide, "{before} to {after}, {wide} to {wider}");
        assert!(gas.flow.iter().all(|it| it.is_finite()) && gas.stuff.iter().all(|it| it.min_element() > -1e-3 && it.x < 1.01));
    }

    #[test]
    fn nothing_is_pressed_together_and_burning_fuel_swells() {
        let mut gas = heated(0.0);
        let mut odd = 0.0_f32;
        for _ in 0..12 {
            gas.step(0.02, &AIR);
        }
        gas.hold_together();
        let [w, h, d] = gas.size;
        for index in (0..gas.flow.len()).filter(|it| (4..w - 4).contains(&(it % w)) && (4..h - 4).contains(&(it / w % h)) && (4..d - 4).contains(&(it / (w * h)))) {
            let side = |step: usize| gas.flow[index + step] - gas.flow[index - step];
            odd = odd.max((0.5 * (side(1).x + side(w).y + side(w * h).z) / gas.cell).abs());
        }
        let fast = gas.flow.iter().map(|it| it.truncate().length()).fold(0.0, f32::max);
        assert!(odd < 0.6 * fast / gas.cell, "{odd} a second where it goes {fast} m/s");
        let laws = Laws { burns: 8.0, heats: 1.0, soots: 1.0, swells: 3.0, lifts: 0.0, ..AIR };
        let mut fire = heated(1.0);
        let wide = middle(&fire).1;
        (0..25).for_each(|_| fire.step(0.02, &laws));
        assert!(middle(&fire).1 > 1.5 * wide, "{wide} to {} m", middle(&fire).1);
    }

    #[test]
    fn nothing_goes_through_the_ground() {
        let mut gas = Gas::on_the_ground([32, 48, 32], 0.05);
        // Something falls onto it, and spreads.
        gas.each(|at, flow, stuff| {
            if at.distance(vec3(0.8, 0.5, 0.8)) < 0.25 {
                (*flow, *stuff) = (vec4(0.0, -3.0, 0.0, 0.0), vec4(1.0, 0.5, 0.0, 0.0));
            }
        });
        (0..20).for_each(|_| gas.step(0.02, &NOTHING));
        let slice = 32 * 48;
        let lowest: Vec<Vec4> = (0..gas.flow.len()).filter(|it| it % slice < 32).map(|it| gas.flow[it]).collect();
        let down = lowest.iter().map(|it| -it.y).fold(0.0, f32::max);
        let along = lowest.iter().map(|it| vec3(it.x, 0.0, it.z).length()).fold(0.0, f32::max);
        assert!(along > 0.2 && down < 0.35 * along, "it goes {along} m/s along the ground and {down} m/s into it");
    }

    #[test]
    fn fuel_burns_only_with_air_and_soot_keeps_heat_in() {
        // The mean heat after a while, of fuel whose air is used up or not.
        let after = |used: f32, laws: Laws| {
            let mut gas = heated(1.0);
            gas.stuff.iter_mut().filter(|it| it.x > 0.0).for_each(|it| it.w = used);
            (0..10).for_each(|_| gas.step(0.02, &laws));
            gas.stuff.iter().map(|it| it.x).sum::<f32>()
        };
        let laws = Laws { burns: 8.0, heats: 1.0, breathes: 0.5, ..NOTHING };
        assert!(after(0.0, laws) > 1.4 * after(1.0, laws), "{} with air and {} without", after(0.0, laws), after(1.0, laws));
        let cools = Laws { cools: 4.0, ..NOTHING };
        let kept = Laws { keeps: 0.9, darkens: 30.0, ..cools };
        assert!(after(0.0, kept) > 1.25 * after(0.0, cools), "{} with soot around it and {} without", after(0.0, kept), after(0.0, cools));
    }
}
