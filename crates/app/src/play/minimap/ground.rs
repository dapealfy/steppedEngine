//! The ground of the maps: land, deep water, sand, hills and rice fields, and a little relief, in the
//! colours of every map that there is. The shore is also kept as shapes of its own, so that it stays
//! sharp however close one looks.

use egui::{Color32, ColorImage};
use glam::{Vec2, vec2};
use studio_core::Scene;
use studio_play::{Land, Rice};

use super::inks::ALL;

/// One colour for each kind of map.
pub(super) type Colours = [Color32; ALL.len()];

/// Texels along each side at most: four metres each on the largest island.
const SIDE: usize = 2048;

/// One square of the grid that the shore runs through.
pub(super) struct Shore {
    /// Its middle and half its side, in metres.
    pub middle: Vec2,
    pub half: f32,
    /// Its part that is land, as a ring of points, and the colour of that on every map.
    pub land: Vec<Vec2>,
    pub colours: Colours,
    /// Where the water ends.
    pub edge: Vec<[Vec2; 2]>,
}

pub(super) struct Picture {
    /// One for each kind of map.
    pub images: Vec<ColorImage>,
    pub shore: Vec<Shore>,
}

/// A picture of the whole world from above, north at the top. `rice` says where
/// rice grows, once that is known.
pub(super) fn picture(land: &Land, scene: &Scene, rice: Option<&Rice>) -> Picture {
    let field = &land.heights;
    let side = (field.resolution() - 1).clamp(1, SIDE);
    let world = field.size();
    let cell = world / side as f32;
    let place = |x: f32, z: f32| (vec2(x, z) / side as f32 - 0.5) * world;
    let sea = land.sea.unwrap_or(f32::NEG_INFINITY);
    // The middle of every texel lies on a sample of the ground, or next to one.
    // Taking that is far quicker than working out the height between them.
    let last = field.resolution() - 1;
    let sample = |i: usize| (2 * i + 1) * last / (2 * side);
    let heights: Vec<f32> = rows(side, |z| {
        let row = &field.heights()[sample(z) * (last + 1)..][..last + 1];
        (0..side).map(|x| row[sample(x)]).collect()
    });
    // Beyond the edges of the world the ground goes on as at them.
    let height = |x: isize, z: isize| {
        let inside = |it: isize| it.clamp(0, side as isize - 1) as usize;
        heights[inside(z) * side + inside(x)]
    };

    // How deep every texel lies under water; above it, less than nothing.
    let index = |p: Vec2| {
        ((p / world + 0.5) * side as f32)
            .round()
            .max(Vec2::ZERO)
            .as_uvec2()
            .min(glam::UVec2::splat(side as u32))
    };
    let mut depth: Vec<f32> = heights.iter().map(|&h| (sea - h).max(-1000.0)).collect();
    for pool in &land.pools {
        for [low, high] in &pool.strips {
            let (start, end) = (index(*low), index(*high));
            for z in start.y as usize..end.y as usize {
                for x in start.x as usize..end.x as usize {
                    let i = z * side + x;
                    depth[i] = depth[i].max(pool.surface - heights[i]);
                }
            }
        }
    }

    // How much every texel is part of a town.
    let mut town = vec![0.0_f32; side * side];
    for it in scene.towns.iter().filter(|it| it.visible && it.density > 0.0) {
        let (start, end) = (index(it.centre - it.radius), index(it.centre + it.radius));
        for z in start.y as usize..end.y as usize {
            for x in start.x as usize..end.x as usize {
                let away = place(x as f32 + 0.5, z as f32 + 0.5).distance(it.centre);
                let share = smooth(it.radius, 0.8 * it.radius, away) * it.density.min(1.0);
                town[z * side + x] = town[z * side + x].max(share);
            }
        }
    }

    // How much of the ground at a place is rice field.
    let paddy = |p: Vec2| -> f32 {
        let Some(rice) = rice else { return 0.0 };
        let (count, squares) = (rice.0, &rice.1);
        let at = (p / world + 0.5) * count as f32 - 0.5;
        let (first, share) = (at.floor(), at - at.floor());
        let grows = |x: f32, z: f32| {
            let inside = |it: f32| (it.max(0.0) as usize).min(count - 1);
            f32::from(u8::from(squares.get(inside(z) * count + inside(x)).copied().unwrap_or(false)))
        };
        let row = |z: f32| grows(first.x, z) * (1.0 - share.x) + grows(first.x + 1.0, z) * share.x;
        row(first.y) * (1.0 - share.y) + row(first.y + 1.0) * share.y
    };

    // The colours that the ground of a texel would have if it were dry.
    let dry = |x: isize, z: isize| -> Colours {
        let i = z as usize * side + x as usize;
        let h = height(x, z);
        let p = place(x as f32 + 0.5, z as f32 + 0.5);
        let across = vec2(height(x + 1, z) - height(x - 1, z), height(x, z + 1) - height(x, z - 1));
        let slope = across.length() / (2.0 * cell);
        let high = if sea.is_finite() { h - sea } else { h };
        // Banks at the water are not woods.
        let wooded = (smooth(0.16, 0.34, slope) * smooth(3.0, 9.0, high)).max(smooth(36.0, 68.0, high));
        let (rice, rocky) = (paddy(p), smooth(0.9, 1.3, slope));
        // Low ground with the sea close by is beach.
        let mut sandy = 0.0;
        if high < 2.6 && sea.is_finite() {
            let near = [(1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0), (-1, -1), (0, -1), (1, -1)];
            if near.iter().any(|&(dx, dz)| height(x + 5 * dx, z + 5 * dz) <= sea) {
                sandy = smooth(2.6, 1.6, high);
            }
        }
        // Light from the north-west.
        let rise = (height(x + 1, z + 1) - height(x - 1, z - 1)) / (2.0 * cell);
        ALL.map(|inks| {
            let earth = &inks.earth;
            let mut colour = mix(earth.land, earth.town, town[i]);
            for (other, share) in [(earth.wood, wooded), (earth.paddy, rice), (earth.rock, rocky), (earth.sand, sandy)] {
                colour = mix(colour, other, share);
            }
            let shade = 1.0 + (rise * 0.17).clamp(-0.13, 0.1) * earth.relief;
            let [r, g, b] = colour.map(|it| (it * shade).min(255.0) as u8);
            Color32::from_rgb(r, g, b)
        })
    };

    let wet = ALL.map(|it| it.water);
    let pixels: Vec<Colours> = rows(side, |z| {
        let colour = |x: usize| if depth[z * side + x] >= 0.0 { wet } else { dry(x as isize, z as isize) };
        (0..side).map(colour).collect()
    });
    let images = (0..ALL.len()).map(|it| ColorImage::new([side, side], pixels.iter().map(|all| all[it]).collect())).collect();

    // Where the shore runs between the middles of four texels.
    let mut shore = Vec::new();
    for z in 0..side - 1 {
        for x in 0..side - 1 {
            let corners = [(x, z), (x + 1, z), (x + 1, z + 1), (x, z + 1)];
            let deep = corners.map(|(x, z)| depth[z * side + x]);
            let wet = deep.map(|it| it >= 0.0);
            if wet.iter().all(|&it| it == wet[0]) {
                continue;
            }
            let at = corners.map(|(x, z)| place(x as f32 + 0.5, z as f32 + 0.5));
            let (mut ring, mut crossings) = (Vec::with_capacity(6), Vec::with_capacity(4));
            let mut colours = None;
            // Whether the first crossing leads from the water onto land.
            let mut ashore = None;
            for here in 0..4 {
                let next = (here + 1) % 4;
                if !wet[here] {
                    ring.push(at[here]);
                    let (cx, cz) = corners[here];
                    colours.get_or_insert_with(|| dry(cx as isize, cz as isize));
                }
                if wet[here] != wet[next] {
                    let share = deep[here] / (deep[here] - deep[next]);
                    let crossing = at[here].lerp(at[next], share.clamp(0.0, 1.0));
                    ring.push(crossing);
                    crossings.push(crossing);
                    ashore.get_or_insert(wet[here]);
                }
            }
            // The water ends from where the ring leaves a corner of land to where
            // it comes back.
            if ashore == Some(true) {
                crossings.rotate_left(1);
            }
            shore.push(Shore {
                middle: 0.5 * (at[0] + at[2]),
                half: 0.5 * cell,
                land: ring,
                colours: colours.unwrap_or(ALL.map(|it| it.water)),
                edge: crossings.chunks_exact(2).map(|it| [it[0], it[1]]).collect(),
            });
        }
    }
    Picture { images, shore }
}

/// All `count` rows, one after another, made several at a time: the picture has
/// millions of texels and is wanted as Play begins.
fn rows<T: Send>(count: usize, row: impl Fn(usize) -> Vec<T> + Sync) -> Vec<T> {
    let workers = std::thread::available_parallelism().map_or(4, |it| it.get()).min(8);
    let share = count.div_ceil(workers);
    let row = &row;
    std::thread::scope(|scope| {
        let parts: Vec<_> = (0..count)
            .step_by(share)
            .map(|first| scope.spawn(move || (first..(first + share).min(count)).flat_map(row).collect::<Vec<T>>()))
            .collect();
        parts.into_iter().flat_map(|it| it.join().expect("a part of the map's picture")).collect()
    })
}

fn mix(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|i| from[i] + (to[i] - from[i]) * share)
}

/// 0 at `from`, 1 at `to`, and smooth between, whichever of the two is larger.
fn smooth(from: f32, to: f32, value: f32) -> f32 {
    let share = ((value - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}
