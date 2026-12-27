// Draws plants, rocks and models: up close from triangles, and far away from
// pictures that were taken of them from all sides.

struct Instance {
    position: vec3f,
    scale: f32,
    turn: vec4f,
    model: u32,
    tone: f32,
    phase: f32,
    pad: f32,
}

// Matches grow.wgsl.
struct Model {
    centre: vec3f,
    radius: f32,
    height: f32,
    sheet: f32,
    sheet_radius: f32,
    versions: u32,
    sheet_centre: vec3f,
    reach: f32,
    needs: vec4f,
    shadows: vec4u,
}

@group(3) @binding(0) var<storage, read> instances: array<Instance>;
// Numbers of instances, with the view they are drawn for in the highest bits.
@group(3) @binding(1) var<storage, read> sorted: array<u32>;
@group(3) @binding(2) var<uniform> models: array<Model, 96>;
@group(3) @binding(3) var colours: texture_2d_array<f32>;
@group(3) @binding(4) var normals: texture_2d_array<f32>;
@group(3) @binding(5) var sheet_colours: texture_2d_array<f32>;
@group(3) @binding(6) var sheet_normals: texture_2d_array<f32>;
@group(3) @binding(7) var plant_sampler: sampler;

// Matches `Packed` in mesh.rs of studio-assets.
struct Corner {
    @location(0) position: vec3f,
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) colour: vec4f,
    // With the whole plant, with its branch, on its own, and where it begins.
    @location(4) sway: vec4f,
    // Layer of the textures, how much light shines through, and roughness.
    @location(5) surface: vec4u,
}

// Built-in texture layers in studio_assets::plants.
const PALM_BARK = 1u;
const TREE_BARK = 2u;
const LEAVES = 3u;
const SMALL_LEAVES = 4u;
const HEART = 5u;
const FEATHERS = 6u;
const TOOTHED = 9u;
const BLOOMS = 10u;
const BANANA = 11u;
const LEAFLET = 12u;

// Whether a layer shows four sprays of leaves, made of photos.
fn is_spray(layer: u32) -> bool {
    return layer == LEAVES || layer == SMALL_LEAVES || (layer >= FEATHERS && layer <= TOOTHED);
}

// Whether a layer shows one large, waxy leaf, which is a mesh of its own.
fn is_waxy(layer: u32) -> bool {
    return layer == BANANA || layer == LEAFLET;
}

struct Varyings {
    // Two passes have to agree on it exactly.
    @invariant @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) uv: vec2f,
    @location(3) tint: vec3f,
    @location(4) open: f32,
    @location(5) @interpolate(flat) layer: u32,
    // How much light shines through, and roughness.
    @location(6) @interpolate(flat) surface: vec2f,
}

fn turned(q: vec4f, v: vec3f) -> vec3f {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

fn decoded(colour: vec3f) -> vec3f {
    return pow(colour, vec3f(2.2));
}

// No two plants have quite the same colour.
fn toned(colour: vec3f, tone: f32) -> vec3f {
    let warm = mix(vec3f(0.80, 0.95, 0.94), vec3f(1.28, 1.06, 0.86), tone);
    return colour * warm * mix(0.78, 1.22, fract(tone * 7.31));
}

// How far the wind moves a part of a plant. Gusts travel over the land.
fn wind(world: vec3f, sway: vec4f, height: f32, phase: f32) -> vec3f {
    const DIRECTION = vec2f(0.86, 0.5);
    let along = dot(world.xz, DIRECTION);
    let gust = 0.6 + 0.4 * sin(along * 0.035 - frame.time * 0.9) * sin(along * 0.011 + frame.time * 0.31);
    let slow = sin(frame.time * 1.1 + phase * 6.28);
    let branch = sin(frame.time * 2.1 + (sway.w + phase) * 6.28);
    let quick = sin(frame.time * 5.3 + (sway.w * 5.0 + phase) * 6.28);
    let push = sway.x * height * 0.012 * (0.7 + 0.5 * slow) + sway.y * 0.07 * (0.4 + branch);
    let flutter = vec3f(quick * 0.4, branch * 0.8 + quick * 0.5, -quick * 0.4);
    return gust * (vec3f(DIRECTION.x, 0.0, DIRECTION.y) * push
        + flutter * (sway.y * 0.035 + sway.z * 0.018));
}

struct Placed {
    world: vec3f,
    normal: vec3f,
    it: Instance,
}

fn placed(index: u32, corner: Corner) -> Placed {
    let it = instances[sorted[index] & 0xfffffffu];
    var world = it.position + turned(it.turn, corner.position * it.scale);
    world += wind(it.position, corner.sway, models[it.model].height * it.scale, it.phase);
    return Placed(world, turned(it.turn, corner.normal.xyz), it);
}

@vertex
fn plant(@builtin(instance_index) index: u32, corner: Corner) -> Varyings {
    let at = placed(index, corner);
    let glow = f32(corner.surface.y) / 255.0;
    var tint = 2.0 * decoded(corner.colour.rgb);
    var access = corner.colour.a;
    if sky_engine() && glow > 0.0 && models[at.it.model].height > 2.0 {
        // Young leaves at the tips catch more sun than the lower crown.
        let height = corner.position.y / models[at.it.model].height;
        let crown = smoothstep(0.23, 0.96, height);
        let new_growth = crown * smoothstep(0.36, 0.98, access);
        tint *= mix(vec3f(0.81, 0.89, 0.96), vec3f(1.06, 1.03, 0.93), new_growth);
        access *= mix(0.84, 1.0, crown);
    }
    return Varyings(
        frame.view_projection * vec4f(at.world, 1.0),
        at.world,
        at.normal,
        corner.uv,
        toned(tint, at.it.tone),
        access,
        corner.surface.x,
        vec2f(glow, f32(corner.surface.z) / 255.0),
    );
}

struct Lit {
    colour: vec3f,
    normal: vec3f,
    open: f32,
    glow: f32,
    roughness: f32,
}

// Light on a leaf, a stem or a stone. Leaves also pass light on to their other side.
fn lit(it: Lit, world: vec3f) -> vec3f {
    let offset = frame.eye - world;
    let away = length(offset);
    let view = offset / away;
    enter(world, it.normal);
    let sunny = sun_on_leaves(world, it.normal) * smoothstep(0.0, 0.45, it.open);
    // The normals of leaves are bent to make crowns look round. Gloss would give that away.
    // Those of large, waxy leaves are their own, and no other leaves are as smooth.
    let sheen = select(0.8, select(0.22, 0.45, it.roughness < 0.5), it.glow > 0.0);
    var seen = reflected(world, it.colour, it.roughness, it.normal, view, it.open, sunny, sheen);
    if it.glow > 0.0 {
        // Light that went through a leaf is yellower, and strongest against the sun.
        let through = it.colour * vec3f(1.25, 1.35, 0.55) / PI;
        let behind = max(dot(-it.normal, frame.sun), 0.0);
        let against = pow(max(dot(-view, frame.sun), 0.0), 4.0);
        seen += light.sun * through * it.glow * sunny * (behind * 0.8 + against * 0.35);
        seen += (skylight(-it.normal) * 0.3 * it.open + from_lamps(-it.normal) * 0.6) * through * it.glow;
        if sky_engine() {
            // The waxy edges of leaves turn gold when seen into the light.
            let thin = 1.0 - clamp(abs(dot(it.normal, view)), 0.0, 1.0);
            let scatter = 0.11 + 0.72 * pow(max(dot(-view, frame.sun), 0.0), 8.0);
            seen += light.sun * through * it.glow * sunny * scatter * (0.26 + 0.74 * thin);
            // What stands in front of the sun glows from leaf to leaf, also where
            // others are in between: each lets some light through to the next.
            seen += light.sun * through * it.glow * against * (0.45 * sunny + 0.16 * it.open * (1.0 - sunny));
            // Light transmitted from the sky still reaches the shadowed
            // undersides of leaves when another branch blocks direct sun.
            seen *= 0.78 + 0.22 * smoothstep(0.21, 0.90, it.open);
            seen += through * it.glow * skylight(vec3f(0.0, 1.0, 0.0))
                * (1.0 - sunny) * (0.13 + 0.17 * it.open);
        }
    }
    let clip = frame.view_projection * vec4f(world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    return through_air(seen, screen, away) * light.exposure;
}

// The normal of a surface with the relief of its texture. The directions in
// which the texture runs follow from how it changes across the screen.
fn detailed(normal: vec3f, world: vec3f, uv: vec2f, relief: vec2f) -> vec3f {
    let dx = dpdx(world);
    let dy = dpdy(world);
    let du = dpdx(uv);
    let dv = dpdy(uv);
    let a = cross(dy, normal);
    let b = cross(normal, dx);
    let right = a * du.x + b * dv.x;
    let down = a * du.y + b * dv.y;
    let scale = inverseSqrt(max(max(dot(right, right), dot(down, down)), 1e-20));
    return normalize(normal + (right * relief.x - down * relief.y) * scale);
}

fn shaded(in: Varyings, colour: vec3f) -> vec3f {
    let glow = in.surface.x;
    var normal = normalize(in.normal);
    // Leaves have two sides, and both of them face whoever looks at them.
    if glow > 0.0 && dot(normal, frame.eye - in.world) < 0.0 {
        normal = normalize(normal - 1.7 * dot(normal, normalize(frame.eye - in.world)) * normalize(frame.eye - in.world));
    }
    var pigment = colour * in.tint;
    var roughness = in.surface.y;
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let scan = textureSample(normals, plant_sampler, in.uv, in.layer);
    var relief = scan.xy * 2.0 - 1.0;
    if sky_engine() {
        let near = 1.0 - smoothstep(18.0, 53.0, distance(frame.eye, in.world));
        if near > 0.0 && (in.layer == TREE_BARK || in.layer == PALM_BARK) {
            // Finer bark runs along the branch. Integer repeats keep the
            // seam closed all the way around each trunk.
            let scale = select(vec2f(3.0, 1.85), vec2f(2.0, 2.6), in.layer == PALM_BARK);
            let bark_uv = in.uv * scale + 0.37;
            let fine = textureSampleGrad(colours, plant_sampler, bark_uv, in.layer, dx * scale, dy * scale);
            let slope = textureSampleGrad(normals, plant_sampler, bark_uv, in.layer, dx * scale, dy * scale);
            let split = smoothstep(0.035, 0.32, fine.g);
            pigment *= mix(1.0, 0.70 + 0.62 * split, near);
            relief += near * (0.47 * relief + 0.64 * (slope.xy * 2.0 - 1.0));
            roughness = mix(roughness, 0.95 - 0.16 * split, near);
        } else if glow > 0.0 {
            // Irregular pigmentation follows the leaves as they sway.
            let broad = in.layer == HEART || in.layer == 0u;
            let size = select(25.0, 8.0, broad);
            let fine = near * (1.0 - smoothstep(0.3, 1.0, max(length(dx), length(dy)) * size));
            // Photos of leaves have flecks of their own.
            if fine > 0.0 && !is_spray(in.layer) && in.layer != BLOOMS && !is_waxy(in.layer) {
                let q = in.uv * size;
                let fleck = cloud_noise(q) * 0.64 + cloud_noise(q * 3.7) * 0.36;
                pigment *= mix(vec3f(1.0), vec3f(0.65, 0.76, 0.81) + fleck * vec3f(0.73, 0.44, 0.39), fine);
                relief *= 1.0 + 0.32 * fine;
            }
            if !is_waxy(in.layer) { roughness = max(roughness, 0.62); }
        }
    }
    normal = detailed(normal, in.world, in.uv, relief);
    return lit(Lit(pigment, normal, in.open, glow, roughness), in.world);
}

@fragment
fn shade_solid(in: Varyings) -> @location(0) vec4f {
    let colour = textureSample(colours, plant_sampler, in.uv, in.layer).rgb;
    return vec4f(shaded(in, colour), 1.0);
}

// Alpha decides how many of a pixel's samples are covered, which gives leaves smooth edges.
fn sharpened(alpha: f32) -> f32 {
    return clamp((alpha - 0.5) / max(fwidth(alpha), 1e-3) + 0.5, 0.0, 1.0);
}

// Leaves overlap many times over. So a first pass only finds out which of them is
// in front, and only that one is lit in a second.
// A little sharper than usual, so that the gaps between leaves stay open from afar.
// The depth, lighting and shadow passes all use this, so gaps line up.
fn foliage(uv: vec2f, layer: u32) -> vec4f {
    return textureSampleBias(colours, plant_sampler, uv, layer, -0.7);
}

@fragment
fn cover_cutout(in: Varyings) -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, sharpened(foliage(in.uv, in.layer).a));
}

@fragment
fn shade_cutout(in: Varyings) -> @location(0) vec4f {
    return vec4f(shaded(in, foliage(in.uv, in.layer).rgb), 1.0);
}

// Pictures from all sides

const SIDE = 8.0;

struct SheetVaryings {
    @invariant @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) uv: vec2f,
    @location(2) @interpolate(flat) layer: u32,
    @location(3) @interpolate(flat) right: vec3f,
    @location(4) @interpolate(flat) up: vec3f,
    @location(5) @interpolate(flat) tone: f32,
}

// Chooses the picture that was taken from nearest to where the viewer is, and
// turns it the way it was taken.
fn pictured(corner: u32, index: u32, toward: vec3f) -> SheetVaryings {
    let it = instances[sorted[index] & 0xfffffffu];
    let model = models[it.model];
    let middle = it.position + turned(it.turn, model.sheet_centre) * it.scale;
    let back = vec4f(-it.turn.xyz, it.turn.w);
    var from_side = turned(back, toward);
    from_side.y = max(from_side.y, 0.001);
    from_side /= abs(from_side.x) + from_side.y + abs(from_side.z);
    // The inverse of `direction` in sheet.rs of studio-assets.
    let unfolded = vec2f(from_side.x - from_side.z, from_side.x + from_side.z);
    let cell = clamp(round((unfolded * 0.5 + 0.5) * (SIDE - 1.0)), vec2f(0.0), vec2f(SIDE - 1.0));
    let spot = cell / (SIDE - 1.0) * 2.0 - 1.0;
    let east = 0.5 * (spot.x + spot.y);
    let south = 0.5 * (spot.y - spot.x);
    let taken = normalize(vec3f(east, 1.0 - abs(east) - abs(south), south));
    var right = vec3f(1.0, 0.0, 0.0);
    if abs(taken.y) < 0.9999 {
        right = normalize(cross(vec3f(0.0, 1.0, 0.0), taken));
    }
    let up = cross(taken, right);
    // Pictures have a margin of two pixels out of 192.
    let half_width = model.sheet_radius * it.scale * 96.0 / 94.0;
    let x = select(-1.0, 1.0, corner == 1u || corner == 2u);
    let y = select(-1.0, 1.0, corner >= 2u);
    let to_right = turned(it.turn, right);
    let to_up = turned(it.turn, up);
    let world = middle + (to_right * x + to_up * y) * half_width;
    let uv = (cell + vec2f(0.5 + 0.5 * x, 0.5 - 0.5 * y)) / SIDE;
    return SheetVaryings(vec4f(0.0), world, uv, u32(model.sheet), to_right, to_up, it.tone);
}

@vertex
fn sheet(@builtin(vertex_index) corner: u32, @builtin(instance_index) index: u32) -> SheetVaryings {
    let it = instances[sorted[index] & 0xfffffffu];
    let middle = it.position + turned(it.turn, models[it.model].sheet_centre) * it.scale;
    var result = pictured(corner, index, normalize(frame.eye - middle));
    result.position = frame.view_projection * vec4f(result.world, 1.0);
    return result;
}

@fragment
fn cover_sheet(in: SheetVaryings) -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, sharpened(textureSample(sheet_colours, plant_sampler, in.uv, in.layer).a));
}

@fragment
fn shade_sheet(in: SheetVaryings) -> @location(0) vec4f {
    let texel = textureSample(sheet_colours, plant_sampler, in.uv, in.layer);
    let more = textureSample(sheet_normals, plant_sampler, in.uv, in.layer);
    let lean = more.xy * 2.0 - 1.0;
    let toward = cross(in.right, in.up);
    let normal = normalize(in.right * lean.x + in.up * lean.y
        + toward * sqrt(max(1.0 - dot(lean, lean), 0.04)));
    let colour = toned(texel.rgb, in.tone);
    return vec4f(lit(Lit(colour, normal, more.b, more.a, 0.6), in.world), 1.0);
}

// Shadows

fn shadow_position(index: u32, world: vec3f) -> vec4f {
    // The camera is view 0, and the shadow maps follow.
    let cascade = (sorted[index] >> 28u) - 1u;
    return frame.cascades[cascade].matrix * vec4f(world, 1.0);
}

@vertex
fn plant_shadow(@builtin(instance_index) index: u32, corner: Corner) -> @builtin(position) vec4f {
    return shadow_position(index, placed(index, corner).world);
}

struct Holes {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    @location(1) @interpolate(flat) layer: u32,
}

@vertex
fn cutout_shadow(@builtin(instance_index) index: u32, corner: Corner) -> Holes {
    let world = placed(index, corner).world;
    return Holes(shadow_position(index, world), corner.uv, corner.surface.x);
}

@fragment
fn keep_solid(in: Holes) {
    if foliage(in.uv, in.layer).a < 0.5 {
        discard;
    }
}

@vertex
fn sheet_shadow(@builtin(vertex_index) corner: u32, @builtin(instance_index) index: u32) -> Holes {
    let it = pictured(corner, index, frame.sun);
    return Holes(shadow_position(index, it.world), it.uv, it.layer);
}

@fragment
fn keep_solid_sheet(in: Holes) {
    if textureSample(sheet_colours, plant_sampler, in.uv, in.layer).a < 0.5 {
        discard;
    }
}
