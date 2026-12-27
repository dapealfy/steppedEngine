//! Plants, rocks and models: what there is, where it grows by rules, and where
//! it was placed by hand.

use std::path::PathBuf;
use std::sync::Arc;

use glam::{Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::{Id, Layer, MaskBy, MaskRule, Raster, Setting, Unit};

/// What an asset is good for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Group {
    Trees,
    Plants,
    Grass,
    Rocks,
    /// Models that were imported.
    Imported,
}

impl Group {
    pub const ALL: [Self; 5] = [
        Self::Trees,
        Self::Plants,
        Self::Grass,
        Self::Rocks,
        Self::Imported,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Trees => "Trees",
            Self::Plants => "Plants",
            Self::Grass => "Grass",
            Self::Rocks => "Rocks",
            Self::Imported => "Imported",
        }
    }
}

/// A plant or rock that comes with the app.
pub struct BuiltIn {
    /// What projects and AI tools call it.
    pub key: &'static str,
    pub name: &'static str,
    pub group: Group,
    /// About how many there are on a hectare where it grows well.
    pub density: f32,
}

const fn built_in(key: &'static str, name: &'static str, group: Group, density: f32) -> BuiltIn {
    BuiltIn {
        key,
        name,
        group,
        density,
    }
}

pub const BUILT_IN: [BuiltIn; 24] = [
    built_in("canopy_tree", "Rainforest giant", Group::Trees, 60.0),
    built_in("round_tree", "Round tree", Group::Trees, 110.0),
    built_in("slim_tree", "Young tree", Group::Trees, 200.0),
    built_in("banyan", "Banyan", Group::Trees, 12.0),
    built_in("flame_tree", "Flame tree", Group::Trees, 60.0),
    built_in("coconut_palm", "Coconut palm", Group::Trees, 80.0),
    built_in("column_tree", "Mast tree", Group::Trees, 250.0),
    built_in("frangipani", "Frangipani", Group::Trees, 120.0),
    built_in("banana", "Banana plant", Group::Trees, 250.0),
    built_in("sapling", "Sapling", Group::Plants, 600.0),
    built_in("taro", "Elephant ears", Group::Plants, 900.0),
    built_in("fern", "Fern", Group::Plants, 2500.0),
    built_in("calathea", "Prayer plant", Group::Plants, 2000.0),
    built_in("anthurium", "Anthurium", Group::Plants, 1500.0),
    built_in("weed", "Dock", Group::Plants, 3000.0),
    built_in("shrub", "Shrub", Group::Plants, 700.0),
    built_in("grass", "Grass", Group::Grass, 90_000.0),
    built_in("tall_grass", "Tall grass", Group::Grass, 35_000.0),
    built_in("turf", "Lawn", Group::Grass, 30_000.0),
    // Where it grows, the land is cut into paddies with low banks between them.
    built_in("rice", "Rice", Group::Grass, 130_000.0),
    built_in("mossy_boulder", "Mossy boulder", Group::Rocks, 15.0),
    built_in("mossy_rock", "Mossy rock", Group::Rocks, 60.0),
    built_in("boulder", "Boulder", Group::Rocks, 15.0),
    built_in("fallen_log", "Fallen log", Group::Rocks, 10.0),
];

pub fn find_built_in(key: &str) -> Option<&'static BuiltIn> {
    BUILT_IN.iter().find(|it| it.key == key)
}

/// Something that grows or lies wherever its rules allow.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Planting {
    pub id: Id,
    pub name: String,
    pub visible: bool,
    /// Every random detail follows from this number.
    pub seed: u32,
    /// What grows here.
    pub mix: Vec<Share>,
    /// How many there are on a hectare where every rule accepts the ground.
    pub density: f32,
    /// How large the smallest and the largest are, next to the usual size.
    pub smallest: f32,
    pub largest: f32,
    /// How far they lean with the ground: 0 is upright, and 1 at a right angle to it.
    pub lean: f32,
    /// How deep they sit in the ground, in metres.
    pub sink: f32,
    /// Where they grow. A place counts as far as every rule accepts it.
    pub mask: Vec<MaskRule>,
}

/// One asset of a planting.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Share {
    pub asset: String,
    /// How much there is of it, next to the others.
    pub share: f32,
}

impl Planting {
    pub const MAX_RULES: usize = Layer::MAX_RULES;
    pub const MAX_MIX: usize = 8;

    /// A planting of one asset that is not part of a scene yet. Adding it gives
    /// it an ID.
    pub fn new(asset: &str, name: &str) -> Self {
        let known = find_built_in(asset);
        let group = known.map_or(Group::Imported, |it| it.group);
        let rule = |by, from, to, fade| MaskRule {
            from,
            to,
            fade,
            ..MaskRule::new(by)
        };
        let (lean, sink, steepest) = match group {
            Group::Trees => (0.0, 0.0, 34.0),
            Group::Plants => (0.5, 0.0, 40.0),
            Group::Grass if asset == "rice" => (0.0, 0.0, 4.0),
            Group::Grass => (0.8, 0.0, 38.0),
            Group::Rocks => (0.8, 0.1, 70.0),
            Group::Imported => (0.0, 0.0, 30.0),
        };
        Self {
            id: Id::default(),
            name: name.into(),
            visible: true,
            seed: 1,
            mix: vec![Share {
                asset: asset.into(),
                share: 1.0,
            }],
            density: known.map_or(20.0, |it| it.density),
            smallest: 0.8,
            largest: 1.2,
            lean,
            sink,
            mask: vec![rule(MaskBy::Slope, 0.0, steepest, 6.0)],
        }
    }

    /// What is painted on it, if it has a painted rule.
    pub fn map(&self) -> Option<&Arc<Raster>> {
        let mut painted = self.mask.iter().filter(|rule| rule.by == MaskBy::Painted);
        painted.next().map(|rule| &rule.map)
    }

    pub(crate) fn map_mut(&mut self) -> Option<&mut Arc<Raster>> {
        let mut rules = self.mask.iter_mut();
        let painted = rules.find(|rule| rule.by == MaskBy::Painted);
        painted.map(|rule| &mut rule.map)
    }

    /// Every number that shapes it, apart from its rules.
    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        vec![
            Setting::new(
                "Density",
                Unit::PerHectare,
                0.1..=200_000.0,
                &mut self.density,
                "How many there are on a hectare, which is a square 100 m wide",
            ),
            Setting::new(
                "Smallest",
                Unit::Share,
                0.1..=5.0,
                &mut self.smallest,
                "Size of the smallest next to the usual size",
            ),
            Setting::new(
                "Largest",
                Unit::Share,
                0.1..=5.0,
                &mut self.largest,
                "Size of the largest next to the usual size",
            ),
            Setting::new(
                "Lean",
                Unit::Share,
                0.0..=1.0,
                &mut self.lean,
                "How far they lean with the slope of the ground",
            ),
            Setting::new(
                "Sink",
                Unit::Metres,
                -2.0..=5.0,
                &mut self.sink,
                "How deep they sit in the ground",
            ),
        ]
    }
}

/// One thing that was placed by hand.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Object {
    pub id: Id,
    pub name: String,
    pub asset: String,
    /// Which of the asset's forms it has. Numbers past the last begin anew.
    #[serde(default)]
    pub form: u32,
    /// East and south.
    pub place: Vec2,
    /// Metres above the ground. It moves with the ground when that changes.
    #[serde(default)]
    pub above: f32,
    /// Degrees around the axes: how far it nods to the south, how far it is
    /// turned clockwise seen from above, and how far it rolls to the east.
    #[serde(default)]
    pub turn: Vec3,
    pub scale: f32,
}

impl Object {
    pub const SCALES: std::ops::RangeInclusive<f32> = 0.01..=100.0;
}

/// A model that was brought into the project.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Import {
    pub id: Id,
    /// What plantings and objects call it.
    pub key: String,
    pub name: String,
    /// The prepared model in the project's folder, named after what is in it.
    pub file: String,
    /// Width, height and depth in metres.
    pub size: Vec3,
    pub triangles: u32,
    /// Where that file is right now: in the project's folder, or among those
    /// that have not been saved yet.
    #[serde(skip)]
    pub path: PathBuf,
}

impl PartialEq for Import {
    /// Saving moves the file, but the model stays the same.
    fn eq(&self, other: &Self) -> bool {
        let parts = |it: &Self| (it.id, it.size, it.triangles);
        let texts = |it: &Self| [it.key.clone(), it.name.clone(), it.file.clone()];
        parts(self) == parts(other) && texts(self) == texts(other)
    }
}

/// Turns a name into a key that nothing else has, such as `temple_gate`.
pub fn key_for(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let letters = name.chars().map(|it| match it {
        'a'..='z' | '0'..='9' => it,
        'A'..='Z' => it.to_ascii_lowercase(),
        _ => '_',
    });
    let plain: String = letters.collect();
    let words: Vec<&str> = plain.split('_').filter(|word| !word.is_empty()).collect();
    let base = match words.join("_") {
        text if text.is_empty() => "model".into(),
        text => text.chars().take(40).collect::<String>(),
    };
    let free = |key: &String| find_built_in(key).is_none() && !taken(key);
    let numbered = (2..).map(|number| format!("{base}_{number}"));
    let mut keys = std::iter::once(base.clone()).chain(numbered);
    keys.find(free).expect("numbers never run out")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_plain_and_unique() {
        assert_eq!(key_for("Temple Gate (old)", |_| false), "temple_gate_old");
        assert_eq!(key_for("寺", |_| false), "model");
        assert_eq!(key_for("Banana", |_| false), "banana_2");
        assert_eq!(key_for("hut", |key| key == "hut"), "hut_2");
    }

    #[test]
    fn built_in_keys_are_unique() {
        for (index, asset) in BUILT_IN.iter().enumerate() {
            let same = BUILT_IN.iter().position(|it| it.key == asset.key);
            assert_eq!(same, Some(index));
        }
    }
}
