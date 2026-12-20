use glam::Vec3;

/// Everything a project contains, as plain data.
#[derive(Clone, Debug, PartialEq)]
pub struct Scene {
    /// Side of the square world, which is centred on the origin.
    pub size: f32,
    pub sun: Sun,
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
        }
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
