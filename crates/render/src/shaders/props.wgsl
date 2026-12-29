// Props: boats, benches, crates and whatever else came out of Tripo. Matches props.rs, and
// props.rs in studio-assets.

// Colours, with how rough they are in alpha.
@group(3) @binding(0) var prop_colours: texture_2d_array<f32>;
// Which way the finest model faces, in the prop's own frame, and how much of a metal it is.
@group(3) @binding(1) var prop_normals: texture_2d_array<f32>;
@group(3) @binding(2) var prop_sampler: sampler;

struct PropCorner {
    @location(0) position: vec3f,
    // The last number says how much of its surroundings it sees.
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) page: u32,
}

// One copy: the rows that take it from its own frame into the world, then how much of the sky
// it sees where it stands, a number of its own, which cascade it is drawn into, and its dye:
// zero, or one more than the number that its red, green and blue make, a byte for each. If it is
// below zero, that is by which share of a full turn all of its colours are turned.
// Animals look around: eight more than its cascade is a monkey that sits, sixteen more one on all
// fours, and what is left beyond a whole number is how far its head is turned, in half circles.
struct PropThing {
    @location(4) x: vec4f,
    @location(5) y: vec4f,
    @location(6) z: vec4f,
    @location(7) look: vec4f,
}

struct PropVaryings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) @interpolate(flat) page: u32,
    @location(4) @interpolate(flat) x: vec3f,
    @location(5) @interpolate(flat) y: vec3f,
    @location(6) @interpolate(flat) z: vec4f,
    @location(7) @interpolate(flat) dye: f32,
    // How far its head is turned there.
    @location(8) turn: f32,
}

fn turned(it: vec3f, turn: f32) -> vec3f {
    let c = cos(turn);
    let s = sin(turn);
    return vec3f(c * it.x + s * it.z, it.y, c * it.z - s * it.x);
}

// Whatever is not dark on it takes the colour of its dye, and with that all letters are gone. A turn goes around the
// axis from black to white.
fn dyed(painted: vec3f, dye: f32) -> vec3f {
    if dye == 0.0 {
        return painted;
    }
    if dye < 0.0 {
        let turn = -dye * 6.2831853;
        let axis = vec3f(0.57735027);
        return clamp(painted * cos(turn) + cross(axis, painted) * sin(turn) + axis * dot(axis, painted) * (1.0 - cos(turn)), vec3f(0.0), vec3f(1.0));
    }
    let number = u32(dye) - 1u;
    let colour = pow(vec3f(vec3u(number, number >> 8u, number >> 16u) & vec3u(255u)) / 255.0, vec3f(2.2));
    let bright = max(painted.r, max(painted.g, painted.b));
    return mix(painted, colour, smoothstep(0.12, 0.45, bright));
}

// How far a place on an animal turns with its head. `neck` gets the middle of its neck.
fn turn_at(place: vec3f, code: f32, neck: ptr<function, vec3f>) -> f32 {
    let whole = round(code);
    if whole < 8.0 {
        return 0.0;
    }
    let sits = whole < 16.0;
    *neck = select(vec3f(-0.017, 0.279, 0.205), vec3f(-0.1025, 0.343, -0.076), sits);
    let way = select(vec3f(0.0, 0.383, 0.924), vec3f(0.0, 0.890, 0.455), sits);
    return (code - whole) * PI * smoothstep(-0.034, 0.034, dot(place - *neck, way));
}

fn put(place: vec3f, thing: PropThing) -> vec4f {
    let at = vec4f(place, 1.0);
    return vec4f(dot(thing.x, at), dot(thing.y, at), dot(thing.z, at), 1.0);
}

@vertex
fn place_prop(corner: PropCorner, thing: PropThing) -> PropVaryings {
    var neck = vec3f(0.0);
    let turn = turn_at(corner.position, thing.look.z, &neck);
    let world = put(neck + turned(corner.position - neck, turn), thing);
    let n = turned(corner.normal.xyz, turn);
    var out: PropVaryings;
    out.turn = turn;
    out.position = frame.view_projection * world;
    out.world = world.xyz;
    out.normal = vec4f(dot(thing.x.xyz, n), dot(thing.y.xyz, n), dot(thing.z.xyz, n), corner.normal.w * thing.look.x);
    out.uv = corner.uv;
    out.page = corner.page;
    out.x = thing.x.xyz;
    out.y = thing.y.xyz;
    out.z = vec4f(thing.z.xyz, thing.look.y);
    out.dye = thing.look.w;
    return out;
}

@vertex
fn place_prop_shadow(corner: PropCorner, thing: PropThing) -> @builtin(position) vec4f {
    var neck = vec3f(0.0);
    let turn = turn_at(corner.position, thing.look.z, &neck);
    return frame.cascades[u32(round(thing.look.z)) % 8u].matrix * put(neck + turned(corner.position - neck, turn), thing);
}

@fragment
fn shade_prop(in: PropVaryings) -> @location(0) vec4f {
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    let smooth_side = toward(in.normal.xyz, in.world, view);
    // What stands on the boards of shops has no back. One sees the inside of its front there, too blurred for letters
    // that would be the wrong way round.
    let behind = in.normal.w < 0.0 && dot(smooth_side, in.normal.xyz) < 0.0;
    let painted = textureSampleBias(prop_colours, prop_sampler, in.uv, in.page, select(0.0, 5.0, behind));
    let relief = textureSample(prop_normals, prop_sampler, in.uv, in.page);
    let own = turned(relief.xyz * 2.0 - 1.0, in.turn);
    let steep = clamp(length(own), 0.2, 1.0);
    var n = normalize(vec3f(dot(in.x, own), dot(in.y, own), dot(in.z.xyz, own)));
    // One looks at the back of something thin.
    n = select(n, -n, dot(smooth_side, in.normal.xyz) < 0.0);
    // No two copies are quite as bright.
    let colour = dyed(painted.rgb, in.dye) * (0.90 + 0.2 * in.z.w);
    let metal = relief.a;
    // Scratches and folds that a pixel is too large for make the surface look rougher.
    let uneven = 2.0 * max(1.0 / steep - 1.02, 0.0);
    let a = painted.a * painted.a;
    let roughness = clamp(pow(a * a + min(uneven, 0.3), 0.25), 0.12, 1.0);

    let open = clamp(in.normal.w, 0.0, 1.0);
    // How much it gets of the light in a room with lamps: see rooms.wgsl. No other lamps count there.
    let lamplit = clamp(-in.normal.w, 0.0, 1.0);
    into_the_club(in.world, smooth_side);
    if lamplit == 0.0 {
        under_lamps(in.world, smooth_side);
    }
    let lit = select(0.0, sun_reaches(in.world, smooth_side), dot(n, frame.sun) > 0.0);
    // Deep in a corner there is hardly anything to mirror.
    let shade = mix(0.16, 1.0, smoothstep(0.05, 0.75, max(open, lamplit)));
    let base = colour * (1.0 - metal);
    let least = mix(vec3f(0.04), colour, metal);
    let toward_eye = max(dot(n, view), 0.03);
    let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
    var seen = light.sun * lit * (base / PI * max(dot(n, frame.sun), 0.0) + fresnel(least, halfway) * sun_gloss(n, view, roughness));
    seen += base / PI * (surroundings(n, open) + tube_light(n, lamplit));
    let share = fresnel(least, toward_eye) * mix(1.0, 0.55, roughness);
    let ray = reflect(-view, n);
    if lamplit > 0.0 {
        seen += share * room_glossed(ray, roughness) * shade;
    } else {
        seen += share * seen_in(ray, in.world, roughness) * shade;
    }
    return vec4f(through_air(seen, on_screen(in.world), away) * light.exposure, 1.0);
}

// What closes an open boat has no colour, only a place.
@fragment
fn shade_prop_lid() -> @location(0) vec4f {
    return vec4f(0.0);
}
