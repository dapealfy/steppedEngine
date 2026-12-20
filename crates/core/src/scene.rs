use std::sync::Arc;

use glam::{Vec3, vec2};
use serde::{Deserialize, Serialize};

use crate::{
    Canyon, Crater, Island, Layer, LayerId, LayerKind, MaskBy, MaskRule, Mountain, Noise,
    NoiseStyle, Ridge, Tile,
};

/// Everything a project contains, as plain data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// Side of the square world, which is centred on the origin. It never
    /// changes: painted maps are made for it.
    pub size: f32,
    pub sun: Sun,
    /// Height of the sea, if there is one.
    pub sea: Option<f32>,
    /// What the terrain is made of, from the bottom up. Without layers it is
    /// flat ground at height zero.
    pub layers: Vec<Layer>,
    /// The highest layer ID given out so far.
    pub(crate) last_layer: u32,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new(2048.0)
    }
}

impl Scene {
    /// How wide a world can be, in metres.
    pub const SIZES: [f32; 4] = [1024.0, 2048.0, 4096.0, 8192.0];
    pub const MAX_LAYERS: usize = 64;
    /// How many tiles may be painted, all maps together. They take up half a
    /// gigabyte, and as much again on the GPU.
    pub const MAX_TILES: usize = 8192;
    /// How far from the origin a layer may be placed, in metres.
    pub const REACH: f32 = 8192.0;

    /// Level ground without a sea.
    pub fn new(size: f32) -> Self {
        Self {
            size,
            sun: Sun {
                azimuth: 135.0,
                elevation: 40.0,
            },
            sea: None,
            layers: Vec::new(),
            last_layer: 0,
        }
    }

    /// Height samples along each side: one for every metre, but never more than
    /// 4097, which puts them two metres apart in the largest world.
    pub fn resolution(&self) -> u32 {
        (self.size as u32).min(4096) + 1
    }

    /// Every painted tile in it.
    pub(crate) fn tiles(&self) -> impl Iterator<Item = &Arc<Tile>> {
        let maps = self.layers.iter().flat_map(Layer::maps);
        maps.flat_map(|map| map.tiles().iter().flatten())
    }

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    /// Adds a layer on top and gives it its ID.
    pub(crate) fn push(&mut self, layer: Layer) {
        self.last_layer += 1;
        let id = LayerId(self.last_layer);
        self.layers.push(Layer { id, ..layer });
    }

    /// A mountain range with a valley through it, two kilometres wide.
    pub fn valley() -> Self {
        let mut scene = Self::new(2048.0);
        scene.sun = Sun {
            azimuth: 118.0,
            elevation: 28.0,
        };
        scene.push(named(
            "Range",
            12,
            LayerKind::Noise(Noise {
                height: 420.0,
                size: 1300.0,
                detail: 3.0,
                roughness: 0.5,
                weathering: 0.35,
                warp: 0.35,
                ..Noise::new(NoiseStyle::Ridges)
            }),
        ));
        scene.push(named(
            "Summit",
            3,
            LayerKind::Mountain(Mountain {
                centre: vec2(-320.0, -420.0),
                radius: 620.0,
                height: 260.0,
                steepness: 0.6,
                ruggedness: 0.8,
            }),
        ));
        scene.push(named(
            "Valley",
            5,
            LayerKind::Canyon(Canyon {
                start: vec2(-1150.0, 520.0),
                end: vec2(1150.0, 250.0),
                width: 620.0,
                depth: 170.0,
                floor: 0.12,
                winding: 0.6,
            }),
        ));
        scene.push(Layer {
            mask: vec![MaskRule {
                to: 22.0,
                fade: 14.0,
                ..MaskRule::new(MaskBy::Slope)
            }],
            ..named(
                "Foothills",
                11,
                LayerKind::Noise(Noise {
                    height: 16.0,
                    size: 150.0,
                    detail: 2.0,
                    ..Noise::new(NoiseStyle::Hills)
                }),
            )
        });
        scene
    }

    /// A volcanic island in the sea, eight kilometres across with its waters.
    pub fn island() -> Self {
        let mut scene = Self::new(8192.0);
        scene.sea = Some(0.0);
        scene.sun = Sun {
            azimuth: 118.0,
            elevation: 34.0,
        };
        let on_land = |from: f32, fade: f32| MaskRule {
            from,
            fade,
            ..MaskRule::new(MaskBy::Height)
        };
        scene.push(named(
            "Coast",
            4,
            LayerKind::Island(Island {
                radius: 2750.0,
                stretch: 1.35,
                direction: 96.0,
                height: 110.0,
                depth: 120.0,
                ruggedness: 0.55,
                ..Default::default()
            }),
        ));
        scene.push(Layer {
            mask: vec![on_land(35.0, 30.0)],
            ..named(
                "Highlands",
                8,
                LayerKind::Noise(Noise {
                    height: 420.0,
                    size: 2600.0,
                    detail: 8.0,
                    roughness: 0.55,
                    weathering: 0.5,
                    warp: 0.5,
                    ..Noise::new(NoiseStyle::Ridges)
                }),
            )
        });
        scene.push(named(
            "Volcano",
            3,
            LayerKind::Mountain(Mountain {
                centre: vec2(950.0, -450.0),
                radius: 2100.0,
                height: 760.0,
                steepness: 0.85,
                ruggedness: 0.7,
            }),
        ));
        scene.push(named(
            "Volcano's mouth",
            9,
            LayerKind::Crater(Crater {
                centre: vec2(950.0, -450.0),
                radius: 170.0,
                depth: 130.0,
                rim: 10.0,
                ruggedness: 0.5,
            }),
        ));
        scene.push(named(
            "Western ridge",
            6,
            LayerKind::Ridge(Ridge {
                start: vec2(-2300.0, -150.0),
                end: vec2(-350.0, -700.0),
                width: 800.0,
                height: 330.0,
                ruggedness: 0.8,
            }),
        ));
        scene.push(Layer {
            mask: vec![on_land(3.0, 2.0)],
            ..named(
                "Rolling ground",
                11,
                LayerKind::Noise(Noise {
                    height: 22.0,
                    size: 260.0,
                    detail: 5.0,
                    ..Noise::new(NoiseStyle::Hills)
                }),
            )
        });
        scene
    }
}

fn named(name: &str, seed: u32, kind: LayerKind) -> Layer {
    Layer {
        name: name.into(),
        seed,
        ..Layer::new(kind)
    }
}

/// Where the sun stands, in degrees.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sun {
    /// Compass bearing: 0 is north, 90 is east.
    pub azimuth: f32,
    /// Height above the horizon.
    pub elevation: f32,
}

impl Sun {
    /// Unit vector pointing at the sun.
    pub fn direction(self) -> Vec3 {
        let (sin_a, cos_a) = self.azimuth.to_radians().sin_cos();
        let (sin_e, cos_e) = self.elevation.to_radians().sin_cos();
        Vec3::new(sin_a * cos_e, sin_e, -cos_a * cos_e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scenes_survive_being_written_as_text() {
        for scene in [Scene::new(1024.0), Scene::valley(), Scene::island()] {
            let text = serde_json::to_string_pretty(&scene).unwrap();
            assert_eq!(serde_json::from_str::<Scene>(&text).unwrap(), scene);
        }
        let text = serde_json::to_string(&Scene::valley()).unwrap();
        assert!(text.contains(r#""kind":"mountain","centre":[-320.0,-420.0]"#));
    }

    #[test]
    fn sun_follows_the_compass() {
        let at = |azimuth, elevation| Sun { azimuth, elevation }.direction();
        assert!(at(0.0, 0.0).abs_diff_eq(Vec3::NEG_Z, 1e-6), "north is -Z");
        assert!(at(90.0, 0.0).abs_diff_eq(Vec3::X, 1e-6), "east is +X");
        assert!(at(180.0, 0.0).abs_diff_eq(Vec3::Z, 1e-6), "south is +Z");
        assert!(at(270.0, 0.0).abs_diff_eq(Vec3::NEG_X, 1e-6), "west is -X");
        assert!(at(0.0, 90.0).abs_diff_eq(Vec3::Y, 1e-6), "overhead is +Y");
    }
}
