//! What the maps draw over the ground: the sharp shore, buildings, the airfield,
//! roads and the names of roads and towns. All of it also on a tilted view, where
//! what is far is narrow.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::sync::Arc;

use egui::epaint::TextShape;
use egui::text::{LayoutJob, TextFormat};
use egui::{Color32, FontId, Galley, Mesh, Painter, Pos2, Rect, Shape, Stroke, emath::Rot2, vec2};
use glam::Vec2;
use studio_core::{BuildingKind, Id, RoadKind, Scene};
use studio_play::Land;
use studio_town::Lot;

use super::Projection;
use super::ground::Shore;
use super::icons::Kind;

/// A band on the ground along `points`, `half` metres to each side and `wider`
/// points more, never thinner than `thinnest` points, with smooth edges.
pub(super) fn ribbon(
    painter: &Painter,
    map: &Projection,
    points: &[Vec2],
    half: f32,
    thinnest: f32,
    wider: f32,
    colour: Color32,
) {
    if points.len() < 2 {
        return;
    }
    let soft = 0.5 / painter.pixels_per_point();
    let mut mesh = Mesh::default();
    for (i, &point) in points.iter().enumerate() {
        let before = if i > 0 { (point - points[i - 1]).normalize_or_zero() } else { Vec2::ZERO };
        let after = points.get(i + 1).map_or(Vec2::ZERO, |&next| (next - point).normalize_or_zero());
        let along = (before + after).try_normalize().unwrap_or(after);
        let across = along.perp();
        // Longer at a bend, so that the band keeps its width there.
        let other = if after == Vec2::ZERO { before } else { after };
        let out = across * (half + wider / (map.scale * map.depth(point))) / across.dot(other.perp()).abs().max(0.5);
        let (mut left, mut right) = (map.at(point + out), map.at(point - out));
        let least = thinnest + 2.0 * wider;
        if left.distance(right) < least {
            let middle = map.at(point);
            let side = (left - right).normalized();
            (left, right) = (middle + side * 0.5 * least, middle - side * 0.5 * least);
        }
        let feather = (left - right).normalized() * soft;
        for (at, ink) in [
            (left + feather, Color32::TRANSPARENT),
            (left - feather, colour),
            (right + feather, colour),
            (right - feather, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(at, ink);
        }
        if i > 0 {
            let first = 4 * (i as u32 - 1);
            for lane in 0..3 {
                mesh.add_triangle(first + lane, first + lane + 1, first + lane + 4);
                mesh.add_triangle(first + lane + 1, first + lane + 5, first + lane + 4);
            }
        }
    }
    painter.add(mesh);
}

/// A round end for a band.
fn cap(painter: &Painter, map: &Projection, at: Vec2, half: f32, thinnest: f32, wider: f32, colour: Color32) {
    let reach = half + wider / (map.scale * map.depth(at));
    let middle = map.at(at);
    let ring: Vec<Pos2> = (0..12).map(|i| map.at(at + Vec2::from_angle(i as f32 * TAU / 12.0) * reach)).collect();
    if ring.iter().all(|it| it.distance(middle) < 0.5 * thinnest + wider) {
        painter.circle_filled(middle, 0.5 * thinnest + wider, colour);
    } else {
        painter.add(Shape::convex_polygon(ring, colour, Stroke::NONE));
    }
}

/// The shore drawn again, sharp, where the picture of the ground is blurred.
pub(super) fn shore(painter: &Painter, map: &Projection, shore: &[Shore]) {
    // From far away the picture is sharp enough by itself.
    if shore.first().is_none_or(|it| 2.0 * it.half * map.close() < 1.5) {
        return;
    }
    let fan = |mesh: &mut Mesh, ring: &[Vec2], colour: Color32| {
        let first = mesh.vertices.len() as u32;
        ring.iter().for_each(|&it| mesh.colored_vertex(map.at(it), colour));
        for i in 1..ring.len() as u32 - 1 {
            mesh.add_triangle(first, first + i, first + i + 1);
        }
    };
    let mut mesh = Mesh::default();
    let mut edges = Vec::new();
    for square in shore.iter().filter(|it| map.visible(it.middle, 1.5 * it.half)) {
        let corners = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(x, z)| square.middle + Vec2::new(x, z) * square.half);
        fan(&mut mesh, &corners, map.inks.water);
        if square.land.len() > 2 {
            fan(&mut mesh, &square.land, square.colours[map.inks.ground]);
        }
        edges.extend(square.edge.iter().map(|ends| ends.map(|it| map.at(it))));
    }
    painter.add(mesh);
    for ends in edges {
        painter.line_segment(ends, Stroke::new(1.3 * map.fine, map.inks.shore));
    }
}

// Keep the gaps between lots visible. Public open spaces stay green.
// The plot is a proxy for a roof, inset to leave room for the yard.
pub(super) fn lots(painter: &Painter, map: &Projection, land: &Land) {
    use BuildingKind::*;
    let inks = map.inks;
    // The small map stays calm, without the outlines of roofs.
    let edge = if map.close() >= 0.7 && !map.tilted() { Stroke::new(0.7 * map.fine, inks.edge) } else { Stroke::NONE };
    // A wash of the colour of its sign.
    let tinted = |kind: Kind| inks.house.lerp_to_gamma(kind.colour(), inks.tint);
    for lot in &land.settled.lots {
        if !map.visible(lot.middle(), 0.5 * (lot.width + lot.depth))
            || lot.width.min(lot.depth) * map.close() < 2.0
        {
            continue;
        }
        let (colour, built) = match lot.kind {
            Billboard | FieldBank | Slipway => continue,
            Park | Field => (inks.park, false),
            Quarry => (inks.stone, false),
            // Only what is paved of it, and its pier.
            Harbour => {
                for [x0, z0, x1, z1] in studio_core::harbour::FLOORS {
                    let corners = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| map.at(lot.at(x, z)));
                    painter.add(Shape::convex_polygon(corners.to_vec(), inks.paved, Stroke::NONE));
                }
                continue;
            }
            CliffTemple => {
                headland(painter, map, lot, edge);
                continue;
            }
            Airport => {
                airfield(painter, map, lot);
                continue;
            }
            Parking | Square => (inks.paved, false),
            Temple => (inks.sacred, true),
            GasStation => (tinted(Kind::Fuel), true),
            NightClub | Merak => (tinted(Kind::Club), true),
            Rental => (tinted(Kind::Scooter), true),
            PickUp => (tinted(Kind::Ride), true),
            FleaMarket => (tinted(Kind::Market), true),
            Office | Shophouses | MiniMart | ClothesShop | FastFood | Guesthouse | Cafe | Warung | Komang | Cinema | Pawnshop => (inks.shops, true),
            _ => (inks.house, true),
        };
        let inset = (0.55 / map.close()).clamp(0.42, 1.15);
        let half = (lot.width * 0.5 - inset).max(lot.width * 0.36);
        let front = (inset + 0.45).min(lot.depth * 0.15);
        let back = lot.depth - inset.min(0.12 * lot.depth);
        let corners = [(-half, front), (half, front), (half, back), (-half, back)];
        painter.add(Shape::convex_polygon(
            corners.map(|(x, z)| map.at(lot.at(x, z))).to_vec(),
            colour,
            if built { edge } else { Stroke::NONE },
        ));
    }
    // The posts of the police below the large screens.
    for corners in land.settled.screens.iter().filter(|it| map.visible(Vec2::new(it.foot.x, it.foot.z), 9.0) && 3.0 * map.close() >= 2.0).filter_map(|it| it.house()) {
        painter.add(Shape::convex_polygon(corners.map(|it| map.at(it)).to_vec(), inks.shops, edge));
    }
}

/// The temple on the cliff: what is paved of it, the round of its stage, and its courts. The network draws its paths.
fn headland(painter: &Painter, map: &Projection, lot: &Lot, edge: Stroke) {
    use studio_core::cliff_temple::{FLOORS, HALLS, INNER_COURT, MIDDLE_COURT, OUTER_COURT, SEATS, STAGE};
    let area = |[x0, z0, x1, z1]: [f32; 4], colour: Color32, edge: Stroke| {
        let corners = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| map.at(lot.at(x, z)));
        painter.add(Shape::convex_polygon(corners.to_vec(), colour, edge));
    };
    for (floor, _) in FLOORS {
        area(floor, map.inks.paved, Stroke::NONE);
    }
    let round = (0..36).map(|step| STAGE + SEATS[1] * Vec2::from_angle(TAU * step as f32 / 36.0));
    painter.add(Shape::convex_polygon(round.map(|it| map.at(lot.at(it.x, it.y))).collect(), map.inks.stone, edge));
    for court in [OUTER_COURT, MIDDLE_COURT, INNER_COURT] {
        area(court, map.inks.sacred, edge);
    }
    for (middle, half, _) in HALLS {
        area([middle.x - half.x, middle.y - half.y, middle.x + half.x, middle.y + half.y], map.inks.sacred, edge);
    }
}

/// How large the airfield of a lot is, beside the plan of it.
pub(super) fn airfield_scale(lot: &Lot) -> f32 {
    (lot.width / 1050.0).min(lot.depth / 300.0)
}

/// The airfield as `studio_town` lays it out, in metres to the right of the
/// drop-off and inwards from it.
fn airfield(painter: &Painter, map: &Projection, lot: &Lot) {
    let (scale, inks) = (airfield_scale(lot), map.inks);
    let place = |x: f32, z: f32| lot.at(x * scale, z * scale);
    let block = |[x0, z0, x1, z1]: [f32; 4], colour: Color32| {
        let corners = [(x0, z0), (x1, z0), (x1, z1), (x0, z1)].map(|(x, z)| map.at(place(x, z)));
        painter.add(Shape::convex_polygon(corners.to_vec(), colour, Stroke::NONE));
    };
    // The mown ground, what is paved, then the runway and the way beside it.
    for it in [[-508., 145., 508., 255.], [-398., 42., 328., 158.], [-308., 0., 212., 52.], [-161., 248., 161., 300.]] {
        block(it, inks.airfield);
    }
    for it in [[-396., 45., 326., 148.], [-307., 0., 180., 49.], [-159., 254., 159., 299.]] {
        block(it, inks.apron);
    }
    for it in [[-507., 196., 507., 242.], [-453., 147., 453., 164.]] {
        block(it, inks.tar);
    }
    for (x, bend) in [(353.0_f32, -57.0), (191.0, 0.0), (70.0, -50.0)] {
        for side in [-1.0, 1.0] {
            let ends = [place(x * side, 156.0), place((x + bend) * side, 208.0)];
            ribbon(painter, map, &ends, 7.5 * scale, 0.0, 0.0, inks.tar);
        }
    }
    if map.close() > 0.15 {
        for i in -16..=16 {
            let x = i as f32 * 26.0;
            block([x - 7.0, 218.2, x + 7.0, 219.8], inks.paint);
        }
        for z in [201.0, 237.0] {
            block([-492.0, z - 0.6, 492.0, z + 0.6], inks.paint);
        }
    }
    // The terminal: its halls in front of the long concourse.
    block([-292., 41., 194., 65.], inks.terminal);
    for (x, half, front) in [(-244., 41., 22.), (-168., 35., 17.), (-99., 34., 21.), (0., 65., 14.), (97., 32., 19.), (153., 24., 25.)] {
        block([x - half, front, x + half, 46.], inks.terminal);
    }
}

fn rank(way: &studio_core::Way) -> usize {
    match way.kind {
        RoadKind::Highway => 3,
        RoadKind::Main => 2,
        _ if way.half >= 6.0 => 2,
        RoadKind::Street => 1,
        RoadKind::Lane => 0,
    }
}

/// A stretch of a road or river as far as it is in view.
pub(super) struct Run {
    way: usize,
    /// Which of the roads of the inks it is.
    rank: usize,
    points: Vec<Vec2>,
    /// Whether it begins and ends where the way does, not at the edge of the view.
    ends: [bool; 2],
}

fn runs(map: &Projection, land: &Land) -> Vec<Run> {
    let mut runs = Vec::new();
    for (index, way) in land.roads.ways.iter().enumerate() {
        // Paths show on the small map while walking, and on the large one close up.
        let paths_from = if map.tilted() { 0.9 } else { 1.3 };
        let hidden = if way.path { map.close() < paths_from } else { !way.river && way.kind == RoadKind::Lane && map.close() < 0.16 };
        if hidden {
            continue;
        }
        let mut points = Vec::new();
        let mut began = true;
        let mut add = |points: &mut Vec<Vec2>, ends: [bool; 2]| {
            if !points.is_empty() {
                runs.push(Run { way: index, rank: rank(way), points: std::mem::take(points), ends });
            }
        };
        for (number, piece) in way.course.pieces.iter().enumerate() {
            if !map.visible(piece.start, piece.length + way.half) {
                add(&mut points, [began, false]);
                continue;
            }
            if points.is_empty() {
                began = number == 0;
                points.push(piece.start);
            }
            // Subdivide bends more as their projected size increases, and long
            // pieces of a tilted view, whose ends may lie far behind.
            let mut steps = (piece.length * (piece.bend.abs() * map.scale * 0.5).sqrt())
                .ceil()
                .max(1.0) as usize;
            if map.tilted() {
                steps = steps.max((piece.length / 30.0).ceil() as usize);
            }
            for i in 1..=steps {
                points.push(piece.at(piece.length * i as f32 / steps as f32).place);
            }
        }
        add(&mut points, [began, true]);
    }
    runs
}

/// Draws all roads and rivers, and returns what of them is in view.
pub(super) fn roads(painter: &Painter, map: &Projection, land: &Land) -> Vec<Run> {
    let runs = runs(map, land);
    let (ways, inks) = (&land.roads.ways, map.inks);
    for run in runs.iter().filter(|run| ways[run.way].river) {
        ribbon(painter, map, &run.points, ways[run.way].half, 1.5 * map.fine, 0.0, inks.water);
    }
    for run in runs.iter().filter(|run| ways[run.way].path) {
        let half = ways[run.way].half;
        if map.tilted() {
            ribbon(painter, map, &run.points, 0.6 * half, 0.8 * map.fine, 0.0, inks.alley);
        } else {
            let width = (half * map.scale * 0.8).max(1.0);
            let points: Vec<Pos2> = run.points.iter().map(|&it| map.at(it)).collect();
            painter.extend(Shape::dashed_line(&points, Stroke::new(width, inks.path), 3.5 * map.fine, 2.5 * map.fine));
        }
    }
    // From far away, small streets are only faint lines.
    let far = map.close() < 0.2;
    let border = (0.5 + 0.3 * map.close()).clamp(0.6, 1.3) * map.fine;
    // All sides before all fillings, so that junctions run into one another.
    // Highways lie over the rest.
    for ranks in [0..3, 3..4] {
        for sides in [true, false] {
            for rank in ranks.clone() {
                let (fill, side, thinnest) = inks.roads[rank];
                for run in runs.iter().filter(|run| run.rank == rank) {
                    let way = &ways[run.way];
                    if way.river || way.path {
                        continue;
                    }
                    let (colour, half, thinnest, wider) = if far && rank < 2 {
                        if sides {
                            continue;
                        }
                        (inks.faint, 0.0, 0.7 * map.fine, 0.0)
                    } else {
                        let thinnest = if far { 0.6 * thinnest } else { thinnest } * map.fine;
                        let (colour, wider) = if sides { (side, border) } else { (fill, 0.0) };
                        (colour, way.half, thinnest, wider)
                    };
                    ribbon(painter, map, &run.points, half, thinnest, wider, colour);
                    // Round ends close the gaps where one road goes on as another.
                    if (2.0 * half * map.scale).max(thinnest) > 2.5 {
                        let last = run.points.len() - 1;
                        for (at, ends) in [(run.points[0], run.ends[0]), (run.points[last], run.ends[1])] {
                            if ends {
                                cap(painter, map, at, half, thinnest, wider, colour);
                            }
                        }
                    }
                }
            }
        }
    }
    runs
}

/// Writes text with a rim, its middle at `middle`, turned clockwise by `angle`.
pub(super) fn lettering(painter: &Painter, galley: Arc<Galley>, middle: Pos2, angle: f32, [ink, halo]: [Color32; 2]) {
    let corner = middle - Rot2::from_angle(angle) * (0.5 * galley.size());
    for around in 0..8 {
        let out = Rot2::from_angle(around as f32 * PI / 4.0) * vec2(1.3, 0.0);
        let mut text = TextShape::new(corner + out, galley.clone(), halo);
        text.angle = angle;
        text.override_text_color = Some(halo);
        painter.add(text);
    }
    let mut text = TextShape::new(corner, galley, ink);
    text.angle = angle;
    painter.add(text);
}

/// Names of towns, where nothing else is in the way. `taken` is what is.
pub(super) fn towns(painter: &Painter, map: &Projection, scene: &Scene, taken: &mut Vec<Rect>) {
    if map.close() > 1.6 {
        return;
    }
    let ink = map.inks.towns;
    for town in scene.towns.iter().filter(|t| t.visible && t.density > 0.0) {
        let at = map.at(town.centre);
        if !map.rect.contains(at) {
            continue;
        }
        let format = TextFormat {
            font_id: FontId::proportional(13.5 * map.fine),
            extra_letter_spacing: 1.8 * map.fine,
            color: ink,
            ..Default::default()
        };
        let galley = painter.layout_job(LayoutJob::single_section(town.name.to_uppercase(), format));
        // Where something stands in its way, a little above or below does as well.
        let free = [0.0, -24.0, 24.0]
            .map(|lower| Rect::from_center_size(at + vec2(0.0, lower * map.fine), galley.size()))
            .into_iter()
            .find(|label| !taken.iter().any(|other| label.expand(4.0).intersects(*other)));
        if let Some(label) = free {
            lettering(painter, galley, label.center(), 0.0, [ink, map.inks.halo]);
            taken.push(label);
        }
    }
}

/// The part of a line from `a` to `b` that is inside of `within`.
fn clip(a: Pos2, b: Pos2, within: Rect) -> Option<(Pos2, Pos2)> {
    let along = b - a;
    let (mut from, mut to) = (0.0_f32, 1.0_f32);
    for (toward, room) in [
        (-along.x, a.x - within.min.x),
        (along.x, within.max.x - a.x),
        (-along.y, a.y - within.min.y),
        (along.y, within.max.y - a.y),
    ] {
        if toward == 0.0 {
            if room < 0.0 {
                return None;
            }
        } else if toward < 0.0 {
            from = from.max(room / toward);
        } else {
            to = to.min(room / toward);
        }
    }
    (from < to).then(|| (a + along * from, a + along * to))
}

/// The longest nearly straight stretch of a line, inside of `within`.
fn straightest(points: &[Pos2], within: Rect) -> Option<(Pos2, Pos2)> {
    let mut best: Option<(Pos2, Pos2)> = None;
    let mut begun: Option<(Pos2, egui::Vec2)> = None;
    for pair in points.windows(2) {
        let Some((a, b)) = clip(pair[0], pair[1], within) else {
            begun = None;
            continue;
        };
        let heading = (b - a).normalized();
        let start = match begun {
            Some((start, first)) if first.dot(heading) > 0.985 => start,
            _ => {
                begun = Some((a, heading));
                a
            }
        };
        if best.is_none_or(|(x, y)| x.distance(y) < start.distance(b)) {
            best = Some((start, b));
        }
    }
    best
}

/// Names of roads along them, the large ones first.
pub(super) fn names(painter: &Painter, map: &Projection, scene: &Scene, land: &Land, runs: &[Run], taken: &mut Vec<Rect>) {
    if map.close() < 0.45 {
        return;
    }
    let names: HashMap<Id, &str> = scene.roads.iter().map(|road| (road.id, road.name.as_str())).collect();
    let mut order: Vec<&Run> = runs
        .iter()
        .filter(|run| !land.roads.ways[run.way].river && !land.roads.ways[run.way].path)
        .collect();
    order.sort_by_key(|run| std::cmp::Reverse(run.rank));
    let mut written: Vec<(&str, Pos2)> = Vec::new();
    for run in order {
        let Some(&name) = names.get(&land.roads.ways[run.way].id) else { continue };
        if name.starts_with("Ramp ") {
            continue;
        }
        let points: Vec<Pos2> = run.points.iter().map(|&it| map.at(it)).collect();
        let Some((from, to)) = straightest(&points, map.rect.shrink(4.0)) else { continue };
        let ink = map.inks.names;
        let size = if run.rank >= 2 { 12.5 } else { 11.5 } * map.fine;
        let galley = painter.layout_no_wrap(name.replacen("Jalan ", "Jl. ", 1), FontId::proportional(size), ink);
        let middle = from + 0.5 * (to - from);
        if from.distance(to) < galley.size().x + 12.0
            || written.iter().any(|&(other, at)| other == name && at.distance(middle) < 300.0)
        {
            continue;
        }
        // Never upside down.
        let mut angle = (to - from).angle();
        if angle > FRAC_PI_2 {
            angle -= PI;
        } else if angle < -FRAC_PI_2 {
            angle += PI;
        }
        let half = 0.5 * galley.size();
        let (sin, cos) = (angle.sin().abs(), angle.cos().abs());
        let label = Rect::from_center_size(middle, 2.0 * vec2(half.x * cos + half.y * sin, half.x * sin + half.y * cos));
        if taken.iter().any(|other| label.expand(2.0).intersects(*other)) {
            continue;
        }
        lettering(painter, galley, middle, angle, [ink, map.inks.halo]);
        written.push((name, middle));
        taken.push(label);
    }
}
