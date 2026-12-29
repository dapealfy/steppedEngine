//! Does what an AI asks for, with the same commands that the interface uses.

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use glam::{UVec2, Vec2, Vec3, uvec2, vec2, vec3};
use serde_json::{Value, json};
use studio_core::project::{self, tidy};
use studio_core::route::{self, Land, Wishes};
use studio_core::sites::{self, Site, bearing, find_sites};
use studio_core::{
    BUILT_IN, Building, BuildingKind, Canvas, Command, Document, Gpu, HeightField, Heightmap, Id, Lake, Layer, LayerKind,
    MaskBy, MaskRule, Material, Network, Object, Picture, Planting, Raster, River, Road, RoadKind,
    Scene, Stamp, Stroke, Sun, Touch, Town, Waterfall,
};
use studio_mcp::{
    Bounds, Call, CaptureView, CreateRiver, CreateRoad, CreateTown, CreateWaterfall, Edit,
    ExportKind, FindSites, ImportAsset, LayerChange, PaintMask, PlaceBuilding, Point, QueryTerrain, Reply, RoadLook, RouteName, Scatter,
    SculptTool, SetMaterials, SiteKind, Spot, StampName, UpdateObject, ViewKind, WorldName,
    layer_to_json, oneshot, replace_assets,
};
use studio_render::{Camera, Form, Renderer, Settled, View, World};

use crate::brush::sculpting_layer;
use crate::files::{Files, projects_folder};
use crate::ground::Ground;
use crate::studio::{Studio, facing_road};
use crate::ui::name_of as asset_name;
use crate::{export, map, navigate};

/// How far below its rim a lake ends if nobody says otherwise, in metres.
const FREE: f32 = 0.5;

/// An answer, perhaps with a picture.
type Answer = Result<(Value, Option<Vec<u8>>), String>;

pub struct Desk<'a> {
    pub gpu: &'a Gpu,
    pub studio: &'a mut Studio,
    pub files: &'a mut Files,
    /// Whether the user has a question about files to answer.
    pub asking: bool,
}

impl Desk<'_> {
    pub fn answer(&mut self, call: Call) -> Reply {
        match self.run(call) {
            Ok((mut value, picture)) => {
                tidy(&mut value);
                Reply {
                    text: value.to_string(),
                    picture,
                    failed: false,
                }
            }
            Err(problem) => Reply::failure(problem),
        }
    }

    fn run(&mut self, call: Call) -> Answer {
        let value = match call {
            Call::CaptureView(view) => return self.capture(&view),
            Call::GetScene => self.describe(),
            Call::QueryTerrain(query) => self.query(&query)?,
            Call::FindSites(wanted) => self.sites(&wanted)?,
            Call::Edit(edit) => {
                let name = name_of(&edit);
                let (mut done, changed) = self.change(name, vec![edit])?;
                let mut value = done.swap_remove(0);
                merge(&mut value, changed);
                value
            }
            Call::Batch(edits) => {
                let (done, changed) = self.change("Several changes by AI", edits)?;
                let mut value = json!({ "done": done });
                merge(&mut value, changed);
                value
            }
            Call::Undo(steps) => self.step(steps, true)?,
            Call::Redo(steps) => self.step(steps, false)?,
            Call::ListProjects => json!({ "projects": project_names() }),
            Call::ListAssets => self.assets(),
            // It takes a while, so the window answers once it is done: see `import`.
            Call::ImportAsset(_) => return Err("models are imported beside other work".into()),
            Call::NewProject(new) => {
                let scene = match (new.world, new.size) {
                    (WorldName::Level, size) => {
                        let size = size.unwrap_or(2048) as f32;
                        if !Scene::SIZES.contains(&size) {
                            return Err(format!("size must be one of {:?}", Scene::SIZES));
                        }
                        Scene::new(size)
                    }
                    (_, Some(_)) => return Err("only level ground comes in several sizes".into()),
                    (WorldName::Island, None) => Scene::island(),
                    (WorldName::Valley, None) => Scene::valley(),
                    (WorldName::Coast, None) => Scene::coast(),
                };
                self.before_replacing()?;
                self.files.start_new(self.gpu, self.studio, scene);
                self.describe()
            }
            Call::OpenProject(wanted) => {
                let names = project_names();
                if !names.contains(&wanted.name) {
                    return Err(format!(
                        "there is no project called {}. There are: {}",
                        wanted.name,
                        names.join(", ")
                    ));
                }
                self.before_replacing()?;
                let folder = projects_folder().ok_or("there is no folder for projects")?;
                let folder = folder.join(wanted.name);
                self.files.open(self.gpu, self.studio, &folder)?;
                self.describe()
            }
            Call::Export(export) => {
                let project = self.files.name();
                let mut written = Vec::new();
                for kind in export.what {
                    let kind = match kind {
                        ExportKind::HeightmapPng => export::Kind::HeightmapPng,
                        ExportKind::HeightmapRaw => export::Kind::HeightmapRaw,
                        ExportKind::HeightmapExr => export::Kind::HeightmapExr,
                        ExportKind::SplatMaps => export::Kind::SplatMaps,
                        ExportKind::Meshes => export::Kind::Meshes,
                        ExportKind::Buildings => export::Kind::Buildings,
                        ExportKind::Unity => export::Kind::Unity,
                    };
                    let (files, about) = self.studio.export(self.gpu, kind, &project)?;
                    written.push(json!({ "files": files, "about": about }));
                }
                json!({ "written": written })
            }
            Call::SaveProject(save) => {
                let folder = self.folder_to_save(save.name)?;
                self.files.save_to(self.studio.scene(), &folder)?;
                json!({ "saved": self.files.name(), "folder": folder })
            }
        };
        Ok((value, None))
    }

    /// Begins to bring a model into the project. The reply comes when it is there.
    pub fn import(&mut self, wanted: &ImportAsset, reply: oneshot::Sender<Reply>) {
        match find_file(&self.folders(), &wanted.file) {
            Ok(path) => {
                let name = wanted.name.clone();
                self.studio.import_model(&path, name, Some(reply));
            }
            Err(problem) => drop(reply.send(Reply::failure(problem))),
        }
    }

    /// Where files may come from.
    fn folders(&self) -> Vec<PathBuf> {
        let project = self.files.folder().map(Path::to_path_buf);
        project.into_iter().chain(projects_folder()).collect()
    }

    /// Everything that can be scattered or placed.
    fn assets(&self) -> Value {
        let (scene, forms) = (self.studio.scene(), self.studio.renderer.forms());
        let describe = |key: &str, name: &str, group: &str, density: Option<f32>| {
            let own: Vec<&Form> = forms.iter().filter(|form| form.asset == key).collect();
            let mut value = json!({ "asset": key, "name": name, "group": group });
            if let Some(form) = own.first() {
                let size = [0, 1, 2].map(|axis| form.high[axis] - form.low[axis]);
                value["height"] = json!(tenth(size[1]));
                value["width"] = json!(tenth(size[0].max(size[2])));
                value["forms"] = json!(own.len());
            }
            if let Some(density) = density {
                value["usual_density"] = json!(density);
            }
            value
        };
        let built_in = BUILT_IN.iter().map(|asset| {
            let group = asset.group.label();
            describe(asset.key, asset.name, group, Some(asset.density))
        });
        let imported = scene.imports.iter().map(|import| {
            let mut value = describe(&import.key, &import.name, "Imported", None);
            value["id"] = json!(import.id);
            value
        });
        json!({ "assets": built_in.chain(imported).collect::<Vec<_>>() })
    }

    /// Nothing unsaved may get lost, whoever made it.
    fn before_replacing(&self) -> Result<(), String> {
        if self.asking {
            return Err("the user is answering a question about files right now".into());
        }
        if self.files.is_modified(self.studio.scene()) {
            return Err("the open project has unsaved changes. Save it with save_project first, under a name if it has none.".into());
        }
        Ok(())
    }

    fn folder_to_save(&self, name: Option<String>) -> Result<PathBuf, String> {
        if self.asking {
            return Err("the user is answering a question about files right now".into());
        }
        let Some(name) = name else {
            let known = self.files.folder().map(Path::to_path_buf);
            return known.ok_or("the project has never been saved, so it needs a name".into());
        };
        let plain = !name.trim().is_empty() && !name.starts_with('.') && name.len() <= 100;
        if !plain || name.contains(['/', '\\', ':', '\0']) {
            return Err(format!("{name:?} can't be the name of a folder"));
        }
        let folder = projects_folder().ok_or("there is no folder for projects")?;
        let folder = folder.join(name.trim());
        if project::is_project(&folder) && self.files.folder() != Some(&folder) {
            return Err(format!(
                "there already is a project called {}. Choose another name.",
                name.trim()
            ));
        }
        Ok(folder)
    }

    /// Everything that `get_scene` tells.
    fn describe(&mut self) -> Value {
        self.studio
            .ground
            .finish(self.gpu, self.studio.document.scene());
        let (studio, files) = (&self.studio, &self.files);
        let (scene, heights) = (studio.scene(), studio.heights());
        let half = 0.5 * scene.size;
        let layers: Vec<Value> = scene
            .layers
            .iter()
            .map(|layer| describe_layer(layer, scene))
            .collect();
        let lakes: Vec<Value> = scene
            .lakes
            .iter()
            .map(|lake| describe_lake(lake, &studio.ground))
            .collect();
        let mut value = json!({
            "project": {
                "name": files.name(),
                "has_been_saved": files.folder().is_some(),
                "unsaved_changes": files.is_modified(scene),
            },
            "world": {
                "size": scene.size,
                "west": -half, "north": -half, "east": half, "south": half,
                "metres_between_samples": heights.spacing(),
            },
            "ground": ground_range(heights),
            "sun": { "azimuth": scene.sun.azimuth, "elevation": scene.sun.elevation },
            "sea_level": scene.sea,
            "layers_from_bottom_to_top": layers,
            "lakes": lakes,
            "roads": scene.roads.iter().map(describe_road).collect::<Vec<_>>(),
            "rivers": scene.rivers.iter().map(describe_river).collect::<Vec<_>>(),
            "waterfalls": scene.waterfalls.iter().map(describe_waterfall).collect::<Vec<_>>(),
            "towns": scene.towns.iter().map(describe_town).collect::<Vec<_>>(),
            "buildings": describe_buildings(scene),
            "materials_from_bottom_to_top": scene.materials.iter().map(describe_material).collect::<Vec<_>>(),
            "plantings": scene.plantings.iter().map(describe_planting).collect::<Vec<_>>(),
            "objects": describe_objects(scene),
            "next_undo": studio.document.can_undo(),
            "next_redo": studio.document.can_redo(),
        });
        if let Some(sea) = scene.sea {
            let tiles = heights.finest_bounds();
            let dry = tiles
                .iter()
                .map(|&(low, high)| 0.5 * (f32::from(low > sea) + f32::from(high > sea)));
            let square = (HeightField::TILE / 1000.0).powi(2);
            value["ground"]["land_square_km"] =
                json!(tenth(dry.sum::<f32>() * square * 10.0) / 10.0);
        }
        if let Some(done) = studio.ground.eroding() {
            value["ground"]["eroding_percent"] = json!((done * 100.0).round());
            value["ground"]["note"] =
                "Erosion is under way; heights may still change. Tools that read the ground wait for it.".into();
        }
        value
    }

    fn query(&mut self, query: &QueryTerrain) -> Result<Value, String> {
        // What lies where is only worth reading back for single places.
        let places = query.grid.is_none();
        let shares = places.then(|| self.studio.material_shares(self.gpu));
        let eroded = self.studio.document.scene().layers.iter().any(|layer| {
            layer.visible && matches!(layer.kind, LayerKind::Erosion(_))
        });
        let traces = (places && eroded).then(|| self.studio.erosion_traces(self.gpu));
        let scene = self.studio.document.scene();
        self.studio.ground.finish(self.gpu, scene);
        let ground = &self.studio.ground;
        let heights = ground.heights();
        let measure = |place: Vec2| -> Result<Value, String> {
            inside(scene, place)?;
            let height = heights.height(place.x, place.y);
            let rise = heights.rise(place.x, place.y);
            let mut value = json!({
                "x": tenth(place.x), "z": tenth(place.y),
                "height": tenth(height),
                "slope": tenth(rise.length().atan().to_degrees()),
            });
            if let Some(shares) = &shares {
                let here = shares.at(place, scene.size);
                let mut lying = serde_json::Map::new();
                for (material, share) in scene.materials.iter().zip(here) {
                    let percent = (share * 100.0).round();
                    if percent >= 1.0 {
                        lying.insert(material.name.clone(), json!(percent));
                    }
                }
                value["materials_percent"] = Value::Object(lying);
            }
            if let Some(traces) = &traces {
                let [flow, wear, sediment] = traces.at(place, scene.size);
                value["flow"] = json!((flow * 100.0).round() / 100.0);
                value["worn_away_m"] = json!(tenth(wear));
                value["sediment_m"] = json!(tenth(sediment));
            }
            if rise.length() > 0.01 {
                value["falls_towards"] = json!(bearing(-rise).round());
            }
            if let Some(water) = surface(scene, ground, place).filter(|water| *water > height) {
                value["under_water"] = json!(tenth(water - height));
            }
            Ok(value)
        };
        match (&query.points, &query.line, &query.grid) {
            (Some(points), None, None) => {
                count("points", points.len(), 1..=256)?;
                let places = points.iter().map(|&point| measure(point.into()));
                Ok(json!({ "places": places.collect::<Result<Vec<_>, _>>()? }))
            }
            (None, Some(line), None) => {
                count("count", line.count as usize, 2..=256)?;
                let (from, to) = (Vec2::from(line.from), Vec2::from(line.to));
                let places = (0..line.count)
                    .map(|index| measure(from.lerp(to, index as f32 / (line.count - 1) as f32)));
                Ok(json!({
                    "metres": tenth(from.distance(to)),
                    "places": places.collect::<Result<Vec<_>, _>>()?,
                }))
            }
            (None, None, Some(grid)) => {
                count("columns", grid.columns as usize, 2..=64)?;
                count("rows", grid.rows as usize, 2..=64)?;
                let area = check_area(scene, &grid.area)?;
                let at = |low: f32, high: f32, index: u32, count: u32| {
                    low + (high - low) * index as f32 / (count - 1) as f32
                };
                let columns: Vec<f32> = (0..grid.columns)
                    .map(|index| at(area.west, area.east, index, grid.columns))
                    .collect();
                let rows = (0..grid.rows).map(|index| {
                    let z = at(area.north, area.south, index, grid.rows);
                    let heights = columns.iter().map(|&x| tenth(heights.height(x, z)));
                    json!({ "z": tenth(z), "heights": heights.collect::<Vec<_>>() })
                });
                Ok(json!({
                    "x": columns.iter().map(|&x| tenth(x)).collect::<Vec<_>>(),
                    "rows_from_north": rows.collect::<Vec<_>>(),
                }))
            }
            _ => Err("give exactly one of points, line and grid".into()),
        }
    }

    fn sites(&mut self, wanted: &FindSites) -> Result<Value, String> {
        let scene = self.studio.document.scene();
        let ground = self.studio.ground.finish(self.gpu, scene).heights();
        let radius = wanted.radius.unwrap_or(50.0);
        within("radius", radius, 10.0..=1000.0)?;
        let slope = wanted.max_slope.unwrap_or(4.0);
        within("max_slope", slope, 0.5..=20.0)?;
        let limit = wanted.count.unwrap_or(8) as usize;
        count("count", limit, 1..=30)?;
        let site = match wanted.kind {
            SiteKind::Flat => Site::Flat { radius, slope },
            SiteKind::Peak => Site::Peak,
            SiteKind::Ridge => Site::Ridge,
            SiteKind::Cliff => Site::Cliff,
            SiteKind::Beach => Site::Beach,
            SiteKind::Hollow => Site::Hollow,
        };
        let near = match wanted.near {
            Some(near) => {
                inside(scene, near.into())?;
                Some((Vec2::from(near), wanted.within.unwrap_or(1000.0)))
            }
            None => None,
        };
        let found = find_sites(ground, scene.sea, site, near, limit);
        let sites: Vec<Value> = found
            .iter()
            .map(
                |sites::Found {
                     place,
                     height,
                     measures,
                 }| {
                    let mut value = json!({
                        "x": place.x.round(), "z": place.y.round(),
                        "height": tenth(*height),
                    });
                    for (name, measure) in measures {
                        value[*name] = json!(tenth(*measure));
                    }
                    value
                },
            )
            .collect();
        let mut value = json!({ "sites": sites });
        if sites.is_empty() {
            value["note"] = match site {
                Site::Flat { .. } => "Nothing is flat enough there. Try a smaller radius, a larger max_slope, or make a site with a plateau layer or the flatten brush.",
                Site::Hollow => "No hollow there holds water. Make one with a crater layer or the lower brush.",
                _ => "There is nothing of this kind there.",
            }
            .into();
        }
        Ok(value)
    }

    fn capture(&mut self, wanted: &CaptureView) -> Answer {
        let studio = &mut *self.studio;
        studio.ground.finish(self.gpu, studio.document.scene());
        let mut scene = studio.document.scene().clone();
        let (ground, heights) = (&studio.ground, studio.ground.heights());
        let kind = wanted.view.unwrap_or(match wanted.eye {
            Some(_) => ViewKind::Camera,
            None => ViewKind::Map,
        });
        for side in [wanted.width, wanted.height].into_iter().flatten() {
            count("width and height", side as usize, 200..=2048)?;
        }
        let half = 0.5 * scene.size;
        let whole = Bounds {
            west: -half,
            north: -half,
            east: half,
            south: half,
        };
        let area = check_area(&scene, &wanted.area.unwrap_or(whole))?;
        let size = match kind {
            ViewKind::Map => map_size(&area, wanted.width, wanted.height),
            ViewKind::Current => {
                let shown = studio.view.drawn.as_vec2();
                let width = wanted.width.unwrap_or(960);
                let height = width as f32 * shown.y / shown.x;
                uvec2(
                    width,
                    wanted
                        .height
                        .unwrap_or(height.round() as u32)
                        .clamp(200, 2048),
                )
            }
            _ => uvec2(wanted.width.unwrap_or(960), wanted.height.unwrap_or(600)),
        };
        let aspect = size.x as f32 / size.y as f32;
        let fov = wanted.fov.unwrap_or(45.0);
        within("fov", fov, 10.0..=100.0)?;
        let place = |spot: &Spot, above: f32| {
            let at = vec2(spot.x, spot.z);
            let base = || surface(&scene, ground, at).unwrap_or(f32::MIN);
            let floor = || base().max(heights.height(spot.x, spot.z));
            let y = spot
                .y
                .unwrap_or_else(|| floor() + spot.above_ground.unwrap_or(above));
            vec3(spot.x, y, spot.z)
        };
        let mut note = None;
        let mut camera = match kind {
            ViewKind::Map => map::camera(&area, scene.sea.unwrap_or(heights.range().0)),
            ViewKind::Current => studio.view.camera,
            ViewKind::Overview => {
                let from = navigate::SOUTH_EAST;
                navigate::overview(heights, scene.sea, from, fov.to_radians(), aspect)
            }
            ViewKind::Camera => {
                let eye = wanted.eye.as_ref().ok_or("a camera needs an eye")?;
                let eye = place(eye, 2.0);
                let target = wanted
                    .target
                    .as_ref()
                    .map_or(Vec3::ZERO, |it| place(it, 0.0));
                let lowest = navigate::lowest_eye_among(eye, heights, studio.ground.network());
                if eye.y < lowest {
                    note = Some(format!(
                        "The eye was underground, so it was raised to {lowest:.1}."
                    ));
                }
                let eye = eye.with_y(eye.y.max(lowest));
                Camera {
                    fov: fov.to_radians(),
                    ..Camera::looking_at(eye, target)
                }
            }
        };
        if !camera.eye.is_finite() || !camera.forward().is_finite() {
            return Err("the eye and the target make no sense together".into());
        }
        camera.fov = camera.fov.max(1e-3);
        let is_map = kind == ViewKind::Map;
        if is_map {
            // Light from the north-west, which is how people read maps.
            scene.sun = Sun {
                azimuth: 315.0,
                elevation: 45.0,
            };
        }
        let view = View {
            camera,
            grid: false,
            brush: None,
            clear_air: is_map,
            time: 0.0,
            settled: true,
            ..Default::default()
        };
        let frames = wanted.frames.unwrap_or(1).clamp(1, 64);
        let mut pixels = loop {
            let ground = &studio.ground;
            let world = World {
                scene: &scene,
                terrain: ground.shown(),
                heights: ground.heights(),
                pools: ground.pools(),
                roads: ground.network(),
                revision: ground.revision(),
            };
            let pixels = studio.renderer.photo(self.gpu, world, &view, size, frames);
            // Where the towns only stand since this picture, it shows the ground before it was levelled for them.
            if !studio.ground.level(self.gpu, studio.renderer.settled()) {
                break pixels;
            }
        };
        if is_map {
            map::draw_grid(&mut pixels, size, &area);
        }
        let order = match studio.renderer.output_format() {
            wgpu::TextureFormat::Bgra8Unorm => jpeg_encoder::ColorType::Bgra,
            _ => jpeg_encoder::ColorType::Rgba,
        };
        let mut picture = Vec::new();
        jpeg_encoder::Encoder::new(&mut picture, 85)
            .encode(&pixels, size.x as u16, size.y as u16, order)
            .map_err(|error| error.to_string())?;

        let mut value = json!({ "width": size.x, "height": size.y });
        if is_map {
            value["shows"] = bounds_to_json(&area);
            value["metres_per_pixel"] = json!((area.east - area.west) / size.x as f32);
        } else {
            let eye = camera.eye.to_array().map(tenth);
            value["eye"] = json!(eye);
            value["looks_towards"] = json!(camera.heading.to_degrees().round());
            value["looks_up_by"] = json!(camera.pitch.to_degrees().round());
        }
        if let Some(note) = note {
            value["note"] = note.into();
        }
        Ok((value, Some(picture)))
    }

    /// Takes changes back or brings them again.
    fn step(&mut self, steps: u32, back: bool) -> Result<Value, String> {
        count("steps", steps as usize, 1..=Document::HISTORY)?;
        let before = self.before();
        let document = &mut self.studio.document;
        let step = || {
            if back {
                document.undo()
            } else {
                document.redo()
            }
        };
        let names: Vec<&str> = std::iter::repeat_with(step)
            .take(steps as usize)
            .map_while(|name| name)
            .collect();
        if names.is_empty() {
            let what = if back { "undo" } else { "redo" };
            return Err(format!("there is nothing to {what}"));
        }
        let what = if back { "undone" } else { "redone" };
        let mut value = json!({ what: names });
        merge(&mut value, self.after(before));
        Ok(value)
    }

    /// Makes changes as a single step, or none of them. Returns what each of
    /// them did, and what became of the ground.
    fn change(
        &mut self,
        name: &'static str,
        edits: Vec<Edit>,
    ) -> Result<(Vec<Value>, Value), String> {
        let before = self.before();
        let several = edits.len() > 1;
        let folders = self.folders();
        let Studio {
            document,
            ground,
            renderer,
            ..
        } = &mut *self.studio;
        let done = document.group(name, |document| {
            let mut maker = Maker {
                gpu: self.gpu,
                document,
                ground,
                renderer,
                folders: &folders,
            };
            let make = |(index, edit): (usize, &Edit)| {
                let made = maker.make(edit);
                made.map_err(|problem| match several {
                    true => format!("call {index}: {problem}. Nothing has been changed."),
                    false => problem,
                })
            };
            edits
                .iter()
                .enumerate()
                .map(make)
                .collect::<Result<Vec<_>, _>>()
        })?;
        Ok((done, self.after(before)))
    }

    /// The ground before a change, to tell afterwards what became of it.
    fn before(&mut self) -> Vec<(f32, f32)> {
        let studio = &mut *self.studio;
        let terrain = studio.ground.finish(self.gpu, studio.document.scene());
        terrain.heights().finest_bounds().to_vec()
    }

    /// What became of the ground, and what looks like a mistake.
    fn after(&mut self, before: Vec<(f32, f32)>) -> Value {
        let studio = &mut *self.studio;
        studio.outside_change();
        studio.ground.finish(self.gpu, studio.document.scene());
        let scene = studio.document.scene();
        let heights = studio.ground.heights();
        let mut value = json!({ "ground": ground_range(heights) });
        let after = heights.finest_bounds();
        value["ground"]["changed"] = changed(&before, after, scene.size);
        let warnings = warnings(scene, &studio.ground);
        if !warnings.is_empty() {
            value["warnings"] = json!(warnings);
        }
        value
    }
}

/// Carries out single changes.
struct Maker<'a> {
    gpu: &'a Gpu,
    document: &'a mut Document,
    ground: &'a mut Ground,
    renderer: &'a mut Renderer,
    /// Where files may come from.
    folders: &'a [PathBuf],
}

impl Maker<'_> {
    fn apply(&mut self, command: Command) -> Result<Option<Id>, String> {
        let outcome = self.document.apply(command);
        outcome.map(|it| it.id).map_err(|error| error.to_string())
    }

    fn layer(&self, id: u32) -> Result<&Layer, String> {
        let layer = self.document.scene().layer(Id(id));
        layer.ok_or_else(|| format!("there is no layer {id}"))
    }

    fn make(&mut self, edit: &Edit) -> Result<Value, String> {
        match edit {
            Edit::Layers(edit) => {
                count("changes", edit.changes.len(), 1..=64)?;
                let mut layers = Vec::new();
                for (index, change) in edit.changes.iter().enumerate() {
                    let made = self.change_layer(change);
                    layers.push(made.map_err(|problem| match edit.changes.len() {
                        1 => problem,
                        _ => format!("change {index}: {problem}"),
                    })?);
                }
                Ok(json!({ "layers": layers }))
            }
            Edit::Sculpt(sculpt) => self.sculpt(sculpt),
            Edit::PaintMask(paint) => self.paint_mask(paint),
            Edit::Materials(set) => self.set_materials(set),
            Edit::ImportHeightmap(import) => {
                let path = find_file(self.folders, &import.file)?;
                let (picture, bits) = Picture::read(&path)
                    .map_err(|problem| format!("can't read {}: {problem}", import.file))?;
                let mut layer = Layer::new(LayerKind::Heightmap(Heightmap {
                    centre: import.centre.map_or(Vec2::ZERO, Vec2::from),
                    width: import.width.unwrap_or(self.document.scene().size),
                    lowest: import.lowest.unwrap_or(0.0),
                    highest: import.highest.unwrap_or(500.0),
                    picture: picture.into(),
                }));
                let stem = path
                    .file_stem()
                    .map(|stem| stem.to_string_lossy().into_owned());
                if let Some(name) = import.name.clone().or(stem) {
                    layer.name = name;
                }
                let name = layer.name.clone();
                let position = None;
                let id = self.apply(Command::AddLayer { layer, position })?;
                let mut value = json!({ "layers": [{ "id": id, "name": name, "did": "added" }] });
                if bits < 16 {
                    value["note"] = "The picture has only 256 shades, so its slopes have steps. A smoothing layer on top helps.".into();
                }
                Ok(value)
            }
            Edit::CreateLake(create) => {
                let place = Vec2::from(create.place);
                inside(self.document.scene(), place)?;
                let count = self.document.scene().lakes.len();
                let mut lake = Lake {
                    id: Id::default(),
                    name: create.name.clone().unwrap_or(match count {
                        0 => "Lake".into(),
                        _ => format!("Lake {}", count + 1),
                    }),
                    place,
                    level: Lake::BRIM,
                };
                let scene = self.document.scene();
                let heights = self.ground.finish(self.gpu, scene).heights();
                let ground = heights.height(place.x, place.y);
                let pool = lake
                    .fill(heights, scene.sea)
                    .filter(|pool| pool.depth > 2.0 * FREE);
                let Some(pool) = pool else {
                    return Err(format!(
                        "no water would stay at {place}, where the ground is {ground:.1} m high: it is not in a hollow. Dig one first, or look for one with find_sites"
                    ));
                };
                lake.level = create.level.unwrap_or(pool.brim - FREE);
                if lake.fill(heights, scene.sea).is_none() {
                    return Err(format!(
                        "level {} is below the ground at {place}, which is {ground:.1} m high",
                        lake.level
                    ));
                }
                let too_high = lake.level > pool.brim;
                let id = self.apply(Command::AddLake(lake))?.unwrap_or_default();
                let mut value = self.lake(id);
                if too_high {
                    value["note"] = format!(
                        "The water only stands {:.1} m high, because it runs over the rim there.",
                        pool.brim
                    )
                    .into();
                }
                Ok(value)
            }
            Edit::CreateRoad(create) => self.create_road(create),
            Edit::CreateRiver(create) => self.create_river(create),
            Edit::CreateWaterfall(create) => self.create_waterfall(create),
            Edit::CreateTown(create) => self.create_town(create),
            Edit::PlaceBuilding(place) => self.place_buildings(place),
            Edit::UpdateObject(update) => {
                let id = Id(update.id);
                let scene = self.document.scene();
                if let Some(road) = scene.road(id).cloned() {
                    return self.update_road(road, update);
                }
                if let Some(river) = scene.river(id).cloned() {
                    return self.update_river(river, update);
                }
                if let Some(fall) = scene.waterfall(id).cloned() {
                    return self.update_waterfall(fall, update);
                }
                if let Some(town) = scene.town(id).cloned() {
                    return self.update_town(town, update);
                }
                if let Some(building) = scene.building(id).cloned() {
                    return self.update_building(building, update);
                }
                if let Some(planting) = scene.planting(id).cloned() {
                    return self.update_planting(planting, update);
                }
                if let Some(object) = scene.object(id).cloned() {
                    return self.update_object(object, update);
                }
                let lake = scene.lake(id).cloned();
                let nothing = || format!("there is no lake, road, town, planting or object {}", update.id);
                let mut lake = lake.ok_or_else(nothing)?;
                if let Some(name) = &update.name {
                    lake.name.clone_from(name);
                }
                if let Some(place) = update.place {
                    lake.place = place.into();
                }
                if let Some(level) = update.level {
                    lake.level = level;
                }
                self.apply(Command::SetLake(lake))?;
                Ok(self.lake(id))
            }
            Edit::DeleteObject(delete) => {
                let (id, scene) = (Id(delete.id), self.document.scene());
                let command = if scene.road(id).is_some() {
                    Command::RemoveRoad(id)
                } else if scene.river(id).is_some() {
                    Command::RemoveRiver(id)
                } else if scene.waterfall(id).is_some() {
                    Command::RemoveWaterfall(id)
                } else if scene.town(id).is_some() {
                    Command::RemoveTown(id)
                } else if scene.building(id).is_some() {
                    Command::RemoveBuilding(id)
                } else if scene.planting(id).is_some() {
                    Command::RemovePlanting(id)
                } else if scene.object(id).is_some() {
                    Command::RemoveObject(id)
                } else if scene.imports.iter().any(|import| import.id == id) {
                    Command::RemoveImport(id)
                } else if scene.lake(id).is_some() {
                    Command::RemoveLake(id)
                } else {
                    return Err(format!(
                        "there is nothing with the ID {} to delete",
                        delete.id
                    ));
                };
                self.apply(command)?;
                Ok(json!({ "deleted": delete.id }))
            }
            Edit::Scatter(scatter) => self.scatter(scatter),
            Edit::PlaceObject(place) => {
                count("objects", place.objects.len(), 1..=256)?;
                let mut placed = Vec::new();
                for (index, new) in place.objects.iter().enumerate() {
                    let scene = self.document.scene();
                    let place = || {
                        inside(scene, new.place.into())?;
                        self.known_asset(&new.asset)?;
                        Ok::<_, String>(new.to_object(|key| asset_name(scene, key)))
                    };
                    let object = place();
                    let made = object.and_then(|object| self.apply(Command::AddObject(object)));
                    let id = made.map_err(|problem| format!("object {index}: {problem}"))?;
                    let object = self.document.scene().object(id.unwrap_or_default());
                    placed.push(describe_object(object.expect("it was just placed")));
                }
                Ok(json!({ "objects": placed }))
            }
            Edit::Environment(set) => {
                if set.sea_level.is_some() && set.no_sea {
                    return Err("sea_level and no_sea contradict each other".into());
                }
                if let Some(sun) = set.sun {
                    self.apply(Command::SetSun(Sun {
                        azimuth: sun.azimuth,
                        elevation: sun.elevation,
                    }))?;
                }
                if set.sea_level.is_some() || set.no_sea {
                    self.apply(Command::SetSea(set.sea_level))?;
                }
                if let Some(clouds) = set.clouds {
                    self.apply(Command::SetClouds(clouds))?;
                }
                let scene = self.document.scene();
                Ok(json!({ "sun": scene.sun, "sea_level": scene.sea, "clouds": scene.clouds }))
            }
        }
    }

    /// Says which assets there are if one is not among them.
    fn known_asset(&self, key: &str) -> Result<(), String> {
        let scene = self.document.scene();
        if scene.has_asset(key) {
            return Ok(());
        }
        let built_in = BUILT_IN.iter().map(|asset| asset.key);
        let imported = scene.imports.iter().map(|import| import.key.as_str());
        let keys: Vec<&str> = built_in.chain(imported).collect();
        Err(format!(
            "there is no asset {key}. There are: {}",
            keys.join(", ")
        ))
    }

    fn scatter(&mut self, scatter: &Scatter) -> Result<Value, String> {
        for part in &scatter.assets {
            self.known_asset(&part.asset)?;
        }
        let scene = self.document.scene();
        let planting = scatter.to_planting(|key| asset_name(scene, key))?;
        let id = self.apply(Command::AddPlanting(planting))?;
        Ok(self.planting(id.unwrap_or_default()))
    }

    /// The land as it is now, for planning roads.
    fn land(&mut self) -> Land<'_> {
        let scene = self.document.scene();
        self.ground.finish(self.gpu, scene);
        Land {
            heights: self.ground.heights(),
            sea: scene.sea,
            pools: self.ground.pools(),
            roads: self.ground.network(),
        }
    }

    fn create_road(&mut self, create: &CreateRoad) -> Result<Value, String> {
        let kind: RoadKind = create.kind.map_or(RoadKind::Main, Into::into);
        let mut wishes = Wishes::of(kind);
        if let Some(width) = create.width {
            within("width", width, 2.5..=40.0)?;
            wishes.width = width;
        }
        if let Some(steepest) = create.steepest {
            within("steepest", steepest, 0.01..=0.3)?;
            wishes.steepest = steepest;
        }
        if let Some(raised) = create.raised {
            within("raised", raised, 2.0..=60.0)?;
            (wishes.raised, wishes.clearance) = (true, raised);
        }
        count("through", create.through.len(), 2..=64)?;
        let through: Vec<Vec2> = create.through.iter().map(|&it| it.into()).collect();
        for &place in &through {
            inside(self.document.scene(), place)?;
        }
        let straight = create.route == Some(RouteName::Straight);
        let land = self.land();
        let plan = if straight {
            route::direct(&land, &through, &wishes)?
        } else {
            route::find(&land, &through, &wishes)?
        };
        let scene = self.document.scene();
        let mut road = Road::new(kind, plan.points.clone());
        road.width = wishes.width;
        if let Some(wear) = create.wear {
            within("wear", wear, 0.0..=1.0)?;
            road.wear = wear;
        }
        road.lines = create.lines.map_or(road.lines, Into::into);
        if let Some(look) = &create.look {
            dress(&mut road, look)?;
        }
        let same = scene.roads.iter().filter(|it| it.kind == kind).count();
        road.name = create.name.clone().unwrap_or_else(|| match same {
            0 => kind.label().into(),
            _ => format!("{} {}", kind.label(), same + 1),
        });
        let id = self.apply(Command::AddRoad(road))?.unwrap_or_default();
        let road = self.document.scene().road(id).expect("it was just built");
        let mut value = json!({ "road": describe_road(road) });
        value["built"] = describe_plan(&plan);
        if plan.steepest > 1.05 * wishes.steepest {
            value["note"] = format!(
                "Its ends lie so far apart in height that it has to rise {:.1} m on 100 m.",
                plan.steepest * 100.0
            )
            .into();
        }
        Ok(value)
    }

    fn create_river(&mut self, create: &CreateRiver) -> Result<Value, String> {
        count("through", create.through.len(), 1..=64)?;
        let through: Vec<Vec2> = create.through.iter().map(|&it| it.into()).collect();
        for &place in &through {
            inside(self.document.scene(), place)?;
        }
        let land = self.land();
        let points = match through[..] {
            [source] => route::trace_river(&land, source)?,
            _ => route::river_through(&land, &through)?,
        };
        let mut river = River::new(points);
        if let Some(widths) = create.widths {
            river.widths = widths;
        }
        river.depth = create.depth.unwrap_or(0.5 + 0.08 * river.widths[1]);
        let count = self.document.scene().rivers.len();
        river.name = create.name.clone().unwrap_or_else(|| match count {
            0 => "River".into(),
            _ => format!("River {}", count + 1),
        });
        let id = self.apply(Command::AddRiver(river))?.unwrap_or_default();
        let river = self.document.scene().river(id).expect("it was just made");
        Ok(json!({ "river": describe_river(river) }))
    }

    fn create_waterfall(&mut self, create: &CreateWaterfall) -> Result<Value, String> {
        let place = Vec2::from(create.place);
        inside(self.document.scene(), place)?;
        let land = self.land();
        let top = land.heights.height(place.x, place.y);
        // Downhill if nobody says otherwise.
        let down = -land.heights.rise(place.x, place.y);
        let bearing = create
            .bearing
            .unwrap_or_else(|| down.x.atan2(-down.y).to_degrees().rem_euclid(360.0));
        let mut fall = Waterfall::new(place, top, bearing);
        fall.height = create.height.unwrap_or(fall.height);
        fall.width = create.width.unwrap_or(fall.width);
        fall.flow = create.flow.unwrap_or(fall.flow);
        fall.turbulence = create.turbulence.unwrap_or(fall.turbulence);
        let count = self.document.scene().waterfalls.len();
        fall.name = create.name.clone().unwrap_or_else(|| match count {
            0 => "Waterfall".into(),
            _ => format!("Waterfall {}", count + 1),
        });
        let (pool, radius) = fall.pool();
        let ahead = fall.ahead();
        let river_below = create.river_below != Some(false);
        let below = if river_below {
            let start = pool + ahead * (radius + 2.0);
            inside(self.document.scene(), start)?;
            let points = route::trace_river(&self.land(), start)?;
            let mut river = River::new(points);
            river.widths = [0.6 * fall.width, 1.5 * fall.width];
            river.name = format!("Below {}", fall.name);
            Some(river)
        } else {
            None
        };
        let id = self.apply(Command::AddWaterfall(fall))?.unwrap_or_default();
        let mut value = json!({});
        if let Some(river) = below {
            let river = self.apply(Command::AddRiver(river))?.unwrap_or_default();
            let river = self
                .document
                .scene()
                .river(river)
                .expect("it was just made");
            value["river_below"] = describe_river(river);
        }
        let fall = self
            .document
            .scene()
            .waterfall(id)
            .expect("it was just made");
        value["waterfall"] = describe_waterfall(fall);
        Ok(value)
    }

    fn update_river(&mut self, mut river: River, update: &UpdateObject) -> Result<Value, String> {
        if update.place.is_some() || update.pose.is_some() || update.assets.is_some() {
            return Err(format!(
                "{} is a river. It has a name, visible, and water with widths and depth",
                river.id.0
            ));
        }
        if let Some(name) = &update.name {
            river.name.clone_from(name);
        }
        river.visible = update.visible.unwrap_or(river.visible);
        if let Some(water) = &update.water {
            river.widths = water.widths.unwrap_or(river.widths);
            river.depth = water.depth.unwrap_or(river.depth);
        }
        let id = river.id;
        self.apply(Command::SetRiver(river))?;
        let river = self.document.scene().river(id).expect("it is there");
        Ok(json!({ "river": describe_river(river) }))
    }

    fn update_waterfall(
        &mut self,
        mut fall: Waterfall,
        update: &UpdateObject,
    ) -> Result<Value, String> {
        if update.pose.is_some() || update.assets.is_some() || update.settings.is_some() {
            return Err(format!(
                "{} is a waterfall. It has a name, a place, visible, and water with height, width, flow, turbulence and bearing",
                fall.id.0
            ));
        }
        if let Some(name) = &update.name {
            fall.name.clone_from(name);
        }
        if let Some(place) = update.place {
            fall.lip = place.into();
            fall.top = self.land().heights.height(fall.lip.x, fall.lip.y);
        }
        fall.visible = update.visible.unwrap_or(fall.visible);
        if let Some(water) = &update.water {
            fall.height = water.height.unwrap_or(fall.height);
            fall.width = water.width.unwrap_or(fall.width);
            fall.flow = water.flow.unwrap_or(fall.flow);
            fall.turbulence = water.turbulence.unwrap_or(fall.turbulence);
            fall.bearing = water.bearing.unwrap_or(fall.bearing);
        }
        let id = fall.id;
        self.apply(Command::SetWaterfall(fall))?;
        let fall = self.document.scene().waterfall(id).expect("it is there");
        Ok(json!({ "waterfall": describe_waterfall(fall) }))
    }

    fn update_road(&mut self, mut road: Road, update: &UpdateObject) -> Result<Value, String> {
        let foreign = update.place.is_some()
            || update.level.is_some()
            || update.pose.is_some()
            || update.settings.is_some()
            || update.assets.is_some();
        if foreign {
            return Err(format!(
                "{} is a road. It has a name, a width, wear, lines, look, visible and follow_ground",
                road.id.0
            ));
        }
        if let Some(name) = &update.name {
            road.name.clone_from(name);
        }
        road.width = update.width.unwrap_or(road.width);
        road.wear = update.wear.unwrap_or(road.wear);
        road.lines = update.lines.map_or(road.lines, Into::into);
        if let Some(look) = &update.look {
            dress(&mut road, look)?;
        }
        road.visible = update.visible.unwrap_or(road.visible);
        let mut value = json!({});
        if update.follow_ground == Some(true) {
            let mut wishes = Wishes::of(road.kind);
            wishes.width = road.width;
            // Without itself, or it would follow its own cut.
            let mut others = self.document.scene().clone();
            others.roads.retain(|it| it.id != road.id);
            let bare = Network::new(&others.roads, others.size);
            let land = Land {
                roads: &bare,
                ..self.land()
            };
            let plan = route::follow_ground(&land, &road, &wishes)?;
            value["built"] = describe_plan(&plan);
            road.points = plan.points;
        }
        let id = road.id;
        self.apply(Command::SetRoad(road))?;
        value["road"] = describe_road(self.document.scene().road(id).expect("it is there"));
        Ok(value)
    }

    fn create_town(&mut self, create: &CreateTown) -> Result<Value, String> {
        const USUAL: f32 = 300.0;
        let centre: Vec2 = create.centre.into();
        let scene = self.document.scene();
        inside(scene, centre)?;
        let count = scene.towns.len();
        let name = create.name.clone().unwrap_or_else(|| match count {
            0 => "Town".into(),
            _ => format!("Town {}", count + 1),
        });
        let mut town = Town {
            seed: count as u32 + 1,
            ..Town::new(&name, centre, USUAL)
        };
        if let Some(settings) = &create.settings {
            settings.change(&mut town);
        }
        let id = self.apply(Command::AddTown(town))?.unwrap_or_default();
        Ok(self.town(id))
    }

    fn update_town(&mut self, mut town: Town, update: &UpdateObject) -> Result<Value, String> {
        let foreign = update.level.is_some()
            || update.pose.is_some()
            || update.settings.is_some()
            || update.building.is_some();
        if foreign {
            return Err(format!(
                "{} is a town. It has a name, a place, visible, and settings in `town`",
                town.id.0
            ));
        }
        if let Some(name) = &update.name {
            town.name.clone_from(name);
        }
        if let Some(place) = update.place {
            inside(self.document.scene(), place.into())?;
            town.centre = place.into();
        }
        town.visible = update.visible.unwrap_or(town.visible);
        if let Some(settings) = &update.town {
            settings.change(&mut town);
        }
        let id = town.id;
        self.apply(Command::SetTown(town))?;
        Ok(self.town(id))
    }

    /// A town, and what was built there.
    fn town(&mut self, id: Id) -> Value {
        let scene = self.document.scene();
        let town = scene.town(id).expect("it was just made or changed");
        let mut value = json!({ "town": describe_town(town) });
        self.ground.finish(self.gpu, scene);
        let ground = &*self.ground;
        let settled = Settled::new(scene, ground.network(), ground.heights(), ground.pools());
        let mut built = serde_json::Map::new();
        for kind in BuildingKind::ALL {
            let own = |lot: &&studio_render::Lot| lot.owner == id && lot.kind == kind;
            let count = settled.lots.iter().filter(own).count();
            if count > 0 {
                let name = serde_json::to_value(kind).unwrap_or_default();
                built.insert(name.as_str().unwrap_or_default().into(), count.into());
            }
        }
        value["buildings"] = settled.counts.get(&id).copied().unwrap_or(0).into();
        let within = |it: &&studio_core::Pathway| town.centre.distance(it.points[0].0) < town.radius;
        let steps = settled.paths.iter().filter(within).flat_map(|it| it.points.windows(2));
        let metres: f32 = steps.map(|it| it[0].0.distance(it[1].0)).sum();
        value["paths_m"] = (metres.round() as u32).into();
        if built.is_empty() && town.visible && town.density > 0.0 {
            value["note"] = "Nothing was built. Houses line streets, lanes and main roads on fairly level, dry ground, so build roads there with create_road first.".into();
        }
        value["built"] = Value::Object(built);
        value
    }

    fn place_buildings(&mut self, place: &PlaceBuilding) -> Result<Value, String> {
        count("buildings", place.buildings.len(), 1..=64)?;
        let scene = self.document.scene();
        self.ground.finish(self.gpu, scene);
        let mut placed = Vec::new();
        for (index, new) in place.buildings.iter().enumerate() {
            let scene = self.document.scene();
            let (kind, at): (BuildingKind, Vec2) = (new.kind.into(), new.place.into());
            inside(scene, at).map_err(|problem| format!("building {index}: {problem}"))?;
            let facing = facing_road(self.ground.network(), kind, at);
            let seed = scene.buildings.len() as u32 + 1;
            let mut building = Building::new(kind, at, facing, seed);
            if let Some(name) = &new.name {
                building.name.clone_from(name);
            }
            if let Some(pose) = &new.pose {
                pose.change(&mut building);
            }
            let made = self.apply(Command::AddBuilding(building));
            let id = made.map_err(|problem| format!("building {index}: {problem}"))?;
            let building = self.document.scene().building(id.unwrap_or_default());
            placed.push(describe_building(building.expect("it was just placed")));
        }
        Ok(json!({ "buildings": placed }))
    }

    fn update_building(
        &mut self,
        mut building: Building,
        update: &UpdateObject,
    ) -> Result<Value, String> {
        let foreign = update.level.is_some()
            || update.pose.is_some()
            || update.settings.is_some()
            || update.town.is_some();
        if foreign {
            return Err(format!(
                "{} is a building. It has a name, a place, and facing, width, depth and seed in `building`",
                building.id.0
            ));
        }
        if let Some(name) = &update.name {
            building.name.clone_from(name);
        }
        if let Some(place) = update.place {
            inside(self.document.scene(), place.into())?;
            building.place = place.into();
        }
        if let Some(pose) = &update.building {
            pose.change(&mut building);
        }
        let value = describe_building(&building);
        self.apply(Command::SetBuilding(building))?;
        Ok(json!({ "building": value }))
    }

    fn update_planting(
        &mut self,
        mut planting: Planting,
        update: &UpdateObject,
    ) -> Result<Value, String> {
        if update.place.is_some() || update.level.is_some() || update.pose.is_some() {
            return Err(format!(
                "{} is a planting. It has no place, level or pose, only rules in `settings`",
                planting.id.0
            ));
        }
        if let Some(name) = &update.name {
            planting.name.clone_from(name);
        }
        if let Some(assets) = &update.assets {
            for part in assets {
                self.known_asset(&part.asset)?;
            }
            replace_assets(&mut planting, assets);
        }
        if let Some(settings) = &update.settings {
            settings.change(&mut planting);
        }
        planting.visible = update.visible.unwrap_or(planting.visible);
        let id = planting.id;
        self.apply(Command::SetPlanting(planting))?;
        Ok(self.planting(id))
    }

    fn update_object(
        &mut self,
        mut object: Object,
        update: &UpdateObject,
    ) -> Result<Value, String> {
        if update.level.is_some() || update.settings.is_some() || update.assets.is_some() {
            return Err(format!(
                "{} is an object. It has no level, settings or assets, only a place and a pose",
                object.id.0
            ));
        }
        if let Some(name) = &update.name {
            object.name.clone_from(name);
        }
        if let Some(place) = update.place {
            inside(self.document.scene(), place.into())?;
            object.place = place.into();
        }
        if let Some(pose) = &update.pose {
            pose.change(&mut object);
        }
        let value = describe_object(&object);
        self.apply(Command::SetObject(object))?;
        Ok(json!({ "object": value }))
    }

    /// A planting, and about how many there are of it.
    fn planting(&mut self, id: Id) -> Value {
        let scene = self.document.scene();
        let planting = scene.planting(id).expect("it was just made or changed");
        let mut value = json!({ "planting": describe_planting(planting) });
        self.ground.finish(self.gpu, scene);
        let world = World {
            scene,
            terrain: self.ground.shown(),
            heights: self.ground.heights(),
            pools: self.ground.pools(),
            roads: self.ground.network(),
            revision: self.ground.revision(),
        };
        let census = self.renderer.census(self.gpu, world);
        if let Some((_, count)) = census.into_iter().find(|(own, _)| *own == id) {
            value["about"] = json!(count);
            if count == 0 && planting.map().is_none() {
                value["note"] = "Its rules accept no ground at all. Check the heights and slopes there with query_terrain.".into();
            }
        }
        value
    }

    fn lake(&mut self, id: Id) -> Value {
        let scene = self.document.scene();
        self.ground.finish(self.gpu, scene);
        let lake = scene.lake(id).expect("it was just made or changed");
        json!({ "lake": describe_lake(lake, self.ground) })
    }

    fn change_layer(&mut self, change: &LayerChange) -> Result<Value, String> {
        let (id, did) = match change {
            LayerChange::Add(add) => {
                let layer = add.to_layer()?;
                let position = add.position;
                (self.apply(Command::AddLayer { layer, position })?, "added")
            }
            LayerChange::Update(update) => {
                let mut layer = self.layer(update.id)?.clone();
                update.change(&mut layer)?;
                (self.apply(Command::SetLayer(layer))?, "changed")
            }
            LayerChange::Move { id, position } => {
                let (id, position) = (Id(*id), *position);
                (self.apply(Command::MoveLayer { id, position })?, "moved")
            }
            LayerChange::Remove { id } => {
                let name = self.layer(*id)?.name.clone();
                self.apply(Command::RemoveLayer(Id(*id)))?;
                return Ok(json!({ "id": id, "name": name, "did": "removed" }));
            }
        };
        let id = id.unwrap_or_default();
        let layers = &self.document.scene().layers;
        let position = layers.iter().position(|layer| layer.id == id).unwrap_or(0);
        let name = &layers[position].name;
        Ok(json!({ "id": id, "name": name, "position": position, "did": did }))
    }

    fn sculpt(&mut self, it: &studio_mcp::Sculpt) -> Result<Value, String> {
        let path = check_path(self.document.scene(), &it.path)?;
        within("radius", it.radius, 2.0..=2000.0)?;
        let touch = Touch {
            path: &path,
            radius: it.radius,
            softness: it.softness.unwrap_or(0.8),
        };
        within("softness", touch.softness, 0.0..=1.0)?;
        let share = it.share.unwrap_or(1.0);
        within("share", share, 0.0..=1.0)?;
        let metres = || {
            let metres = it.metres.ok_or("raise, lower and stamp need metres")?;
            within("metres", metres, 0.0..=2000.0)?;
            Ok::<f32, String>(metres)
        };

        let scene = self.document.scene();
        let layer = match it.layer {
            Some(id) => Some(self.layer(id)?),
            None => sculpting_layer(self.document, None),
        };
        let id = layer.map(|layer| layer.id);
        let blank = Raster::new(scene.resolution() as usize);
        let map = match layer {
            Some(layer) => {
                let map = layer.map(Canvas::Ground);
                map.ok_or_else(|| format!("layer {} is not for sculpting", layer.id.0))?
            }
            None => &blank,
        };
        let mut stroke = Stroke::new(map, scene.size);
        let ground = self.ground.finish(self.gpu, scene).heights();
        match it.tool {
            SculptTool::Raise => stroke.lift(ground, &touch, metres()?),
            SculptTool::Lower => stroke.lift(ground, &touch, -metres()?),
            // About as much as holding the brush still for a second.
            SculptTool::Smooth => (0..6).for_each(|_| stroke.smooth(ground, &touch, share)),
            SculptTool::Flatten => {
                let start = path[0];
                let height = it.height.unwrap_or_else(|| ground.height(start.x, start.y));
                within("height", height, -1000.0..=4000.0)?;
                stroke.flatten(ground, &touch, height, share);
            }
            SculptTool::Stamp => {
                let stamp = match it.stamp.ok_or("stamp needs a shape in `stamp`")? {
                    StampName::Peak => Stamp::Peak,
                    StampName::Hill => Stamp::Hill,
                    StampName::Ridge => Stamp::Ridge,
                    StampName::Mesa => Stamp::Mesa,
                    StampName::Crater => Stamp::Crater,
                    StampName::Crags => Stamp::Crags,
                };
                let shape = stamp.shape(self.gpu);
                let first = Touch {
                    path: &path[..1],
                    ..touch
                };
                stroke.stamp(&shape, &first, it.turn.unwrap_or(0.0), metres()?);
            }
        }
        let map = stroke.map().clone().into();
        let command = match id {
            Some(id) => Command::Paint {
                id,
                on: Canvas::Ground,
                map,
            },
            None => Command::AddLayer {
                layer: Layer::new(LayerKind::Sculpt(studio_core::Sculpt { map })),
                position: None,
            },
        };
        let id = self.apply(command)?;
        Ok(json!({ "layer": id }))
    }

    fn set_materials(&mut self, it: &SetMaterials) -> Result<Value, String> {
        let scene = self.document.scene();
        let mut materials = Vec::with_capacity(it.materials.len());
        for (index, spec) in it.materials.iter().enumerate() {
            let mut material = match spec.id {
                Some(id) => scene
                    .material(Id(id))
                    .cloned()
                    .ok_or_else(|| format!("material {index}: there is no material {id}"))?,
                None => Material::new(spec.look.look()),
            };
            material.look = spec.look.look();
            if let Some(name) = &spec.name {
                material.name.clone_from(name);
            }
            if let Some(visible) = spec.visible {
                material.visible = visible;
            }
            if let Some(coverage) = spec.coverage {
                material.coverage = coverage;
            }
            if let Some(rules) = &spec.rules {
                material.rules = rules.iter().map(studio_mcp::Rule::to_rule).collect();
            }
            materials.push(material);
        }
        self.apply(Command::SetMaterials(materials))?;
        let scene = self.document.scene();
        let all = scene.materials.iter().map(describe_material);
        Ok(json!({ "materials_from_bottom_to_top": all.collect::<Vec<_>>() }))
    }

    fn paint_mask(&mut self, it: &PaintMask) -> Result<Value, String> {
        let path = check_path(self.document.scene(), &it.path)?;
        within("radius", it.radius, 2.0..=2000.0)?;
        let touch = Touch {
            path: &path,
            radius: it.radius,
            softness: it.softness.unwrap_or(0.8),
        };
        within("softness", touch.softness, 0.0..=1.0)?;
        let value = it.value.unwrap_or(1.0);
        within("value", value, 0.0..=1.0)?;
        let id = Id(it.layer);
        let is_new = self.document.scene().map(id, Canvas::Mask).is_none();
        if is_new {
            let rule = MaskRule::new(MaskBy::Painted);
            let command = match self.document.scene().planting(id).cloned() {
                Some(mut planting) => {
                    planting.mask.push(rule);
                    Command::SetPlanting(planting)
                }
                None => {
                    let mut layer = self.layer(it.layer)?.clone();
                    layer.mask.push(rule);
                    Command::SetLayer(layer)
                }
            };
            self.apply(command)?;
        }
        let scene = self.document.scene();
        let size = scene.size;
        let blank = Raster::new(scene.resolution() as usize);
        let painted = scene.map(id, Canvas::Mask);
        let mut map = match painted {
            // A material gets its map when it is first painted.
            Some(map) if !it.clear_first && map.side() > 0 => (**map).clone(),
            _ => blank,
        };
        touch.press(&mut map, size, |_, weight, old| {
            old + (value - old) * weight
        });
        self.apply(Command::Paint {
            id,
            on: Canvas::Mask,
            map: map.into(),
        })?;
        let mut result = json!({ "layer": it.layer });
        if is_new {
            result["note"] =
                "It has a painted rule now, so it applies only where it is painted.".into();
        }
        Ok(result)
    }
}

/// Finds a file in the folders that an AI may read from, and nowhere else.
fn find_file(folders: &[PathBuf], name: &str) -> Result<PathBuf, String> {
    for folder in folders {
        // Links and `..` are followed before comparing.
        let (Ok(folder), Ok(path)) = (folder.canonicalize(), folder.join(name).canonicalize())
        else {
            continue;
        };
        if path.starts_with(&folder) && path.is_file() {
            return Ok(path);
        }
    }
    let folders: Vec<_> = folders.iter().map(|it| it.display().to_string()).collect();
    Err(format!(
        "there is no file {name} in {}",
        folders.join(" or ")
    ))
}

fn name_of(edit: &Edit) -> &'static str {
    match edit {
        Edit::Layers(_) => "Change layers by AI",
        Edit::Sculpt(_) => "Sculpt by AI",
        Edit::PaintMask(_) => "Paint a mask by AI",
        Edit::ImportHeightmap(_) => "Import a heightmap by AI",
        Edit::CreateLake(_) => "Add a lake by AI",
        Edit::CreateRoad(_) => "Build a road by AI",
        Edit::CreateRiver(_) => "Add a river by AI",
        Edit::CreateWaterfall(_) => "Add a waterfall by AI",
        Edit::CreateTown(_) => "Build a town by AI",
        Edit::PlaceBuilding(_) => "Place buildings by AI",
        Edit::UpdateObject(_) => "Change something by AI",
        Edit::DeleteObject(_) => "Delete something by AI",
        Edit::Scatter(_) => "Add plants or rocks by AI",
        Edit::PlaceObject(_) => "Place objects by AI",
        Edit::Environment(_) => "Change sun and sea by AI",
        Edit::Materials(_) => "Change materials by AI",
    }
}

/// What the user reads while an AI works.
pub fn news(call: &Call) -> &'static str {
    match call {
        Call::GetScene
        | Call::QueryTerrain(_)
        | Call::FindSites(_)
        | Call::ListAssets
        | Call::ListProjects => "AI: looking around",
        Call::Export(_) => "AI: exporting",
        Call::ImportAsset(_) => "AI: importing a model",
        Call::Edit(Edit::Scatter(_)) => "AI: planting",
        Call::Edit(Edit::PlaceObject(_)) => "AI: placing objects",
        Call::CaptureView(_) => "AI: taking a picture",
        Call::Edit(Edit::Layers(_)) => "AI: changing layers",
        Call::Edit(Edit::Sculpt(_)) => "AI: sculpting",
        Call::Edit(Edit::PaintMask(_)) => "AI: painting a mask",
        Call::Edit(Edit::ImportHeightmap(_)) => "AI: importing a heightmap",
        Call::Edit(Edit::CreateLake(_)) => "AI: filling a lake",
        Call::Edit(Edit::CreateRoad(_)) => "AI: building a road",
        Call::Edit(Edit::CreateRiver(_) | Edit::CreateWaterfall(_)) => "AI: making water flow",
        Call::Edit(Edit::CreateTown(_) | Edit::PlaceBuilding(_)) => "AI: building houses",
        Call::Edit(Edit::UpdateObject(_) | Edit::DeleteObject(_)) => "AI: changing something",
        Call::Edit(Edit::Environment(_)) => "AI: changing sun and sea",
        Call::Edit(Edit::Materials(_)) => "AI: changing what the ground is made of",
        Call::Batch(_) => "AI: making several changes",
        Call::Undo(_) | Call::Redo(_) => "AI: undoing or redoing",
        Call::NewProject(_) | Call::OpenProject(_) => "AI: opening a project",
        Call::SaveProject(_) => "AI: saving the project",
    }
}

/// The projects in the user's folder for them.
fn project_names() -> Vec<String> {
    let folders = projects_folder().and_then(|folder| folder.read_dir().ok());
    let folders = folders.into_iter().flatten().flatten();
    let mut names: Vec<String> = folders
        .filter(|folder| project::is_project(&folder.path()))
        .filter_map(|folder| folder.file_name().into_string().ok())
        .collect();
    names.sort();
    names
}

fn describe_layer(layer: &Layer, scene: &Scene) -> Value {
    let mut value = layer_to_json(layer);
    let painted = |canvas| {
        let area = layer.map(canvas)?.painted();
        let spacing = scene.size / (scene.resolution() - 1) as f32;
        let place = |at: usize| at as f32 * spacing - 0.5 * scene.size;
        Some(area.map_or(Value::Null, |area| {
            bounds_to_json(&Bounds {
                west: place(area.low[0]),
                north: place(area.low[1]),
                east: place(area.high[0] - 1),
                south: place(area.high[1] - 1),
            })
        }))
    };
    for (canvas, key) in [
        (Canvas::Ground, "sculpted_within"),
        (Canvas::Mask, "mask_painted_within"),
    ] {
        if let Some(area) = painted(canvas) {
            value[key] = area;
        }
    }
    if let LayerKind::Heightmap(heightmap) = &layer.kind {
        let picture = &heightmap.picture;
        value["picture"] = json!({ "width": picture.width, "height": picture.height });
    }
    value
}

fn describe_material(material: &Material) -> Value {
    json!({
        "id": material.id,
        "name": material.name,
        "look": studio_mcp::look_name(material.look),
        "visible": material.visible,
        "coverage": material.coverage,
        "rules": material.rules.iter().map(describe_rule).collect::<Vec<_>>(),
        "painted": material.paint.painted().is_some(),
    })
}

/// A rule with only what means something for its kind.
fn describe_rule(rule: &MaskRule) -> Value {
    let mut value = serde_json::to_value(rule).expect("a rule is plain data");
    let mut known: Vec<String> = vec!["by".into(), "invert".into()];
    let mut own = rule.clone();
    known.extend(own.settings().iter().map(|it| it.name.to_lowercase()));
    if let Value::Object(value) = &mut value {
        value.retain(|key, _| known.contains(key));
    }
    value
}

fn describe_planting(planting: &Planting) -> Value {
    let assets = planting.mix.iter();
    let assets = assets.map(|it| json!({ "asset": it.asset, "share": it.share }));
    let rules = planting.mask.iter().map(|rule| {
        let mut value = serde_json::to_value(rule).expect("a rule is plain data");
        // Only what means something for this kind of rule.
        let mut known: Vec<String> = vec!["by".into(), "invert".into()];
        let mut own = rule.clone();
        known.extend(own.settings().iter().map(|it| it.name.to_lowercase()));
        if let Value::Object(value) = &mut value {
            value.retain(|key, _| known.contains(key));
        }
        value
    });
    json!({
        "id": planting.id,
        "name": planting.name,
        "visible": planting.visible,
        "assets": assets.collect::<Vec<_>>(),
        "settings": {
            "density": planting.density,
            "smallest": planting.smallest,
            "largest": planting.largest,
            "lean": planting.lean,
            "sink": planting.sink,
            "seed": planting.seed,
            "rules": rules.collect::<Vec<_>>(),
        },
    })
}

/// What was placed by hand. Long lists help nobody, so only the latest are shown.
fn describe_objects(scene: &Scene) -> Value {
    const SHOWN: usize = 60;
    let latest = scene.objects.iter().rev().take(SHOWN);
    json!({
        "count": scene.objects.len(),
        "latest": latest.map(describe_object).collect::<Vec<_>>(),
    })
}

fn describe_town(town: &Town) -> Value {
    let mut value = json!({
        "id": town.id,
        "name": town.name,
        "centre": town.centre.to_array().map(tenth),
        "radius": town.radius,
        "density": town.density,
        "shops": town.shops,
        "tradition": town.tradition,
        "floors": town.floors,
        "tangle": town.mess,
        "banners": town.signs,
        "alleys": town.alleys,
        "traffic": town.traffic,
        "seed": town.seed,
    });
    if !town.visible {
        value["visible"] = false.into();
    }
    value
}

/// Buildings that were placed one by one. Those of towns are not among them.
fn describe_buildings(scene: &Scene) -> Value {
    const SHOWN: usize = 60;
    let latest = scene.buildings.iter().rev().take(SHOWN);
    json!({
        "count": scene.buildings.len(),
        "latest": latest.map(describe_building).collect::<Vec<_>>(),
    })
}

fn describe_building(building: &Building) -> Value {
    json!({
        "id": building.id,
        "name": building.name,
        "kind": building.kind,
        "place": building.place.to_array().map(tenth),
        "facing": tenth(building.facing),
        "width": building.width,
        "depth": building.depth,
        "seed": building.seed,
    })
}

/// Gives a road what an AI tool wants it to look like.
fn dress(road: &mut Road, look: &RoadLook) -> Result<(), String> {
    if let Some(sidewalk) = look.sidewalk {
        road.pavement = Some(sidewalk.into());
    }
    road.surface = look.surface.map_or(road.surface, Into::into);
    if let Some(trees) = look.trees {
        road.trees = Some(trees.into());
    }
    if let Some(median) = look.median {
        within("median", median, 0.0..=8.0)?;
        road.median = median;
        if median > 0.0 && road.middle() == 0.0 {
            return Err(format!(
                "a planted middle of {median} m does not fit into a {} that is {} m wide: both directions need 2.8 m, and highways and lanes have none",
                road.kind.label().to_lowercase(),
                road.width,
            ));
        }
    }
    Ok(())
}

fn describe_road(road: &Road) -> Value {
    let course = road.course();
    let ends = |index: usize| road.points[index].place.to_array().map(tenth);
    let kind = serde_json::to_value(road.kind).unwrap_or_default();
    let mut value = json!({
        "id": road.id,
        "name": road.name,
        "kind": kind,
        "width": road.width,
        "lines": road.lines,
        "look": { "sidewalk": road.pavement(), "surface": road.surface, "median": road.middle(), "trees": road.trees() },
        "length": course.length.round(),
        "from": ends(0),
        "to": ends(road.points.len() - 1),
    });
    if !road.visible {
        value["visible"] = false.into();
    }
    let bridges = road.points.iter().filter(|point| point.bridge).count();
    if bridges > 0 {
        value["on_pillars_after_points"] = bridges.into();
    }
    value
}

fn describe_river(river: &River) -> Value {
    let course = river.course();
    let ends = |index: usize| river.points[index].place.to_array().map(tenth);
    let last = river.points.len() - 1;
    json!({
        "id": river.id,
        "name": river.name,
        "widths": river.widths,
        "depth": river.depth,
        "length": course.length.round(),
        "from": ends(0),
        "to": ends(last),
        "falls_from": tenth(river.points[0].height),
        "to_height": tenth(river.points[last].height),
    })
}

fn describe_waterfall(fall: &Waterfall) -> Value {
    json!({
        "id": fall.id,
        "name": fall.name,
        "place": fall.lip.to_array().map(tenth),
        "top": tenth(fall.top),
        "bearing": tenth(fall.bearing),
        "height": fall.height,
        "width": fall.width,
        "flow": fall.flow,
        "turbulence": fall.turbulence,
    })
}

fn describe_plan(plan: &route::Plan) -> Value {
    json!({
        "steepest_percent": tenth(plan.steepest * 100.0),
        "tightest_bend_m": plan.tightest.round(),
        "deepest_cut_m": tenth(plan.deepest_cut),
        "highest_fill_m": tenth(plan.highest_fill),
        "bridges_m": plan.bridges.iter().map(|it| it.round()).collect::<Vec<_>>(),
    })
}

fn describe_object(object: &Object) -> Value {
    json!({
        "id": object.id,
        "name": object.name,
        "asset": object.asset,
        "place": object.place.to_array().map(tenth),
        "pose": {
            "above": tenth(object.above),
            "turn": object.turn.y,
            "nod": object.turn.x,
            "roll": object.turn.z,
            "scale": object.scale,
            "form": object.form,
        },
    })
}

fn describe_lake(lake: &Lake, ground: &Ground) -> Value {
    let mut value = json!({
        "id": lake.id,
        "name": lake.name,
        "place": lake.place.to_array().map(tenth),
        "level": tenth(lake.level),
    });
    match ground.pool(lake.id) {
        Some(pool) => {
            value["surface"] = json!(tenth(pool.surface));
            value["depth"] = json!(tenth(pool.depth));
            value["hectares"] = json!(tenth(pool.extent / 10_000.0));
            value["rim"] = json!(tenth(pool.brim));
        }
        None => value["dry"] = true.into(),
    }
    value
}

/// Height of the water over a place, if there is any around.
fn surface(scene: &Scene, ground: &Ground, place: Vec2) -> Option<f32> {
    let covers = |[low, high]: &[Vec2; 2]| place.cmpge(*low).all() && place.cmple(*high).all();
    let mut pools = ground.pools().iter();
    let lake = pools.find(|pool| pool.strips.iter().any(covers));
    lake.map(|pool| pool.surface).or(scene.sea)
}

fn ground_range(heights: &HeightField) -> Value {
    let (lowest, highest) = heights.range();
    json!({ "lowest": tenth(lowest), "highest": tenth(highest) })
}

/// Where the ground is different from before, and by how much.
fn changed(before: &[(f32, f32)], after: &[(f32, f32)], size: f32) -> Value {
    // New heights are never exactly the old ones, so a centimetre doesn't count.
    const NOTHING: f32 = 0.01;
    let side = before.len().isqrt();
    let mut area: Option<[usize; 4]> = None;
    let (mut raised, mut lowered) = (0.0_f32, 0.0_f32);
    for (index, (old, new)) in before.iter().zip(after).enumerate() {
        let (low, high) = (new.0 - old.0, new.1 - old.1);
        if low.abs().max(high.abs()) < NOTHING {
            continue;
        }
        raised = raised.max(low).max(high);
        lowered = lowered.max(-low).max(-high);
        let (x, z) = (index % side, index / side);
        let [west, north, east, south] = area.unwrap_or([x, z, x, z]);
        area = Some([west.min(x), north.min(z), east.max(x), south.max(z)]);
    }
    let Some([west, north, east, south]) = area else {
        return Value::Null;
    };
    let place = |tile: usize| tile as f32 * HeightField::TILE - 0.5 * size;
    let mut value = bounds_to_json(&Bounds {
        west: place(west),
        north: place(north),
        east: place(east + 1),
        south: place(south + 1),
    });
    value["raised_by_up_to"] = json!(tenth(raised));
    value["lowered_by_up_to"] = json!(tenth(lowered));
    value
}

/// What looks like a mistake, in words that say what to do about it.
fn warnings(scene: &Scene, ground: &Ground) -> Vec<String> {
    let mut warnings = Vec::new();
    let heights = ground.heights();
    let (lowest, highest) = heights.range();
    let half = 0.5 * scene.size;
    for layer in &scene.layers {
        let mut kind = layer.kind.clone();
        let points = kind.points();
        let outside = points.iter().all(|(_, at)| at.abs().max_element() > half);
        if !points.is_empty() && outside {
            warnings.push(format!(
                "Layer {} ({}) is placed outside the world, which ends at {half}.",
                layer.id.0, layer.name
            ));
        }
        let unpainted = layer
            .map(Canvas::Mask)
            .is_some_and(|map| map.painted().is_none());
        let inverted = layer
            .mask
            .iter()
            .any(|rule| rule.by == MaskBy::Painted && rule.invert);
        if unpainted && !inverted {
            warnings.push(format!(
                "Layer {} ({}) does nothing until its mask is painted with paint_mask.",
                layer.id.0, layer.name
            ));
        }
    }
    for planting in &scene.plantings {
        let blank = planting.map().is_some_and(|map| map.painted().is_none());
        if blank {
            warnings.push(format!(
                "Planting {} ({}) grows nowhere until it is painted with paint_mask.",
                planting.id.0, planting.name
            ));
        }
    }
    for lake in scene
        .lakes
        .iter()
        .filter(|lake| ground.pool(lake.id).is_none())
    {
        warnings.push(format!(
            "Lake {} ({}) is dry: there is no hollow below its level at its place.",
            lake.id.0, lake.name
        ));
    }
    if let Some(sea) = scene.sea {
        if highest <= sea {
            warnings.push("All of the ground lies below the sea.".into());
        } else if lowest > sea {
            warnings.push("There is a sea, but all of the ground lies above it.".into());
        } else {
            let sides = ["north", "south", "west", "east"];
            let along = (0..=200).map(|step| (step as f32 / 100.0 - 1.0) * half);
            let shores: Vec<&str> = sides
                .into_iter()
                .filter(|side| {
                    along.clone().any(|at| {
                        let height = match *side {
                            "north" => heights.height(at, -half),
                            "south" => heights.height(at, half),
                            "west" => heights.height(-half, at),
                            _ => heights.height(half, at),
                        };
                        height > sea
                    })
                })
                .collect();
            if !shores.is_empty() {
                warnings.push(format!(
                    "Land reaches the edge of the world in the {}, where it ends like a wall.",
                    shores.join(", ")
                ));
            }
        }
    }
    warnings
}

fn merge(value: &mut Value, more: Value) {
    if let (Value::Object(value), Value::Object(more)) = (value, more) {
        value.extend(more);
    }
}

fn bounds_to_json(area: &Bounds) -> Value {
    let Bounds {
        west,
        north,
        east,
        south,
    } = *area;
    json!({ "west": west, "north": north, "east": east, "south": south })
}

fn map_size(area: &Bounds, width: Option<u32>, height: Option<u32>) -> UVec2 {
    let aspect = (area.east - area.west) / (area.south - area.north);
    // Pixels are square, so one side follows from the other.
    let width = match (width, height) {
        (Some(width), _) => width as f32,
        (None, Some(height)) => height as f32 * aspect,
        (None, None) => 900.0 * aspect.min(1.0),
    };
    let size = vec2(width, width / aspect);
    let size = size * (2048.0 / size.max_element()).min(1.0);
    size.round().as_uvec2().max(UVec2::splat(16))
}

/// The part of an area that lies in the world.
fn check_area(scene: &Scene, area: &Bounds) -> Result<Bounds, String> {
    let half = 0.5 * scene.size;
    let area = Bounds {
        west: area.west.max(-half),
        north: area.north.max(-half),
        east: area.east.min(half),
        south: area.south.min(half),
    };
    let (width, height) = (area.east - area.west, area.south - area.north);
    // NaN fails this too.
    if width >= 10.0 && height >= 10.0 && width / height <= 8.0 && height / width <= 8.0 {
        Ok(area)
    } else {
        Err(format!(
            "the area must lie in the world, which goes from {} to {half}, be at least 10 m wide, and not be very long and narrow. West and north are the smaller numbers",
            -half
        ))
    }
}

fn inside(scene: &Scene, place: Vec2) -> Result<(), String> {
    let half = 0.5 * scene.size;
    if place.abs().max_element() <= half {
        Ok(())
    } else {
        Err(format!(
            "{place} lies outside the world, which goes from {} to {half}",
            -half
        ))
    }
}

fn check_path(scene: &Scene, path: &[Point]) -> Result<Vec<Vec2>, String> {
    count("path", path.len(), 1..=512)?;
    let path: Vec<Vec2> = path.iter().map(|&point| point.into()).collect();
    path.iter().try_for_each(|&place| inside(scene, place))?;
    Ok(path)
}

fn within(what: &str, value: f32, limits: RangeInclusive<f32>) -> Result<(), String> {
    if limits.contains(&value) {
        Ok(())
    } else {
        let (low, high) = (limits.start(), limits.end());
        Err(format!(
            "{what} is {value}, but must be from {low} to {high}"
        ))
    }
}

fn count(what: &str, value: usize, limits: RangeInclusive<usize>) -> Result<(), String> {
    if limits.contains(&value) {
        Ok(())
    } else {
        let (low, high) = (limits.start(), limits.end());
        Err(format!("{what}: {value} is not from {low} to {high}"))
    }
}

fn tenth(value: f32) -> f32 {
    (value * 10.0).round() / 10.0
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Rig {
        gpu: Gpu,
        studio: Studio,
        files: Files,
    }

    impl Rig {
        fn new(scene: Scene) -> Self {
            let gpu = Gpu::open().expect("these tests need a GPU");
            let format = wgpu::TextureFormat::Bgra8Unorm;
            Self {
                studio: Studio::new(&gpu, format, scene.clone()),
                files: Files::new(&scene),
                gpu,
            }
        }

        fn reply(&mut self, tool: &str, arguments: Value) -> Reply {
            let mut desk = Desk {
                gpu: &self.gpu,
                studio: &mut self.studio,
                files: &mut self.files,
                asking: false,
            };
            desk.answer(Call::parse(tool, arguments).unwrap())
        }

        #[track_caller]
        fn ok(&mut self, tool: &str, arguments: Value) -> Value {
            let reply = self.reply(tool, arguments);
            assert!(!reply.failed, "{tool}: {}", reply.text);
            serde_json::from_str(&reply.text).unwrap()
        }

        #[track_caller]
        fn refused(&mut self, tool: &str, arguments: Value) -> String {
            let reply = self.reply(tool, arguments);
            assert!(reply.failed, "{tool}: {}", reply.text);
            reply.text
        }

        fn height(&mut self, x: f32, z: f32) -> f64 {
            let found = self.ok("query_terrain", json!({ "points": [[x, z]] }));
            found["places"][0]["height"].as_f64().unwrap()
        }
    }

    fn mountain(x: f32, z: f32) -> Value {
        json!({ "add": {
            "kind": "mountain",
            "name": "Agung",
            "settings": { "centre": [x, z], "radius": 150, "height": 90, "ruggedness": 0 },
        }})
    }

    #[test]
    fn changes_say_what_they_did_and_can_be_undone() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let made = rig.ok(
            "edit_layers",
            json!({ "changes": [mountain(200.0, -100.0)] }),
        );
        let id = made["layers"][0]["id"].as_u64().unwrap();
        assert_eq!(made["ground"]["highest"], 90.0);
        let changed = &made["ground"]["changed"];
        let side = |name: &str| changed[name].as_f64().unwrap();
        assert!((32.0..=64.0).contains(&side("west")) && (48.0..=64.0).contains(&side("south")));
        assert_eq!(changed["raised_by_up_to"], 90.0);
        assert_eq!(made.get("warnings"), None);

        let update =
            json!({ "update": { "id": id, "settings": { "height": 40 }, "strength": 0.5 } });
        let made = rig.ok("edit_layers", json!({ "changes": [update] }));
        assert_eq!(made["ground"]["highest"], 20.0);
        let scene = rig.ok("get_scene", json!({}));
        let layer = &scene["layers_from_bottom_to_top"][0];
        assert_eq!(
            (&layer["name"], &layer["settings"]["height"]),
            (&json!("Agung"), &json!(40.0))
        );
        assert_eq!(scene["next_undo"], "Change layers by AI");

        let undone = rig.ok("undo", json!({ "steps": 5 }));
        assert_eq!(undone["undone"].as_array().unwrap().len(), 2);
        assert_eq!(undone["ground"]["highest"], 0.0);
        assert!(rig.refused("undo", json!({})).contains("nothing to undo"));
        assert_eq!(rig.ok("redo", json!({}))["ground"]["highest"], 90.0);
    }

    #[test]
    fn materials_are_set_found_and_painted() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let low = json!({ "by": "height", "from": -100, "to": 10, "fade": 2 });
        let set = rig.ok(
            "set_materials",
            json!({ "materials": [
                { "look": "grass" },
                { "look": "sand", "name": "Low sand", "rules": [low] },
            ]}),
        );
        let listed = &set["materials_from_bottom_to_top"];
        assert_eq!(listed.as_array().unwrap().len(), 2);
        assert_eq!(listed[1]["look"], "sand");
        // Level ground at 0 m is low enough for sand everywhere.
        let place = rig.ok("query_terrain", json!({ "points": [[100, 100]] }));
        assert_eq!(place["places"][0]["materials_percent"]["Low sand"], 100.0);

        // Paint lies above every rule.
        let grass = listed[0]["id"].clone();
        rig.ok(
            "paint_mask",
            json!({ "layer": grass, "path": [[100, 100]], "radius": 40 }),
        );
        let place = rig.ok("query_terrain", json!({ "points": [[100, 100]] }));
        assert_eq!(place["places"][0]["materials_percent"]["Grass"], 100.0);
        let scene = rig.ok("get_scene", json!({}));
        assert_eq!(scene["materials_from_bottom_to_top"][0]["painted"], true);

        let painted_rule = json!({ "materials": [{ "look": "rock", "rules": [{ "by": "painted" }] }] });
        let refused = rig.refused("set_materials", painted_rule);
        assert!(refused.contains("painted without a rule"), "{refused}");
    }

    #[test]
    fn a_batch_happens_completely_or_not_at_all() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let add =
            json!({ "tool": "edit_layers", "arguments": { "changes": [mountain(0.0, 0.0)] } });
        let flatten = |layer: Value| {
            json!({ "tool": "sculpt", "arguments": {
                "tool": "flatten", "path": [[0, 0]], "radius": 60, "height": 50, "layer": layer,
            }})
        };
        let refused = rig.refused("batch", json!({ "calls": [add, flatten(json!(99))] }));
        assert!(
            refused.contains("call 1") && refused.contains("no layer 99"),
            "{refused}"
        );
        assert!(rig.studio.scene().layers.is_empty());

        // The second change already sees the ground that the first one made.
        rig.ok("batch", json!({ "calls": [add, flatten(Value::Null)] }));
        assert_eq!(rig.height(0.0, 0.0), 50.0);
        assert_eq!(rig.studio.scene().layers.len(), 2);
        rig.ok("undo", json!({}));
        assert!(rig.studio.scene().layers.is_empty());
    }

    #[test]
    fn brushes_and_masks_work_where_they_are_told() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let raise = json!({
            "tool": "raise", "path": [[-100, 0], [100, 0]], "radius": 30, "metres": 12,
        });
        let layer = rig.ok("sculpt", raise)["layer"].clone();
        assert_eq!((rig.height(0.0, 0.0), rig.height(0.0, 40.0)), (12.0, 0.0));
        let stamp = json!({
            "tool": "stamp", "path": [[300, 300]], "radius": 80, "metres": 25, "stamp": "mesa",
        });
        assert_eq!(
            rig.ok("sculpt", stamp)["layer"],
            layer,
            "it stays on one layer"
        );
        assert!(rig.height(300.0, 300.0) > 15.0);
        for wrong in [
            json!({ "tool": "raise", "path": [[0, 0]], "radius": 30 }),
            json!({ "tool": "raise", "path": [[0, 0]], "radius": 9000, "metres": 1 }),
            json!({ "tool": "raise", "path": [[0, 900]], "radius": 30, "metres": 1 }),
            json!({ "tool": "raise", "path": [], "radius": 30, "metres": 1 }),
            json!({ "tool": "stamp", "path": [[0, 0]], "radius": 30, "metres": 1 }),
        ] {
            rig.refused("sculpt", wrong);
        }

        let hills = json!({ "add": {
            "kind": "plateau",
            "settings": { "radius": 400, "height": 70, "ruggedness": 0 },
            "mask": [{ "by": "painted" }],
        }});
        let made = rig.ok("edit_layers", json!({ "changes": [hills] }));
        assert!(made["warnings"][0].as_str().unwrap().contains("paint_mask"));
        let id = made["layers"][0]["id"].clone();
        rig.ok(
            "paint_mask",
            json!({ "layer": id, "path": [[0, -200]], "radius": 40, "softness": 0 }),
        );
        assert_eq!(
            (rig.height(0.0, -200.0), rig.height(0.0, -250.0)),
            (70.0, 0.0)
        );
    }

    #[test]
    fn lakes_need_a_hollow() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let lake = json!({ "place": [50, 60], "name": "Batur" });
        let refused = rig.refused("create_lake", lake.clone());
        assert!(refused.contains("not in a hollow"), "{refused}");
        rig.ok(
            "sculpt",
            json!({ "tool": "lower", "path": [[50, 60]], "radius": 90, "metres": 20 }),
        );
        let hollow = rig.ok("find_sites", json!({ "kind": "hollow" }));
        assert_eq!(hollow["sites"][0]["rim"], 0.0);
        let made = rig.ok("create_lake", lake);
        let id = made["lake"]["id"].clone();
        assert_eq!(
            (&made["lake"]["surface"], &made["lake"]["name"]),
            (&json!(-0.5), &json!("Batur"))
        );
        let place = rig.ok("query_terrain", json!({ "points": [[50, 60]] }));
        assert_eq!(place["places"][0]["under_water"], 19.5);
        let lower = rig.ok("update_object", json!({ "id": id, "level": -8 }));
        assert_eq!(lower["lake"]["depth"], 12.0);
        rig.ok("delete_object", json!({ "id": id }));
        assert!(rig.studio.ground.pools().is_empty());
    }

    #[test]
    fn plants_grow_by_rules_and_objects_stand_where_they_are_put() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let library = studio_assets::library_folder().join(studio_assets::library::FILE);
        let prepared = library.is_file();
        if prepared {
            rig.studio.load_library(&rig.gpu);
        }
        let assets = rig.ok("list_assets", json!({}));
        let keys = assets["assets"].as_array().unwrap().iter();
        let keys: Vec<&str> = keys.map(|it| it["asset"].as_str().unwrap()).collect();
        assert!(keys.contains(&"coconut_palm") && keys.contains(&"mossy_rock"));

        let palms = json!({
            "assets": [{ "asset": "coconut_palm", "share": 3 }, { "asset": "fern" }],
            "name": "Grove",
            "settings": { "density": 40, "rules": [{ "by": "height", "from": -5, "to": 20 }] },
        });
        let made = rig.ok("scatter", palms);
        let id = made["planting"]["id"].clone();
        // 40 on each of the 105 hectares. Without models nothing can be counted.
        if prepared {
            let about = made["about"].as_f64().unwrap();
            assert!((3800.0..4600.0).contains(&about), "{about}");
        }
        let nowhere = json!({ "rules": [{ "by": "height", "from": 500, "to": 900 }] });
        let made = rig.ok("update_object", json!({ "id": id, "settings": nowhere }));
        if prepared {
            assert!(made["note"].as_str().unwrap().contains("no ground at all"));
        }
        assert_eq!(made["planting"]["name"], "Grove");
        let refused = rig.refused("scatter", json!({ "assets": [{ "asset": "oak" }] }));
        assert!(refused.contains("no asset oak") && refused.contains("banana"));
        let wrong = json!({ "id": id, "place": [0, 0] });
        assert!(
            rig.refused("update_object", wrong)
                .contains("is a planting")
        );

        let rocks = json!({ "objects": [
            { "asset": "boulder", "place": [10, 20] },
            { "asset": "boulder", "place": [30, 20], "name": "Big one", "pose": { "scale": 3, "turn": 45 } },
        ]});
        let placed = rig.ok("place_object", rocks);
        let big = &placed["objects"][1];
        assert_eq!(
            (&big["name"], &big["pose"]["scale"]),
            (&json!("Big one"), &json!(3.0))
        );
        let moved = json!({ "id": big["id"], "place": [50, 60], "pose": { "above": 2 } });
        let moved = rig.ok("update_object", moved);
        assert_eq!(moved["object"]["place"], json!([50.0, 60.0]));
        assert_eq!(
            moved["object"]["pose"]["turn"], 45.0,
            "what is left out stays"
        );
        for outside in [
            json!({ "objects": [{ "asset": "boulder", "place": [900, 0] }] }),
            json!({ "objects": [{ "asset": "boulder", "place": [0, 0] }, { "asset": "oak", "place": [0, 0] }] }),
        ] {
            rig.refused("place_object", outside);
        }
        assert_eq!(
            rig.studio.scene().objects.len(),
            2,
            "all of a call or nothing"
        );
        rig.ok("undo", json!({ "steps": 2 }));
        assert!(rig.studio.scene().objects.is_empty());
        rig.ok("delete_object", json!({ "id": id }));
        assert!(rig.studio.scene().plantings.is_empty());
    }

    #[test]
    fn roads_find_their_way_and_can_be_changed() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let hill = json!({ "changes": [{ "add": {
            "kind": "mountain",
            "settings": { "centre": [0, 0], "radius": 400, "height": 90, "ruggedness": 0 },
        }}]});
        rig.ok("edit_layers", hill);
        let made = rig.ok(
            "create_road",
            json!({ "through": [[-450, 0], [0, 0]], "name": "Up the hill" }),
        );
        let road = &made["road"];
        assert_eq!(
            (&road["name"], &road["kind"]),
            (&json!("Up the hill"), &json!("main"))
        );
        let steepest = made["built"]["steepest_percent"].as_f64().unwrap();
        assert!(steepest < 10.6, "{made}");
        assert!(
            road["length"].as_f64().unwrap() > 700.0,
            "it winds up: {made}"
        );
        // The ground has come to meet it at the top.
        let id = road["id"].clone();
        let top = rig.height(0.0, 0.0);
        assert!((80.0..92.0).contains(&top), "{top}");

        let lane = json!({ "through": [[0, 0], [300, 300]], "kind": "lane", "route": "straight" });
        let lane = rig.ok("create_road", lane);
        assert_eq!(lane["road"]["name"], "Lane");
        let wider = json!({ "id": id, "width": 9, "wear": 0.9, "follow_ground": true });
        let changed = rig.ok("update_object", wider);
        assert_eq!(changed["road"]["width"], 9.0);
        let scene = rig.ok("get_scene", json!({}));
        assert_eq!(scene["roads"].as_array().unwrap().len(), 2);
        let wrong = json!({ "id": id, "place": [0, 0] });
        assert!(rig.refused("update_object", wrong).contains("is a road"));
        for wrong in [
            json!({ "through": [[0, 0]] }),
            json!({ "through": [[0, 0], [900, 0]] }),
            json!({ "through": [[0, 0], [10, 0]], "width": 90 }),
        ] {
            rig.refused("create_road", wrong);
        }
        rig.ok("delete_object", json!({ "id": id }));
        assert_eq!(rig.studio.scene().roads.len(), 1);
        rig.ok("undo", json!({ "steps": 4 }));
        assert!(rig.studio.scene().roads.is_empty());
    }

    #[test]
    fn parks_and_monuments_are_built_where_they_are_wanted() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let lane = json!({
            "through": [[-200, 0], [200, 0]], "kind": "lane", "route": "straight", "lines": "none",
            "look": { "surface": "blocks", "trees": "columns" },
        });
        let lane = rig.ok("create_road", lane);
        assert_eq!(lane["road"]["look"]["trees"], "columns", "{lane}");
        let made = rig.ok(
            "place_building",
            json!({ "buildings": [
                { "kind": "monument", "place": [0, -120], "name": "Monumen" },
                { "kind": "park", "place": [0, 0], "pose": { "facing": 180, "width": 380, "depth": 390 } },
                { "kind": "field", "place": [100, 120] },
                { "kind": "office", "place": [-100, 120], "pose": { "width": 60, "depth": 36 } },
            ] }),
        );
        let buildings = made["buildings"].as_array().unwrap();
        assert_eq!((&buildings[0]["name"], &buildings[0]["width"]), (&json!("Monumen"), &json!(132.0)));
        // Benches and lamps stand along the lane, and trees grow around them.
        rig.studio.ground.finish(&rig.gpu, rig.studio.document.scene());
        let ground = &rig.studio.ground;
        let settled = Settled::new(rig.studio.document.scene(), ground.network(), ground.heights(), ground.pools());
        assert!(settled.pieces.len() > 20, "{}", settled.pieces.len());
        for tree in ["column_tree", "round_tree", "frangipani"] {
            assert!(settled.green.iter().any(|it| it.asset == tree), "there is no {tree}");
        }
        // A house is never as wide as a park.
        let wide = json!({ "buildings": [{ "kind": "house", "place": [0, 300], "pose": { "width": 300 } }] });
        rig.refused("place_building", wide);
        let bare = json!({ "id": lane["road"]["id"], "look": { "trees": "none" } });
        assert_eq!(rig.ok("update_object", bare)["road"]["look"]["trees"], "none");
        rig.ok("undo", json!({ "steps": 3 }));
        assert!(rig.studio.scene().buildings.is_empty() && rig.studio.scene().roads.is_empty());
    }

    #[test]
    fn rivers_run_downhill_and_waterfalls_cut_cliffs() {
        let mut rig = Rig::new(Scene::new(1024.0));
        // A slope down to the south, into the sea.
        let slope = json!({ "changes": [{ "add": {
            "kind": "ridge",
            "settings": { "start": [-500, -500], "end": [500, -500], "width": 900, "height": 60, "ruggedness": 0 },
        }}]});
        rig.ok("edit_layers", slope);
        rig.ok("set_environment", json!({ "sea_level": 2 }));
        let made = rig.ok(
            "create_river",
            json!({ "through": [[0, -420]], "name": "Ayung" }),
        );
        let river = &made["river"];
        assert_eq!(river["name"], "Ayung");
        assert!(river["falls_from"].as_f64().unwrap() > river["to_height"].as_f64().unwrap());
        let fall = json!({ "place": [200, -350], "height": 12, "width": 6 });
        let made = rig.ok("create_waterfall", fall);
        let id = made["waterfall"]["id"].clone();
        assert!(
            made["river_below"]["length"].as_f64().unwrap() > 50.0,
            "{made}"
        );
        // The ground falls away below the lip.
        let bearing = made["waterfall"]["bearing"].as_f64().unwrap() as f32;
        let ahead = vec2(bearing.to_radians().sin(), -bearing.to_radians().cos());
        let lip = vec2(200.0, -350.0);
        let below = lip + ahead * 9.0;
        // Measured a little behind the lip, which stands on the edge of the cliff.
        let behind = lip - ahead * 3.0;
        let drop = rig.height(behind.x, behind.y) - rig.height(below.x, below.y);
        assert!(drop > 10.0, "{drop}");
        let changed = rig.ok(
            "update_object",
            json!({ "id": id, "water": { "height": 20, "flow": 0.9 } }),
        );
        assert_eq!(changed["waterfall"]["height"], 20.0);
        let scene = rig.ok("get_scene", json!({}));
        assert_eq!(scene["rivers"].as_array().unwrap().len(), 2);
        rig.ok("delete_object", json!({ "id": id }));
        assert!(rig.studio.scene().waterfalls.is_empty());
        rig.ok("undo", json!({ "steps": 3 }));
        assert!(rig.studio.scene().rivers.len() == 1);
    }

    #[test]
    fn mistakes_come_back_as_warnings() {
        let mut rig = Rig::new(Scene::new(1024.0));
        let made = rig.ok("edit_layers", json!({ "changes": [mountain(2000.0, 0.0)] }));
        assert!(
            made["warnings"][0]
                .as_str()
                .unwrap()
                .contains("outside the world")
        );
        assert_eq!(made["ground"]["changed"], Value::Null);
        rig.ok("undo", json!({}));
        let made = rig.ok("set_environment", json!({ "sea_level": 10 }));
        assert!(
            made["warnings"][0]
                .as_str()
                .unwrap()
                .contains("below the sea")
        );
        rig.ok("edit_layers", json!({ "changes": [mountain(0.0, -512.0)] }));
        let made = rig.ok(
            "set_environment",
            json!({ "sun": { "azimuth": 90, "elevation": 20 } }),
        );
        let warning = made["warnings"][0].as_str().unwrap();
        assert!(
            warning.contains("edge of the world in the north,"),
            "{warning}"
        );
    }

    #[test]
    fn pictures_are_small_files_of_the_right_size() {
        let mut rig = Rig::new(Scene::valley());
        let area = json!({ "west": -500, "east": 500, "north": 0, "south": 500 });
        for (arguments, size) in [
            (json!({}), [900, 900]),
            (
                json!({ "view": "map", "area": area, "width": 600 }),
                [600, 300],
            ),
            (json!({ "view": "overview" }), [960, 600]),
            (
                json!({ "eye": { "x": 0, "z": 0, "above_ground": 5 }, "width": 400, "height": 300 }),
                [400, 300],
            ),
        ] {
            let reply = rig.reply("capture_view", arguments.clone());
            let picture = reply
                .picture
                .unwrap_or_else(|| panic!("{arguments}: {}", reply.text));
            assert!(picture.starts_with(&[0xff, 0xd8]) && picture.len() < 400_000);
            let value: Value = serde_json::from_str(&reply.text).unwrap();
            assert_eq!(
                [&value["width"], &value["height"]],
                size.map(Value::from).each_ref()
            );
        }
        rig.refused("capture_view", json!({ "view": "camera" }));
        rig.refused("capture_view", json!({ "width": 9000 }));
    }

    #[test]
    fn projects_are_saved_under_names_and_never_lost() {
        let mut rig = Rig::new(Scene::new(1024.0));
        rig.ok("edit_layers", json!({ "changes": [mountain(0.0, 0.0)] }));
        let refused = rig.refused("new_project", json!({ "world": "valley" }));
        assert!(refused.contains("unsaved changes"));
        assert!(rig.refused("save_project", json!({})).contains("name"));
        for name in ["", "../outside", "/tmp/outside", ".hidden", "a:b"] {
            rig.refused("save_project", json!({ "name": name }));
        }
        rig.ok("save_project", json!({ "name": "First island" }));
        rig.ok("new_project", json!({ "world": "level", "size": 2048 }));
        assert_eq!(
            rig.ok("list_projects", json!({}))["projects"],
            json!(["First island"])
        );
        rig.refused("save_project", json!({ "name": "First island" }));
        rig.refused("open_project", json!({ "name": "../First island" }));
        let opened = rig.ok("open_project", json!({ "name": "First island" }));
        assert_eq!(opened["ground"]["highest"], 90.0);

        // Files come from the folder of the projects, and from nowhere else.
        let folder = projects_folder().unwrap();
        let raw: Vec<u8> = (0..64_u16 * 64).flat_map(u16::to_le_bytes).collect();
        std::fs::write(folder.join("slope.r16"), &raw).unwrap();
        let outside = std::env::temp_dir().join(format!("outside-{}.r16", std::process::id()));
        std::fs::write(&outside, &raw).unwrap();
        let sneaky = format!("../{}", outside.file_name().unwrap().to_str().unwrap());
        for file in [outside.to_str().unwrap(), &sneaky, "nothing.png"] {
            let refused = rig.refused("import_heightmap", json!({ "file": file }));
            assert!(refused.contains("there is no file"), "{refused}");
        }
        rig.ok(
            "import_heightmap",
            json!({ "file": "slope.r16", "highest": 100 }),
        );
        std::fs::remove_file(outside).unwrap();
        std::fs::remove_dir_all(folder).unwrap();
    }
}
