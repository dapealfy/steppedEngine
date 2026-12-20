# Progress

The brief is [TERRAIN_STUDIO_PROMPT.md](TERRAIN_STUDIO_PROMPT.md), the approach is in [PLAN.md](PLAN.md).

**Now:** milestone 5 (rocks, trees, grass, scattering, import) is under way on the branch `milestone-5`, paused in the evening of 2026-12-20. The user chose to skip milestones 3 and 4 for now. Milestone 2's brushes, saving and AI control are in `main`, which is also the last state whose tests all passed.

## Where to continue

The user asked for one full test and lint run at the very end instead of tests after each step. So nothing on this branch has been tested since 043317d, only built and looked at.

1. Compare the timings below with the limit of 33 ms, and look at the jungle from close up, from the shore, from above and from far away (`--screenshot`, with `--eye` and `--target`).
2. Connect what is written but not used yet: `python3 unfinished/integrate_1.py`, then `_2` and `_3`, from the root of the repository. They change files in place and stop if something does not fit. They have never been applied or compiled. They bring in `crates/assets/src/import.rs`, `crates/app/src/models.rs`, `crates/app/src/ui/plants.rs`, `crates/app/src/ui/handles.rs` and `crates/mcp/src/plants.rs`. After the first one, bake again, because the pack gets portraits: `cargo run --release --bin prepare-assets -- plants`. Then delete `unfinished/`.
3. Check in the window: the list of plants, placing, the handles, importing a model, and the AI tools `list_assets`, `scatter`, `place_object` and `import_asset`.
4. Run all tests and lint. Known to need a change: the test for broken projects expects format 1, which is 2 now, and the tools' schemas will outgrow their limit of 33,000 characters.
5. Measure in the real window on a warm machine, add pictures to `docs/`, and bring PLAN.md up to date. Then stop for the go-ahead.

`crates/core/examples/build_timing.rs` holds an uncommitted change of the user's. Leave it alone.

### Timings of the jungle on this branch

`frame_timing island`, then with only the plantings named. `-` is the bare island, measured first and last to show how much the machine drifts.

```
== -
low   1600x1248  14.37 ms in the middle, 16.66 ms for the slowest tenth
high  1600x1248   7.26 ms in the middle,  7.86 ms for the slowest tenth
== everything
low   1600x1248  22.54 ms in the middle, 28.15 ms for the slowest tenth
high  1600x1248   7.44 ms in the middle,  7.95 ms for the slowest tenth
== Grass
low   1600x1248  14.85 ms in the middle, 17.15 ms for the slowest tenth
high  1600x1248   7.40 ms in the middle,  7.95 ms for the slowest tenth
== Undergrowth
low   1600x1248  16.16 ms in the middle, 19.73 ms for the slowest tenth
high  1600x1248   7.30 ms in the middle,  7.86 ms for the slowest tenth
== forest Groves
low   1600x1248  18.85 ms in the middle, 23.18 ms for the slowest tenth
high  1600x1248   7.52 ms in the middle,  8.04 ms for the slowest tenth
== -
low   1600x1248  14.56 ms in the middle, 17.53 ms for the slowest tenth
high  1600x1248   7.29 ms in the middle,  7.84 ms for the slowest tenth
```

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

### Milestone 5: so far (2026-12-20)

- Nine ground materials from CC0 scans, without visible repeats, at no cost per frame: the ground mesh was four times denser than the heights could show.
- The narrow neck of the island flows into both coasts, with a new setting for islands, the waist.
- Fly works like a city builder: W A S D, Q E, R F, Z X, faster high up.
- Palms, banana plants, three kinds of broad-leaved trees, taro and grass made by the app; ferns, undergrowth, rocks and logs from scans. Distant trees are pictures taken from all sides.
- Plants grow on the GPU from rules around the camera, so they take no memory. They are part of the scene, can be undone and are saved.

## Measurements

Release build, default window (2560×1600 pixels), camera moving throughout.

| Milestone | Scene drawn at | fps after 10 min | GPU ms | CPU ms | Memory, peak | Project folder |
| --- | --- | --- | --- | --- | --- | --- |
| 0 | 1649×1248 | 60.0 (display limit) | 1.5 | 1.6 | 115 MB, 128 MB | 2.1 GB |
| 1 | 1600×1248 | 60.0 after 1 min; the long run was stopped early, as good enough | 10.3 | 2.9 | 355 MB, 381 MB | 3.0 GB |

The GPU figure in the window is too high, because macOS slows the GPU down while it has time to spare. Without a window, a frame of milestone 1 takes 4.8 ms, and 6.8 ms for the slowest tenth, flying low over the ground.

Rebuilding the example's four layers takes 67 ms at 2049 samples a side, 18 ms for a draft at 1025, and 265 ms at 4097.

Idle, the window uses under 1% of one processor core; hidden, none. macOS reported a nominal thermal state throughout, so this load is too light to warm the machine up.

## Known problems

- The frame rate of the 8 km island has not been measured in the real window yet. Without a window, a frame takes 6.9 ms low over the ground, and 9.7 ms for the slowest tenth.
- Plants can't be added or changed in the interface yet. That code waits in `unfinished/`.
- No sustained measurement on a warm machine yet for milestone 1.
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
