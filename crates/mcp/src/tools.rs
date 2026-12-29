//! The tools and how they are explained to an AI.

use std::sync::Arc;

use rmcp::model::{Implementation, ServerCapabilities, ServerConfig, Tool, ToolAnnotations};
use schemars::{JsonSchema, SchemaGenerator};
use serde_json::{Map, Value};

use crate::calls::*;
use crate::plants::{ImportAsset, PlaceObject, Scatter};
use crate::roads::CreateRoad;
use crate::towns::{CreateTown, PlaceBuilding};
use crate::water::{CreateRiver, CreateWaterfall};

const INSTRUCTIONS: &str = "\
Terrain Studio is an app that builds landscapes. You work in the running app while a person watches.

Axes: X points east, Y up and Z south. Places on the ground are written [x, z], in metres from the middle of the world, so north is negative z. Heights are in metres, and the sea usually lies at 0. Compass bearings are in degrees: 0 is north, 90 is east.

Work in a loop: look, change, look again. Begin with get_scene, which gives the size of the world and the IDs of everything in it. Every change returns what it did and warns about problems. Then check it with capture_view: a map shows where things are, and a camera close to the ground shows what a visitor sees.

The ground is a stack of layers. Each one changes what the layers below it made. Put large forms first (island, mountains, canyons), then noise for detail, with masks to keep it off beaches and building sites, then sculpting on top. Coordinates on a captured map are exact enough to place things with.

Water and roads come next: `create_river` traces a river downhill, `create_waterfall` cuts a cliff and a pool for one, and `create_road` finds a way that is not too steep, joins other roads where it ends on them, and bridges rivers made before it. Towns come after roads: `create_town` lines every street around a place with houses, shops and temples and fills the land behind them, with poles and cables to every house, and `place_building` puts a single building, a monument, a park or a sports ground where you want it. Plants and rocks come after the ground. `scatter` lets thousands grow by rules of height, slope and patches, and they follow the ground when it changes. `place_object` puts single things where you want them. Look at a planted area from close to the ground, because a map does not show whether it feels right.

The person may change the scene as well, so look again before you rely on what you saw earlier. Do not remove or undo what you did not make unless you are asked to. Use batch for changes that only make sense together. Save only when asked to, or when the project already has a name.";

pub fn info() -> ServerConfig {
    let capabilities = ServerCapabilities::builder().enable_tools().build();
    ServerConfig::new(capabilities)
        .with_server_info(
            Implementation::new("terrain-studio", env!("CARGO_PKG_VERSION"))
                .with_title("Terrain Studio"),
        )
        .with_instructions(INSTRUCTIONS)
}

/// What a tool does to the scene.
enum Effect {
    /// Only looks.
    Looks,
    /// Changes something, and can be undone.
    Changes,
    /// Replaces the open project.
    Replaces,
}

pub fn tools() -> Vec<Tool> {
    use Effect::{Changes, Looks, Replaces};
    vec![
        tool::<Nothing>(
            "get_scene",
            "Look at the scene",
            "Returns the project, the size of the world, the sun, the sea, all layers from bottom to top with their settings, the lakes, what grows, and what was placed. Begin with this.",
            Looks,
        ),
        tool::<QueryTerrain>(
            "query_terrain",
            "Measure the ground",
            "Returns height, slope and the direction of the slope at given places or along a line, with the materials that lie there and what erosion left behind, or heights on a grid. Give exactly one of `points`, `line` and `grid`.",
            Looks,
        ),
        tool::<FindSites>(
            "find_sites",
            "Find places",
            "Finds flat ground to build on, peaks, ridges, cliffs, beaches, or hollows that can hold a lake, with their measurements.",
            Looks,
        ),
        tool::<CaptureView>(
            "capture_view",
            "Take a picture",
            "Returns a picture: a map from straight above with coordinates, an overview, what the user sees, or the view of any camera. This is how you see your work.",
            Looks,
        ),
        tool::<EditLayers>(
            "edit_layers",
            "Change the layers",
            "Adds, changes, moves and removes the layers that the ground is made of. Everything in one call is one step to undo. Returns the IDs, the part of the ground that changed, and warnings.",
            Changes,
        ),
        tool::<Sculpt>(
            "sculpt",
            "Sculpt the ground",
            "Shapes the ground with a brush along a path: raise, lower, smooth, flatten (for building sites and roads) or stamp (a peak, a crater and so on). It works on a sculpting layer above the other layers.",
            Changes,
        ),
        tool::<PaintMask>(
            "paint_mask",
            "Paint a mask",
            "Paints by hand where a layer applies, where a planting grows, or where a material lies. Paint puts a material above all others, whatever its rules say.",
            Changes,
        ),
        tool::<ImportHeightmap>(
            "import_heightmap",
            "Import a heightmap",
            "Adds a layer that takes its heights from a picture file.",
            Changes,
        ),
        tool::<CreateLake>(
            "create_lake",
            "Create a lake",
            "Fills a hollow of the ground with water. It never stands higher than the rim. `find_sites` with kind `hollow` finds places.",
            Changes,
        ),
        tool::<CreateRoad>(
            "create_road",
            "Build a road",
            "Builds a road through places, or finds a way for it over the land. The ground is cut and filled to meet it, it gets markings and a worn surface, and it goes on a bridge over water and deep gullies. Returns its length, how steep it is, its tightest bend and its bridges.",
            Changes,
        ),
        tool::<CreateRiver>(
            "create_river",
            "Run a river",
            "Traces a river downhill from a source, or runs one through places. Its water never runs uphill: it carves a bed into the ground, and plants keep out of it. Roads built after it cross it on bridges.",
            Changes,
        ),
        tool::<CreateWaterfall>(
            "create_waterfall",
            "Make a waterfall",
            "Cuts a cliff with a gorge and a pool at its foot, lets water fall from the lip in sheets that break into streaks, with spray and mist below, and wets the rock around it. Without `river_below: false` a river runs on from the pool.",
            Changes,
        ),
        tool::<CreateTown>(
            "create_town",
            "Build a town",
            "Builds houses, shops, temples and offices along the streets, lanes and main roads around a place, and more homes at alleys behind them, each with a path from the street that one can walk or ride on. No two are alike. Poles carry electricity and telecom to every house. Returns how many buildings there are of each kind, and how many metres of paths. Plants keep out of its land.",
            Changes,
        ),
        tool::<PlaceBuilding>(
            "place_building",
            "Place single buildings",
            "Puts buildings exactly where you say, such as a temple on a cliff, a toll gate over a highway, or a monument. Parks, sports grounds and paved squares are placed the same way. Towns keep clear of all of them. A park plants trees by itself, and benches and lamps along the lanes that run through it, so build those with create_road, best with paving blocks and no lines. Level the ground first with a plateau layer that blends with `level`.",
            Changes,
        ),
        tool::<Nothing>(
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
            "update_object",
            "Change a lake, a road, water, a town, a planting or an object",
            "Changes a lake, a road, a river, a waterfall, a town, a building, something that `scatter` made, or something that `place_object` made.",
            Changes,
        ),
        tool::<DeleteObject>(
            "delete_object",
            "Delete something",
            "Deletes a lake, a road, a river, a waterfall, a town, a building, a planting, an object or an imported model by its ID.",
            Changes,
        ),
        tool::<SetMaterials>(
            "set_materials",
            "Set what the ground is made of",
            "Replaces the materials, bottom first: scans of natural ground, each where its rules accept the ground. At most eight, as Unity's terrain takes. get_scene lists them; query_terrain says what lies at a place.",
            Changes,
        ),
        tool::<SetEnvironment>(
            "set_environment",
            "Set sun and sea",
            "Moves the sun, sets the height of the sea or takes it away.",
            Changes,
        ),
        tool::<Batch>(
            "batch",
            "Make several changes at once",
            "Runs several changes as one step to undo. If one of them fails, none of them has happened. It takes the tools that change the scene, with their usual arguments.",
            Changes,
        ),
        tool::<Steps>(
            "undo",
            "Undo",
            "Takes back the latest changes, whoever made them, and returns what they were.",
            Changes,
        ),
        tool::<Steps>("redo", "Redo", "Brings back what was undone last.", Changes),
        tool::<Nothing>(
            "list_projects",
            "List the projects",
            "Returns the names of the saved projects.",
            Looks,
        ),
        tool::<Export>(
            "export",
            "Export files",
            "Writes heightmaps (16-bit PNG, RAW or EXR), splat maps, or the ground, roads and water as GLB into the user's folder for exports of this project, and returns where.",
            Looks,
        ),
        tool::<NewProject>(
            "new_project",
            "Start a new project",
            "Replaces the open project with level ground or an example. It is refused while there are unsaved changes: save them first.",
            Replaces,
        ),
        tool::<OpenProject>(
            "open_project",
            "Open a project",
            "Opens a saved project. It is refused while there are unsaved changes: save them first.",
            Replaces,
        ),
        tool::<SaveProject>(
            "save_project",
            "Save the project",
            "Saves the project in the user's folder for projects. The first time it needs a name.",
            Replaces,
        ),
    ]
}

fn tool<T: JsonSchema>(
    name: &'static str,
    title: &'static str,
    description: &'static str,
    effect: Effect,
) -> Tool {
    let mut tool = Tool::new(name, description, Arc::new(schema::<T>()));
    tool.annotations = Some(
        ToolAnnotations::with_title(title)
            .read_only(matches!(effect, Effect::Looks))
            // Nothing is ever lost: changes can be undone, and unsaved ones are protected.
            .destructive(false)
            .open_world(false),
    );
    tool
}

fn schema<T: JsonSchema>() -> Map<String, Value> {
    let schema = SchemaGenerator::default().into_root_schema_for::<T>();
    let mut schema = match serde_json::to_value(schema) {
        Ok(Value::Object(schema)) => schema,
        other => unreachable!("structs have schemas that are objects, not {other:?}"),
    };
    for noise in ["$schema", "title", "description"] {
        schema.remove(noise);
    }
    // Some clients insist on it even if there is nothing to ask for.
    schema
        .entry("properties")
        .or_insert_with(|| Map::new().into());
    schema
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_tool_is_strict_and_known() {
        for tool in tools() {
            let schema = &tool.input_schema;
            assert_eq!(schema["type"], "object", "{}", tool.name);
            assert_eq!(schema["additionalProperties"], false, "{}", tool.name);
            assert!(tool.description.unwrap().len() > 20);
            // Nothing at all is an answer about arguments, not about the tool.
            if let Err(problem) = Call::parse(&tool.name, Value::Object(Map::new())) {
                assert!(
                    problem.contains("missing field"),
                    "{}: {problem}",
                    tool.name
                );
            }
        }
    }

    #[test]
    fn schemas_stay_small_enough_to_read() {
        let size = |tool: &Tool| serde_json::to_string(tool).unwrap().len();
        let mut sizes: Vec<_> = tools()
            .iter()
            .map(|it| (size(it), it.name.clone()))
            .collect();
        sizes.sort_by(|a, b| b.cmp(a));
        let all: usize = sizes.iter().map(|it| it.0).sum();
        // Milestone 3 added set_materials and erosion, some 5,000 characters. Towns,
        // buildings, parks and the looks of roads add 8,000, the places of the story 1,000,
        // the ravines of mountains 1,000, the clothes shops 200, the cliffs 700, the traffic of
        // towns 100, the temple on the cliff and other single buildings 500.
        assert!(all < 65_900, "{all} characters: {sizes:?}");
    }
}
