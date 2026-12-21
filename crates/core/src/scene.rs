use std::sync::Arc;

use glam::{Vec3, vec2};
use serde::{Deserialize, Serialize};

use crate::structures::LAMPS;
use crate::{Blend, Building, BuildingKind, Canvas, Canyon, Crater, Erosion, Id, Import, Island, Lake, Layer, LayerKind, Lines, MaskBy, MaskRule, Material, Mountain, Noise, NoiseStyle, Object, Planting, Plateau, Raster, Ridge, River, RiverPoint, Pavement, Road, RoadKind, RoadPoint, Share, Surface, Tile, Touch, Town, Trees, Waterfall};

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
    pub const MAX_LAYERS: usize = 64;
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

    /// An island like Bali in small, eight kilometres across with its waters:
    /// mountains in the north, lowland for towns in the south, a peninsula
    /// behind a narrow neck, and small islands around it. The user drew the
    /// map for it, docs/target-map.png.
    pub fn island() -> Self {
        let mut scene = Self::new(8192.0);
        scene.sea = Some(0.0);
        scene.cover(true);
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
        let id = scene.next_id();
        scene.lakes.push(Lake {
            id,
            name: "Crater lake".into(),
            place: vec2(130.0, -1060.0),
            level: 231.0,
        });
        scene.build_roads();
        scene.settle();
        scene.plant_jungle();
        scene
    }

    /// The towns of the island, and the temples and toll gates outside them.
    /// The narrow neck stays free, because an airport will be there.
    fn settle(&mut self) {
        // Where each is, how far it reaches, how dense it is, how much of it
        // shops, traditional homes, floors, how messy its cables are, how many
        // banners there are, and how much is built behind its streets.
        for (name, seed, x, z, radius, [density, shops, tradition, floors, mess, signs, alleys]) in [
            ("Denpasar", 1, 80.0, 1050.0, 960.0, [0.96, 0.62, 0.42, 4.0, 0.75, 0.5, 1.0]),
            // The quarter of the government is tidier than the rest of the capital.
            ("Renon", 15, 740.0, 800.0, 430.0, [0.95, 0.34, 0.5, 3.0, 0.35, 0.25, 1.0]),
            // A block between its streets where rice still grows.
            ("Sawah Renon", 16, 228.0, 914.0, 46.0, [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]),
            ("Kuta", 2, -880.0, 1425.0, 330.0, [0.95, 0.72, 0.30, 3.0, 1.0, 0.95, 1.0]),
            ("Canggu", 3, -1640.0, 690.0, 340.0, [0.86, 0.55, 0.25, 2.0, 0.85, 0.75, 0.9]),
            ("Bedugul", 4, -2010.0, 0.0, 320.0, [0.78, 0.35, 0.7, 2.0, 0.3, 0.15, 0.9]),
            ("Ubud", 5, -640.0, 470.0, 340.0, [0.88, 0.55, 0.92, 2.0, 0.6, 0.45, 0.9]),
            ("Singaraja", 6, 1150.0, -2250.0, 420.0, [0.88, 0.5, 0.5, 3.0, 0.55, 0.35, 1.0]),
            ("Nusa Dua", 7, 330.0, 2610.0, 330.0, [0.82, 0.35, 0.4, 3.0, 0.15, 0.2, 0.8]),
            ("Uluwatu", 8, -800.0, 2570.0, 300.0, [0.74, 0.35, 0.55, 2.0, 0.4, 0.4, 0.8]),
            ("Desa Pemuteran", 9, -1980.0, -1980.0, 330.0, [0.62, 0.15, 0.9, 1.0, 0.25, 0.05, 0.7]),
            ("Desa Pekutatan", 10, -2690.0, -460.0, 230.0, [0.62, 0.15, 0.85, 1.0, 0.25, 0.05, 0.7]),
            ("Desa Sidemen", 11, 2010.0, 520.0, 330.0, [0.62, 0.12, 0.95, 1.0, 0.25, 0.05, 0.7]),
            ("Desa Songan", 13, 290.0, -505.0, 170.0, [0.6, 0.2, 0.85, 1.0, 0.25, 0.05, 0.7]),
            // One row of cafés and billboards on each side, and rice behind them.
            ("Shortcut Canggu", 14, -1255.0, 900.0, 235.0, [0.8, 0.96, 0.2, 2.0, 1.0, 1.0, 0.0]),
            // Nothing is built here until the airport comes.
            ("Ground for the airport", 12, -330.0, 1870.0, 340.0, [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0]),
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
                ..Town::new(name, vec2(x, z), radius)
            });
        }

        // The highway is paid for where it reaches land, near one of its ends,
        // half way between two of its lamps.
        for (name, road, end, metres) in [
            ("Gerbang Tol Benoa", "Jalan Tol Bali Mandara", 0.0, 44.0),
            ("Gerbang Tol Nusa Dua", "Jalan Tol Bali Mandara", 1.0, -72.0),
            ("Gerbang Tol Ngurah Rai", "Jalan Tol Ngurah Rai", 0.0, 44.0),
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
            ("Pura Luhur Uluwatu", -1110.0, 2976.0, 39.7),
            ("Pura Ulun Danu", 95.0, -487.0, 174.0),
        ] {
            let temple = Building::new(BuildingKind::Temple, vec2(x, z), facing, 5);
            self.put(name, temple);
        }
        self.settle_renon();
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
            ("Monumen Bajra Sandhi", Monument, 578.0, 947.0, SOUTH, 132.0, 132.0),
            // Where one arrives from each side.
            ("Pelataran Selatan", Square, 578.0, 1026.5, SOUTH, 44.0, 20.0),
            ("Pelataran Timur", Square, 661.5, 947.0, EAST, 22.0, 29.0),
            ("Pelataran Barat", Square, 494.5, 947.0, WEST, 22.0, 29.0),
            ("Pelataran Utara", Square, 578.0, 875.5, NORTH, 7.0, 9.5),
            ("Taman Puputan Margarana", Park, 578.0, 977.0, SOUTH, 350.0, 214.0),
            ("Lapangan Renon", Field, 578.0, 785.0, NORTH, 350.0, 162.0),
            // North of the park sits the governor.
            ("Taman Kantor Gubernur", Park, 578.0, 632.0, SOUTH, 344.0, 118.0),
            ("Kantor Gubernur Bali", Office, 578.0, 594.0, SOUTH, 66.0, 36.0),
            ("Sekretariat Daerah", Office, 505.0, 634.0, EAST, 46.0, 30.0),
            ("Bappeda", Office, 651.0, 634.0, WEST, 46.0, 30.0),
            ("Gedung Wiswa Sabha", Hall, 440.0, 612.0, SOUTH, 38.0, 25.0),
            ("Inspektorat", Office, 716.0, 616.0, SOUTH, 44.0, 38.0),
            ("Tugu Kantor Gubernur", Square, 578.0, 670.0, SOUTH, 17.0, 17.0),
            // Offices look at the park from the other side of its avenues.
            ("Dinas Kebudayaan", Office, 783.5, 606.0, WEST, 48.0, 38.0),
            ("Stasiun Televisi", Office, 784.5, 662.0, WEST, 50.0, 40.0),
            ("Dinas Kehutanan", Office, 782.5, 722.0, WEST, 44.0, 36.0),
            ("Dinas Kesehatan", Office, 782.5, 770.0, WEST, 40.0, 36.0),
            ("Kantor Pos Renon", Office, 374.0, 908.0, EAST, 42.0, 34.0),
            ("Dinas Pariwisata", Office, 374.0, 954.0, EAST, 44.0, 34.0),
            ("Balai Lingkungan Hidup", Office, 374.0, 1000.0, EAST, 42.0, 34.0),
            ("Rumah Sakit Renon", Office, 322.0, 1045.0, SOUTH, 52.0, 36.0),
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
            ("Denpasar", 60.0, 1050.0, 1250.0, 13.0, 0.55),
            ("Kuta", -880.0, 1425.0, 400.0, 8.5, 0.8),
            ("Canggu", -1640.0, 690.0, 400.0, 10.0, 0.8),
            ("Bedugul", -2010.0, 0.0, 380.0, 17.0, 0.85),
            ("Ubud", -640.0, 470.0, 430.0, 29.0, 0.85),
            ("Singaraja", 1150.0, -2250.0, 470.0, 9.5, 0.7),
            ("Nusa Dua", 330.0, 2610.0, 390.0, 8.5, 0.8),
            ("Uluwatu", -800.0, 2570.0, 360.0, 26.0, 0.85),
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
            ("Ground of Renon", 590.0, 845.0, 500.0, 15.2, 0.45, 0.88),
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
                "Jalan Legian" => {
                    (road.pavement, road.surface) = (Some(Pavement::Patterned), Surface::Blocks);
                    road.wear = 0.3;
                }
                // Boulevards: the way from the toll road into town, and the
                // avenues of the capital.
                "Jalan Bypass Ngurah Rai" | "Jalan Raya Puputan" | "Jalan Teuku Umar" | "Jalan Diponegoro"
                | "Jalan Tol Nusa Dua" | "Jalan Bandara Ngurah Rai" | "Jalan Pelabuhan Benoa" => {
                    (road.width, road.median) = (16.6, 2.4);
                    road.pavement = Some(Pavement::Bricks);
                }
                "Jalan Basuki Rahmat" => {
                    (road.width, road.median) = (16.6, 2.4);
                    (road.pavement, road.lines) = (Some(Pavement::Bricks), Lines::None);
                }
                "Jalan Kusuma Atmaja" | "Jalan Juanda" => road.trees = Some(Trees::Shade),
                // Those in the park are for walkers.
                "Jalan Taman Renon" | "Jalan Taman Barat" | "Jalan Taman Timur" | "Jalan Monumen Barat"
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
                "Jalan Shortcut Canggu" | "Jalan Gajah Mada" | "Jalan Hayam Wuruk" => {
                    road.pavement = Some(Pavement::Blocks);
                }
                // Main roads inside of towns.
                "Jalan Raya Kuta" | "Jalan Raya Canggu" | "Jalan Raya Ubud" | "Jalan Raya Bedugul"
                | "Jalan Kuta Selatan" => road.pavement = Some(Pavement::Bricks),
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
                rule(MaskBy::Slope, 0.0, 41.0, 5.0),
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
                rule(MaskBy::Slope, 14.0, 62.0, 8.0),
                rule(MaskBy::Height, 2.0, 900.0, 2.0),
            ],
            ..mixed("Boulders on slopes", 10, &[("mossy_boulder", 1.0)])
        });
        self.plant(Planting {
            density: 40.0,
            smallest: 0.25,
            largest: 1.0,
            mask: vec![rule(MaskBy::Height, 1.0, 900.0, 1.0)],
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
