//! The maps on his phone. Whoever wants to go somewhere sees the streets in the light colours of
//! RydeGo, and its drivers a dark map that looks ahead along their way. Both show the island as it
//! is, with the ways that a car really takes.

use std::f32::consts::{PI, TAU};

use egui::{Color32, Painter, Pos2, Rect, Shape, Stroke, vec2};
use glam::{Vec2, Vec3Swizzles, vec2 as flat};
use studio_core::Scene;
use studio_play::{Land, Play};

use super::icons::Kind;
use super::inks::Inks;
use super::{Minimap, Projection, chart, guidance, lay};

/// How large the signs are, compared to those of the small map of Play.
const SIGN: f32 = 17.0;
/// How steeply the map of a driver looks down, in degrees.
const TILT: f32 = 50.0;
/// The way is looked for anew once somebody has gone so many metres.
const GOES: f32 = 9.0;
/// Seconds in which the map gets to where it has to look.
const GLIDES: f32 = 0.16;

/// The part of a page that a map fills, and the part of that which nothing covers, how large its
/// letters are compared to those of the other maps, and its colours.
#[derive(Clone, Copy)]
pub(in crate::play) struct Sheet {
    pub rect: Rect,
    pub free: Rect,
    pub fine: f32,
    pub inks: &'static Inks,
}

/// Where a map looks: what is in the middle of the part of it that nothing covers, how many metres
/// one sees across the shorter side of that, which way is up, and how far it leans back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub middle: Vec2,
    pub span: f32,
    pub heading: f32,
    pub leans: f32,
}

impl Look {
    pub fn at(middle: Vec2, span: f32) -> Self {
        Self { middle, span, heading: 0.0, leans: 0.0 }
    }

    /// All of these places, in a part of the map that is so wide compared to its height.
    pub fn over(places: impl IntoIterator<Item = Vec2>, shape: f32) -> Option<Self> {
        let [low, high] = places.into_iter().fold(None, |all: Option<[Vec2; 2]>, it| Some(all.map_or([it, it], |[low, high]| [low.min(it), high.max(it)])))?;
        let size = high - low;
        // How many metres that takes across its shorter side.
        let (wide, tall) = (shape.max(1.0), (1.0 / shape).max(1.0));
        let span = (size.x / wide).max(size.y / tall);
        Some(Self::at(0.5 * (low + high), (1.45 * span).max(230.0)))
    }

    /// Glides there.
    pub fn follow(&mut self, goal: Self, seconds: f32) {
        let share = 1.0 - (-seconds / GLIDES).exp();
        // Over the whole island it does not glide, but is there at once.
        if self.middle.distance(goal.middle) > 6.0 * self.span.max(goal.span) {
            *self = goal;
            return;
        }
        self.middle += (goal.middle - self.middle) * share;
        self.span *= (goal.span / self.span).powf(share);
        self.heading += ((goal.heading - self.heading + PI).rem_euclid(TAU) - PI) * share;
        self.leans += (goal.leans - self.leans) * share;
    }
}

/// Ways from one place to the next along the roads, looked for once and kept until one of them has
/// moved.
#[derive(Default)]
pub struct Ways {
    asked: Vec<[Vec2; 2]>,
    pub lines: Vec<Vec<Vec2>>,
}

impl Ways {
    /// From where to where they go.
    pub fn asked(&self) -> &[[Vec2; 2]] {
        &self.asked
    }

    pub fn follow(&mut self, play: &Play, wants: Vec<[Vec2; 2]>) {
        let near = |a: &[Vec2; 2], b: &[Vec2; 2]| a[0].distance(b[0]) < GOES && a[1].distance(b[1]) < 0.5;
        if self.asked.len() == wants.len() && self.asked.iter().zip(&wants).all(|(a, b)| near(a, b)) {
            return;
        }
        let line = |&[from, to]: &[Vec2; 2]| play.way_by_road(from, to).map_or(Vec::new(), |it| it.line);
        self.lines = wants.iter().map(line).collect();
        self.asked = wants;
    }
}

/// All that a map needs to know.
#[derive(Clone, Copy)]
pub struct Atlas<'a> {
    pub(super) map: &'a Minimap,
    pub(super) scene: &'a Scene,
    pub play: &'a Play,
}

/// A map that has been drawn: on it one finds places again.
pub struct Chart(Projection);

impl Chart {
    pub fn at(&self, place: Vec2) -> Pos2 {
        self.0.at(place)
    }

    /// The same, but at the edge of `room` if it is not in there.
    pub fn held(&self, place: Vec2, room: Rect) -> Pos2 {
        self.0.held(place, room)
    }

    /// Where something is drawn that lies flat on it so many points away from a place.
    fn beside(&self, place: Vec2, offset: egui::Vec2) -> Pos2 {
        let map = &self.0;
        let local = map.rotation.rotate(place - map.centre) * map.scale;
        map.lay(vec2(local.x, local.y) + offset)
    }
}

impl<'a> Atlas<'a> {
    fn new(map: &'a Minimap, scene: &'a Scene, play: &'a Play) -> Self {
        Self { map, scene, play }
    }

    fn land(&self) -> &Land {
        self.play.land()
    }

    /// Where he is, and which way he faces.
    pub fn him(&self) -> (Vec2, f32) {
        let ride = self.play.ride().filter(|it| it.aboard).map(|it| (it.place.xz(), it.heading));
        let status = self.play.status();
        ride.unwrap_or((status.place, status.heading))
    }

    /// Whoever has been called: where they are, and which way they face.
    pub fn taxi(&self) -> Option<(Vec2, f32)> {
        self.play.ride().map(|it| (it.place.xz(), it.heading))
    }

    /// Draws the streets, with what the map looks at in the middle of what is free, and the ways along
    /// them. Names keep away from `marks`, where something else is going to be drawn that stands on
    /// its place.
    pub(in crate::play) fn draw(&self, painter: &Painter, sheet: Sheet, look: &Look, ways: &[Vec<Vec2>], marks: &[Vec2]) -> Chart {
        let Sheet { rect, free, fine, inks } = sheet;
        let map = projection(rect, free, look).drawn_with(inks, fine);
        let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
        let runs = lay(&painter, &map, self.map.ground.as_ref(), self.land());
        for line in ways {
            guidance::way(&painter, &map, line);
        }
        let mut taken: Vec<Rect> = marks.iter().map(|it| Rect::from_center_size(map.at(*it) - vec2(0.0, 13.0 * fine), vec2(32.0, 46.0) * fine)).collect();
        if let Some(places) = &self.map.places {
            let shown = places.iter().filter(|it| map.close() >= 1.1 * it.kind.shown_from() && it.kind != Kind::Temple);
            let mut signs: Vec<(Kind, Pos2)> = shown.map(|it| (it.kind, map.at(it.at))).filter(|it| free.contains(it.1)).collect();
            signs.sort_by_key(|it| it.0);
            for (kind, at) in signs {
                let own = Rect::from_center_size(at, vec2(SIGN, SIGN) * fine);
                if taken.iter().all(|it| !it.intersects(own)) {
                    self.map.icons.borrow_mut().draw(&painter, kind, at, SIGN * fine, map.flat(at));
                    taken.push(own);
                }
            }
        }
        if !map.tilted() {
            chart::towns(&painter, &map, self.scene, &mut taken);
        }
        chart::names(&painter, &map, self.scene, self.land(), &runs, &mut taken);
        Chart(map)
    }
}

/// `free` is the part of `rect` that nothing covers: there is what it looks at.
fn projection(rect: Rect, free: Rect, look: &Look) -> Projection {
    let mut map = Projection::new(free, look.middle, look.span, look.heading);
    map.rect = rect;
    let corners = [rect.left_top(), rect.right_top(), rect.left_bottom(), rect.right_bottom()];
    if look.leans > 0.02 {
        // Straight down at first, and then further and further ahead.
        let (sin, cos) = (90.0 + (TILT - 90.0) * look.leans).to_radians().sin_cos();
        map.anchor = free.center() + vec2(0.0, 0.26 * free.height() * look.leans);
        (map.squash, map.shrink) = (sin, cos / (1.05 * rect.height()));
    }
    map.radius = corners.map(|at| map.ground(at).distance(map.centre)).into_iter().fold(0.0, f32::max);
    map
}

/// He himself: a blue dot with a white rim, and a beam the way he looks.
pub fn himself(painter: &Painter, map: &Chart, (place, heading): (Vec2, f32), size: f32) {
    let middle = map.at(place);
    let up = map.0.rotation.rotate(flat(heading.sin(), -heading.cos()));
    let (ahead, side) = (vec2(up.x, up.y), vec2(-up.y, up.x));
    let blue = Color32::from_rgb(28, 122, 255);
    let mut beam = egui::Mesh::default();
    beam.colored_vertex(middle, blue.gamma_multiply(0.62));
    for step in 0..=8 {
        let angle = (step as f32 / 8.0 - 0.5) * 1.25;
        beam.colored_vertex(middle + (ahead * angle.cos() + side * angle.sin()) * 3.4 * size, Color32::TRANSPARENT);
    }
    (1..=8).for_each(|it| beam.add_triangle(0, it, it + 1));
    painter.add(beam);
    painter.circle_filled(middle + vec2(0.0, 0.12 * size), 1.18 * size, Color32::from_black_alpha(50));
    painter.circle_filled(middle, size, Color32::WHITE);
    painter.circle_filled(middle, 0.72 * size, blue);
}

/// He as a driver: an arrow that lies on the road.
pub fn arrow(painter: &Painter, map: &Chart, (place, heading): (Vec2, f32), size: f32, colour: Color32) {
    let up = map.0.rotation.rotate(flat(heading.sin(), -heading.cos()));
    let (ahead, side) = (vec2(up.x, up.y) * size, vec2(-up.y, up.x) * size);
    let lies = |offset: egui::Vec2| map.beside(place, offset);
    let ring = |radius: f32| (0..36).map(|it| TAU * it as f32 / 36.0).map(|it| lies(vec2(it.cos(), it.sin()) * radius * size)).collect::<Vec<_>>();
    painter.add(Shape::convex_polygon(ring(1.55), colour.gamma_multiply(0.24), Stroke::NONE));
    let (nose, notch, back) = (ahead * 1.05, ahead * -0.34, ahead * -0.82);
    for (grown, ink) in [(1.28, Color32::WHITE), (1.0, colour)] {
        for wing in [[nose, back + side * 0.78, notch], [nose, notch, back - side * 0.78]] {
            painter.add(Shape::convex_polygon(wing.map(|it| lies(it * grown)).to_vec(), ink, Stroke::NONE));
        }
    }
}

impl Minimap {
    /// What RydeGo knows of the island even before anybody has looked at a map.
    pub fn atlas<'a>(&'a mut self, ctx: &egui::Context, scene: &'a Scene, play: &'a Play) -> Atlas<'a> {
        self.survey(ctx, scene, play.land());
        Atlas::new(self, scene, play)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    #[test]
    fn what_it_looks_at_is_in_the_middle_of_the_free_part() {
        let rect = Rect::from_min_size(pos2(100.0, 50.0), vec2(300.0, 600.0));
        let free = Rect::from_min_max(pos2(100.0, 110.0), pos2(400.0, 380.0));
        let places = [flat(0.0, 0.0), flat(800.0, 300.0), flat(500.0, -100.0)];
        let look = Look::over(places, free.width() / free.height()).unwrap();
        let map = projection(rect, free, &look);
        assert!(map.at(look.middle).distance(free.center()) < 0.01);
        for place in places {
            assert!(free.shrink(20.0).contains(map.at(place)), "{place} is at {:?}", map.at(place));
            assert!(map.visible(place, 0.0));
        }
        // The same one leaning back: what lies ahead is above him, and he is low in the free part.
        let look = Look { heading: 1.0, leans: 1.0, ..Look::at(places[1], 260.0) };
        let map = projection(rect, free, &look);
        let him = map.at(places[1]);
        assert!(free.contains(him) && him.y > free.center().y);
        let ahead = map.at(places[1] + 100.0 * flat(1.0_f32.sin(), -1.0_f32.cos()));
        assert!((ahead.x - him.x).abs() < 0.5 && ahead.y < him.y - 40.0);
    }

    #[test]
    fn a_map_glides_and_turns_the_short_way() {
        let mut look = Look { heading: 0.2, ..Look::at(Vec2::ZERO, 400.0) };
        let goal = Look { heading: TAU - 0.2, leans: 1.0, ..Look::at(flat(300.0, 0.0), 800.0) };
        look.follow(goal, 0.05);
        assert!(look.heading < 0.2 && look.heading > -0.2, "it went to {}", look.heading);
        assert!(look.middle.x > 0.0 && look.span > 400.0 && look.leans < 1.0);
        (0..60).for_each(|_| look.follow(goal, 0.05));
        assert!(look.middle.distance(goal.middle) < 0.1 && (look.span - goal.span).abs() < 1.0);
        // From one end of the island to the other nobody wants to watch it fly.
        look.follow(Look::at(flat(9_000.0, 0.0), 500.0), 0.01);
        assert_eq!(look.middle.x, 9_000.0);
    }
}
