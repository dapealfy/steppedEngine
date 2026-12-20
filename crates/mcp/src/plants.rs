//! What an AI can ask for around plants, rocks and models.

use schemars::JsonSchema;
use serde::Deserialize;
use studio_core::{MaskBy, Object, Planting, Share};

use crate::calls::{Point, Rule};

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Scatter {
    /// What grows or lies there, and how much there is of each.
    #[schemars(length(min = 1, max = 8))]
    pub assets: Vec<AssetShare>,
    /// What to call it, so that people recognise it.
    pub name: Option<String>,
    /// What is left out starts at what suits the first asset.
    #[serde(default)]
    pub settings: PlantingSettings,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AssetShare {
    /// A key from `list_assets`.
    pub asset: String,
    /// Next to the others. 1 if left out.
    #[schemars(range(min = 0, max = 1000))]
    pub share: Option<f32>,
}

/// The numbers of a planting.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlantingSettings {
    /// How many there are on a hectare (100 m by 100 m) where every rule accepts the ground.
    #[schemars(range(min = 0.1, max = 200_000))]
    pub density: Option<f32>,
    /// Size of the smallest next to the usual size, such as 0.8.
    #[schemars(range(min = 0.1, max = 5))]
    pub smallest: Option<f32>,
    /// Size of the largest next to the usual size, such as 1.2.
    #[schemars(range(min = 0.1, max = 5))]
    pub largest: Option<f32>,
    /// How far they lean with the slope, from 0 for upright to 1.
    #[schemars(range(min = 0, max = 1))]
    pub lean: Option<f32>,
    /// How deep they sit in the ground, in metres.
    #[schemars(range(min = -2, max = 5))]
    pub sink: Option<f32>,
    /// Another number puts everything in other places.
    pub seed: Option<u32>,
    /// Where they grow: a place counts as far as every rule accepts it. At most 4. With a `painted` rule, use `paint_mask` next.
    #[schemars(length(max = 4))]
    pub rules: Option<Vec<Rule>>,
}

impl Scatter {
    pub fn to_planting(&self, name_of: impl Fn(&str) -> String) -> Result<Planting, String> {
        let first = self.assets.first().ok_or("assets is empty")?;
        let name = self.name.clone().unwrap_or_else(|| name_of(&first.asset));
        let mut planting = Planting::new(&first.asset, &name);
        planting.mix = shares(&self.assets);
        self.settings.change(&mut planting);
        Ok(planting)
    }
}

fn shares(assets: &[AssetShare]) -> Vec<Share> {
    let share = |it: &AssetShare| Share {
        asset: it.asset.clone(),
        share: it.share.unwrap_or(1.0),
    };
    assets.iter().map(share).collect()
}

impl PlantingSettings {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn change(&self, planting: &mut Planting) {
        for (slot, value) in [
            (&mut planting.density, self.density),
            (&mut planting.smallest, self.smallest),
            (&mut planting.largest, self.largest),
            (&mut planting.lean, self.lean),
            (&mut planting.sink, self.sink),
        ] {
            *slot = value.unwrap_or(*slot);
        }
        planting.seed = self.seed.unwrap_or(planting.seed);
        if let Some(rules) = &self.rules {
            let painted = planting.map().cloned();
            planting.mask = rules.iter().map(Rule::to_rule).collect();
            // A new list of rules does not wipe what is painted.
            let mut kept = planting.mask.iter_mut();
            if let Some(rule) = kept.find(|rule| rule.by == MaskBy::Painted) {
                rule.map = painted.unwrap_or_default();
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PlaceObject {
    /// What to place. All of it is one step to undo.
    #[schemars(length(min = 1, max = 256))]
    pub objects: Vec<NewObject>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewObject {
    /// A key from `list_assets`.
    pub asset: String,
    /// As [x, z].
    pub place: Point,
    pub name: Option<String>,
    /// What is left out starts upright on the ground, in the usual size.
    #[serde(default)]
    pub pose: Pose,
}

/// How an object stands.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Pose {
    /// Metres above the ground. It moves with the ground when that changes.
    #[schemars(range(min = -1000, max = 4000))]
    pub above: Option<f32>,
    /// Degrees that it is turned clockwise, seen from above.
    #[schemars(range(min = -360, max = 360))]
    pub turn: Option<f32>,
    /// Degrees that it nods over to the south.
    #[schemars(range(min = -360, max = 360))]
    pub nod: Option<f32>,
    /// Degrees that it rolls over to the east.
    #[schemars(range(min = -360, max = 360))]
    pub roll: Option<f32>,
    /// 1 is its usual size.
    #[schemars(range(min = 0.01, max = 100))]
    pub scale: Option<f32>,
    /// Which of the asset's forms it has, counted from 0.
    pub form: Option<u32>,
}

impl Pose {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    pub fn change(&self, object: &mut Object) {
        for (slot, value) in [
            (&mut object.above, self.above),
            (&mut object.turn.x, self.nod),
            (&mut object.turn.y, self.turn),
            (&mut object.turn.z, self.roll),
            (&mut object.scale, self.scale),
        ] {
            *slot = value.unwrap_or(*slot);
        }
        object.form = self.form.unwrap_or(object.form);
    }
}

impl NewObject {
    pub fn to_object(&self, name_of: impl Fn(&str) -> String) -> Object {
        let mut object = Object {
            id: Default::default(),
            name: self.name.clone().unwrap_or_else(|| name_of(&self.asset)),
            asset: self.asset.clone(),
            form: 0,
            place: self.place.into(),
            above: 0.0,
            turn: Default::default(),
            scale: 1.0,
        };
        self.pose.change(&mut object);
        object
    }
}

#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ImportAsset {
    /// A glTF, GLB or OBJ file in the folder of the project or of all projects, such as "models/hut.glb".
    pub file: String,
    pub name: Option<String>,
}

/// Replaces what grows in a planting.
pub fn replace_assets(planting: &mut Planting, assets: &[AssetShare]) {
    planting.mix = shares(assets);
}
