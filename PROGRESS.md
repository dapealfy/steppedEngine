# Progress

The brief is [TERRAIN_STUDIO_PROMPT.md](TERRAIN_STUDIO_PROMPT.md), the approach is in [PLAN.md](PLAN.md).

**Now:** the prologue of the story can be played since 2026-12-24, from the menu *Story*: see [its chapter](#the-prologue-tomorrow-2026-12-24), and since that evening [the first part of chapter 1](#chapter-1-nobody-part-a-2026-12-24). People, traffic (12 and 13), the player's own character and a night club to walk into are in the game since 2026-12-23, in the working tree and not committed. Since that evening the people in the streets and in the club are thirty new ones, made with Tripo, in forty garments that come in any colour, and they have a mind and voices of their own. Since 2026-12-24 the player has a new body, made with Tripo after a picture that the user sent, and there are 29 different cars, a scooter and three boats. Milestone 9, the towns, is done on the branch `milestone-9`, which holds all milestones before it. Since 2026-12-22 the studio is becoming the game's own engine, and the Unity export is set aside as it is: see [PLAN.md](PLAN.md). Garuda Wisnu Kencana is built on the Bukit (2026-12-22). Play (10), skyEngine (11, with the look of GTA VI as its goal since 2026-12-23) and the traffic lights (the beginning of 13) are in the working tree. The sustained frame rate in the window still needs checking. Nothing is merged into `main` yet: it stands at milestone 2.

**Invented names (2026-12-24, the user's wish):** the island is now Nirwana, and no real Bali street, town, sight or water is named in the game. The list of old and new names is [docs/place-names.md](docs/place-names.md). Older entries below use the old names. The story is in [STORY.md](STORY.md).

## Where to continue

1. The Unity export is set aside (the user's wish, 2026-12-22): no work goes into it, and new features need not reach it. Left undone there: detailed road markings, water, and choosing a Unity project in the app. `scripts/unity-test.sh` still checks placement in a real Unity project.
2. Bandar Udara Dewata, the airport on the narrow neck, is built but not committed: see the last point of milestone 9. Unity gets its glass as plain windows, so the rooms behind it still need a shader for URP. Views: the apron `--world island --eye -1185,63,1901 --target -1020,23,1770`, a hall `--eye -951,+5.5,1814 --target -946,10,1803`, the sign `--eye -878,+5,1742 --target -897,11,1712`. Simpang Tugu Ngurah Rai in front of it, after the real junction (2026-12-22, not committed either): from above `--eye -327,420,2010 --target -327,14,1845`, from the west `--eye -470,110,1905 --target -318,12,1850`, the south mouth of the underpass `--eye -318,13.2,1955 --target -329,10.5,1915`, inside the tunnel `--eye -309,10.3,1792 --target -322,10.5,1810`, the statue `--eye -343,19,1846 --target -310,22.5,1839`. Heights without a + are above the sea. Garuda Wisnu Kencana on the Bukit is built but not committed either: see the last point of milestone 9. Views: from above `--eye -560,260,2400 --target -262,50,2700`, the entrance `--eye -303.5,+1.7,2588 --target -230,95,2790`, the stairs to the statue `--eye -257.4,+1.7,2714.8 --target -230,80,2790`, a face of the cut `--eye -262,+1.7,2662 --target -238,22,2622`. The statue alone, close: `cargo run --release -p studio-render --example buildings -- OUT.png statue --from 0,92,42,0,92,-20`.
3. Run all tests and lint once when a milestone is finished, not after each step (the user's wish). In between, build and look at pictures.
4. `crates/core/examples/build_timing.rs` holds an uncommitted change of the user's. Leave it alone.
5. Set `CARGO_INCREMENTAL=0` for tests. Without it `target/` grows by some 3 GB, and the project folder has to stay below 10 GB.
6. Since 2026-12-22 the studio is the game, so vehicles and people come into it, from milestone 10 on. Before that they were to stay out of the studio (the user's wish).

## Commands

| What | Command |
| --- | --- |
| Open the app | `cargo run --release` |
| Build `target/Terrain Studio.app` | `./scripts/bundle.sh` |
| Draw a picture without a window | `cargo run --release -- --screenshot shot.png` (`--ui` adds the interface, `--frames 16` gathers frames for smooth edges, `--world coast` another preset, `--help` lists the rest) |
| Draft the island's rivers and roads again | `cargo run --release -p studio-core --example draft_roads` (`-- mend` only gives all roads new heights and bridges, `-- ends` leads roads that end in nothing on to the next one, `-- highway`, `-- shortcut`, `-- renon` and `-- rivers` lay one part anew) |
| Look for faults in every road of the island | `cargo run --release -p studio-core --example road_check` (it also names roads that lead nowhere, and should list nothing but two places in the underpass, which lies below the ground on purpose) |
| List the junctions with traffic lights, their roads and their timing | `cargo run --release -p studio-core --example signal_check` |
| Look for houses without a path to them | `cargo run --release -p studio-town --example town_check` |
| Look for walls that flicker because two faces lie in the same place | `cargo run --release -p studio-town --example flicker` (`-- Merak MiniMart` for some kinds of buildings only) |
| Pictures of one kind of building | `cargo run --release -p studio-render --example buildings -- OUT.png KIND` |
| Ten-minute benchmark | `caffeinate -di target/release/terrain-studio --bench 600` |
| GPU time per frame, without a window | `cargo run --release -p studio-render --example frame_timing` (`-- island`, `city`, `shortcut` or `renon`) |
| Time to rebuild the terrain | `cargo run --release -p studio-core --example build_timing` |
| Every kind of layer on one sheet | `cargo run --release -p studio-render --example gallery -- sheet.png` |
| Download textures and models | `scripts/fetch-assets.py` |
| Prepare them for the app | `cargo run --release --bin prepare-assets` (`-- plants`, `-- ground`, `-- town`, `-- club`, `-- crowd`, `-- voices` or `-- sounds` for one part) |
| Make the people in the streets again, or some of their clothes | `python3 -I scripts/character/npcs/make.py CACHE`, then `prepare-assets -- crowd` (`make.py CACHE fit cut --only m-jeans` for one garment; CACHE is any folder outside of the project) |
| Make the people of the story again, or one of them, or their clothes | `PYTHON -I scripts/character/npcs/cast.py CACHE [--only togar f-vest-blouse]` after `make.py`, with the same CACHE and a Python that has numpy and scipy, then `prepare-assets -- crowd`. What is special about each of them is in `cast.json` beside it |
| See the people of the story from close by | `cargo run --release --example crowd -- out.png --play --who bobby,tini --from 0,1.6,1.0,0,1.585,0` (more `--from`, `--face shut,open,brows,smile` and `--sun` in the file). In a street: `PLAY_CAST="bobby,1157,-2231,90;udin,1158,-2230,90"` (name, x, z, heading) with any `--play` picture |
| Make a prop from a model, or make those again whose model or recipe has changed | `scripts/props/make.py add fridge fridge.glb high=2.1 turn=90` or `scripts/props/make.py`, then `prepare-assets -- props`, and build the game again (see the top of the file) |
| See props in the game before anything is built with them | `PLAY_PROPS="bench 1200,-2230,90; ferry 1230,-2210,0" terrain-studio --screenshot a.png --world island --play --eye 1200,+2,-2224 --target 1200,+0.5,-2230` (metres east and south, and which way it looks, in degrees) |
| See the night club Merak as far lit as one likes | `PLAY_TAIL=0.5 PLAY_KITCHEN=1 terrain-studio --screenshot a.png --world island --sun 262,3 --play --eye -1398.7,+1.4,895 --target -1376.9,+7.5,885.5` (both go from 0 to 1: how much of its tail is on, and how far the door of the kitchen is open. In `PLAY_PROPS`, `form:0.6 X,Z,HEADING,HEIGHT` is the rental form with so much of the name written, and `card:0` to `card:7` are the cards at arrivals) |
| Speak what they say again | `target/speech/bin/python scripts/voices/speak.py target/speech/model` after a change in `scripts/voices/lines.json`, then `prepare-assets -- voices` (the model has to be downloaded for it, 3.7 GB in all: see the top of the file) |
| How people look up close | `cargo run --release -p terrain-studio --example crowd -- sheet.png --list` names all, `--who 12,european-f-long` shows some, `--doing scold`, `--face 0,1,-1`, `--seed 3` and more at the top of the file |
| What they do and say about the player, in words | `cargo run --release -p studio-play --example manners -- "1128,-2247;20,1040" stare,steal,hit` (`club` at `-905,1455`; more at the top of the file) |
| The same in pictures and to hear | `PLAY_MEET=1.4 PLAY_FAR=3 PLAY_AT="1,4,6,8" PLAY_FILM=film.png terrain-studio --screenshot last.png --world island --play --eye 1157,+2,-2231 --target 1140,+1,-2250 --seconds 5 --listen film.wav` (`PLAY_STEAL=1` or `PLAY_HIT=9` instead, with `--ride`) |
| Download the sounds | `scripts/fetch-sounds.py`, then `prepare-assets -- sounds` (with a folder after it, it also writes them there as WAV files) |
| Write what one hears at a place to a file | `terrain-studio --screenshot a.png --world island --play --eye X,+2,Z --target X,+1,Z --seconds 24 --listen a.wav` (also with `--ride` and `--drive ROAD`; it prints how loud every sound is there) |
| Make the player's character for the game again | `python3 -I scripts/character/player/make.py WORK` builds him from the models in `assets/downloads/tripo`. WORK is a folder outside of the project where the steps keep their results, so that after a change to the colours of his clothes `--from clothpaint` is enough. Then `python3 -I scripts/character/capture.py assets/people/kupang.glb assets/downloads/moves` (the recordings come with `scripts/fetch-moves.py`), then `prepare-assets -- people`. The man he was before comes from `export.py` |
| Make what people do in films again (telephone, sit down, sign a form), or add to it | `python3 scripts/character/acts/make.py` (needs numpy, the recordings in `assets/downloads/moves` and the clips in `assets/downloads/acts`), then `prepare-assets -- acts`. The table at the top of `crates/assets/src/acts.rs` says what has to stand around somebody for each act |
| How well he moves, in numbers | `cargo run --release -p studio-play --example walk -- "A 1.5, D 2, . 2"` (W A S D and seconds, `r` runs, `j` jumps, `.` is nothing; `--faults`, `--over steps` and more at the top of the file) |
| How he looks doing it, up close | `cargo run --release -p studio-render --example people -- sheet.png 81_18:2.5` for a moment of a recording, or `--shots` for what `walk --shots` wrote |
| Frame rate of the film in the real window, without its sound | `terrain-studio --bench 60 --story door` |
| What the player sees while keys are pressed | `PLAY_KEYS="A 1.5, D 2" PLAY_AT="1.4,1.7,2,2.4" PLAY_FILM=film.png terrain-studio --screenshot last.png --world island --play --eye 246,+8,938 --target 222,+0,913` (with `PLAY_FROM="-2,1,-2"` he is seen from so many metres east, up and south of him) |
| How his face looks from close by, in the game | `PLAY_FACE="0.1,0,0.9; 0.6,0,0.85" PLAY_MIEN="0,0,0,0; 0.6,-0.4,-0.2,0.3" PLAY_AT="2,4" PLAY_FILM=face.png terrain-studio --screenshot last.png --world island --play --eye -1330,+2,868 --target -1345,+1,872 --sun 286,4.8` (metres to his left, above and ahead of his eyes for each column, then voice, brows, smile and lids for each row; with `PLAY_COST=40` it times the first of these views) |
| Build the night club again | `/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python-exit-code 1 -P scripts/club/build.py -- all 48`, the same with `rooms 96`, then `prepare-assets -- club`, and build the game again |
| Look around in it without playing | `terrain-studio --screenshot a.png --world island --play --sun 250,0 --eye -928.90,11.60,1456.52 --target -942.25,12.10,1453.10` (`--also b.png X,Y,Z X,Y,Z` for more places in the same go) |
| Play the story from some part | `terrain-studio --story gold` (`arrivals to_merak rental bike car door field after road call north harbour`, and in chapter 1 `window hungry komang earn supper free`), or the menu *Story* |
| Look at a scene as one sheet of small pictures, and listen to it | `terrain-studio --screenshot sheet.png --story field --every 1.5 --size 640x268 --listen field.wav` (`--during 20,34` for a part of it, `--story gold..morning` for one sheet of every scene) |
| Speak the lines of the story again | `target/speech/bin/python scripts/voices/story.py target/speech/model` after a change in `assets/story/prologue-lines.json`, then `prepare-assets -- story` |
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

![Rooms behind the glass of the airport, though none is built](docs/milestone-9-airport-hall.jpg)

![The check-in hall behind the pavilions](docs/milestone-9-airport-check-in.jpg)

![Dewata at the front of the car park](docs/milestone-9-dewata.jpg)

![Simpang Tugu Ngurah Rai: the roundabout in front of the airport, the bypass below it](docs/milestone-9-roundabout.jpg)

![The south mouth of the underpass, with Naga Anantaboga](docs/milestone-9-underpass.jpg)

![In the tunnel below the roundabout](docs/milestone-9-tunnel.jpg)

![I Gusti Ngurah Rai in the park of the roundabout](docs/milestone-9-ngurah-rai.jpg)

![Garuda Wisnu Kencana: the Lotus Pond cut into the hill, the statue on its top](docs/milestone-9-gwk.jpg)

![Arriving from the car park, through the split gate](docs/milestone-9-gwk-entrance.jpg)

![The stairs to the statue, cut through the rock](docs/milestone-9-gwk-stairs.jpg)

![A face of the cut, from the lawn](docs/milestone-9-gwk-cut.jpg)

![Vishnu on Garuda, close](docs/milestone-9-gwk-statue.jpg)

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
- Houses, monuments, poles and cables go to Unity, and as glTF tiles with four levels of detail into other programs.
- Bandar Udara Dewata, the island's airport, on the narrow neck: runway 09/27 with a parallel taxiway, stands, jet bridges, a control tower and cargo sheds; a terminal of Balinese pavilions in front of a glass concourse of two storeys; a car park with Dewata in red script after the sign that greets arrivals at Ngurah Rai, solid letters on white posts with white seams and flowers, and behind them a garuda and a barong carved after Balinese masks. The glass shows rooms that are not built: the eye's ray goes into a box behind each pane and meets a floor, a ceiling, a back wall, columns, rows of seats, counters, lamps and screens, with sun falling in between the mullions. So the halls move like real ones as one walks or drives past, and they glow at dusk.
- Simpang Tugu Ngurah Rai in front of the airport, after the real junction and the underpass that opened there in 2018: an oval roundabout of four lanes, 185 by 126 m, where the toll road comes in from the east, the road to the terminal leaves to the west and Jalan Kuta Selatan comes down from the north-west. The bypass from Denpasar to Nusa Dua dives below it: slip roads leave its outer lanes and run up to the ring beside a cut, 7 m deep between walls of carved panels with a balustrade of paras and brick, and the road runs on in a tunnel of 150 m, two lanes each way, with pillars of brick and carved paras between them, panels on its walls and light in its ceiling. Naga Anantaboga with gilt collars lie over its two mouths. In the park in the middle, Taman Bundaran Ngurah Rai, stands I Gusti Ngurah Rai in bronze on a plinth of brick and paras, facing the road from the airport, with the police post on his north side, a pavilion, paved walks, a wood in the eastern half and a lawn in the western one.
- Roads can lead one way: round a roundabout or on a slip road, with as many lanes as fit, give-way lines only where traffic arrives, and no zebras. And they can run through tunnels: the ground above stays as it is, with a hole at each mouth, which only the patches of ground there are drawn with; the core builds the deck, the walls, the ceiling and a headwall at each mouth. A camera set by hand may go into a tunnel. Kerbs no longer follow the ground where it falls far away from their road.
- Garuda Wisnu Kencana on the Bukit, between Uluwatu and Nusa Dua, facing Kuta as the real one does, after Wikipedia, photographs and the plan in OpenStreetMap. A hill of limestone with a knobbly top, and cut 18 m down into it the Lotus Pond: a lawn between continuous faces of hewn rock with three slots deep into the hill, grass and shrubs on their rim, and the head of Garuda, 18 m, on a stepped plinth. Behind it stairs climb through a slot in the rock to the statue on the top of the hill: 121 m in all, a white hall with a carved portal, a frieze and guardians, a tower of three slatted storeys, and Vishnu on Garuda, 75 m of copper. Garuda squats on clouds with his wings spread and five feathers raised like fingers at each tip, his hooked beak open; the fan of his tail rises behind in ten stepped tiers of scalloped feathers; Vishnu wears a crown and a collar of gold. Copper has a look of its own: patina in patches, bronze where it stays dry, seams between plates in rows, and barbs on every feather. A street with palms leads from Jalan Raya Uluwatu over the rice fields to a car park below the north face of the hill, with ticket pavilions, penjor and banners, and stairs between nagas and giants up to a split gate of red brick and grey stone with umbrellas. Two new kinds of building, the colossal statue and the limestone court, can also be placed by hand and over MCP. `frame_timing gwk` measures along the street.
- Every road leads somewhere (the user's wish, 2026-12-22): both of its ends meet another road. Only gangs may end, and ways to a beach, a temple, a monument or a car park. 26 ends of streets, main roads and lanes that stopped in nothing now meet the next road, one of them over a new bridge in Ubud, and three roads are new: Jalan Lingkar Danau Batur, a main road all the way round the crater lake, Jalan Raya Kampial from Nusa Dua to the statue on its hill, and Jalan Pantai Melasti, a lane above the southern cliffs to the temple of Uluwatu. There are 75 km of planned roads in one network now. `Scene::dead_ends` finds roads that lead nowhere, and a test keeps the island free of them. No road crosses the northern mountains: every way over them needs some 5 km of bends with cuts up to 12 m deep.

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

### Milestone 10, the cars: 29 cars, a scooter and three boats (2026-12-22 to 24)

![Every vehicle of the game](docs/cars.jpg)

- **29 cars** since 2026-12-24. The user asked for 20 at least, from Sketchfab, because the ones made with Tripo didn't look good: those six are gone. Rimba, Penyu, Semut and Jalak stayed, and 25 are new, all by the same maker. Each can be entered, has somebody at the wheel who fits into it, comes in five colours (the Tafano in four), breaks like the others, and drives in the traffic too, the family cars far more often than the sports cars.
- **All names are our own** (the user's wish): the makes Suryaka, Kitamori, Falkstad, Tolliver and Verrani, and Segara for the canoe. The emblems and the lettering of the real ones are taken off the models and replaced by ours, and nobody has these number plates. No names on the back (the user's wish).
- **A scooter**, the Suryaka Lebah. One is parked behind the first car. It leans into bends and onto its stand, turns its fork with the handlebars, and whoever rides it puts a foot down when it stops. For the physics it has four wheels, so that it never falls over by itself (`scooter.rs`). Whoever rides it stays on it in a crash.
- **Three boats**: the outrigger canoe Segara Camar (31 km/h), the Falkstad Torsk with its cabin (52 km/h) and the inflatable Verrani Ricciola (83 km/h). They lie at anchor off the beaches in water that one can wade through (`harbour.rs`), move with the waves that one sees, lift their bow and plane once they are fast, and leave a wake. **They have no damage** (the user's wish): whatever they run into only stops them.
- **T puts the next one down**: the scooter second, then one car after the other, and a boat for whoever stands at the water and looks at it. F gets in and out, out of a boat only where one can stand.
- **Steering.** Cars turn in more tightly than before (the user's wish): on full lock within 5 to 8 m at 35 km/h, 10 to 15 m at 50, and 29 to 39 m at 80. The truck needs up to 3 m more. None of them tips over or spins by itself, and a slide with the handbrake can be caught. How strong, heavy and fast each one is stands in `kinds/drives.rs`. Until 2026-12-24 the limit that keeps a sliding car from tipping over had a wrong sign and never worked, for any car.
- **Damage** like in GTA 4 or Watch Dogs 2, not as fragile as in BeamNG (the user's wish). Straight into a wall: nothing at 9 km/h, a dent of 5 cm at 20, broken lamps and on most of them a loose bonnet or bumper at 40, and at 60 a nose that is 32 to 39 cm shorter, with burst side windows and lost mirrors on every third. At 100 km/h the bumper comes off, the windscreen bursts, the engine smokes and stutters with some two fifths of its power left, and the car still drives. Glass stays clear until it bursts, without cracks (the user's wish). How it is worked out: `crash.rs` finds the blows, `damage.rs` bends the car, `loose.rs` lets parts fall.
- **The sound of a crash is a stopgap**: the slam of a car door, slowed down. The one that was worked out before sounded "like skeleton cracking" to the user. Real recordings of crashes, free under CC0, are in the Red Library on archive.org: [Crashes](https://archive.org/details/Red_Library_Crashes), [Metal](https://archive.org/details/Red_Library_Metal) and [Impacts](https://archive.org/details/Red_Library_Impacts). `crates/play/src/hearing/crashes.rs` says what is heard when.
- **The camera stays close behind the car**, as in a picture of GTA VI that the user sent (2026-12-23): standing, the car ends just above the lower edge of the picture and fills 21 to 39% of its width, with the horizon two fifths of the way down. It is 1.73 m behind the bumper for each metre that the car is tall, 2.6 m at least, and further back behind the truck, so that all of them look alike. Speed pulls it back by 40 cm and 3° at most: at 125 km/h the car is still 82% as large, where it used to shrink to 56%. On hills it leans with the road, since the roof would hide the way down otherwise, and it rises over cars that stand in its way. The numbers are at the top of `follow.rs`. While driving, the speed and the keys stand in the lower right corner, clear of the car. [Before and after](docs/driving-camera.jpg).
- **Where they come from.** [ASSETS.md](ASSETS.md) names who made each model, which whoever gets the game has to get too. `scripts/fetch-cars.py` downloads 29 of the 33 again without signing in anywhere (ASSETS.md says how to get the first four), and `prepare-assets -- cars` makes `cars.pack` from them in about a minute. What was changed on each stands in `crates/assets/src/garage`: `recipes.rs` for the first four, `alike.rs` for the other cars, `others.rs` for the scooter and the boats, `signs.rs` for badges and plates.
- **Another car** needs its model in `assets/downloads/cars/NAME/model.glb`, a `Plan` in `alike.rs`, a `Drive` in `kinds/drives.rs`, a line in `assets/cars.json` and its maker in ASSETS.md. `CARS_ONLY=NAME CARS_PARTS=1 prepare-assets -- cars FOLDER` draws it into a folder, in red so that one sees what isn't painted, and lists what became of its parts. Then `PLAY_MAKES=Name cargo test --release -p studio-play` drives it through all tests.
- **Looking at them without playing**: `PLAY_CAR=jalak PLAY_LOOK="30,5,1.4" target/release/terrain-studio --screenshot car.png --world island --drive "Jalan Raya Kemenangan" --seconds 3` shows one from 30° to the left of its nose, 5 m away and 1.4 m high. `PLAY_CRASH=60` sends it into a wall at 60 km/h first, `PLAY_CRASH="50,pole,90"` into a pole on its left, and `PLAY_AFTER=2.5` waits for so many seconds after that. `PLAY_FLEET=FOLDER` instead makes such pictures of all 33, whole and after a crash, and `PLAY_FLEET="FOLDER|Vind,Knapp"` of two of them.
- With its back to a gate with bars, a parked car is still seen from behind the gate, because the bars are not solid in the physics.
- Checked on 2026-12-24: 429 tests pass, 99 of them those of the game with all 33 vehicles, and none fails, not even the two that did on 2026-12-23. Lint has two notes left, both in older files. Looked at in pictures: every vehicle from ahead, from behind, from low at the side and after a crash, and the boats at sea and off the beach. How they feel to drive, and how the boats do, is still for the user to judge.

### Milestone 11: skyEngine (2026-12-22)

[Walking on Jalan Raya Puputan](docs/milestone-11-walk.jpg) · [Driving in town](docs/milestone-11-drive.jpg) · [Rice fields in Denpasar](docs/milestone-11-fields.jpg) · [Jalan Raya Bedugul](docs/milestone-11-bedugul.jpg) · [Across the bay, first pass](docs/milestone-11-bay.jpg)

- The sky, the clouds, the roads and the colours were made anew on 2026-12-23: see "The look of GTA VI" below. What follows here is the first version.
- Play uses warmer direct sunlight, a high layer of thin clouds and haze that takes its colour from the horizon. The air map accumulates mist along each ray, starting beyond the immediate foreground and thinning at altitude.
- A half-resolution pass uses the scene depth for contact shading and the HDR image for a soft glow. Both go into the temporal blend. Switching between the editor and Play starts a fresh history.
- The sky and the land share a cloud map. Sunlit cloud edges, light through gaps in trees, cooler shade and soft lens falloff give Play its own daylight. Roads show tyre wear, chipped paint, grain and damp edges. Rice rows pick up the wind and shade the soil. Light passes through leaves and catches the relief of walls and roofs.
- Glass, damp road surfaces and flooded rice plots reflect nearby geometry by tracing rays against the visible depth buffer. Off-screen or hidden objects cannot appear in these reflections. The material falls back to sky and ground light. The sea and lake shaders are unchanged.
- The walking placeholder now has a continuous neckline, rounded shoulders and a patterned shirt. It still uses the simple procedural walk.
- The chase camera sits about 65 cm lower at rest and 85 cm lower at highway speed. It has come much closer since: see milestone 10. The demonstration car is unchanged.
- Play has a small map in the corner and a large one (M): see "The maps" below. Play continues while the large one is open.
- Reproduce the town picture with `target/release/terrain-studio --screenshot drive.png --world island --drive "Jalan Raya Puputan" --seconds 9 --ui --size 1920x1080 --frames 10`. Without `--ui` the picture shows the scene alone.
- The field view uses `--world island --play --eye 246,+8,938 --target 222,+0,913 --sun 227,24 --ui --size 1920x1080 --frames 12`.
- The map orientation, M/Esc and chase-camera tests passed. A GPU test switches between the editor and Play at an odd resolution and checks the editor colours on return. The workspace run passed 249 tests and failed the existing tunnel clearance check in `crates/town/src/underpass.rs`.
- On this Mac, `frame_timing city only driving skyEngine` timed 80 street views at 1120×818, without the window, HUD or physics. Median GPU time varied from 23.68 ms on the first run to 53.36 and 48.91 ms in two comparisons. The corresponding runs without effects took 43.71 and 47.27 ms. Both modes exceeded the 33.3 ms budget in those comparisons. The first run with land reflections measured 24.46 ms median, 28.93 ms for the slowest tenth and 235.24 ms worst. Sustained 30 fps at 70% in Play remains unverified.

#### Street lighting and textures

- Play now samples depth in six directions at three distances to estimate which parts of the sky are blocked. The same samples pick up light from nearby walls and roads. This approximation only sees surfaces in the frame.
- Asphalt uses the fine grain of the pit-lane scan over the existing gravel, with a darker binder, subdued glare, repairs and worn paint. A GPU test checks the brightness of both edge lines against the road in direct sun.
- The height maps for brick, stone and roof tiles shift the texture with the viewpoint and shade recesses facing away from the sun. Plaster picks up larger patches of weathering from the worn plaster scan.
- Bark gains a second scale of relief. The crowns use overlapping twigs from the leaf atlas in both the scene and its shadows. Lower leaves receive more indirect light and new growth catches more sun.
- All 24 renderer tests passed, including the new road marking check. Clippy reported no warnings for the renderer.
- The same 80-view city benchmark on this Mac measured 24.10 ms median with skyEngine and 23.08 ms without. The 90th percentiles were 26.40 and 25.60 ms. Both runs had a long frame at 65 m, 238.82 and 243.83 ms respectively. This measures GPU work without the window, HUD or physics.

#### The look of GTA VI (2026-12-23)

[Before and after](docs/milestone-11-look.jpg) · [The new clouds](docs/milestone-11-clouds.jpg) · [A frame while driving](docs/milestone-11-moving.jpg)

The user sent four pictures of GTA VI as the goal for Play: a deep blue sky, clear air, big round clouds, warm pale asphalt, deep shadows and a bright turquoise sea. All of this is only in Play. The editor keeps its look, except for the light under shallow water and the sea behind palms.

- **Film and lens** (`stock` and `develop` in `output.wgsl`): more contrast, deep shadows that are never quite black, olive instead of poison green, strong colours that get denser instead of brighter, darker corners and a little grain. Bright places spill light over what is around them, and the eye opens in the shade by up to 40% (`glow.wgsl`). In the night club it stays as it is, because the lamps there are made for the screen.
- **Sky and air**: darker blue overhead (`deepened` in `light.wgsl`) and a third of the haze that there was, so hills stay clear. More light from the sky in the shade.
- **Clouds with volume** (`dome.wgsl`, `dome.rs`). Each cloud is a heap of round tops (`heaped` in `sky_maps.wgsl`) with bulges on it. The user found the first ones "too squared": they came from noise on a square grid, so don't go back to that. Where one top takes over from the next, their heights blend (`together`), because a jump there stood in the sky as a flat wall with straight edges. The whole sky is one picture of 1536 × 1536 texels. Every frame fills 16 rows of the next one, and every five seconds or so that one fades in. Water, cars and windows mirror the same clouds, and their shadows lie where they stand. High above them, thin clouds of ice are combed into fibres by the wind.
- **Roads**: warmer, paler and smoother asphalt with skid marks, tarred joints and iron covers (`traces` in `roads.wgsl`). Tail lamps are rows of small lights in a deep red.
- **The sea**: brighter turquoise where it is shallow. The nets of light on its ground had never been drawn, because one wrong digit in `caustics.wgsl` gave every triangle no area. They are now, in the editor as well, and only while there is water within 80 m. The sea behind palms had rectangles of another colour: a mirrored ray that passed behind something gave up. Now it ends in the sky if the sky can be seen there (`traced` in `water_engine.wgsl`, in the editor as well).
- **Motion blur** that knows what is in front (`exposed` in `output.wgsl`, after McGuire 2012 and Guertin 2014). Every place is blurred along its own motion, and what passes in front of it spreads its streak over that, so the player's own car stays sharp. The history keeps how far every pixel moved in its alpha (`motion.wgsl`), and `glow.wgsl` finds the fastest around each square of 24 pixels. The same numbers tell the history when something else was at a place in the frame before (`alike` in `history.wgsl`): lamp posts used to leave a row of ghosts behind as they passed. Water no longer moves along with whoever stands in it, which used to smear the foam around the player's legs. Cables write their depth now, or they would break up into dots.
- **The two far shadow maps take turns** in Play (`Turns` in `frame.rs`), as long as they still cover what is in view. In a film all four are drawn in every frame.
- **Shadows on a car that the camera goes along with** keep still: `Renderer::set_company` says where that car is, and the two finest maps move in steps of their own points measured from it, not from the ground, where the points used to wander over the paint in every frame. A map also keeps its size until what it shows has clearly changed, and is never so small that its points are finer than a place on the island can be told (`least`). In those two maps a car throws the shadow of the same version of its model that is shown (`shade` in `cars.rs`): the coarser one used to lie in front of the paint here and there and blacken it.
- To look at it: `PLAY_COST=30 PLAY_SEEN=frame.png` with a drive, as under the cars of milestone 10, saves the last frame just as the player sees it, with its motion blur. `PLAY_WEATHER=Overcast`, `Rain` or `Downpour` picks the weather. With `FRESH_SHADERS=1` the program reads most shaders from the source folder when it starts, so a change to one needs no build.
- Checked on 2026-12-23: 391 tests pass, and after the last change to the clouds the 120 of the renderer and the app once more. Two fail, neither because of the new look: the tunnel clearance check in `crates/town/src/underpass.rs`, as before, and the chase camera check with the new car "Fleet MPV 1", which fills 36.8% of the picture where less than 36% is allowed. Lint has nothing to say about the renderer. Looked at in pictures: the street, the bay, the toll road, the beach, the rice fields, Bedugul and Uluwatu by day, the first few also at sunset, under a grey sky and in rain. Not tried: a long session in the window, so neither how it feels while playing nor how warm the laptop gets.

### Milestone 12, first half: sound (2026-12-22)

- Play is no longer silent. Around the player one hears the surf, waves on rocks, lagoons and the sea from afar, wind, leaves and palms, rivers and waterfalls, forests, insects, cicadas around noon, rice fields with their bamboo rattles, villages, the city, roosters in the yards, and a gamelan in a temple or hall every few minutes. With a low sun, crickets, frogs and geckos take over from the birds.
- Everything comes from where it is: louder close by, duller from afar, and from the left or the right. Hills hold back the sea, and in a tunnel or a fast car everything outside is quieter. Leaves and wind follow the same gusts that move the plants.
- Steps sound different on hard ground, sand, grass, below trees and in water. The first ones on asphalt came from a street in Pavia and rang like metal (the user's remark), so they are now a dull thud with a little grit.
- The car has doors, a starter, an engine with five gears, tyres, wind, gravel, squeals, splashes and bumps. The engine is a recording cut into its single firings, which are laid out again as often as it fires, with an exhaust on top.
- − and + change the volume, N turns the sound off and on. It is remembered in `~/Library/Application Support/Terrain Studio/volume`. Pictures and tests are silent.
- 34 sounds out of 30 recordings, 172 MB in `sounds.pack`: see [ASSETS.md](ASSETS.md). Long ones are read from the disk while they play.
- Loudness over 24 s, in LUFS: beach -26, waterfall 40 m away -26, mountain top -26, forest -27, village -33, fields -34, city -35; a drive on Jalan Raya Uluwatu -27. Steps in the city stand about 10 dB above it.
- What it costs: 0.02 ms a frame, and 2% of one core for mixing.

### Milestone 13, the beginning: traffic lights (2026-12-22)

![A car waits at the lights on Jalan Raya Puputan](docs/traffic-lights.jpg)

- 33 junctions have traffic lights, with 114 roads that lead up to them: all 20 where two big roads meet, 8 of 33 where a street meets a big road, and 5 of 38 among small streets. "Big" is a main road or one wider than 10 m. Alleys, toll roads and roundabouts have none. Which ones get lights follows from the roads (`crates/core/src/signals.rs`), so they appear and vanish as roads are drawn, and nothing is stored.
- They look like those in Denpasar, after the user's photo: a tall grey pole with an arm that two ropes hold up, a black box with three lamps lying on the arm, red on the left, an upright one on the pole, and a small one with a red and a green man for people on foot. Where a road has a planted middle, the pole stands on its end in front of a warrior of stone with a chequered cloth, and else at the left kerb.
- As one drives up: the line, the lights, the zebra crossing, the junction (the user's wish: the lights come before the crossing). Roads without a pavement have no crossing, and there all of it stands closer to the junction.
- One road after the other has green, for 10 to 16 s by its width, then 3 s of yellow and 2 s of red for everybody. The clock that also moves the wind and the waves drives them. The meshes never change: the shader works out which lamp is on, from the same numbers as `Timing::at`.
- The test driver stops at red. On Jalan Raya Puputan it waits 87 s at 5 lights, on Jalan Raya Uluwatu 16 s at one. Nobody else is on the roads yet, and the player may drive on.
- A pole has about 1,200 triangles up close and 9,000 with its warrior, 500 and 1,500 from 70 m on, and some 100 beyond 210 m.
- Checked on 2026-12-22: 309 tests pass. One fails, as it did before the lights: the tunnel clearance check in `crates/town/src/underpass.rs`. Lint has nothing to say about the lights.
- Views: from the car `--drive "Jalan Raya Puputan" --seconds 140`, from above `--eye 17,+13,1036 --target 42,+0.5,1051`, a small junction in Singaraja `--eye 1128,+2,-2247.5 --target 1150,+3.4,-2245.5`, all with `--world island`.

### Milestone 12, second half: people (2026-12-22 and 23)

![Thirty people, each in clothes of their own](docs/npcs.jpg)

- **Thirty people**, after three sheets of pictures from the user: five men and five women whose families come from East, South and Southeast Asia, Africa and Europe, each with short, medium and long hair. Tripo made a model of each from the pictures. They are nobody in particular.
- **Forty pieces of clothing** from Tripo as well: 15 tops and 5 trousers and shorts for men, and 20 pieces for women, from tops, jeans and a skirt to dresses, a jumpsuit, a kebaya, a kaftan, a swimsuit and two bikinis. Swimwear is only worn at the beach. Shoes are our own: trainers and two kinds of sandals.
- **Chance puts them together** (`crates/assets/src/crowd/mix.rs`): there are 104 ways to combine the clothes, on 30 heads, with shoes, a height and a build. The game holds 270 such people ready, each head in nine sets of clothes, and gives whoever comes along colours of their own. It avoids faces and clothes that are already around. `EACH` and `NEVER` in that file say how many there are, and what doesn't go together.
- **All fabrics can be dyed**, as the cars can be painted (the user's wish). `clothes.py` notes for every texel how much of the fabric's own colour it shows, and the shader puts the new colour in there. Prints, seams and buttons stay as they are, and patterns turn their hue. Where plain cloth of two colours meets, the seam is a mixture of both, so that no old colour shines through there. In the armpits, which one sees once an arm goes up, Tripo had left many men's shirts grey: they have the colour of the cloth around them now. The colours are in `crates/play/src/crowd/wardrobe.rs`, a list for each kind of fabric.

![The same five people four times, in other colours](docs/npc-colours.jpg)

- **How they are made:** the 15 men have one body in common, the mean of all of them, and the 15 women another one. All clothes are fitted to these two, so everybody can wear everything, and hang on the bones that the game has had all along. Tripo's own skeletons don't fit those, so they weren't used. `scripts/character/npcs/make.py` does all of it in Blender, and `tripo.json` beside it says which model in the user's account is which. `prepare-assets -- crowd` packs them into `npcs.pack` (114 MB) with five levels of detail each.
- **Their heads are as large as the main character's** (the user's wish, 2026-12-24). Tripo made them up to a fifth larger than his. `heads.py` measures every face, from eye to eye, down to the mouth and the chin, and across the cheekbones, and makes the head as large as his, and women's a little smaller. Hair that stood far off the skull lies closer to it now.
- **Detail lies where one looks:** each face keeps a share of the triangles for itself at every distance, or curly hair would take nearly all of them. The pictures are laid out so that nothing is stretched or lies on something else: folds, button strips and trouser legs, which were blurred at first, are as sharp as the rest. Strands of hair that Tripo gave the colour of the face have that of the hair now, so they can be dyed along with it.
- **Faces move:** they blink, their lips follow the recording of what they say, and brows and mouth show whether they are angry or frightened. Up to 46 of them are drawn around the player.
- All movement is worked out while the game runs, and none of it is recorded: walking at any speed with feet that stay where they were put down, on slopes and steps too, running, turning, looking around, phoning, talking, listening, a look at the watch, folded arms. Skirts and long hair swing.
- The ten people from before and their 23 outfits are not in the game any more. Their files are still there: `scripts/character/crowd` (of which `body.py` and `wear.py` are still in use), `assets/people/crowd`, `crowd.pack`, `docs/people.jpg` and `docs/hit.jpg`.

### The people of the story (2026-12-24)

- **Mister Bobby, Udin, Bu Tini, Pak Nyoman, Togar, Pak Gede, Ibu Komang (`komang`), Kadek (`kadek`), Rusli (`rusli`) and Lex (`lex`)** are there for films that see them from one metre away. `Look.cast` holds the name of whoever belongs to the story, `Play::poses(name, place, heading)` puts them somewhere, and `Face` and `Mien` move their faces as those of everybody else. Nobody in the streets has their faces or their nine garments: Bobby's silk shirt, the jacket and the vest of RydeGo, Kadek's older jacket, the shirt of a watchman, Togar's black polo shirt, Rusli's undershirt with a towel and shorts with rubber boots, and Lex's creased linen shirt. Between them stands `guard`, the doorman of the kitchen, who has a head and hands like people in the streets.
- **A head has 45 to 60 thousand triangles** from close by, and a picture of 2048 x 1024. Its coarser versions have some 20 000, 7500, 700 and 220. Rusli's two coarsest keep 2200, because his hair is made of many small pieces: with fewer triangles his whole head was gone a few metres away (`fewer` in `crowd/build.rs` stops before that now). Tripo made each bust from a description: about two million triangles that hang together like clay. `cast_face.py` pulls the face of MakeHuman's base mesh over it, so that lips part and lids shut. Hair, ears and caps stay as Tripo made them, but coarser.
- **What Tripo doesn't give comes from us:** eyes behind the lids, with a wet corner and an iris that is as dark as with most Indonesians, lashes, teeth and a tongue, single hairs of the brows and beards, pores, and how wet lips and noses are. `cast_touch.py` takes the light out of Tripo's pictures, or every cheek would have a shadow painted on.
- **Arms and hands of their own**, with nails, veins, hair and fingers that bend one by one: `cast_arms.py` takes them from the player's character, and `cast_hands.py` makes them as long, thick and old as each of them needs them. The acts still know only two joints to a hand. `crates/render/src/crowd/fingers.rs` tells from those which shape of `scripts/character/acts/hands.py` is meant, and bends every finger for it.
- **Cloth.** `cast_folds.py` hangs Bobby's silk shirt on him as real cloth hangs, and `cast_print.py` draws its feathers, cut out of printed silk like any shirt. In its opening `cast_chest.py` gives him a chest with collarbones, a mole or two and hair. All of these garments have pictures of 2048 x 1024 with their finest folds. From close by, what the cast wears is drawn as it came (`Kind::Woven`): fewer triangles had bent the letters of RydeGo and torn holes into collars. What hangs over trousers moves as they do there, and gives way to thighs that come up when somebody bends (`cast_lifts.py`). Small holes get a patch, and the torn collar of a RydeGo jacket gets a black band around its edge (`over`, `patched` and `bound` in `cast_cloth.py`). `m-rider-jacket-old` is Kadek's own, cut out of the same model as Udin's: bleached by the sun, dark at the hem and beside the zip, with the mud of a wheel up its back, and with cuffs that lie outside of his wrists (`sleeved`). In the game only his has the band and such cuffs so far. The file of Udin's (`m-rider-jacket`) is from before the band, and it has holes in the back of its collar and wrists that come out through the cuffs.
- **Ibu Komang, Kadek, Rusli and Lex have no model of their own.** `cast_blend.py` pulls the fine skin of somebody who has one over the face of somebody from the streets: Bu Tini's over that of `southeastasian-f-medium`, Udin's, without his beard, over that of `eastasian-m-long`, Pak Nyoman's over that of `southeastasian-m-medium` for Rusli, and Pak Gede's, much paler, over that of `european-m-medium` for Lex. The heads from the streets alone have some ten thousand triangles and one pixel to a millimetre, which is too coarse for one metre. `streets.json` says where their eyes and lips are. Whatever old hair had hidden is made anew. Ibu Komang and Kadek have Udin's ears, Rusli and Lex those that belong to their skin. `cast_hair.py` lays new hair lock by lock (`bun`, `flat`, `crop` and `swept`), and its strands are drawn for every pixel of the picture. Stubble is drawn hair by hair (`stubble` in `cast_touch.py`). "made of" in `cast.json` says all of this for each of them, so that somebody new needs no model at all. `cast_mend.py` closes the small gaps that thinning left in the heads of Rusli and Lex.
- **Lex is the only European among them:** ash-blond hair that turns grey, and light eyes (`iris` in `cast.json`; everybody else's are brown). His sunglasses are pushed up into his hair (`cast_things.py`), and a dozen bands of old festivals sit on his left wrist (`banded` in `cast_hands.py`), without any word on them.
- **What Rusli and Lex wear** comes from `cast_worn.py`: the tank top and the cargo shorts of the streets with finer pictures of their own, a towel that has been laid around his neck as real cloth falls, and rubber boots that are built around his legs. They belong to the shorts, so that he counts as barefoot. Lex has the linen shirt of the streets with new creases, sweat and wine on it.
- **The shader** (`crowd.wgsl`, `FINE`, `WOVEN`, `HAND`) treats their skin as skin: light comes out of it again a little further on, redder than it went in. Noses throw a calculated shadow, since the shadow maps are too coarse for a cheek.
- `scripts/character/npcs/cast.py` makes all of it again. The models are in the user's Tripo account, listed in `tripo.json`.

### The NPC engine: what people think, say and do (2026-12-23)

![Somebody minds that the player stands there. A driver gets up and goes back to the stolen car](docs/npc-engine.jpg)

- **Everybody has a mind** (`crates/play/src/crowd/mind.rs`): a nature of their own (temper, nerve, heart, how gladly they talk, patience), feelings that rise and pass, and a memory of what the player did to them and to their friends. It knows nothing of walls and roads and can be tested by itself. `streets/deeds.rs` tells it what somebody sees, and moves them.
- **Whoever stands in front of somebody** hears "what are you doing?" after 3 to 5 s, then "what do you want?" and "leave me alone", and then they go. In a group one of them speaks for all, the others look round, and if one leaves, they all do. They also mind somebody who follows them for long, walks into them or almost runs them over.
- **Whoever takes a car** has its driver on the ground and then behind them: they shout, run after it, tear into the player once the car stops, and call the police. Whoever sees it stops, holds their head or films it. If the car is gone for good, they give up and get their breath back.
- **Whoever hits somebody** shocks everybody around. Friends run there, kneel down and shout for help, somebody calls an ambulance, and friends and those who can get up again come and let the player have it. The timid run away. People remember the player for a while and say so when they meet again.
- **Small talk:** friends chat in turn with gestures, some phone with a phone in their hand, some greet the player and wave, and drivers whom the player blocks complain.
- **27 kinds of lines, 1103 recordings by 12 voices**, ten in English and two in Indonesian. The text is in `scripts/voices/lines.json`. Everybody has a voice and a pitch of their own, six out of ten one that suits where they seem to come from. Nobody repeats a line soon, and at most two people chat and four shout at once where the player hears it. `hearing.rs` places them in the room, and behind walls and car windows they are muffled.
- **Every line is spoken with the feeling of its moment** (2026-12-24): puzzled for "what are you doing?", furious for "my car!", horrified, in pain, soothing, amused. The voices of macOS, which came first, read all of it in the same flat way ("too robotic, no intonation", said the user). Now a speech model, VoxCPM2, makes the voices up and gets a description of the feeling with every line. `speak.py` lets each voice say a few sentences calmly, upset, shouting and hurt, and speaks each line from the sample whose mood it has. Then macOS writes down what it hears, and whatever it gets wrong is spoken again, as is what lasts too long or breaks off. The model may be used for games that are sold: see [ASSETS.md](ASSETS.md).
- **Checking it without playing:** `manners` tells second by second who does and says what (see the commands above), and `PLAY_MEET`, `PLAY_STEAL` and `PLAY_HIT` film it. The tests are in `mind.rs`, `voice.rs` and `streets/stage.rs`.
- Checked on 2026-12-23: 415 tests pass in the release build. Two fail, and neither has to do with the people: the tunnel clearance check in `crates/town/src/underpass.rs`, as before, and in `crates/play/src/car.rs` the one for how large a car is in the driving camera, which stops at the new Fleet MPV 1. Lint has six notes left, none in what is new here. What only playing can tell is still open: how the voices sound, and whether people get angry too soon or too late.

### Milestone 12: the player's character (2026-12-23)

![He turns round, runs, jumps, stands around, climbs stairs and wades into the sea](docs/play-character.jpg)

- The player was a man from Kupang at first, whom the user made with Codex in Blender (`assets/people/kupang.blend`). Since 2026-12-24 he has a new body, which Tripo made from a picture that the user sent: broad shoulders, short black curls, a moustache and a goatee. His sleeveless shirt in charcoal, his black shorts and his white shoes come from Tripo as well.
- `scripts/character/player/make.py` puts the new body onto the old one's bones, so that every recording fits him, and gives him the old eyes, beard and brows. It parts the fingers, which Tripo had let grow together, draws real hairs along the modelled curls, and pulls the clothes over him. The skin below them is left out, or moves with them close to a hem, so that nothing comes through, and a smooth band is sewn along every opening, where Tripo's edges were ragged. The cloth under a band lies inside it and is as light as the cloth beside it, or dark patches show up along the hem in the shade.
- He has four levels of detail, from 384,000 triangles down to 2,200. The two coarser ones make single places out of some that the picture of his skin shows apart. `mend` in `build.rs` then puts each triangle back into one piece of the picture, or it shows whatever lies between them, such as a dark spot on the shoulder. A frame takes as long as with the old one, and he walks over kerbs and steps like the old one (20 walks each).
- Where an arm swings far back, the deepest fold of the armpit turns inside out and comes through the skin beside it. `people.wgsl` goes by the normal there, not by the way the triangle goes round, or a dark patch flashes up at every stride.
- All the frames that go into one picture (`--screenshot`, `PLAY_FILM`) show the same moment. The renderer still took people and cars for moving in them, so a man who walked had a face without eyes in every film, and ragged edges. Now nothing moves in a picture. The window never had that.
- Five minutes of motion capture from Carnegie Mellon University are fitted to his bones by `capture.py`. For starts, turns and stops, `crates/play/src/body.rs` matches where he is going with the position and speed of his feet and hips. Once he is up to speed, it matches the planted foot to a complete walk or run and keeps that stride until he changes course or pace.
- The shoulders and hips can turn against one another without steering the player. He shifts his weight over each supporting leg, swings the opposite arm forward and brakes over the leading shoe. A raised heel pivots around the ball only while that foot bears weight.
- The line from his hips to the middle of his shoulders guides how far he leans forward. Each standing and travelling pose is corrected before it blends into the next, so he stays upright when he stops or begins a gesture. The neck and head share the adjustment to his gaze.
- In level-ground trials he reverses direction in about 0.6 s at a walk and 1.3 s at a run. Releasing the keys after three seconds of walking or running brings him below 0.25 m/s in about 0.6 s.
- F sends him to the front door, around the car if necessary. He opens it, ducks under the roof, draws his feet inside and closes it. While driving he stays visible with his hands on the wheel. F also takes him back out. The door, glass, mirror, body and camera share a 2.15 s transition. If a wall or another car blocks the driver's door, he uses the other side when there is room.
- Feet that stand stay where they are: they slide by less than 1 cm/s on level ground. They stand on kerbs, stairs and slopes, and are lifted over what lies ahead of them. Steps sound when a foot comes down.
- While he stands he breathes, shifts his weight, and every 4 to 9 s looks to one side for a moment. Heads turn softly, within about half a second (`Looks` in `crowd/actor.rs`). Until 2026-12-24 he did one of seven recorded things every few seconds, such as rubbing his face or scraping the ground with a foot. The user found that disturbing, so they are gone, and nothing like it should come back.
- He crouches before he jumps, 0.2 s at rest and less at a run, and his knees give way when he lands, more so after a deep fall. A running jump is a long stride.
- In a crowd he keeps his way while people make room, instead of changing his mind at every shove.
- He is meant to look solid (the user's wish): level chin, loose fists, palms to the thighs, a wide stance. `capture.py` puts that on top of every recording. A walk that swung its hips and leaps that looked like ballet were left out. In one recording of somebody standing around (79_94) the knees were bent backwards, so while he stands `capture.py` keeps them ahead of the legs.
- Since 2026-12-24 his face moves. `mouth.py` cuts his lips apart where they meet, and builds what one sees between them: teeth, gums, a tongue, and a dark hollow. `face.py` works out how far each corner of his face goes when the lids close (around the ball of the eye, which takes two of the eight shapes), the mouth opens, its corners go up or down, the brows go up or together, and the lips are pushed forward. `shade.py` works out how light each place is then. All of it comes with `people.pack`, and `people.wgsl` adds it up. What a face doesn't do costs nothing.
- He blinks by himself, and his eyes rest on something and stay there while the head turns: see `crates/play/src/expression.rs`. `Play::face_mut` gives a story his `Mien`, `Play::watch_with_eyes` tells his eyes where to look, and `Play::head` says where they are.
- While he speaks his jaw follows how loud he is, and his lips form sounds that are made up, or those of his words: `Speech` (in `crates/play/src/speech.rs`) lays the letters of a line along how loud its recording is, and `Play::form_lips` hands that to him. So his lips meet for the two b in "Bobby". When each word is really heard nobody has written down: compared with what the speech recognition of macOS says, they are 0.08 s off on average.
- With his face at rest he has to look exactly as before. Compare pictures from before and after a change, and measure them: once his irises had become twice as bright in the sun, and that was hard to see without the old picture beside it.
- What he is made of from close by (`crates/assets/src/people/build.rs`): the finest of his four versions keeps his head, neck and hands as they came, and is drawn from 500 pixels a metre on, which in a film is closer than 3 to 5 m. The coarser ones are made with `meshopt`. Its weights for normals, colours and shares of bones have to be `metres / (allowed error * length of a side)`, see `MAY_BE_OFF`: with weights that were hundreds of times too small every coarser face came out crumpled.
- What lies on his skin is drawn where it was at rest, and then turned along with the skin (`held` in `people.wgsl`). Pores that chose their planes by the world became streaks as soon as he turned.
- Over his forehead and in front of his ears his hair gets thinner over 14 mm, around an even line that `hairline.py` lays through the teeth of the triangles there. Beyond their edge that is painted on his skin, before it `people.wgsl` lets skin show between the hairs in the same way, and single short hairs lie over both. Before that the hair ended there like cut out of cloth.
- Frames are put together over time. The head and the hands of everybody are movers of their own (`People::limbs`), or a face that turns is smeared; and because their boxes cover what is beside them too, only pixels that say that they are a body (an alpha of 1.02 in the scene's picture) go along with them.
- A fight shows on him: `wet` with sweat, `hurt` by blows and `mud` in a mood of the film, each from 0 to 1. They are not part of an expression, so a mood that says nothing about them leaves them as they were, and the first mood of a scene has to say them again. `mud` lies where he had his face in it: on his left cheek, his brow, his nose and around his mouth, as a smear with grains and crumbs that stand out, and on his front, his hands and his legs.
- Whoever shows a face from close by has to set a lens (`Renderer::set_lens`). What that is focused on gets the first of the four shadow maps for itself if it is closer than about 4 m. Without it a point of that map is centimetres wide, and the nose throws no shadow.
- He costs 0.1 ms a step of the physics. On the GPU it depends on how much of the picture he fills: where his face reaches from edge to edge at 2560x1600, shading him takes about 5 ms of a frame, and about 10 with sweat, bruises and earth on him. Patches, pores and crumbs look up their random numbers in a small table (`chances` in `crates/render/src/people.rs`) and leave out the sides from which a surface is hardly seen. That saves about 2.5 of what were 12 ms.
- Next to a lamp only drops of sweat may mirror it as a point, and earth hardly at all, or his cheek looks covered with leaf gold.
- Judge him by pictures as well as by numbers: the first walk had good numbers and looked wrong.

### Milestone 13, second part: traffic and people in the streets (2026-12-23)

![Somebody is hit by a car, falls and lies there](docs/npc-hit.jpg)

- **People.** Up to 46 around the player: on pavements, on the paths to the houses, at the beach, alone or in pairs. They cross where there is a crossing, wait for green, make room for each other, and stop or step aside for a car. They come and go where nobody sees it.
- **Traffic.** Up to 28 cars within 235 m, in all 29 models of the game (since 2026-12-24) with other paint, and with somebody at the wheel. They keep left, slow down for bends, keep their distance, stop at red and for people who cross, let others go first at junctions and roundabouts, fall in line where two lanes become one, and get around what stands in their way.
- **Crashes.** A car of the traffic that is hit becomes a car like the player's: it is pushed away, bent, loses parts, and its driver goes on after a while, gets out, or leaves the wreck there. F takes a car from its driver, who is pulled out, gets up again and comes after the player (see the NPC engine above).
- **Whoever is hit falls like a rag doll** of 13 pieces: over the bonnet, off the roof, against a wall. They lie there, and most get up again after some seconds. They stay solid all that time: a car that drives over them is lifted by its wheels, and may push or drag them. Nobody ducks when a car comes (the user's wish): they jump aside, run, or are too late.
- **People are easy to hit** (the user's wish, asked for twice): of 100 people at whom a car is steered straight, 99 to 100 are hit at 30 km/h or faster, from ahead, the side and behind. At 14 km/h it is 79 to 100. The numbers are in `how_many_are_hit` in `stage.rs`.
- **Walls stop people** as they walk, run and fall. A body that a car pushes against a wall stays on its side, because each piece is checked against the walls between it and the chest.
- Each car has a second, smooth hull that only people touch (`hull_of` in `car.rs`), so that they roll over the bonnet instead of sticking to its edge. Everything firm has to stay out of its way (`firm` in `land.rs`). Before that, poles left no dent, since the hull caught the blow.
- Cars are drawn in four versions, from 124,000 triangles down to 2,000 for the heaviest, by how large a mistake would look on the screen (`coarse.rs`). The player's own car is always complete.
- Checking them without playing:
  - `cargo run --release -p studio-play --example chase -- "20,1040;1128,-2247" 120 45` drives at people with a clumsy keyboard and counts hits. `WALLS=1` reports whoever gets through a wall, `JAMS=1` where the car gets stuck, `SLOW=1` slow steps, and with `DREAM=1` nobody notices the car.
  - `PEOPLE=1 cargo run --release -p studio-play --example traffic -- "55,1051" 150` lets the traffic run and reports long waits, hard braking, cars in each other and people run over. `RAM="14,0"` drives into somebody every ten seconds.
  - `cargo run --release -p terrain-studio --example crowd -- sheet.png` draws the people up close. `--hit 9,90 --at 0,0.2,0.5` shows how one of them falls, and the top of the file lists the rest.
  - `PLAY_FILM=a.png PLAY_AT="0.2,0.6,1.5" PLAY_HIT=13`, together with `--screenshot b.png --world island --play --ride --eye X,+2,Z --target X,+1,Z --seconds 4`, films a hit in the game. `PLAY_RAM="14,0"` rams a car, `PLAY_STEAL=1` takes one, and `PLAY_COST=40` measures frames instead, without people or cars if `PLAY_ALONE` says so. All of them are explained in `crates/app/src/play/film.rs`.
- Checked on 2026-12-23: 347 tests pass in the release build. One fails, as it did before: the tunnel clearance check in `crates/town/src/underpass.rs`. Lint has five notes left, all in older files.

### The night club La Selva (2026-12-23)

![The dance hall, the bar hall, the lounge, the velvet bar, the terrace on the roof, the garden, the cinema and the room with the mirrors](docs/club.jpg)

- **A night club to walk into and explore**, on the west side of Jalan Legian in Kuta; the map calls it CLUB. It is modelled on La Favela in Seminyak after photos and descriptions of it: old brick, peeling paint, worn wood, chandeliers, junk from everywhere and plants. Its name and all names on its signs, posters and bottles are made up. The tool for buildings can put another "Night club" on any level plot of 28 by 44 m. Whoever presses Play while the camera is inside, in the garden or on the roof begins right there (`standing` in `crates/town/src/club.rs`), and the car waits in the street.
- **Its rooms form a ring**, so nobody has to turn round: a gate in an old wall, a garden with a pond, a red bridge and a bar of its own; the bar hall; a lounge below paper umbrellas; a hall with stairs, and a room with mirrors behind it; the dance hall with a stage, a film, a mirror ball and a gallery. Upstairs follow a small cinema, a bar in red velvet, and the terrace on the roof with a clock tower and a little castle.
- **Blender builds it** from `scripts/club/plan.py`, room by room. `kit.py` and `pieces.py` know walls, arches, stairs, lamps and strings of bulbs, `props.py` simplifies 84 models from Poly Haven, `drawings.py` draws what nobody has scanned (pressed tin, tiles, peeling paint, gilding, posters, labels), and `film.py` the film on its screens. 1,161,000 triangles in 749 groups.
- **Its light is worked out in advance** by Cycles (`bake.py`): for every corner, for a map of the large walls and floors, and for places in the air, by which people and glasses are lit. The sky and two sets of coloured lamps over the dance floor are kept apart, so evening falls through the windows and the washes follow the beat. `rooms.py` takes the pictures that bottles, brass and the pond mirror.
- **Mirrors show who stands in front of them** (`mirrors.rs`): the closest one within 16 m draws people, the player included, a second time.
- **Guests** (`crates/play/src/crowd/party.rs`): 214 places to dance, sit, stand, lean, serve, play music, or do one's hair. Chance leaves some empty, and at most the 46 closest people one can see are moved and drawn. Most of the dances come from recordings of real people, three salsa dances for two and three people on their own, cut to loops that keep the beat (`dances.py`); the rest is calculated (`party/dance.rs`). Drinks have glasses and bottles in people's hands (`glasses.rs`).
- **They talk** over the music with the voices of the people in the streets (`party/words.rs`), louder the louder it is, and staff greet the player. Whoever stands or sits in a group minds a player who stares at them, a little later than in the street. Dancers don't.
- **The music** is Latin house of our own, 96 bars that go round in a circle, calculated by `music.py`. `hearing/tune.rs` says how loud and how muffled it is in each room, in the garden, in the street and further away.
- **Only what one can see is drawn.** `seen_from` in `crates/town/src/club.rs` goes from room to room through its doors, and each room is cut to the part of the picture in which its door lies. Far away, plain walls in the town's own mesh take its place.
- **Things that surprised us:** a wall that two rooms share has to belong to both (`share` in `crates/assets/src/club.rs`), or it is missing when only one of them is in sight. A new countdown needs its film right behind it in `materials.py`.
- After changes in `scripts/club`:
  - `club() { /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python-exit-code 1 -P scripts/club/build.py -- "$@"; }` makes the rest short. `club look a.png X,Y,Z X,Y,Z` takes a picture, with x to the right seen from the street, y inwards and z up.
  - `club all 48`, then `club rooms 96`, 7 and 6 minutes on the GPU, need most of the memory: nothing else should run. Then `cargo run --release --bin prepare-assets -- club`, and build the game again, because it carries `assets/town/club/club.json` in itself. If only places or solids changed, `club list` is enough.
  - `python3 scripts/club/dances.py`, `drawings.py`, `film.py` and `music.py` run alone. After `music.py` comes `prepare-assets -- sounds`.
- Checking it without playing:
  - `terrain-studio --screenshot a.png --world island --play --eye X,Y,Z --target X,Y,Z --also b.png X,Y,Z X,Y,Z` takes several pictures in one go. `PLAY_TOUR="a.png|X,Y,Z|X,Y,Z|2; …"` goes from place to place while time passes, and with `--listen a.wav` it also records what one hears on the way.
  - `cargo test --release -p studio-render --lib -- club` looks from guests' places to all sides for holes in the walls, from every sixth place, or from all with `CLUB_EVERY=1`.
- Checked on 2026-12-23: 392 tests pass in the release build. Two fail, and neither has to do with the club: the tunnel clearance check in `crates/town/src/underpass.rs`, as before, and in `crates/play/src/car.rs` the one for how large a car is in the driving camera's picture, since the new car Fleet MPV 1 is a little wider than it allows. Lint has six notes left, none of them in the club's files.

### Props from Tripo (2026-12-24)

- **Single things that are modelled as finely as cars and people:** the boats, benches, crates, bags and the airliner of the prologue, and the shelves and pumps of its shop. `Prop` in `crates/town/src/props.rs` lists them, and says at its top how a building or the story puts one somewhere. ASSETS.md says where they come from.
- **A model becomes a prop** with `scripts/props/make.py`: Blender makes four versions of it, from some 10 to 40 thousand triangles down to a few hundred, lays their surfaces out flat (`layout.py`: nothing is stretched, and two thirds of each picture are in use) and paints colour, roughness, metal and the direction of every scratch from Tripo's model, which has a million triangles or more. A recipe per prop says how large it is, which way its front looks and what to change about it.
- **They are drawn by themselves** (`crates/render/src/props.rs`): each copy as the plainest version whose error is smaller than a pixel, and all copies of one version in one go. So a hundred chairs are cheap, and none of them is in the triangles of a building. Boats rock, and an open one has no sea inside of it.
- **What they cost:** for a player who has sixteen different ones and a stack of five chairs in front of them, 4 to 21 m away, a frame takes about 2 ms longer on the graphics chip (20.6 instead of 18.6 ms) and about 1.5 ms longer on the processor (5.2 instead of 3.7 ms), measured once while other programs ran beside it. Their pictures lie on pages of 2048 pixels that take 11 MB of graphics memory each and are all loaded at once: 17 of them for 24 props. A prop with `side` 2048 fills a page by itself, four with 1024 share one.
- **They are solid** where a few boxes say so, which `boxes.py` finds. As long as a prop has no model yet, a grey box of its size stands there.

### Mini markets and gas stations (2026-12-24)

![A shop of NYALA 24 by day and at night, its counter, shelves and fridges, the shop of a gas station of SULUH, its pumps, and the gas station at night](docs/stores.jpg)

- **All mini markets and gas stations are new** (33 and 9 of them at the moment). The shops belong to two invented chains, cicak in teal and NYALA 24 in plum, and the gas stations to SULUH in charcoal and amber. Each fits its plot: a front of glass under a wide board, bays for cars and scooters, a sign at the street; a gas station has a lit roof over two islands with four pumps, a board with prices, air for tyres, and a shop of its own.
- **One walks in.** The door stands open, the counter is on the left, and shelves lead to a wall of fridges. Somebody in the colours of the shop stands behind the counter and greets whoever comes in, and often there are one or two customers (`crates/play/src/crowd/keepers.rs`). Scooters are parked in front (`crates/play/src/parked.rs`).
- **How they are built:** `crates/town/src/store.rs` with `store/room.rs`, `chest.rs`, `station.rs` and `letters.rs`, from what `Kit` offers. Fridges, three kinds of shelves, the counter, the pumps and seven more things are props from Tripo.
- **Rooms with lamps that are on all day:** what is built with `Kit::indoors`, or placed with `Kit::prop_shaded` and a number below 0, gets the light of such a room, which looks as bright on the screen at noon as at night (`rooms.wgsl`). `Lamp::STEADY` does the same for the people in it. `Kit::pane` and `Kit::glass` are panes that one looks through.
- **What is printed** on boards, posters, menus and packs is drawn by `python3 scripts/make-stores.py`. After that run `cargo run --release --bin prepare-assets -- town`.

### The prologue: Tomorrow (2026-12-24)

**Still open:** only the airliner, see below. What the first round had left halfway (faces, hands, the scooter stand, the second takes of the voices) is done.

- **The first part of the story can be played**, about 20 minutes: a phone call and a landing at sunset, the wait at the airport, the way to the night club Merak (a rented scooter, or a RydeGo by bike or by car, as the player likes), the talk with Bobby behind the club and what comes of it, the road north at night in his car, the harbour before dawn, and the name of the game. The menu *Story* starts it from the beginning or from any of its fourteen parts; `terrain-studio --story gold` does so from outside. Holding Space skips a scene.
- **The film is data.** Scenes, shots, what everybody does and every word are in `assets/story`; [docs/filming.md](docs/filming.md) explains how to write them, and [docs/prologue.md](docs/prologue.md) is the script. `STORY_FILM`, `STORY_LINES` and `STORY_MARKS` name other files, so that a change can be looked at without building.
- **What the user changed after playing it** (24 December):
  - The road from Canggala to Macanraja is filmed (`road`, `call`), and the player drives only the last three kilometres.
  - Rafael speaks Indonesian with people from the islands, with English subtitles, and English with Bobby and Ratna. He never whispers: `story.py` throws takes away whose voice is mostly breath.
  - **Why Bobby dies is new.** He has buried the boys who came before: Rafael hears of them on every way to the club ("Another one"), finds their bags in the boot, is knocked down with a hoe and wakes beside their graves while Bobby digs his. Bobby tells the mother of one of them, on the phone, "Tomorrow. Trust me", and Rafael gets up: "Today." [docs/prologue.md](docs/prologue.md) has all of it, and STORY.md what it means for the later chapters.
  - The killing is filmed from close by, in seven shots. What the fist does is only heard.
  - Mister Bobby is the man with black hair in every scene, and somebody stands in the kitchen door when it opens.
  - Everything on the screen is written in TeX Gyre Heros. Titles have letters of their own on an orange strip (`title.rs`), and the name of the game stands in front of the harbour with nothing behind its letters (`logo.rs`).
  - Models are made by hand in Blender now, not in Tripo. The first one is the helmet of RydeGo, made around Rafael's head (`scripts/props/models/helmet.py`). Whoever wears it has no hair that comes through (`hat` in `people.wgsl`).
  - Whoever stands around only breathes, shifts his weight and looks to one side now and then. The recorded gestures are gone, and heads turn softly.
  - The scooters of the rental stand further apart, one of them is Rafael's, and he can't get stuck between them any more.
  - **The airliner is still the rough one.** The user wants it redone, but says when. A first draft from Blender lies in `assets/downloads/prologue-rest/plane`.
- **Only what lies between the black bars is drawn** (`framed` in `story.rs`), which saves a third of the pixels in every scene. What it takes to keep every scene at 25 frames a second and more is [measured below](#the-prologue).
- **The code for it** (`crates/play/src/story`): `script.rs` reads the film, `course.rs` keeps time (a shot waits until everybody has finished speaking), `camera.rs` is the operator, with rails, a lens with millimetres, sharpness and hands that shake, `set.rs` and `things.rs` are the cast and what they hold, `band.rs` plays voices, music and sounds, `garage.rs` keeps the cars of the story. The app draws black bars, subtitles, titles, the phone and the logo (`crates/app/src/play/story`).
- **Rides** (`crates/play/src/ride.rs`): somebody of the traffic comes, stops at the kerb, lets Rafael get on or in, and drives with the traffic to the goal. The cameras of the film go along.
- **Recorded motions** (`acts.pack`): 44 of them, out of recordings of real people, clips from Tripo and postures set by hand, among them sitting on a bench, lying down and sleeping, writing, washing hands, telephoning, and the fight. The scripts are in `scripts/character/acts`. Hands close joint by joint there (`grip` in `body.py`): when a finger was turned as a whole, by more than half a circle, its tip went round the other way.
- **Faces.** Rafael and the cast have eyes that look at something, lids and brows. Their mouths open as loud as they speak, and Rafael's lips form the words: round for an o, shut for an m (`speech.rs`).
- **Voices.** Ten people with voices of their own (VoxCPM2). Each comes from a few samples in `assets/voices` that never change; [docs/voice-rafael.md](docs/voice-rafael.md) says how Rafael sounds and how to make a new line for him. `scripts/voices/story.py` speaks lines, measures them against the samples and chooses the best take.
- **Places made for it:** the club Merak on Jalan Raya Canggala (`crates/town/src/merak.rs`), the harbour of Macanraja with its gate, pier, boats and ticket window (`harbour.rs`), the scooter rental at the airport, and all shops and gas stations made anew (Nyala, Suluh). `marks.json` holds the places that the film knows by name.
- **Dusk, night and dawn:** the sun may stand below the horizon now, with moon, stars, street lamps, head lamps with a beam, and lit windows (`heavens.rs` and `lamps.rs` in `crates/render/src`).
- **Lamps throw shadows** (2026-12-25, the user's wish): the three lamps that matter most to the picture each have a map of what they see, as the sun has (`lamps.rs`, `hidden_from` in `light.wgsl`). The head lamps of what one drives come first, both in one map, then the nearest street lamps and the head lamps of other cars. Houses, poles, trees, cars, props and people are drawn into the maps, the ground is not. A map is only drawn anew when its lamp or something in its light has moved, the less often the less the lamp matters, and shadows fade in and out as a lamp gets or loses its map. All other lamps, and small ones such as bulbs in rooms and tail lamps, still shine through things. Driving on Jalan Raya Kemenangan at night, a frame takes 30.3 ms without them and 34.3 ms with them (`PLAY_COST` at 2560×1600): 1.1 ms for drawing the maps, the rest for looking at them.
- **The logo** is drawn by `scripts/story/logo.py` in layers, so that the sky in its letters moves (`crates/app/src/play/story/logo.rs`).

### Chapter 1: Nobody, part A (2026-12-24)

The script is [docs/chapter-1.md](docs/chapter-1.md). Part B is begun: see [below](#chapter-1-part-b-and-what-the-user-asked-for-after-playing-2026-12-25).

- **What one plays,** about 20 minutes, right after the prologue or from the menu *Story*: the ticket window and the quay, where Rafael buys the ticket home and lets the boat go; the way to Warung Komang; the table where Ibu Komang gives him rice, a room and her son's scooter; a day of work with RydeGo Driver until he has earned 100K, on which Kadek talks to him at one of his stops; supper, where he pays, gets the name *Rafael Saja* in a school notebook, and finds out whose the bags in the boot are. After that he lives in Macanraja: he works, sleeps at Komang's, and the game is saved there.
- **One small line says what to do** (`Display::draw` in `crates/app/src/play/story.rs`), at the lower edge like a subtitle, for eleven seconds. The bar with keys is gone, by the user's wish; they stand in the text that comes up over the Play button and the *Story* menu.
- **The parts of the story** stand in one table (`crates/play/src/story/part.rs`), and every chapter has files of its own. Errands have steps now that end when he arrives, has earned enough, or can pay (`errand.rs`); [docs/filming.md](docs/filming.md#when-the-player-has-him) explains them.
- **The day goes by** while one works (`story/day.rs`), at first from half past eight to half past four and no further before the money is there, later without an end. In bed he sleeps until it is dark, or until the morning.
- **Money in scenes:** what a scene costs (`pays`) is taken when the player has him again, so that skipping it costs the same. Whoever begins right at a scene that has to be paid has enough for it.
- **People come to where he goes** (`meets`): Kadek stands beside his scooter at the next stop, further on than the place where Rafael stops, and is only put there where one can't see it.
- **The ferry leaves** (`berth` in `crates/play/src/moving.rs`): only while the film shows it, otherwise it lies at the pier. It is solid as long as it lies there.
- **Music and sounds of its own** (`scripts/story/score.py`, `effects.py`): a guitar alone for Rafael, whose last note falls together with the horn of the ferry, and a small round tune at Komang's table that stops when he stops chewing. Every banknote, the ticket that is torn off, the shirt, the spoon and the ballpoint can be heard. While somebody speaks at the quay, the sea is softer (`hush`).
- **What Rafael wears:** `Play::outfit` is the number of an outfit in `people.pack`. From the quay on it is the shirt of Pak Gede.
- **Haze around lamps** (`lamps.wgsl`) fades out within 3 to 6 m: as a flat disc it cut through whoever stood below a bulb in a small room.

### Money, phone and jobs (2026-12-24)

The beginning of chapter 1. Its script is [docs/chapter-1.md](docs/chapter-1.md), and where to go on is in [HANDOVER.md](HANDOVER.md).

- **Rusos** (`purse.rs` in `crates/play/src`) are what one pays with. All money is counted in whole thousands and written with a sign of its own, a K with two lines at its sides (`scripts/fonts/ruso.py`; it stands at U+20AD, `written` puts it there, and `signed` does so in texts of the film). Rafael has 268K after Bobby has had his savings. A scooter costs him 80K for a day, RydeGo to Merak 18K by bike and 54K by car. Nobody gives him credit.
- **What he has is not always on the screen** (`crates/app/src/play/purse.rs`): a glass card with a gold coin comes at the top right when he gets or pays something, and for four seconds when somebody taps the down arrow. The phone shows it as well.
- **His phone** (`phone.rs`, `pocket.rs`; its pages in `crates/app/src/play/phone`) needs only the arrow keys: up takes it out, the arrows choose, Enter opens, Backspace goes back, and holding down puts it away. W A S D go on walking and driving meanwhile.
  - **One sees it through his eyes:** while it is out the camera glides into them, and he holds it at the right side of the picture (`crates/play/src/pocket/hand.rs`, `lean_in` in `follow.rs`). In a vehicle the camera stays where it is, and only hand and phone come in. The hand is a model of its own, made by `scripts/character/phone-hand/make.py` and drawn after everything else (`crates/render/src/hand.rs`, `hand.wgsl`) with the light of the place, over a page that egui paints into a texture. Its thumb rests on the side button and taps on the glass with every key (`phone/held.rs`). It costs nothing that one could measure.
  - It is a plain phone, 18 to 9, with an edge above and below; only what its screen shows looks like iOS. Its apps lie in a grid of three: Contacts, RydeGo, RydeGo Driver, Camera with an album, Pamer, Settings with wallpaper and sound, and Club Manager, which comes with his first club. Without the story it works too.
  - **Pamer** shows photos and short clips, and what others say about them. *Home* has the posts one below the other, *Feed* has all of them as a grid of three; the right arrow goes from one to the other. The player only looks: he neither posts nor comments. Pictures come from the game itself. While he plays, people around him take some: a selfie, a sight of the island, a crash that he is in, which is a clip. Until then there is an archive of 34 posts, 21 of them from the start. Promotions (a new club, two burgers for one, half price) are pictures of the game as well, with letters on them, made by `scripts/make-pamer.py`. A clip is twelve pictures that go forwards and backwards. Posts are kept in `pamer/posts.json` in the support folder; the old `feed.json` is not read any more.
- **Whoever writes, calls or offers work** comes as a small card of dark, blurred glass at the bottom right (`play/banner.rs`, `crates/play/src/notice.rs`, `crates/render/src/frost.rs`), at the top of the phone while that is out, and in the middle above while the camera is on. A call is answered with Enter and refused with Backspace. Everything that is written on the phone is in English.
- **RydeGo takes him anywhere:** to every place that the map knows, and to any other: *Choose on the map* opens the large map, where the arrow keys or a click move a mark, and they stop at the road that is closest to it (`minimap/choose.rs`). Its own map is a bright one, with him, the real way and whoever comes for him (`minimap/mobile.rs`). By bike or by car, for 6K and 5.4 rusos for every metre, three times that by car. Holding Space on the way brings him there at once. Who comes for him drives around cars that stand in the way, looks for a free place at the kerb, does not wait longer than 12 s at a red light, and if nothing goes any more waits a little further away and writes where. `cargo run --release -p studio-play --example trips 1157,-2231 -1381,897 5` lets that happen ten times without a window; before these rules 0 of 10 came to that junction in 150 s, now 16 of 16 do in 17 to 30 s.
- **RydeGo Driver gives him work** (`rydego.rs`), an app of its own with a dark map that leans ahead along his way: food and parcels, fetched and brought with whatever he rides or drives, or on foot. 8K for coming and 8 for every metre, and a tip of up to half of it if he is quick and does not bump into anything. Whoever waits there stands at the kerb and waves (`crowd/kerb.rs`), and walks up to what he drives if he stops in front of them. Only the map shows where. Where there is no shop close by it looks further and further away, and in the mountains it says that nobody needs anything there. `cargo run --release -p studio-play --example jobs` asks for work at 160 places along the roads, on foot and in a car, and tells where there is none (about 5 of 100 times).
- **What he has is kept** in `pocket.json` in the app's folder in Application Support, his pictures in `Album` beside it.
- `PLAY_HANDS="out.png|0.5|^ 0.1, . 1, D 0.1, _ 0.1, . 1"` with a `--play` picture presses keys in the window and makes a picture every half a second; `STORY_HANDS` with `STORY_LIVE` does so in the story. `PLAY_RUSOS=9000` is what he has then, `PLAY_CAR=Lebah` with `--ride` what he sits on, `@` among the keys puts him where his work wants him, and `PLAY_KEEPS=1` with another `HOME` tries what is still there after a restart. It also tells how long a frame takes. See the top of `crates/app/src/play/hands.rs`.

### The places of chapter 1 (2026-12-24)

![Warung Komang and the room behind it, the cinema Utara, the pawnshop and the boat ramp, by day and at night](docs/chapter-1-places.jpg)

- **Four new places, all in and around Macanraja:** Warung Komang with a yard and Rafael's room (`crates/town/src/komang.rs`), the old cinema Bioskop Utara with foyer, hall and stage (`cinema.rs`), the pawnshop Gadai Jaya (`pawnshop.rs`), and an old boat ramp on Jalan Raya Timur where the car is going to sink (`slipway.rs`, with its plan in `studio_core::slipway`). One walks into the first three. `marks.json` holds 27 places in them for the film.
- **Rooms** are built with `inside.rs`: partitions with holes, daylight that falls in through them, lamps. In the smallest ones the camera comes closer to him, so that it never stands in a wall (`follow.rs`).
- **What moves in them** (`crates/play/src/moving.rs`): the doors of Komang's and of the cinema, its lit letters, the shutter of the pawnshop. The film opens and lights them by a number from 0 to 1.
- **Whoever walks into a table is stopped by it** (`Kit::furnished` in `mesh.rs`). Walls are known from the buildings as they are drawn from afar, and there the furniture was missing: one walked through tables, the stove, the counter and the gas bottles. A test looks for such things in all buildings (`what_stands_in_the_way_stops_people_although_it_is_not_drawn_from_afar`).
- **The speed there** at 2560×1600: Komang's 22 ms by day and 24 at night, the hall of the cinema 35 and 33, the pawnshop 30 and 32, the ramp 24 and 24.
- **Known:** the projection room of the cinema is only three holes in the wall. Komang and her guests come with the scenes.

### The maps (2026-12-24)

- **Look:** the muted colours of dusk (slate land, deep water, sand, tan main roads), towards GTA 6 and with marks of its own: amber for the way to go, the player as an arrow on a dark disc with an amber ring.
- **Small map** (`crates/app/src/play/minimap.rs`): leans back and turns with the camera, and sees about 300 m ahead on foot and 500 m in a car. The signs and the player's mark lie flat on it, tilted as the ground is. A strip along its lower edge names the road and says how far the destination is, an N on its frame points north, and the next turn stands above it.
- **Large map:** north up, flat, opens around the player with 900 m from top to bottom. Town and road names, a legend that folds (L), Fit for the whole island.
- **Signs instead of words** for missions, destination, airport, harbour, scooter rental, RydeGo pick-up, landmarks, night clubs, gas stations, mini marts and temples (`minimap/icons.rs`).
- The shore is drawn a second time as shapes, so that it stays sharp close up (`minimap/ground.rs`). The airfield on the maps follows the plan in `crates/town/src/airport.rs` by hand (`minimap/chart.rs`): change both together.
- For pictures: `PLAY_MAP=1` opens the large map, `PLAY_MAP=all` with the whole island, `PLAY_GPS=x,z` sets a destination.

### Chapter 1, part B, and what the user asked for after playing (2026-12-25)

The user played part A in the night and sent a list; their words are in [HANDOVER.md](HANDOVER.md).

- **Mission 4, the car in the sea** (`dark`, `sink`, `shelf`): at night one drives Bobby's car to the old boat ramp east of the town (a step with `"drives": true`). There Rafael weighs Ratna's parcel in his hand, reads what is engraved on Bobby's watch, lets go of the brake and pushes. The car rolls down the ramp, floats, turns round and sinks with its lamps on: `Garage::roll` in `crates/play/src/story/garage.rs` lets it follow the ground, float where the water is deeper than half a metre, and go under to a place below the water. In his room he counts Bobby's money into five heaps. A saved game that had reached the old end, `free`, goes on at `dark`; the open end is called `roam` now.
- **Mission 5, crates on the pier** (`pier`, `rusli`, `crates`, `paid`, `lex`): a message from Ibu Komang, Rusli on the pier, six crates from the boat to a pickup. `carries` in a step (`Story::carry` in `story/errand.rs`): he takes a crate by walking up to them, holds it with both hands (`Body::carry`), walks slower, and loses it and 20K if he runs or jumps. Rusli pays 20K for each one that arrives. Then Lex on the bollard, with his cassette player.
- **English from mission 4 on**, for everybody; the lines are in `chapter-1-lines.json`, and what was recorded before stays.
- **The hand-washing in the prologue:** the pier has a step 7 cm above the still water (`WET` in `crates/town/src/harbour/pier.rs`, mark `harbour.pier.step`), the surf of the beaches stays 60 m away from the pier (`surf` in `water.wgsl`), and `wash` is a new motion in which he kneels upright and his hands reach the water; drops and rings hang on its marks.
- **First person with the phone out,** also at a wheel, on a saddle and as a passenger: `Follow::sit_in` brings the camera to his eyes, his own body is not drawn, and the glass of his car is clear from inside. Without the phone the camera stays behind the vehicle.
- **Messages app** (`Page::Messages`, `Page::Chat` in `crates/play/src/phone.rs`): everything that anybody writes is kept as a thread, whoever wrote last on top. **Contacts** have only the driver he really rode with (`Kept::took` in `pocket.rs`); saved games from before count as the bike.
- **No speed on the screen. The small map** is only there while he drives for RydeGo, while a mark of his own is on it, and for four seconds after a tap on the down arrow, together with his money (`Minimap::shown`).
- **Rain** (`crates/app/src/play/weather.rs`): one rain in 1.6 to 2.4 days of the game, a shower for 2 to 3 minutes, one in three a downpour for 3.5 to 4.5 minutes, by chance; clouds without rain in between. Before, a fixed list brought rain every 13 minutes.
- **The sun** is a small blinding disc with a soft glow, yellow and red near the horizon, with a glitter path on the sea.
- **Lamps throw shadows:** the head lamps of what one drives and the nearest street lamps; the entry under the prologue above says how, and what it costs.
- **Banknotes** look like real money now: seven notes of an invented bank, BANK NIRWANA, drawn by `scripts/make-notes.py` into `assets/town/notes-*.jpg`. In the films he holds and lays down the notes that make up the sum (`bill.1` to `bill.5`).

### Chapter 1, part C: missions 6 to 9 (2026-12-25, in the cloud)

The rest of the chapter can be played, from Lex's message to "End of Chapter 1": seventeen parts after `lex`, listed in [HANDOVER.md](HANDOVER.md). It was written without the people of the story, without voices and without a graphics card, so **no scene has been seen with anybody in it**, and missions 7 to 9 have subtitles only.

- **Steps of an errand** can now end on the scooter (`rides`), count hard knocks that cost money (`fragile`), have him put something up at several places in any order (`posts`: the thing hangs on whatever stands firm ahead of where he is, found with a ray when he gets there), and have him pull at something several times with the key that gets him into a car (`pulls`). `holds` on a step puts things into his hands. A scene can pay him (`earns`).
- **Extras** can dance (the grooves of the night club, to 138 beats a minute) and can come with a later shot (`from`).
- **The scooter** from Ibu Komang's yard stands where the story has left it (`stands` in [garage.rs](crates/play/src/story/garage.rs)), is called `scooter` among the places, and carries what he had in his hands on its seat, one thing on the other. Six riders' scooters stand in front of the cinema on its night.
- **Things** in [gig.rs](crates/town/src/gig.rs), all built in code: poster, bucket, brush, loudspeakers, Lex's desk, strings of lamps between the hooks of the hall, iced coffees, the cups of a night. `utara.lot` and `gadai.lot` are the middles of the fronts of the cinema and the pawnshop, so places in them can be written in their own measures.
- **Pak Darma and Nadia** are played by somebody from the streets until they have looks of their own.
- A piece of music that is not in the pack leaves the one before it playing: `bigroom` is named and has to be made (`scripts/story/score.py bigroom`).

Tests: the film reads from each of its 43 parts (the app's `the_story_can_be_read_from_every_part_on`), the new steps are read ([script.rs](crates/play/src/story/script.rs)), the things have their sizes ([gig.rs](crates/town/src/gig.rs), [things.rs](crates/play/src/story/things.rs)). No test plays an errand: knocks, posters and pulls have only been read, not run.

### Trees like those of Bali (2026-12-27, in the cloud)

The user found that trees and shrubs looked out of place beside the grass. The grass is real blades; the leaves of trees were flat drawings.

- **Leaves are photographs now.** `crates/assets/src/sprays.rs` takes single leaves from the scans of six plants of Poly Haven, bends them, sets them on twigs and photographs that as cards, with colours, normals and light that shines through. Trees carry them outwards from their twigs, and more of them; the coarse versions are finer than before.
- **Each tree stands for one that grows on Bali:** `canopy_tree` a rain tree, `round_tree` a mango or fig, `slim_tree` a waru or teak, `column_tree` a glodokan. New are `banyan`, the beringin with its hanging roots, which stands at temples and in parks, and `flame_tree`, the flamboyan, in parks, along streets and at the harbour. Frangipani and bougainvillea have real petals.
- **The sun in the leaves,** which the user asked for next: leaves in front of the sun glow, also those behind others (`lit` in `plants.wgsl`). Where the sun peeks through a gap, it breaks into a star with faint discs across the picture (`flare` in `output.wgsl`), and beams reach out from the gaps close to it (`shafts` in `sky_engine.wgsl`). Trees that are close enough to show all their leaves also throw the shadows of exactly those (`show` in `grow.wgsl`); all others still throw those of their coarser version.
- **Palms and bananas** came next. Poly Haven has no scan of either, so their leaves stay meshes, with textures of their own (`banana`, `leaflet` and `sheaths` in `crates/assets/src/foliage.rs`) whose pigment comes from the scan of an anthurium. A banana's leaves tear along their veins into strips that each hang in their own way; dead ones hang around the stem, and two of three bear fruit. Palms have rings on their trunk and brown fibres below the crown. Both have a waxy shine (`is_waxy` in `plants.wgsl`).
- **Taro** had leaves more than a metre long. They are half as long now, on shorter stalks, and there are more of them.
- **After pulling:** `scripts/fetch-assets.py island_tree_01 jacaranda_tree shrub_01 shrub_02 shrub_03 periwinkle_plant` (4 MB), then `cargo run --release --bin prepare-assets -- plants`, and build the game again.
- **To look at plants alone:** `cargo run --release -p studio-assets --example sprays -- FOLDER` writes the cards and the trees in plain light within seconds. `cargo run --release -p studio-render --example plants -- FOLDER VIEWS` shows them with the renderer of the game (see the top of the file).
- **Not done:** the speed was not measured, because the cloud has no GPU, and nobody has walked through the island among them. The app itself could not be built there either.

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
| `gwk` | 16.0, 17.9 | 19.2, 21.7 | 25.1, 28.5 |

`gwk` was measured on 2026-12-22, up the street to Garuda Wisnu Kencana with the statue ahead. The statue has 244,000 triangles within 70 m of its land, 104,000 within 210 m, 15,500 within 760 m and 3,800 beyond; the Lotus Pond 80,000 up close and 1,500 far away.

The paths between houses cost 1 to 2 ms of that. After these measurements the shadows of clouds were made to be redrawn only when they have moved, and the lists of roads got shorter. Compared side by side with the version before the paths, the flight over the rooftops of the shortcut was 12% slower before that and 4% after it. The absolute times have to be measured again on a quiet machine.

### People and traffic of milestones 12 and 13

A whole frame of Play at 1120×818, shown at 1600×1168, standing in the street with everybody around, in milliseconds: the middle, and the slowest tenth. Measured on 2026-12-23 with `PLAY_COST=40`.

| Place | Before cars were drawn coarser | After | Nobody in the streets, before |
| --- | --- | --- | --- |
| The junction in Denpasar, `20,1040` | 34.2 | 28.6, 29.1 | 28.8 |
| Singaraja, `1128,-2247` | 30.3 | 26.2, 26.8 | 27.9 |
| The road at the beach, `-966,1618` | 25.9 | 21.0, 21.7 | 21.3 |

The same with the people from Tripo, measured in the same way late on 2026-12-23, with everybody around, without people, and without people and cars:

| Place | With people | Without people | Without both |
| --- | --- | --- | --- |
| The junction in Denpasar, `20,1040` | 34.4, 35.9 | 34.5, 35.8 | 33.9 |
| Singaraja, `1128,-2247` | 27.2, 29.0 | 27.4, 28.9 | |
| The road at the beach, `-966,1618` | 24.1, 25.4 | 24.1, 25.3 | |
| Among the dancers of the club | 21.9, 23.5 | 19.2, 20.8 | |

So people cost nothing that can be measured in the streets, and 2.7 ms where the club is full. Their minds and voices are part of the 0.55 ms that Play takes on the CPU, 0.27 ms without them. The city itself takes 1 to 6 ms longer than in the table above, with or without people, so that came with other changes of the same day, which these numbers don't tell apart. The junction, the slowest of these places, runs at about 28 fps.

The goal for people and traffic was 25 fps at least (the user's wish), which is 40 ms. Physics takes 0.1 to 0.2 ms a step with twelve people falling, and all of the traffic 0.1 ms.

After flying through the city the program holds 2.6 GB, 2.63 GB at most. All towns are settled in 0.5 s, beside the drawing. On 2026-12-23 at night the project folder has 24 GB, of which 20 GB are build products in `target`, far above the 10 GB that it should stay below. Most of that is from before the evening, and `cargo clean` frees it.

### The cars of milestone 10

The same measurement in the middle of a drive along Jalan Raya Puputan, with 41 people and 15 other cars around, on 2026-12-23 while nothing else was running: Rimba 32.5 ms, Penyu 32.9, Semut 33.2, Jalak 33.2, and 32.8 to 33.7 for the slowest tenth. That is right at the limit of 33 ms for 30 fps, with nothing to spare. Which car it is makes less than 1 ms. For the Jalak: `PLAY_COST=40 PLAY_CAR=jalak target/release/terrain-studio --screenshot a.png --world island --drive "Jalan Raya Puputan" --seconds 6`.

With all 29 models in the streets a frame takes no longer (2026-12-24). Other work ran on the machine at the time, so only the differences count. At the junction `20,1040` it took 37.3 and 37.6 ms with 28 cars around, and 38.3 and 38.7 without any. In the middle of the drive, now along Jalan Raya Kemenangan, it was 37.0 to 37.8 ms for the Rimba, 35.8 to 37.0 for the new Kotori and 35.7 to 36.5 for the truck Kerbau. The absolute times have to be measured again on a quiet machine. All 33 vehicles together take 350 MB of memory: at most 3.13 GB with them, 2.77 GB without.

### The look of GTA VI in milestone 11

The same drive again on 2026-12-23, the program from before and the new one in turns, and only runs during which nothing else was at work on the machine: 34.0 and 34.4 ms before, and 34.9, 35.0 and 35.1 ms now. So in town the new look costs about 0.8 ms of a frame. The clouds take 0.6 ms, the glow 0.55, the film look and the motion blur 0.7, and the end of the ghosts another 0.55. The far shadow maps that take turns give 1.3 ms back. On the toll road over the sea there are few shadows to save on, and a frame takes 16.9 ms instead of 14.9. Measured pass by pass, as `PLAY_COST` does it, a frame takes longer than in the game, where the GPU overlaps them. The growing of plants, some 2 ms, now stands in the row `between`. Before, it hid in the row `caustics`, which is left out in town because there is no water near.

### The night club

A whole frame of Play at 1120×818, shown at 1600×1168, standing in the club with its guests around, in milliseconds: the middle, and the slowest tenth. Measured on 2026-12-23 with `PLAY_COST=40`, while nothing else was running. The limit is 33 ms.

| Place | GPU | of that the scene, and shadows | CPU |
| --- | --- | --- | --- |
| The dance hall, everybody dancing | 22.2, 23.1 | 10.0, 2.9 | 2.1, 2.4 |
| The bar hall | 20.1, 21.1 | 9.9, 1.8 | 2.5, 3.3 |
| The garden | 22.9, 24.1 | 10.7, 3.2 | 2.3, 2.7 |
| The lounge | 18.0, 18.7 | 5.7, 2.9 | 2.0, 2.1 |
| The room with the mirrors | 13.8, 15.1 | 3.8, 1.8 | 1.7, 1.8 |
| The velvet bar | 24.0, 24.9 | 9.8, 4.3 | 2.3, 2.5 |
| The terrace on the roof | 17.6, 18.5 | 6.4, 2.7 | 2.5, 3.0 |
| The street in front of it | 23.8, 25.1 | 11.4, 3.5 | 2.4, 2.8 |

How loud it is on a walk from the street through all rooms, in dB below the loudest a loudspeaker can do: 38 from 60 m away, 34 in the street, 27 in the garden and on the roof, 23 in the bar hall, 24 in the lounge, 22 at the stairs and in the velvet bar, 16 in the dance hall, 26 in the cinema and at the mirrors. Behind walls the high tones are missing first.

`club.pack` has 303 MB, and is loaded within 380 m of the club and let go beyond 560 m.

### The mini markets and gas stations

A whole frame of Play at 1120×818, shown at 1600×1168, with 32 to 46 people and 14 or 15 cars around, in milliseconds: the middle, and the slowest tenth. Measured on 2026-12-24 with `PLAY_COST=60` while other builds ran beside it, so it is faster on its own. The limit is 40 ms.

| Place | GPU | of that the scene, and shadows |
| --- | --- | --- |
| In front of a mini market in Canggala | 28.4, 30.0 | 15.9, 3.0 |
| The same at night | 32.4, 33.5 | 18.0, 4.1 |
| At its door, looking in | 31.0, 32.4 | 17.7, 3.3 |
| A gas station in Canggala | 25.4, 26.9 | 14.7, 2.4 |

### The prologue

Milliseconds that a frame takes at 2560 x 1600, measured on 2026-12-24 every five seconds of the film, with nothing else running and the Mac cool. A new frame every 40 ms is 25 a second.

| Part | Places | Middle | Slowest place |
| --- | --- | --- | --- |
| Gold | 6 | 16 | 26 |
| Arrivals | 9 | 24 | 29 |
| Get to Merak | 1 | 30 | 30 |
| RydeGo by bike | 12 | 27 | 31 |
| RydeGo by car | 13 | 25 | 32 |
| Merak | 8 | 26 | 28 |
| The boys before you | 20 | 27 | 39 |
| Where is my parcel | 7 | 27 | 29 |
| The long road north | 7 | 28 | 39 |
| Rafa? | 8 | 32 | 35 |
| The harbour in Macanraja | 1 | 40 | 40 |
| Opens at six | 10 | 27 | 29 |

Chapter 1, part A, on the evening of the same day, every seven seconds:

| Part | Places | Middle | Slowest place |
| --- | --- | --- | --- |
| The ticket window | 18 | 29 | 32 |
| Something to eat | 1 | 34 | 34 |
| A bed at Komang's | 10 | 26 | 32 |
| Just Rafael | 9 | 26 | 35 |

In the yard of the warung a frame takes 24 ms while one plays, and in Rafael's room 27. Measured right after a long scene, when the Mac is warm, Komang's table took 34 ms.

While he drives along Jalan Raya Kemenangan (`PLAY_COST=40`, with nothing else running) the GPU needs 26 ms by day and 29.5 ms at night, and at most 27 and 30.5 in the slowest tenth. The phone in his hand costs 1 ms.

Left out are 5 places right after a jump to another part of the island, where single frames wait up to 1.6 s for the ground and the houses. In the game that happens in the dark between two scenes, or at a cut.

How it gets there, on a MacBook Air with M2 at 2560 x 1600:
- **The ground gets its colour once for every pixel** (`bare.wgsl`): the scene only notes that there is ground, and one pass over the whole picture colours it afterwards. Before, far triangles that are thinner than a pixel coloured the same pixel several times: up to 20 ms.
- **The lens** (`lens.wgsl`) works out once for every drawn pixel how blurred it is, and takes fewer samples for small spots of light.
- **Films are put together at 2048 x 858** at most (`CINEMA` in `studio.rs`), as in most cinemas, however large the window is.
- **The pace keeper** (`crates/app/src/play/pace.rs`) draws fewer pixels as soon as a frame takes longer than 31 ms, and more again when there is time: down to 0.45 of each side in a film, and to 0.72 of the chosen resolution while one plays. **A Mac that has worked hard for hours draws at half of its speed**: then scenes take 40 to 60 ms a frame even at that limit, so measure only after a minute of rest.
- `terrain-studio --screenshot a.png --story field --every 14.5 --size 2560x1600` with `STORY_PACE=1 STORY_PARTS=1` measures it, pass by pass. A part in which one plays never ends by itself: give it `--during 0,20`. Where it jumps to another moment, single frames take up to a second; `STORY_LIVE=4` plays without jumps and names slow frames.

## Known problems

- With the island's morning sun from the east-south-east, the front of the statue of Garuda Wisnu Kencana, which faces north-north-west as the real one does, is in shadow from the park, Kuta and the airport.
- The figure of the statue is built from smooth lumps, bars and feathers: its faces, hands and ornaments are simpler than the sculpture's, and the backs of its wings and tail have fewer feathers than their fronts.
- In Unity each material has one scale, and its terrain repeats textures in a grid. A few hundred metres away the ground shows its average colour, where the studio blends a second, larger scan; up close the repetition shows. A terrain shader of our own with two scales and broken-up tiling would close the gap.
- Unity exports now include a Surface directory. Each tile uses the viewport shader to render an unlit colour map and the height change from rice terraces. Unity applies the signed millimetre offsets to the original height samples and blends the new map with 18% of the original material layers for detail. Flooded fields have a sky tint without animated reflections.
- To refresh only the ground for the same unchanged world, use `--screenshot preview.png --world island --unity-ground PATH/TO/Assets/TerrainStudio` with the matching world or project. In Unity open the built scene and choose Terrain Studio → Refresh Ground. It creates a fresh folder of terrain assets so the previous scene can still use its old tiles. For changes to plants, roads, buildings or the underlying terrain, use a full export.
- Unity draws plants and packed project models in spatial batches with the included StudioPlants component and URP shader. Keep both files in Assets outside Editor. The exporter uses the same GPU rules as the viewport across the entire world. Layers over 1,536 candidate cells per side sample one original candidate per square block to bound memory. The export note lists those layers. Plant textures require BC7 support and the shader uses GPU instancing.
- Unity gets road surfaces, paths, kerbs, bridges and basic markings. Detailed paint, lakes, rivers and waterfalls still differ or are missing. The sea in Unity is a plain glossy plane, and the scene's own directional light, if it has one, is left alone beside ours.
- The textures for Unity come from the downloads in the repository, so the app bundle can't export them yet.
- Water that reaches a closed hollow stays there in the erosion, so streams drain at most about half a square kilometre. The large rivers are rivers of their own. Filling hollows for the water's way would give longer streams and deeper valleys.
- Erosion runs all over again when anything below it changes. While sculpting below it, the draft shows a quick erosion; the full one follows a second or two after the stroke.
- Erosion's finest detail is 8 m on the island, and materials change every 4 m; up close their edges are made ragged per pixel.
- The materials panel sits below the long list of layers.
- The MCP tools take 62,600 characters to describe, up from 53,000: towns, buildings, parks, the looks of roads and the places of the story are new. `edit_layers` alone is 14,000.
- The handles, the shelf and importing are tested with simulated input, not yet by hand.
- From more than 2 km away forests are a pattern on the ground. From high up one can see where the trees end.
- Most houses are seen from outside only: one can walk into the night club, the mini markets and the shops of gas stations.
- In the night club there is no murmur of a whole crowd and no laughter: one only hears those close by. That needs a recording. Its rooms have no echo of their own either; the music is only louder, softer and more muffled.
- Its guests are there when one comes within 130 m. Nobody arrives, leaves or goes from room to room, and one can't order, sit down or dance oneself.
- Its lamps burn by day, too.
- Its mirrors show people, but no moving light: the washes and the mirror ball are missing in them.
- In the mini markets one can't buy anything, and cars can't be filled up. Nobody walks in or out: customers are there when one comes close. All shops have the same goods, and every fridge is the same model.
- Paths between houses lie on the ground as it is. On a slope they are as uneven as that.
- Kerbs and pavements are drawn up to 420 m away. Further away the ground shows them flat.
- Looked at along a steep stretch, from low down, a river is too bright: it mirrors the sky more than rough white water would.
- Mist is a cloud of faint discs without depth: up close one can see that it is flat.
- Islands have a faint straight shallow band in the sea along their long axis. Its cause is the first octave of the noise that shapes their bays, which is not turned. On Bali it lies under land; on the coast preset it shows a little to the west. Fixing it changes every island, and the drafted roads would have to follow.
- In the editor clouds are still a flat layer at 1.5 km. Those of Play have volume, but they are a picture of the sky from below: from higher up than 1.5 km there are none. When the weather turns, they follow five to ten seconds later.
- Blending frames is tested in pictures and in single frames of a moving camera (`PLAY_SEEN`), where the ghosts behind lamp posts are gone. Nobody has judged it by eye in the window yet.
- Pinching and two-finger gestures are tested with simulated input only, not yet on the trackpad itself.
- No app icon yet.
- The sounds were balanced by measuring, not by ear. Only the user has heard them so far.
- At traffic lights people on foot have green while the road beside them has, too, so whoever turns has to watch out for them. There are no numbers that count down the seconds.
- There is no echo in tunnels and between houses. The engines of the traffic are silent, and drivers who wait shout but have no horn.
- The voices of the people are made by a computer. They were checked by measuring and by letting macOS write down what they say, and for Indonesian only their length was checked. How they sound, only the user can tell.
- Small faults of the models from Tripo: a loose strand at the crown (`southasian-m-short`, `eastasian-f-short`), tips of long hair that come through thick shirts at the shoulder, and small tears at the armpits of the kaftan and the long dress when somebody holds both hands to their head.
- The cars of the traffic wait behind a car that the player leaves in the middle of a narrow street, for as long as it stands there.
- When a car stops on top of somebody, they lie below it until it moves away.
- The player's door animation checks clearance before it starts. A moving vehicle can still cross the open door during the animation.
- Of the traffic, only RydeGo's drivers ride scooters so far, though Bali is full of them. The player can ride one.
- Whoever rides the scooter doesn't fall off it in a crash.
- After the third mission of chapter 1 the story ends for now: the rest of it is written in [docs/chapter-1.md](docs/chapter-1.md), not built. The car with the bags stands in front of the warung until then.
- Of the recorded motions in the prologue some are postures set by hand and look a little stiff: sitting, sitting and reading, sleeping, sitting on a chair, washing his hands and writing. When he pulls up the shutter his sleeves stretch, and he holds it at the height of his knees.
- The film cuts from the airport to the last 1.8 km before the club, and from there to its door. Without cuts 7 of 10 rides arrived, after 11 to 13 minutes; 3 got stuck at the junction (-160, 1654), and nobody has found out why. Its car is plain white, and its inside is simple.
- The club Merak is only built from outside. The harbour's ferry can't be boarded, and its ticket window only opens in the film.
- From further away the bag, the peacock over the club's door, plastic chairs, crates of beer and the handcart look coarse.
- If headphones are connected while Play is on, the sound may stay on the loudspeakers until Play starts anew. This is not tested.

## Traps worth remembering

- Loudness says little about small loudspeakers: a car door whose thump lies below 100 Hz is as good as silent on a laptop. Compare the level above 160 Hz as well.
- Pressing Play makes the renderer forget where rice grows until some frames later (`Renderer::rice`).
- egui-winit asks for a repaint after every redraw. Acting on that keeps an idle window drawing at full rate (`is_activity` in `window.rs`).
- A number field that is too narrow for its digits pushes its panel wider for good (`NUMBER_PADDING` in `ui.rs`).
- egui panics in debug builds if texture changes are dropped without `clear()`.
- glam 0.34 has no `Mat4::perspective_*` or `look_at_*`; they live in `glam::camera`.
- wgpu 30 mixes up textures on Metal if one pipeline skips a bind group that another one in the same pass uses. Pipelines drawn together share one layout (`Renderer::new`).
- Shadow maps must use the same ground as the camera. Coarser ground cuts across hollows and draws false shadows.
- Mask rules have to judge the surroundings of a place. Judging single points tears holes into a layer.
- Compare GPU times with `frame_timing`, never in the window, and never while the app is open: the two share the GPU, and times double.
- The smooth ground between samples swings past a sharp drop, so ground that has to stay below something needs a gentle start (`below_deck` in `roads.wgsl`).
- What stops people comes from `Detail::Far`. Whatever a building leaves out there stops nobody, even if it calls `solid` or `prop`: a place full of furniture is built with `Kit::furnished`.
- The shape of the island's roads is compiled into the program from `island_works.json`: build again after `draft_roads`.
- The houses along a road are dealt by the number of the road (`Dice::new(road.id.0)` in `layout.rs`). Whatever is added to the island gets its number after the roads (`settle_harbour` in `scene.rs`), or every house of the island is another one.
