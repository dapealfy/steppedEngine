use std::collections::HashSet;
use std::fmt;
use std::ops::RangeInclusive;
use std::sync::Arc;

use crate::{
    Building, Canvas, Id, Import, Lake, Layer, LayerKind, MaskBy, MaskRule, Material, Object,
    Planting, Raster, River, Road, Scene, Setting, Sun, Tile, Town, Waterfall,
};

/// One change to a scene. Buttons, brush strokes and AI requests all become commands.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    SetSun(Sun),
    /// Sets the height of the sea, or takes it away.
    SetSea(Option<f32>),
    /// How much of the sky clouds cover, from 0 to 1.
    SetClouds(f32),
    /// Inserts a layer, counting positions from the bottom. Without a position
    /// it goes on top. The scene chooses the ID.
    AddLayer {
        layer: Layer,
        position: Option<usize>,
    },
    /// Replaces the layer that has the same ID.
    SetLayer(Layer),
    /// Replaces what is painted on a layer or a planting.
    Paint {
        id: Id,
        on: Canvas,
        map: Arc<Raster>,
    },
    /// Moves a layer to a position, counted from the bottom.
    MoveLayer {
        id: Id,
        position: usize,
    },
    RemoveLayer(Id),
    /// Puts water into a hollow. The scene chooses the ID.
    AddLake(Lake),
    /// Replaces the lake that has the same ID.
    SetLake(Lake),
    RemoveLake(Id),
    /// Builds a road, and lets the ground come to meet it. The scene chooses the ID.
    AddRoad(Road),
    /// Replaces the road that has the same ID.
    SetRoad(Road),
    RemoveRoad(Id),
    /// Lets a river carve its bed. The scene chooses the ID.
    AddRiver(River),
    SetRiver(River),
    RemoveRiver(Id),
    /// Cuts a cliff with a pool at its foot, and lets water fall. The scene chooses the ID.
    AddWaterfall(Waterfall),
    SetWaterfall(Waterfall),
    RemoveWaterfall(Id),
    /// Builds houses along the streets around a place. The scene chooses the ID.
    AddTown(Town),
    /// Replaces the town that has the same ID.
    SetTown(Town),
    RemoveTown(Id),
    /// Places a single building. The scene chooses the ID.
    AddBuilding(Building),
    /// Replaces the building that has the same ID.
    SetBuilding(Building),
    RemoveBuilding(Id),
    /// Lets something grow by rules. The scene chooses the ID.
    AddPlanting(Planting),
    /// Replaces the planting that has the same ID.
    SetPlanting(Planting),
    RemovePlanting(Id),
    /// Places something by hand. The scene chooses the ID.
    AddObject(Object),
    /// Replaces the object that has the same ID.
    SetObject(Object),
    RemoveObject(Id),
    /// Brings a prepared model into the project. The scene chooses the ID.
    AddImport(Import),
    /// Takes a model out of the project, unless something still uses it.
    RemoveImport(Id),
    /// Replaces what covers the ground, from the bottom up. Materials whose ID
    /// is not one of the scene's are new; those that come without paint keep
    /// what was painted on them.
    SetMaterials(Vec<Material>),
    SetMaterial(Material),
}

/// What a command did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    /// Whatever was added or changed.
    pub id: Option<Id>,
}

impl Command {
    /// What undoing it would take back.
    pub fn name(&self) -> &'static str {
        match self {
            Self::SetSun(_) => "Move the sun",
            Self::SetSea(_) => "Change the sea",
            Self::SetClouds(_) => "Change the clouds",
            Self::AddLayer { layer, .. } => match layer.kind {
                // It comes with its first stroke.
                LayerKind::Sculpt(_) => "Sculpt",
                _ => "Add a layer",
            },
            Self::SetLayer(_) => "Change a layer",
            Self::Paint { on, .. } => match on {
                Canvas::Ground => "Sculpt",
                Canvas::Mask => "Paint",
            },
            Self::SetMaterials(_) => "Change the materials",
            Self::SetMaterial(_) => "Change a material",
            Self::MoveLayer { .. } => "Reorder layers",
            Self::RemoveLayer(_) => "Delete a layer",
            Self::AddLake(_) => "Add a lake",
            Self::SetLake(_) => "Change a lake",
            Self::RemoveLake(_) => "Delete a lake",
            Self::AddRoad(_) => "Build a road",
            Self::SetRoad(_) => "Change a road",
            Self::RemoveRoad(_) => "Delete a road",
            Self::AddRiver(_) => "Add a river",
            Self::SetRiver(_) => "Change a river",
            Self::RemoveRiver(_) => "Delete a river",
            Self::AddWaterfall(_) => "Add a waterfall",
            Self::SetWaterfall(_) => "Change a waterfall",
            Self::RemoveWaterfall(_) => "Delete a waterfall",
            Self::AddTown(_) => "Build a town",
            Self::SetTown(_) => "Change a town",
            Self::RemoveTown(_) => "Delete a town",
            Self::AddBuilding(_) => "Place a building",
            Self::SetBuilding(_) => "Change a building",
            Self::RemoveBuilding(_) => "Delete a building",
            Self::AddPlanting(_) => "Add plants or rocks",
            Self::SetPlanting(_) => "Change plants or rocks",
            Self::RemovePlanting(_) => "Delete plants or rocks",
            Self::AddObject(_) => "Place an object",
            Self::SetObject(_) => "Change an object",
            Self::RemoveObject(_) => "Delete an object",
            Self::AddImport(_) => "Import a model",
            Self::RemoveImport(_) => "Remove a model",
        }
    }

    /// Whether it changes the same thing as an earlier command, the way a slider
    /// does while it is dragged.
    pub fn continues(&self, earlier: &Self) -> bool {
        match (self, earlier) {
            (Self::SetSun(_), Self::SetSun(_))
            | (Self::SetSea(_), Self::SetSea(_))
            | (Self::SetClouds(_), Self::SetClouds(_)) => true,
            (Self::SetLayer(a), Self::SetLayer(b)) => a.id == b.id,
            (Self::SetLake(a), Self::SetLake(b)) => a.id == b.id,
            (Self::SetRoad(a), Self::SetRoad(b)) => a.id == b.id,
            (Self::SetRiver(a), Self::SetRiver(b)) => a.id == b.id,
            (Self::SetWaterfall(a), Self::SetWaterfall(b)) => a.id == b.id,
            (Self::SetTown(a), Self::SetTown(b)) => a.id == b.id,
            (Self::SetBuilding(a), Self::SetBuilding(b)) => a.id == b.id,
            (Self::SetPlanting(a), Self::SetPlanting(b)) => a.id == b.id,
            (Self::SetObject(a), Self::SetObject(b)) => a.id == b.id,
            _ => false,
        }
    }

    fn run(self, scene: &mut Scene) -> Result<Outcome, CommandError> {
        let resolution = scene.resolution() as usize;
        let id = match self {
            Self::SetSun(sun) => {
                check("sun azimuth", sun.azimuth, 0.0..=360.0)?;
                check("sun elevation", sun.elevation, -90.0..=90.0)?;
                scene.sun = sun;
                None
            }
            Self::SetClouds(share) => {
                check("clouds", share, 0.0..=1.0)?;
                scene.clouds = share;
                None
            }
            Self::SetSea(height) => {
                if let Some(height) = height {
                    check("sea level", height, -500.0..=3000.0)?;
                }
                scene.sea = height;
                None
            }
            Self::AddLayer {
                mut layer,
                position,
            } => {
                check_layer(&mut layer, resolution)?;
                if scene.layers.len() >= Scene::MAX_LAYERS {
                    return Err(CommandError::TooManyLayers);
                }
                layer.id = scene.next_id();
                let top = scene.layers.len();
                let id = layer.id;
                scene.layers.insert(position.unwrap_or(top).min(top), layer);
                Some(id)
            }
            Self::SetLayer(mut layer) => {
                check_layer(&mut layer, resolution)?;
                let index = find(scene, layer.id)?;
                let id = layer.id;
                scene.layers[index] = layer;
                Some(id)
            }
            Self::Paint { id, on, map } if scene.material(id).is_some() => {
                if on != Canvas::Mask {
                    return Err(CommandError::NoCanvas(id, on));
                }
                let index = find_material(scene, id)?;
                let material = &mut scene.materials[index];
                material.paint = map;
                check_material(material, resolution)?;
                Some(id)
            }
            Self::SetMaterials(materials) => {
                if materials.len() > Scene::MAX_MATERIALS {
                    return Err(CommandError::TooMany("materials", Scene::MAX_MATERIALS));
                }
                let mut seen = HashSet::new();
                let mut kept = Vec::with_capacity(materials.len());
                for mut material in materials {
                    match scene.material(material.id) {
                        Some(old) if seen.insert(material.id) => {
                            if material.paint.side() == 0 {
                                material.paint = old.paint.clone();
                            }
                        }
                        _ => material.id = scene.next_id(),
                    }
                    check_material(&mut material, resolution)?;
                    kept.push(material);
                }
                scene.materials = kept;
                None
            }
            Self::SetMaterial(mut material) => {
                let index = find_material(scene, material.id)?;
                if material.paint.side() == 0 {
                    material.paint = scene.materials[index].paint.clone();
                }
                check_material(&mut material, resolution)?;
                let id = material.id;
                scene.materials[index] = material;
                Some(id)
            }
            Self::Paint { id, on, map } if scene.planting(id).is_some() => {
                let index = find_planting(scene, id)?;
                let planting = &mut scene.plantings[index];
                let canvas = planting.map_mut().filter(|_| on == Canvas::Mask);
                *canvas.ok_or(CommandError::NoCanvas(id, on))? = map;
                check_rules(&planting.name, &mut planting.mask, &MaskBy::FOR_PLANTS, resolution)?;
                Some(id)
            }
            Self::Paint { id, on, map } => {
                let index = find(scene, id)?;
                let layer = &mut scene.layers[index];
                let canvas = layer.map_mut(on).ok_or(CommandError::NoCanvas(id, on))?;
                *canvas = map;
                check_layer(layer, resolution)?;
                Some(id)
            }
            Self::MoveLayer { id, position } => {
                let layer = scene.layers.remove(find(scene, id)?);
                scene.layers.insert(position.min(scene.layers.len()), layer);
                Some(id)
            }
            Self::RemoveLayer(id) => {
                scene.layers.remove(find(scene, id)?);
                None
            }
            Self::AddLake(mut lake) => {
                check_lake(&lake)?;
                if scene.lakes.len() >= Scene::MAX_LAKES {
                    return Err(CommandError::TooManyLakes);
                }
                lake.id = scene.next_id();
                let id = lake.id;
                scene.lakes.push(lake);
                Some(id)
            }
            Self::SetLake(lake) => {
                check_lake(&lake)?;
                let index = find_lake(scene, lake.id)?;
                let id = lake.id;
                scene.lakes[index] = lake;
                Some(id)
            }
            Self::RemoveLake(id) => {
                scene.lakes.remove(find_lake(scene, id)?);
                None
            }
            Self::AddRoad(mut road) => {
                check_road(&mut road)?;
                if scene.roads.len() >= Scene::MAX_ROADS {
                    return Err(CommandError::TooMany("roads", Scene::MAX_ROADS));
                }
                road.id = scene.next_id();
                let id = road.id;
                scene.roads.push(road);
                Some(id)
            }
            Self::SetRoad(mut road) => {
                check_road(&mut road)?;
                let index = find_road(scene, road.id)?;
                let id = road.id;
                scene.roads[index] = road;
                Some(id)
            }
            Self::RemoveRoad(id) => {
                scene.roads.remove(find_road(scene, id)?);
                None
            }
            Self::AddRiver(mut river) => {
                check_river(&mut river)?;
                if scene.rivers.len() >= Scene::MAX_RIVERS {
                    return Err(CommandError::TooMany("rivers", Scene::MAX_RIVERS));
                }
                river.id = scene.next_id();
                let id = river.id;
                scene.rivers.push(river);
                Some(id)
            }
            Self::SetRiver(mut river) => {
                check_river(&mut river)?;
                let index = find_river(scene, river.id)?;
                let id = river.id;
                scene.rivers[index] = river;
                Some(id)
            }
            Self::RemoveRiver(id) => {
                scene.rivers.remove(find_river(scene, id)?);
                None
            }
            Self::AddWaterfall(mut fall) => {
                check_waterfall(&mut fall)?;
                if scene.waterfalls.len() >= Scene::MAX_WATERFALLS {
                    return Err(CommandError::TooMany("waterfalls", Scene::MAX_WATERFALLS));
                }
                fall.id = scene.next_id();
                let id = fall.id;
                scene.waterfalls.push(fall);
                Some(id)
            }
            Self::SetWaterfall(mut fall) => {
                check_waterfall(&mut fall)?;
                let index = find_waterfall(scene, fall.id)?;
                let id = fall.id;
                scene.waterfalls[index] = fall;
                Some(id)
            }
            Self::RemoveWaterfall(id) => {
                scene.waterfalls.remove(find_waterfall(scene, id)?);
                None
            }
            Self::AddTown(mut town) => {
                check_town(&mut town)?;
                if scene.towns.len() >= Scene::MAX_TOWNS {
                    return Err(CommandError::TooMany("towns", Scene::MAX_TOWNS));
                }
                town.id = scene.next_id();
                let id = town.id;
                scene.towns.push(town);
                Some(id)
            }
            Self::SetTown(mut town) => {
                check_town(&mut town)?;
                let index = find_town(scene, town.id)?;
                let id = town.id;
                scene.towns[index] = town;
                Some(id)
            }
            Self::RemoveTown(id) => {
                scene.towns.remove(find_town(scene, id)?);
                None
            }
            Self::AddBuilding(mut building) => {
                check_building(&mut building)?;
                if scene.buildings.len() >= Scene::MAX_BUILDINGS {
                    return Err(CommandError::TooMany("buildings", Scene::MAX_BUILDINGS));
                }
                building.id = scene.next_id();
                let id = building.id;
                scene.buildings.push(building);
                Some(id)
            }
            Self::SetBuilding(mut building) => {
                check_building(&mut building)?;
                let index = find_building(scene, building.id)?;
                let id = building.id;
                scene.buildings[index] = building;
                Some(id)
            }
            Self::RemoveBuilding(id) => {
                scene.buildings.remove(find_building(scene, id)?);
                None
            }
            Self::AddPlanting(mut planting) => {
                check_planting(&mut planting, scene, resolution)?;
                if scene.plantings.len() >= Scene::MAX_PLANTINGS {
                    return Err(CommandError::TooMany("plantings", Scene::MAX_PLANTINGS));
                }
                planting.id = scene.next_id();
                let id = planting.id;
                scene.plantings.push(planting);
                Some(id)
            }
            Self::SetPlanting(mut planting) => {
                check_planting(&mut planting, scene, resolution)?;
                let index = find_planting(scene, planting.id)?;
                let id = planting.id;
                scene.plantings[index] = planting;
                Some(id)
            }
            Self::RemovePlanting(id) => {
                scene.plantings.remove(find_planting(scene, id)?);
                None
            }
            Self::AddObject(mut object) => {
                check_object(&object, scene)?;
                if scene.objects.len() >= Scene::MAX_OBJECTS {
                    return Err(CommandError::TooMany("objects", Scene::MAX_OBJECTS));
                }
                object.id = scene.next_id();
                let id = object.id;
                scene.objects.push(object);
                Some(id)
            }
            Self::SetObject(object) => {
                check_object(&object, scene)?;
                let index = find_object(scene, object.id)?;
                let id = object.id;
                scene.objects[index] = object;
                Some(id)
            }
            Self::RemoveObject(id) => {
                scene.objects.remove(find_object(scene, id)?);
                None
            }
            Self::AddImport(mut import) => {
                if scene.imports.len() >= Scene::MAX_IMPORTS {
                    return Err(CommandError::TooMany("imported models", Scene::MAX_IMPORTS));
                }
                if scene.has_asset(&import.key) {
                    return Err(CommandError::KeyTaken(import.key));
                }
                import.id = scene.next_id();
                let id = import.id;
                scene.imports.push(import);
                Some(id)
            }
            Self::RemoveImport(id) => {
                let mut imports = scene.imports.iter();
                let index = imports.position(|it| it.id == id);
                let index = index.ok_or(CommandError::NoSuch("model", id))?;
                let key = &scene.imports[index].key;
                let planted = scene.plantings.iter().flat_map(|it| &it.mix);
                if planted.map(|it| &it.asset).any(|asset| asset == key)
                    || scene.objects.iter().any(|it| it.asset == *key)
                {
                    return Err(CommandError::InUse(scene.imports[index].name.clone()));
                }
                scene.imports.remove(index);
                None
            }
        };
        if scene.tiles().count() > Scene::MAX_TILES {
            return Err(CommandError::TooMuchPaint);
        }
        check_lengths(scene)?;
        Ok(Outcome { id })
    }
}

/// Why a command was refused. The scene is unchanged.
#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    OutOfRange {
        what: String,
        value: f32,
        limits: RangeInclusive<f32>,
    },
    NoSuchLayer(Id),
    NoSuchLake(Id),
    TooManyLayers,
    TooManyLakes,
    TooManyRules {
        layer: String,
    },
    /// The layer has nothing of this kind to paint on.
    NoCanvas(Id, Canvas),
    /// A painted map was made for a world of another size.
    WrongMap {
        layer: String,
    },
    TooMuchPaint,
    /// There is nothing of this kind with this ID.
    NoSuch(&'static str, Id),
    /// A scene holds only so many of them.
    TooMany(&'static str, usize),
    /// No asset has this key.
    NoSuchAsset(String),
    /// A planting needs from one to [`Planting::MAX_MIX`] assets.
    WrongMix(String),
    /// A road needs from 2 to [`Road::MAX_POINTS`] points.
    WrongPoints(String),
    /// All roads together are longer than [`Scene::MAX_ROAD_LENGTH`].
    TooMuchRoad,
    KeyTaken(String),
    /// The model can't go while something uses it.
    InUse(String),
    /// A world must have one of [`Scene::SIZES`].
    WrongSize(f32),
    SameId(Id),
    /// A rule that can't be used there.
    WrongRule {
        owner: String,
        by: MaskBy,
    },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange {
                what,
                value,
                limits,
            } => write!(
                f,
                "{what} is {value}, but must be from {} to {}",
                limits.start(),
                limits.end()
            ),
            Self::NoSuchLayer(Id(id)) => write!(f, "there is no layer {id}"),
            Self::WrongRule { owner, by } => match by {
                MaskBy::Trees => write!(f, "{owner}: only materials can follow trees"),
                MaskBy::Painted => write!(f, "{owner}: materials are painted without a rule"),
                _ => write!(
                    f,
                    "{owner}: a terrain layer can't follow {}, which is only known once the terrain is finished",
                    by.label().to_lowercase()
                ),
            },
            Self::NoSuchLake(Id(id)) => write!(f, "there is no lake {id}"),
            Self::TooManyLayers => write!(f, "a scene holds {} layers", Scene::MAX_LAYERS),
            Self::TooManyLakes => write!(f, "a scene holds {} lakes", Scene::MAX_LAKES),
            Self::TooManyRules { layer } => {
                write!(
                    f,
                    "{layer}: a mask holds {} rules, and only one painted rule",
                    Layer::MAX_RULES
                )
            }
            Self::NoCanvas(Id(id), Canvas::Ground) => {
                write!(f, "layer {id} is not a sculpting layer")
            }
            Self::NoCanvas(Id(id), Canvas::Mask) => {
                write!(f, "the mask of layer {id} has no painted rule")
            }
            Self::WrongMap { layer } => {
                write!(f, "{layer}: painted for a world of another size")
            }
            Self::TooMuchPaint => write!(f, "there is no room left for more painted ground"),
            Self::NoSuch(what, Id(id)) => write!(f, "there is no {what} {id}"),
            Self::TooMany(what, count) => write!(f, "a scene holds {count} {what}"),
            Self::NoSuchAsset(key) => write!(f, "there is no asset called {key}"),
            Self::WrongMix(name) => {
                let most = Planting::MAX_MIX;
                write!(
                    f,
                    "{name}: it needs from 1 to {most} assets, and not all of them may have a share of 0"
                )
            }
            Self::WrongPoints(name) => {
                let most = Road::MAX_POINTS;
                write!(f, "{name}: a road needs from 2 to {most} points")
            }
            Self::TooMuchRoad => {
                let most = Scene::MAX_ROAD_LENGTH / 1000.0;
                write!(f, "a scene holds {most} km of roads")
            }
            Self::KeyTaken(key) => write!(f, "there already is an asset called {key}"),
            Self::InUse(name) => write!(
                f,
                "{name} is still used. Delete its plantings and objects first"
            ),
            Self::WrongSize(size) => write!(
                f,
                "a world can't be {size} metres wide, only one of {:?}",
                Scene::SIZES
            ),
            Self::SameId(Id(id)) => write!(f, "two things have the ID {id}"),
        }
    }
}

impl std::error::Error for CommandError {}

fn find(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    scene
        .layers
        .iter()
        .position(|layer| layer.id == id)
        .ok_or(CommandError::NoSuchLayer(id))
}

/// Checks everything in a scene that comes from outside, like [`Document::apply`]
/// checks every change.
pub(crate) fn check_scene(scene: &mut Scene) -> Result<(), CommandError> {
    if !Scene::SIZES.contains(&scene.size) {
        return Err(CommandError::WrongSize(scene.size));
    }
    Command::SetSun(scene.sun).run(scene)?;
    Command::SetSea(scene.sea).run(scene)?;
    Command::SetClouds(scene.clouds).run(scene)?;
    if scene.layers.len() > Scene::MAX_LAYERS {
        return Err(CommandError::TooManyLayers);
    }
    if scene.lakes.len() > Scene::MAX_LAKES {
        return Err(CommandError::TooManyLakes);
    }
    let resolution = scene.resolution() as usize;
    for layer in &mut scene.layers {
        check_layer(layer, resolution)?;
    }
    scene.lakes.iter().try_for_each(check_lake)?;
    for (what, count, most) in [
        ("roads", scene.roads.len(), Scene::MAX_ROADS),
        ("rivers", scene.rivers.len(), Scene::MAX_RIVERS),
        ("waterfalls", scene.waterfalls.len(), Scene::MAX_WATERFALLS),
        ("towns", scene.towns.len(), Scene::MAX_TOWNS),
        ("buildings", scene.buildings.len(), Scene::MAX_BUILDINGS),
        ("plantings", scene.plantings.len(), Scene::MAX_PLANTINGS),
        ("objects", scene.objects.len(), Scene::MAX_OBJECTS),
        ("imported models", scene.imports.len(), Scene::MAX_IMPORTS),
    ] {
        if count > most {
            return Err(CommandError::TooMany(what, most));
        }
    }
    scene.roads.iter_mut().try_for_each(check_road)?;
    scene.rivers.iter_mut().try_for_each(check_river)?;
    scene.waterfalls.iter_mut().try_for_each(check_waterfall)?;
    scene.towns.iter_mut().try_for_each(check_town)?;
    scene.buildings.iter_mut().try_for_each(check_building)?;
    check_lengths(scene)?;
    let mut keys = HashSet::new();
    for key in scene.imports.iter().map(|import| &import.key) {
        if crate::find_built_in(key).is_some() || !keys.insert(key) {
            return Err(CommandError::KeyTaken(key.clone()));
        }
    }
    let mut plantings = std::mem::take(&mut scene.plantings);
    for planting in &mut plantings {
        check_planting(planting, scene, resolution)?;
    }
    scene.plantings = plantings;
    if scene.materials.len() > Scene::MAX_MATERIALS {
        return Err(CommandError::TooMany("materials", Scene::MAX_MATERIALS));
    }
    for material in &mut scene.materials {
        check_material(material, resolution)?;
    }
    for object in &scene.objects {
        check_object(object, scene)?;
    }
    let mut seen = HashSet::new();
    let ids: Vec<Id> = (scene.layers.iter().map(|it| it.id))
        .chain(scene.lakes.iter().map(|it| it.id))
        .chain(scene.roads.iter().map(|it| it.id))
        .chain(scene.rivers.iter().map(|it| it.id))
        .chain(scene.waterfalls.iter().map(|it| it.id))
        .chain(scene.towns.iter().map(|it| it.id))
        .chain(scene.buildings.iter().map(|it| it.id))
        .chain(scene.plantings.iter().map(|it| it.id))
        .chain(scene.materials.iter().map(|it| it.id))
        .chain(scene.objects.iter().map(|it| it.id))
        .chain(scene.imports.iter().map(|it| it.id))
        .collect();
    for id in ids {
        if !seen.insert(id) {
            return Err(CommandError::SameId(id));
        }
        scene.last_id = scene.last_id.max(id.0);
    }
    Ok(())
}

fn find_lake(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut lakes = scene.lakes.iter();
    let found = lakes.position(|lake| lake.id == id);
    found.ok_or(CommandError::NoSuchLake(id))
}

fn find_road(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut roads = scene.roads.iter();
    let found = roads.position(|road| road.id == id);
    found.ok_or(CommandError::NoSuch("road", id))
}

fn check_road(road: &mut Road) -> Result<(), CommandError> {
    let name = road.name.clone();
    if !(2..=Road::MAX_POINTS).contains(&road.points.len()) {
        return Err(CommandError::WrongPoints(name));
    }
    for point in &road.points {
        for at in point.place.to_array() {
            check(format!("{name}: place"), at, -Scene::REACH..=Scene::REACH)?;
        }
        check(format!("{name}: height"), point.height, Road::HEIGHTS)?;
    }
    for setting in road.settings() {
        check_setting(&name, setting)?;
    }
    Ok(())
}

fn find_river(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut rivers = scene.rivers.iter();
    let found = rivers.position(|river| river.id == id);
    found.ok_or(CommandError::NoSuch("river", id))
}

fn find_waterfall(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut falls = scene.waterfalls.iter();
    let found = falls.position(|fall| fall.id == id);
    found.ok_or(CommandError::NoSuch("waterfall", id))
}

fn check_river(river: &mut River) -> Result<(), CommandError> {
    let name = river.name.clone();
    if !(2..=River::MAX_POINTS).contains(&river.points.len()) {
        return Err(CommandError::WrongPoints(name));
    }
    for point in &river.points {
        for at in point.place.to_array() {
            check(format!("{name}: place"), at, -Scene::REACH..=Scene::REACH)?;
        }
        check(format!("{name}: height"), point.height, Road::HEIGHTS)?;
    }
    for setting in river.settings() {
        check_setting(&name, setting)?;
    }
    Ok(())
}

fn check_waterfall(fall: &mut Waterfall) -> Result<(), CommandError> {
    let name = fall.name.clone();
    for at in fall.lip.to_array() {
        check(format!("{name}: place"), at, -Scene::REACH..=Scene::REACH)?;
    }
    check(format!("{name}: top"), fall.top, Road::HEIGHTS)?;
    for setting in fall.settings() {
        check_setting(&name, setting)?;
    }
    Ok(())
}

fn find_town(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut towns = scene.towns.iter();
    let found = towns.position(|town| town.id == id);
    found.ok_or(CommandError::NoSuch("town", id))
}

fn find_building(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut buildings = scene.buildings.iter();
    let found = buildings.position(|building| building.id == id);
    found.ok_or(CommandError::NoSuch("building", id))
}

fn check_town(town: &mut Town) -> Result<(), CommandError> {
    let name = town.name.clone();
    for at in town.centre.to_array() {
        check(format!("{name}: place"), at, -Scene::REACH..=Scene::REACH)?;
    }
    for setting in town.settings() {
        check_setting(&name, setting)?;
    }
    Ok(())
}

fn check_building(building: &mut Building) -> Result<(), CommandError> {
    let name = building.name.clone();
    for at in building.place.to_array() {
        check(format!("{name}: place"), at, -Scene::REACH..=Scene::REACH)?;
    }
    for setting in building.settings() {
        check_setting(&name, setting)?;
    }
    Ok(())
}

/// Keeps what follows from the roads within bounds.
fn check_lengths(scene: &Scene) -> Result<(), CommandError> {
    let spans = scene.roads.iter().flat_map(|road| road.points.windows(2));
    let roads = spans.map(|it| it[0].place.distance(it[1].place));
    let spans = scene
        .rivers
        .iter()
        .flat_map(|river| river.points.windows(2));
    let rivers = spans.map(|it| it[0].place.distance(it[1].place));
    let whole: f32 = roads.chain(rivers).sum();
    if whole <= Scene::MAX_ROAD_LENGTH {
        Ok(())
    } else {
        Err(CommandError::TooMuchRoad)
    }
}

fn find_planting(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut plantings = scene.plantings.iter();
    let found = plantings.position(|planting| planting.id == id);
    found.ok_or(CommandError::NoSuch("planting", id))
}

fn find_object(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut objects = scene.objects.iter();
    let found = objects.position(|object| object.id == id);
    found.ok_or(CommandError::NoSuch("object", id))
}

/// Checks a planting, and gives it an empty map where it has none yet.
fn check_planting(
    planting: &mut Planting,
    scene: &Scene,
    resolution: usize,
) -> Result<(), CommandError> {
    let name = planting.name.clone();
    let some = planting.mix.iter().any(|it| it.share > 0.0);
    if planting.mix.len() > Planting::MAX_MIX || !some {
        return Err(CommandError::WrongMix(name));
    }
    for part in &planting.mix {
        if !scene.has_asset(&part.asset) {
            return Err(CommandError::NoSuchAsset(part.asset.clone()));
        }
        check(
            format!("{name}: share of {}", part.asset),
            part.share,
            0.0..=1000.0,
        )?;
    }
    for setting in planting.settings() {
        check_setting(&name, setting)?;
    }
    check_rules(&name, &mut planting.mask, &MaskBy::FOR_PLANTS, resolution)
}

fn check_object(object: &Object, scene: &Scene) -> Result<(), CommandError> {
    let name = &object.name;
    if !scene.has_asset(&object.asset) {
        return Err(CommandError::NoSuchAsset(object.asset.clone()));
    }
    for at in object.place.to_array() {
        check(format!("{name}: place"), at, -Scene::REACH..=Scene::REACH)?;
    }
    check(format!("{name}: above"), object.above, -1000.0..=4000.0)?;
    for angle in object.turn.to_array() {
        check(format!("{name}: turn"), angle, -360.0..=360.0)?;
    }
    check(format!("{name}: scale"), object.scale, Object::SCALES)
}

fn check_lake(lake: &Lake) -> Result<(), CommandError> {
    for at in lake.place.to_array() {
        let reach = -Scene::REACH..=Scene::REACH;
        check(format!("{}: place", lake.name), at, reach)?;
    }
    check(
        format!("{}: level", lake.name),
        lake.level,
        -1000.0..=4000.0,
    )
}

fn check(
    what: impl Into<String>,
    value: f32,
    limits: RangeInclusive<f32>,
) -> Result<(), CommandError> {
    // NaN fails this too, because it is inside no range.
    if limits.contains(&value) {
        Ok(())
    } else {
        Err(CommandError::OutOfRange {
            what: what.into(),
            value,
            limits,
        })
    }
}

/// Checks a layer, and gives it empty maps where it has none yet.
fn check_layer(layer: &mut Layer, resolution: usize) -> Result<(), CommandError> {
    let name = layer.name.clone();
    if let Some(map) = layer.map_mut(Canvas::Ground) {
        check_map(&name, map, resolution)?;
    }
    let Layer {
        name,
        strength,
        kind,
        mask,
        ..
    } = layer;
    check(format!("{name}: strength"), *strength, 0.0..=1.0)?;
    for (point, at) in kind.points() {
        for value in at.to_array() {
            let what = format!("{name}: {}", point.to_lowercase());
            check(what, value, -Scene::REACH..=Scene::REACH)?;
        }
    }
    for setting in kind.settings() {
        check_setting(name, setting)?;
    }
    check_rules(name, mask, &MaskBy::FOR_LAYERS, resolution)
}

fn check_setting(owner: &str, setting: Setting<'_>) -> Result<(), CommandError> {
    let what = format!("{owner}: {}", setting.name.to_lowercase());
    check(what, *setting.value, setting.limits)
}

/// Checks the rules of a mask, and gives a painted one an empty map if it has none.
fn check_rules(
    owner: &str,
    rules: &mut [MaskRule],
    allowed: &[MaskBy],
    resolution: usize,
) -> Result<(), CommandError> {
    let painted = rules.iter().filter(|rule| rule.by == MaskBy::Painted);
    if rules.len() > Layer::MAX_RULES || painted.count() > 1 {
        return Err(CommandError::TooManyRules {
            layer: owner.into(),
        });
    }
    for rule in rules {
        if !allowed.contains(&rule.by) {
            return Err(CommandError::WrongRule {
                owner: owner.into(),
                by: rule.by,
            });
        }
        if rule.by == MaskBy::Painted {
            check_map(owner, &mut rule.map, resolution)?;
        }
        for setting in rule.settings() {
            check_setting(owner, setting)?;
        }
    }
    Ok(())
}

fn check_material(material: &mut Material, resolution: usize) -> Result<(), CommandError> {
    let name = material.name.clone();
    for setting in material.settings() {
        check_setting(&name, setting)?;
    }
    // Paint gets its map when it is first painted.
    if material.paint.side() != 0 {
        check_map(&name, &mut material.paint, resolution)?;
    }
    check_rules(&name, &mut material.rules, &MaskBy::FOR_MATERIALS, resolution)
}

fn find_material(scene: &Scene, id: Id) -> Result<usize, CommandError> {
    let mut materials = scene.materials.iter();
    let found = materials.position(|material| material.id == id);
    found.ok_or(CommandError::NoSuch("material", id))
}

fn check_map(owner: &str, map: &mut Arc<Raster>, resolution: usize) -> Result<(), CommandError> {
    if map.side() == 0 {
        *map = Arc::new(Raster::new(resolution));
    } else if map.side() != resolution {
        return Err(CommandError::WrongMap {
            layer: owner.into(),
        });
    }
    Ok(())
}

/// Owns the scene and its history. Others can read it, but only commands can change it.
#[derive(Default)]
pub struct Document {
    scene: Scene,
    past: Vec<Step>,
    future: Vec<Step>,
    revision: u64,
}

/// A change and the scene on its other side: before it for the past, after it
/// for the future. Scenes are small, and large maps in them are shared.
struct Step {
    name: &'static str,
    scene: Scene,
}

impl Document {
    /// How many changes can be taken back.
    pub const HISTORY: usize = 200;
    /// How many painted tiles may be kept only for that, about 190 MB.
    const OLD_TILES: usize = 3072;

    pub fn new(scene: Scene) -> Self {
        Self {
            scene,
            ..Default::default()
        }
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Goes up with every change, so that others notice changes.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Runs a command completely or not at all.
    pub fn apply(&mut self, command: Command) -> Result<Outcome, CommandError> {
        let name = command.name();
        let mut next = self.scene.clone();
        let outcome = command.run(&mut next)?;
        self.advance(name, next);
        Ok(outcome)
    }

    /// Runs several changes as one step. If it fails, none of them has happened.
    pub fn group<T, E>(
        &mut self,
        name: &'static str,
        change: impl FnOnce(&mut Self) -> Result<T, E>,
    ) -> Result<T, E> {
        let mut trial = Self::new(self.scene.clone());
        let result = change(&mut trial)?;
        if trial.scene != self.scene {
            self.advance(name, trial.scene);
        }
        Ok(result)
    }

    /// Like [`Document::apply`], but as part of the latest step. Dragging a
    /// slider sends many commands that should be undone together.
    pub fn amend(&mut self, command: Command) -> Result<Outcome, CommandError> {
        let mut next = self.scene.clone();
        let outcome = command.run(&mut next)?;
        self.scene = next;
        self.revision += 1;
        Ok(outcome)
    }

    fn advance(&mut self, name: &'static str, next: Scene) {
        let scene = std::mem::replace(&mut self.scene, next);
        self.past.push(Step { name, scene });
        self.future.clear();
        self.revision += 1;
        self.forget();
    }

    /// Drops the oldest steps once they are too many, or hold on to too much paint.
    fn forget(&mut self) {
        let mut held: HashSet<usize> = self.scene.tiles().map(Tile::address).collect();
        let most = held.len() + Self::OLD_TILES;
        let recent = self.past.iter().rev().take(Self::HISTORY);
        let kept = recent.take_while(|step| {
            held.extend(step.scene.tiles().map(Tile::address));
            held.len() <= most
        });
        // The latest change can always be taken back.
        let kept = kept.count().max(1);
        self.past.drain(..self.past.len() - kept);
    }

    /// What [`Document::undo`] would take back.
    pub fn can_undo(&self) -> Option<&'static str> {
        self.past.last().map(|step| step.name)
    }

    /// What [`Document::redo`] would bring back.
    pub fn can_redo(&self) -> Option<&'static str> {
        self.future.last().map(|step| step.name)
    }

    /// Takes the latest change back and returns its name.
    pub fn undo(&mut self) -> Option<&'static str> {
        let Step { name, scene } = self.past.pop()?;
        let scene = std::mem::replace(&mut self.scene, scene);
        self.future.push(Step { name, scene });
        self.revision += 1;
        Some(name)
    }

    /// Brings back what was undone last and returns its name.
    pub fn redo(&mut self) -> Option<&'static str> {
        let Step { name, scene } = self.future.pop()?;
        let scene = std::mem::replace(&mut self.scene, scene);
        self.past.push(Step { name, scene });
        self.revision += 1;
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        BuildingKind, Crater, LayerKind, MaskBy, MaskRule, Mountain, Pavement, RiverPoint, RoadKind,
        RoadPoint, Smoothing, Surface, Terraces, Trees,
    };
    use glam::{vec2, vec3};

    fn mountain() -> Layer {
        Layer::new(LayerKind::Mountain(Mountain::default()))
    }

    fn add(document: &mut Document, kind: LayerKind, position: Option<usize>) -> Id {
        let layer = Layer::new(kind);
        let outcome = document.apply(Command::AddLayer { layer, position });
        outcome.unwrap().id.unwrap()
    }

    fn lake(level: f32) -> Lake {
        Lake {
            id: Id::default(),
            name: "Lake".into(),
            place: glam::Vec2::ZERO,
            level,
        }
    }

    fn order(document: &Document) -> Vec<Id> {
        document.scene().layers.iter().map(|l| l.id).collect()
    }

    #[test]
    fn a_command_changes_the_scene() {
        let mut document = Document::default();
        let sun = Sun {
            azimuth: 270.0,
            elevation: 12.0,
        };
        document.apply(Command::SetSun(sun)).unwrap();
        assert_eq!(document.scene().sun, sun);
    }

    #[test]
    fn layers_can_be_added_moved_changed_and_removed() {
        let mut document = Document::default();
        let a = add(
            &mut document,
            LayerKind::Mountain(Mountain::default()),
            None,
        );
        let b = add(&mut document, LayerKind::Crater(Crater::default()), None);
        let c = add(
            &mut document,
            LayerKind::Terraces(Terraces::default()),
            Some(0),
        );
        assert_eq!(order(&document), [c, a, b]);

        document
            .apply(Command::MoveLayer { id: c, position: 2 })
            .unwrap();
        assert_eq!(order(&document), [a, b, c]);

        let mut changed = document.scene().layers[1].clone();
        changed.name = "Old volcano".into();
        document.apply(Command::SetLayer(changed)).unwrap();
        assert_eq!(document.scene().layers[1].name, "Old volcano");

        document.apply(Command::RemoveLayer(a)).unwrap();
        assert_eq!(order(&document), [b, c]);
        // An ID is never used twice, so nothing can mistake one layer for another.
        let d = add(
            &mut document,
            LayerKind::Smoothing(Smoothing::default()),
            None,
        );
        assert!(![a, b, c].contains(&d));
    }

    #[test]
    fn every_change_can_be_undone_and_redone() {
        let mut document = Document::new(Scene::valley());
        let mut scenes = vec![document.scene().clone()];
        let first = scenes[0].layers[0].clone();
        // The layer gets the first new ID, and then come the others in turn.
        let new = |count: u32| Id(scenes[0].last_id + 1 + count);
        let (lake_id, planting_id, object_id, road_id) = (new(1), new(2), new(3), new(4));
        let (river_id, fall_id, town_id, building_id) = (new(5), new(6), new(7), new(8));
        let monument = Building::new(BuildingKind::Monument, vec2(40.0, 60.0), 180.0, 1);
        let river = |depth: f32| {
            let point = |x: f32, height: f32| RiverPoint {
                place: vec2(x, 0.3 * x),
                height,
            };
            River {
                depth,
                ..River::new(vec![point(0.0, 9.0), point(90.0, 4.0)])
            }
        };
        let road = |height: f32| {
            let point = |x: f32| RoadPoint {
                place: vec2(x, 0.0),
                height,
                bridge: false,
                tunnel: false,
            };
            Road {
                id: road_id,
                ..Road::new(RoadKind::Main, vec![point(0.0), point(80.0)])
            }
        };
        let object = |turn: f32| Object {
            id: object_id,
            name: "Gate".into(),
            asset: "boulder".into(),
            form: 0,
            place: vec2(10.0, 20.0),
            above: 0.0,
            turn: vec3(0.0, turn, 0.0),
            scale: 1.0,
        };
        for command in [
            Command::SetSea(Some(40.0)),
            Command::AddLayer {
                layer: mountain(),
                position: Some(1),
            },
            Command::SetLayer(Layer {
                strength: 0.5,
                ..first.clone()
            }),
            Command::MoveLayer {
                id: first.id,
                position: 3,
            },
            Command::RemoveLayer(first.id),
            Command::SetSun(Sun {
                azimuth: 10.0,
                elevation: 20.0,
            }),
            Command::AddLake(lake(1.0)),
            Command::SetLake(Lake {
                id: lake_id,
                ..lake(2.0)
            }),
            Command::RemoveLake(lake_id),
            Command::AddPlanting(Planting::new("fern", "Ferns")),
            Command::SetPlanting(Planting {
                id: planting_id,
                ..Planting::new("taro", "Elephant ears")
            }),
            Command::RemovePlanting(planting_id),
            Command::AddObject(object(0.0)),
            Command::SetObject(object(90.0)),
            Command::RemoveObject(object_id),
            Command::AddRoad(road(3.0)),
            Command::SetRoad(road(4.0)),
            Command::SetRoad(Road {
                kind: RoadKind::Street,
                width: 16.6,
                median: 2.4,
                pavement: Some(Pavement::Patterned),
                surface: Surface::Blocks,
                trees: Some(Trees::Columns),
                ..road(4.0)
            }),
            Command::RemoveRoad(road_id),
            Command::AddRiver(river(1.6)),
            Command::SetRiver(River {
                id: river_id,
                ..river(2.5)
            }),
            Command::RemoveRiver(river_id),
            Command::AddWaterfall(Waterfall::new(vec2(10.0, 10.0), 40.0, 90.0)),
            Command::SetWaterfall(Waterfall {
                id: fall_id,
                height: 12.0,
                ..Waterfall::new(vec2(10.0, 10.0), 40.0, 90.0)
            }),
            Command::RemoveWaterfall(fall_id),
            Command::AddTown(Town::new("Desa", vec2(5.0, 5.0), 120.0)),
            Command::SetTown(Town {
                id: town_id,
                mess: 0.9,
                ..Town::new("Desa", vec2(5.0, 5.0), 140.0)
            }),
            Command::RemoveTown(town_id),
            Command::AddBuilding(monument.clone()),
            Command::SetBuilding(Building {
                id: building_id,
                kind: BuildingKind::Park,
                width: 300.0,
                ..monument
            }),
            Command::RemoveBuilding(building_id),
        ] {
            document.apply(command).unwrap();
            assert_ne!(Some(document.scene()), scenes.last());
            scenes.push(document.scene().clone());
        }
        for scene in scenes.iter().rev().skip(1) {
            assert!(document.undo().is_some());
            assert_eq!(document.scene(), scene);
        }
        assert_eq!(document.undo(), None);
        for scene in scenes.iter().skip(1) {
            assert!(document.redo().is_some());
            assert_eq!(document.scene(), scene);
        }
        assert_eq!(document.redo(), None);

        // A new change leaves nothing to redo.
        document.undo();
        document.apply(Command::SetSea(None)).unwrap();
        assert_eq!(document.redo(), None);
    }

    #[test]
    fn a_dragged_slider_is_one_step() {
        let mut document = Document::default();
        let before = document.scene().clone();
        let sun = |elevation| {
            Command::SetSun(Sun {
                azimuth: 90.0,
                elevation,
            })
        };
        document.apply(sun(10.0)).unwrap();
        for elevation in [20.0, 30.0] {
            assert!(sun(elevation).continues(&sun(10.0)));
            document.amend(sun(elevation)).unwrap();
        }
        assert_eq!(document.undo(), Some("Move the sun"));
        assert_eq!(*document.scene(), before);
        document.redo();
        assert_eq!(document.scene().sun.elevation, 30.0);
    }

    #[test]
    fn a_batch_happens_completely_or_not_at_all() {
        let mut document = Document::new(Scene::valley());
        let before = document.scene().clone();
        let add = Command::AddLayer {
            layer: mountain(),
            position: None,
        };
        let all = |document: &mut Document, commands: Vec<Command>| {
            document.group("Make changes", |document| {
                let run = |command| document.apply(command);
                commands.into_iter().map(run).collect::<Result<Vec<_>, _>>()
            })
        };
        let commands = vec![
            add.clone(),
            Command::SetSea(Some(5.0)),
            Command::RemoveLayer(Id(99)),
        ];
        let refused = all(&mut document, commands);
        assert_eq!(refused, Err(CommandError::NoSuchLayer(Id(99))));
        assert_eq!((document.scene(), document.can_undo()), (&before, None));

        let commands = vec![add.clone(), Command::SetSea(Some(5.0)), add];
        let outcomes = all(&mut document, commands).unwrap();
        assert!(outcomes[0].id.is_some() && outcomes[0].id != outcomes[2].id);
        assert_eq!(document.undo(), Some("Make changes"));
        assert_eq!(*document.scene(), before);
        assert_eq!(document.can_undo(), None);
    }

    #[test]
    fn a_refused_command_changes_nothing() {
        let mut document = Document::default();
        add(
            &mut document,
            LayerKind::Mountain(Mountain::default()),
            None,
        );
        let before = document.scene().clone();

        let mut too_high = before.layers[0].clone();
        too_high.kind = LayerKind::Mountain(Mountain {
            height: 9000.0,
            ..Default::default()
        });
        let mut nowhere = mountain();
        nowhere.kind.points()[0].1.x = f32::NAN;
        let mut steep = mountain();
        steep.mask = vec![MaskRule {
            to: 120.0,
            ..MaskRule::new(MaskBy::Slope)
        }];
        let mut fussy = mountain();
        fussy.mask = vec![MaskRule::new(MaskBy::Height); Layer::MAX_RULES + 1];
        let mut stranger = mountain();
        stranger.id = Id(99);
        let add = |layer| Command::AddLayer {
            layer,
            position: None,
        };
        for command in [
            Command::SetSun(Sun {
                azimuth: f32::NAN,
                elevation: 45.0,
            }),
            Command::SetLayer(too_high),
            Command::SetLayer(stranger),
            Command::RemoveLayer(Id(99)),
            Command::MoveLayer {
                id: Id(99),
                position: 0,
            },
            Command::AddLake(lake(f32::NAN)),
            Command::SetLake(lake(5.0)),
            // This is the mountain.
            Command::RemoveLake(before.layers[0].id),
            add(nowhere),
            add(steep),
            add(fussy),
        ] {
            assert!(document.apply(command.clone()).is_err(), "{command:?}");
            assert_eq!(*document.scene(), before);
        }
    }

    #[test]
    fn errors_say_what_is_allowed() {
        let mut layer = mountain();
        layer.name = "Peak".into();
        layer.kind = LayerKind::Mountain(Mountain {
            height: 9000.0,
            ..Default::default()
        });
        let command = Command::AddLayer {
            layer,
            position: None,
        };
        let error = Document::default().apply(command).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Peak: height is 9000, but must be from 5 to 3500"
        );
    }

    #[test]
    fn new_layers_start_within_their_limits() {
        for kind in LayerKind::examples() {
            let mut layer = Layer::new(kind);
            for rules in MaskBy::FOR_LAYERS.chunks(Layer::MAX_RULES) {
                layer.mask = rules.iter().map(|&by| MaskRule::new(by)).collect();
                check_layer(&mut layer, 1025).unwrap();
            }
        }
    }

    #[test]
    fn materials_lie_by_rules_that_suit_them() {
        let mut document = Document::new(Scene::new(1024.0));
        let standard = document.scene().materials.clone();
        assert_eq!(standard.len(), Scene::MAX_MATERIALS);

        // A terrain layer can't follow what is known once the terrain is finished.
        let mut wet = mountain();
        wet.mask = vec![MaskRule::new(MaskBy::Flow)];
        let add = Command::AddLayer {
            layer: wet,
            position: None,
        };
        let error = document.apply(add).unwrap_err().to_string();
        assert!(error.contains("once the terrain is finished"), "{error}");
        // Materials are painted without a rule, and there are at most eight.
        let mut ruled = standard.clone();
        ruled[1].rules.push(MaskRule::new(MaskBy::Painted));
        assert!(document.apply(Command::SetMaterials(ruled)).is_err());
        let mut many = standard.clone();
        many.push(Material::new(crate::Look::Sand));
        assert!(document.apply(Command::SetMaterials(many)).is_err());

        // Paint stays with its material, whatever happens to the order.
        let rock = standard[4].id;
        let paint = Command::Paint {
            id: rock,
            on: Canvas::Mask,
            map: dab(0, 1.0),
        };
        document.apply(paint).unwrap();
        let mut turned: Vec<Material> = (document.scene().materials.iter().rev())
            .map(|material| Material {
                paint: Arc::default(),
                ..material.clone()
            })
            .collect();
        turned.pop();
        turned.push(Material::new(crate::Look::Snow));
        let before = document.scene().clone();
        document.apply(Command::SetMaterials(turned)).unwrap();
        let after = &document.scene().materials;
        assert_eq!(after[0].id, standard[7].id);
        let kept = after.iter().find(|material| material.id == rock).unwrap();
        assert!(kept.paint.painted().is_some());
        let new = after.last().unwrap();
        assert!(standard.iter().all(|material| material.id != new.id));
        assert!(document.scene().layers.iter().all(|layer| layer.id != new.id));

        document.undo();
        assert_eq!(*document.scene(), before);
    }

    /// A map with one tile painted in a world of 1 km.
    fn dab(index: usize, value: f32) -> Arc<Raster> {
        let mut map = Raster::new(1025);
        map.set_tile(index, Tile(vec![value; 128 * 128].into()));
        map.into()
    }

    #[test]
    fn painting_needs_something_to_paint_on() {
        let mut document = Document::new(Scene::new(1024.0));
        let hill = add(&mut document, mountain().kind, None);
        let sculpting = add(&mut document, LayerKind::Sculpt(Default::default()), None);
        let paint = |id, on, map| Command::Paint { id, on, map };
        document
            .apply(paint(sculpting, Canvas::Ground, dab(3, 2.0)))
            .unwrap();
        for refused in [
            paint(sculpting, Canvas::Mask, dab(3, 1.0)),
            paint(hill, Canvas::Ground, dab(3, 1.0)),
            paint(hill, Canvas::Mask, dab(3, 1.0)),
            paint(sculpting, Canvas::Ground, Arc::new(Raster::new(2049))),
        ] {
            assert!(document.apply(refused).is_err());
        }

        let mut masked = document.scene().layer(hill).unwrap().clone();
        masked.mask = vec![MaskRule::new(MaskBy::Painted)];
        document.apply(Command::SetLayer(masked.clone())).unwrap();
        document
            .apply(paint(hill, Canvas::Mask, dab(5, 1.0)))
            .unwrap();
        let painted = document.scene().layer(hill).unwrap();
        assert_eq!(painted.map(Canvas::Mask), Some(&dab(5, 1.0)));
        assert_eq!(document.can_undo(), Some("Paint"));

        masked.mask.push(MaskRule::new(MaskBy::Painted));
        assert!(document.apply(Command::SetLayer(masked)).is_err());
    }

    #[test]
    fn old_paint_is_forgotten_before_it_fills_the_memory() {
        let mut document = Document::new(Scene::new(1024.0));
        let id = add(&mut document, LayerKind::Sculpt(Default::default()), None);
        let mut map = Raster::new(1025);
        // Every stroke replaces all 64 full tiles and leaves the old ones to the history.
        for stroke in 1..=70 {
            for index in (0..81).filter(|index| index % 9 < 8 && index / 9 < 8) {
                map.set_tile(index, Tile(vec![stroke as f32; 128 * 128].into()));
            }
            let map = Arc::new(map.clone());
            let on = Canvas::Ground;
            document.apply(Command::Paint { id, on, map }).unwrap();
        }
        let mut steps = 0;
        while document.undo().is_some() {
            steps += 1;
        }
        assert_eq!(steps, Document::OLD_TILES / 64);
    }
}
