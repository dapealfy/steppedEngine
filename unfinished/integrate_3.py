# What an AI can do with plants, rocks and models, in the mcp and app crates.
def sub(path, pairs):
    text = open(path).read()
    for old, new in pairs:
        assert text.count(old) == 1, (path, text.count(old), old[:90])
        text = text.replace(old, new)
    open(path, "w").write(text)

sub("crates/mcp/src/plants.rs", [
 # serde can't refuse unknown fields next to flattened ones, so these are nested.
 ("    /// What to call it, so that people recognise it.\n    pub name: Option<String>,\n    #[serde(flatten)]\n    pub settings: PlantingSettings,\n}", "    /// What to call it, so that people recognise it.\n    pub name: Option<String>,\n    /// What is left out starts at what suits the first asset.\n    #[serde(default)]\n    pub settings: PlantingSettings,\n}"),
 ("/// The numbers of a planting. Those left out stay as they are, or start at what\n/// suits the first asset.\n#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]\npub struct PlantingSettings {", "/// The numbers of a planting.\n#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]\n#[serde(deny_unknown_fields)]\npub struct PlantingSettings {"),
 ("    pub name: Option<String>,\n    #[serde(flatten)]\n    pub pose: Pose,\n}", "    pub name: Option<String>,\n    /// What is left out starts upright on the ground, in the usual size.\n    #[serde(default)]\n    pub pose: Pose,\n}"),
 ("/// How an object stands. What is left out stays as it is, or starts upright on\n/// the ground in its usual size.\n#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]\npub struct Pose {", "/// How an object stands.\n#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]\n#[serde(deny_unknown_fields)]\npub struct Pose {"),
])
sub("crates/mcp/src/lib.rs", [("mod http;\n", "mod http;\nmod plants;\n"), ("pub use connection::{Connection, support_folder};\n", "pub use connection::{Connection, support_folder};\npub use plants::*;\n")])
sub("crates/mcp/src/calls.rs", [
 ("use studio_core::{Canvas, Layer, LayerKind, MaskBy, MaskRule, Scene, Setting, Unit};\n", "use studio_core::{Canvas, Layer, LayerKind, MaskBy, MaskRule, Scene, Setting, Unit};\n\nuse crate::plants::{AssetShare, ImportAsset, PlaceObject, PlantingSettings, Pose, Scatter};\n"),
 ("pub struct UpdateObject {\n    /// ID of a lake.\n    pub id: u32,\n    pub name: Option<String>,\n    /// As [x, z].\n    pub place: Option<Point>,\n    /// Height of the water, in metres.\n    #[schemars(range(min = -1000, max = 4000))]\n    pub level: Option<f32>,\n}", "pub struct UpdateObject {\n    /// ID of a lake, a planting or an object.\n    pub id: u32,\n    pub name: Option<String>,\n    /// For lakes and objects: where it is, as [x, z].\n    pub place: Option<Point>,\n    /// For lakes: height of the water, in metres.\n    #[schemars(range(min = -1000, max = 4000))]\n    pub level: Option<f32>,\n    /// For objects: what is left out stays as it is.\n    pub pose: Option<Pose>,\n    /// For plantings: what is left out stays as it is.\n    pub settings: Option<PlantingSettings>,\n    /// For plantings: replaces what grows there.\n    #[schemars(length(min = 1, max = 8))]\n    pub assets: Option<Vec<AssetShare>>,\n    /// For plantings.\n    pub visible: Option<bool>,\n}"),
 ("    /// ID of a lake. Layers are removed with `edit_layers`.\n", "    /// ID of a lake, a planting, an object or an imported model. Layers are removed with `edit_layers`.\n"),
 ("    /// ID of the layer. If its mask has no painted rule yet, it gets one, and then the layer applies only where it is painted.\n", "    /// ID of the layer or planting. If it has no painted rule yet, it gets one, and then it applies only where it is painted.\n"),
 ("    UpdateObject,\n    DeleteObject,\n    SetEnvironment,\n}", "    UpdateObject,\n    DeleteObject,\n    SetEnvironment,\n    Scatter,\n    PlaceObject,\n}"),
 ("    Environment(SetEnvironment),\n}\n\n/// Anything an AI can ask for.", "    Environment(SetEnvironment),\n    Scatter(Scatter),\n    PlaceObject(PlaceObject),\n}\n\n/// Anything an AI can ask for."),
 ("    ListProjects,\n    NewProject(NewProject),\n", "    ListAssets,\n    ImportAsset(ImportAsset),\n    ListProjects,\n    NewProject(NewProject),\n"),
 ("            \"set_environment\" => Self::Edit(Edit::Environment(read(arguments)?)),\n", "            \"set_environment\" => Self::Edit(Edit::Environment(read(arguments)?)),\n            \"scatter\" => Self::Edit(Edit::Scatter(read(arguments)?)),\n            \"place_object\" => Self::Edit(Edit::PlaceObject(read(arguments)?)),\n            \"list_assets\" => read(arguments).map(|Nothing {}| Self::ListAssets)?,\n            \"import_asset\" => Self::ImportAsset(read(arguments)?),\n"),
 ("        BatchTool::SetEnvironment => \"set_environment\",\n", "        BatchTool::SetEnvironment => \"set_environment\",\n        BatchTool::Scatter => \"scatter\",\n        BatchTool::PlaceObject => \"place_object\",\n"),
 ("impl Rule {\n    fn to_rule(&self) -> MaskRule {", "impl Rule {\n    pub(crate) fn to_rule(&self) -> MaskRule {"),
])
sub("crates/mcp/src/tools.rs", [
 ("Coordinates on a captured map are exact enough to place things with.\n", "Coordinates on a captured map are exact enough to place things with.\n\nPlants and rocks come after the ground. `scatter` lets thousands grow by rules of height, slope and patches, and they follow the ground when it changes. `place_object` puts single things where you want them. Look at a planted area from close to the ground, because a map does not show whether it feels right.\n"),
 ("the sun, the sea, all layers from bottom to top with their settings, and the lakes. Begin with this.", "the sun, the sea, all layers from bottom to top with their settings, the lakes, what grows, and what was placed. Begin with this."),
 ("            \"Change a lake\",\n            \"Changes the name, the place or the level of a lake.\",", "            \"Change a lake, a planting or an object\",\n            \"Changes a lake, something that `scatter` made, or something that `place_object` made.\","),
 ("            \"Delete a lake\",\n            \"Deletes a lake by its ID.\",", "            \"Delete something\",\n            \"Deletes a lake, a planting, an object or an imported model by its ID.\","),
 ("            \"Paint a mask\",\n            \"Paints by hand where a layer applies.\",", "            \"Paint a mask\",\n            \"Paints by hand where a layer applies, or where a planting grows.\","),
 ("        tool::<UpdateObject>(\n", '''        tool::<Nothing>(
            "list_assets",
            "List plants, rocks and models",
            "Returns everything that can be scattered or placed, with its key, its size, and how many there usually are on a hectare.",
            Looks,
        ),
        tool::<Scatter>(
            "scatter",
            "Let plants or rocks grow by rules",
            "Covers the ground with one or several assets wherever rules of height, slope, curvature, patches or painting allow. Returns about how many there are. They stay out of the sea and of lakes.",
            Changes,
        ),
        tool::<PlaceObject>(
            "place_object",
            "Place single objects",
            "Puts plants, rocks or imported models exactly where you say. They stand on the ground and follow it when it changes.",
            Changes,
        ),
        tool::<ImportAsset>(
            "import_asset",
            "Import a model",
            "Brings a glTF, GLB or OBJ model into the project, to be used like any other asset. It takes some seconds.",
            Changes,
        ),
        tool::<UpdateObject>(
'''),
 ("use crate::calls::*;\n", "use crate::calls::*;\nuse crate::plants::{ImportAsset, PlaceObject, Scatter};\n"),
])

sub("crates/app/src/tools.rs", [
 ("use studio_core::{\n    Canvas, Command, Document, Gpu, HeightField, Heightmap, Id, Lake, Layer, LayerKind, MaskBy,\n    MaskRule, Picture, Raster, Scene, Stamp, Stroke, Sun, Touch,\n};", "use studio_core::{\n    BUILT_IN, Canvas, Command, Document, Gpu, HeightField, Heightmap, Id, Lake, Layer, LayerKind,\n    MaskBy, MaskRule, Object, Picture, Planting, Raster, Scene, Stamp, Stroke, Sun, Touch,\n};"),
 ("    Bounds, Call, CaptureView, Edit, FindSites, LayerChange, PaintMask, Point, QueryTerrain, Reply,\n    SculptTool, SiteKind, Spot, StampName, ViewKind, WorldName, layer_to_json,\n};\nuse studio_render::{Camera, View, World};", "    Bounds, Call, CaptureView, Edit, FindSites, ImportAsset, LayerChange, PaintMask, Point,\n    QueryTerrain, Reply, Scatter, SculptTool, SiteKind, Spot, StampName, UpdateObject, ViewKind,\n    WorldName, layer_to_json, oneshot, replace_assets,\n};\nuse studio_render::{Camera, Form, Renderer, View, World};"),
 ("use crate::{map, navigate};\n", "use crate::ui::name_of as asset_name;\nuse crate::{map, navigate};\n"),
 ("            Call::ListProjects => json!({ \"projects\": project_names() }),\n", "            Call::ListProjects => json!({ \"projects\": project_names() }),\n            Call::ListAssets => self.assets(),\n            // It takes a while, so the window answers once it is done: see `import`.\n            Call::ImportAsset(_) => return Err(\"models are imported beside other work\".into()),\n"),
 ("    /// Nothing unsaved may get lost, whoever made it.\n", '''    /// Begins to bring a model into the project. The reply comes when it is there.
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
'''),
 ("            \"lakes\": lakes,\n            \"next_undo\"", "            \"lakes\": lakes,\n            \"plantings\": scene.plantings.iter().map(describe_planting).collect::<Vec<_>>(),\n            \"objects\": describe_objects(scene),\n            \"next_undo\""),
 ("        let folders: Vec<PathBuf> = self\n            .files\n            .folder()\n            .map(Path::to_path_buf)\n            .into_iter()\n            .chain(projects_folder())\n            .collect();\n        let Studio {\n            document, ground, ..\n        } = &mut *self.studio;\n", "        let folders = self.folders();\n        let Studio {\n            document,\n            ground,\n            renderer,\n            ..\n        } = &mut *self.studio;\n"),
 ("                document,\n                ground,\n                folders: &folders,\n", "                document,\n                ground,\n                renderer,\n                folders: &folders,\n"),
 ("    ground: &'a mut Ground,\n    /// Where files may come from.\n", "    ground: &'a mut Ground,\n    renderer: &'a mut Renderer,\n    /// Where files may come from.\n"),
 ("                let path = self.find_file(&import.file)?;\n", "                let path = find_file(self.folders, &import.file)?;\n"),
 ("                let id = Id(update.id);\n                let lake = self.document.scene().lake(id);\n                let mut lake = lake\n                    .ok_or_else(|| format!(\"there is no lake {}\", update.id))?\n                    .clone();\n", "                let id = Id(update.id);\n                let scene = self.document.scene();\n                if let Some(planting) = scene.planting(id).cloned() {\n                    return self.update_planting(planting, update);\n                }\n                if let Some(object) = scene.object(id).cloned() {\n                    return self.update_object(object, update);\n                }\n                let lake = scene.lake(id).cloned();\n                let nothing = || format!(\"there is no lake, planting or object {}\", update.id);\n                let mut lake = lake.ok_or_else(nothing)?;\n"),
 ("                self.apply(Command::RemoveLake(Id(delete.id)))?;\n                Ok(json!({ \"deleted\": delete.id }))\n", "                let (id, scene) = (Id(delete.id), self.document.scene());\n                let command = if scene.planting(id).is_some() {\n                    Command::RemovePlanting(id)\n                } else if scene.object(id).is_some() {\n                    Command::RemoveObject(id)\n                } else if scene.imports.iter().any(|import| import.id == id) {\n                    Command::RemoveImport(id)\n                } else if scene.lake(id).is_some() {\n                    Command::RemoveLake(id)\n                } else {\n                    return Err(format!(\"there is nothing with the ID {} to delete\", delete.id));\n                };\n                self.apply(command)?;\n                Ok(json!({ \"deleted\": delete.id }))\n            }\n            Edit::Scatter(scatter) => self.scatter(scatter),\n            Edit::PlaceObject(place) => {\n                count(\"objects\", place.objects.len(), 1..=256)?;\n                let mut placed = Vec::new();\n                for (index, new) in place.objects.iter().enumerate() {\n                    let scene = self.document.scene();\n                    let place = || {\n                        inside(scene, new.place.into())?;\n                        self.known_asset(&new.asset)?;\n                        Ok::<_, String>(new.to_object(|key| asset_name(scene, key)))\n                    };\n                    let object = place();\n                    let made = object.and_then(|object| self.apply(Command::AddObject(object)));\n                    let id = made.map_err(|problem| format!(\"object {index}: {problem}\"))?;\n                    let object = self.document.scene().object(id.unwrap_or_default());\n                    placed.push(describe_object(object.expect(\"it was just placed\")));\n                }\n                Ok(json!({ \"objects\": placed }))\n"),
 ("    fn lake(&mut self, id: Id) -> Value {\n", '''    /// Says which assets there are if one is not among them.
    fn known_asset(&self, key: &str) -> Result<(), String> {
        let scene = self.document.scene();
        if scene.has_asset(key) {
            return Ok(());
        }
        let built_in = BUILT_IN.iter().map(|asset| asset.key);
        let imported = scene.imports.iter().map(|import| import.key.as_str());
        let keys: Vec<&str> = built_in.chain(imported).collect();
        Err(format!("there is no asset {key}. There are: {}", keys.join(", ")))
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
'''),
 ("        let mut layer = self.layer(it.layer)?.clone();\n        let is_new = layer.map(Canvas::Mask).is_none();\n        if is_new {\n            layer.mask.push(MaskRule::new(MaskBy::Painted));\n            self.apply(Command::SetLayer(layer))?;\n        }\n        let scene = self.document.scene();\n", "        let id = Id(it.layer);\n        let is_new = self.document.scene().map(id, Canvas::Mask).is_none();\n        if is_new {\n            let rule = MaskRule::new(MaskBy::Painted);\n            let command = match self.document.scene().planting(id).cloned() {\n                Some(mut planting) => {\n                    planting.mask.push(rule);\n                    Command::SetPlanting(planting)\n                }\n                None => {\n                    let mut layer = self.layer(it.layer)?.clone();\n                    layer.mask.push(rule);\n                    Command::SetLayer(layer)\n                }\n            };\n            self.apply(command)?;\n        }\n        let scene = self.document.scene();\n"),
 ("        let painted = self.layer(it.layer)?.map(Canvas::Mask);\n", "        let painted = scene.map(id, Canvas::Mask);\n"),
 ("        let (id, on) = (Id(it.layer), Canvas::Mask);\n        self.apply(Command::Paint {\n            id,\n            on,\n", "        self.apply(Command::Paint {\n            id,\n            on: Canvas::Mask,\n"),
 ("            result[\"note\"] = \"The layer's mask has a painted rule now, so the layer applies only where it is painted.\".into();", "            result[\"note\"] = \"It has a painted rule now, so it applies only where it is painted.\".into();"),
 ("\n    /// Finds a file in the folders that an AI may read from, and nowhere else.\n    fn find_file(&self, name: &str) -> Result<PathBuf, String> {\n        for folder in self.folders {\n            // Links and `..` are followed before comparing.\n            let (Ok(folder), Ok(path)) = (folder.canonicalize(), folder.join(name).canonicalize())\n            else {\n                continue;\n            };\n            if path.starts_with(&folder) && path.is_file() {\n                return Ok(path);\n            }\n        }\n        let folders: Vec<_> = self\n            .folders\n            .iter()\n            .map(|it| it.display().to_string())\n            .collect();\n        Err(format!(\n            \"there is no file {name} in {}\",\n            folders.join(\" or \")\n        ))\n    }\n}\n", '''}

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
    Err(format!("there is no file {name} in {}", folders.join(" or ")))
}
'''),
 ("        Edit::UpdateObject(_) => \"Change a lake by AI\",\n        Edit::DeleteObject(_) => \"Delete a lake by AI\",\n", "        Edit::UpdateObject(_) => \"Change something by AI\",\n        Edit::DeleteObject(_) => \"Delete something by AI\",\n        Edit::Scatter(_) => \"Add plants or rocks by AI\",\n        Edit::PlaceObject(_) => \"Place objects by AI\",\n"),
 ("        Call::GetScene | Call::QueryTerrain(_) | Call::FindSites(_) | Call::ListProjects => {\n            \"AI: looking around\"\n        }\n", "        Call::GetScene\n        | Call::QueryTerrain(_)\n        | Call::FindSites(_)\n        | Call::ListAssets\n        | Call::ListProjects => \"AI: looking around\",\n        Call::ImportAsset(_) => \"AI: importing a model\",\n        Call::Edit(Edit::Scatter(_)) => \"AI: planting\",\n        Call::Edit(Edit::PlaceObject(_)) => \"AI: placing objects\",\n"),
 ("        Call::Edit(Edit::CreateLake(_) | Edit::UpdateObject(_) | Edit::DeleteObject(_)) => {\n            \"AI: working on a lake\"\n        }\n", "        Call::Edit(Edit::CreateLake(_)) => \"AI: filling a lake\",\n        Call::Edit(Edit::UpdateObject(_) | Edit::DeleteObject(_)) => \"AI: changing something\",\n"),
 ("fn describe_lake(lake: &Lake, ground: &Ground) -> Value {\n", '''fn describe_planting(planting: &Planting) -> Value {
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
'''),
 ("    for lake in scene\n        .lakes\n        .iter()\n        .filter(|lake| ground.pool(lake.id).is_none())\n    {\n", "    for planting in &scene.plantings {\n        let blank = planting.map().is_some_and(|map| map.painted().is_none());\n        if blank {\n            warnings.push(format!(\n                \"Planting {} ({}) grows nowhere until it is painted with paint_mask.\",\n                planting.id.0, planting.name\n            ));\n        }\n    }\n    for lake in scene\n        .lakes\n        .iter()\n        .filter(|lake| ground.pool(lake.id).is_none())\n    {\n"),
])
print("the AI tools are integrated")
