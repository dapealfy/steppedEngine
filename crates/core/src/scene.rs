use glam::{Vec3, vec2};

use crate::{Canyon, Layer, LayerId, LayerKind, MaskBy, MaskRule, Mountain, Noise, NoiseStyle};

/// Everything a project contains, as plain data.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// Side of the square world, which is centred on the origin.
    pub size: f32,
    pub sun: Sun,
    /// What the terrain is made of, from the bottom up. Without layers it is
    /// flat ground at height zero.
    pub layers: Vec<Layer>,
    /// The highest layer ID given out so far.
    pub(crate) last_layer: u32,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            // 2049 samples a side then sit exactly one metre apart.
            size: 2048.0,
            sun: Sun {
                azimuth: 135.0,
                elevation: 40.0,
            },
            layers: Vec::new(),
            last_layer: 0,
        }
    }
}

impl Scene {
    pub const MAX_LAYERS: usize = 64;
    /// How far from the origin a layer may be placed, in metres.
    pub const REACH: f32 = 8192.0;

    pub fn layer(&self, id: LayerId) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    /// What a new window shows: a mountain range with a valley through it.
    pub fn example() -> Self {
        let mut scene = Self {
            sun: Sun {
                azimuth: 118.0,
                elevation: 28.0,
            },
            ..Default::default()
        };
        let mut place = |name: &str, seed: u32, mask: Vec<MaskRule>, kind: LayerKind| {
            scene.last_layer += 1;
            scene.layers.push(Layer {
                id: LayerId(scene.last_layer),
                name: name.into(),
                seed,
                mask,
                ..Layer::new(kind)
            });
        };
        place(
            "Range",
            12,
            vec![],
            LayerKind::Noise(Noise {
                height: 420.0,
                size: 1300.0,
                detail: 3.0,
                roughness: 0.5,
                weathering: 0.35,
                warp: 0.35,
                ..Noise::new(NoiseStyle::Ridges)
            }),
        );
        place(
            "Summit",
            3,
            vec![],
            LayerKind::Mountain(Mountain {
                centre: vec2(-320.0, -420.0),
                radius: 620.0,
                height: 260.0,
                steepness: 0.6,
                ruggedness: 0.8,
            }),
        );
        place(
            "Valley",
            5,
            vec![],
            LayerKind::Canyon(Canyon {
                start: vec2(-1150.0, 520.0),
                end: vec2(1150.0, 250.0),
                width: 620.0,
                depth: 170.0,
                floor: 0.12,
                winding: 0.6,
            }),
        );
        place(
            "Foothills",
            11,
            vec![MaskRule {
                to: 22.0,
                fade: 14.0,
                ..MaskRule::new(MaskBy::Slope)
            }],
            LayerKind::Noise(Noise {
                height: 16.0,
                size: 150.0,
                detail: 2.0,
                ..Noise::new(NoiseStyle::Hills)
            }),
        );
        scene
    }
}

/// Where the sun stands, in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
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
    fn sun_follows_the_compass() {
        let at = |azimuth, elevation| Sun { azimuth, elevation }.direction();
        assert!(at(0.0, 0.0).abs_diff_eq(Vec3::NEG_Z, 1e-6), "north is -Z");
        assert!(at(90.0, 0.0).abs_diff_eq(Vec3::X, 1e-6), "east is +X");
        assert!(at(180.0, 0.0).abs_diff_eq(Vec3::Z, 1e-6), "south is +Z");
        assert!(at(270.0, 0.0).abs_diff_eq(Vec3::NEG_X, 1e-6), "west is -X");
        assert!(at(0.0, 90.0).abs_diff_eq(Vec3::Y, 1e-6), "overhead is +Y");
    }
}
