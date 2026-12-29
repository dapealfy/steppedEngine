//! The signs on the maps: round badges that keep their size at every zoom, as
//! the blips of a game do, each in a colour of its own with a dark rim. Each
//! picture is drawn once here, with smooth edges, and kept as a texture.

use std::collections::HashMap;

use egui::{Color32, ColorImage, Painter, Pos2, Rect, TextureHandle, TextureOptions, pos2, vec2};
use glam::{Vec2, vec2 as v};

/// What a sign stands for. Where two would overlap, the one named first wins.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum Kind {
    /// Where the story wants the player to go.
    Mission,
    /// Where the player wants to go: a pin, with its tip on the spot.
    Destination,
    Race,
    Airport,
    Surf,
    Fish,
    Harbour,
    Scooter,
    Ride,
    Guns,
    Landmark,
    Club,
    Fuel,
    Clothes,
    Food,
    Market,
    Shop,
    Temple,
}

/// How much of its picture a round badge takes up. The rest is for its shadow.
const BADGE: f32 = 0.82;
/// How far below the middle of its picture the tip of a pin is.
const TIP: f32 = 0.92;

impl Kind {
    pub fn colour(self) -> Color32 {
        let [r, g, b] = match self {
            Self::Mission => [255, 193, 7],
            // As the way to it.
            Self::Destination => [255, 164, 36],
            Self::Scooter => [38, 166, 76],
            Self::Ride => [255, 122, 26],
            Self::Guns => [104, 112, 48],
            Self::Airport => [92, 112, 154],
            Self::Race => [58, 62, 72],
            Self::Surf => [0, 184, 204],
            Self::Fish => [20, 150, 196],
            Self::Harbour => [30, 68, 128],
            Self::Landmark => [156, 104, 58],
            Self::Club => [170, 60, 198],
            Self::Fuel => [22, 116, 232],
            Self::Clothes => [220, 70, 122],
            Self::Food => [208, 42, 36],
            Self::Market => [120, 166, 38],
            Self::Shop => [10, 146, 138],
            Self::Temple => [178, 70, 48],
        };
        Color32::from_rgb(r, g, b)
    }

    /// As the legend calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Mission => "Mission",
            Self::Destination => "Destination",
            Self::Scooter => "Scooter rental",
            Self::Ride => "RydeGo pick-up",
            Self::Guns => "Gun dealer",
            Self::Airport => "Airport",
            Self::Race => "Bike race",
            Self::Surf => "Surfing",
            Self::Fish => "Fish market",
            Self::Harbour => "Harbour",
            Self::Landmark => "Landmark",
            Self::Club => "Night club",
            Self::Fuel => "Gas station",
            Self::Clothes => "Clothes shop",
            Self::Food => "Fast food",
            Self::Market => "Flea market",
            Self::Shop => "Mini mart",
            Self::Temple => "Temple",
        }
    }

    /// What matters less only appears this close, in points for a metre.
    pub fn shown_from(self) -> f32 {
        match self {
            Self::Shop => 0.45,
            Self::Temple => 0.25,
            _ => 0.0,
        }
    }
}

/// The pictures of the signs, made as they are first needed.
#[derive(Default)]
pub(super) struct Icons(HashMap<(Kind, u32), TextureHandle>);

impl Icons {
    /// A sign `size` points across with its middle at `at`, `flat` times as high
    /// as wide where it lies on a leaning map. The pin of a destination has its
    /// tip at `at` instead.
    pub fn draw(&mut self, painter: &Painter, kind: Kind, at: Pos2, size: f32, flat: f32) {
        let side = size / BADGE;
        let pixels = (side * painter.pixels_per_point()).round().clamp(8.0, 256.0) as u32;
        let texture = self.0.entry((kind, pixels)).or_insert_with(|| {
            let image = picture(kind, pixels as usize);
            painter
                .ctx()
                .load_texture(format!("Map sign {kind:?}"), image, TextureOptions::LINEAR)
        });
        let middle = match kind {
            Kind::Destination => at - vec2(0.0, TIP * 0.5 * side * flat),
            _ => at,
        };
        painter.image(
            texture.id(),
            Rect::from_center_size(middle, vec2(side, side * flat)),
            Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}

/// A piece of a picture, which goes from -1 to 1 both ways, with y downwards.
enum Part {
    Disc(Vec2, f32),
    /// A rectangle with round corners: two corners and their radius.
    Block(Vec2, Vec2, f32),
    Shape(Vec<Vec2>),
    /// A line of this half width, with round ends and joints.
    Line(Vec<Vec2>, f32),
}

impl Part {
    fn holds(&self, p: Vec2) -> bool {
        match self {
            Self::Disc(middle, radius) => p.distance_squared(*middle) <= radius * radius,
            Self::Block(low, high, radius) => {
                let out = (p - 0.5 * (*low + *high)).abs() - (0.5 * (*high - *low) - Vec2::splat(*radius));
                out.max(Vec2::ZERO).length() + out.max_element().min(0.0) <= *radius
            }
            Self::Shape(points) => {
                // Inside, if a ray to the right crosses an odd number of edges.
                let mut inside = false;
                let mut last = points[points.len() - 1];
                for &next in points {
                    if (next.y > p.y) != (last.y > p.y)
                        && p.x < next.x + (p.y - next.y) * (last.x - next.x) / (last.y - next.y)
                    {
                        inside = !inside;
                    }
                    last = next;
                }
                inside
            }
            Self::Line(points, half) => points.windows(2).any(|ends| {
                let (from, along) = (ends[0], ends[1] - ends[0]);
                let share = ((p - from).dot(along) / along.length_squared()).clamp(0.0, 1.0);
                p.distance(from + along * share) <= *half
            }),
        }
    }

    /// The same, smaller by a factor around the middle of the picture.
    fn shrunk(self, by: f32) -> Self {
        let all = |points: Vec<Vec2>| points.into_iter().map(|it| it * by).collect();
        match self {
            Self::Disc(middle, radius) => Self::Disc(middle * by, radius * by),
            Self::Block(low, high, radius) => Self::Block(low * by, high * by, radius * by),
            Self::Shape(points) => Self::Shape(all(points)),
            Self::Line(points, half) => Self::Line(all(points), half * by),
        }
    }
}

/// The drawing inside a badge. A part that is cut shows the badge again.
fn glyph(kind: Kind) -> Vec<(Part, bool)> {
    use Part::{Block, Disc, Line, Shape};
    let ink = |part| (part, false);
    let cut = |part| (part, true);
    let shape = |points: &[(f32, f32)]| Shape(points.iter().map(|&(x, y)| v(x, y)).collect());
    let line = |points: &[(f32, f32)], half| Line(points.iter().map(|&(x, y)| v(x, y)).collect(), half);
    // Its right half is the left one in a mirror.
    let both = |points: &[(f32, f32)]| {
        let mirrored: Vec<(f32, f32)> = points.iter().map(|&(x, y)| (-x, y)).collect();
        [ink(shape(points)), ink(shape(&mirrored))]
    };
    match kind {
        // A star.
        Kind::Mission => {
            let point = |index: usize| {
                let turn = index as f32 * std::f32::consts::PI / 5.0;
                let reach = if index.is_multiple_of(2) { 1.08 } else { 0.46 };
                v(turn.sin(), -turn.cos()) * reach + v(0.0, 0.08)
            };
            vec![ink(Shape((0..10).map(point).collect()))]
        }
        // Its pin is drawn whole, without a badge.
        Kind::Destination => Vec::new(),
        // A scooter from the side.
        Kind::Scooter => vec![
            ink(shape(&[
                (-0.90, 0.24), (-0.80, -0.08), (-0.12, -0.08), (0.04, 0.24), (0.30, 0.26),
                (0.40, -0.52), (0.62, -0.52), (0.60, 0.46), (0.12, 0.56), (-0.24, 0.50), (-0.34, 0.26),
            ])),
            ink(Block(v(-0.74, -0.28), v(-0.06, -0.04), 0.11)),
            ink(line(&[(0.52, -0.46), (0.36, -0.76), (0.72, -0.76)], 0.09)),
            cut(Disc(v(-0.56, 0.50), 0.34)),
            cut(Disc(v(0.62, 0.50), 0.34)),
            ink(Disc(v(-0.56, 0.50), 0.27)),
            cut(Disc(v(-0.56, 0.50), 0.10)),
            ink(Disc(v(0.62, 0.50), 0.27)),
            cut(Disc(v(0.62, 0.50), 0.10)),
        ],
        // A car from the front.
        Kind::Ride => vec![
            ink(shape(&[(-0.70, 0.0), (-0.48, -0.60), (0.48, -0.60), (0.70, 0.0)])),
            cut(shape(&[(-0.48, -0.06), (-0.35, -0.44), (0.35, -0.44), (0.48, -0.06)])),
            ink(Block(v(-0.90, -0.08), v(0.90, 0.52), 0.18)),
            cut(Disc(v(-0.56, 0.22), 0.15)),
            cut(Disc(v(0.56, 0.22), 0.15)),
            ink(Block(v(-0.78, 0.44), v(-0.46, 0.80), 0.09)),
            ink(Block(v(0.46, 0.44), v(0.78, 0.80), 0.09)),
            ink(Block(v(-0.22, -0.86), v(0.22, -0.66), 0.07)),
        ],
        // A pistol.
        Kind::Guns => vec![
            ink(Block(v(-0.84, -0.62), v(0.96, -0.20), 0.06)),
            ink(Block(v(-0.78, -0.74), v(-0.60, -0.56), 0.02)),
            ink(Block(v(0.76, -0.74), v(0.88, -0.56), 0.02)),
            ink(shape(&[(-0.84, -0.13), (0.62, -0.13), (0.62, 0.06), (-0.08, 0.08), (-0.28, 0.86), (-0.86, 0.86), (-0.66, 0.12), (-0.84, 0.02)])),
            ink(line(&[(0.42, 0.02), (0.36, 0.32), (0.18, 0.40), (-0.14, 0.38)], 0.065)),
        ],
        // A chequered flag on its pole.
        Kind::Race => {
            let mut parts = vec![ink(Block(v(-0.88, -0.94), v(-0.68, 1.0), 0.08)), ink(Block(v(-0.74, -0.88), v(0.96, 0.32), 0.03))];
            let square = |index: usize| {
                let low = v(-0.60 + 0.375 * (index % 4) as f32, -0.82 + 0.36 * (index / 4) as f32);
                cut(Block(low, low + v(0.375, 0.36), 0.0))
            };
            parts.extend((0..12_usize).filter(|it| (it % 4 + it / 4) % 2 == 1).map(square));
            parts
        }
        // A plane from above.
        Kind::Airport => vec![ink(shape(&[
            (0.0, -1.0), (0.14, -0.84), (0.16, -0.30), (1.0, 0.18), (1.0, 0.40), (0.16, 0.16),
            (0.13, 0.60), (0.42, 0.80), (0.42, 0.98), (0.0, 0.86), (-0.42, 0.98), (-0.42, 0.80),
            (-0.13, 0.60), (-0.16, 0.16), (-1.0, 0.40), (-1.0, 0.18), (-0.16, -0.30), (-0.14, -0.84),
        ]))],
        // A wave that breaks to the left.
        Kind::Surf => vec![
            ink(shape(&[
                (1.04, 0.82), (1.00, 0.30), (0.88, -0.14), (0.64, -0.50), (0.30, -0.74), (-0.10, -0.82), (-0.48, -0.72), (-0.76, -0.46),
                (-0.86, -0.14), (-0.62, -0.28), (-0.36, -0.30), (-0.14, -0.18), (-0.02, 0.04), (-0.04, 0.28), (-0.22, 0.46), (-0.54, 0.56),
                (-1.04, 0.58), (-1.04, 0.82),
            ])),
            // Two lines of the water that goes up in it.
            cut(line(&[(0.40, 0.62), (0.48, 0.22), (0.38, -0.18), (0.14, -0.46)], 0.055)),
            cut(line(&[(0.72, 0.62), (0.76, 0.28), (0.68, -0.04)], 0.055)),
        ],
        // A fish that swims to the left.
        Kind::Fish => vec![
            ink(shape(&[
                (-1.04, 0.02), (-0.80, -0.26), (-0.46, -0.44), (-0.08, -0.48), (0.28, -0.32), (0.56, -0.08),
                (1.02, -0.50), (0.88, 0.02), (1.02, 0.54), (0.56, 0.12), (0.28, 0.36), (-0.08, 0.52), (-0.46, 0.48),
                (-0.80, 0.30),
            ])),
            ink(shape(&[(-0.30, -0.42), (0.06, -0.80), (0.26, -0.30)])),
            cut(Disc(v(-0.62, -0.08), 0.10)),
            cut(line(&[(-0.32, -0.30), (-0.22, 0.02), (-0.32, 0.34)], 0.055)),
        ],
        // An anchor.
        Kind::Harbour => {
            let mut parts = vec![
                ink(Disc(v(0.0, -0.68), 0.27)),
                cut(Disc(v(0.0, -0.68), 0.12)),
                ink(Block(v(-0.11, -0.48), v(0.11, 0.78), 0.05)),
                ink(Block(v(-0.46, -0.32), v(0.46, -0.12), 0.09)),
                ink(line(
                    &[(-0.74, 0.14), (-0.64, 0.50), (-0.36, 0.74), (0.0, 0.84), (0.36, 0.74), (0.64, 0.50), (0.74, 0.14)],
                    0.12,
                )),
            ];
            parts.extend(both(&[(-1.0, 0.30), (-0.70, -0.08), (-0.50, 0.34)]));
            parts
        }
        // A monument: a bell on a tower on two steps.
        Kind::Landmark => vec![
            ink(Block(v(-0.86, 0.68), v(0.86, 0.92), 0.05)),
            ink(Block(v(-0.60, 0.46), v(0.60, 0.70), 0.04)),
            ink(shape(&[(-0.30, 0.50), (-0.18, -0.34), (0.18, -0.34), (0.30, 0.50)])),
            ink(Disc(v(0.0, -0.44), 0.29)),
            ink(shape(&[(-0.12, -0.62), (0.0, -1.04), (0.12, -0.62)])),
            cut(Block(v(-0.07, -0.02), v(0.07, 0.34), 0.07)),
        ],
        // A glass with an olive.
        Kind::Club => vec![
            ink(shape(&[(-0.90, -0.70), (0.90, -0.70), (0.08, 0.20), (-0.08, 0.20)])),
            ink(Block(v(-0.10, 0.08), v(0.10, 0.76), 0.0)),
            ink(Block(v(-0.52, 0.70), v(0.52, 0.92), 0.10)),
            cut(Disc(v(0.14, -0.40), 0.20)),
            ink(Disc(v(0.14, -0.40), 0.11)),
            ink(line(&[(0.14, -0.40), (0.60, -1.00)], 0.07)),
        ],
        // A fuel pump with its hose.
        Kind::Fuel => vec![
            ink(Block(v(-0.76, -0.88), v(0.20, 0.82), 0.16)),
            cut(Block(v(-0.58, -0.68), v(0.02, -0.20), 0.06)),
            ink(Block(v(-0.90, 0.72), v(0.34, 0.92), 0.07)),
            ink(line(
                &[(0.20, 0.02), (0.46, 0.02), (0.46, 0.50), (0.62, 0.66), (0.80, 0.50), (0.80, -0.38), (0.50, -0.70)],
                0.10,
            )),
            ink(Block(v(0.58, -0.44), v(0.90, -0.10), 0.08)),
        ],
        // A shirt.
        Kind::Clothes => vec![
            ink(shape(&[
                (-0.36, -0.76), (0.36, -0.76), (1.02, -0.36), (0.76, 0.12), (0.52, -0.02), (0.52, 0.86), (-0.52, 0.86),
                (-0.52, -0.02), (-0.76, 0.12), (-1.02, -0.36),
            ])),
            cut(Disc(v(0.0, -0.82), 0.25)),
        ],
        // A burger.
        Kind::Food => vec![
            ink(shape(&[
                (-0.92, -0.16), (-0.88, -0.42), (-0.70, -0.68), (-0.38, -0.84), (0.0, -0.89), (0.38, -0.84), (0.70, -0.68), (0.88, -0.42),
                (0.92, -0.16),
            ])),
            ink(line(&[(-0.86, 0.08), (-0.58, 0.20), (-0.30, 0.06), (0.0, 0.20), (0.30, 0.06), (0.58, 0.20), (0.86, 0.08)], 0.085)),
            ink(Block(v(-0.90, 0.42), v(0.90, 0.86), 0.18)),
            cut(line(&[(-0.44, -0.50), (-0.36, -0.58)], 0.05)),
            cut(line(&[(-0.05, -0.56), (0.05, -0.56)], 0.05)),
            cut(line(&[(0.36, -0.58), (0.44, -0.50)], 0.05)),
        ],
        // A tent with a pointed roof and a hem of scallops.
        Kind::Market => vec![
            ink(shape(&[
                (0.0, -1.0), (0.16, -0.54), (0.50, -0.22), (0.98, -0.04), (0.98, 0.24), (-0.98, 0.24), (-0.98, -0.04),
                (-0.50, -0.22), (-0.16, -0.54),
            ])),
            ink(Disc(v(-0.65, 0.24), 0.33)),
            ink(Disc(v(0.0, 0.24), 0.33)),
            ink(Disc(v(0.65, 0.24), 0.33)),
            ink(Block(v(-0.86, 0.2), v(-0.68, 0.94), 0.04)),
            ink(Block(v(0.68, 0.2), v(0.86, 0.94), 0.04)),
        ],
        // A shopping bag.
        Kind::Shop => vec![
            ink(shape(&[(-0.68, -0.32), (0.68, -0.32), (0.82, 0.90), (-0.82, 0.90)])),
            ink(line(
                &[(-0.34, -0.30), (-0.34, -0.54), (-0.22, -0.78), (0.0, -0.88), (0.22, -0.78), (0.34, -0.54), (0.34, -0.30)],
                0.10,
            )),
            cut(Disc(v(-0.34, -0.06), 0.10)),
            cut(Disc(v(0.34, -0.06), 0.10)),
        ],
        // A split gate, as temples have them here.
        Kind::Temple => both(&[
            (-0.90, 0.88), (-0.14, 0.88), (-0.14, -0.94), (-0.30, -0.60), (-0.44, -0.60), (-0.44, -0.24),
            (-0.60, -0.24), (-0.60, 0.14), (-0.76, 0.14), (-0.76, 0.52), (-0.90, 0.52),
        ])
        .into(),
    }
}

/// Colour and how solid it is, with the colour already multiplied by that.
type Paint = [f32; 4];

fn paint(colour: Color32, solid: f32) -> Paint {
    let share = |it: u8| f32::from(it) / 255.0 * solid;
    [share(colour.r()), share(colour.g()), share(colour.b()), solid]
}

/// Everything in the picture of a sign, from the bottom up.
fn layers(kind: Kind) -> Vec<(Part, Paint)> {
    let white = paint(Color32::WHITE, 1.0);
    let black = |solid| paint(Color32::BLACK, solid);
    let colour = paint(kind.colour(), 1.0);
    // Around the colour, with a faint light line that lifts it off dark ground.
    let rim = paint(Color32::from_rgb(17, 21, 30), 1.0);
    let light = paint(Color32::WHITE, 0.34);
    if kind == Kind::Destination {
        // A drop upside down: a round head, and straight sides down to the tip.
        let drop = |middle: Vec2, radius: f32, tip: f32| {
            let angle = (radius / (tip - middle.y)).acos();
            let side = v(angle.sin(), angle.cos()) * radius;
            let tail = vec![middle + side, v(middle.x, tip), middle + v(-side.x, side.y)];
            [Part::Disc(middle, radius), Part::Shape(tail)]
        };
        let head = v(0.0, -0.24);
        let mut layers = vec![(Part::Disc(v(0.0, TIP), 0.15), black(0.3))];
        layers.extend(drop(head, 0.65, TIP + 0.05).map(|it| (it, light)));
        layers.extend(drop(head, 0.60, TIP).map(|it| (it, rim)));
        layers.extend(drop(head, 0.49, TIP - 0.12).map(|it| (it, colour)));
        layers.push((Part::Disc(head, 0.19), rim));
        return layers;
    }
    // The star of the story is dark on gold, everything else white.
    let ink = if kind == Kind::Mission { paint(Color32::from_rgb(64, 44, 0), 1.0) } else { white };
    let mut layers = vec![
        (Part::Disc(v(0.0, 0.07), 0.93), black(0.10)),
        (Part::Disc(v(0.0, 0.05), 0.89), black(0.16)),
        (Part::Disc(Vec2::ZERO, BADGE + 0.045), light),
        (Part::Disc(Vec2::ZERO, BADGE), rim),
        (Part::Disc(Vec2::ZERO, 0.70), colour),
    ];
    layers.extend(
        glyph(kind)
            .into_iter()
            .map(|(part, cut)| (part.shrunk(0.48), if cut { colour } else { ink })),
    );
    layers
}

fn picture(kind: Kind, side: usize) -> ColorImage {
    /// Points looked at along each side of a pixel, for smooth edges.
    const LOOKS: usize = 4;
    let layers = layers(kind);
    let mut pixels = Vec::with_capacity(side * side);
    for y in 0..side {
        for x in 0..side {
            let mut sum = [0.0; 4];
            for look in 0..LOOKS * LOOKS {
                let within = v((look % LOOKS) as f32 + 0.5, (look / LOOKS) as f32 + 0.5) / LOOKS as f32;
                let p = 2.0 * (v(x as f32, y as f32) + within) / side as f32 - Vec2::ONE;
                let mut seen: Paint = [0.0; 4];
                for (part, over) in &layers {
                    if part.holds(p) {
                        seen = std::array::from_fn(|i| over[i] + seen[i] * (1.0 - over[3]));
                    }
                }
                sum = std::array::from_fn(|i| sum[i] + seen[i]);
            }
            let [r, g, b, a] = sum.map(|it| (255.0 * it / (LOOKS * LOOKS) as f32).round() as u8);
            pixels.push(Color32::from_rgba_premultiplied(r, g, b, a));
        }
    }
    ColorImage::new([side, side], pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sign_is_solid_in_the_middle_and_clear_at_the_corners() {
        use Kind::*;
        for kind in [Mission, Destination, Airport, Surf, Fish, Harbour, Scooter, Ride, Landmark, Club, Fuel, Clothes, Food, Market, Shop, Temple] {
            for side in [8, 40] {
                let image = picture(kind, side);
                assert_eq!(image.pixels()[0].a(), 0, "{kind:?}");
                assert_eq!(image.pixels()[side / 2 * side + side / 2].a(), 255, "{kind:?}");
            }
        }
    }
}
