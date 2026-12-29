// What stands on the ground keeps light from it: below a car there is hardly any, around its
// tyres less still, and beside it the car is in the way of half the sky. That darkness is
// laid over the finished picture of everything solid, wherever it shows something close to
// the plane that the thing stands on: the road, a kerb, grass, the lowest part of its own
// tyres. Follows frame.wgsl and light.wgsl. Matches below.rs.

struct Stood {
    // From the world into its own frame, where it stands on the plane y = 0, x points across
    // it and z along it.
    into: mat4x4f,
    // Half of its width and of its length, how far ahead of the origin its middle is, and how
    // much of the light it keeps away, from 0 to 1.
    size: vec4f,
    // How high its underside is above the ground, and how tall it is, in metres. The others
    // are unused.
    shape: vec4f,
    // Where its tyres touch the ground, across and along, half of how thick each is, and 1 if
    // it is there.
    feet: array<vec4f, 4>,
}

@group(3) @binding(0) var<storage, read> stood: array<Stood>;
// How far away everything solid is.
@group(3) @binding(1) var solid_depth: texture_depth_multisampled_2d;

// How far beside something the ground is darker, in metres, and how far below and above the
// plane it stands on. Matches below.rs.
const BESIDE = 1.1;
const LOWEST = -0.45;
const HIGHEST = 0.32;

struct BelowVaryings {
    @builtin(position) position: vec4f,
    // How far the camera has shaken, on a screen from -1 to 1.
    @location(0) @interpolate(flat) shake: vec2f,
    @location(1) @interpolate(flat) which: u32,
}

// The far sides of a box around all that one of them darkens: the camera may stand inside.
@vertex
fn lie_below(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> BelowVaryings {
    let it = stood[instance];
    // Two triangles for each of its six sides.
    var corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let side = index / 6u;
    let corner = corners[index % 6u];
    let end = f32(side & 1u) * 2.0 - 1.0;
    var at = vec3f(end, corner);
    var faces = vec3f(end, 0.0, 0.0);
    if (side >> 1u) == 1u {
        at = vec3f(corner.y, end, corner.x);
        faces = vec3f(0.0, end, 0.0);
    } else if (side >> 1u) == 2u {
        at = vec3f(corner, end);
        faces = vec3f(0.0, 0.0, end);
    }
    let half = vec3f(it.size.x + BESIDE, 0.5 * (HIGHEST - LOWEST), it.size.y + BESIDE);
    let middle = vec3f(0.0, 0.5 * (HIGHEST + LOWEST), it.size.z);
    // It is turned and moved, and nothing else.
    let turn = transpose(mat3x3f(it.into[0].xyz, it.into[1].xyz, it.into[2].xyz));
    let world = turn * (middle + at * half - it.into[3].xyz);
    let ahead = frame.view_projection * vec4f(frame.eye + 4000.0 * frame.forward, 1.0);
    var out: BelowVaryings;
    out.position = frame.view_projection * vec4f(world, 1.0);
    // A side that faces the camera is left out, or everything would be darkened twice.
    if dot(turn * faces, frame.eye - world) > 0.0 {
        out.position = vec4f(0.0);
    }
    out.shake = ahead.xy / ahead.w;
    out.which = instance;
    return out;
}

// Where one of the four samples of a pixel is in it.
fn sample_in_pixel(i: i32) -> vec2f {
    var places = array(vec2f(0.375, 0.125), vec2f(0.875, 0.375), vec2f(0.125, 0.625), vec2f(0.625, 0.875));
    return places[i];
}

// The way from the eye through a place in the picture, one metre ahead.
fn ray_through(at: vec2f, shake: vec2f) -> vec3f {
    let there = at / vec2f(textureDimensions(solid_depth)) * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0) - shake;
    return frame.forward + frame.right * there.x + frame.up * there.y;
}

// How much of the sky a strip hides whose edge is this far away, seen from so far below it.
// Outside of it, the same tells how much a wall hides that is as high and stands at the edge.
fn hidden_by(inside: f32, high: f32) -> f32 {
    let t = inside / high;
    return 0.5 + 0.5 * t / sqrt(1.0 + t * t);
}

// How much of the light from the sky, of that from the lamps of a street and of that from the
// sun one of them keeps from a place in its own frame.
fn kept_from(it: Stood, at: vec3f) -> vec3f {
    let near = smoothstep(LOWEST, LOWEST + 0.2, at.y) * (1.0 - smoothstep(0.05, HIGHEST, at.y));
    let inside = it.size.xy - abs(at.xz - vec2f(0.0, it.size.z));
    let border = 1.0 - smoothstep(0.6 * BESIDE, BESIDE, -min(inside.x, inside.y));
    if near * border <= 0.0 {
        return vec3f(0.0);
    }
    // Below it its underside is in the way, beside it the whole of it.
    let high = select(vec2f(it.shape.y), vec2f(it.shape.x), inside >= vec2f(0.0));
    let sky = 0.92 * hidden_by(inside.x, high.x) * hidden_by(inside.y, high.y);
    // Lamps hang above the street, many of them, and what is below it lies in their shade.
    let lamps = 0.92 * hidden_by(inside.x, it.shape.x) * hidden_by(inside.y, it.shape.x);
    var touched = 0.0;
    for (var wheel = 0u; wheel < 4u; wheel++) {
        let foot = it.feet[wheel];
        let away = (at.xz - foot.xy) / vec2f(foot.z + 0.07, 0.19);
        touched = max(touched, foot.w * exp(-1.1 * dot(away, away)));
    }
    // Where a tyre bulges over the road, not even the sun gets in: its own shadow in the maps
    // begins a little further out.
    let kept = 1.0 - (1.0 - vec3f(sky, lamps, 0.0)) * (1.0 - vec3f(0.8, 0.8, 0.75 * touched) * touched);
    return kept * (near * border * it.size.w);
}

// How much of the sun gets to a place on the ground: one look at the maps is enough for what
// is as soft as this.
fn sun_gets_to(world: vec3f) -> f32 {
    return sun_at_a_glance(world, 0.03) * cloud_shadow(world);
}

@fragment
fn shade_below(in: BelowVaryings) -> @location(0) vec4f {
    let it = stood[in.which];
    let pixel = vec2i(in.position.xy);
    let depths = vec4f(textureLoad(solid_depth, pixel, 0), textureLoad(solid_depth, pixel, 1), textureLoad(solid_depth, pixel, 2), textureLoad(solid_depth, pixel, 3));
    let closest = max(max(depths.x, depths.y), max(depths.z, depths.w));
    let furthest = min(min(depths.x, depths.y), min(depths.z, depths.w));
    // Most pixels show one thing only, and one look at it is enough.
    let alike = furthest > 0.998 * closest;
    var kept = vec3f(0.0);
    var place = vec3f(0.0);
    var most = -1.0;
    for (var i = 0; i < 4; i++) {
        if depths[i] <= 0.0 {
            continue;
        }
        let at = select(sample_in_pixel(i), vec2f(0.5), alike);
        let world = frame.eye + ray_through(vec2f(pixel) + at, in.shake) * (frame.clouds.z / depths[i]);
        let here = kept_from(it, (it.into * vec4f(world, 1.0)).xyz);
        kept += select(0.25, 1.0, alike) * here;
        if here.x > most {
            most = here.x;
            place = world;
        }
        if alike {
            break;
        }
    }
    if most <= 0.004 {
        discard;
    }
    let bright = vec3f(0.2126, 0.7152, 0.0722);
    let sky = dot(skylight(vec3f(0.0, 1.0, 0.0)), bright);
    // The sun shines past it, or not at all: its own shadow is in the maps. The moon is so
    // faint beside the lamps of a street that it counts as the sky does.
    let sun = dot(light.sun, bright) * max(frame.sun.y, 0.0) * sun_gets_to(place) * (1.0 - frame.day.w);
    // Once the lamps are on, about half of the light comes from them.
    let hidden = mix(kept.x, kept.y, 0.5 * dusk_now());
    let dark = (sky * hidden + sun * kept.z) / max(sky + sun, 1e-6);
    return vec4f(0.0, 0.0, 0.0, dark);
}
