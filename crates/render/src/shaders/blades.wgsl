// Grass, blade by blade. grow.wgsl plants tufts, and each of them is so many blades, which
// are made here from nothing but the place of the tuft: no two are alike, and none of them
// takes up memory. From close by a blade is a strip with a bend in it, from further away a
// triangle, and the further away a tuft is, the fewer and the wider its blades are, so that
// it covers as much of the ground as before. A blade is too thin for light to change across
// it, so that is worked out at its corners. Follows plants.wgsl, whose tufts it draws, and
// expects sward.wgsl.

// The shares of its blades that a tuft keeps from further away. Matches plants.rs.
const FEWER = 0.5;
const FEWEST = 0.2;

struct Blade {
    @builtin(position) position: vec4f,
    @location(0) light: vec3f,
}

// A whole number that looks random, for another one.
fn scrambled(number: u32) -> u32 {
    var bits = number * 747796405u + 2891336453u;
    bits = ((bits >> ((bits >> 28u) + 4u)) ^ bits) * 277803737u;
    return (bits >> 22u) ^ bits;
}

// Four numbers from 0 to 1 that look random.
fn luck_of(number: u32) -> vec4f {
    let first = scrambled(number);
    let second = scrambled(first);
    return vec4f(vec4u(first & 0xffffu, first >> 16u, second & 0xffffu, second >> 16u)) / 65536.0;
}

// How many of its blades a tuft has left that is so many pixels high, as a share of all of
// them, and a little more than all from close by. Those that go have gone when a coarser
// version takes over, which does not have them.
fn blades_left(pixels: f32, needs: vec2f) -> f32 {
    let first = clamp(2.0 * (pixels / needs.x - 1.0), 0.0, 1.0);
    let second = clamp(2.0 * (pixels / needs.y - 1.0), 0.0, 1.0);
    return mix(mix(FEWEST, FEWER, second), 1.18, first);
}

// How much of the sun reaches a tuft. One look at the map is enough for something so thin:
// some blades are in the shadow and the ones beside them are not.
fn sun_on_tuft(world: vec3f) -> f32 {
    return sun_at_a_glance(world, 0.0) * cloud_shadow(world);
}

struct BladeShape {
    world: vec3f,
    middle: vec3f,
    root: vec3f,
    facing: vec3f,
    variation: vec4f,
    tint: f32,
    t: f32,
}

// The visible blades and their shadows share the same roots, lengths and wind.
fn blade_shape(vertex: u32, index: u32, shadow: bool) -> BladeShape {
    let it = instances[sorted[index] & 0xfffffffu];
    let model = models[it.model];
    // Five corners for each blade: two at the root, two half way up, and the tip.
    let number = vertex / 5u;
    let corner = vertex % 5u;
    let t = 0.5 * f32(corner / 2u);
    let side = select(f32(corner & 1u) * 2.0 - 1.0, 0.0, corner == 4u);
    let tuft = scrambled(bitcast<u32>(it.position.x) ^ scrambled(bitcast<u32>(it.position.z)));
    let a = luck_of(tuft + number * 0x9e3779b9u);
    let b = luck_of(tuft ^ (number * 0x85ebca6bu + 0x27d4eb2fu));

    // The last of its blades get small before they are left out.
    let pixels = unpack2x16float(bitcast<u32>(it.more)).y;
    let left = select(blades_left(pixels, model.needs.xy), FEWEST, shadow);
    let grown = 1.0 - smoothstep(0.85 * left, left, (f32(number) + 0.5) / model.blades.x);

    // Where it stands in the tuft, which way it bends over, and how far.
    let around = 6.2832 * a.x;
    let foot = vec3f(cos(around), 0.0, sin(around)) * (model.blades.z * sqrt(a.y));
    let turn = 6.2832 * a.z;
    let way = vec3f(cos(turn), 0.0, sin(turn));
    let lean = clamp(model.blades.w * (0.3 + 1.2 * a.w * a.w), 0.05, 0.96);
    // grow.wgsl leaves three things in the tone of a tuft: before the point how dry it is
    // and how long its blades get, and behind it which of the greens it has.
    let told = floor(it.tone);
    let long = model.blades.y * (0.3 + floor(told / 16.0) / 15.0) * mix(0.4, 1.0, b.x) * grown;
    // A curve from the root over a knee to the tip.
    let knee = vec3f(0.0, 0.55 * long, 0.0) + way * (0.12 * lean * long);
    let tip = vec3f(0.0, long * sqrt(1.0 - lean * lean), 0.0) + way * (lean * long);
    let along = 2.0 * t * (1.0 - t) * knee + t * t * tip;
    let ahead = 2.0 * (1.0 - t) * knee + 2.0 * t * (tip - knee) + vec3f(0.0, 1e-5, 0.0);

    let root = it.position + turned(it.turn, foot * it.scale);
    // What goes aside in the wind comes down as well, or it would get longer.
    let bend = bent(root.xz, breeze_at(it), fract(it.phase + a.y));
    let blown = vec3f(frame.wind.x, -0.5 * bend, frame.wind.y) * (bend * long * it.scale);
    let middle = root + turned(it.turn, along * it.scale) + blown * t * t;
    let toward = frame.eye - middle;
    let away = length(toward);
    let view = select(toward / away, frame.sun, shadow);

    // Its flat side faces whoever looks, so that it is never seen edge on. A blade is at
    // least a pixel wide, or a texel of the shadow map: thinner ones would flicker.
    let rising = normalize(turned(it.turn, ahead * it.scale) + 2.0 * t * blown);
    let across = cross(rising, view);
    var pixel = model.height * it.scale / max(pixels, 1.0);
    if shadow {
        pixel = frame.cascades[(sorted[index] >> 28u) - 1u].texel;
    }
    var wide = (0.0034 + 0.0065 * model.blades.y) * mix(0.75, 1.3, b.y) * it.scale / clamp(left, FEWEST, 1.0);
    wide = max(wide, pixel) * smoothstep(0.0, 0.3, grown) * select(1.0, 0.8, corner >= 2u);
    let world = middle + across * (0.5 * wide * side / max(length(across), 1e-4));

    let facing = normalize(cross(rising, turned(it.turn, vec3f(way.z, 0.0, -way.x))));
    return BladeShape(world, middle, root, facing, b, a.y, t);
}

@vertex
fn blade_shadow(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> @builtin(position) vec4f {
    return shadow_position(index, blade_shape(vertex, index, true).world);
}

@vertex
fn blade(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Blade {
    let shape = blade_shape(vertex, index, false);
    let it = instances[sorted[index] & 0xfffffffu];
    let up = normalize(turned(it.turn, vec3f(0.0, 1.0, 0.0)));
    let world = shape.world;
    let middle = shape.middle;
    let toward = frame.eye - middle;
    let away = length(toward);
    let view = toward / away;
    let b = shape.variation;
    let t = shape.t;
    let told = floor(it.tone);
    // Its green: one of those that the picture of the lawn is drawn with, as dry as the
    // sward is there, and darker towards the root.
    var green = vec3f(0.085, 0.165, 0.030);
    if b.z > 0.33 {
        green = vec3f(0.170, 0.235, 0.045);
    }
    if b.z > 0.58 {
        green = vec3f(0.042, 0.092, 0.020);
    }
    if b.z > 0.76 {
        green = vec3f(0.125, 0.150, 0.036);
    }
    if b.z > 0.91 {
        green = vec3f(0.060, 0.130, 0.048);
    }
    var dry = clamp((told % 16.0) / 15.0 + 0.5 * (b.w - 0.5), 0.0, 1.0);
    if b.w > 0.92 {
        dry = max(dry, 0.9);
    }
    var pigment = greens(green * mix(0.85, 1.15, shape.tint), Sward(0.0, dry, 0.0, fract(it.tone)));
    pigment *= mix(0.42, 1.12, smoothstep(0.0, 0.65, t));

    // The side that the blade itself turns up, whatever the camera sees of it, decides
    // how much of the sun it catches: one that stands gets more of a low sun than the ground.
    var facing = shape.facing;
    if dot(facing, view) < 0.0 {
        facing = -facing;
    }
    enter(shape.root, up);
    // The lower the sun, the less of it gets down to the roots.
    let low = 1.0 - smoothstep(0.0, 0.6, frame.sun.y);
    // Looked up where the corner is: the root of a tuft may be out of sight, and so of the map.
    let sunny = sun_on_tuft(middle + up * 0.025) * smoothstep(0.55 * low - 0.35, 0.55 * low + 0.3, t);
    let toward_sun = dot(facing, frame.sun);
    // Light that comes through a blade from behind is yellow.
    let through = smoothstep(0.15, -0.15, toward_sun);
    let caught = (0.2 + 0.8 * abs(toward_sun)) * mix(vec3f(1.0), vec3f(1.12, 1.18, 0.62) * 0.8, through);
    // Its wax mirrors the sun where it faces half way between that and the eye.
    let gloss = 0.07 * pow(max(dot(facing, normalize(view + frame.sun)), 0.0), 22.0) * smoothstep(0.0, 0.5, t) * (1.0 - frame.weather.x);
    var seen = light.sun * sunny * (pigment * caught / PI + gloss);
    seen += pigment / PI * surroundings(normalize(up + 0.5 * facing), mix(0.3, 1.0, t));

    let clip = frame.view_projection * vec4f(world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    return Blade(clip, through_air(seen, screen, away) * light.exposure);
}

@fragment
fn shade_blade(in: Blade) -> @location(0) vec4f {
    return vec4f(in.light, 1.0);
}
