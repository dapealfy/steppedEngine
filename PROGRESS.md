# Progress

The brief is [TERRAIN_STUDIO_PROMPT.md](TERRAIN_STUDIO_PROMPT.md), the approach is in [PLAN.md](PLAN.md).

**Now:** milestone 6, roads, on the branch `milestone-6`. The order is 5, 6, 7, 8, then 3 and 4, without waiting for a go-ahead in between (the user, 2026-12-21). What they want of the roads is in [PLAN.md](PLAN.md). Nothing is merged into `main` yet: it stands at milestone 2.

## Where to continue

1. Milestone 6: see "Milestone 6" under "Done" for what is there and what is missing.
2. Run all tests and lint once when a milestone is finished, not after each step (the user's wish). In between, build and look at pictures.
3. `crates/core/examples/build_timing.rs` holds an uncommitted change of the user's. Leave it alone.
4. Set `CARGO_INCREMENTAL=0` for tests. Without it `target/` grows by some 3 GB, and the project folder has to stay below 10 GB.

## Commands

| What | Command |
| --- | --- |
| Open the app | `cargo run --release` |
| Build `target/Terrain Studio.app` | `./scripts/bundle.sh` |
| Draw a picture without a window | `cargo run --release -- --screenshot shot.png` (`--ui` adds the interface, `--help` lists the rest) |
| Ten-minute benchmark | `caffeinate -di target/release/terrain-studio --bench 600` |
| GPU time per frame, without a window | `cargo run --release -p studio-render --example frame_timing` |
| Time to rebuild the terrain | `cargo run --release -p studio-core --example build_timing` |
| Every kind of layer on one sheet | `cargo run --release -p studio-render --example gallery -- sheet.png` |
| Download textures and models | `scripts/fetch-assets.py` |
| Prepare them for the app | `cargo run --release --bin prepare-assets` (`-- plants` or `-- ground` for one part) |
| All checks | `cargo test --workspace` and `cargo clippy --workspace --all-targets` |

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

## Measurements

Release build, default window (2560×1600 pixels), camera moving throughout.

| Milestone | Scene drawn at | fps after 10 min | GPU ms | CPU ms | Memory, peak | Project folder |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 1649×1248 | 60.0 (display limit) | 1.5 | 1.6 | 115 MB, 128 MB | 2.1 GB |
| 1 | 1600×1248 | 60.0 after 1 min; the long run was stopped early, as good enough | 10.3 | 2.9 | 355 MB, 381 MB | 3.0 GB |

### The jungle of milestone 5

`frame_timing island`, without a window, on a cool machine: 22.3 ms low over the forest at 1600×1248, 27.3 ms for the slowest tenth, and 7.5 ms high up. The limit is 33 ms. Single parts, measured a day earlier: bare island 14.4, grass 14.9, undergrowth 16.2, trees 18.9.

The GPU figure in the window is too high, because macOS slows the GPU down while it has time to spare. Without a window, a frame of milestone 1 takes 4.8 ms, and 6.8 ms for the slowest tenth, flying low over the ground.

Rebuilding the example's four layers takes 67 ms at 2049 samples a side, 18 ms for a draft at 1025, and 265 ms at 4097.

Idle, the window uses under 1% of one processor core; hidden, none. macOS reported a nominal thermal state throughout, so this load is too light to warm the machine up.

## Known problems

- The island with its jungle has not been measured in the real window and on a warm machine yet. That comes at the end of milestone 8.
- The handles, the shelf and importing are tested with simulated input, not yet by hand.
- From more than 2 km away forests are a pattern on the ground. From high up one can see where the trees end.
- Below 100% resolution the picture is scaled up with plain filtering, which looks soft. Temporal upscaling comes in milestone 8.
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
- Compare GPU times with `frame_timing`, never in the window.
