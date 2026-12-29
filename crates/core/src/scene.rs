use std::sync::Arc;

use glam::{Vec2, Vec3, vec2};
use serde::{Deserialize, Serialize};

use crate::{cliff_temple, harbour, slipway};
use crate::structures::{LAMPS, PAVEMENT};

/// The middle of the statue of Garuda Agung on the island, and the
/// compass bearing that it and its park face: north-north-west, towards Kutara.
const GWK: glam::Vec2 = glam::Vec2::new(-230.0, 2790.0);
const GWK_FACING: f32 = 340.0;

/// The middle of the front of the club Merak in Canggala, on the line of the houses beside it,
/// and the compass bearing that it faces: the setting sun.
const MERAK: glam::Vec2 = glam::Vec2::new(-1385.8, 893.85);
const MERAK_FACING: f32 = 237.2;

/// Smooth values from 0 to 1 that change about once a unit, the same every time.
fn wobble(p: glam::Vec2) -> f32 {
    let corner = |x: f32, z: f32| {
        let n = (x as i32).wrapping_mul(73_856_093) ^ (z as i32).wrapping_mul(19_349_663);
        let n = (n as u32).wrapping_mul(0x2545_f491) ^ 0x9e37_79b9;
        let n = (n ^ (n >> 15)).wrapping_mul(0x2c1b_3c6d);
        (n ^ (n >> 12)) as f32 / u32::MAX as f32
    };
    let cell = p.floor();
    let f = p - cell;
    let u = f * f * (glam::Vec2::splat(3.0) - 2.0 * f);
    let (a, b) = (corner(cell.x, cell.y), corner(cell.x + 1.0, cell.y));
    let (c, d) = (corner(cell.x, cell.y + 1.0), corner(cell.x + 1.0, cell.y + 1.0));
    a + (b - a) * u.x + (c - a) * u.y + (a - b - c + d) * u.x * u.y
}

/// The line of Garuda Agung: the way from the statue towards the front
/// of its park, and the way to its right.
fn gwk_line() -> (glam::Vec2, glam::Vec2) {
    let (sin, cos) = GWK_FACING.to_radians().sin_cos();
    let ahead = vec2(sin, -cos);
    (ahead, vec2(-ahead.y, ahead.x))
}
use crate::{Blend, Building, BuildingKind, Oval, Canvas, Canyon, Crater, Erosion, Id, Import, Island, Lake, Layer, LayerKind, Lines, MaskBy, MaskRule, Material, Mountain, Noise, NoiseStyle, Object, Planting, Plateau, Raster, Ridge, Sculpt, River, RiverPoint, Pavement, Road, RoadKind, RoadPoint, Share, Surface, Tile, Touch, Town, Trees, Waterfall};

/// Everything a project contains, as plain data.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    /// Side of the square world, which is centred on the origin. It never
    /// changes: painted maps are made for it.
    pub size: f32,
    pub sun: Sun,
    /// Height of the sea, if there is one.
    pub sea: Option<f32>,
    /// How much of the sky clouds cover, from 0 to 1.
    #[serde(default = "some_clouds")]
    pub clouds: f32,
    /// What the terrain is made of, from the bottom up. Without layers it is
    /// flat ground at height zero.
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub lakes: Vec<Lake>,
    #[serde(default)]
    pub roads: Vec<Road>,
    #[serde(default)]
    pub rivers: Vec<River>,
    #[serde(default)]
    pub waterfalls: Vec<Waterfall>,
    /// Land that is built on by rules.
    #[serde(default)]
    pub towns: Vec<Town>,
    /// Buildings that were placed by hand.
    #[serde(default)]
    pub buildings: Vec<Building>,
    /// What covers the ground, from the bottom up.
    #[serde(default)]
    pub materials: Vec<Material>,
    /// What grows and lies on the ground by rules.
    #[serde(default)]
    pub plantings: Vec<Planting>,
    /// What was placed by hand.
    #[serde(default)]
    pub objects: Vec<Object>,
    /// Models that were brought into the project.
    #[serde(default)]
    pub imports: Vec<Import>,
    /// The highest ID given out so far. Layers and everything else share them.
    pub(crate) last_id: u32,
}

impl Default for Scene {
    fn default() -> Self {
        Self::new(2048.0)
    }
}

impl Scene {
    /// How wide a world can be, in metres.
    pub const SIZES: [f32; 4] = [1024.0, 2048.0, 4096.0, 8192.0];
    pub const MAX_LAYERS: usize = 72;
    pub const MAX_LAKES: usize = 64;
    pub const MAX_ROADS: usize = 1000;
    pub const MAX_RIVERS: usize = 64;
    pub const MAX_WATERFALLS: usize = 32;
    /// All roads together, in metres.
    pub const MAX_ROAD_LENGTH: f32 = 400_000.0;
    pub const MAX_TOWNS: usize = 64;
    pub const MAX_BUILDINGS: usize = 2000;
    pub const MAX_PLANTINGS: usize = 24;
    /// As many as Unity's terrain draws in two passes.
    pub const MAX_MATERIALS: usize = 8;
    pub const MAX_OBJECTS: usize = 10_000;
    pub const MAX_IMPORTS: usize = 32;
    /// How many tiles may be painted, all maps together. They take up half a
    /// gigabyte, and as much again on the GPU.
    pub const MAX_TILES: usize = 8192;
    /// How far from the origin a layer may be placed, in metres.
    pub const REACH: f32 = 8192.0;

    /// Level ground without a sea, with the materials of a cool climate.
    pub fn new(size: f32) -> Self {
        let mut scene = Self {
            size,
            sun: Sun {
                azimuth: 135.0,
                elevation: 40.0,
            },
            sea: None,
            clouds: some_clouds(),
            layers: Vec::new(),
            lakes: Vec::new(),
            roads: Vec::new(),
            rivers: Vec::new(),
            waterfalls: Vec::new(),
            towns: Vec::new(),
            buildings: Vec::new(),
            materials: Vec::new(),
            plantings: Vec::new(),
            objects: Vec::new(),
            imports: Vec::new(),
            last_id: 0,
        };
        scene.cover(false);
        scene
    }

    /// Gives the scene the standard materials of a warm or a cool climate.
    pub(crate) fn cover(&mut self, warm: bool) {
        let materials = Material::standard(warm);
        self.materials = materials
            .into_iter()
            .map(|material| Material {
                id: self.next_id(),
                ..material
            })
            .collect();
    }

    /// Height samples along each side: one for every metre, but never more than
    /// 4097, which puts them two metres apart in the largest world.
    pub fn resolution(&self) -> u32 {
        (self.size as u32).min(4096) + 1
    }

    /// Every painted tile in it.
    pub(crate) fn tiles(&self) -> impl Iterator<Item = &Arc<Tile>> {
        let layers = self.layers.iter().flat_map(Layer::maps);
        let plantings = self.plantings.iter().filter_map(Planting::map);
        let materials = self.materials.iter().map(|material| &material.paint);
        let maps = layers.chain(plantings).chain(materials);
        maps.flat_map(|map| map.tiles().iter().flatten())
    }

    pub fn layer(&self, id: Id) -> Option<&Layer> {
        self.layers.iter().find(|layer| layer.id == id)
    }

    pub fn lake(&self, id: Id) -> Option<&Lake> {
        self.lakes.iter().find(|lake| lake.id == id)
    }

    pub fn road(&self, id: Id) -> Option<&Road> {
        self.roads.iter().find(|road| road.id == id)
    }

    /// Roads that lead nowhere: what they are called, and where they end. Alleys may
    /// end anywhere, and other roads at a beach or at a building that was placed.
    pub fn dead_ends(&self, network: &crate::Network) -> Vec<(&str, Vec2)> {
        /// How far from its land a road still leads to a building, in metres.
        const CLOSE: f32 = 12.0;
        let ends = network.dead_ends().into_iter();
        let named = ends.filter_map(|(way, place)| Some((self.road(network.ways[way].id)?.name.as_str(), place)));
        let lost = named.filter(|(name, place)| {
            let may = ["Gang ", "Jalan Pantai "].iter().any(|kind| name.starts_with(kind));
            !may && !self.buildings.iter().any(|it| it.away(*place) < CLOSE)
        });
        lost.collect()
    }

    pub fn river(&self, id: Id) -> Option<&River> {
        self.rivers.iter().find(|river| river.id == id)
    }

    pub fn waterfall(&self, id: Id) -> Option<&Waterfall> {
        self.waterfalls.iter().find(|fall| fall.id == id)
    }

    pub fn town(&self, id: Id) -> Option<&Town> {
        self.towns.iter().find(|town| town.id == id)
    }

    pub fn building(&self, id: Id) -> Option<&Building> {
        self.buildings.iter().find(|building| building.id == id)
    }

    pub fn planting(&self, id: Id) -> Option<&Planting> {
        self.plantings.iter().find(|planting| planting.id == id)
    }

    pub fn material(&self, id: Id) -> Option<&Material> {
        self.materials.iter().find(|material| material.id == id)
    }

    pub fn object(&self, id: Id) -> Option<&Object> {
        self.objects.iter().find(|object| object.id == id)
    }

    /// Whether there is an asset with this key.
    pub fn has_asset(&self, key: &str) -> bool {
        crate::find_built_in(key).is_some() || self.imports.iter().any(|it| it.key == key)
    }

    /// What is painted on a layer, a planting or a material, if it has such a canvas.
    pub fn map(&self, id: Id, canvas: Canvas) -> Option<&Arc<crate::Raster>> {
        match self.layer(id) {
            Some(layer) => layer.map(canvas),
            None if canvas == Canvas::Mask => match self.material(id) {
                Some(material) => Some(&material.paint),
                None => self.planting(id)?.map(),
            },
            None => None,
        }
    }

    /// The highest ID that anything in the scene has.
    pub(crate) fn highest_id(&self) -> u32 {
        let ids = (self.layers.iter().map(|it| it.id))
            .chain(self.lakes.iter().map(|it| it.id))
            .chain(self.roads.iter().map(|it| it.id))
            .chain(self.rivers.iter().map(|it| it.id))
            .chain(self.waterfalls.iter().map(|it| it.id))
            .chain(self.towns.iter().map(|it| it.id))
            .chain(self.buildings.iter().map(|it| it.id))
            .chain(self.materials.iter().map(|it| it.id))
            .chain(self.plantings.iter().map(|it| it.id))
            .chain(self.objects.iter().map(|it| it.id))
            .chain(self.imports.iter().map(|it| it.id));
        ids.map(|Id(id)| id).max().unwrap_or(0)
    }

    /// An ID that nothing had before.
    pub(crate) fn next_id(&mut self) -> Id {
        self.last_id += 1;
        Id(self.last_id)
    }

    /// Adds a layer on top and gives it its ID.
    pub(crate) fn push(&mut self, layer: Layer) {
        let id = self.next_id();
        self.layers.push(Layer { id, ..layer });
    }

    fn plant(&mut self, planting: Planting) {
        let id = self.next_id();
        self.plantings.push(Planting { id, ..planting });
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
        scene.push(named("Rain", 1, LayerKind::Erosion(Erosion::default())));
        let rule = range_rule;
        scene.plant(Planting {
            density: 70_000.0,
            mask: vec![
                rule(MaskBy::Slope, 0.0, 30.0, 6.0),
                rule(MaskBy::Height, -500.0, 330.0, 60.0),
            ],
            ..mixed("Meadow", 1, &[("grass", 0.85), ("tall_grass", 0.15)])
        });
        scene.plant(Planting {
            density: 16.0,
            smallest: 0.5,
            largest: 1.6,
            mask: vec![rule(MaskBy::Slope, 0.0, 48.0, 8.0)],
            ..mixed("Boulders", 2, &[("boulder", 0.5), ("mossy_boulder", 0.5)])
        });
        scene.plant(Planting {
            density: 110.0,
            smallest: 0.2,
            largest: 0.8,
            mask: vec![rule(MaskBy::Slope, 0.0, 50.0, 8.0)],
            ..mixed("Stones", 3, &[("mossy_rock", 1.0)])
        });
        scene
    }

    /// Nirwana, an island inspired by Bali, eight kilometres across with its waters:
    /// mountains in the north, lowland for towns in the south, a peninsula
    /// behind a narrow neck, and small islands around it. The user drew the
    /// map for it, docs/target-map.png.
    pub fn island() -> Self {
        let mut scene = Self::ground_and_roads();
        scene.airport_access();
        scene.gwk_access();
        scene.settle();
        scene.plant_jungle();
        // These come last, so that everything before them keeps its number: the houses along a
        // road are dealt by the number of the road.
        scene.settle_harbour();
        scene.settle_merak();
        scene.settle_rental();
        scene.settle_macanraja();
        scene.settle_slipway();
        scene.carve_mountains();
        scene.settle_flea_market();
        scene.settle_cliff_temple();
        scene
    }

    /// The same island with nothing but its ground, its waters and the roads
    /// that `examples/draft_roads.rs` has planned, exactly as it wrote them.
    pub fn island_draft() -> Self {
        let mut scene = Self::ground_and_roads();
        scene.number_harbour();
        scene.carve_mountains();
        scene
    }

    fn ground_and_roads() -> Self {
        let mut scene = Self::new(8192.0);
        scene.sea = Some(0.0);
        scene.cover(true);
        scene.bare_the_heights();
        scene.sun = Sun {
            azimuth: 118.0,
            elevation: 34.0,
        };
        let coast = Island {
            depth: 60.0,
            ..Default::default()
        };
        scene.push(named(
            "Main island",
            3,
            LayerKind::Island(Island {
                centre: vec2(0.0, -520.0),
                radius: 2380.0,
                stretch: 1.22,
                direction: 90.0,
                height: 45.0,
                ruggedness: 0.55,
                ..coast.clone()
            }),
        ));
        // A narrow neck flows into the coasts on both sides, between two bays.
        scene.push(Layer {
            blend: Blend::Highest,
            ..named(
                "Narrow neck",
                2,
                LayerKind::Island(Island {
                    centre: vec2(-330.0, 1900.0),
                    radius: 1100.0,
                    stretch: 1.0,
                    direction: 174.0,
                    height: 14.0,
                    ruggedness: 0.85,
                    waist: 0.76,
                    ..coast.clone()
                }),
            )
        });
        // Other land joins wherever it is higher than the sea floor.
        let land = [
            ("Peninsula", 7, -430.0, 2850.0, 660.0, 1.5, 98.0, 45.0),
            (
                "North-western isle",
                3,
                -3290.0,
                -2050.0,
                400.0,
                1.8,
                82.0,
                45.0,
            ),
            (
                "North-eastern isle",
                5,
                2730.0,
                -2330.0,
                280.0,
                2.0,
                96.0,
                30.0,
            ),
            ("Eastern island", 6, 2730.0, 1650.0, 560.0, 1.5, 108.0, 90.0),
            ("Little isle", 8, 1930.0, 2550.0, 220.0, 1.9, 100.0, 18.0),
            ("Far isle", 9, 3180.0, 2640.0, 220.0, 1.7, 80.0, 22.0),
        ];
        for (name, seed, x, z, radius, stretch, direction, height) in land {
            scene.push(Layer {
                blend: Blend::Highest,
                ..named(
                    name,
                    seed,
                    LayerKind::Island(Island {
                        centre: vec2(x, z),
                        radius,
                        stretch,
                        direction,
                        height,
                        ruggedness: 0.6,
                        ..coast.clone()
                    }),
                )
            });
        }
        scene.push(named(
            "Sea cliffs",
            4,
            LayerKind::Ridge(Ridge {
                start: vec2(-1010.0, 2960.0),
                end: vec2(60.0, 3130.0),
                width: 330.0,
                height: 75.0,
                ruggedness: 0.6,
            }),
        ));
        for (name, seed, x, z, radius, height) in [
            ("Western peak", 5, -1650.0, -900.0, 950.0, 420.0),
            ("Middle peak", 12, -850.0, -1230.0, 900.0, 380.0),
            ("Northern peak", 7, -60.0, -1560.0, 820.0, 300.0),
        ] {
            scene.push(named(
                name,
                seed,
                LayerKind::Mountain(Mountain {
                    centre: vec2(x, z),
                    radius,
                    height,
                    steepness: 0.65,
                    ruggedness: 0.9,
                }),
            ));
        }
        scene.push(named(
            "Volcano",
            3,
            LayerKind::Mountain(Mountain {
                centre: vec2(1100.0, -900.0),
                radius: 1500.0,
                height: 850.0,
                steepness: 0.85,
                ruggedness: 0.7,
            }),
        ));
        scene.push(named(
            "Volcano's mouth",
            9,
            LayerKind::Crater(Crater {
                centre: vec2(1100.0, -900.0),
                radius: 140.0,
                depth: 110.0,
                rim: 10.0,
                ruggedness: 0.5,
            }),
        ));
        // High ground between the peaks and the volcano. It slopes gently to the
        // lowland, so that a road can climb it.
        scene.push(Layer {
            blend: Blend::Highest,
            ..named(
                "Highland",
                2,
                LayerKind::Plateau(Plateau {
                    centre: vec2(-20.0, -880.0),
                    radius: 1500.0,
                    height: 225.0,
                    edge: 0.75,
                    ruggedness: 0.5,
                }),
            )
        });
        scene.push(Layer {
            mask: vec![MaskRule {
                from: 190.0,
                fade: 130.0,
                ..MaskRule::new(MaskBy::Height)
            }],
            ..named(
                "Mountain ground",
                8,
                LayerKind::Noise(Noise {
                    height: 150.0,
                    size: 850.0,
                    detail: 6.0,
                    roughness: 0.55,
                    weathering: 0.5,
                    warp: 0.5,
                    ..Noise::new(NoiseStyle::Ridges)
                }),
            )
        });
        scene.push(Layer {
            mask: vec![MaskRule {
                from: 4.0,
                fade: 3.0,
                ..MaskRule::new(MaskBy::Height)
            }],
            ..named(
                "Rolling ground",
                11,
                LayerKind::Noise(Noise {
                    height: 7.0,
                    size: 420.0,
                    detail: 6.0,
                    ..Noise::new(NoiseStyle::Hills)
                }),
            )
        });
        // Rain wears down what is there so far. Craters, lakes and towns come
        // after it, so that they stay as they are drawn.
        scene.push(named("Rain", 1, LayerKind::Erosion(Erosion::default())));
        // An old crater at the foot of the volcano, with a lake in it.
        scene.push(named(
            "Old crater",
            2,
            LayerKind::Plateau(Plateau {
                centre: vec2(30.0, -880.0),
                radius: 720.0,
                height: 235.0,
                edge: 0.3,
                ruggedness: 0.5,
            }),
        ));
        for (name, seed, x, z, radius) in [
            ("Lake bed, north", 6, 130.0, -1060.0, 340.0),
            ("Lake bed, south", 3, -70.0, -740.0, 300.0),
        ] {
            scene.push(named(
                name,
                seed,
                LayerKind::Crater(Crater {
                    centre: vec2(x, z),
                    radius,
                    depth: 45.0,
                    rim: 4.0,
                    ruggedness: 0.9,
                }),
            ));
        }
        // The bay that the highway crosses is shallow, with banks of sand.
        scene.push(Layer {
            blend: Blend::Highest,
            ..named(
                "Floor of the bay",
                5,
                LayerKind::Plateau(Plateau {
                    centre: vec2(610.0, 1890.0),
                    radius: 1000.0,
                    height: -7.5,
                    edge: 0.4,
                    ruggedness: 0.8,
                }),
            )
        });
        scene.push(Layer {
            mask: vec![range_rule(MaskBy::Height, -9.5, -5.0, 1.5)],
            ..named(
                "Uneven floor",
                14,
                LayerKind::Noise(Noise {
                    height: 5.0,
                    size: 330.0,
                    detail: 5.0,
                    warp: 0.6,
                    ..Noise::new(NoiseStyle::Hills)
                }),
            )
        });
        // Those who built the highway heaped up sand to work from.
        for (seed, x, z, radius, height) in [
            (21, 1012.0, 1822.0, 30.0, 0.2),
            (22, 938.0, 1762.0, 46.0, 0.6),
            (23, 1048.0, 1868.0, 24.0, -0.8),
        ] {
            scene.push(Layer {
                blend: Blend::Highest,
                ..named(
                    "Heap of sand",
                    seed,
                    LayerKind::Plateau(Plateau {
                        centre: vec2(x, z),
                        radius,
                        height,
                        edge: 0.85,
                        ruggedness: 0.9,
                    }),
                )
            });
        }
        scene.level_towns();
        // Keep the beach inlet open immediately south of the seawall.
        scene.push(Layer {
            blend: Blend::Level,
            ..named("Airport inlet", 3, LayerKind::Plateau(Plateau {
                centre: vec2(-548.0, 2080.0), radius: 112.0, height: -6.0,
                edge: 0.38, ruggedness: 0.12,
            }))
        });
        // The runway, apron and forecourt share a datum. A low, undulating
        // beach shelf meets the existing shore outside those paved areas.
        let step = scene.size / (scene.resolution() - 1) as f32;
        let cell = move |metres: f32| ((metres + scene.size * 0.5) / step) as usize;
        for (name, height, beach) in [("Nirwana foreshore", 2.1, true), ("Nirwana airfield", 9.0, false)] {
            let mut fill = Raster::new(scene.resolution() as usize);
            fill.edit(crate::Area {
                low: [cell(-1700.0), cell(1450.0)],
                high: [cell(-250.0), cell(2220.0)],
            }, |x, z, _| {
                let p = vec2(x as f32, z as f32) * step - scene.size * 0.5;
                let pad = |x, z, w, d, r: f32| {
                    let q = (p - vec2(x, z)).abs() - vec2(w, d) + r;
                    q.max(glam::Vec2::ZERO).length() + q.max_element().min(0.0) - r
                };
                let dist = pad(-925.,1938.,528.,65.,42.)
                    .min(pad(-960.,1844.,458.,73.,48.))
                    .min(pad(-951.,1762.,340.,54.,40.))
                    .min(pad(-900.,1701.,205.,47.,35.))
                    .min(pad(-925.,2010.,182.,46.,32.));
                let wave = 14. * (p.x / 63. + p.y / 81.).sin() + 7. * (p.x / 29. - p.y / 22.).cos()
                    + 3. * (p.x / 11. + p.y / 9.).sin();
                let inland = ((p.x + 798.) / 235.).clamp(0.,1.);
                let t = if beach {
                    ((102. + wave - dist) / 47.).clamp(0.,1.) * (1.-inland)
                } else {
                    (1. - dist / (60. + wave * 0.8 - 27. * inland)).clamp(0.,1.)
                };
                t * t * (3. - 2. * t)
            });
            scene.push(Layer {
                blend: if beach { Blend::Highest } else { Blend::Level },
                mask: vec![MaskRule { map: Arc::new(fill), ..MaskRule::new(MaskBy::Painted) }],
                ..named(name, 1, LayerKind::Plateau(Plateau {
                    centre: vec2(-925., 1890.), radius: 950., height, edge: 0.1, ruggedness: 0.,
                }))
            });
        }
        scene.grade_gwk();
        scene.dig_harbour();
        let id = scene.next_id();
        scene.lakes.push(Lake {
            id,
            name: "Crater lake".into(),
            place: vec2(130.0, -1060.0),
            level: 231.0,
        });
        scene.build_roads();
        scene
    }

    /// Simpang Tugu Ngurah Rai, after the real junction in front of the
    /// airport: the bypass from Denpura to Nusa Tiga dives into a cut between
    /// walls and runs in a tunnel under an oval roundabout with a park in its
    /// middle, while slip roads beside the cut lead up to the roundabout and
    /// down from it. The toll road joins it from the east, the road to the
    /// terminal leaves it to the west, and Jalan Kutara Selatan comes in from the
    /// north-west, as Jalan Waringin does.
    fn airport_access(&mut self) {
        /// How deep the road lies under the roundabout, below where the bypass
        /// was; how far before the mouths of the tunnel its cut begins; and how
        /// long it stays level there, while the slip roads leave its lanes.
        const DEEP: f32 = 7.0;
        const CUT: f32 = 190.0;
        const LEVEL: f32 = 25.0;
        /// The middle of a slip road lies so far from that of the bypass beside
        /// the cut, and in the middle of its outer lanes where it leaves them, so
        /// many metres before the cut.
        const ASIDE: f32 = 24.0;
        const IN_LANES: f32 = 4.6;
        const LEAVES: f32 = 30.0;
        /// The mouths of the tunnel lie so far outside the asphalt of the ring,
        /// beyond its pavement and the top of the headwall.
        const MOUTHS: f32 = 4.25;
        let oval = Oval::NGURAH_RAI;
        // The ring is nearly level, a little higher in the south than the west.
        let ring_height = |bearing: f32| {
            let angle = bearing.to_radians();
            15.025 - 0.1 * angle.cos() + 0.15 * angle.sin() + 0.475 * (2.0 * angle).cos()
        };
        let named = |scene: &Self, name: &str| {
            scene.roads.iter().position(|it| it.name == name).expect("the draft has it")
        };

        // The bypass goes on before the cut and behind it.
        let place = named(self, "Jalan Bypass Wira");
        let bypass = self.roads.remove(place);
        let course = bypass.course();
        // The mouths keep the ring clear of the cut across its whole width, the
        // slopes of the ground behind its walls included, as it meets the ring
        // at a slant.
        let within = |along: f32| {
            let at = course.at(along);
            [-20.0, -14.0, -9.2, 0.0, 9.2, 14.0, 20.0].into_iter().any(|across| {
                let place = at.place + at.right() * across;
                oval.share(place, 0.5 * oval.width + MOUTHS) < 1.0
            })
        };
        let inside: Vec<f32> = (0..(course.length * 4.0) as usize)
            .map(|step| step as f32 * 0.25)
            .filter(|&along| within(along))
            .collect();
        let (north, south) = (inside[0], inside[inside.len() - 1]);
        let (from, to) = (north - CUT, south + CUT);
        let ground = |along: f32| course.at(along).height;
        let point = |along: f32, height: f32| RoadPoint::new(course.at(along).place, height);
        let kept = bypass.points.iter().zip(&course.points);
        let before = kept.clone().filter(|(_, at)| **at < from - 1.0).map(|(it, _)| *it);
        let behind = kept.filter(|(_, at)| **at > to + 1.0).map(|(it, _)| *it);
        let mut road = bypass.clone();
        road.points = before.chain([point(from, ground(from))]).collect();
        (road.lines, road.trees) = (Lines::None, Some(Trees::None));
        self.roads.insert(place, road);
        let mut road = bypass.clone();
        road.points = [point(to, ground(to))].into_iter().chain(behind).collect();
        (road.lines, road.trees, road.id) = (Lines::None, Some(Trees::None), self.next_id());
        self.roads.push(road);

        // Between them it runs down into the cut, through the tunnel and up again.
        let depth = |along: f32| {
            let away = (north - along).max(along - south).max(0.0);
            DEEP * eased(((CUT - LEVEL - away) / (CUT - LEVEL - 5.0)).clamp(0.0, 1.0))
        };
        let mut stations: Vec<f32> = (0..)
            .map(|step| from + 8.0 * step as f32)
            .take_while(|&along| along < to - 2.0)
            .filter(|along| (along - north).abs() > 2.0 && (along - south).abs() > 2.0)
            .collect();
        stations.extend([north, south, to]);
        stations.sort_by(f32::total_cmp);
        let points = stations.iter().map(|&along| RoadPoint {
            tunnel: (north..south).contains(&along),
            ..point(along, ground(along) - depth(along))
        });
        let id = self.next_id();
        self.roads.push(Road {
            id,
            name: "Underpass Simpang Tugu Wira".into(),
            width: 16.0,
            wear: 0.12,
            lines: Lines::None,
            ..Road::new(RoadKind::Highway, points.collect())
        });

        // Slip roads leave the outer lanes and run beside the cut to the ring,
        // and down from it into the same lanes on the other side. Traffic keeps
        // left, so the one that leads to the ring is on the left of the bypass
        // in the north, which runs south.
        let beside = |along: f32, across: f32| {
            let at = course.at(along);
            at.place + at.right() * across
        };
        let slips = [
            ("Jalur Lambat Utara Timur", -1.0, true),
            ("Jalur Lambat Utara Barat", 1.0, true),
            ("Jalur Lambat Selatan Timur", -1.0, false),
            ("Jalur Lambat Selatan Barat", 1.0, false),
        ];
        for (name, side, northern) in slips {
            // From where it leaves the lanes towards the ring.
            let (start, step) = if northern { (from - LEAVES, 1.0) } else { (to + LEAVES, -1.0) };
            let across = |along: f32| {
                let out = (step * (along - start) - LEAVES + 10.0) / 60.0;
                side * (IN_LANES + (ASIDE - IN_LANES) * eased(out.clamp(0.0, 1.0)))
            };
            let on_ring = |along: f32| oval.share(beside(along, across(along)), 0.0) < 1.0;
            let mut end = start;
            while !on_ring(end) {
                end += 0.25 * step;
            }
            let long = (end - start).abs();
            let mut places: Vec<(Vec2, f32)> = (0..)
                .map(|metres| start + step * 10.0 * metres as f32)
                .take_while(|along| step * (end - along) > 4.0)
                .map(|along| (beside(along, across(along)), ground(along)))
                .collect();
            let last = beside(end, across(end));
            let joins = ring_height(oval.bearing(last));
            places.push((last, joins));
            // The last metres meet the ring as high as it is.
            for (index, (_, height)) in places.iter_mut().enumerate() {
                let left = long - 10.0 * index as f32;
                let t = (1.0 - left / 30.0).clamp(0.0, 1.0);
                *height += (joins - *height) * t;
            }
            // Down from the ring they run the other way.
            let leads_in = (side < 0.0) == northern;
            if !leads_in {
                places.reverse();
            }
            let id = self.next_id();
            self.roads.push(Road {
                id,
                name: name.into(),
                width: 8.0,
                wear: 0.15,
                lines: Lines::None,
                pavement: Some(Pavement::Blocks),
                trees: Some(Trees::None),
                one_way: true,
                ..Road::new(RoadKind::Street, places.iter().map(|&(at, height)| RoadPoint::new(at, height)).collect())
            });
        }

        // The ring, clockwise, in two halves that meet where nothing joins it.
        for (name, first) in [("Bundaran Wira Utara", 225.0), ("Bundaran Wira Selatan", 45.0)] {
            let points = (0..=36).map(|step| {
                let bearing = first + 5.0 * step as f32;
                RoadPoint::new(oval.at(bearing), ring_height(bearing))
            });
            let id = self.next_id();
            self.roads.push(Road {
                id,
                name: name.into(),
                width: oval.width,
                wear: 0.15,
                lines: Lines::None,
                pavement: Some(Pavement::Blocks),
                trees: Some(Trees::None),
                one_way: true,
                ..Road::new(RoadKind::Street, points.collect())
            });
        }

        // The toll road joins it from the east.
        let approach = named(self, "Jalan Bandara Wira");
        let approach = &mut self.roads[approach];
        approach.lines = Lines::None;
        approach.trees = Some(Trees::None);
        let east = oval.at(90.0);
        approach.points.retain(|it| it.place.x > east.x + 2.0);
        approach.points.insert(0, RoadPoint::new(east, ring_height(90.0)));

        // Jalan Kutara Selatan comes down from the north-west.
        let kuta = named(self, "Jalan Kutara Selatan");
        let kuta = &mut self.roads[kuta];
        let corner = kuta.points.iter().position(|it| it.place.y > 1600.0).expect("it reaches the bypass");
        kuta.points.truncate(corner);
        let joins = 322.0;
        for (x, z, height) in [(-402.5, 1660.0, 13.7), (-400.5, 1705.0, 14.1), (-395.5, 1745.0, 14.5)] {
            kuta.points.push(RoadPoint::new(vec2(x, z), height));
        }
        let end = oval.at(joins);
        kuta.points.push(RoadPoint::new(end + oval.outward(joins) * 22.0, 14.7));
        kuta.points.push(RoadPoint::new(end, ring_height(joins)));

        // The road to the terminal leaves it to the west and turns north-west,
        // to the front of the airport.
        let leaves = 287.0;
        let start = oval.at(leaves);
        let out = oval.outward(leaves);
        let mut street = |name: &str, points: Vec<RoadPoint>, trees| {
            let id = self.next_id();
            self.roads.push(Road {
                id, name: name.into(), width: 11.0, wear: 0.18,
                lines: Lines::None, trees: Some(trees), pavement: Some(Pavement::Blocks),
                ..Road::new(RoadKind::Street, points)
            });
        };
        let mut points = vec![
            RoadPoint::new(start, ring_height(leaves)),
            RoadPoint::new(start + out * 22.0, 14.0),
        ];
        points.extend([
            (-447.,1817.,13.3), (-466.,1797.,12.5), (-491.,1762.,10.9), (-512.,1745.,10.1),
            (-535.,1737.,9.5), (-599.,1730.,9.), (-720.,1730.,9.), (-890.,1730.,9.), (-1050.,1730.,9.),
        ].map(|(x, z, height)| RoadPoint::new(vec2(x, z), height)));
        street("Jalan Terminal Nirwana", points, Trees::None);
        let points = [
            (-1050.,1730.,9.), (-1070.,1722.,9.), (-1078.,1702.,9.),
            (-1070.,1682.,9.), (-1050.,1674.,9.), (-940.,1674.,9.),
            (-760.,1674.,9.), (-740.,1682.,9.), (-726.,1704.,9.),
            (-720.,1730.,9.),
        ];
        let points = points.map(|(x, z, height)| RoadPoint::new(vec2(x, z), height));
        street("Jalan Kedatangan Bandara", points.to_vec(), Trees::Palms);
        let terminal = named(self, "Jalan Terminal Nirwana");
        (self.roads[terminal].width, self.roads[terminal].median) = (16.6, 2.4);
    }

    /// The towns of the island, and the temples and toll gates outside them.
    fn settle(&mut self) {
        // Where each is, how far it reaches, how dense it is, how much of it
        // shops, traditional homes, floors, how messy its cables are, how many
        // plots have no house, how much is built behind its streets, and how
        // much traffic there is.
        for (name, seed, x, z, radius, [density, shops, tradition, floors, mess, signs, alleys, traffic]) in [
            ("Denpura", 1, 80.0, 1050.0, 960.0, [0.96, 0.62, 0.42, 4.0, 0.75, 0.5, 1.0, 3.0]),
            // The quarter of the government is tidier than the rest of the capital.
            ("Renaya", 15, 740.0, 800.0, 430.0, [0.95, 0.34, 0.5, 3.0, 0.35, 0.25, 1.0, 3.0]),
            // A block between its streets where rice still grows.
            ("Sawah Renaya", 16, 228.0, 914.0, 46.0, [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
            ("Kutara", 2, -880.0, 1425.0, 330.0, [0.95, 0.72, 0.30, 3.0, 1.0, 0.95, 1.0, 3.4]),
            ("Canggala", 3, -1640.0, 690.0, 340.0, [0.86, 0.55, 0.25, 2.0, 0.85, 0.75, 0.9, 3.4]),
            ("Bukit Sejuk", 4, -2010.0, 0.0, 320.0, [0.78, 0.35, 0.7, 2.0, 0.3, 0.15, 0.9, 1.0]),
            ("Umbara", 5, -640.0, 470.0, 340.0, [0.88, 0.55, 0.92, 2.0, 0.6, 0.45, 0.9, 1.0]),
            ("Macanraja", 6, 1150.0, -2250.0, 420.0, [0.88, 0.5, 0.5, 3.0, 0.55, 0.35, 1.0, 1.0]),
            ("Nusa Tiga", 7, 330.0, 2610.0, 330.0, [0.82, 0.35, 0.4, 3.0, 0.15, 0.2, 0.8, 1.0]),
            ("Ulukarang", 8, -800.0, 2570.0, 300.0, [0.74, 0.35, 0.55, 2.0, 0.4, 0.4, 0.8, 1.0]),
            ("Desa Teluk Sunyi", 9, -1980.0, -1980.0, 330.0, [0.62, 0.15, 0.9, 1.0, 0.25, 0.05, 0.7, 1.0]),
            ("Desa Pesisir", 10, -2690.0, -460.0, 230.0, [0.62, 0.15, 0.85, 1.0, 0.25, 0.05, 0.7, 1.0]),
            ("Desa Lembah", 11, 2010.0, 520.0, 330.0, [0.62, 0.12, 0.95, 1.0, 0.25, 0.05, 0.7, 1.0]),
            ("Desa Kawah", 13, 290.0, -505.0, 170.0, [0.6, 0.2, 0.85, 1.0, 0.25, 0.05, 0.7, 1.0]),
            // One row of cafés and billboards on each side, and rice behind them.
            ("Shortcut Canggala", 14, -1255.0, 900.0, 235.0, [0.8, 0.96, 0.2, 2.0, 1.0, 1.0, 0.0, 3.4]),
            // Keep surrounding town generation away from the airport approach.
            ("Ground for the airport", 12, -330.0, 1870.0, 340.0, [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        ] {
            let id = self.next_id();
            self.towns.push(Town {
                id,
                seed,
                density,
                shops,
                tradition,
                floors,
                mess,
                signs,
                alleys,
                traffic,
                ..Town::new(name, vec2(x, z), radius)
            });
        }

        for (name, x) in [("Bandara Barat", -1040.0), ("Bandara Tengah", -860.0), ("Bandara Timur", -680.0)] {
            let id = self.next_id();
            self.towns.push(Town { id, density: 0.0, ..Town::new(name, vec2(x, 1770.0), 155.0) });
        }
        self.put("Parkir Bandara", Building::new(
            BuildingKind::Parking, vec2(-900.0, 1702.0), 180.0, 12,
        ));
        self.put("Bandar Udara Nirwana", Building::new(
            BuildingKind::Airport, vec2(-925.0, 1890.0), 0.0, 12,
        ));

        // The highway is paid for where it reaches land, near one of its ends,
        // half way between two of its lamps.
        for (name, road, end, metres) in [
            ("Gerbang Tol Benua", "Jalan Tol Nirwana Mandara", 0.0, 44.0),
            ("Gerbang Tol Nusa Tiga", "Jalan Tol Nirwana Mandara", 1.0, -72.0),
            ("Gerbang Tol Wira", "Jalan Tol Wira", 0.0, 44.0),
        ] {
            let road = self.roads.iter().find(|it| it.name == road);
            let course = road.expect("the draft has it").course();
            let (first, apart) = (LAMPS.start + 0.5 * LAMPS.end, LAMPS.end);
            let wanted = course.length * end + metres;
            let at = course.at(first + apart * ((wanted - first) / apart).round());
            let back = (-at.ahead.x).atan2(at.ahead.y).to_degrees();
            let gate = Building::new(BuildingKind::TollGate, at.place, back.rem_euclid(360.0), 1);
            self.put(name, gate);
        }
        // One temple stands above the cliffs, the other one at the crater lake.
        for (name, x, z, facing) in [
            ("Pura Luhur Ulukarang", -1110.0, 2976.0, 39.7),
            ("Pura Tirta Danu", 95.0, -487.0, 174.0),
        ] {
            let temple = Building::new(BuildingKind::Temple, vec2(x, z), facing, 5);
            self.put(name, temple);
        }
        // A night club on the west side of Jalan Laguna, between Jalan Pantai Kutara and the
        // next alley. Its front lies where those of the other houses do.
        let into = vec2(-0.936, -0.352);
        let club = Building::new(BuildingKind::NightClub, vec2(-896.5, 1467.1) + into * (3.8 + PAVEMENT + 0.2 + 22.0), 110.6, 7);
        self.put("La Selva", club);
        self.settle_renon();
        // Garuda Agung on the Bukit: the statue, and the Lotus Pond
        // below it on the same line.
        let (ahead, _) = gwk_line();
        for (name, kind, along, width, depth) in [
            ("Garuda Agung", BuildingKind::Statue, 0.0, 120.0, 140.0),
            ("Lotus Pond", BuildingKind::Quarry, 150.0, 150.0, 160.0),
        ] {
            let building = Building::new(kind, GWK + ahead * along, GWK_FACING, 1);
            self.put(name, Building { width, depth, ..building });
        }
    }

    /// Shapes the ground of Garuda Agung: a hill of limestone with a
    /// flat top, and cut down into it the Lotus Pond, the slot of the stairs up
    /// to the statue, and the passage from the car park below its north face.
    fn grade_gwk(&mut self) {
        // From where to where along the line of the park, measured from the
        // statue's middle towards the front; how far to each side; how high;
        // and over how many metres the ground slopes back to what was there,
        // in front, behind and beside it. The hill only ever raises the ground.
        // The Lotus Pond is 150 m wide; the faces of the cut stand 50 m to
        // both sides of its middle, with slots in them (see quarry.rs of
        // studio-town). Every cut reaches 2 to 4 m behind the hewn faces that
        // line it, so that where a face is hollowed the ground stays out of sight.
        let mut cuts = vec![
            ("Hill of Garuda Agung", Blend::Highest, [-95.0_f32, 178.0], [0.0_f32, 118.0], 44.0_f32, [20.0_f32, 30.0, 44.0]),
            ("Ground of the statue", Blend::Level, [-80.0, 70.0], [0.0, 62.0], 44.0, [1.5, 20.0, 16.0]),
            ("Stairs up to the statue", Blend::Level, [35.0, 70.0], [0.0, 18.5], 26.0, [0.5, 0.5, 0.5]),
            ("Ground of the Lotus Pond", Blend::Level, [66.5, 187.0], [0.0, 53.5], 26.0, [0.5, 0.5, 0.5]),
            ("Gate of the Lotus Pond", Blend::Level, [184.0, 193.0], [0.0, 13.5], 26.0, [0.5, 0.5, 0.5]),
            ("Stairs of the Lotus Pond", Blend::Level, [193.0, 200.0], [0.0, 13.5], 22.0, [0.5, 0.5, 0.5]),
            ("Car park of Garuda Agung", Blend::Level, [200.0, 230.0], [0.0, 64.0], 22.0, [12.0, 0.5, 12.0]),
        ];
        // Each slot lies so far from the front of the Lotus Pond, which is 230 m
        // along the line from the statue.
        for slot in [72.0_f32, 102.0, 132.0] {
            let along = 230.0 - slot;
            cuts.push(("Slot in the hill", Blend::Level, [along - 4.6, along + 4.6], [49.0, 74.5], 26.0, [0.5, 0.5, 0.5]));
        }
        for (name, blend, along, [inner, across], height, soft) in cuts {
            let (ahead, right) = gwk_line();
            let size = self.size;
            let resolution = self.resolution() as usize;
            let step = size / (resolution - 1) as f32;
            let cell = |metres: f32| (((metres + size * 0.5) / step).max(0.0) as usize).min(resolution);
            let middle = GWK + ahead * 0.5 * (along[0] + along[1]);
            let [front, back, sides] = soft;
            let reach = 0.5 * (along[1] - along[0]) + across + front.max(back).max(sides) + 10.0;
            // The hill's edge wanders; what is cut into it is straight.
            let wander = if blend == Blend::Highest { 0.35 } else { 0.0 };
            let mut fill = Raster::new(resolution);
            let area = crate::Area {
                low: [cell(middle.x - reach), cell(middle.y - reach)],
                high: [cell(middle.x + reach), cell(middle.y + reach)],
            };
            fill.edit(area, |x, z, _| {
                let p = vec2(x as f32, z as f32) * step - size * 0.5 - GWK;
                let (a, c) = (p.dot(ahead), p.dot(right).abs());
                let out = if a > along[1] {
                    (a - along[1]) / front
                } else if a < along[0] {
                    (along[0] - a) / back
                } else {
                    0.0
                };
                let beside = ((c - across) / sides).max(0.0) + ((inner - c) / sides).max(0.0);
                let out = vec2(out, beside).length();
                let out = out + wander * (wobble(p / 55.0) - 0.5) * out.min(1.0) * 2.0;
                let t = (1.0 - out).clamp(0.0, 1.0);
                t * t * (3.0 - 2.0 * t)
            });
            let map = Arc::new(fill);
            self.push(Layer {
                blend,
                mask: vec![MaskRule { map: map.clone(), ..MaskRule::new(MaskBy::Painted) }],
                ..named(
                    name,
                    1,
                    LayerKind::Plateau(Plateau { centre: middle, radius: reach + 20.0, height, edge: 0.05, ruggedness: 0.0 }),
                )
            });
            if blend == Blend::Highest {
                // Its top is not level but knobbly, as limestone weathers, so
                // that nobody farms it. Near the cuts it stays as high as the
                // tops of their faces, and what is cut into it stays level.
                let mut knolls = (*map).clone();
                knolls.edit(area, |x, z, weight| {
                    let p = vec2(x as f32, z as f32) * step - size * 0.5 - GWK;
                    let (a, c) = (p.dot(ahead), p.dot(right).abs());
                    let away = vec2((-80.0 - a).max(a - 200.0).max(0.0), (c - 54.0).max(0.0)).length();
                    let t = ((away - 4.0) / 26.0).clamp(0.0, 1.0);
                    weight * t * t * (3.0 - 2.0 * t)
                });
                self.push(Layer {
                    mask: vec![MaskRule { map: Arc::new(knolls), ..MaskRule::new(MaskBy::Painted) }],
                    ..named(
                        "Knolls of the hill",
                        4,
                        LayerKind::Noise(Noise {
                            height: 6.0,
                            size: 70.0,
                            detail: 6.0,
                            roughness: 0.55,
                            warp: 0.5,
                            ..Noise::new(NoiseStyle::Hills)
                        }),
                    )
                });
            }
        }
    }

    /// The old harbour of Macanraja stands on the ground that was dug for it.
    fn settle_harbour(&mut self) {
        self.number_harbour();
        let middle = harbour::world(vec2(0.0, 0.5 * harbour::SIZE.y));
        self.put("Pelabuhan Macanraja", Building::new(BuildingKind::Harbour, middle, 180.0, 3));
    }

    fn number_harbour(&mut self) {
        for index in 0..self.layers.len() {
            if self.layers[index].id == Id::default() {
                self.layers[index].id = self.next_id();
            }
        }
    }

    /// Digs the ground of the harbour of Macanraja out of the bank above the beach: first level,
    /// then as high at every place as its plan says. The roads are built on it, but it gets its
    /// numbers after all of them.
    fn dig_harbour(&mut self) {
        let corners = [vec2(-55.0, 230.0), vec2(55.0, -10.0)].map(harbour::world);
        let layers = self.shaped("the harbour", corners, |at| harbour::ground(harbour::plan(at)));
        self.layers.extend(layers);
    }

    /// Two layers that shape a part of the ground between two places: first level, then as high
    /// as `ground` says, which also tells how far that counts there, from 0 to 1.
    fn shaped(&self, name: &str, corners: [Vec2; 2], ground: impl Fn(Vec2) -> (f32, f32) + Sync) -> [Layer; 2] {
        const LEVEL: f32 = 5.0;
        let side = self.resolution() as usize;
        let step = self.size / (side - 1) as f32;
        let cell = |metres: f32| (((metres + self.size * 0.5) / step).max(0.0) as usize).min(side);
        let (low, high) = (corners[0].min(corners[1]), corners[0].max(corners[1]));
        let area = crate::Area { low: [cell(low.x), cell(low.y)], high: [cell(high.x), cell(high.y)] };
        // Every place once, on several threads: a large plan takes a while to work out.
        let wide = area.high[0] - area.low[0];
        let mut found = vec![(0.0, 0.0); wide * (area.high[1] - area.low[1])];
        let workers = std::thread::available_parallelism().map_or(4, |it| it.get()).min(8);
        let rows = (area.high[1] - area.low[1]).div_ceil(workers).max(1);
        std::thread::scope(|scope| {
            for (part, places) in found.chunks_mut(rows * wide.max(1)).enumerate() {
                let ground = &ground;
                scope.spawn(move || {
                    for (index, it) in places.iter_mut().enumerate() {
                        let (x, z) = (area.low[0] + index % wide, area.low[1] + part * rows + index / wide);
                        *it = ground(vec2(x as f32, z as f32) * step - self.size * 0.5);
                    }
                });
            }
        });
        let at = |x: usize, z: usize| found[(z - area.low[1]) * wide + x - area.low[0]];
        let (mut level, mut cut) = (Raster::new(side), Raster::new(side));
        level.edit(area, |x, z, _| at(x, z).1);
        cut.edit(area, |x, z, _| (at(x, z).0 - LEVEL) * at(x, z).1);
        let (centre, radius) = (0.5 * (low + high), high.distance(low));
        let plateau = LayerKind::Plateau(Plateau { centre, radius, height: LEVEL, edge: 0.05, ruggedness: 0.0 });
        let mask = vec![MaskRule { map: Arc::new(level), ..MaskRule::new(MaskBy::Painted) }];
        [
            Layer { blend: Blend::Level, mask, ..named(&format!("Ground of {name}"), 1, plateau) },
            named(&format!("Cut of {name}"), 1, LayerKind::Sculpt(Sculpt { map: Arc::new(cut) })),
        ]
    }

    /// A street from Jalan Raya Ulukarang over the rice fields to the car park of
    /// Garuda Agung, on a low embankment, with palms on both sides.
    fn gwk_access(&mut self) {
        let (ahead, _) = gwk_line();
        let main = self.roads.iter().find(|it| it.name == "Jalan Raya Ulukarang").expect("the draft has it");
        let course = main.course();
        let (along, _) = course.nearest(vec2(-350.0, 2323.0)).expect("it has a course");
        let from = course.at(along);
        let gate = GWK + ahead * 230.0;
        let points = [
            (from.place, from.height),
            (vec2(-347.0, 2370.0), 15.6),
            (vec2(-341.0, 2420.0), 16.2),
            (vec2(-334.0, 2470.0), 17.2),
            (GWK + ahead * 280.0, 18.8),
            (GWK + ahead * 255.0, 20.3),
            (gate, 22.0),
        ];
        let points = points.map(|(place, height)| RoadPoint::new(place, height));
        let id = self.next_id();
        self.roads.push(Road {
            id,
            name: "Jalan Garuda Agung".into(),
            width: 11.0,
            wear: 0.15,
            lines: Lines::None,
            trees: Some(Trees::Palms),
            pavement: Some(Pavement::Bricks),
            ..Road::new(RoadKind::Street, points.to_vec())
        });
    }

    /// The club Merak at Jalan Raya Canggala, and behind it one level field of rice, which a
    /// bank leads into from its yard. Beyond that the land rises to a row of palms.
    fn settle_merak(&mut self) {
        const FIELD: f32 = 11.35;
        let (sin, cos) = MERAK_FACING.to_radians().sin_cos();
        let into = vec2(-sin, cos);
        let right = vec2(-into.y, into.x);
        let at = |across: f32, inward: f32| MERAK + right * across + into * inward;
        let (club, bank) = (BuildingKind::Merak.size(), BuildingKind::FieldBank.size());
        let middle = at(0.0, 0.5 * club.y);
        self.put("Merak", Building::new(BuildingKind::Merak, middle, MERAK_FACING, 1));
        let middle = at(-3.0, club.y + 0.5 * bank.y);
        self.put("Pematang Merak", Building::new(BuildingKind::FieldBank, middle, MERAK_FACING, 1));
        let id = self.next_id();
        self.towns.push(Town { id, density: 0.0, ..Town::new("Sawah Merak", at(0.0, 96.0), 62.0) });
        let line = (MERAK, into);
        let end = club.y + bank.y + 2.0;
        self.level_ground("Ground of Merak", line, [0.5, club.y], 0.5 * club.x, 11.0, [1.0, 2.0, 2.0]);
        self.level_ground("Field behind Merak", line, [club.y + 1.0, end], 54.0, FIELD, [2.0, 15.0, 14.0]);
    }

    /// Levels a rectangle of ground. It lies on a line from `line.0` along `line.1`, from where
    /// to where `along` says, and reaches `across` to both sides. `soft` is over how many metres
    /// the ground goes back to what was there: before it, beyond it, and beside it.
    fn level_ground(&mut self, name: &str, line: (Vec2, Vec2), along: [f32; 2], across: f32, height: f32, soft: [f32; 3]) {
        let (from, ahead) = line;
        let right = vec2(-ahead.y, ahead.x);
        let resolution = self.resolution() as usize;
        let step = self.size / (resolution - 1) as f32;
        let half = 0.5 * self.size;
        let middle = from + ahead * 0.5 * (along[0] + along[1]);
        let reach = 0.5 * (along[1] - along[0]) + across + soft.into_iter().fold(0.0, f32::max) + 8.0;
        let cell = |metres: f32| (((metres + half) / step).max(0.0) as usize).min(resolution);
        let area = crate::Area {
            low: [cell(middle.x - reach), cell(middle.y - reach)],
            high: [cell(middle.x + reach), cell(middle.y + reach)],
        };
        let mut fill = Raster::new(resolution);
        fill.edit(area, |x, z, _| {
            let p = vec2(x as f32, z as f32) * step - half - from;
            let (a, c) = (p.dot(ahead), p.dot(right).abs());
            let beyond = (along[0] - a).max(0.0) / soft[0] + (a - along[1]).max(0.0) / soft[1];
            let beside = (c - across).max(0.0) / soft[2];
            let t = (1.0 - vec2(beyond, beside).length()).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        });
        self.push(Layer {
            blend: Blend::Level,
            mask: vec![MaskRule { map: Arc::new(fill), ..MaskRule::new(MaskBy::Painted) }],
            ..named(
                name,
                1,
                LayerKind::Plateau(Plateau { centre: middle, radius: reach + 20.0, height, edge: 0.05, ruggedness: 0.0 }),
            )
        });
    }

    /// Who comes out of the terminal finds scooters to rent beside the letters in the car park,
    /// and in front of them the shelter where the drivers of RydeGo stop.
    fn settle_rental(&mut self) {
        self.put("Nyoman Rental", Building::new(BuildingKind::Rental, vec2(-875.0, 1713.6), 180.0, 1));
        self.put("RydeGo Pick-up", Building::new(BuildingKind::PickUp, vec2(-915.0, 1718.2), 180.0, 1));
    }

    /// What the first chapter of the story needs in the old town at the harbour: the warung of
    /// Ibu Komang on the lane to the shore, whose yard ends at the bank above the water, the
    /// cinema at the end of the street that comes from the gate, and a pawnshop close to it.
    fn settle_macanraja(&mut self) {
        // What it is, where the middle of its front lies, which way it looks, and how high the
        // ground below it is, if that has to be levelled.
        for (name, kind, front, facing, ground) in [
            ("Warung Komang", BuildingKind::Komang, vec2(1199.0, -2324.25), 182.87, Some(9.5)),
            ("Bioskop Utara", BuildingKind::Cinema, vec2(1158.6, -2168.8), 358.93, Some(10.08)),
            ("Gadai Jaya", BuildingKind::Pawnshop, vec2(1235.95, -2173.19), 355.5, None),
        ] {
            let size = kind.size();
            let (sin, cos) = f32::to_radians(facing).sin_cos();
            let into = vec2(-sin, cos);
            self.put(name, Building::new(kind, front + into * 0.5 * size.y, facing, 1));
            if let Some(ground) = ground {
                let along = [0.0, size.y - 0.3];
                self.level_ground(&format!("Ground of {name}"), (front, into), along, 0.5 * size.x, ground, [1.5, 3.0, 2.5]);
            }
        }
    }

    /// An old boat ramp below the road along the eastern shore, where it is dark and the sea is deep.
    fn settle_slipway(&mut self) {
        let corners = [vec2(-26.0, -8.0), vec2(26.0, -8.0), vec2(-26.0, 62.0), vec2(26.0, 62.0)].map(slipway::world);
        let (low, high) = (corners.into_iter().fold(Vec2::MAX, Vec2::min), corners.into_iter().fold(Vec2::MIN, Vec2::max));
        for layer in self.shaped("the boat ramp", [low, high], |at| slipway::ground(slipway::plan(at))) {
            self.push(layer);
        }
        let middle = slipway::world(vec2(0.0, 0.5 * slipway::SIZE.y));
        self.put("Boat ramp", Building::new(BuildingKind::Slipway, middle, slipway::FACING, 1));
    }

    /// A flea market on the open land between Kutara and the shortcut, on the inland side of the road to Canggala,
    /// after the one at Jalan Kayu Aya in Seminyak. It lies outside of both towns, so no house had to make room.
    fn settle_flea_market(&mut self) {
        // The middle of its front, as far from the asphalt as the houses along a main road are, the bearing
        // that it faces, and how high its ground is.
        let (front, facing, ground) = (vec2(-1209.38, 1200.46), 239.5, 13.0);
        let size = BuildingKind::FleaMarket.size();
        let (sin, cos) = f32::to_radians(facing).sin_cos();
        let into = vec2(-sin, cos);
        self.put("Pasar Loak Kutara", Building::new(BuildingKind::FleaMarket, front + into * 0.5 * size.y, facing, 1));
        self.level_ground("Ground of Pasar Loak Kutara", (front, into), [0.0, size.y - 0.3], 0.5 * size.x, ground, [1.5, 3.0, 2.5]);
    }

    /// Pura Luhur Ulukarang at the tip of its headland, after Pura Luhur Uluwatu. The headland with its cliffs is laid over
    /// the terrace where a smaller temple has stood before, and the new one takes over its number.
    fn settle_cliff_temple(&mut self) {
        // As far around it as the plan says anything, with the sea at the foot of the cliffs.
        let corners = [vec2(-164.0, -14.0), vec2(166.0, 316.0)].map(cliff_temple::world);
        for layer in self.shaped("the cliff temple", corners, |at| cliff_temple::ground(cliff_temple::plan(at))) {
            self.push(layer);
        }
        // The road that ends there comes up to the level of its car park.
        let road = self.roads.iter_mut().find(|it| it.name == "Jalan Pura Ulukarang").expect("it is one of the island's");
        if let Some(end) = road.points.last_mut() {
            end.height = cliff_temple::ARRIVES;
        }
        let middle = cliff_temple::world(vec2(0.0, 0.5 * cliff_temple::SIZE.y));
        let temple = self.buildings.iter_mut().find(|it| it.name == "Pura Luhur Ulukarang").expect("it was settled");
        let (id, name) = (temple.id, temple.name.clone());
        *temple = Building { id, name, ..Building::new(BuildingKind::CliffTemple, middle, cliff_temple::FACING, 5) };
    }

    /// The park of the capital with its monument, and the offices of the
    /// government around it, laid out like those in Renon.
    fn settle_renon(&mut self) {
        use BuildingKind::{Field, Hall, Monument, Office, Park, Square};
        const NORTH: f32 = 0.0;
        const EAST: f32 = 90.0;
        const SOUTH: f32 = 180.0;
        const WEST: f32 = 270.0;
        // What it is, where its middle lies, which way it looks, how wide its
        // front is, and how deep it is.
        for (seed, (name, kind, x, z, facing, width, depth)) in (1..).zip([
            ("Monumen Genta Agung", Monument, 578.0, 947.0, SOUTH, 132.0, 132.0),
            // Where one arrives from each side.
            ("Pelataran Selatan", Square, 578.0, 1026.5, SOUTH, 44.0, 20.0),
            ("Pelataran Timur", Square, 661.5, 947.0, EAST, 22.0, 29.0),
            ("Pelataran Barat", Square, 494.5, 947.0, WEST, 22.0, 29.0),
            ("Pelataran Utara", Square, 578.0, 875.5, NORTH, 7.0, 9.5),
            ("Taman Perjuangan", Park, 578.0, 977.0, SOUTH, 350.0, 214.0),
            ("Lapangan Renaya", Field, 578.0, 785.0, NORTH, 350.0, 162.0),
            // North of the park sits the governor.
            ("Taman Kantor Gubernur", Park, 578.0, 632.0, SOUTH, 344.0, 118.0),
            ("Kantor Gubernur Nirwana", Office, 578.0, 594.0, SOUTH, 66.0, 36.0),
            ("Sekretariat Daerah", Office, 505.0, 634.0, EAST, 46.0, 30.0),
            ("Bappeda", Office, 651.0, 634.0, WEST, 46.0, 30.0),
            ("Gedung Sabha Utama", Hall, 440.0, 612.0, SOUTH, 38.0, 25.0),
            ("Inspektorat", Office, 716.0, 616.0, SOUTH, 44.0, 38.0),
            ("Tugu Kantor Gubernur", Square, 578.0, 670.0, SOUTH, 17.0, 17.0),
            // Offices look at the park from the other side of its avenues.
            ("Dinas Kebudayaan", Office, 783.5, 606.0, WEST, 48.0, 38.0),
            ("Stasiun Televisi", Office, 784.5, 662.0, WEST, 50.0, 40.0),
            ("Dinas Kehutanan", Office, 782.5, 722.0, WEST, 44.0, 36.0),
            ("Dinas Kesehatan", Office, 782.5, 770.0, WEST, 40.0, 36.0),
            ("Kantor Pos Renaya", Office, 374.0, 908.0, EAST, 42.0, 34.0),
            ("Dinas Pariwisata", Office, 374.0, 954.0, EAST, 44.0, 34.0),
            ("Balai Lingkungan Hidup", Office, 374.0, 1000.0, EAST, 42.0, 34.0),
            ("Rumah Sakit Renaya", Office, 322.0, 1045.0, SOUTH, 52.0, 36.0),
        ]) {
            let building = Building::new(kind, vec2(x, z), facing, seed);
            self.put(name, Building { width, depth, ..building });
        }
    }

    fn put(&mut self, name: &str, building: Building) {
        let id = self.next_id();
        self.buildings.push(Building {
            id,
            name: name.into(),
            ..building
        });
    }

    /// Levels the ground below the towns of the island, but leaves its beaches.
    fn level_towns(&mut self) {
        // A terrace above the cliffs, for a temple.
        self.push(Layer {
            blend: Blend::Level,
            ..named(
                "Ground of the temple",
                1,
                LayerKind::Plateau(Plateau {
                    centre: vec2(-1110.0, 2976.0),
                    radius: 55.0,
                    height: 54.4,
                    edge: 0.45,
                    ruggedness: 0.0,
                }),
            )
        });
        // Where they are, how far they reach, how high, and how level.
        for (name, x, z, radius, height, strength) in [
            ("Denpura", 60.0, 1050.0, 1250.0, 13.0, 0.55),
            ("Kutara", -880.0, 1425.0, 400.0, 8.5, 0.8),
            ("Canggala", -1640.0, 690.0, 400.0, 10.0, 0.8),
            ("Bukit Sejuk", -2010.0, 0.0, 380.0, 17.0, 0.85),
            ("Umbara", -640.0, 470.0, 430.0, 29.0, 0.85),
            ("Macanraja", 1150.0, -2250.0, 470.0, 9.5, 0.7),
            ("Nusa Tiga", 330.0, 2610.0, 390.0, 8.5, 0.8),
            ("Ulukarang", -800.0, 2570.0, 360.0, 26.0, 0.85),
        ] {
            self.push(Layer {
                blend: Blend::Level,
                strength,
                mask: vec![range_rule(MaskBy::Height, 6.0, 120.0, 4.0)],
                ..named(
                    &format!("Ground of {name}"),
                    1,
                    LayerKind::Plateau(Plateau {
                        centre: vec2(x, z),
                        radius,
                        height,
                        edge: 0.45,
                        ruggedness: 0.0,
                    }),
                )
            });
        }
        // The quarter of the government is nearly level, and its park is even.
        for (name, x, z, radius, height, edge, strength) in [
            ("Ground of Renaya", 590.0, 845.0, 500.0, 15.2, 0.45, 0.88),
            ("Ground of the park", 578.0, 892.0, 330.0, 15.25, 0.2, 1.0),
        ] {
            self.push(Layer {
                blend: Blend::Level,
                strength,
                ..named(
                    name,
                    1,
                    LayerKind::Plateau(Plateau {
                        centre: vec2(x, z),
                        radius,
                        height,
                        edge,
                        ruggedness: 0.0,
                    }),
                )
            });
        }
    }

    /// The rivers, waterfalls and roads of the island. `examples/draft_roads.rs`
    /// has planned them.
    fn build_roads(&mut self) {
        #[derive(Deserialize)]
        struct Drafted {
            name: String,
            kind: RoadKind,
            width: f32,
            wear: f32,
            /// East, south, height, and perhaps a 1 for a bridge.
            points: Vec<Vec<f32>>,
        }
        #[derive(Deserialize)]
        struct DraftedRiver {
            name: String,
            widths: [f32; 2],
            depth: f32,
            /// East, south and the height of the water.
            points: Vec<[f32; 3]>,
        }
        #[derive(Deserialize)]
        struct DraftedFall {
            name: String,
            lip: [f32; 2],
            top: f32,
            bearing: f32,
            height: f32,
            width: f32,
            flow: f32,
            turbulence: f32,
        }
        #[derive(Deserialize)]
        struct Works {
            rivers: Vec<DraftedRiver>,
            waterfalls: Vec<DraftedFall>,
            roads: Vec<Drafted>,
        }
        let works: Works =
            serde_json::from_str(include_str!("island_works.json")).expect("the draft is whole");
        for it in works.rivers {
            let points = it.points.iter().map(|&[x, z, height]| RiverPoint {
                place: vec2(x, z),
                height,
            });
            let id = self.next_id();
            self.rivers.push(River {
                id,
                name: it.name,
                widths: it.widths,
                depth: it.depth,
                ..River::new(points.collect())
            });
        }
        for it in works.waterfalls {
            let id = self.next_id();
            self.waterfalls.push(Waterfall {
                id,
                name: it.name,
                height: it.height,
                width: it.width,
                flow: it.flow,
                turbulence: it.turbulence,
                ..Waterfall::new(it.lip.into(), it.top, it.bearing)
            });
        }
        for it in works.roads {
            let points = it.points.iter().map(|numbers| RoadPoint {
                place: vec2(numbers[0], numbers[1]),
                height: numbers[2],
                bridge: numbers.len() > 3,
                tunnel: false,
            });
            let points = points.collect();
            let id = self.next_id();
            self.roads.push(Road {
                id,
                name: it.name,
                width: it.width,
                wear: it.wear,
                ..Road::new(it.kind, points)
            });
        }
        // The looks of the streets that differ from the others.
        for road in &mut self.roads {
            match road.name.as_str() {
                // Dark slabs with ornaments beside a road of paving blocks.
                "Jalan Laguna" => {
                    (road.pavement, road.surface) = (Some(Pavement::Patterned), Surface::Blocks);
                    road.wear = 0.3;
                }
                // Boulevards: the way from the toll road into town, and the
                // avenues of the capital.
                "Jalan Bypass Wira" | "Jalan Raya Kemenangan" | "Jalan Pangeran" | "Jalan Samudra"
                | "Jalan Tol Nusa Tiga" | "Jalan Bandara Wira" | "Jalan Pelabuhan Benua" => {
                    (road.width, road.median) = (16.6, 2.4);
                    road.pavement = Some(Pavement::Bricks);
                }
                "Jalan Jaya Sakti" => {
                    (road.width, road.median) = (16.6, 2.4);
                    (road.pavement, road.lines) = (Some(Pavement::Bricks), Lines::None);
                }
                "Jalan Adiwangsa" | "Jalan Bahari" => road.trees = Some(Trees::Shade),
                // Those in the park are for walkers.
                "Jalan Taman Renaya" | "Jalan Taman Barat" | "Jalan Taman Timur" | "Jalan Monumen Barat"
                | "Jalan Monumen Timur" => {
                    (road.surface, road.lines) = (Surface::Blocks, Lines::None);
                    road.trees = Some(Trees::Columns);
                }
                "Jalan Monumen" | "Jalan Kantor Gubernur" => {
                    (road.surface, road.lines) = (Surface::Blocks, Lines::None);
                    road.trees = Some(Trees::Palms);
                }
                "Lintasan Lari Utara" | "Lintasan Lari Selatan" | "Jalan Lapangan Barat" | "Jalan Lapangan Timur" => {
                    (road.surface, road.lines) = (Surface::Blocks, Lines::None);
                }
                "Jalan Shortcut Canggala" | "Jalan Gajah Putih" | "Jalan Ayam Jago" => {
                    road.pavement = Some(Pavement::Blocks);
                }
                // Main roads inside of towns.
                "Jalan Raya Kutara" | "Jalan Raya Canggala" | "Jalan Raya Umbara" | "Jalan Raya Bukit Sejuk"
                | "Jalan Kutara Selatan" => road.pavement = Some(Pavement::Bricks),
                _ => {}
            }
        }
    }

    /// A tropical coast four kilometres wide: hills behind a long beach, a
    /// headland, and a small island offshore. The jungle of the island grows on it.
    pub fn coast() -> Self {
        let mut scene = Self::new(4096.0);
        scene.sea = Some(0.0);
        scene.cover(true);
        scene.sun = Sun {
            azimuth: 130.0,
            elevation: 30.0,
        };
        scene.clouds = 0.45;
        let coast = Island {
            depth: 45.0,
            ..Default::default()
        };
        scene.push(named(
            "Land",
            12,
            LayerKind::Island(Island {
                centre: vec2(-250.0, -600.0),
                radius: 1250.0,
                stretch: 1.5,
                direction: 80.0,
                height: 40.0,
                ruggedness: 0.5,
                ..coast.clone()
            }),
        ));
        scene.push(Layer {
            blend: Blend::Highest,
            ..named(
                "Headland",
                6,
                LayerKind::Island(Island {
                    centre: vec2(1250.0, 650.0),
                    radius: 520.0,
                    stretch: 1.7,
                    direction: 150.0,
                    height: 55.0,
                    ruggedness: 0.7,
                    ..coast.clone()
                }),
            )
        });
        scene.push(Layer {
            blend: Blend::Highest,
            ..named(
                "Little island",
                9,
                LayerKind::Island(Island {
                    centre: vec2(-1150.0, 1250.0),
                    radius: 260.0,
                    stretch: 1.4,
                    direction: 40.0,
                    height: 35.0,
                    ruggedness: 0.6,
                    ..coast
                }),
            )
        });
        for (name, seed, x, z, radius, height) in [
            // Well inland: the feet of mountains reach far, and would run on
            // under the sea as shallow ridges.
            ("Western hill", 3, -850.0, -800.0, 560.0, 230.0),
            ("Eastern hill", 8, 450.0, -880.0, 620.0, 290.0),
        ] {
            scene.push(named(
                name,
                seed,
                LayerKind::Mountain(Mountain {
                    centre: vec2(x, z),
                    radius,
                    height,
                    steepness: 0.55,
                    ruggedness: 0.8,
                }),
            ));
        }
        scene.push(Layer {
            mask: vec![MaskRule {
                from: 4.0,
                fade: 3.0,
                ..MaskRule::new(MaskBy::Height)
            }],
            ..named(
                "Rolling ground",
                5,
                LayerKind::Noise(Noise {
                    height: 9.0,
                    size: 380.0,
                    detail: 5.0,
                    ..Noise::new(NoiseStyle::Hills)
                }),
            )
        });
        scene.push(named("Rain", 1, LayerKind::Erosion(Erosion::default())));
        scene.plant_jungle();
        scene
    }

    /// What grows on the island: rainforest on the mountains, groves and
    /// meadows in the lowland, palms along the shore.
    fn plant_jungle(&mut self) {
        let rule = range_rule;
        // Plantings with the same seed, size and range share their patches.
        let groves = |from, size| MaskRule {
            size,
            ..rule(MaskBy::Noise, from, 1.0, 0.05)
        };
        let trees = [
            ("canopy_tree", 0.2),
            ("round_tree", 0.42),
            ("slim_tree", 0.38),
        ];
        let below = [
            ("fern", 0.34),
            ("calathea", 0.14),
            ("anthurium", 0.14),
            ("taro", 0.12),
            ("sapling", 0.14),
            ("weed", 0.12),
        ];
        self.plant(Planting {
            density: 260.0,
            smallest: 0.7,
            mask: vec![
                rule(MaskBy::Height, 85.0, 470.0, 60.0),
                rule(MaskBy::Slope, 0.0, 35.0, 5.0),
            ],
            ..mixed("Mountain forest", 4, &trees)
        });
        self.plant(Planting {
            density: 230.0,
            smallest: 0.7,
            mask: vec![
                groves(0.53, 300.0),
                rule(MaskBy::Height, 9.0, 110.0, 4.0),
                rule(MaskBy::Slope, 0.0, 36.0, 5.0),
            ],
            ..mixed("Groves", 5, &trees)
        });
        self.plant(Planting {
            density: 75.0,
            smallest: 0.75,
            largest: 1.15,
            mask: vec![
                groves(0.42, 130.0),
                rule(MaskBy::Height, 2.6, 15.0, 1.5),
                rule(MaskBy::Slope, 0.0, 22.0, 5.0),
            ],
            ..mixed("Palms along the shore", 6, &[("coconut_palm", 1.0)])
        });
        self.plant(Planting {
            density: 110.0,
            smallest: 0.8,
            largest: 1.3,
            mask: vec![
                groves(0.58, 90.0),
                rule(MaskBy::Height, 6.0, 190.0, 5.0),
                rule(MaskBy::Slope, 0.0, 26.0, 5.0),
            ],
            ..mixed("Banana plants", 7, &[("banana", 1.0)])
        });
        self.plant(Planting {
            density: 4200.0,
            smallest: 0.7,
            largest: 1.6,
            mask: vec![
                rule(MaskBy::Height, 80.0, 480.0, 50.0),
                rule(MaskBy::Slope, 0.0, 46.0, 5.0),
            ],
            ..mixed("Undergrowth in the mountains", 8, &below)
        });
        self.plant(Planting {
            density: 3600.0,
            smallest: 0.7,
            largest: 1.6,
            mask: vec![
                groves(0.51, 300.0),
                rule(MaskBy::Height, 7.0, 110.0, 4.0),
                rule(MaskBy::Slope, 0.0, 42.0, 5.0),
            ],
            ..mixed("Undergrowth in the groves", 5, &below)
        });
        self.plant(Planting {
            density: 90_000.0,
            smallest: 0.7,
            largest: 1.4,
            mask: vec![
                rule(MaskBy::Height, 3.4, 420.0, 1.5),
                rule(MaskBy::Slope, 0.0, 40.0, 5.0),
            ],
            ..mixed("Grass", 9, &[("grass", 0.86), ("tall_grass", 0.14)])
        });
        self.plant(Planting {
            density: 14.0,
            smallest: 0.5,
            largest: 2.2,
            sink: 0.2,
            mask: vec![
                rule(MaskBy::Slope, 14.0, 42.0, 6.0),
                rule(MaskBy::Height, 2.0, 900.0, 2.0),
            ],
            ..mixed("Boulders on slopes", 10, &[("mossy_boulder", 1.0)])
        });
        self.plant(Planting {
            density: 40.0,
            smallest: 0.25,
            largest: 1.0,
            mask: vec![rule(MaskBy::Height, 1.0, 900.0, 1.0), rule(MaskBy::Slope, 0.0, 42.0, 6.0)],
            ..mixed("Stones", 11, &[("mossy_rock", 1.0)])
        });
        self.plant(Planting {
            density: 45.0,
            smallest: 0.4,
            largest: 1.7,
            sink: 0.25,
            mask: vec![groves(0.6, 80.0), rule(MaskBy::Height, -1.6, 2.4, 0.5)],
            ..mixed(
                "Rocks on the shore",
                12,
                &[("mossy_boulder", 0.6), ("mossy_rock", 0.4)],
            )
        });
        self.plant(Planting {
            density: 12.0,
            mask: vec![
                rule(MaskBy::Height, 85.0, 450.0, 50.0),
                rule(MaskBy::Slope, 0.0, 28.0, 5.0),
            ],
            ..mixed("Fallen logs", 13, &[("fallen_log", 1.0)])
        });
        // Rice on most of the level land, up to the first houses. Nobody plants
        // any where the airport will be.
        let mut kept_free = Raster::new(self.resolution() as usize);
        let airport = Touch {
            path: &[vec2(-330.0, 1870.0)],
            radius: 360.0,
            softness: 0.15,
        };
        airport.press(&mut kept_free, self.size, |_, weight, old| old.max(weight));
        // Include the terminal loop and grass beyond the paved footprint.
        Touch {
            path: &[vec2(-1410., 1900.), vec2(-1050., 1840.), vec2(-520., 1870.)],
            radius: 310.,
            softness: 0.18,
        }.press(&mut kept_free, self.size, |_, weight, old| old.max(weight));
        // Nor on the hill of limestone that Garuda Agung is cut into.
        let (ahead, _) = gwk_line();
        Touch {
            path: &[GWK - ahead * 80.0, GWK + ahead * 60.0, GWK + ahead * 180.0],
            radius: 175.0,
            softness: 0.2,
        }
        .press(&mut kept_free, self.size, |_, weight, old| old.max(weight));
        // Nor on the dry one with the temple on the cliff.
        Touch {
            path: &[vec2(0.0, -60.0), vec2(0.0, 150.0)].map(cliff_temple::world),
            radius: 240.0,
            softness: 0.2,
        }
        .press(&mut kept_free, self.size, |_, weight, old| old.max(weight));
        self.plant(Planting {
            smallest: 0.85,
            largest: 1.15,
            mask: vec![
                rule(MaskBy::Slope, 0.0, 9.0, 3.0),
                rule(MaskBy::Height, 5.0, 268.0, 1.6),
                MaskRule {
                    size: 380.0,
                    ..rule(MaskBy::Noise, 0.27, 1.0, 0.03)
                },
                MaskRule {
                    invert: true,
                    map: Arc::new(kept_free),
                    ..MaskRule::new(MaskBy::Painted)
                },
            ],
            ..mixed("Rice fields", 15, &[("rice", 1.0)])
        });
        // What has broken off the cliffs below the temple lies at their foot, where the waves have washed it dark.
        let mut foot = Raster::new(self.resolution() as usize);
        Touch {
            path: &[vec2(126.0, 128.0), vec2(56.0, 150.0), vec2(34.0, 214.0), vec2(0.0, 232.0), vec2(-34.0, 200.0), vec2(-60.0, 140.0), vec2(-128.0, 116.0)]
                .map(cliff_temple::world),
            radius: 46.0,
            softness: 0.3,
        }
        .press(&mut foot, self.size, |_, weight, old| old.max(weight));
        self.plant(Planting {
            density: 420.0,
            smallest: 0.45,
            largest: 2.6,
            sink: 0.25,
            mask: vec![rule(MaskBy::Height, -1.0, 3.6, 0.5), groves(0.62, 26.0), MaskRule { map: Arc::new(foot), ..MaskRule::new(MaskBy::Painted) }],
            ..mixed("Broken rock below the temple", 17, &[("boulder", 0.6), ("mossy_boulder", 0.4)])
        });
    }
}

fn some_clouds() -> f32 {
    0.35
}

/// A rule that accepts a range of heights, slopes and so on.
fn range_rule(by: MaskBy, from: f32, to: f32, fade: f32) -> MaskRule {
    MaskRule {
        from,
        to,
        fade,
        ..MaskRule::new(by)
    }
}

/// A planting of several assets with how much there is of each.
fn mixed(name: &str, seed: u32, assets: &[(&str, f32)]) -> Planting {
    let shares = assets.iter().map(|&(asset, share)| Share {
        asset: asset.into(),
        share,
    });
    Planting {
        seed,
        mix: shares.collect(),
        ..Planting::new(assets[0].0, name)
    }
}

/// From 0 to 1 at a steady rate, with gentle quarters at both ends: as the grade
/// of a road that goes from one level to another.
fn eased(t: f32) -> f32 {
    const ENDS: f32 = 0.25;
    let scale = 0.5 / (ENDS * (1.0 - ENDS));
    if t < ENDS {
        t * t * scale
    } else if t > 1.0 - ENDS {
        1.0 - (1.0 - t) * (1.0 - t) * scale
    } else {
        (t - 0.5 * ENDS) / (1.0 - ENDS)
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
    /// Height above the horizon, or below it at night.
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
        for mut scene in [
            Scene::new(1024.0),
            Scene::valley(),
            Scene::island(),
            Scene::coast(),
        ] {
            // Painted maps get files of their own, see project.rs.
            for rule in scene.plantings.iter_mut().flat_map(|it| &mut it.mask) {
                rule.map = Default::default();
            }
            for rule in scene.layers.iter_mut().flat_map(|it| &mut it.mask) {
                rule.map = Default::default();
            }
            for layer in &mut scene.layers {
                if let LayerKind::Sculpt(it) = &mut layer.kind {
                    it.map = Default::default();
                }
            }
            let text = serde_json::to_string_pretty(&scene).unwrap();
            assert_eq!(serde_json::from_str::<Scene>(&text).unwrap(), scene);
        }
        let text = serde_json::to_string(&Scene::valley()).unwrap();
        assert!(text.contains(r#""kind":"mountain","centre":[-320.0,-420.0]"#));
    }

    #[test]
    fn every_road_of_the_island_leads_somewhere() {
        let scene = Scene::island();
        let network = crate::Network::of(&scene);
        assert_eq!(scene.dead_ends(&network), []);
        // From any of them one gets to all the others.
        let mut group: Vec<usize> = (0..network.ways.len()).collect();
        for index in 0..network.ways.len() {
            let way = &network.ways[index];
            let ends = [0.0, way.course.length].map(|along| way.course.at(along));
            let met = ends.iter().filter_map(|it| network.at_level(it.place, it.height, index));
            let met: Vec<usize> = met.filter(|it| it.edge < 1.0).map(|it| it.way).collect();
            for other in met {
                let (from, to) = (group[index], group[other]);
                group.iter_mut().filter(|it| **it == from).for_each(|it| *it = to);
            }
        }
        let roads = network.ways.iter().zip(&group).filter(|(way, _)| !way.river);
        let apart: Vec<_> = roads.filter(|(_, it)| **it != group[0]).map(|(way, _)| scene.road(way.id).unwrap().name.as_str()).collect();
        assert_eq!(apart, [""; 0]);
    }

    #[test]
    fn simpang_tugu_ngurah_rai_is_a_roundabout_above_the_bypass() {
        use crate::structures::TUNNEL_TOP;
        let mut scene = Scene::island();
        crate::command::check_scene(&mut scene).unwrap();
        let oval = Oval::NGURAH_RAI;
        let road = |name: &str| scene.roads.iter().find(|it| it.name == name).unwrap();
        let on_ring = |place: Vec2| (oval.share(place, 0.0) - 1.0).abs() < 0.01;
        // The road to the terminal leaves the ring and ends in front of it.
        let airport = scene.buildings.iter().find(|it| it.kind == BuildingKind::Airport).unwrap();
        let access = road("Jalan Terminal Nirwana");
        assert!(on_ring(access.points[0].place));
        let end = access.points.last().unwrap().place;
        assert!((end.y - (airport.place.y - airport.depth * 0.5)).abs() < 20.0);
        assert!((end.x - airport.place.x).abs() < airport.width * 0.5);
        // The toll road, Jalan Kutara Selatan and the slip roads meet the ring, and
        // the slip roads lead one way.
        assert!(on_ring(road("Jalan Bandara Wira").points[0].place));
        assert!(on_ring(road("Jalan Kutara Selatan").points.last().unwrap().place));
        for (name, onto) in [
            ("Jalur Lambat Utara Timur", true),
            ("Jalur Lambat Utara Barat", false),
            ("Jalur Lambat Selatan Timur", false),
            ("Jalur Lambat Selatan Barat", true),
        ] {
            let slip = road(name);
            let points = &slip.points;
            let end = if onto { points[points.len() - 1] } else { points[0] };
            assert!(slip.one_way && on_ring(end.place), "{name}");
        }
        // Its two halves close the ring.
        let (north, south) = (road("Bundaran Wira Utara"), road("Bundaran Wira Selatan"));
        assert!(north.one_way && south.one_way);
        assert!(north.points[0].place.distance(south.points.last().unwrap().place) < 0.01);
        assert!(south.points[0].place.distance(north.points.last().unwrap().place) < 0.01);
        // Below it the bypass runs in a tunnel, deep enough for its ceiling and
        // roof below the ring.
        let network = crate::Network::of(&scene);
        let id = road("Underpass Simpang Tugu Wira").id;
        let below = network.ways.iter().find(|it| it.id == id).unwrap();
        assert_eq!(below.tunnels.len(), 1);
        let tunnel = below.tunnels[0].clone();
        assert!(tunnel.end - tunnel.start > 120.0);
        let mut crossed = 0;
        for half in [north, south] {
            let course = half.course();
            for metre in 0..course.length as usize {
                let at = course.at(metre as f32);
                let (along, across) = below.course.nearest(at.place).unwrap();
                if across.abs() < below.half + 1.0 && tunnel.contains(&along) {
                    crossed += 1;
                    let deep = at.height - below.course.at(along).height;
                    assert!(deep > TUNNEL_TOP + 0.4, "{deep} at {}", at.place);
                }
            }
        }
        assert!(crossed > 30);
        // The bypass goes on beyond the cut on both sides.
        let parts = scene.roads.iter().filter(|it| it.name == "Jalan Bypass Wira");
        assert_eq!(parts.count(), 2);
    }

    #[test]
    fn the_houses_along_the_roads_stay_as_they_were_dealt() {
        // They are dealt by the numbers of the roads, and what is new comes after all of them.
        let scene = Scene::island();
        assert_eq!(scene.roads[0].id, Id(74));
        let last = scene.roads.iter().map(|it| it.id.0).max().unwrap();
        for name in ["Ground of the harbour", "Cut of the harbour", "Ground of Merak"] {
            assert!(scene.layers.iter().any(|it| it.name == name && it.id.0 > last), "{name}");
        }
        let mut ids: Vec<u32> = scene.layers.iter().map(|it| it.id.0).collect();
        ids.sort_unstable();
        ids.dedup();
        assert!(ids.len() == scene.layers.len() && ids[0] > 0);
    }

    #[test]
    fn a_bank_leads_from_the_yard_of_merak_into_its_field() {
        let scene = Scene::island();
        let only = |kind: BuildingKind| {
            let mut found = scene.buildings.iter().filter(|it| it.kind == kind);
            let it = found.next().unwrap();
            assert!(found.next().is_none(), "{kind:?}");
            it
        };
        let (club, bank) = (only(BuildingKind::Merak), only(BuildingKind::FieldBank));
        let rear = club.place + club.inward() * 0.5 * club.depth;
        let first = bank.place - bank.inward() * 0.5 * bank.depth;
        assert!((first - rear).dot(club.inward()).abs() < 0.1 && first.distance(rear) < 0.5 * club.width);
        assert!(bank.inward().dot(club.inward()) > 0.999 && bank.depth > 60.0);
        // Whoever comes out of the terminal gets over the boulevard to the scooters.
        let network = crate::Network::of(&scene);
        let airport = only(BuildingKind::Airport);
        let door = airport.place - airport.inward() * 0.5 * airport.depth;
        let (way, along) = (0..network.ways.len())
            .filter(|it| network.ways[*it].median > 0.0)
            .filter_map(|it| Some((it, network.ways[it].course.nearest(door)?)))
            .min_by(|a, b| a.1.1.abs().total_cmp(&b.1.1.abs()))
            .map(|(way, (along, _))| (way, along))
            .unwrap();
        assert!(network.islands(way).iter().all(|it| !(it.start - 2.0..it.end + 2.0).contains(&along)), "a hedge is in the way");
        for kind in [BuildingKind::Rental, BuildingKind::PickUp] {
            assert!(only(kind).place.distance(door) < 70.0);
        }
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
