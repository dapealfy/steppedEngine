# Progress

The brief is [TERRAIN_STUDIO_PROMPT.md](TERRAIN_STUDIO_PROMPT.md), the approach is in [PLAN.md](PLAN.md).

**Now:** milestone 1 is done. Milestone 2 starts with worlds up to 8 km (see the plan for why) and waits for the go-ahead.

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

- Nothing can be saved or undone before milestone 2. Closing the app loses the changes.
- The ground only has plain colours by slope and height, so it looks smooth up close. Textures come in milestone 3.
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
