//! Finds places in the terrain that suit a purpose.

use glam::{Vec2, vec2};

use crate::brush::average;
use crate::{HeightField, Id, Lake};

/// What kind of place to look for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Site {
    /// Ground no steeper than `slope` degrees for `radius` metres all around.
    Flat {
        radius: f32,
        slope: f32,
    },
    Peak,
    Ridge,
    Cliff,
    Beach,
    Hollow,
}

/// A place and what is worth knowing about it.
#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub place: Vec2,
    pub height: f32,
    /// Named measurements. Lengths are in metres, angles in degrees.
    pub measures: Vec<(&'static str, f32)>,
}

/// The terrain as a grid of the finest tiles of a heightfield.
struct Tiles<'a> {
    ground: &'a HeightField,
    sea: Option<f32>,
    side: usize,
    /// Height in the middle of each tile.
    middle: Vec<f32>,
}

const TILE: f32 = HeightField::TILE;

impl<'a> Tiles<'a> {
    fn new(ground: &'a HeightField, sea: Option<f32>) -> Self {
        let side = (ground.size() / TILE) as usize;
        let mut tiles = Self {
            ground,
            sea,
            side,
            middle: Vec::new(),
        };
        tiles.middle = (0..side * side)
            .map(|index| {
                let place = tiles.place(index);
                ground.height(place.x, place.y)
            })
            .collect();
        tiles
    }

    fn place(&self, index: usize) -> Vec2 {
        let (x, z) = (index % self.side, index / self.side);
        (vec2(x as f32, z as f32) + 0.5) * TILE - 0.5 * self.ground.size()
    }

    /// The lowest and highest point of a tile.
    fn bounds(&self, index: usize) -> (f32, f32) {
        self.ground.bounds(0, index % self.side, index / self.side)
    }

    /// The tiles up to `reach` away, without those beyond the edge.
    fn around(&self, index: usize, reach: usize) -> impl Iterator<Item = usize> + use<> {
        let side = self.side;
        let range = move |at: usize| at.saturating_sub(reach)..(at + reach + 1).min(side);
        let (x, z) = (index % side, index / side);
        range(z).flat_map(move |z| range(x).map(move |x| z * side + x))
    }

    fn at_edge(&self, index: usize, margin: usize) -> bool {
        let (x, z) = (index % self.side, index / self.side);
        let last = self.side - 1 - margin;
        x < margin || z < margin || x > last || z > last
    }

    fn is_wet(&self, height: f32) -> bool {
        self.sea.is_some_and(|sea| height <= sea)
    }

    /// Rise per metre to the east and to the south.
    fn rise(&self, index: usize) -> Vec2 {
        let place = self.place(index);
        let height = |x: f32, z: f32| self.ground.height(place.x + x, place.y + z);
        vec2(
            height(TILE, 0.0) - height(-TILE, 0.0),
            height(0.0, TILE) - height(0.0, -TILE),
        ) / (2.0 * TILE)
    }
}

/// Compass bearing of a direction on the ground: 0 is north, 90 is east.
pub fn bearing(direction: Vec2) -> f32 {
    direction
        .x
        .atan2(-direction.y)
        .to_degrees()
        .rem_euclid(360.0)
}

/// Looks for places, the best first. `near` limits the search to a distance
/// around a place. Places never lie right next to each other.
pub fn find_sites(
    ground: &HeightField,
    sea: Option<f32>,
    site: Site,
    near: Option<(Vec2, f32)>,
    count: usize,
) -> Vec<Found> {
    let tiles = Tiles::new(ground, sea);
    let mut found = match site {
        Site::Flat { radius, slope } => return flat(&tiles, radius, slope, near, count),
        Site::Hollow => return hollows(&tiles, near, count),
        Site::Peak => peaks(&tiles),
        Site::Ridge => ridges(&tiles),
        Site::Cliff => cliffs(&tiles),
        Site::Beach => beaches(&tiles),
    };
    let apart = match site {
        Site::Peak | Site::Beach => 300.0,
        Site::Ridge => 250.0,
        _ => 150.0,
    };
    found.retain(|(_, it)| is_near(it.place, near));
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut chosen: Vec<Found> = Vec::new();
    for (_, it) in found {
        if chosen.len() == count {
            break;
        }
        if chosen
            .iter()
            .all(|other| other.place.distance(it.place) > apart)
        {
            chosen.push(it);
        }
    }
    chosen
}

fn is_near(place: Vec2, near: Option<(Vec2, f32)>) -> bool {
    near.is_none_or(|(middle, within)| place.distance(middle) <= within)
}

fn flat(
    tiles: &Tiles<'_>,
    radius: f32,
    slope: f32,
    near: Option<(Vec2, f32)>,
    count: usize,
) -> Vec<Found> {
    let side = tiles.side;
    // As much as a tile with that slope rises from corner to corner.
    let most = TILE * std::f32::consts::SQRT_2 * slope.to_radians().tan();
    // How far it is from each tile to the next one that is no good.
    let mut room: Vec<f32> = (0..side * side)
        .map(|index| {
            let (low, high) = tiles.bounds(index);
            let good = high - low <= most && !tiles.is_wet(low);
            if good { f32::MAX } else { 0.0 }
        })
        .collect();
    let edge = |room: &mut [f32], index: usize| {
        if tiles.at_edge(index, 1) {
            room[index] = room[index].min(0.5 * TILE);
        }
    };
    let diagonal = TILE * std::f32::consts::SQRT_2;
    for index in 0..side * side {
        edge(&mut room, index);
        if !tiles.at_edge(index, 1) {
            let known = [
                room[index - 1] + TILE,
                room[index - side] + TILE,
                room[index - side - 1] + diagonal,
                room[index - side + 1] + diagonal,
            ];
            room[index] = known.into_iter().fold(room[index], f32::min);
        }
    }
    for index in (0..side * side).rev() {
        if !tiles.at_edge(index, 1) {
            let known = [
                room[index + 1] + TILE,
                room[index + side] + TILE,
                room[index + side + 1] + diagonal,
                room[index + side - 1] + diagonal,
            ];
            room[index] = known.into_iter().fold(room[index], f32::min);
        }
    }
    let mut order: Vec<usize> = (0..side * side)
        .filter(|&index| room[index] > radius && is_near(tiles.place(index), near))
        .collect();
    order.sort_by(|&a, &b| room[b].total_cmp(&room[a]));
    let mut chosen: Vec<(Vec2, f32)> = Vec::new();
    let mut found = Vec::new();
    for index in order {
        if found.len() == count {
            break;
        }
        let (place, size) = (tiles.place(index), room[index] - 0.5 * TILE);
        // Sites may touch, but not overlap.
        if chosen
            .iter()
            .any(|(other, reach)| other.distance(place) < reach + size.min(*reach))
        {
            continue;
        }
        chosen.push((place, size));
        let reach = (size / TILE) as usize;
        let inside = tiles.around(index, reach);
        let inside = inside.filter(|&it| tiles.place(it).distance(place) <= size);
        let (low, high) = inside
            .map(|it| tiles.bounds(it))
            .fold((f32::MAX, f32::MIN), |(low, high), (a, b)| {
                (low.min(a), high.max(b))
            });
        found.push(Found {
            place,
            height: tiles.middle[index],
            measures: vec![("flat_for", size), ("lowest", low), ("highest", high)],
        });
    }
    found
}

/// How far the ground stands above its surroundings, up to `reach` tiles away.
fn rise_above(tiles: &Tiles<'_>, reach: usize) -> Vec<f32> {
    let mean = average(&tiles.middle, tiles.side, reach);
    let pairs = tiles.middle.iter().zip(mean);
    pairs.map(|(height, mean)| height - mean).collect()
}

fn peaks(tiles: &Tiles<'_>) -> Vec<(f32, Found)> {
    let above = rise_above(tiles, 30);
    let top = |index: usize| tiles.bounds(index).1;
    let summits = (0..tiles.middle.len()).filter(|&index| {
        above[index] > 5.0
            && !tiles.is_wet(top(index))
            && tiles.around(index, 5).all(|other| top(other) <= top(index))
    });
    summits
        .map(|index| {
            let found = Found {
                place: tiles.place(index),
                height: top(index),
                measures: vec![("above_surroundings", above[index])],
            };
            (above[index], found)
        })
        .collect()
}

fn ridges(tiles: &Tiles<'_>) -> Vec<(f32, Found)> {
    const STEP: usize = 4;
    let side = tiles.side;
    let above = rise_above(tiles, 12);
    let even = average(&tiles.middle, side, 2);
    (0..side * side)
        .filter(|&index| {
            above[index] > 10.0 && !tiles.at_edge(index, STEP) && !tiles.is_wet(even[index])
        })
        .filter_map(|index| {
            // How the ground bends in each direction. A crest bends down sharply
            // to both sides, and hardly at all along its line.
            let at = |x: isize, z: isize| {
                let offset = (x + z * side as isize) * STEP as isize;
                even[index.wrapping_add_signed(offset)]
            };
            let here = 2.0 * at(0, 0);
            let (xx, zz) = (at(1, 0) + at(-1, 0) - here, at(0, 1) + at(0, -1) - here);
            let xz = 0.25 * (at(1, 1) + at(-1, -1) - at(1, -1) - at(-1, 1));
            let (mean, spread) = (0.5 * (xx + zz), (0.25 * (xx - zz).powi(2) + xz * xz).sqrt());
            let (across, along) = (mean - spread, mean + spread);
            if across > -4.0 || along.abs() > 0.4 * across.abs() {
                return None;
            }
            // The direction in which it bends the most, turned by a right angle.
            let angle = 0.5 * (2.0 * xz).atan2(xx - zz);
            let line = vec2(angle.cos(), angle.sin());
            let bearing = bearing(line) % 180.0;
            let found = Found {
                place: tiles.place(index),
                height: tiles.middle[index],
                measures: vec![
                    ("above_surroundings", above[index]),
                    ("runs_towards", bearing),
                ],
            };
            Some((above[index], found))
        })
        .collect()
}

fn cliffs(tiles: &Tiles<'_>) -> Vec<(f32, Found)> {
    (0..tiles.middle.len())
        .filter_map(|index| {
            let rise = tiles.rise(index);
            let slope = rise.length().atan().to_degrees();
            if slope < 35.0 || tiles.at_edge(index, 2) {
                return None;
            }
            let (low, high) = tiles
                .around(index, 1)
                .map(|it| tiles.bounds(it))
                .fold((f32::MAX, f32::MIN), |(low, high), (a, b)| {
                    (low.min(a), high.max(b))
                });
            let found = Found {
                place: tiles.place(index),
                height: tiles.middle[index],
                measures: vec![
                    ("drop", high - low),
                    ("slope", slope),
                    ("faces", bearing(-rise)),
                ],
            };
            Some((high - low, found))
        })
        .collect()
}

fn beaches(tiles: &Tiles<'_>) -> Vec<(f32, Found)> {
    let Some(sea) = tiles.sea else {
        return Vec::new();
    };
    (0..tiles.middle.len())
        .filter_map(|index| {
            let (low, high) = tiles.bounds(index);
            if low > sea || high <= sea || tiles.at_edge(index, 2) {
                return None;
            }
            let rise = tiles.rise(index);
            let slope = rise.length().atan().to_degrees();
            let found = Found {
                place: tiles.place(index),
                height: tiles.middle[index],
                measures: vec![("slope", slope), ("faces", bearing(-rise))],
            };
            (slope < 12.0).then_some((-slope, found))
        })
        .collect()
}

fn hollows(tiles: &Tiles<'_>, near: Option<(Vec2, f32)>, count: usize) -> Vec<Found> {
    let low = |index: usize| tiles.bounds(index).0;
    let mut pits: Vec<usize> = (0..tiles.middle.len())
        .filter(|&index| {
            !tiles.at_edge(index, 1)
                && !tiles.is_wet(low(index))
                && is_near(tiles.place(index), near)
                && tiles.around(index, 1).all(|other| low(other) >= low(index))
        })
        .collect();
    // Filling takes time, so only those that look deepest get water.
    let depth = |index: usize| {
        let around = tiles.around(index, 3).map(|other| tiles.middle[other]);
        around.fold(0.0, |sum, height| sum + height) - 49.0 * low(index)
    };
    pits.sort_by(|&a, &b| depth(b).total_cmp(&depth(a)));
    let mut found: Vec<(f32, Found)> = Vec::new();
    for index in pits.into_iter().take(40) {
        let place = tiles.place(index);
        let lake = Lake {
            id: Id::default(),
            name: String::new(),
            place,
            level: Lake::BRIM,
        };
        let Some(pool) = lake.fill(tiles.ground, tiles.sea) else {
            continue;
        };
        // Several pits can share the same water.
        let same = |(extent, other): &(f32, Found)| {
            *extent == pool.extent && other.measures[0].1 == pool.brim
        };
        if pool.depth < 1.0 || found.iter().any(same) {
            continue;
        }
        let found_here = Found {
            place,
            height: low(index),
            measures: vec![
                ("rim", pool.brim),
                ("depth", pool.depth),
                ("hectares", pool.extent / 10_000.0),
            ],
        };
        found.push((pool.extent, found_here));
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.truncate(count);
    found.into_iter().map(|(_, found)| found).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ground 2 km wide with samples 4 m apart, whose height follows from the place.
    fn ground(height: impl Fn(Vec2) -> f32) -> HeightField {
        const SIDE: usize = 513;
        let place = |i: usize| vec2((i % SIDE) as f32, (i / SIDE) as f32) * 4.0 - 1024.0;
        HeightField::new(
            2048.0,
            SIDE,
            (0..SIDE * SIDE).map(|i| height(place(i))).collect(),
        )
    }

    fn measure(found: &Found, name: &str) -> f32 {
        let (_, value) = found.measures.iter().find(|(it, _)| *it == name).unwrap();
        *value
    }

    #[test]
    fn bearings_follow_the_compass() {
        for (direction, expected) in [
            (vec2(0.0, -1.0), 0.0),
            (vec2(1.0, 0.0), 90.0),
            (vec2(0.0, 1.0), 180.0),
            (vec2(-1.0, 0.0), 270.0),
        ] {
            assert!((bearing(direction) - expected).abs() < 1e-3);
        }
    }

    #[test]
    fn flat_sites_lie_where_it_is_flat_and_dry() {
        // Hills everywhere, but a disc 200 m wide is level, and so is a lagoon.
        let disc = vec2(300.0, -400.0);
        let lagoon = vec2(-500.0, 500.0);
        let field = ground(|p| {
            let hills = 60.0 + 15.0 * (p.x / 25.0).sin() * (p.y / 25.0).cos();
            match p {
                _ if p.distance(disc) < 200.0 => 50.0,
                _ if p.distance(lagoon) < 300.0 => -5.0,
                _ => hills,
            }
        });
        let site = Site::Flat {
            radius: 80.0,
            slope: 3.0,
        };
        let found = find_sites(&field, Some(0.0), site, None, 5);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].place.distance(disc) < 40.0);
        assert!((140.0..200.0).contains(&measure(&found[0], "flat_for")));
        let elsewhere = Some((vec2(-300.0, -400.0), 300.0));
        assert!(find_sites(&field, Some(0.0), site, elsewhere, 5).is_empty());
    }

    #[test]
    fn peaks_come_in_order_and_ridges_know_their_direction() {
        let cone = |p: Vec2, at: Vec2, tall: f32| (tall - 0.5 * p.distance(at)).max(0.0);
        let (a, b) = (vec2(-600.0, -600.0), vec2(500.0, 300.0));
        let field = ground(|p| cone(p, a, 120.0).max(cone(p, b, 200.0)));
        let found = find_sites(&field, None, Site::Peak, None, 5);
        assert_eq!(found.len(), 2);
        assert!(found[0].place.distance(b) < 20.0 && found[1].place.distance(a) < 20.0);
        assert!((found[0].height - 200.0).abs() < 5.0);

        // A crest from the south-west to the north-east.
        let field = ground(|p| (100.0 - 0.6 * (p.x + p.y).abs()).max(0.0));
        let found = find_sites(&field, None, Site::Ridge, None, 4);
        assert!(!found.is_empty());
        for it in &found {
            assert!((it.place.x + it.place.y).abs() < 40.0, "{it:?}");
            assert!((measure(it, "runs_towards") - 45.0).abs() < 5.0, "{it:?}");
        }
    }

    #[test]
    fn cliffs_and_beaches_face_downhill() {
        // Land in the west that drops 80 m within 40 m at x = 0, then a gentle
        // shore down to the sea at x = 500.
        let field = ground(|p| {
            let cliff = 80.0 * (1.0 - ((p.x + 20.0) / 40.0).clamp(0.0, 1.0));
            cliff + (500.0 - p.x.max(0.0)) * 0.05
        });
        let cliff = &find_sites(&field, Some(0.0), Site::Cliff, None, 1)[0];
        assert!(cliff.place.x.abs() < 30.0);
        assert!((measure(cliff, "faces") - 90.0).abs() < 2.0);
        assert!((70.0..90.0).contains(&measure(cliff, "drop")), "{cliff:?}");
        let beach = &find_sites(&field, Some(0.0), Site::Beach, None, 1)[0];
        assert!((beach.place.x - 500.0).abs() < 20.0, "{beach:?}");
        assert!((measure(beach, "slope") - 2.86).abs() < 0.2);
        assert!(find_sites(&field, None, Site::Beach, None, 1).is_empty());
    }

    #[test]
    fn hollows_say_how_much_they_hold() {
        let bowl = |p: Vec2, at: Vec2, wide: f32, deep: f32| {
            -deep * (1.0 - p.distance(at) / wide).max(0.0)
        };
        let (a, b) = (vec2(-400.0, 0.0), vec2(500.0, 200.0));
        let field = ground(|p| 100.0 + bowl(p, a, 100.0, 30.0) + bowl(p, b, 250.0, 20.0));
        let found = find_sites(&field, None, Site::Hollow, None, 5);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].place.distance(b) < 20.0, "the largest comes first");
        assert!((measure(&found[0], "depth") - 20.0).abs() < 1.0);
        assert!((measure(&found[1], "rim") - 100.0).abs() < 0.5);
    }
}
