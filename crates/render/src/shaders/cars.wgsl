// Cars, and what has come off them. A car is one model whose parts move on their
// own, and whose metal follows a grid that knows how far every place was pushed in
// crashes. Matches cars.rs, and cars.rs in studio-assets.

struct Car {
    // From its own frame into the world.
    place: mat4x4f,
    // The lowest corner of its grid, and which of all grids that is, or -1 as long
    // as nothing is bent.
    low: vec3f,
    grid: f32,
    // How many nodes there are to a metre, and where its parts begin in the list.
    nodes: vec3f,
    parts: u32,
    paint: vec4f,
    // How bright its lamps are: ahead, behind, for going backwards, at the corners. There
    // 2 lights only those on the left and 3 only those on the right.
    lamps: vec4f,
    // How high the road is below its wheels, in its own frame, and how firmly it stands on
    // it, from 0 to 1. Then how black a fire has burnt it, and how much its metal still glows.
    road: vec4f,
    // How bright its blue lights are, and how much later than those of others they flash, as a
    // part of a round.
    siren: vec4f,
}

struct CarPart {
    // From its place in the new car to where it is, row by row.
    rows: array<vec4f, 3>,
    // How broken it is, how high it buckles, 1 if it bends with the grid, and how clear its
    // glass is.
    state: vec4f,
    // Where it begins along the car, and how long it is. A wheel that turns below a car has
    // its middle here, in the frame of the car, and how large it is around that.
    span: vec4f,
}

@group(3) @binding(0) var<storage, read> cars: array<Car>;
@group(3) @binding(1) var<storage, read> car_parts: array<CarPart>;
@group(3) @binding(2) var car_grids: texture_3d<f32>;
@group(3) @binding(3) var grid_sampler: sampler;
@group(3) @binding(4) var car_colours: texture_2d_array<f32>;
@group(3) @binding(5) var car_normals: texture_2d_array<f32>;
@group(3) @binding(6) var car_surfaces: texture_2d_array<f32>;
@group(3) @binding(7) var car_sampler: sampler;

// Nodes across a car, up and along it, and how many grids there are.
const NODES = vec3f(16.0, 10.0, 36.0);
const GRIDS = 32.0;

const COLOURED = 0u;
const PLAIN = 1u;
const GLASS = 2u;
const HEAD = 3u;
const TAIL = 4u;
const BACK = 5u;
const BLINK = 6u;
const SIREN = 7u;
const WHIRL = 8u;
const NO_PICTURE = 255u;

struct CarCorner {
    @location(0) position: vec3f,
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) tint: vec4f,
    // What it is made of, the number of its part, its roughness, and how much of a metal it is.
    @location(4) look: vec4u,
}

struct CarVaryings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // The last number says how much of its surroundings it sees.
    @location(1) normal: vec4f,
    // Its place in the new car, and how scratched the paint is there.
    @location(2) own: vec4f,
    // Which way it faced in the new car, and how crumpled the metal is there.
    @location(3) faced: vec4f,
    @location(4) uv: vec2f,
    @location(5) tint: vec4f,
    @location(6) @interpolate(flat) look: vec4u,
    @location(7) @interpolate(flat) car: u32,
    @location(8) @interpolate(flat) broken: f32,
    @location(9) @interpolate(flat) clear: f32,
    // How bright the road is that it looks down at, as a part of what it is in the sun.
    @location(10) road: f32,
}

fn pushed(car: Car, p: vec3f) -> vec4f {
    let at = clamp((p - car.low) * car.nodes, vec3f(0.0), NODES - 1.0) + 0.5;
    let along = (at.z + car.grid * NODES.z) / (NODES.z * GRIDS);
    return textureSampleLevel(car_grids, grid_sampler, vec3f(at.xy / NODES.xy, along), 0.0);
}

struct Standing {
    place: vec3f,
    normal: vec3f,
    worn: f32,
    crumpled: f32,
}

// Where a corner of a car is now, in the car's frame.
fn standing(corner: CarCorner, car: Car, part: CarPart, shaded: bool) -> Standing {
    var p = corner.position;
    var n = corner.normal.xyz;
    var worn = 0.0;
    var crumpled = 0.0;
    if part.state.z > 0.5 {
        if car.grid >= 0.0 {
            let shift = pushed(car, p);
            worn = shift.w;
            if shaded {
                // How the metal around this corner is stretched and turned.
                let h = 0.5 / car.nodes;
                let x = (pushed(car, p + vec3f(h.x, 0.0, 0.0)) - pushed(car, p - vec3f(h.x, 0.0, 0.0))).xyz * car.nodes.x;
                let y = (pushed(car, p + vec3f(0.0, h.y, 0.0)) - pushed(car, p - vec3f(0.0, h.y, 0.0))).xyz * car.nodes.y;
                let z = (pushed(car, p + vec3f(0.0, 0.0, h.z)) - pushed(car, p - vec3f(0.0, 0.0, h.z))).xyz * car.nodes.z;
                crumpled = length(x) + length(y) + length(z);
                let a = vec3f(1.0, 0.0, 0.0) + x;
                let b = vec3f(0.0, 1.0, 0.0) + y;
                let c = vec3f(0.0, 0.0, 1.0) + z;
                n = n.x * cross(b, c) + n.y * cross(c, a) + n.z * cross(a, b);
            }
            p += shift.xyz;
        }
        if part.state.y > 0.0 {
            let t = (corner.position.z - part.span.x) / part.span.y;
            p.y += part.state.y * (1.0 - abs(2.0 * t - 1.0));
            n.z -= sign(0.5 - t) * 2.0 * part.state.y / part.span.y * n.y;
        }
    }
    let at = vec4f(p, 1.0);
    let moved = vec3f(dot(part.rows[0], at), dot(part.rows[1], at), dot(part.rows[2], at));
    let faces = vec3f(dot(part.rows[0].xyz, n), dot(part.rows[1].xyz, n), dot(part.rows[2].xyz, n));
    return Standing(moved, faces, worn, crumpled);
}

// How much of its surroundings a place on a wheel sees that turns below a car. The arch hides
// the sky from the top of it, what faces the middle of the car looks at its underside, and
// the tread at the road or into the arch. A scooter has its wheels in the middle, between a
// fork or below its engine, and they are open to both sides.
fn in_arch(place: vec3f, faces: vec3f, wheel: vec4f) -> f32 {
    let high = (place.y - wheel.y) / wheel.w;
    let n = normalize(faces);
    let outwards = select(n.x * sign(wheel.x), abs(n.x), abs(wheel.x) < 0.1);
    let sees = mix(0.10, 1.0, smoothstep(-0.3, 0.7, outwards));
    let arch = 1.0 - 0.65 * smoothstep(-0.15, 0.95, high);
    let road = 0.7 + 0.3 * smoothstep(-1.0, -0.55, high);
    return sees * arch * road;
}

// How bright the road is that a place on a car looks down at, as a part of what it would be
// in the sun: the car gets that much light from below. Low places look at the road next to
// them, higher ones further out, and what faces down looks at the road below the car.
fn road_beside(world: vec3f, faces: vec3f, car: Car) -> f32 {
    let up = car.place[1].xyz;
    let high = max(dot(world - car.place[3].xyz, up) - car.road.x, 0.0);
    let n = normalize(faces);
    let there = world - up * high + (n - up * dot(n, up)) * (0.4 + 1.2 * high);
    // A metre of it, so that no edge of a shadow shows on the car.
    var lit = 0.0;
    for (var i = 0; i < 4; i++) {
        let off = vec3f(f32(i & 1) - 0.5, 0.0, f32(i >> 1u) - 0.5) * 0.9;
        lit += 0.25 * sun_at_a_glance(there + off, 0.05);
    }
    lit *= cloud_shadow(there);
    let bright = vec3f(0.2126, 0.7152, 0.0722);
    // What the sky sheds on level ground, as `skylight` has it.
    let overhead = light.sky[0].rgb * 0.282095 + light.sky[1].rgb * 0.488603
        - light.sky[6].rgb * 0.315392 - light.sky[8].rgb * 0.546274;
    let sky = max(dot(overhead, bright), 0.0);
    let sun = dot(light.sun, bright) * max(frame.sun.y, 0.0);
    return (sky + sun * lit) / max(sky + sun, 1e-6);
}

// The number of an instance says which car it is, and for shadows which cascade.
@vertex
fn drive(corner: CarCorner, @builtin(instance_index) instance: u32) -> CarVaryings {
    let index = instance >> 3u;
    let car = cars[index];
    let part = car_parts[car.parts + corner.look.y];
    let it = standing(corner, car, part, true);
    let world = car.place * vec4f(it.place, 1.0);
    var out: CarVaryings;
    out.position = frame.view_projection * world;
    out.world = world.xyz;
    var open = corner.normal.w;
    if part.state.z < 0.5 && part.span.w > 0.0 {
        open *= in_arch(it.place, it.normal, part.span);
    }
    out.normal = vec4f((car.place * vec4f(it.normal, 0.0)).xyz, open);
    out.road = 1.0;
    if car.road.y > 0.0 {
        out.road = mix(1.0, road_beside(world.xyz, out.normal.xyz, car), car.road.y);
    }
    out.own = vec4f(corner.position, it.worn);
    out.faced = vec4f(corner.normal.xyz, it.crumpled);
    out.uv = corner.uv;
    out.tint = corner.tint;
    out.look = corner.look;
    out.car = index;
    out.broken = part.state.x;
    out.clear = part.state.w;
    return out;
}

@vertex
fn drive_shadow(corner: CarCorner, @builtin(instance_index) instance: u32) -> @builtin(position) vec4f {
    let car = cars[instance >> 3u];
    let part = car_parts[car.parts + corner.look.y];
    let it = standing(corner, car, part, false);
    return frame.cascades[instance & 7u].matrix * (car.place * vec4f(it.place, 1.0));
}

// Where a place lies on the side of the car that it belongs to, in metres.
fn on_side(p: vec3f, faced: vec3f) -> vec2f {
    let n = abs(faced);
    if n.x > n.y && n.x > n.z {
        return vec2f(p.z, p.y);
    }
    return select(vec2f(p.x, p.y), vec2f(p.z, p.x), n.y > n.z);
}

// Folds in crumpled metal: long ridges that wind about, with 1 along their tops.
fn ridge(at: vec2f) -> f32 {
    let turned = vec2f(at.x * 0.8 + at.y * 0.6, at.y * 0.8 - at.x * 0.6);
    return 1.0 - abs(2.0 * patches(turned / vec2f(0.34, 0.19) + 5.0) - 1.0);
}

// How high they are, in metres, with smaller ones between them.
fn folds(at: vec2f) -> f32 {
    return 0.020 * ridge(at) + 0.005 * (1.0 - abs(2.0 * patches(at / vec2f(0.09, 0.13) + 17.0) - 1.0));
}

// Pieces that a sheet of glass breaks into: the number of the closest one, and how
// far away the border to the next one is.
fn pieces_of(at: vec2f) -> vec2f {
    let cell = floor(at);
    var first = 9.0;
    var second = 9.0;
    var number = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let there = vec2i(cell) + vec2i(x, y);
            let spot = vec2f(there) + vec2f(hash(there), hash(there + vec2i(31, 57)));
            let away = distance(spot, at);
            if away < first {
                second = first;
                first = away;
                number = hash(there + vec2i(5, 11));
            } else {
                second = min(second, away);
            }
        }
    }
    return vec2f(number, second - first);
}

// As `surroundings` in a street, where the road throws back only so much of what it would in
// the sun.
fn around_car(n: vec3f, open: f32, road: f32) -> vec3f {
    let ground = (1.0 - open * (0.5 + 0.5 * n.y)) * road;
    let access = select(1.0, mix(0.42, 1.0, open), sky_engine());
    return skylight(n) * open + (light.ground.rgb * ground + from_lamps(n)) * access;
}

// How bright a blue light of a car is at this moment, from 0 to 1: two short flashes on the left,
// and then two on the right. `turn` is 0 for those on the left, 1 for those on the right and 2
// for one that flashes along with both. Matches `flash` in cars.rs.
fn flash(car: Car, turn: u32) -> f32 {
    let at = fract(frame.time / 0.86 + car.siren.y);
    let half = select(2.0 * fract(at + 0.5 * f32(turn)), fract(2.0 * at), turn == 2u);
    return car.siren.x * f32(half < 0.24 || (half > 0.38 && half < 0.62));
}

// How bright the lamps at the back are while those ahead are on and nobody brakes.
fn running() -> f32 { return mix(0.3, 0.5, evening()); }

@fragment
fn shade_car(in: CarVaryings) -> @location(0) vec4f {
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    let car = cars[in.car];
    let stuff = in.look.x;
    let open = clamp(in.normal.w, 0.0, 1.0);
    let smooth_side = toward(in.normal.xyz, in.world, view);
    under_lamps(in.world, smooth_side);
    var n = smooth_side;
    var colour = pow(in.tint.rgb, vec3f(2.2));
    var roughness = f32(in.look.z) / 255.0;
    var metal = f32(in.look.w) / 255.0;
    var hidden = 1.0;
    // How much of the car's own paint there is, and how dull that is.
    var painted = 1.0;
    var dull = 0.0;
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let page = u32(round(in.tint.w * 255.0));
    if page != NO_PICTURE {
        let shown = textureSampleGrad(car_colours, car_sampler, in.uv, page, ux, uy);
        colour *= shown.rgb;
        painted = shown.a;
        let surface = textureSampleGrad(car_surfaces, car_sampler, in.uv, page, ux, uy);
        dull = smoothstep(0.35, 0.95, surface.g);
        hidden = surface.r;
        roughness *= surface.g;
        metal *= surface.b;
        let relief = textureSampleGrad(car_normals, car_sampler, in.uv, page, ux, uy).xy * 2.0 - 1.0;
        let a = cross(dy, smooth_side);
        let b = cross(smooth_side, dx);
        let right = a * ux.x + b * uy.x;
        let down = a * ux.y + b * uy.y;
        let scale = inverseSqrt(max(max(dot(right, right), dot(down, down)), 1e-20));
        let up = sqrt(max(1.0 - dot(relief, relief), 0.04));
        n = normalize(smooth_side * up + (right * relief.x - down * relief.y) * scale);
    }

    // Crumpled metal is full of folds.
    let at = on_side(in.own.xyz, in.faced.xyz);
    let pixel = max(length(dpdx(at)), length(dpdy(at)));
    let worn = in.own.w;
    let crumpled = smoothstep(0.14, 0.75, in.faced.w);
    let bent = crumpled * (1.0 - smoothstep(0.015, 0.06, pixel));
    var top = 0.0;
    if bent > 0.0 && (stuff == COLOURED || stuff == PLAIN) {
        let step = 0.012;
        let here = folds(at);
        let slope = vec2f(folds(at + vec2f(step, 0.0)) - here, folds(at + vec2f(0.0, step)) - here) / step;
        // Along the side in the car's frame, and from there into the world.
        let f = abs(in.faced.xyz);
        var along = vec3f(1.0, 0.0, 0.0);
        var upward = vec3f(0.0, 1.0, 0.0);
        if f.x > f.y && f.x > f.z {
            along = vec3f(0.0, 0.0, 1.0);
        } else if f.y > f.z {
            along = vec3f(0.0, 0.0, 1.0);
            upward = vec3f(1.0, 0.0, 0.0);
        }
        let turned = mat3x3f(car.place[0].xyz, car.place[1].xyz, car.place[2].xyz);
        n = normalize(n - bent * (turned * (along * slope.x + upward * slope.y)));
        top = ridge(at);
        hidden *= 1.0 - 0.45 * bent * (1.0 - smoothstep(0.0, 0.5, top));
    }
    var coat = 0.0;
    var flakes = 0.0;
    if stuff == COLOURED {
        colour *= mix(vec3f(1.0), car.paint.rgb, painted);
        // Silver and grey paint is full of tiny flakes of metal.
        flakes = car.paint.a * painted;
        coat = painted * (1.0 - 0.75 * dull);
        roughness = mix(roughness, 0.42 + 0.2 * dull, painted);
        metal = mix(metal, 0.35 * flakes, painted);
        if worn > 0.0 || crumpled > 0.0 {
            // Scratches run along the car, and where metal folds sharply, some of the
            // paint cracks off. Below it there is primer, and steel.
            let near = 1.0 - smoothstep(0.004, 0.02, pixel);
            let streaks = patches(at * vec2f(2.6, 95.0)) * 0.6 + patches(at * vec2f(7.0, 260.0) + 3.0) * 0.4;
            let amount = 0.60 * worn;
            let scratched = smoothstep(1.0 - amount, 1.12 - amount, mix(0.5, streaks, near));
            let chips = patches(at * 42.0) * 0.6 + patches(at * 110.0 + 7.0) * 0.4;
            let sharp = smoothstep(0.90, 0.965, top) * smoothstep(0.50, 0.68, patches(at * 7.0 + 11.0));
            let chipped = bent * sharp * smoothstep(0.42, 0.58, mix(0.5, chips, near));
            let lost = max(scratched, 0.9 * chipped);
            let bare = smoothstep(0.55, 0.75, chips);
            colour = mix(colour, mix(vec3f(0.26, 0.255, 0.245), vec3f(0.36, 0.35, 0.34), bare), lost);
            metal = mix(metal, 0.8 * bare, lost);
            roughness = mix(roughness, 0.55, lost);
            // Around it the paint is dull with dust and fine scratches.
            coat *= (1.0 - lost) * (1.0 - 0.45 * max(worn, 0.6 * crumpled));
        }
    }

    // Where it has burnt, the paint has come off in blisters, soot lies on everything, and what was
    // hottest turns grey and rusty.
    let burnt = car.road.z;
    var embers = vec3f(0.0);
    if burnt > 0.0 {
        let grain = patches(at * 5.0 + 3.0) * 0.55 + patches(at * 17.0) * 0.30 + patches(at * 61.0) * 0.15;
        // It begins at the bonnet and at the wheel beside the tank.
        let hearth = min(distance(in.own.xyz, vec3f(0.0, 0.2, 1.5)), distance(in.own.xyz, vec3f(0.8, -0.1, -1.3)));
        let eaten = burnt * 1.6 - 0.30 * hearth * (1.0 - burnt) - 0.62 * grain * (1.0 - 0.75 * burnt);
        // Paint gets brown and dull before it goes.
        let singed = smoothstep(-0.50, -0.02, eaten);
        colour *= mix(vec3f(1.0), vec3f(0.30, 0.25, 0.22), singed);
        coat *= 1.0 - 0.8 * singed;
        let gone = smoothstep(-0.10, 0.12, eaten);
        let ash = smoothstep(0.52, 0.80, grain) * smoothstep(0.7, 1.0, burnt);
        let rust = smoothstep(0.50, 0.72, patches(at * 3.1 + 29.0)) * smoothstep(0.7, 1.0, burnt);
        // Soot is as black as velvet, and paler where it is baked on or has been wiped by the flames.
        let baked = smoothstep(0.38, 0.68, 0.6 * grain + 0.4 * patches(at * vec2f(1.7, 3.9) + 41.0));
        var soot = mix(vec3f(0.0025, 0.0024, 0.0023), vec3f(0.017, 0.0145, 0.0125), baked);
        soot = mix(soot, vec3f(0.052, 0.049, 0.046), 0.7 * ash);
        soot = mix(soot, vec3f(0.046, 0.023, 0.014), 0.45 * rust);
        colour = mix(colour, soot, gone);
        roughness = mix(roughness, 0.88, gone);
        metal *= 1.0 - gone;
        coat *= 1.0 - gone;
        flakes *= 1.0 - gone;
        // What still glows sits in seams and along edges, and in a few spots elsewhere.
        let seams = 1.0 - smoothstep(0.20, 0.70, open);
        let some = smoothstep(0.56, 0.74, patches(at * 2.3 + 17.0));
        let spots = smoothstep(0.60, 0.90, 0.55 * patches(at * 34.0 + 5.0) + 0.45 * patches(at * 97.0));
        let hot = car.road.w * car.road.w * gone * spots * (0.9 * seams + 0.35 * some);
        embers = vec3f(1.0, 0.13, 0.012) * (hot * mix(0.25, 0.9, dusk_now()));
    }

    // Lamps: a clear cover in front of a mirror, and what shines behind it.
    var glow = vec3f(0.0);
    if stuff >= HEAD {
        let dusk = dusk_now();
        let whole = 1.0 - in.broken;
        // Whoever drives in the dark has the lights on, ahead and behind.
        let on = car.lamps.x * dusk;
        coat = whole;
        if stuff == HEAD {
            let facets = 0.5 + 0.5 * sin(at.x * 260.0) * (1.0 - smoothstep(0.002, 0.012, pixel));
            colour = mix(vec3f(0.05), colour * (0.35 + 0.5 * facets), whole);
            metal = 0.7 * whole;
            roughness = 0.24;
            // Its mirror throws the light ahead. From the side one only sees that it is on.
            let thrown = mix(0.07, 1.0, smoothstep(0.5, 0.97, dot(view, normalize(car.place[2].xyz))));
            // The bulb glares in the middle of its glass, whose place cars.rs tells in centimetres,
            // and around it the mirror gets dimmer and warmer towards the rim.
            let off = in.own.xy - (vec2f(in.look.zw) - 128.0) / 100.0;
            let bulb = exp(-dot(off, off) / 0.0011);
            let around = 0.35 + exp(-dot(off, off) / 0.0060);
            glow = mix(vec3f(1.0, 0.80, 0.55), vec3f(1.0, 0.95, 0.86), min(bulb + 0.5 * around, 1.0))
                * (on * thrown * (1.9 * around * (0.45 + 0.55 * facets) + 34.0 * bulb)) * whole;
        } else if stuff == SIREN {
            // Rows of small bright chips behind lenses, in a mirror each.
            let cell = fract(at * 42.0) - 0.5;
            let fine = 1.0 - smoothstep(0.004, 0.014, pixel);
            let lens = mix(0.42, smoothstep(0.42, 0.30, length(cell)), fine);
            colour = mix(vec3f(0.03), mix(vec3f(0.10, 0.11, 0.13), vec3f(0.62, 0.66, 0.72), lens), whole);
            metal = 0.8 * whole;
            roughness = 0.22;
            let chip = mix(0.30, exp(-dot(cell, cell) / 0.018), fine);
            glow = mix(vec3f(0.005, 0.05, 1.0), vec3f(0.14, 0.32, 1.0), chip) * (flash(car, in.look.z) * (1.6 + 30.0 * chip) * whole);
        } else {
            let grid = 0.72 + 0.28 * smoothstep(0.2, 0.5, abs(fract(at.x * 70.0) - 0.5)) * smoothstep(0.2, 0.5, abs(fract(at.y * 70.0) - 0.5));
            colour = mix(vec3f(0.06, 0.055, 0.05), colour * mix(grid, 0.8, smoothstep(0.003, 0.012, pixel)), whole);
            roughness = 0.3;
            var power = max(car.lamps.y, running() * on);
            if stuff == BACK {
                power = car.lamps.z;
            } else if stuff == BLINK {
                let side = select(3.0, 2.0, in.own.x > 0.0);
                power = select(car.lamps.w, f32(car.lamps.w == side), car.lamps.w > 1.5);
            }
            glow = colour * power * 5.0 * whole;
        }
        glow *= mix(1.0, 1.6, dusk);
    }

    let toward_eye = max(dot(n, view), 0.03);
    let lit = select(0.0, sun_reaches(in.world, smooth_side), dot(n, frame.sun) > 0.0);
    let shade = mix(0.16, 1.0, smoothstep(0.05, 0.75, open)) * hidden;
    let base = colour * (1.0 - metal);
    // Below a clear coat, only metal mirrors anything.
    let least = mix(vec3f(0.04 * (1.0 - select(0.0, coat, stuff == COLOURED))), colour, metal);
    let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
    var seen = light.sun * lit * (base / PI * max(dot(n, frame.sun), 0.0) + fresnel(least, halfway) * sun_gloss(n, view, roughness));
    seen += base / PI * around_car(n, open, in.road) * shade;
    let ray = reflect(-view, n);
    // What mirrors the road shows it as dark as it is there.
    let down = mix(1.0, in.road, 1.0 - smoothstep(-0.25, 0.05, ray.y));
    // Rubber and rough plastic have no bright rim when one looks along them.
    let share = mix(fresnel(least, toward_eye) * mix(1.0, 0.55, roughness), least, smoothstep(0.55, 0.85, roughness));
    seen += share * seen_in(ray, in.world, roughness) * shade * down;
    let fine = 1.0 - smoothstep(0.0005, 0.0016, pixel);
    if flakes > 0.0 && fine > 0.0 {
        // Each flake lies a little differently, and some of them flash. From further
        // away they are too small to be seen on their own.
        let grains = floor(in.own.xyz * 1100.0);
        let own = hash(vec2i(i32(grains.x + 57.0 * grains.y), i32(grains.z)));
        let flash = pow(own, 24.0) * flakes * fine;
        seen += light.sun * lit * colour * flash * pow(max(dot(ray, frame.sun), 0.0), 6.0) * 0.8;
    }
    glow += embers;
    if any(glow > vec3f(0.0)) {
        seen += glow * own_light();
    }
    if coat > 0.0 {
        // The clear coat on top mirrors everything sharply.
        let glaze = fresnel(vec3f(0.04), toward_eye).x * coat;
        let mirror = mirrored(ray, in.world, 0.06) * mix(0.25, 1.0, smoothstep(0.15, 0.8, open)) * hidden * down;
        let flare = light.sun * lit * fresnel(vec3f(0.04), halfway) * sun_gloss(n, view, 0.09) * coat;
        seen = seen * (1.0 - glaze) + mirror * glaze + flare + lamp_gloss(in.world, n, view, 0.12) * coat;
    }
    return vec4f(through_air(seen, on_screen(in.world), away) * light.exposure, 1.0);
}

// What closes an open boat has no colour, only a place.
@fragment
fn shade_lid() -> @location(0) vec4f {
    return vec4f(0.0);
}

// A rotor that turns too fast to see its blades: a thin veil, closer to its hub a thicker one,
// with the yellow tips of the blades around it. Four soft fans in it wander slowly, as they do in
// films. They are of a grey that is lighter than a deep blue sky and darker than a cloud.
fn whirl(in: CarVaryings, n: vec3f, away: f32) -> vec4f {
    let at = in.uv * 2.0 - 1.0;
    let far = length(at);
    // Twice around for each blade there would be too fine for the small one in the fin.
    let turn = atan2(at.y, at.x) - 5.0 * frame.time;
    let fans = pow(0.5 + 0.5 * cos(4.0 * turn), 4.0);
    let edge = 1.0 - smoothstep(0.985, 1.0, far);
    // While the rotor gets faster there is less of it yet.
    let covers = edge * smoothstep(0.02, 0.10, far) * (min(0.05 / max(far, 0.05), 0.35) + 0.05 + 0.30 * fans) * (1.0 - in.broken);
    let tips = smoothstep(0.915, 0.925, far);
    let colour = mix(vec3f(0.24, 0.245, 0.255), vec3f(0.50, 0.35, 0.06), 0.8 * tips);
    let down = dot(n, frame.sun);
    let sun = light.sun * sun_reaches(in.world, n) * max(down, -0.25 * down);
    // The lights on the fin are so close that all of it would shine like the shade of a lamp.
    let around = surroundings(n, 1.0);
    under_lamps(in.world, n);
    let seen = colour / PI * (mix(around, surroundings(n, 1.0), 0.15) + sun) * covers;
    let air = air_until(on_screen(in.world), away);
    return vec4f((seen * air.a + air.rgb * covers) * light.exposure, covers);
}

// Glass lies over what is behind it. The colour is already multiplied with how much
// of that it covers.
@fragment
fn shade_pane(in: CarVaryings) -> @location(0) vec4f {
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    let n = toward(in.normal.xyz, in.world, view);
    if in.look.x == WHIRL {
        return whirl(in, n, away);
    }
    under_lamps(in.world, n);
    let at = on_side(in.own.xyz, in.faced.xyz);
    let border = in.uv.x;
    let tint = pow(in.tint.rgb, vec3f(2.2));
    let toward_eye = max(dot(n, view), 0.03);
    let ray = reflect(-view, n);
    let lit = sun_reaches(in.world, n);
    if in.broken >= 1.0 {
        // Only a rim of splinters is left in the frame.
        let piece = pieces_of(at * 26.0);
        let stays = 0.006 + 0.055 * piece.x * piece.x;
        if border > stays {
            discard;
        }
    }
    let mirrors = 1.0 - frame.film.y;
    let glaze = min(1.6 * fresnel(vec3f(0.04), toward_eye).x, 1.0) * mirrors;
    let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
    var seen = mirrored(ray, in.world, 0.03) * glaze;
    seen += light.sun * lit * fresnel(vec3f(0.04), halfway) * sun_gloss(n, view, 0.07) * mirrors;
    seen += lamp_gloss(in.world, n, view, 0.12) * mirrors;
    // Tinted film takes most of the light away.
    let tinted = mix(dot(tint, vec3f(0.2126, 0.7152, 0.0722)), 0.90, in.clear);
    var covers = 1.0 - (1.0 - glaze) * tinted;
    if tint.b - tint.r > 0.2 {
        // The hoods over blue lights are dyed all through. Those lights stand behind them, and
        // fill them with light when they flash.
        let on = flash(cars[in.car], in.look.z) * (1.0 - in.broken);
        covers = 1.0 - (1.0 - glaze) * mix(0.42, 0.25, on);
        seen += (1.0 - glaze) * 0.55 * tint / PI * (surroundings(n, 1.0) + light.sun * lit * max(dot(n, frame.sun), 0.0));
        seen += mix(vec3f(0.002, 0.030, 1.0), vec3f(0.01, 0.100, 1.0), toward_eye * toward_eye) * own_light() * (1.9 * on);
    }
    let red = tint.r - tint.g;
    if red > 0.05 {
        // The plastic over tail lamps is deep red all through, more so with the light on.
        // The mirrors behind it still show, or nobody could tell it from red paint.
        let car = cars[in.car];
        let on = max(car.lamps.y, running() * car.lamps.x * dusk_now());
        covers = 1.0 - (1.0 - glaze) * 0.45;
        seen += (1.0 - glaze) * 0.22 * tint / PI * (surroundings(n, 1.0) + light.sun * lit * max(dot(n, frame.sun), 0.0));
        // Its lamps are small and stand in rows behind it.
        let rows = 0.55 + 0.9 * smoothstep(0.30, 0.05, abs(fract(at.y * 26.0) - 0.5)) * smoothstep(0.46, 0.30, abs(fract(at.x * 26.0) - 0.5));
        let shown = mix(rows, 0.85, smoothstep(0.004, 0.014, fwidth(at.y)));
        seen += vec3f(tint.r, 0.25 * tint.gb) * own_light() * 2.42 * shown * on;
    }
    let air = air_until(on_screen(in.world), away);
    return vec4f((seen * air.a + air.rgb * covers) * light.exposure, covers);
}
