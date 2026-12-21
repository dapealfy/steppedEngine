//! Smooth lines over the ground, for roads and rivers. A course runs through
//! given points as a chain of circular arcs. How far a place lies from an arc
//! has an exact answer, so edges and markings stay sharp however close one looks.

use glam::{Vec2, vec2};

/// Longer pieces are split, so that each one only concerns the ground near it.
const LONGEST: f32 = 48.0;

/// An arc of a circle, or a straight line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Piece {
    pub start: Vec2,
    /// Which way it leads at its start. Its length is 1.
    pub ahead: Vec2,
    /// One divided by its radius. It bends to the right where this is positive.
    pub bend: f32,
    pub length: f32,
    /// Metres from the beginning of the course to its start.
    pub from: f32,
    /// At its start and at its end.
    pub heights: [f32; 2],
    /// Rise per metre, at its start and at its end.
    pub grades: [f32; 2],
    /// The point of the course that it comes after.
    pub span: usize,
}

/// A place on a course.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Station {
    pub place: Vec2,
    /// Which way the course leads there. Its length is 1.
    pub ahead: Vec2,
    pub height: f32,
    /// Rise per metre.
    pub grade: f32,
}

impl Station {
    /// Which way is to the right.
    pub fn right(&self) -> Vec2 {
        right_of(self.ahead)
    }
}

/// Seen from above, with x to the east and y to the south.
pub fn right_of(ahead: Vec2) -> Vec2 {
    vec2(-ahead.y, ahead.x)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Course {
    pub pieces: Vec<Piece>,
    /// How far along the course each of its points lies.
    pub points: Vec<f32>,
    pub length: f32,
}

impl Course {
    /// Runs through all points, which are places and heights. Points that lie on
    /// top of each other count as one.
    pub fn through(points: &[(Vec2, f32)]) -> Self {
        let mut kept: Vec<(usize, Vec2, f32)> = Vec::with_capacity(points.len());
        for (index, &(place, height)) in points.iter().enumerate() {
            if kept.last().is_none_or(|last| last.1.distance(place) > 0.05) {
                kept.push((index, place, height));
            }
        }
        if kept.len() < 2 {
            return Self {
                points: vec![0.0; points.len()],
                ..Self::default()
            };
        }
        let places: Vec<Vec2> = kept.iter().map(|it| it.1).collect();
        let headings = headings(&places);

        // First the arcs, because the heights need to know how long they are.
        let mut pieces = Vec::new();
        let mut stations = vec![0.0];
        let mut length = 0.0;
        for (span, ends) in places.windows(2).enumerate() {
            for mut piece in joined(ends[0], headings[span], ends[1], headings[span + 1]) {
                piece.from = length;
                piece.span = kept[span].0;
                length += piece.length;
                pieces.push((span, piece));
            }
            stations.push(length);
        }

        let heights: Vec<f32> = kept.iter().map(|it| it.2).collect();
        let grades = grades(&stations, &heights);
        let mut split = Vec::with_capacity(pieces.len());
        for (span, piece) in pieces {
            let profile = |at: f32| {
                let (from, to) = (stations[span], stations[span + 1]);
                let ends = [heights[span], heights[span + 1]];
                curve(at - from, to - from, ends, [grades[span], grades[span + 1]])
            };
            let parts = (piece.length / LONGEST).ceil().max(1.0);
            let step = piece.length / parts;
            for part in 0..parts as usize {
                let along = part as f32 * step;
                let (start, ahead) = piece.run(along);
                let (low, rise) = profile(piece.from + along);
                let (high, next) = profile(piece.from + along + step);
                split.push(Piece {
                    start,
                    ahead,
                    length: step,
                    from: piece.from + along,
                    heights: [low, high],
                    grades: [rise, next],
                    ..piece
                });
            }
        }

        // Points that were left out lie where the one before them does.
        let mut all = Vec::with_capacity(points.len());
        let mut next = kept.iter().zip(&stations).peekable();
        let mut last = 0.0;
        for index in 0..points.len() {
            if let Some((_, station)) = next.next_if(|(it, _)| it.0 == index) {
                last = *station;
            }
            all.push(last);
        }
        Self {
            pieces: split,
            points: all,
            length,
        }
    }

    /// The place so many metres from the beginning. Before the beginning and
    /// behind the end it goes on straight.
    pub fn at(&self, along: f32) -> Station {
        let after = self.pieces.partition_point(|piece| piece.from <= along);
        let Some(piece) = self.pieces.get(after.saturating_sub(1)) else {
            return Station {
                place: Vec2::ZERO,
                ahead: Vec2::X,
                height: 0.0,
                grade: 0.0,
            };
        };
        piece.at(along - piece.from)
    }

    /// The closest place on the course: how far along it is, and how far the
    /// given place lies to the right of it.
    pub fn nearest(&self, place: Vec2) -> Option<(f32, f32)> {
        let mut best: Option<(f32, f32, f32)> = None;
        for piece in &self.pieces {
            // No part of a piece is further from its start than it is long.
            let least = piece.start.distance(place) - piece.length;
            if best.is_some_and(|best| best.0 < least) {
                continue;
            }
            let along = piece.locate(place).0.clamp(0.0, piece.length);
            let on = piece.at(along);
            let distance = on.place.distance(place);
            if best.is_none_or(|best| distance < best.0) {
                let side = (place - on.place).dot(on.right());
                let across = if side < 0.0 { -distance } else { distance };
                best = Some((distance, piece.from + along, across));
            }
        }
        best.map(|(_, along, across)| (along, across))
    }

    /// Splits the piece at a place into two that lead the same way, so that one
    /// of them begins exactly there.
    pub fn cut(&mut self, along: f32) {
        let after = self.pieces.partition_point(|piece| piece.from <= along);
        let Some(piece) = after.checked_sub(1).map(|index| self.pieces[index]) else {
            return;
        };
        let before = along - piece.from;
        if before < 0.05 || piece.length - before < 0.05 {
            return;
        }
        let at = piece.at(before);
        self.pieces[after - 1] = Piece {
            length: before,
            heights: [piece.heights[0], at.height],
            grades: [piece.grades[0], at.grade],
            ..piece
        };
        let rest = Piece {
            start: at.place,
            ahead: at.ahead,
            length: piece.length - before,
            from: along,
            heights: [at.height, piece.heights[1]],
            grades: [at.grade, piece.grades[1]],
            ..piece
        };
        self.pieces.insert(after, rest);
    }

    /// Leads two courses into each other through a bend. Each of them gives up its
    /// last `short` metres and gets half of the bend instead. `last` says whether
    /// it is the end of each that meets the other one, or its beginning. Returns
    /// whether that was possible.
    pub(crate) fn bend_into(&mut self, other: &mut Self, last: [bool; 2], short: f32) -> bool {
        let (mut one, mut two) = (self.clone(), other.clone());
        let (from, to) = (one.shorten(last[0], short), two.shorten(last[1], short));
        // Out of the first, and into the second.
        let to = Station { ahead: -to.ahead, grade: -to.grade, ..to };
        let arcs = joined(from.place, from.ahead, to.place, to.ahead);
        let [mut first, mut second] = arcs[..] else {
            return false;
        };
        let long = first.length + second.length;
        if long > 2.5 * short + 1.0 {
            return false;
        }
        let (heights, grades) = ([from.height, to.height], [from.grade, to.grade]);
        let (height, grade) = curve(first.length, long, heights, grades);
        (first.heights, first.grades) = ([from.height, height], [from.grade, grade]);
        (second.heights, second.grades) = ([height, to.height], [grade, to.grade]);
        one.lengthen(last[0], first);
        two.lengthen(last[1], second.turned());
        (*self, *other) = (one, two);
        true
    }

    /// Takes so many metres away from its end, or from its beginning. Returns the
    /// place where it ends then, with the way that leads out of it.
    fn shorten(&mut self, last: bool, metres: f32) -> Station {
        let along = if last { self.length - metres } else { metres };
        self.cut(along);
        // Where two pieces meet already, it is cut there instead.
        let starts = self.pieces.iter().map(|piece| piece.from);
        let along = starts.min_by(|a, b| (a - along).abs().total_cmp(&(b - along).abs())).unwrap_or(0.0);
        let at = self.at(along);
        self.pieces.retain(|piece| (piece.from >= along) != last);
        for point in &mut self.points {
            *point = if last { point.min(along) } else { (*point - along).max(0.0) };
        }
        self.length = if last { along } else { self.length - along };
        if last {
            at
        } else {
            Station { ahead: -at.ahead, grade: -at.grade, ..at }
        }
    }

    /// Adds a piece that leads away from its end, or from its beginning.
    fn lengthen(&mut self, last: bool, piece: Piece) {
        let next = if last { self.pieces.last() } else { self.pieces.first() };
        let span = next.map_or(0, |next| next.span);
        if last {
            self.pieces.push(Piece { span, ..piece });
        } else {
            self.pieces.insert(0, Piece { span, ..piece.turned() });
        }
        let mut from = 0.0;
        for piece in &mut self.pieces {
            piece.from = from;
            from += piece.length;
        }
        let ends = self.length;
        for point in &mut self.points {
            // Its first and its last point are its ends, wherever they are now.
            match (last, *point <= 0.0, *point >= ends) {
                (true, _, true) => *point = from,
                (false, false, _) => *point += piece.length,
                _ => {}
            }
        }
        self.length = from;
    }

    /// The smallest radius of its bends.
    pub fn tightest(&self) -> f32 {
        let bends = self.pieces.iter().map(|piece| piece.bend.abs());
        1.0 / bends.fold(1e-6, f32::max)
    }

    /// The steepest rise or fall per metre.
    pub fn steepest(&self) -> f32 {
        let middle = |piece: &Piece| piece.at(0.5 * piece.length).grade;
        let grades = self.pieces.iter().flat_map(|piece| {
            let [start, end] = piece.grades;
            [start, middle(piece), end]
        });
        grades.fold(0.0, |most, grade| most.max(grade.abs()))
    }
}

impl Piece {
    /// The place so many metres from its start, and the way ahead there.
    fn run(&self, along: f32) -> (Vec2, Vec2) {
        let right = right_of(self.ahead);
        let turn = self.bend * along;
        let (sin, cos) = turn.sin_cos();
        let (forward, aside) = if turn.abs() < 1e-3 {
            (along * (1.0 - turn * turn / 6.0), along * turn * 0.5)
        } else {
            (sin / self.bend, (1.0 - cos) / self.bend)
        };
        (
            self.start + self.ahead * forward + right * aside,
            self.ahead * cos + right * sin,
        )
    }

    pub fn at(&self, along: f32) -> Station {
        let (place, ahead) = self.run(along);
        let inside = along.clamp(0.0, self.length);
        let (height, grade) = curve(inside, self.length, self.heights, self.grades);
        Station {
            place,
            ahead,
            height: height + (along - inside) * grade,
            grade,
        }
    }

    /// The same piece, run through the other way.
    fn turned(&self) -> Self {
        let (start, ahead) = self.run(self.length);
        Self {
            start,
            ahead: -ahead,
            bend: -self.bend,
            heights: [self.heights[1], self.heights[0]],
            grades: [-self.grades[1], -self.grades[0]],
            ..*self
        }
    }

    /// How far along the piece a place lies, and how far to the right. It may
    /// lie before the start or behind the end.
    pub fn locate(&self, place: Vec2) -> (f32, f32) {
        let offset = place - self.start;
        let right = right_of(self.ahead);
        let (forward, aside) = (offset.dot(self.ahead), offset.dot(right));
        // Seen from the middle of the circle, with its radius as the measure.
        // Subtracting the radius itself would lose everything in wide bends.
        let (x, y) = (forward * self.bend, 1.0 - aside * self.bend);
        let across = (2.0 * aside - self.bend * offset.length_squared()) / (1.0 + x.hypot(y));
        let along = if (self.bend * self.length).abs() < 1e-3 {
            forward / y
        } else {
            x.atan2(y) / self.bend
        };
        (along, across)
    }

    /// Two corners of a box around it.
    pub fn bounds(&self) -> (Vec2, Vec2) {
        let end = self.run(self.length).0;
        let middle = self.run(0.5 * self.length).0;
        // How far an arc that turns less than a half circle leaves its chord.
        let bulge = middle.distance(0.5 * (self.start + end));
        let low = self.start.min(end).min(middle) - bulge * 0.5;
        let high = self.start.max(end).max(middle) + bulge * 0.5;
        (low, high)
    }
}

/// Which way a course leads at each point: along the circle through the point
/// and its two neighbours.
fn headings(places: &[Vec2]) -> Vec<Vec2> {
    let last = places.len() - 1;
    let step = |from: usize, to: usize| places[to] - places[from];
    let mut headings = vec![Vec2::X; places.len()];
    for (index, heading) in headings.iter_mut().enumerate().take(last).skip(1) {
        let (before, after) = (step(index - 1, index), step(index, index + 1));
        let sum = before / before.length_squared() + after / after.length_squared();
        // Straight back the way it came there is no such circle.
        *heading = sum.normalize_or(before.normalize().perp());
    }
    // The first and the last span are parts of a single circle each.
    let mirrored = |way: Vec2, chord: Vec2| 2.0 * way.dot(chord) * chord - way;
    let (first, final_one) = (step(0, 1).normalize(), step(last - 1, last).normalize());
    if last == 1 {
        return vec![first; 2];
    }
    headings[0] = mirrored(headings[1], first).normalize();
    headings[last] = mirrored(headings[last - 1], final_one).normalize();
    headings
}

/// Two arcs that lead from one place to another, with a given heading at both.
fn joined(from: Vec2, out: Vec2, to: Vec2, into: Vec2) -> Vec<Piece> {
    let chord = to - from;
    let both = out + into;
    let spread = 2.0 * (1.0 - out.dot(into));
    let reach = chord.dot(both);
    // How far the corners of the two arcs lie from the ends.
    let arm = if spread > 1e-5 {
        let root = (reach * reach + spread * chord.length_squared()).sqrt();
        (root - reach) / spread
    } else {
        chord.length_squared() / (4.0 * chord.dot(into)).max(1e-3)
    };
    let middle = 0.5 * (from + to + arm * (out - into));
    let first = arc(from, out, middle);
    let (_, ahead) = first.run(first.length);
    let second = arc(middle, ahead, to);
    let pieces = [first, second];
    pieces.into_iter().filter(|it| it.length > 1e-3).collect()
}

/// The arc from a place to another one that starts with a given heading.
fn arc(start: Vec2, ahead: Vec2, end: Vec2) -> Piece {
    let chord = end - start;
    let squared = chord.length_squared().max(1e-12);
    let aside = chord.dot(right_of(ahead));
    let bend = 2.0 * aside / squared;
    let turn = 2.0 * aside.atan2(chord.dot(ahead));
    let straight = turn.abs() < 1e-4;
    Piece {
        start,
        ahead,
        bend: if straight { 0.0 } else { bend },
        length: if straight {
            squared.sqrt()
        } else {
            turn / bend
        },
        from: 0.0,
        heights: [0.0; 2],
        grades: [0.0; 2],
        span: 0,
    }
}

/// Grades at each point that never overshoot: a level stretch stays level, and
/// nothing gets much steeper than the points demand (Fritsch and Butland, 1984).
fn grades(stations: &[f32], heights: &[f32]) -> Vec<f32> {
    let rise = |index: usize| {
        (heights[index + 1] - heights[index]) / (stations[index + 1] - stations[index])
    };
    let last = heights.len() - 1;
    (0..=last)
        .map(|index| {
            if index == 0 || index == last {
                return rise(index.min(last - 1));
            }
            let (before, after) = (rise(index - 1), rise(index));
            if before * after <= 0.0 {
                return 0.0;
            }
            let (left, right) = (
                stations[index] - stations[index - 1],
                stations[index + 1] - stations[index],
            );
            let share = (left + 2.0 * right) / (3.0 * (left + right));
            before * after / (share * after + (1.0 - share) * before)
        })
        .collect()
}

/// Height and grade on a smooth curve between two ends that are `length` apart.
fn curve(along: f32, length: f32, heights: [f32; 2], grades: [f32; 2]) -> (f32, f32) {
    let t = along / length;
    let rise = (heights[1] - heights[0]) / length;
    let (a, b) = (grades[0] - rise, grades[1] - rise);
    // A straight line between the ends, and what the grades add to it.
    let bow = length * t * (1.0 - t) * (a * (1.0 - t) - b * t);
    let slope = rise + a * (1.0 - t) * (1.0 - 3.0 * t) + b * t * (3.0 * t - 2.0);
    (heights[0] + rise * along + bow, slope)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An S through four points, up and down again.
    fn winding() -> Course {
        Course::through(&[
            (vec2(0.0, 0.0), 10.0),
            (vec2(60.0, 10.0), 12.0),
            (vec2(100.0, 70.0), 17.0),
            (vec2(180.0, 60.0), 17.0),
            (vec2(230.0, 130.0), 9.0),
        ])
    }

    #[test]
    fn a_course_runs_smoothly_through_its_points() {
        let course = winding();
        let wanted = [(0.0, 0.0), (60.0, 10.0), (100.0, 70.0), (180.0, 60.0)];
        for (along, place) in course.points.iter().zip(wanted) {
            let on = course.at(*along);
            assert!(on.place.distance(place.into()) < 0.02, "{on:?}");
        }
        for pair in course.pieces.windows(2) {
            let (end, start) = (pair[0].at(pair[0].length), pair[1].at(0.0));
            assert!(end.place.distance(start.place) < 1e-2);
            assert!(end.ahead.dot(start.ahead) > 0.999_99, "{end:?} {start:?}");
            assert!((end.height - start.height).abs() < 1e-3);
            assert!((end.grade - start.grade).abs() < 1e-3);
            assert!(pair[0].length <= LONGEST);
        }
        assert!((course.length - 300.0).abs() < 25.0, "{}", course.length);
    }

    #[test]
    fn points_on_a_circle_make_a_circle() {
        let points: Vec<_> = (0..8)
            .map(|step| (Vec2::from_angle(step as f32 * 0.5) * 80.0, 0.0))
            .collect();
        let course = Course::through(&points);
        assert!((course.tightest() - 80.0).abs() < 0.1);
        assert!((course.length - 3.5 * 80.0).abs() < 0.1);
    }

    #[test]
    fn places_are_found_from_either_side() {
        let course = winding();
        for step in 1..29 {
            let along = step as f32 * 10.0;
            let on = course.at(along);
            for across in [-6.0, 0.5, 6.0] {
                let place = on.place + on.right() * across;
                let (found, aside) = course.nearest(place).unwrap();
                assert!((found - along).abs() < 0.05, "{found} {along}");
                assert!((aside - across).abs() < 0.02, "{aside} {across}");
            }
        }
        // Beyond the ends the end itself is closest.
        let (along, _) = course.nearest(vec2(-50.0, 0.0)).unwrap();
        assert_eq!(along, 0.0);
    }

    #[test]
    fn a_profile_never_overshoots() {
        let course = winding();
        let heights: Vec<f32> = (0..300).map(|at| course.at(at as f32).height).collect();
        let highest = heights.iter().copied().fold(f32::MIN, f32::max);
        assert!((16.99..17.01).contains(&highest), "{highest}");
        let top = &course.points[2..4];
        let level = course.at(0.5 * (top[0] + top[1]));
        assert!((level.height - 17.0).abs() < 1e-3 && level.grade.abs() < 1e-3);
        let steps = heights.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        let steepest = steps.fold(0.0, f32::max);
        assert!((course.steepest() - steepest).abs() < 0.01);
    }

    #[test]
    fn strange_points_do_no_harm() {
        assert_eq!(Course::through(&[]).length, 0.0);
        assert_eq!(Course::through(&[(Vec2::ONE, 3.0)]).points, [0.0]);
        let twice =
            Course::through(&[(Vec2::ZERO, 0.0), (Vec2::ZERO, 0.0), (vec2(10.0, 0.0), 1.0)]);
        assert_eq!(twice.points, [0.0, 0.0, 10.0]);
        // There and back again.
        let back = Course::through(&[(Vec2::ZERO, 0.0), (vec2(50.0, 0.0), 0.0), (Vec2::ZERO, 0.0)]);
        assert!(back.length.is_finite() && back.length > 90.0);
        assert!(back.pieces.iter().all(|it| it.start.is_finite()));
    }
}
