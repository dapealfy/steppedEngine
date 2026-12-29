//! Where the rooms of a home are, and which doors lead from one to the next. Each kind of home knows its outline and its
//! windows already. Here it is divided, and windows move aside where a wall would meet them from inside. See rooms.rs.

use glam::{Vec2, vec2};

use crate::dice::Dice;
use crate::parts::Fill;
use crate::rooms::{Chamber, HALF, OUT, Opens, Rect, Use, sides};

/// The rooms of a floor and everything that opens their walls.
#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub rooms: Vec<Chamber>,
    pub opens: Vec<Opens>,
}

/// How wide and how high a door between two rooms is.
const DOOR: [f32; 2] = [0.86, 2.06];
/// Something in a wall keeps so far away from the next wall and from the next opening.
const CLEAR: f32 = 0.16;

/// From the outer faces of the walls to the middle of them.
fn inset([x0, z0, x1, z1]: Rect) -> Rect {
    [x0 + HALF, z0 + HALF, x1 - HALF, z1 - HALF]
}

fn room(area: Rect, of: Use) -> Chamber {
    Chamber { area, of }
}

/// Whether a place lies on one of the sides of a room.
fn on_its_edge([x0, z0, x1, z1]: Rect, at: Vec2) -> bool {
    let near = |a: f32, b: f32| (a - b).abs() < 0.02;
    let (across, along) = ((x0 - 0.02..x1 + 0.02).contains(&at.x), (z0 - 0.02..z1 + 0.02).contains(&at.y));
    (across && (near(at.y, z0) || near(at.y, z1))) || (along && (near(at.x, x0) || near(at.x, x1)))
}

impl Plan {
    /// Puts a door into the wall between two rooms, towards one of the ends of that wall.
    fn join(&mut self, one: usize, other: usize, fill: Fill, dice: &mut Dice) {
        let (a, b) = (self.rooms[one].area, self.rooms[other].area);
        let shares = |low: usize, high: usize| [a[low].max(b[low]), a[high].min(b[high])];
        let upright = (a[2] - b[0]).abs() < 0.02 || (a[0] - b[2]).abs() < 0.02;
        let [from, to] = if upright { shares(1, 3) } else { shares(0, 2) };
        let near = HALF + CLEAR + 0.5 * DOOR[0];
        if to - from < 2.0 * near {
            return;
        }
        let along = if dice.chance(0.5) { from + near } else { to - near };
        let at = if upright { vec2(if (a[2] - b[0]).abs() < 0.02 { a[2] } else { a[0] }, along) } else { vec2(along, if (a[3] - b[1]).abs() < 0.02 { a[3] } else { a[1] }) };
        self.opens.push(Opens { at, wide: DOOR[0], up: [0.0, DOOR[1]], fill });
    }

    /// Whether a window so wide fits into the wall there: that is the side of one room only, and it keeps clear of the
    /// corners of that and of what else is in the wall.
    fn fits(&self, at: Vec2, wide: f32, others: &[Opens]) -> bool {
        let reach = 0.5 * wide + HALF + CLEAR;
        let on_a_side = |area: Rect| {
            (0..4).any(|side| {
                let [from, to] = sides(area)[side];
                let (off, way) = (at - from, (to - from).normalize_or(Vec2::X));
                off.dot(OUT[side]).abs() < 0.02 && (reach..from.distance(to) - reach).contains(&off.dot(way))
            })
        };
        let clear = others.iter().all(|it| (it.at - at).abs().min_element() > 0.02 || it.at.distance(at) > 0.5 * (it.wide + wide) + CLEAR);
        clear && self.rooms.iter().filter(|it| on_a_side(it.area)).count() == 1
    }

    /// Moves windows along their walls until no other wall meets them, and leaves out those for which there is no room.
    fn settle(&mut self) {
        let ends = self.rooms.iter().fold([f32::MAX, f32::MIN], |ends, it| [ends[0].min(it.area[0]), ends[1].max(it.area[2])]);
        let (mut done, windows): (Vec<Opens>, Vec<Opens>) = self.opens.iter().partition(|it| it.is_way());
        for mut it in windows {
            if self.rooms.iter().any(|room| room.of == Use::Bath && on_its_edge(room.area, it.at)) {
                // Nobody looks into a bathroom.
                (it.wide, it.up) = (it.wide.min(0.6), [1.62, 2.12]);
            }
            let line = if ends.iter().any(|end| (it.at.x - end).abs() < 0.02) { Vec2::Y } else { Vec2::X };
            let shifts = (0..=14).flat_map(|step| [0.1 * step as f32, -0.1 * step as f32]);
            if let Some(at) = shifts.map(|shift| it.at + line * shift).find(|at| self.fits(*at, it.wide, &done)) {
                done.push(Opens { at, ..it });
            }
        }
        self.opens = done;
    }
}

/// A house whose porch takes one of its front corners: the living room is behind the porch, which reaches from `porch[0]`
/// to `porch[1]` and back to `behind`. All of these are the outer faces of its walls. Beside it are a bedroom towards the
/// street and the kitchen behind that.
pub(crate) fn house(outline: Rect, porch: [f32; 2], behind: f32, outer: Vec<Opens>, inner: Fill, dice: &Dice) -> Plan {
    let mut dice = dice.fork(61);
    let left = porch[0] < outline[0] + 0.01;
    let [x0, z0, x1, z1] = inset(outline);
    let (back, between) = (behind + HALF, if left { porch[1] + HALF } else { porch[0] - HALF });
    let (hall, wing) = if left { ([x0, between], [between, x1]) } else { ([between, x1], [x0, between]) };
    let mut plan = Plan { rooms: Vec::new(), opens: outer };
    // A long living room leaves a second bedroom behind it.
    let long = z1 - back;
    let until = if long > 7.4 { back + long * dice.range(0.52, 0.6) } else { z1 };
    plan.rooms.push(room([hall[0], back, hall[1], until], Use::Living));
    // The kitchen needs a door to it as well, and the bathroom between both if there is one.
    let low = back + 1.5;
    let first = (z0 + dice.range(3.2, 4.2)).max(low);
    let rest = until - first;
    let bath = (rest > 3.7 && z1 - first > 4.6).then(|| first + dice.range(1.9, 2.3));
    let kitchen = bath.or((rest > 1.4 && z1 - first > 2.0).then_some(first));
    plan.rooms.push(room([wing[0], z0, wing[1], kitchen.map_or(z1, |_| first)], Use::Bedroom));
    plan.join(0, 1, inner, &mut dice);
    if let Some(kitchen) = kitchen {
        // One that would be long and empty has another room behind it.
        let ends = if z1 - kitchen > 5.4 { z1 - dice.range(2.1, 2.5) } else { z1 };
        plan.rooms.push(room([wing[0], kitchen, wing[1], ends], Use::Kitchen));
        plan.join(0, 2, if dice.chance(0.5) { Fill::Through } else { inner }, &mut dice);
        if ends < z1 {
            plan.rooms.push(room([wing[0], ends, wing[1], z1], if bath.is_some() { Use::Bedroom } else { Use::Bath }));
            plan.join(2, 3, inner, &mut dice);
        }
    }
    if let Some(bath) = bath {
        plan.rooms.push(room([wing[0], first, wing[1], bath], Use::Bath));
        plan.join(0, plan.rooms.len() - 1, inner, &mut dice);
    }
    if until < z1 {
        plan.rooms.push(room([hall[0], until, hall[1], z1], Use::Bedroom));
        plan.join(0, plan.rooms.len() - 1, inner, &mut dice);
    }
    plan.settle();
    plan
}

/// A small home: one enters the larger room, `door` is where along x. The bedroom is beside it, and behind them are the
/// kitchen and the bathroom if there is enough room.
pub(crate) fn cottage(outline: Rect, door: f32, outer: Vec<Opens>, inner: Fill, dice: &Dice) -> Plan {
    let mut dice = dice.fork(61);
    let [x0, z0, x1, z1] = inset(outline);
    let (long, deep, middle) = (x1 - x0, z1 - z0, 0.5 * (x0 + x1));
    let mut plan = Plan { rooms: Vec::new(), opens: outer };
    // It keeps some wall between that door and the bedroom.
    let left = if (door - middle).abs() < 0.3 { dice.chance(0.5) } else { door < middle };
    let share = dice.range(0.54, 0.62) * long;
    let between = if left { (x0 + share).max(door + 0.85) } else { (x1 - share).min(door - 0.85) };
    let rest = if left { x1 - between } else { between - x0 };
    if rest < 2.3 || deep < 2.5 {
        plan.rooms.push(room([x0, z0, x1, z1], Use::Everything));
        plan.settle();
        return plan;
    }
    let until = if deep > 4.9 { z1 - dice.range(2.0, 2.4) } else { z1 };
    let whole = deep > 6.0;
    let (first, second) = if left { ([x0, between], [between, x1]) } else { ([between, x1], [x0, between]) };
    plan.rooms.push(room([first[0], z0, first[1], until], Use::Living));
    plan.rooms.push(room([second[0], z0, second[1], if whole { until } else { z1 }], Use::Bedroom));
    plan.join(0, 1, inner, &mut dice);
    if until < z1 {
        plan.rooms.push(room([first[0], until, first[1], z1], Use::Kitchen));
        plan.join(0, 2, if dice.chance(0.6) { Fill::Through } else { inner }, &mut dice);
        if whole {
            plan.rooms.push(room([second[0], until, second[1], z1], Use::Bath));
            plan.join(2, 3, inner, &mut dice);
        }
    }
    plan.settle();
    plan
}

/// A villa with `count` doors of glass along its front and along its back. One room reaches from one side to the other,
/// and beside it are a bedroom and a kitchen. The walls between them stand between those doors.
pub(crate) fn villa(outline: Rect, count: usize, outer: Vec<Opens>, inner: Fill, dice: &Dice) -> Plan {
    let mut dice = dice.fork(61);
    let [x0, z0, x1, z1] = inset(outline);
    let kept = (0.6 * count as f32).round().clamp(1.0, count as f32 - 1.0);
    let wide = (outline[2] - outline[0]) * kept / count as f32;
    let left = dice.chance(0.5);
    let between = if left { outline[0] + wide } else { outline[2] - wide };
    let (hall, wing) = if left { ([x0, between], [between, x1]) } else { ([between, x1], [x0, between]) };
    let deep = z1 - z0;
    let bath = if deep > 7.6 { dice.range(2.0, 2.4) } else { 0.0 };
    let middle = z0 + (deep - bath) * dice.range(0.5, 0.56);
    let mut plan = Plan { rooms: vec![room([hall[0], z0, hall[1], z1], Use::Living), room([wing[0], z0, wing[1], middle], Use::Kitchen), room([wing[0], middle + bath, wing[1], z1], Use::Bedroom)], opens: outer };
    plan.join(0, 1, Fill::Through, &mut dice);
    plan.join(0, 2, inner, &mut dice);
    if bath > 0.0 {
        plan.rooms.push(room([wing[0], middle, wing[1], middle + bath], Use::Bath));
        plan.join(0, 3, inner, &mut dice);
    }
    plan.settle();
    plan
}

/// A single room, as in the pavilions of a compound.
pub(crate) fn single(outline: Rect, of: Use, outer: Vec<Opens>) -> Plan {
    let mut plan = Plan { rooms: vec![room(inset(outline), of)], opens: outer };
    plan.settle();
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesh::{Paint, look};

    const WOOD: Fill = Fill::Door(Paint::new(look::JOINERY, [120, 80, 50]));
    const GLASS: Fill = Fill::Window { frame: Paint::new(look::JOINERY, [220; 3]), panes: [2, 1] };

    fn window(x: f32, z: f32) -> Opens {
        Opens { at: vec2(x, z), wide: 1.0, up: [0.9, 2.0], fill: GLASS }
    }

    /// Whether every room is reached from the first one, which has the door to the outside.
    fn hangs_together(plan: &Plan) -> bool {
        let leads = |a: usize, b: usize| {
            plan.opens.iter().filter(|it| it.is_way()).any(|it| {
                let on = |room: usize| {
                    let [x0, z0, x1, z1] = plan.rooms[room].area;
                    (x0 - 0.02..x1 + 0.02).contains(&it.at.x) && (z0 - 0.02..z1 + 0.02).contains(&it.at.y)
                };
                on(a) && on(b)
            })
        };
        // Some are behind the kitchen.
        (1..plan.rooms.len()).all(|it| leads(0, it) || (leads(0, 2) && leads(2, it)))
    }

    #[test]
    fn every_room_of_a_house_has_a_door_and_no_wall_stands_in_a_window() {
        for seed in 0..300 {
            let mut dice = Dice::new(seed);
            let (wide, deep) = (dice.range(8.0, 12.0), dice.range(5.5, 13.0));
            let half = 0.5 * wide;
            let porch = dice.range(0.42, 0.6) * wide;
            let porch = if dice.chance(0.5) { [-half, porch - half] } else { [half - porch, half] };
            let behind = dice.range(1.6, 2.4);
            let outer = vec![window(-0.3 * wide, deep - HALF), window(0.1, deep - HALF), window(0.35 * wide, deep - HALF), window(half - HALF, 0.55 * deep), window(HALF - half, 0.8 * deep)];
            let plan = house([-half, 0.0, half, deep], porch, behind, outer, WOOD, &dice);
            assert!(hangs_together(&plan), "seed {seed}: {plan:?}");
            for it in plan.opens.iter().filter(|it| !it.is_way()) {
                let corners = plan.rooms.iter().flat_map(|it| sides(it.area).map(|[corner, _]| corner));
                let crossed = corners.map(|corner| (corner - it.at).abs()).any(|off| off.min_element() < 0.02 && off.max_element() < 0.5 * it.wide + HALF);
                assert!(!crossed, "seed {seed}: {it:?} in {:?}", plan.rooms);
            }
        }
    }

    #[test]
    fn cottages_and_villas_hang_together_as_well() {
        for seed in 0..300 {
            let mut dice = Dice::new(seed);
            let (half, deep) = (0.5 * dice.range(4.5, 9.5), dice.range(2.8, 7.2));
            let door = half * dice.pick(&[-0.5, 0.0, 0.5]);
            let way = Opens { at: vec2(door, HALF), wide: 0.95, up: [0.0, 2.1], fill: WOOD };
            let plan = cottage([-half, 0.0, half, deep], door, vec![way], WOOD, &dice);
            assert!(hangs_together(&plan), "seed {seed}: {plan:?}");
            // The door from outside leads into one room.
            assert!(plan.fits(way.at, 0.6, &[]), "seed {seed}: {plan:?}");
            let plan = villa([-6.0, 0.0, 6.0, dice.range(6.0, 11.0)], 4 + dice.below(2), Vec::new(), WOOD, &dice);
            assert!(hangs_together(&plan), "seed {seed}: {plan:?}");
        }
    }
}
