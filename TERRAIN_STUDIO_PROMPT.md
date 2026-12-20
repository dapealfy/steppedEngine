# Terrain Studio — build prompt

I want you to build Terrain Studio: a native macOS app where I, or any AI connected to it, can create realistic landscapes — shape mountains and valleys, texture them, add trees, grass, rocks and any other object, lay roads, run rivers and waterfalls, see it all rendered in real time, and export it to Unity.

World Creator (https://www.bitethebytes.com/products/world-creator) is the reference for workflow and quality: layered terrain, real-time erosion, rule-based materials, large-scale scattering. Treat it as inspiration only. Our name, interface and assets are our own.

## My machine

Design for this, not for a desktop graphics card.

- MacBook Air, Apple M2 (8-core GPU, no hardware ray tracing), **8 GB unified memory**, no fan, 2560×1664 screen, macOS 26
- 50 GB of free disk
- Installed: Rust 1.97 (stable, Apple Silicon) and Apple's Command Line Tools. Xcode is not installed; don't require it.
- Unity Hub is installed, but no Unity Editor was found in the default location.

Budgets:

- **Memory:** about 2.5 GB in normal use, never above 3.5 GB.
- **Speed:** at least 30 fps in a full scene, measured in a release build after 10 minutes, when the machine is warm. Render below screen resolution and upscale. Drop the frame rate when idle.
- **Disk:** the whole project folder, including `target/` and assets, stays under 10 GB. A Unity Editor and test project are extra. Ask me before downloading more than 500 MB at once.

If a budget can't be met, tell me the trade-off rather than quietly lowering quality.

## Stack

- Rust: wgpu (Metal backend) with WGSL shaders, winit, egui (egui-wgpu, egui-winit), glam, serde, and rmcp (the official Rust MCP SDK).
- Our own renderer on wgpu, not a game engine: the terrain, foliage and water passes are the product. No Electron, Tauri or web views.
- Don't build v1 on experimental wgpu features. If something important needs native Metal (MetalFX upscaling, say), reach it through wgpu's HAL interop for that pass. Move to Swift only if you show me a real blocker and I agree.
- In December 2026 crates.io lists wgpu 31.0.1, egui 0.38.1 and rmcp 3.16.0, and the newest winit is a 0.31 beta. egui-wgpu and egui-winit each depend on particular wgpu and winit versions: use those, not the newest. These releases may be newer than your training data, so read the docs for the pinned versions before writing code.

## Architecture

This matters more than any single feature.

- A Cargo workspace: `core` (scene, terrain generation, commands; no window), `render`, `app` (UI), `mcp`.
- **One command layer.** Every change — button, brush stroke or AI request — is a command applied to the scene, and nothing edits state any other way. That gives undo/redo and guarantees an AI can do everything I can.
- **Non-destructive.** Terrain is computed from a stack of layers; objects, splines and materials are plain data. A project is a folder: readable JSON or RON for the scene, binary files for painted data.
- Slow work (erosion, scattering) runs off the UI thread, shows progress and can be cancelled.

## Features

### Terrain

- Heightfield, 2 km × 2 km at 2049² samples by default, 4097² for export (Unity needs 2ⁿ+1 per side). Meters, Y up.
- Layers: noise (fBm, ridged, domain-warped), shapes (mountain, ridge, canyon, plateau, crater), imported heightmaps, and filters (GPU hydraulic and thermal erosion, terraces, smoothing), each maskable by slope, height, curvature, noise or painting.
- Sculpt brushes: raise, lower, smooth, flatten, stamp.
- Erosion produces flow, sediment and wear maps that drive texturing and planting.
- Level of detail with dense geometry near the camera (CDLOD or clipmaps; wgpu has no tessellation shaders).
- A heightfield can't form overhangs, caves or crisp cliffs. Dress steep faces with rock meshes.

### Materials

- PBR texture sets (color, normal, roughness, AO, height) from CC0 libraries such as Poly Haven and ambientCG: up to 2K, GPU-compressed, mipmapped.
- Placed automatically by slope, height, curvature, flow and moisture, with hand painting on top.
- Height-based blending, triplanar projection on steep ground, hex tiling to hide repetition, and large-scale color variation.

### Trees, plants, rocks, objects

- Procedural trees in several species: textured trunks and branches, leaf or needle cards from scans, seeded variation, wind.
- Grass, ground plants, stones and boulders (scanned and procedural) that sit into the ground instead of floating on it.
- Import any glTF/GLB or OBJ model, with its textures, and use it like a built-in asset.
- Place single objects with move/rotate/scale handles, or scatter thousands by density, slope, height and mask, keeping clear of roads and water.
- **Nothing looks low-poly.** Up close, use full-detail meshes and textures. Use lower levels of detail and impostors only at distances where you can't tell the difference — that's how it fits in 8 GB.
- Dense foliage is the biggest performance risk here: instance it, cull it on the GPU and keep leaf overdraw low.

### Roads

- Draw a spline, or give two points and have the app find a route within a maximum grade.
- The road cuts and fills the terrain with smooth shoulders, has a textured surface (asphalt, gravel or dirt) and camber, and clears plants from its path.

### Water

- Lakes and rivers. Rivers are drawn or traced downhill, carve a channel, and have a flowing surface with foam, depth color, refraction and reflections.
- **Waterfalls are the showcase.** A believable one needs all of these together: a rock-dressed cliff; a river feeding the lip; white water at the edge; layered falling sheets that follow the arc of the water and break into streaks; spray and mist particles at the base; a carved plunge pool with foam and ripples; wet, darkened rock with moss or ferns in the spray zone. Controls: height, width, flow, turbulence.

### Rendering

- HDR, physically based shading, sun with cascaded shadows, physically based sky with aerial perspective, sky lighting, ambient occlusion, fog, time of day, filmic tone mapping, temporal anti-aliasing.
- Photo mode: when the camera is still, accumulate frames into a high-quality still.

### Interface and files

- Viewport in the center, layers left, properties right, tools on top, assets below. Orbit and fly cameras. A few starter presets.
- Save and load. Export heightmaps (16-bit PNG, RAW, EXR), splat maps, glTF meshes and screenshots, plus the Unity export below.

Not in v1: node editor, planets, path tracing, live links to game engines, real-world map data.

## Unity export

A hard requirement: a scene built in the studio opens in Unity (6.7 LTS, URP) looking close to the original, with no hand setup.

- Export produces a folder for a Unity project's `Assets` (written there directly if I've picked the project): data, textures, models, a JSON manifest, and an editor script that builds the scene from one menu command.
- Terrain: 16-bit RAW heightmap with its size in meters and lowest elevation; terrain layers with color, normal and mask maps (roughness converted to smoothness); splat maps holding four layers each. URP draws four layers per pass, so keep a scene to eight terrain materials.
- Scattered trees become terrain tree instances and grass becomes detail layers. Rocks and hand-placed objects become prefabs, because tree instances can't tilt.
- Models export as GLB with their LODs, imported with Unity's glTFast package (`com.unity.cloud.gltfast`) and set up with LODGroups.
- Roads and water export as meshes. The studio's water and spray shaders don't carry over, so ship a simple URP water shader and particle effects that come close, and match sun direction and fog.
- Unity is left-handed with Z forward; the studio isn't. Convert positions, rotations and winding in one place (glTFast also converts on its own). Prove it with a lopsided scene: a rotated, asymmetric object in the north-east corner must land in the same spot facing the same way, on terrain that isn't mirrored.
- Test by importing into a real Unity project in batch mode and looking at a screenshot. Installing the Editor and signing in are mine to do, so ask when you get there. This Mac can't comfortably run Unity and the studio at once, so keep the export file-based.

## AI control over MCP

Any MCP client must be able to build a scene in the running app while I watch.

- The server lives inside the app: Streamable HTTP on 127.0.0.1, plus a small `terrain-mcp` stdio bridge for clients that only launch local commands (it says clearly when the app isn't running). Requests must work while the window is hidden or in the background.
- Security: localhost only, validate the `Origin` header, require a token kept in a file only my user can read, confine file access to project and asset folders (plus Unity projects I've picked in the app), and offer no tool that runs shell commands.
- A focused set of well-described tools with strict schemas:
  - `get_scene`, `query_terrain` (height, slope, material at points), `find_sites` (cliffs on a water path, flat ground, ridges), `list_assets`
  - `capture_view` — an image from any camera, or a top-down map with a coordinate grid, at modest resolution by default. This is how the AI sees its work.
  - `edit_layers`, `sculpt`, `set_materials`
  - `import_asset`, `scatter`, `place_object`, `create_road`, `create_river`, `create_lake`, `create_waterfall`
  - `update_object`, `delete_object` — for anything in the scene, roads and water included
  - `set_environment`, `undo`, `redo`, `new_project`, `open_project`, `save_project`, `export` (including to Unity)
  - `batch` — several changes, all-or-nothing, as one undo step
- Results say what changed (IDs, bounds) and warn about problems ("road grade 18% exceeds 12%") so the AI can correct itself. Long jobs report progress.
- The server instructions explain the axes (X east, Y up, Z south), units, and the working loop: look, change, look again.
- Give me the exact setup for Claude Code and a JSON config for other clients.

## Milestones

Stop after each one, show me screenshots plus measured fps, memory and disk use, and wait for my go-ahead.

0. **Skeleton:** workspace, window, camera, UI shell, performance readout, and a headless `--screenshot` command so you can check your own visuals.
1. **Terrain:** layers, noise, level of detail, sun, shadows, sky.
2. **Commands and MCP:** undo/redo, save/load, scene and terrain tools, `capture_view`, connected from Claude Code. From here on a feature isn't finished until it has its MCP tool.
3. **Erosion and materials**
4. **Unity export:** terrain and materials, the importer script and the orientation test. From here on a feature isn't finished until it also exports to Unity.
5. **Rocks, trees, grass, scattering, import**
6. **Roads**
7. **Rivers and lakes, then waterfalls**
8. **Finish:** atmosphere, upscaling, photo mode, other export formats, presets, performance.

A feature is done when it works from the UI and over MCP, can be undone, saves with the project, looks right in a screenshot you have actually examined, exports to Unity (from milestone 4) and stays within budget.

**Final test:** using only MCP, an AI is asked for "an alpine valley with a river, a 30 m waterfall, a winding road under 10% grade, a pine forest and boulders." The result reads as a real place — nothing floating, no obvious texture repetition, water meeting the ground properly — and holds 30 fps. Exported, it opens in Unity looking close to the studio view.

## How to work

- Write a short `PLAN.md`, then start milestone 0.
- Keep `PROGRESS.md` current (done, next, known problems, measurements) so a fresh session can pick up.
- Run `git init` and commit every working state.
- Test what can be tested without eyes (commands, undo, save/load, erosion, MCP calls). For visuals, render, look, and fix what looks fake before moving on.
- Build what the milestone needs, not a framework for later ones.
- Keep builds small: `debug = "line-tables-only"` in the dev profile, and fewer parallel jobs if the Mac starts swapping.
- List every asset and its license in `ASSETS.md`. For scripted Poly Haven downloads, use its API with a User-Agent naming this app; don't scrape the website.
- No stubs presented as features. Tell me plainly what doesn't work or doesn't look good yet.
