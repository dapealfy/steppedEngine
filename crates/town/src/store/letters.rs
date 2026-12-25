//! Boards over shops. From far away they are pictures; up close their letters stand out
//! of them, cut from the same shapes by scripts/make-stores.py.

use std::collections::HashMap;
use std::sync::LazyLock;

use glam::{Vec2, Vec3, vec2, vec3};
use serde::Deserialize;

use crate::mesh::{Kit, Paint, look};

/// Pixels along each side of a page, and how high the picture of a board is on it.
const PAGE: f32 = 1024.0;
const PRINTED: f32 = 160.0;

/// A name in plates that lie on each other. Its measures are in heights of the sign, to
/// the right from its left end and up from its middle.
#[derive(Deserialize)]
struct Sign {
    /// How much of the height of its board it takes.
    share: f32,
    wide: f32,
    layers: Vec<Layer>,
}

#[derive(Deserialize)]
struct Layer {
    colour: [u8; 3],
    /// How far it stands out of the board, in metres.
    out: f32,
    points: Vec<f32>,
    /// How many of the points each of its outlines has. What is solid lies on their left.
    lines: Vec<usize>,
    triangles: Vec<u32>,
}

static SIGNS: LazyLock<HashMap<String, Sign>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("../../../../assets/town/stores/signs.json")).expect("make-stores.py wrote it")
});

/// The board of a shop: what it says, and where its picture is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pub sign: &'static str,
    pub page: u8,
    /// The first row of its picture, in pixels.
    pub row: f32,
}

impl Board {
    pub fn paint(&self) -> Paint {
        Paint::new(look::SIGN, [255; 3]).with([self.page, 0, 0])
    }

    /// Where on the page a place on the board is: heights of the board to the right of its
    /// middle, and from its foot up.
    fn printed(&self, across: f32, up: f32) -> Vec2 {
        vec2(0.5 * PAGE + across * PRINTED, self.row + (1.0 - up) * PRINTED) / PAGE
    }

    /// Half of the part of its picture that holds the name, in heights of the board.
    fn half(&self) -> f32 {
        let sign = &SIGNS[self.sign];
        0.5 * sign.wide * sign.share + 0.02
    }

    /// The colour next to the name, a narrow strip of the picture that can be stretched.
    pub fn plain(&self) -> [f32; 4] {
        [2.0, self.row + 1.0, 8.0, self.row + PRINTED - 1.0].map(|it| it / PAGE)
    }
}

impl Kit<'_> {
    /// A board from one place on the plan to another, seen from the left of the way.
    pub fn fascia(&mut self, board: &Board, [from, to]: [Vec2; 2], low: f32, high: f32) {
        let (tall, middle) = (high - low, 0.5 * (from + to));
        let along = (to - from).normalize_or(Vec2::X);
        if self.near() {
            self.picture(from, to, low, high, board.plain(), board.paint());
            let turn = (-along.y).atan2(along.x);
            self.at(vec3(middle.x, low, middle.y), turn).sized(tall).letters(board, tall);
            return;
        }
        let half = along * board.half() * tall;
        self.picture(from, middle - half, low, high, board.plain(), board.paint());
        self.printed_name(board, [middle - half, middle + half], low, high);
        self.picture(middle + half, to, low, high, board.plain(), board.paint());
    }

    /// Only the middle of its picture, with the name on it.
    pub fn printed_name(&mut self, board: &Board, [from, to]: [Vec2; 2], low: f32, high: f32) {
        let (foot, head) = (board.printed(-board.half(), 0.0), board.printed(board.half(), 1.0));
        self.picture(from, to, low, high, [foot.x, head.y, head.x, foot.y], board.paint());
    }

    /// How wide that is on a board of some height.
    pub fn name_wide(board: &Board, high: f32) -> f32 {
        2.0 * board.half() * high
    }

    /// The name itself, on a board as high as one unit of the kit.
    fn letters(&mut self, board: &Board, tall: f32) {
        let sign = &SIGNS[board.sign];
        for layer in &sign.layers {
            let out = layer.out / tall;
            let places: Vec<Vec2> = (layer.points.chunks_exact(2))
                .map(|it| vec2(it[0] - 0.5 * sign.wide, it[1]) * sign.share)
                .collect();
            let first = self.mesh.corners.len() as u32;
            for at in &places {
                let uv = board.printed(at.x, at.y + 0.5);
                self.corner(vec3(at.x, at.y + 0.5, -out), Vec3::NEG_Z, uv, 0.95, board.paint());
            }
            self.mesh.indices.extend(layer.triangles.iter().map(|it| first + it));
            self.rims(layer, &places, out);
        }
    }

    /// The sides of plates.
    fn rims(&mut self, layer: &Layer, places: &[Vec2], out: f32) {
        let paint = Paint::new(look::PAINT, layer.colour).aged(0.1).with([90, 0, 0]).shaded(0.72);
        let mut left = places;
        for &count in &layer.lines {
            let (line, rest) = left.split_at(count);
            left = rest;
            for (index, &from) in line.iter().enumerate() {
                let to = line[(index + 1) % count];
                let way = vec3(to.y - from.y, from.x - to.x, 0.0);
                let four = [(from, 0.0), (to, 0.0), (to, -out), (from, -out)];
                self.face(four.map(|(it, z)| vec3(it.x, it.y + 0.5, z)), way, 0.8, paint);
            }
        }
    }
}
