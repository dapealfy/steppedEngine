//! The mountains of the island as rain and time have left them: a broken rim
//! around the mouth of the volcano, and ravines, cliffs and rock on all four.

use std::sync::Arc;

use glam::{Vec2, vec2};

use crate::{
    Canyon, Cliffs, Crater, Layer, LayerKind, Look, MaskBy, MaskRule, Material, Planting, Raster, Ravines,
    Scene, Share, Touch,
};

/// The summit of the volcano.
const VOLCANO: Vec2 = vec2(1100.0, -900.0);
/// The floor of the old crater with its lake and the road around it: its
/// middle, and how far from there nothing may change.
const BASIN: (Vec2, f32) = (vec2(30.0, -880.0), 560.0);
/// How far from a road or a river the ground stays as it is, and how many
/// metres further it takes to be free.
const BESIDE: [f32; 2] = [55.0, 45.0];
/// The same for walls of rock, which may come closer.
const BESIDE_WALLS: [f32; 2] = [26.0, 26.0];
/// The same around towns and single buildings.
const AROUND: [f32; 2] = [20.0, 40.0];
/// Up to this height grass covers the volcano. Above it there is nothing but
/// ash and cinders.
const ASH: f32 = 600.0;

impl Scene {
    /// Leaves the heights of the volcano bare. Scree lies below everything
    /// now, and grass covers it up to those heights wherever scree did not
    /// cover grass before: by the same rule turned round, under the same
    /// number, so that not a patch of it moves further down.
    pub(crate) fn bare_the_heights(&mut self) {
        let find = |look| self.materials.iter().position(|it| it.look == look);
        let (Some(grass), Some(scree)) = (find(Look::Grass), find(Look::Scree)) else {
            return;
        };
        let steep = self.materials[scree].rules.iter().cloned();
        let gentle = steep.map(|rule| MaskRule { invert: true, ..rule });
        let low = MaskRule { from: -1000.0, to: ASH, fade: 90.0, ..MaskRule::new(MaskBy::Height) };
        let lawn = Material {
            id: self.materials[scree].id,
            rules: gentle.chain([low]).collect(),
            ..Material::new(Look::Grass)
        };
        self.materials[grass] = Material {
            id: self.materials[grass].id,
            name: "Ash and scree".into(),
            ..Material::new(Look::Scree)
        };
        self.materials.remove(scree);
        self.materials.insert(grass + 1, lawn);
    }

    /// Cuts the mouth of the volcano open towards the south-west, and ravines
    /// into the four mountains of the island. The ground stays as it is along
    /// roads and rivers, below towns and buildings and around the crater lake,
    /// on level land and below the mountains. Call it last: the layers lie
    /// above the lake beds, but get their numbers after everything else.
    pub(crate) fn carve_mountains(&mut self) {
        // Where each summit is, how far its ravines reach, how many large
        // ones there are, how deep they are, how high the steps of rock in
        // their walls are, and how high its knobs of rock.
        let mountains = [
            ("the volcano", 31, VOLCANO, 1400.0, 8.0, 60.0, 32.0, 5.0),
            ("the western peak", 32, vec2(-1622.0, -900.0), 800.0, 7.0, 40.0, 20.0, 4.0),
            ("the middle peak", 33, vec2(-836.0, -1208.0), 760.0, 7.0, 40.0, 20.0, 4.0),
            ("the northern peak", 34, vec2(-22.0, -1574.0), 700.0, 6.0, 34.0, 18.0, 4.0),
        ];
        let reaches: Vec<(Vec2, f32)> = mountains.iter().map(|it| (it.2, it.3)).collect();
        let spared = Arc::new(self.spared(&reaches, BESIDE));
        let rule = |by, from, to, fade| MaskRule { from, to, fade, ..MaskRule::new(by) };

        // The mouth is a bowl again, which rain had filled, and its rim is
        // broken where the town looks at it.
        let towards = vec2(-0.47, 0.883);
        let mut layers = vec![
            Layer {
                seed: 9,
                ..named("Mouth of the volcano", LayerKind::Crater(Crater {
                    centre: VOLCANO,
                    radius: 120.0,
                    depth: 80.0,
                    rim: 12.0,
                    ruggedness: 0.8,
                }))
            },
            Layer {
                seed: 4,
                ..named("Breach in the rim", LayerKind::Canyon(Canyon {
                    start: VOLCANO + towards * 40.0,
                    end: VOLCANO + towards * 340.0,
                    width: 120.0,
                    depth: 55.0,
                    floor: 0.25,
                    winding: 0.25,
                }))
            },
        ];
        for (name, seed, centre, radius, count, depth, cliffs, knobs) in mountains {
            let ravines = Ravines { centre, radius, count, depth, cliffs, knobs };
            layers.push(Layer {
                seed,
                mask: vec![
                    rule(MaskBy::Height, 45.0, 4000.0, 25.0),
                    rule(MaskBy::Slope, 20.0, 90.0, 8.0),
                    MaskRule { invert: true, map: spared.clone(), ..MaskRule::new(MaskBy::Painted) },
                ],
                ..named(&format!("Ravines of {name}"), LayerKind::Ravines(ravines))
            });
        }
        let below = self.layers.iter().position(|layer| layer.name == "Lake bed, south");
        let first = below.expect("the island has its lake") + 1;
        for (offset, layer) in layers.into_iter().enumerate() {
            let id = self.next_id();
            self.layers.insert(first + offset, Layer { id, ..layer });
        }
        self.plant_mountains();
        self.raise_cliffs();
    }

    /// Breaks the steep slopes of the whole island into walls of rock with ledges between them.
    /// They lie above everything else that shapes the mountains, but get their number last.
    fn raise_cliffs(&mut self) {
        let spared = Arc::new(self.spared(&[(Vec2::ZERO, self.size)], BESIDE_WALLS));
        let rule = |by, from, to, fade| MaskRule { from, to, fade, ..MaskRule::new(by) };
        let last = self.layers.iter().rposition(|layer| matches!(layer.kind, LayerKind::Ravines(_)));
        let layer = Layer {
            id: self.next_id(),
            seed: 35,
            mask: vec![
                rule(MaskBy::Height, 22.0, 4000.0, 14.0),
                rule(MaskBy::Slope, 31.0, 90.0, 9.0),
                MaskRule { invert: true, map: spared, ..MaskRule::new(MaskBy::Painted) },
            ],
            ..named("Cliffs", LayerKind::Cliffs(Cliffs {
                height: 75.0,
                steepness: 0.62,
                blocks: 80.0,
                rubble: 0.6,
            }))
        };
        self.layers.insert(last.expect("the mountains have ravines") + 1, layer);

        // What has come down from them lies in the hollow along their feet.
        let at_the_foot = || vec![
            rule(MaskBy::Curvature, -1.0, -0.40, 0.25),
            rule(MaskBy::Slope, 0.0, 38.0, 8.0),
            rule(MaskBy::Height, 30.0, 720.0, 20.0),
        ];
        let plantings = [
            Planting {
                seed: 36,
                density: 26.0,
                smallest: 2.0,
                largest: 5.0,
                sink: 0.6,
                mask: at_the_foot(),
                ..mixed("Blocks below the walls", &[("mossy_boulder", 1.0)])
            },
            Planting {
                seed: 37,
                density: 110.0,
                smallest: 0.5,
                largest: 1.7,
                sink: 0.2,
                mask: at_the_foot(),
                ..mixed("Rubble below the walls", &[("mossy_boulder", 0.5), ("mossy_rock", 0.5)])
            },
        ];
        for planting in plantings {
            let id = self.next_id();
            self.plantings.push(Planting { id, ..planting });
        }
    }

    /// What grows and lies on the mountains above their forests: trees that
    /// climb higher where a ravine keeps the ground damp, shrubs on ledges,
    /// and the rock that has come down from the cliffs.
    fn plant_mountains(&mut self) {
        let range = |by, from, to, fade| MaskRule { from, to, fade, ..MaskRule::new(by) };
        let plantings = [
            Planting {
                seed: 21,
                density: 120.0,
                smallest: 0.55,
                largest: 1.0,
                mask: vec![
                    range(MaskBy::Height, 420.0, 640.0, 50.0),
                    range(MaskBy::Slope, 0.0, 44.0, 5.0),
                    range(MaskBy::Moisture, 0.16, 1.0, 0.08),
                ],
                ..mixed("Trees in the ravines", &[("slim_tree", 0.6), ("round_tree", 0.4)])
            },
            Planting {
                seed: 22,
                density: 420.0,
                smallest: 0.6,
                largest: 1.4,
                mask: vec![
                    range(MaskBy::Height, 330.0, 720.0, 60.0),
                    range(MaskBy::Slope, 0.0, 40.0, 6.0),
                    MaskRule { size: 70.0, ..range(MaskBy::Noise, 0.42, 1.0, 0.06) },
                ],
                ..mixed("Shrubs on the ledges", &[("shrub", 1.0)])
            },
            Planting {
                seed: 23,
                density: 16.0,
                smallest: 0.5,
                largest: 2.6,
                sink: 0.25,
                mask: vec![
                    range(MaskBy::Slope, 30.0, 47.0, 6.0),
                    range(MaskBy::Height, 440.0, 900.0, 40.0),
                ],
                ..mixed("Rubble below the cliffs", &[("mossy_boulder", 0.6), ("mossy_rock", 0.4)])
            },
            Planting {
                seed: 24,
                density: 3.0,
                smallest: 2.2,
                largest: 4.5,
                sink: 0.6,
                mask: vec![
                    range(MaskBy::Slope, 8.0, 40.0, 6.0),
                    range(MaskBy::Height, 440.0, 900.0, 40.0),
                ],
                ..mixed("Blocks of lava", &[("mossy_boulder", 1.0)])
            },
        ];
        for planting in plantings {
            let id = self.next_id();
            self.plantings.push(Planting { id, ..planting });
        }
    }

    /// Where ravines and walls leave the ground alone, from 0 to 1, as far as they can
    /// reach from their summits. `beside` is for roads and rivers, like `BESIDE`.
    fn spared(&self, reaches: &[(Vec2, f32)], beside: [f32; 2]) -> Raster {
        let mut map = Raster::new(self.resolution() as usize);
        let size = self.size;
        let near = |place: Vec2, room: f32| {
            reaches.iter().any(|&(centre, radius)| place.distance(centre) < radius + room)
        };
        let mut press = |path: &[Vec2], [kept, fading]: [f32; 2]| {
            let radius = kept + fading;
            if path.iter().any(|&place| near(place, radius)) {
                let touch = Touch { path, radius, softness: fading / radius };
                touch.press(&mut map, size, |_, weight, old| old.max(weight));
            }
        };
        // Roads and rivers bend little between their points.
        let roads = self.roads.iter().map(|road| road.points.iter().map(|it| it.place).collect());
        let rivers = self.rivers.iter().map(|river| river.points.iter().map(|it| it.place).collect());
        for path in roads.chain(rivers).collect::<Vec<Vec<Vec2>>>() {
            // In pieces that share their ends, since most of a long one is far away.
            for start in (0..path.len().saturating_sub(1)).step_by(8) {
                press(&path[start..path.len().min(start + 9)], beside);
            }
        }
        for town in &self.towns {
            press(&[town.centre], [town.radius + AROUND[0], AROUND[1]]);
        }
        for building in &self.buildings {
            let half = 0.5 * building.width.hypot(building.depth);
            press(&[building.place], [half + AROUND[0], AROUND[1]]);
        }
        press(&[BASIN.0], [BASIN.1, AROUND[1]]);
        map.share_plain_tiles();
        map
    }
}

fn named(name: &str, kind: LayerKind) -> Layer {
    Layer { name: name.into(), ..Layer::new(kind) }
}

/// A planting of several assets, with how much there is of each.
fn mixed(name: &str, assets: &[(&str, f32)]) -> Planting {
    let shares = assets.iter().map(|&(asset, share)| Share { asset: asset.into(), share });
    Planting { mix: shares.collect(), ..Planting::new(assets[0].0, name) }
}
