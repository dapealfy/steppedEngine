# Progress

The brief is [TERRAIN_STUDIO_PROMPT.md](TERRAIN_STUDIO_PROMPT.md), the approach is in [PLAN.md](PLAN.md).

**Now:** milestone 9, the towns, is done on the branch `milestone-9`, which holds all milestones before it. Terrain, materials, houses, monuments, poles and cables go to Unity. Roads, plants, rivers and rice fields don't yet: that is next. Nothing is merged into `main` yet: it stands at milestone 2.

## Where to continue

1. The rest of the Unity export: roads with their markings, kerbs, bridges and the paths between houses; plants by rules as terrain trees and detail layers, with the studio's own models as GLB; rivers and rice fields as meshes with a simple URP water shader; and choosing a Unity project in the app, so that the export goes straight into its Assets. `scripts/unity-test.sh` proves each step in a real Unity project.
2. An airport on the narrow neck. The highway has a leg that ends there already, and the town "Ground for the airport" keeps its land free.
3. Run all tests and lint once when a milestone is finished, not after each step (the user's wish). In between, build and look at pictures.
4. `crates/core/examples/build_timing.rs` holds an uncommitted change of the user's. Leave it alone.
5. Set `CARGO_INCREMENTAL=0` for tests. Without it `target/` grows by some 3 GB, and the project folder has to stay below 10 GB.
6. Vehicles belong into the game, not into the studio (the user's wish).

## Commands

| What | Command |
| --- | --- |
| Open the app | `cargo run --release` |
| Build `target/Terrain Studio.app` | `./scripts/bundle.sh` |
| Draw a picture without a window | `cargo run --release -- --screenshot shot.png` (`--ui` adds the interface, `--frames 16` gathers frames for smooth edges, `--world coast` another preset, `--help` lists the rest) |
| Draft the island's rivers and roads again | `cargo run --release -p studio-core --example draft_roads` (`-- mend` only gives all roads new heights and bridges, `-- highway`, `-- shortcut`, `-- renon` and `-- rivers` lay one part anew) |
| Look for faults in every road of the island | `cargo run --release -p studio-core --example road_check` (it should print nothing) |
| Look for houses without a path to them | `cargo run --release -p studio-town --example town_check` |
| Pictures of one kind of building | `cargo run --release -p studio-render --example buildings -- OUT.png KIND` |
| Ten-minute benchmark | `caffeinate -di target/release/terrain-studio --bench 600` |
| GPU time per frame, without a window | `cargo run --release -p studio-render --example frame_timing` (`-- island`, `city`, `shortcut` or `renon`) |
| Time to rebuild the terrain | `cargo run --release -p studio-core --example build_timing` |
| Every kind of layer on one sheet | `cargo run --release -p studio-render --example gallery -- sheet.png` |
| Download textures and models | `scripts/fetch-assets.py` |
| Prepare them for the app | `cargo run --release --bin prepare-assets` (`-- plants`, `-- ground` or `-- town` for one part) |
| All checks | `cargo test --workspace` and `cargo clippy --workspace --all-targets` |
| Prove the Unity export in a real Unity project | `scripts/unity-test.sh [WORLD] [UNITY PROJECT] [OUTPUT]` |

## Done

### Milestone 0: skeleton (2026-12-20)

![Window](docs/milestone-0.png)

Workspace, window, orbit and fly cameras, interface shell, performance readout, `--screenshot`, `--bench`, app bundle. A measured ground plane stands in for terrain.

### Milestone 1: terrain (2026-12-20)

![Window](docs/milestone-1.png)

![Valley](docs/milestone-1-valley.png)

![Dusk](docs/milestone-1-dusk.png)

- Layers: hills, ridges, mountain, ridge, canyon, plateau, crater, terraces and smoothing. Each has a blend, a strength, a seed and up to four mask rules (height, slope, curvature, noise). [All of them side by side](docs/milestone-1-layers.png).
- Layers panel: add, select, hide, rename, duplicate, delete, drag into another order. While something is dragged, a draft at half the samples a side follows the pointer.
- Level of detail from 0.25 m quads near the camera to 32 m far away. A test proves that the mesh has no cracks.
- Physically based sky with haze over distance, light from the sky and from sunlit ground, four shadow cascades, filmic output.
- `--screenshot` takes `--sun`, and heights above ground such as `--eye 10,+2,30`.

### Milestone 2: brushes, projects, AI (2026-12-20)

Sculpting brushes, painted masks, lakes, heightmaps, undo, saving with recovery after a crash, the 8 km island, and 18 MCP tools that work in the running app.

### Milestone 5: plants, rocks and models (2026-12-21)

![Shore](docs/milestone-5-shore.jpg)

![Jungle from above](docs/milestone-5-above.jpg)

![Inside](docs/milestone-5-inside.jpg)

- Nine ground materials from CC0 scans, without visible repeats, at no cost per frame: the ground mesh was four times denser than the heights could show.
- The narrow neck of the island flows into both coasts, with a new setting for islands, the waist.
- Fly works like a city builder: W A S D, Q E, R F, Z X, faster high up.
- Palms, banana plants, three kinds of broad-leaved trees, taro and grass made by the app; ferns, undergrowth, rocks and logs from scans. Distant trees are pictures taken from all sides.
- Plants grow on the GPU from rules around the camera, so they take no memory. They are part of the scene, can be undone and are saved.
- The shelf at the bottom shows every asset with a picture. One click takes it, another one places it. Handles move, lift, turn and resize what is selected.
- glTF, GLB and OBJ models can be imported. They get coarser versions for further away and are saved with the project.
- MCP tools: `list_assets`, `scatter`, `place_object`, `import_asset`. `update_object` and `delete_object` work for all of it.

### Milestone 6: roads (2026-12-21)

![The city from above](docs/milestone-6-city.jpg)

![A street with kerbs and a zebra crossing](docs/milestone-6-street.jpg)

![The toll road across the bay](docs/milestone-6-toll.jpg)

![Its pillars](docs/milestone-6-bridge.jpg)

![A main road](docs/milestone-6-country.jpg)

![The climb to the crater lake](docs/milestone-6-climb.jpg)

![All roads of the island](docs/milestone-6-map.jpg)

- Roads run through their points as arcs of circles, so their edges stay exact up close. The ground comes to meet them: a compute pass after all layers cuts it away above a road and fills it up below, with slopes that start gently and flare out. A changed road only rebuilds the ground around it.
- The ground shader draws them, with no mesh that could flicker or float: worn asphalt from scans, older and cracked in places, wheel tracks, patches cut square and trenches, potholes with water in some, pebbles and leaves along the edges, sand where the beach is near, and earth washed onto the verges.
- Indonesian markings: traffic keeps left. White dashed centre lines, solid edge lines on main roads, a double line and four lanes on avenues, solid lines before junctions, stop lines, zebra crossings in towns. Junctions get round corners, and their centre lines stop.
- Kerbs painted black and white, pavements of interlocking concrete blocks, gutters. Bridges and viaducts on pillars down to the ground or the sea floor, with parapets, and a barrier between the carriageways of the highway.
- Plants keep their distance: grass grows up to the edge, trees stay a few metres back, and nothing tall stands under a bridge.
- A route finder knows how steep and how tightly a road of each kind may turn, keeps out of water if it can, and puts the road on a bridge over water and deep gullies. Profiles balance cutting and filling.
- The island: Denpasar with avenues and 30 streets, Kuta, Canggu, Bedugul, Ubud, Singaraja, Nusa Dua and Uluwatu on levelled ground, 54 km of roads in all, a climb to the crater lake, and the toll road Bali Mandara on 1.5 km of pillars across the bay. `cargo run --release -p studio-core --example draft_roads` drafts them again, for example after the ground has changed.
- In the window: a Road tool (kind, and whether to find a way), roads listed by name, a panel for the selected one with Follow the ground, and handles on its points. Over MCP: `create_road`, and roads in `get_scene`, `update_object` and `delete_object`.

### Milestone 7: rivers and waterfalls (2026-12-21)

![Air Terjun Tegenungan from above](docs/milestone-7-fall-above.jpg)

![Foam on the shore](docs/milestone-7-shore-foam.jpg)

- Rivers are traced downhill from a source: the water always takes the lowest way, fills hollows until they spill over, and runs to the sea, a lake, another river or the edge of the world. Or they run through places in turn. Their water never runs uphill: through a hollow they half fill it and half cut their bed into the rise behind.
- Their bed is carved into the ground with the same pass as roads: rounded below the water, with low banks that keep it in. Plants grow up to the water's edge, and roads planned after a river cross it on bridges, in town streets too.
- Their surface flows: ripples carried along with the water in two copies that take turns, so that nothing stretches; foam in streaks along the flow where it is fast, at the banks and where a waterfall lands; murky green-brown water whose depth shows; rough water reflecting less.
- Waterfalls cut a cliff with a gorge that widens downwards, a channel at the lip and a carved pool at the foot, without raising any ground, so a natural cliff stays as it is. Three sheets of water fall on their own arcs, sway, spread and break into streaks that run down faster than the water seems to. Mist rises and drifts at the foot. The rock around is wet, dark and mossy, and nothing tall grows in the gorge. Height, width, flow and turbulence can be set.
- The sea breaks on the shore in bands of foam that run up the beach.
- The island: Tukad Ayung from the highland past Ubud and through Denpasar to the sea, with Air Terjun Tegenungan, 32 m high, at the edge of the highland; Tukad Unda to the east coast; Tukad Buleleng to the north coast.
- In the window: River and Waterfall tools, which take one click each, a list, and sliders for the selected one. Over MCP: `create_river`, `create_waterfall`, and rivers and waterfalls in `get_scene`, `update_object` and `delete_object`.

### Milestone 8: the finish (2026-12-21)

![The coast](docs/milestone-8-coast.jpg)

![Clouds over the island](docs/milestone-8-clouds.jpg)

- Temporal anti-aliasing and upscaling: the camera shakes by less than a pixel from frame to frame, and each frame is blended into a history as large as the viewport. Pixels are found again in the world through the depth, which is kept for that, and what they showed before has to fit the colours around them now, so that nothing smears. The window now draws at 70% and gets sharp again this way, as the brief asks. A light unsharp mask gives back the contrast that blending takes away.
- Photo mode: when the camera stands still, frames keep gathering, up to 64, into a still that looks as if it were drawn many times larger. File → Take a photo saves one from 48 frames; `--frames` does the same for screenshots, and `capture_view` takes `frames` over MCP.
- Clouds: a layer 1.5 km up that drifts with the wind, lit from above and from the side of the sun, fading into the haze. Their shadows drift over the ground, plants, roads and water alike. A slider beside the sun, `clouds` in `set_environment`, and saved with the scene.
- Exports into `~/Documents/Terrain Studio/Exports/<project>/`: heightmaps as 16-bit PNG, RAW and EXR, splat maps of eight materials, and the ground, kerbs, bridges and water as GLB. File → Export, and the MCP tool `export`.
- A third starter scene: a tropical coast, 4 km wide, with two hills, a headland and a small island, and the island's jungle.

### Milestone 9: towns (2026-12-21 and 22)

![Bajra Sandhi in its park](docs/milestone-9-monument.jpg)

![A gang between garden walls](docs/milestone-9-gang.jpg)

![Bridges from bank to bank](docs/milestone-9-bridge.jpg)

![Jalan Shortcut Canggu](docs/milestone-9-shortcut.jpg)

![Rice fields beside the shortcut](docs/milestone-9-fields.jpg)

![The toll road](docs/milestone-9-highway.jpg)

![The same street in the studio and in Unity](docs/milestone-9-unity.jpg)

- 8,600 buildings in 14 towns and villages, and no two alike: compounds with pavilions, split gates and family temples; modern houses and villas with pools; shophouses, warungs, minimarts, cafés, guesthouses, offices, building sites; temples with their stepped towers and halls where people meet. Everything about a house follows from one number, so none of it is stored. A town is a circle with a few settings: how dense, how many shops, how traditional, how tall, how messy its cables, how many signs, and how much is built behind its streets.
- Behind the houses at a street stand more rows of homes. Narrow gangs, 2.4 m wide, lead to them from the street, of bricks, concrete or trodden earth, and the kerb opens where one begins. Their land is set aside while lots are handed out, and a home is only built where a path reaches its gate: 142 km of them on the island, and no house without one.
- Electricity on tall poles along one side of a road, telephone and internet on short ones along the other, with a cable of each kind to every house, and tangles where nobody has ever taken one down.
- 222 designs for signs and banners, all businesses and brands made up, dealt out so that none repeats nearby.
- Balinese pavements: red bricks, grey blocks behind a kerb in black and white, dark slabs with white ornaments on Jalan Legian. Beside the smaller streets the kerbs are chopped and lean, with pebbles and weeds. Boulevards have a planted middle with lamps, shrubs, trees and real grass.
- Rice fields on the level land, also beside towns: terraces along the slope, from flooded to golden, with banks around them. Roads run above them on low embankments, fields keep a few metres away from roads and bridges, and where the land is too steep for a terrace it stays as it is.
- The toll road like the real one: three ends, for Denpasar, Nusa Dua and later the airport, slight curves over the bay, an overpass with a loop and ramps, and toll gates.
- Renon in Denpasar: the Bajra Sandhi monument after photographs of the real one, in its park with avenues of mast trees, running tracks, sports grounds and government offices around it.
- All roads mended. Every road gets its heights from a small optimisation (`profile.rs`): close to the ground, never too steep, without humps, high enough above water, and exactly as high as the roads it meets. A river is crossed by one level bridge from bank to bank, whose deck lies on the asphalt at both ends. Road ends are straight, corners fit the width of the road, and where just two roads meet at a corner there is a bend and no crossing. The asphalt has no repeated cracks: each one is worked out on its own.
- In the window: tools for towns and for single buildings, looks for every road (pavement, surface, planted middle, trees, lines). Over MCP: `create_town`, `place_building`, and all of it in `get_scene`, `update_object` and `delete_object`.
- Houses, monuments, poles and cables go to Unity, and as glTF tiles with three levels of detail into other programs.

### Milestone 3: erosion and materials (2026-12-21)

![The island before erosion, above, and after](docs/milestone-3-erosion.jpg)

![What the island's ground is made of](docs/milestone-3-materials.jpg)

![The lowland](docs/milestone-3-lowland.jpg)

- Erosion is a filter layer. It works on a grid four times coarser than the terrain (8 m on the island), from coarse levels to fine. The coarse ones find out where water goes; the finest carves by the stream power law wherever more than about 4,000 m² drains through a place, lets sediment settle in proportion to what the water carries, and lets ground steeper than the talus slide down. Streams wind instead of following the rows of the grid. Settings: amount, deposition, talus, crumbling, and the usual strength and mask.
- It takes 0.8 s of GPU time for the island, in chunks of 8 to 9 ms, so the window keeps drawing; meanwhile a draft at 32 m shows a quick version. The status bar shows its progress with a Stop button, which turns the layer off. The result is kept while nothing below it changes, so changes above it, such as roads, cost nothing extra.
- It leaves flow, wear and sediment maps behind. Where later layers reshape the ground, such as towns and crater lakes, those traces fade.
- Materials: up to eight, as many as Unity's terrain takes, stacked from the bottom up. Each is one of the nine scans and lies where its rules accept the ground: height, slope, curvature, patches, flow, wear, sediment, moisture, height above the sea, and cover of trees. Rule edges are made ragged. Painting puts a material above all others; Option rubs it out. A panel on the left lists them, and `set_materials` sets them over MCP.
- They are baked on the GPU into two splat maps at half the terrain's resolution (4 m on the island), which the ground is drawn with and which the export writes, so that the studio and Unity agree. `query_terrain` reports what lies at each place, with flow, wear and sediment.
- Plants can follow flow, wear, sediment, moisture and the height above the sea as well.
- The three starter scenes erode, and have standard materials of a warm or a cool climate. Projects of earlier formats get those when they are opened. The format is 5.

### Milestone 4: the Unity export (2026-12-21)

![The studio on the left and Unity on the right, from the same camera](docs/milestone-4-unity-far.jpg)

![Up close, with the boulder that proves the orientation](docs/milestone-4-unity-near.jpg)

- File → Export → For Unity, the MCP tool `export` with the kind `unity`, and `--unity FOLDER` beside `--screenshot` write a folder, `TerrainStudio`, for a Unity project's Assets. It holds the terrain in tiles of 1025 height samples (four by four on the island, 2 km each), eight material weights for each cell of 1024 a side, a terrain layer for each material with colour, normal and mask maps (metal, occlusion, height, smoothness from roughness), the scanned models that objects use, the sun, fog, the sea, a mini-map from above, a manifest, and the editor script.
- The script, `crates/app/unity/TerrainStudioImporter.cs`, builds everything under one object with Terrain Studio > Build Scene. Building again replaces only that object and its own Generated folder. Without glTFast it installs it first and then carries on. Rocks get colliders.
- Unity is left-handed with Z to the north. Places and turns are converted in one place, `unity.rs`. glTFast turns glTF's X round on its own, which makes the turn of a model half a turn about the vertical; Unity measured it so.
- The orientation test: `scripts/unity-test.sh` exports a lopsided world, a ridge and a peak in the north-east and a boulder turned 35° and tilted in its corner, builds it in a Unity project with URP in batch mode, and compares. Every height matches the studio's to the centimetre, and the boulder's box to within 5 cm: it lands in the same spot, facing the same way, on terrain that isn't mirrored.
- Unity 6000.7.1f1 was installed and licensed already, so nothing waited for the user. The test project is made from the Editor's own URP template; glTFast came from Unity's registry, a few MB.

## Measurements

Release build, default window (2560×1600 pixels), camera moving throughout.

| Milestone | Scene drawn at | fps after 10 min | GPU ms | CPU ms | Memory, peak | Project folder |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 1649×1248 | 60.0 (display limit) | 1.5 | 1.6 | 115 MB, 128 MB | 2.1 GB |
| 1 | 1600×1248 | 60.0 after 1 min; the long run was stopped early, as good enough | 10.3 | 2.9 | 355 MB, 381 MB | 3.0 GB |
| 8 | 1120×818 (70%), blended up to 2560×1600 | 46.6 in the tenth minute, 45 to 50 throughout; the slowest 1% of frames at 26 to 30 | 21.5 | 1.3 | 1709 MB, 1807 MB | see below |

The flight of milestone 8 went over the whole island with its jungle, roads, rivers, waterfall and clouds, `--bench 600 --world island --resolution 70`, on 2026-12-21 at night. macOS reported a nominal thermal state throughout.

After milestone 3, `frame_timing island` gives 28.5 ms low at 1600×1248 and 34.6 ms for the slowest tenth, 12.1 ms high up. Without clouds it is 25.1 and 30.2 ms: the clouds of milestone 8 cost 3.4 ms a frame at that size, erosion and materials about 0.3 ms. In the window, at 70%, this is the 45 to 50 fps above. Erosion and materials need some 75 MB more memory, and 40 MB more while erosion runs.

### The jungle of milestone 5, and its roads

`frame_timing island`, without a window, on a cool machine: 22.3 ms low over the forest at 1600×1248, 27.3 ms for the slowest tenth, and 7.5 ms high up. The limit is 33 ms. Single parts, measured a day earlier: bare island 14.4, grass 14.9, undergrowth 16.2, trees 18.9.

With the roads of milestone 6: 24.2 ms in the middle and 30.0 ms for the slowest tenth. With the water of milestone 7: 24.7 and 30.3 ms. Making kerbs and bridges for the whole island takes 0.14 s on all cores, beside the drawing.

The GPU figure in the window is too high, because macOS slows the GPU down while it has time to spare. Without a window, a frame of milestone 1 takes 4.8 ms, and 6.8 ms for the slowest tenth, flying low over the ground.

Rebuilding the example's four layers takes 67 ms at 2049 samples a side, 18 ms for a draft at 1025, and 265 ms at 4097.

Idle, the window uses under 1% of one processor core; hidden, none. macOS reported a nominal thermal state throughout, so this load is too light to warm the machine up.

### The towns of milestone 9

`frame_timing` without a window, at 1120×818 as in the window, in milliseconds: the middle, and the slowest tenth. Driving is 2 m above the street, roofs a flight over the rooftops, high one far above. The limit is 33 ms.

| Place | Driving | Roofs | High |
| --- | --- | --- | --- |
| `city` | 21.7, 24.2 | 27.6, 31.0 | 27.6, 28.5 |
| `renon` | 23.0, 31.6 | 28.6, 30.2 | 26.4, 27.9 |
| `shortcut` | 18.9, 22.7 | 31.4, 36.6 | 28.7, 32.5 |

The paths between houses cost 1 to 2 ms of that. After these measurements the shadows of clouds were made to be redrawn only when they have moved, and the lists of roads got shorter. Compared side by side with the version before the paths, the flight over the rooftops of the shortcut was 12% slower before that and 4% after it. The absolute times have to be measured again on a quiet machine.

After flying through the city the program holds 2.6 GB, 2.63 GB at most. All towns are settled in 0.5 s, beside the drawing. The project folder has 8.3 GB, of which 6.8 GB are build products.

## Known problems

- In Unity each material has one scale, and its terrain repeats textures in a grid. A few hundred metres away the ground shows its average colour, where the studio blends a second, larger scan; up close the repetition shows. A terrain shader of our own with two scales and broken-up tiling would close the gap.
- The Unity export doesn't carry plants by rules, the studio's own models (trees, palms, banana plants), roads, paths, rivers, rice fields or waterfalls yet; its note lists what was left out. The sea in Unity is a plain glossy plane, and the scene's own directional light, if it has one, is left alone beside ours.
- The textures for Unity come from the downloads in the repository, so the app bundle can't export them yet.
- Water that reaches a closed hollow stays there in the erosion, so streams drain at most about half a square kilometre. The large rivers are rivers of their own. Filling hollows for the water's way would give longer streams and deeper valleys.
- Erosion runs all over again when anything below it changes. While sculpting below it, the draft shows a quick erosion; the full one follows a second or two after the stroke.
- Erosion's finest detail is 8 m on the island, and materials change every 4 m; up close their edges are made ragged per pixel.
- The materials panel sits below the long list of layers.
- The MCP tools take 61,000 characters to describe, up from 53,000: towns, buildings, parks and the looks of roads are new. `edit_layers` alone is 14,000.
- The handles, the shelf and importing are tested with simulated input, not yet by hand.
- From more than 2 km away forests are a pattern on the ground. From high up one can see where the trees end.
- Lamps don't shine at night yet, and nothing can be entered: houses are seen from outside only.
- Paths between houses lie on the ground as it is. On a slope they are as uneven as that.
- Kerbs and pavements are drawn up to 420 m away. Further away the ground shows them flat.
- Looked at along a steep stretch, from low down, a river is too bright: it mirrors the sky more than rough white water would.
- Mist is a cloud of faint discs without depth: up close one can see that it is flat.
- Islands have a faint straight shallow band in the sea along their long axis. Its cause is the first octave of the noise that shapes their bays, which is not turned. On Bali it lies under land; on the coast preset it shows a little to the west. Fixing it changes every island, and the drafted roads would have to follow.
- Clouds are a flat layer: from above 1.5 km they are not drawn, and they cast no light of their own colour.
- Blending frames is tested in pictures, not yet in the window while the camera moves fast, where ghosts could show.
- Pinching and two-finger gestures are tested with simulated input only, not yet on the trackpad itself.
- No app icon yet.

## Traps worth remembering

- egui-winit asks for a repaint after every redraw. Acting on that keeps an idle window drawing at full rate (`is_activity` in `window.rs`).
- A number field that is too narrow for its digits pushes its panel wider for good (`NUMBER_PADDING` in `ui.rs`).
- egui panics in debug builds if texture changes are dropped without `clear()`.
- glam 0.34 has no `Mat4::perspective_*` or `look_at_*`; they live in `glam::camera`.
- wgpu 30 mixes up textures on Metal if one pipeline skips a bind group that another one in the same pass uses. Pipelines drawn together share one layout (`Renderer::new`).
- Shadow maps must use the same ground as the camera. Coarser ground cuts across hollows and draws false shadows.
- Mask rules have to judge the surroundings of a place. Judging single points tears holes into a layer.
- Compare GPU times with `frame_timing`, never in the window, and never while the app is open: the two share the GPU, and times double.
- The smooth ground between samples swings past a sharp drop, so ground that has to stay below something needs a gentle start (`below_deck` in `roads.wgsl`).
- The shape of the island's roads is compiled into the program from `island_works.json`: build again after `draft_roads`.
