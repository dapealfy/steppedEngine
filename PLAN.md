# Plan

The brief is [TERRAIN_STUDIO_PROMPT.md](TERRAIN_STUDIO_PROMPT.md). This file records how it gets built; [PROGRESS.md](PROGRESS.md) records how far it has got.

## What it is for

The first world it has to make is an island for a game: Bali in small, **8 km** across, with mountains, jungle, rivers and waterfalls. Players walk and drive through it: at first in Unity, and since 2026-12-22 in the studio itself, which becomes the game's engine (see below). This was decided on 2026-12-20, after the brief was written. The brief's 2 km stays the default for a new project; 8 km is the size to design and measure for.

What 8 km changes:

| | 2 km | 8 km |
| --- | --- | --- |
| Height samples a side | 2049, 1 m apart | 4097, 2 m apart |
| Terrain in memory, with its draft | 140 MB | about 475 MB (calculated) |
| Full rebuild of four layers | 67 ms | 265 ms (measured) |
| Nearest quads | 0.25 m | 1 m, unless two levels of detail are added |

So a project gets a size, the tiles of `HeightField` go from 128 to 512 a side to keep the nearest quads at 0.25 m, drafts drop to 1025 samples a side, and the limits of the layers (a mountain's radius ends at 2 km today) grow with the world. This is the first step of milestone 2: once projects can be saved, the same change would also have to convert files.

The user also decided on 2026-12-20:

- Milestone 2: a sea level, drawn as a plain surface at first, and an island shape for the layers. Waves and shore foam come with the other water in milestone 7.
- Milestone 4: export in tiles that Unity loads around the player. Exporting again replaces only what the studio made and leaves the game's own objects alone. Trees, rocks and walls get collision. A top-down picture of the island serves as the game's mini-map.
- Milestone 5: jungle before pines, so palms, banana plants, broad-leaved trees and ferns.
- Milestone 6: roads made for driving, with junctions, bridges, flat sites for towns, and centre lines for traffic and navigation.

And on 2026-12-21:

- The order is now 5, 6, 7, 8, and then 3 and 4. Work goes on from one milestone to the next without waiting for a go-ahead.
- The island gets a draft of its roads: one major city, and small towns everywhere else. One highway joins the city to the town on the peninsula, and it runs above the water.
- Roads look Indonesian and worn: pebbles, patches, sand where the beach is near, white lines, zebra crossings "and all that".

How that is read, following the user's own map in [docs/target-map.png](docs/target-map.png): Denpasar in the south is the city. Singaraja, Bedugul, Canggu, Ubud, Kuta, Uluwatu and Nusa Dua are towns. The highway stands on pillars in the eastern bay between Denpasar and Nusa Dua, like the toll road of the real Bali. Traffic keeps left, roads are narrow with two lanes, and kerbs in towns are painted black and white. Towns are level ground with streets. Buildings came as milestone 9, which the user added later that day.

And then, for milestone 9:

- Houses and shops fill the towns, Balinese and modern ones, dense, and each a little different. Power lines and telecom lines reach every house, messy in places.
- The highway has three ends: Denpasar, Nusa Dua, and an airport that comes later.
- No motorbikes, cars or people in the studio. They belong into the game in Unity. Since 2026-12-22 the studio is the game, so they come with milestone 10 and after it.
- Rice fields on flat land even near the city, always lower than the roads beside them.
- Renon in Denpasar with the Bajra Sandhi monument.
- Every house can be reached on foot or by motorbike.

And on 2026-12-22 the user changed the direction: Terrain Studio becomes the game's own engine, not a terrain editor for Unity.

- The game is for PC and Mac. Consoles are not wanted, so it does not matter that wgpu has no backends for them.
- Why: much of the island exists only in the studio's own shaders. Roads are painted by the ground shader, plants grow on the GPU, towns are built from rules, and the water, clouds and blended frames are its own. Unity only got baked copies, drawn by a second set of shaders that was always behind.
- The Unity export is set aside as it is. Nothing new goes into it, and new features need not reach it. What the game needs from outside are imported assets: glTF, GLB and OBJ, which the studio already reads.
- No road leads to nothing. Main roads, streets and lanes meet another road at both ends. Only "gang buntu", the dead-end alleys, may end, and roads to a beach.
- The editor stays, as the game's editor, with a Play mode as in other engines.
- Milestone 10 makes the island playable: a person to control and a car to drive, with physics.
- Milestone 11, **skyEngine**, gives Play its daylight, distance haze and minimap. The chase camera sits lower. Imported vehicles have taken the place of the demonstration car since: 29 cars, a scooter and three boats by 2026-12-24.

Still open: whether the size of the island feels right when one drives through it, which milestone 10 answers, and building a Bali-like island as the final test instead of the brief's alpine valley.

## Versions

egui-wgpu 0.38.1 and egui-winit 0.38.1 decide the rest:

| Crate | Version | Note |
| --- | --- | --- |
| wgpu, naga | 30.0.2 | 31 exists, but egui-wgpu needs 30 |
| winit | 0.30.13 | 0.31 is still a beta |
| egui, egui-wgpu, egui-winit | 0.38.1 | |
| glam | 0.34.3 | projections moved to `glam::camera` |
| rmcp | 3.16.0 | added in milestone 2 |
| rapier3d | 0.36.1 | planned for milestone 10: physics, the person and the car; brings nalgebra |
| gilrs | 0.11.2 | planned for milestone 10: gamepads |
| kira | 0.12.6 | plays the sounds of Play; only its mixer and its way to the loudspeakers are used |
| rtrb | 0.4.1 | hands sound from the disk to the loudspeakers without either waiting for the other |
| symphonia | 0.6.1 | reads the downloaded recordings, only while the library is prepared |

## Workspace

| Folder | Package | Holds |
| --- | --- | --- |
| `crates/core` | `studio-core` | scene, commands, terrain generation; never a window |
| `crates/render` | `studio-render` | camera, passes, reading images back |
| `crates/app` | `terrain-studio` | window, interface, `--screenshot`, `--bench` |
| `crates/mcp` | `studio-mcp` | tools and stdio bridge; created in milestone 2, when it has something in it |
| `crates/town` | `studio-town` | where houses, poles and paths stand, and the mesh of each of them; no GPU, no files |
| `crates/assets` | `studio-assets` | reads and prepares scans, makes the plants, packs everything for the GPU |
| `crates/play` | `studio-play` | planned for milestone 10: physics around the player, the person, the car and the cameras, and what is heard where; no window, no interface |
| `crates/sound` | `studio-sound` | plays the sounds of the library and the voice of the car; knows nothing about the island |

The packages are prefixed because a crate called `core` would shadow Rust's own.

## Decisions

- **Only commands change a scene.** `Document` owns the scene and hands out shared references; `Document::apply(Command)` is the only way to change it, so the compiler enforces the rule. The interface returns commands, and MCP tools will too.
- **Undo is snapshots.** A command runs on a copy of the scene, which replaces the original only if it succeeds. The old copy is the undo step. Batches are all-or-nothing for the same reason. Scene data is small; painted maps sit behind `Arc`, so copies share them.
- **Terrain is generated by GPU compute inside `core`**, which takes a device but never a window, then read back for height queries, picking and export. While something is being dragged, a draft with half the samples a side stands in, at a quarter of the time.
- **Every setting is listed once**, with its limits, unit and explanation (`LayerKind::settings`). Sliders, checks and later the MCP schemas all read that list.
- **One drawing path.** The window, `--screenshot` and later `capture_view` all call the same frame function on a texture, so a checked screenshot shows what the window shows.
- **The scene is drawn at its own resolution** and scaled into the window in the final pass. Plain filtering and four samples per pixel along edges at first; temporal anti-aliasing with upscaling, or MetalFX, in milestone 8.
- **Axes:** X east, Y up, Z south, right-handed, metres. A pixel test guards against mirroring from the start, since the Unity export depends on it.
- **Frames are drawn on demand.** Full rate while something moves, otherwise a slow tick.
- **Towns are worked out, not stored.** A town is a circle with some settings and a seed. Lots, houses, poles, cables and paths follow from it, from the roads and from the ground, within half a second, and the mesh of a square of the world is built when the camera comes near. So a project stays small, and moving a street moves its houses.
- **Paths between houses are roads to whoever draws, and nothing to whoever plans.** `Network::with_paths` adds them to a copy of the network, which the ground shader, the kerbs and the plants look at. The terrain and the lots use the network without them, or each would wait for the other.
- **The heights of a road are one problem of least squares** with limits for its grade and its curvature, fixed heights where it meets other roads, and a least height above water. Roads that matter more go first. Heights chosen point by point gave humps, double bridges and steps at junctions.
- **Play is part of the editor.** ▶ Play hides the interface and hands the camera to a person on the ground; Esc goes back to editing. Playing changes nothing in the scene, so there is nothing to undo. A game program without the editor comes later, for players.
- **Traffic lights follow from the roads and the clock.** `Network` picks the junctions and gives each road its turn, and nothing about them is stored. The paint, the poles, the shader and the test driver read the same numbers, so later traffic only has to ask `Timing::at`.
- **Physics touches what is drawn.** Its ground is sampled from the smooth curve that the renderer draws, every 0.5 m around the player. Houses collide with the meshes that the renderer draws from further away, kerbs and bridges with their own. Wheels and feet stand where they appear to stand.
- **What is heard is worked out, like what is drawn.** `studio-play` looks around the ears four times a second, for the shore, rivers, falls, trees, rice and houses, and says as plain numbers how loud each sound is, from which side it comes and how dull it is. `studio-sound` only plays that. So one can test what is heard without loudspeakers, and `--listen` writes it to a file.
- **Physics runs at a fixed 60 steps a second.** What moves is drawn between the last two steps, so motion stays smooth at any frame rate.

## Memory budget (2.5 GB normal, 3.5 GB limit)

Corrected after milestone 1, which used 380 MB in all for a 2 km world, and planned for 8 km:

| Part | MB |
| --- | --- |
| App, interface, code, driver | 200 |
| Terrain maps, working copies, erosion | 750 |
| Frame targets, shadows, sky | 250 |
| Eight compressed 2K material sets | 200 |
| Trees, plants, rocks, imports | 750 |
| Scattered instances, water, undo | 350 |

Milestone 10 adds physics around the player, estimated at under 50 MB.

## Milestones

In the order 0, 1, 2, 5, 6, 7, 8, 3, 4, 9, 10, 11: see the decisions of 2026-12-21 and 2026-12-22 above.

0. **Skeleton.** Workspace, window, orbit and fly cameras, interface shell, performance readout, `--screenshot`.
1. **Terrain.** Layer stack, noise and shapes on the GPU, CDLOD, cascaded shadows, physically based sky.
2. **Commands and MCP.** In this order: worlds up to 8 km; undo; sculpt brushes, the first thing to see; painted masks and imported heightmaps; save and load; the server inside the app, stdio bridge and `capture_view`.
3. **Erosion and materials.** Hydraulic and thermal erosion, flow and wear maps, rule-based PBR materials, painting.
4. **Unity export.** Terrain, materials, importer script, orientation test. Unity 6000.7.1f1 is installed. Set aside since 2026-12-22.
5. **Rocks, trees, grass, scattering, import.** Models come from [Poly Haven's nature collection](https://polyhaven.com/models/nature) first (CC0, fetched through its API, asking before anything over 500 MB). What it lacks, or what stays too heavy for 8 GB after making lower levels of detail, we build ourselves. Checked on 2026-12-20: 110 models. Rocks, sea cliffs, ferns and stumps are mostly under 350,000 polygons and usable. The full-grown pine (17.4 million) and fir (7.9 million) are not, and there are no palms or banana plants, so trees will mostly be our own, with bark and leaves from scans.
6. **Roads.** Splines that cut and fill the ground, junctions, bridges and viaducts, surfaces and markings. Then the draft of the island's network: the city, the towns, and the highway across the bay.
7. **Rivers, lakes, waterfalls.**
8. **Finish.** Atmosphere, upscaling, photo mode, other formats, presets, performance.
9. **Towns.** Houses, shops, temples, lines, signs, pavements, rice fields, Renon, paths to every house, and their export to Unity.
10. **Play.** Walk and drive on the island with physics, in the editor's Play mode. See below.
11. **skyEngine.** Street-level light, air and a live map for Play.

### Milestone 10: Play

The goal: press ▶ Play in the studio, walk around the island as a person, get into a car and drive it over roads, kerbs and bridges, with physics. Esc goes back to editing.

In this order, each step with something to try or look at:

1. **Physics around the player**, in `studio-play` with Rapier. The ground comes in tiles of 128 m around the player, sampled every 0.5 m from `HeightField::height`, the curve that the renderer draws up close. Kerbs, pavements, bridges and parapets are triangle meshes from `Structures`. Houses, temples, monuments and the airport collide with the town's `Far` meshes of the squares around the player. Poles are cylinders, and the trunks and boulders that the GPU grew near the player are read back. Tiles come and go on worker threads as the player moves.
2. **Play mode.** ▶ Play in the toolbar and `--play` on the command line start it where the camera looks. The interface hides and the pointer is caught for looking around. Esc goes back to the editor, with the camera where it was.
3. **Walking.** Rapier's character controller with a capsule 1.75 m tall. It steps up kerbs and stairs of up to 35 cm, walks up slopes of up to 45° and slides down steeper ones. Shift runs, Space jumps. Deep water and the sea put the person back on the shore; swimming comes later. A camera over the shoulder turns with the mouse and stays out of walls and the ground. The person is a figure of tubes and boxes, built anew every frame, whose arms and legs swing as it walks: a stand-in until people have skeletons. (Since 2026-12-23 it is a man with a skeleton who moves as people were recorded, see [PROGRESS.md](PROGRESS.md). The figure only shows up where he has not been prepared.)
4. **The car.** Rapier's ray-cast vehicle: a small hatchback of 1,100 kg with front-wheel drive, suspension, brakes and a handbrake, and steering that gets calmer with speed. Its body is built from boxes, and its wheels turn and steer. F gets in and out beside it. A camera follows behind, looks into bends and pulls back with speed. One car stands at the start, and T puts another one in front of the person.
5. **What moves is drawn.** The person and the car are built in the world's coordinates every frame and drawn with the town shader, so they get the same light and shadows as the houses. The blending of frames must not smear them.
6. **Controls.** Keyboard and mouse, and a gamepad through gilrs: sticks for walking, steering and looking, triggers for throttle and brake.
7. **A test drive without hands.** An autopilot steers a car along roads given by name, at the speed a driver would choose there: `--drive "Jalan Raya Uluwatu"`. It reports frame times, physics time per step, how long the drive took and how fast it was, and every place where a wheel left a smooth road, the car left the road, or it got stuck. The same steering can drive traffic later.
8. **Measurements and pictures.** Driving through Denpasar and up to the crater lake, walking through Ubud: frame time in the window at 70%, physics time per step, memory. How long the drive from Singaraja to Uluwatu takes tells whether 8 km feels right.

It is done when the user can press Play, walk, get into the car and drive across the island over roads, kerbs and bridges, bump into houses, poles and trees, and the window keeps at least 30 fps at 70% on this Mac while driving through the city.

Not in it: people with skeletons and animations, sound, traffic and pedestrians, a game program without the editor, Windows, menus, saving a game.

### Milestone 11: skyEngine

Press ▶ Play and the island should feel sunlit at street level. The references guide the light, sense of distance, surface detail and placement of the map. The island, its architecture and its roads stay our own.

1. **Daylight.** Warm the sun while keeping the sky fill cool. Bring out contact shadows where feet, tyres and walls meet the ground. Let bright surfaces glow a little without losing the paint on the road. Keep the controls and map sharp by drawing them after the effects.
2. **Distance.** Keep nearby signs clear. Across a few blocks, let contrast fall gradually towards the colour of the horizon. The air is thicker by the coast and clearer up the mountains. Thin high clouds drift above the lower layer. The sun and clouds follow the scene settings.
3. **Chase camera.** Bring the eye down closer to the car while keeping the road ahead visible over the roof. Keep the existing collision checks, steering follow and pullback at speed.
4. **Minimap.** At lower left, show the actual ground, water, streets, paths and lots around the player, north up. A marker follows the person or car and points the way it faces, even when looking around. Show more road when driving. M toggles the whole island with town names and the player's position.
5. **Land materials.** Use the same moving clouds and sun for the sky, glass, wet road edges and flooded rice plots. Keep dry asphalt rough, with worn paint, tyre marks and patches of exposed stone. Bring out the depth of brickwork and roof tiles in shadow. Show the light passing through leaves and wind travelling across the rice. Leave the sea and lake shaders for later.
6. **Street lighting and textures.** Use nearby geometry to shade corners and tint them with reflected light. Keep lane markings readable in direct sun. Show the grain of dry asphalt, the depth of roof tiles and mortar, and the difference between shaded branches and new growth at the top of a tree. Check each change with the camera and sun held still.
7. **Checks.** Compare walking and driving in town, looking along the coast, and driving into the hills. Check junctions, the shoreline, switching vehicles and returning to the editor. Measure city driving against the 30 fps goal at 70% resolution. Ordinary editor views, maps for export and project data stay unchanged.

Use `--screenshot play.png --world island --drive "Jalan Raya Kemenangan" --ui` to see the driving HUD. Leave off `--ui` for the same effects without the map and controls. `--play` and a camera position give the view on foot.

Afterwards, roughly in this order, each planned in detail when it comes:

12. **People and sound.** Figures with skeletons and animations from glTF; engines, wind, sea, jungle and towns heard where they are. The sound came first, on 2026-12-22, and people on 2026-12-23: first ten of our own, then thirty from Tripo with forty garments that chance puts together and dyes. The crowd moves by calculation instead of by recordings, so that nobody's feet slide and falls pass into getting up. They have a mind of their own, the NPC engine: they talk to each other, mind a player who bothers them, run after their stolen car, help friends who were hit and remember who did it. Their voices are made up by a speech model that may be used in games that are sold. Still open: a murmur for crowds. The player's own character came on 2026-12-23 as well. He is always in view, so he moves by recordings of real people.
13. **Traffic and people in the streets.** Cars and scooters on the road network, keeping left; people on pavements and on the paths to the houses. The traffic lights came first, on 2026-12-22; cars, people, crashes and falls followed on 2026-12-23. Since 2026-12-24 there are 29 different cars, and the player can ride a scooter. Still missing are scooters in the traffic, horns, and police who come when somebody calls them.
14. **The game program.** The game without the editor, for Windows (DirectX 12 or Vulkan) as well as the Mac, packed for players.
15. **Night.** Street lamps, headlights and lit windows. The lamps of the night club shine already, because their light is worked out in advance. Dusk, night with moon and stars, dawn and lamps that light what is around them came on 2026-12-24, for the prologue. Still open: a clock that lets days pass in free play.
16. **Places to walk into.** Rooms with light, sound and people of their own. The night club came first, on 2026-12-23: Blender builds it and works out its light (`scripts/club`), and only the rooms one can see are drawn. Other houses can follow the same way.
17. **The story.** A prologue and five chapters, see [STORY.md](STORY.md). The prologue came first, on 2026-12-24: scenes with moving cameras, spoken lines with subtitles, two drives of the player's own, and the name of the game at the end. Scenes are data ([docs/filming.md](docs/filming.md)), so the next chapters need little new code. Next: chapter 1 in Macanraja, with money, saving, and jobs that begin where the map shows them.

## Main risks

- **Foliage overdraw on an 8-core GPU.** The likeliest way to miss 30 fps. Milestone 5 starts with a measured test forest, before any species work.
- **Too many plants to store.** The island has 22.3 km² of land, a third of its 67 km² (measured). One tree for every 25 m² would be 900,000 trees, before any undergrowth. Plants have to be grown from rules around the camera, in the studio and in Unity alike.
- **A fanless machine.** Only measurements taken warm count. `--bench 600` runs for ten minutes and records the thermal state.
- **8 GB shared with everything else.** This Mac swaps heavily, so builds use two jobs, and measurements run with nothing else going.
- **Believable waterfalls.** Several effects have to work together, so they get their own stage after rivers work.
- **Unity parity.** Shaders don't carry over. The target was "close", checked by comparing screenshots side by side. No longer a goal since 2026-12-22.
- **A game engine is more than drawing.** Physics, animation, sound, input, menus, saving and shipping for Windows all have to be added, mostly from libraries. Milestone 10 is held to what proves the direction: walking and driving.
- **Physics that disagrees with the picture.** Wheels that float or sink by a few centimetres show at once. Hence the fine ground around the player, and the drawn meshes as colliders.
- **Smearing.** Frames are blended over time as if the world stood still. The car and the person could smear unless the blending knows that they move.
- **Testing without hands.** Claude cannot play. An autopilot drives along roads for checks and measurements, and the user judges how it feels.
