# Plan

The brief is [TERRAIN_STUDIO_PROMPT.md](TERRAIN_STUDIO_PROMPT.md). This file records how it gets built; [PROGRESS.md](PROGRESS.md) records how far it has got.

## What it is for

The first world it has to make is an island for a game: Bali in small, **8 km** across, with mountains, jungle, rivers and waterfalls. It goes to Unity, where players walk and drive through it. This was decided on 2026-12-20, after the brief was written. The brief's 2 km stays the default for a new project; 8 km is the size to design and measure for.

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
- No motorbikes, cars or people in the studio. They belong into the game in Unity.
- Rice fields on flat land even near the city, always lower than the roads beside them.
- Renon in Denpasar with the Bajra Sandhi monument.
- Every house can be reached on foot or by motorbike.

Still open: driving a simple car over the bare island in Unity after milestone 4, to find out whether the size feels right, and building a Bali-like island as the final test instead of the brief's alpine valley.

## Versions

egui-wgpu 0.38.1 and egui-winit 0.38.1 decide the rest:

| Crate | Version | Note |
| --- | --- | --- |
| wgpu, naga | 30.0.2 | 31 exists, but egui-wgpu needs 30 |
| winit | 0.30.13 | 0.31 is still a beta |
| egui, egui-wgpu, egui-winit | 0.38.1 | |
| glam | 0.34.3 | projections moved to `glam::camera` |
| rmcp | 3.16.0 | added in milestone 2 |

## Workspace

| Folder | Package | Holds |
| --- | --- | --- |
| `crates/core` | `studio-core` | scene, commands, terrain generation; never a window |
| `crates/render` | `studio-render` | camera, passes, reading images back |
| `crates/app` | `terrain-studio` | window, interface, `--screenshot`, `--bench` |
| `crates/mcp` | `studio-mcp` | tools and stdio bridge; created in milestone 2, when it has something in it |
| `crates/town` | `studio-town` | where houses, poles and paths stand, and the mesh of each of them; no GPU, no files |
| `crates/assets` | `studio-assets` | reads and prepares scans, makes the plants, packs everything for the GPU |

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

## Milestones

In the order 0, 1, 2, 5, 6, 7, 8, 3, 4, 9: see the decisions of 2026-12-21 above.

0. **Skeleton.** Workspace, window, orbit and fly cameras, interface shell, performance readout, `--screenshot`.
1. **Terrain.** Layer stack, noise and shapes on the GPU, CDLOD, cascaded shadows, physically based sky.
2. **Commands and MCP.** In this order: worlds up to 8 km; undo; sculpt brushes, the first thing to see; painted masks and imported heightmaps; save and load; the server inside the app, stdio bridge and `capture_view`.
3. **Erosion and materials.** Hydraulic and thermal erosion, flow and wear maps, rule-based PBR materials, painting.
4. **Unity export.** Terrain, materials, importer script, orientation test. Unity 6000.7.1f1 is installed.
5. **Rocks, trees, grass, scattering, import.** Models come from [Poly Haven's nature collection](https://polyhaven.com/models/nature) first (CC0, fetched through its API, asking before anything over 500 MB). What it lacks, or what stays too heavy for 8 GB after making lower levels of detail, we build ourselves. Checked on 2026-12-20: 110 models. Rocks, sea cliffs, ferns and stumps are mostly under 350,000 polygons and usable. The full-grown pine (17.4 million) and fir (7.9 million) are not, and there are no palms or banana plants, so trees will mostly be our own, with bark and leaves from scans.
6. **Roads.** Splines that cut and fill the ground, junctions, bridges and viaducts, surfaces and markings. Then the draft of the island's network: the city, the towns, and the highway across the bay.
7. **Rivers, lakes, waterfalls.**
8. **Finish.** Atmosphere, upscaling, photo mode, other formats, presets, performance.
9. **Towns.** Houses, shops, temples, lines, signs, pavements, rice fields, Renon, paths to every house, and their export to Unity.

## Main risks

- **Foliage overdraw on an 8-core GPU.** The likeliest way to miss 30 fps. Milestone 5 starts with a measured test forest, before any species work.
- **Too many plants to store.** The island has 22.3 km² of land, a third of its 67 km² (measured). One tree for every 25 m² would be 900,000 trees, before any undergrowth. Plants have to be grown from rules around the camera, in the studio and in Unity alike.
- **A fanless machine.** Only measurements taken warm count. `--bench 600` runs for ten minutes and records the thermal state.
- **8 GB shared with everything else.** This Mac swaps heavily, so builds use two jobs, and measurements run with nothing else going.
- **Believable waterfalls.** Several effects have to work together, so they get their own stage after rivers work.
- **Unity parity.** Shaders don't carry over. The target is "close", checked by comparing screenshots side by side.
