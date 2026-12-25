//! The rice behind the club: the bank that one can walk out on, and the palms that close the
//! field on its far side.

use std::f32::consts::TAU;

use glam::{Vec3, vec3};
use studio_core::{BuildingKind, HeightField, Network};

use super::graves::{BESIDE, graves};
use crate::Lot;
use crate::dice::Dice;
use crate::mesh::{Kit, Paint, Plant, look};

/// How high the path on the bank is above the field, half its width, and half that of its foot.
pub(super) const BANK: [f32; 3] = [0.35, 0.6, 0.98];

/// A bank of earth between two fields, with grass on its sides. Matches `raised` in paddies.wgsl.
pub fn field_bank(kit: &mut Kit<'_>, lot: &Lot) {
    let earth = Paint::new(look::EARTH, [122, 98, 72]).aged(0.4);
    let grass = Paint::new(look::LAWN, [110, 130, 70]).with([1, 0, 0]);
    let [high, half, foot] = BANK;
    let parts = if kit.near() { 32 } else { 12 };
    let step = (lot.depth + 1.2) / parts as f32;
    let ring = |part: usize| {
        let z = -1.2 + step * part as f32;
        // Down to the field at its far end.
        let y = high * ((lot.depth - z) / 3.0).clamp(0.0, 1.0);
        [vec3(-foot, -0.3, z), vec3(-half, y, z), vec3(half, y, z), vec3(foot, -0.3, z)]
    };
    for part in 0..parts {
        let (a, b) = (ring(part), ring(part + 1));
        for (side, out, paint) in [(1, Vec3::Y, earth), (2, Vec3::X, grass)] {
            kit.face([a[side], a[side + 1], b[side + 1], b[side]], out + Vec3::Y, 0.95, paint);
        }
        // On its left side the slope makes room for the graves.
        let (from, to) = (a[0].z, b[0].z);
        for (from, to) in [(from, to.min(BESIDE[0])), (from.max(BESIDE[1]), to)] {
            if to - from > 1e-3 {
                let along = |z: f32| [0, 1].map(|it| a[it].lerp(b[it], (z - a[0].z) / step));
                let ([low, high], [next_low, next_high]) = (along(from), along(to));
                kit.face([low, high, next_high, next_low], Vec3::NEG_X + Vec3::Y, 0.95, grass);
            }
        }
    }
    graves(kit);
}

/// A row of palms along the far side of the field behind Merak, thick enough that nobody sees
/// the houses beyond it.
pub fn horizon(lots: &[Lot], network: &Network, heights: &HeightField) -> Vec<Plant> {
    let mut plants = Vec::new();
    for bank in lots.iter().filter(|it| it.kind == BuildingKind::FieldBank) {
        let mut dice = Dice::new(bank.seed ^ 0x9e37);
        let mut stand = |dice: &mut Dice, asset: &'static str, across: f32, beyond: f32, scale: f32| {
            let at = bank.at(across + dice.range(-1.4, 1.4), bank.depth + beyond + dice.range(-1.3, 1.3));
            let free = network.at(at).is_none_or(|near| near.edge > 3.0) && lots.iter().all(|lot| lot.distance(at) > 2.0);
            if free {
                let place = vec3(at.x, heights.height(at.x, at.y) - 0.05, at.y);
                plants.push(Plant { asset, form: dice.next() % 8, place, scale, turn: dice.range(0.0, TAU) });
            }
        };
        for (row, beyond) in [8.0, 12.5, 17.0, 22.0].into_iter().enumerate() {
            for tree in 0..34 {
                let across = -80.0 + 4.8 * tree as f32 + 2.4 * (row % 2) as f32;
                let scale = dice.range(0.8, 1.2);
                stand(&mut dice, "coconut_palm", across, beyond, scale);
                let scale = dice.range(0.7, 1.2);
                let low = if dice.chance(0.45) { "banana" } else { "shrub" };
                stand(&mut dice, low, across + 2.0, beyond - 1.5, scale * if low == "shrub" { 1.5 } else { 1.0 });
            }
        }
    }
    plants
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rice_grows_beside_the_bank_and_not_in_it() {
        let shader = include_str!("../../../render/src/shaders/paddies.wgsl");
        for (name, metres) in ["BANK_HIGH", "TRODDEN", "BANK_FOOT"].into_iter().zip(BANK) {
            assert!(shader.contains(&format!("const {name} = {metres};")), "{name}");
        }
    }
}
