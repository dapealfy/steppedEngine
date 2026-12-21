//! What the ground is covered with: materials stacked from the bottom up, each
//! lying where its rules accept the ground, with painting on top.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{Id, MaskBy, MaskRule, Raster, Setting, Unit};

/// The scans that natural ground can show. Their order matches MATERIALS in
/// studio-assets.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Look {
    Sand,
    Grass,
    /// Fallen leaves, as on the floor of a forest.
    Litter,
    Soil,
    Rock,
    /// Rock with moss on it.
    Mossy,
    Scree,
    Pebbles,
    Snow,
}

impl Look {
    pub const ALL: [Self; 9] = [
        Self::Sand,
        Self::Grass,
        Self::Litter,
        Self::Soil,
        Self::Rock,
        Self::Mossy,
        Self::Scree,
        Self::Pebbles,
        Self::Snow,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Sand => "Sand",
            Self::Grass => "Grass",
            Self::Litter => "Fallen leaves",
            Self::Soil => "Soil",
            Self::Rock => "Rock",
            Self::Mossy => "Mossy rock",
            Self::Scree => "Scree",
            Self::Pebbles => "Pebbles",
            Self::Snow => "Snow",
        }
    }
}

/// Something that covers the ground wherever its rules accept it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub id: Id,
    pub name: String,
    pub visible: bool,
    pub look: Look,
    /// How much of the ground it covers where its rules accept it, from 0 to 1.
    pub coverage: f32,
    /// Where it lies. A place counts as far as every rule accepts it. The
    /// material at the bottom covers whatever the others leave free.
    pub rules: Vec<MaskRule>,
    /// Where it was painted by hand, from 0 to 1. Paint shows it above every
    /// other material, whatever the rules say. It is saved in a file of its own.
    #[serde(skip)]
    pub paint: Arc<Raster>,
}

impl Material {
    pub const MAX_RULES: usize = 4;

    /// A material that is not part of a scene yet, everywhere.
    pub fn new(look: Look) -> Self {
        Self {
            id: Id::default(),
            name: look.label().into(),
            visible: true,
            look,
            coverage: 1.0,
            rules: Vec::new(),
            paint: Arc::default(),
        }
    }

    pub fn settings(&mut self) -> Vec<Setting<'_>> {
        vec![Setting::new(
            "Coverage",
            Unit::Share,
            0.0..=1.0,
            &mut self.coverage,
            "How much of the ground it covers where its rules accept it",
        )]
    }

    /// What the ground of a new scene is made of: in a warm climate with a
    /// sea, or in a cool one with snow on the heights. Rules on flow, wear,
    /// sediment and moisture follow erosion.
    pub fn standard(warm: bool) -> Vec<Self> {
        let rule = |by, from, to, fade| MaskRule {
            from,
            to,
            fade,
            ..MaskRule::new(by)
        };
        // Plants hold on to steeper ground where it is warm.
        let (loose, bare) = if warm { (42.0, 50.0) } else { (30.0, 38.0) };
        let mut materials = vec![
            Self::new(Look::Grass),
            Self {
                rules: vec![rule(MaskBy::Trees, 0.35, 1.0, 0.25)],
                ..Self::new(Look::Litter)
            },
            Self {
                name: "Fresh sediment".into(),
                rules: vec![rule(MaskBy::Sediment, 1.0, 1000.0, 0.8)],
                ..Self::new(Look::Soil)
            },
            Self {
                rules: vec![rule(MaskBy::Slope, loose, 90.0, 7.0)],
                ..Self::new(Look::Scree)
            },
            Self {
                rules: vec![rule(MaskBy::Slope, bare, 90.0, 6.0)],
                ..Self::new(Look::Rock)
            },
            Self {
                name: "Damp rock".into(),
                rules: vec![
                    rule(MaskBy::Slope, bare, 90.0, 6.0),
                    rule(MaskBy::Moisture, 0.45, 1.0, 0.2),
                ],
                ..Self::new(Look::Mossy)
            },
            Self {
                name: "Stream beds".into(),
                rules: vec![rule(MaskBy::Flow, 0.62, 1.0, 0.1)],
                ..Self::new(Look::Pebbles)
            },
        ];
        materials.push(if warm {
            Self {
                name: "Beaches".into(),
                rules: vec![
                    rule(MaskBy::Shore, -100.0, 3.0, 3.0),
                    rule(MaskBy::Slope, 0.0, 22.0, 8.0),
                ],
                ..Self::new(Look::Sand)
            }
        } else {
            Self {
                rules: vec![
                    rule(MaskBy::Height, 420.0, 4000.0, 60.0),
                    rule(MaskBy::Slope, 0.0, 40.0, 8.0),
                ],
                ..Self::new(Look::Snow)
            }
        });
        materials
    }
}

impl MaskBy {
    /// What a terrain layer's mask can depend on: nothing that only exists
    /// once the terrain is finished.
    pub const FOR_LAYERS: [Self; 5] = [
        Self::Height,
        Self::Slope,
        Self::Curvature,
        Self::Noise,
        Self::Painted,
    ];
    /// What decides where plants grow.
    pub const FOR_PLANTS: [Self; 10] = [
        Self::Height,
        Self::Slope,
        Self::Curvature,
        Self::Noise,
        Self::Painted,
        Self::Flow,
        Self::Wear,
        Self::Sediment,
        Self::Moisture,
        Self::Shore,
    ];
    /// What decides where materials lie. They are painted without a rule.
    pub const FOR_MATERIALS: [Self; 10] = [
        Self::Height,
        Self::Slope,
        Self::Curvature,
        Self::Noise,
        Self::Flow,
        Self::Wear,
        Self::Sediment,
        Self::Moisture,
        Self::Shore,
        Self::Trees,
    ];
}
