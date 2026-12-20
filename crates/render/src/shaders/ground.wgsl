// Draws the terrain as a grid of patches. Each patch has the same number of
// quads, so patches near the camera are small and fine. Between two levels of
// detail the finer grid slides onto the coarser one, which leaves no cracks
// and no visible switch (CDLOD, Strugar 2010).

@group(1) @binding(0) var heights: texture_2d<f32>;
@group(1) @binding(1) var surface: texture_2d<f32>;
@group(1) @binding(2) var surface_sampler: sampler;

const QUADS = 32u;

struct Patch {
    // World position of the north-west corner.
    @location(0) origin: vec2f,
    // Metres per quad.
    @location(1) quad: f32,
    // Bits 0-7: level of detail. 8-15: shadow cascade. 16-17: side of the world
    // a wall stands on. 18: only a quarter of the quads are used.
    @location(2) bits: u32,
}

fn height_sample(at: vec2i) -> f32 {
    let last = vec2i(textureDimensions(heights)) - 1;
    return textureLoad(heights, clamp(at, vec2i(0), last), 0).r;
}

// Catmull-Rom spline, the same curve as `HeightField::height`.
fn spline(t: f32) -> vec4f {
    let t2 = t * t;
    let t3 = t2 * t;
    return 0.5 * vec4f(
        -t3 + 2.0 * t2 - t,
        3.0 * t3 - 5.0 * t2 + 2.0,
        -3.0 * t3 + 4.0 * t2 + t,
        t3 - t2,
    );
}

fn height_at(p: vec2f, quad: f32) -> f32 {
    let at = (p + frame.half_size) / frame.spacing;
    let cell = vec2i(floor(at));
    let f = fract(at);
    if quad < frame.spacing {
        // Finer than the samples: follow a smooth curve between them.
        let across = spline(f.x);
        let down = spline(f.y);
        var total = 0.0;
        for (var y = 0; y < 4; y++) {
            let row = vec4f(
                height_sample(cell + vec2i(-1, y - 1)),
                height_sample(cell + vec2i(0, y - 1)),
                height_sample(cell + vec2i(1, y - 1)),
                height_sample(cell + vec2i(2, y - 1)),
            );
            total += down[y] * dot(across, row);
        }
        return total;
    }
    let north = mix(height_sample(cell), height_sample(cell + vec2i(1, 0)), f.x);
    let south = mix(height_sample(cell + vec2i(0, 1)), height_sample(cell + vec2i(1, 1)), f.x);
    return mix(north, south, f.y);
}

// World position of a grid point, slid towards the next coarser grid.
fn place(tile: Patch, cell: vec2f) -> vec3f {
    var p = tile.origin + cell * tile.quad;
    var quad = tile.quad;
    var reach = frame.reach * exp2(f32(tile.bits & 255u));
    // A patch on a cliff can stretch far enough to slide through two levels.
    for (var i = 0; i < 2; i++) {
        let nearest = vec2i(floor((p + frame.half_size) / frame.spacing + 0.5));
        let distance = length(vec3f(p.x, height_sample(nearest), p.y) - frame.eye);
        let slide = clamp((distance / reach - 0.7) / 0.3, 0.0, 1.0);
        let index = round((p + frame.half_size) / quad);
        // Odd points move onto the even ones before them.
        p -= (index - 2.0 * floor(index * 0.5)) * slide * quad;
        if slide < 1.0 {
            break;
        }
        quad *= 2.0;
        reach *= 2.0;
    }
    // By the grid it ended up on, so that neighbours of either level agree.
    return vec3f(p.x, height_at(p, quad), p.y);
}

fn cell_of(index: u32) -> vec2f {
    return vec2f(f32(index % (QUADS + 1u)), f32(index / (QUADS + 1u)));
}

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) @interpolate(flat) wall: u32,
}

@vertex
fn ground(@builtin(vertex_index) index: u32, tile: Patch) -> Varyings {
    let world = place(tile, cell_of(index));
    return Varyings(frame.view_projection * vec4f(world, 1.0), world, 0u);
}

@vertex
fn ground_shadow(@builtin(vertex_index) index: u32, tile: Patch) -> @builtin(position) vec4f {
    // Exactly the ground that the camera sees. A coarser one would cut across
    // hollows and shade the real ground below it.
    let cascade = (tile.bits >> 8u) & 255u;
    return frame.cascades[cascade].matrix * vec4f(place(tile, cell_of(index)), 1.0);
}

// The cut edge of the world, from the ground down to the floor.
@vertex
fn wall(@builtin(vertex_index) index: u32, tile: Patch) -> Varyings {
    var corners = array<vec2u, 6>(
        vec2u(0, 0), vec2u(1, 0), vec2u(0, 1), vec2u(0, 1), vec2u(1, 0), vec2u(1, 1),
    );
    let corner = corners[index % 6u];
    let count = select(QUADS, QUADS / 2u, (tile.bits >> 18u) == 1u);
    let along = f32(min(index / 6u + corner.x, count));
    var cell = vec2f(0.0);
    switch (tile.bits >> 16u) & 3u {
        case 0u: { cell = vec2f(along, 0.0); }
        case 1u: { cell = vec2f(along, f32(count)); }
        case 2u: { cell = vec2f(0.0, along); }
        default: { cell = vec2f(f32(count), along); }
    }
    var world = place(tile, cell);
    if corner.y == 1u {
        world.y = frame.floor;
    }
    return Varyings(frame.view_projection * vec4f(world, 1.0), world, 1u);
}

// How much of the ground lies below trees.
@group(3) @binding(7) var plant_sampler: sampler;
@group(3) @binding(8) var cover_map: texture_2d<f32>;

// Trees are drawn up to here, in metres. Matches plants.rs. Further away the
// ground itself looks like their crowns.
const TREES_END = 2600.0;

// The crowns of a forest from far away: how bright each spot is, and which way
// it leans.
fn crowns(p: vec2f) -> vec3f {
    const WIDE = 8.5;
    let at = p / WIDE;
    let cell = vec2i(floor(at));
    var nearest = 9.0;
    var away = vec2f(0.0);
    var tone = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let there = cell + vec2i(x, y);
            let middle = vec2f(there) + 0.2 + 0.6 * vec2f(hash(there), hash(there + 91));
            let offset = at - middle;
            let distance = dot(offset, offset) * (0.8 + 0.5 * hash(there + 37));
            if distance < nearest {
                nearest = distance;
                away = offset;
                tone = hash(there + 53);
            }
        }
    }
    // Gaps between crowns are dark.
    let light = mix(1.15, 0.35, smoothstep(0.12, 0.55, nearest)) * mix(0.75, 1.25, tone);
    return vec3f(light, away * 1.5);
}

// Materials

struct Place {
    world: vec3f,
    // From here to the next pixel of the screen on the right and below.
    dx: vec3f,
    dy: vec3f,
    normal: vec3f,
    // Metres to the camera.
    away: f32,
    // How much of it lies below trees.
    cover: f32,
}

struct Covering {
    colour: vec3f,
    height: f32,
    // How its relief leans, as an offset to the normal.
    bump: vec3f,
    roughness: f32,
}

// Lays a material onto the ground. On steep slopes a picture seen from above
// would be drawn out, so there it is seen from the sides instead.
fn lay(kind: u32, at: Place) -> Covering {
    let roughness = materials[kind].roughness;
    let above = Spot(at.world.xz, at.dx.xz, at.dy.xz);
    let craggy = kind == ROCK || kind == MOSSY || kind == SCREE;
    if !craggy || at.normal.y > 0.92 {
        let it = grain(kind, above, at.away);
        return Covering(it.colour, it.height, vec3f(it.lean.x, 0.0, -it.lean.y), roughness);
    }
    var weights = pow(abs(at.normal), vec3f(4.0));
    weights = max(weights / (weights.x + weights.y + weights.z) - 0.1, vec3f(0.0));
    weights /= weights.x + weights.y + weights.z;
    var sum = Covering(vec3f(0.0), 0.0, vec3f(0.0), roughness);
    if weights.y > 0.0 {
        let it = grain(kind, above, at.away);
        sum.colour += weights.y * it.colour;
        sum.height += weights.y * it.height;
        sum.bump += weights.y * vec3f(it.lean.x, 0.0, -it.lean.y);
    }
    // Pictures of the sides stand upright: their top is up.
    let down = vec2f(1.0, -1.0);
    if weights.x > 0.0 {
        let side = Spot(at.world.zy * down, at.dx.zy * down, at.dy.zy * down);
        let it = grain(kind, side, at.away);
        sum.colour += weights.x * it.colour;
        sum.height += weights.x * it.height;
        sum.bump += weights.x * vec3f(0.0, it.lean.y, it.lean.x);
    }
    if weights.z > 0.0 {
        let side = Spot(at.world.xy * down, at.dx.xy * down, at.dy.xy * down);
        let it = grain(kind, side, at.away);
        sum.colour += weights.z * it.colour;
        sum.height += weights.z * it.height;
        sum.bump += weights.z * vec3f(it.lean.x, it.lean.y, 0.0);
    }
    return sum;
}

// How much there is of each material.
fn shares(world: vec3f, normal: vec3f, curvature: f32, cover: f32) -> array<f32, KINDS> {
    let p = world.xz;
    let broad = patches(p / 90.0) * 0.6 + patches(p / 23.0 + 7.3) * 0.4;
    let fine = patches(p / 3.1) * 0.6 + patches(p / 0.7 + 3.1) * 0.4;
    let flat_enough = normal.y + (broad - 0.5) * 0.10 + (fine - 0.5) * 0.06 - curvature * 0.05;
    let uneven = world.y + (broad - 0.5) * 160.0;

    // Where it is warm, plants hold on to much steeper ground and grow higher up.
    let bare = mix(0.66, 0.79, frame.snow);
    let rocky = 1.0 - smoothstep(bare - 0.04, bare + 0.03, flat_enough);
    let loose = (1.0 - rocky) * (1.0 - smoothstep(bare + 0.03, bare + 0.11, flat_enough));
    let green = 1.0 - rocky - loose;
    let high = mix(smoothstep(430.0, 640.0, uneven), smoothstep(250.0, 400.0, uneven), frame.snow);
    let damp = (1.0 - high) * smoothstep(0.3, 0.6, broad) * (1.0 - 0.7 * frame.snow);

    var result = array<f32, KINDS>();
    result[MOSSY] = rocky * damp;
    result[ROCK] = rocky * (1.0 - damp);
    result[SCREE] = loose * mix(0.35, 0.9, high) + green * high * 0.75;
    result[SOIL] = loose * mix(0.65, 0.1, high) + green * 0.45 * smoothstep(0.58, 0.8, fine);
    let leafy = smoothstep(0.62, 0.85, patches(p / 31.0 + 3.7)) * (1.0 - 0.8 * frame.snow);
    // Fallen leaves gather below trees, and grass finds no light there.
    let fallen = max(0.35 * leafy, smoothstep(0.15, 0.75, cover) * (0.5 + 0.5 * leafy));
    result[LITTER] = green * (1.0 - high) * fallen;
    result[GRASS] = green * (1.0 - high) * (1.0 - fallen);

    // Snow lies where it is cold and not too steep.
    let cold = frame.snow * smoothstep(400.0, 470.0, uneven + (fine - 0.5) * 30.0)
        * smoothstep(0.62, 0.76, flat_enough);
    // Beaches, with pebbles where they get steeper and here and there in between.
    let above = world.y - frame.sea;
    let shore = 1.0 - smoothstep(2.0, 7.0, above + (broad - 0.5) * 4.0 + (fine - 0.5) * 2.0);
    let gentle = smoothstep(0.80, 0.93, flat_enough);
    let stony = max(1.0 - gentle, 0.8 * smoothstep(0.66, 0.78, patches(p / 37.0 + 11.9)));
    for (var i = 0u; i < KINDS; i++) {
        result[i] *= (1.0 - cold) * (1.0 - shore * mix(0.4, 1.0, gentle));
    }
    result[SNOW] += cold;
    result[SAND] += shore * gentle * (1.0 - stony);
    result[PEBBLES] += shore * stony * mix(0.4, 1.0, gentle);
    return result;
}

// The two materials that there is most of. Where they meet, the higher one
// shows, the way stones stick out of sand.
fn covering(at: Place, curvature: f32) -> Covering {
    var all = shares(at.world, at.normal, curvature, at.cover);
    var first = 0u;
    var second = 1u;
    if all[1] > all[0] {
        first = 1u;
        second = 0u;
    }
    for (var i = 2u; i < KINDS; i++) {
        if all[i] > all[first] {
            second = first;
            first = i;
        } else if all[i] > all[second] {
            second = i;
        }
    }
    let top = lay(first, at);
    let share = all[second] / max(all[first] + all[second], 1e-4);
    if share < 0.14 {
        return top;
    }
    let other = lay(second, at);
    let t = smoothstep(-0.15, 0.15, (share - 0.5) * 1.8 + (other.height - top.height) * 0.6);
    return Covering(
        mix(top.colour, other.colour, t),
        mix(top.height, other.height, t),
        mix(top.bump, other.bump, t),
        mix(top.roughness, other.roughness, t),
    );
}

// The measuring grid

// How much of the pixel is covered by lines `width` wide, every `spacing` metres.
// Lines thinner than a pixel stay a pixel wide and fade instead, so they never shimmer.
fn lines(position: vec2f, footprint: vec2f, spacing: f32, width: f32) -> f32 {
    let pixel = footprint / spacing;
    let wanted = vec2f(width / spacing);
    let drawn = clamp(wanted, pixel, vec2f(0.5));
    let offset = abs(fract(position / spacing + 0.5) - 0.5) * 2.0;
    var line = 1.0 - smoothstep(drawn - pixel, drawn + pixel, offset);
    line *= clamp(wanted / drawn, vec2f(0.0), vec2f(1.0));
    // Once a cell is smaller than a pixel, only the average is left.
    line = mix(line, wanted, clamp(pixel * 2.0 - 1.0, vec2f(0.0), vec2f(1.0)));
    return mix(line.x, 1.0, line.y);
}

// A single line along one axis, from the origin outwards.
fn axis(across: f32, along: f32, footprint: f32) -> f32 {
    let half_width = max(0.5, footprint);
    let line = 1.0 - smoothstep(half_width - footprint, half_width + footprint, abs(across));
    return line * step(0.0, along);
}

fn measuring_grid(colour: vec3f, p: vec2f, footprint: vec2f) -> vec3f {
    var marked = mix(colour, vec3f(0.5), 0.35 * lines(p, footprint, 10.0, 0.15));
    marked = mix(marked, vec3f(0.8), 0.6 * lines(p, footprint, 100.0, 0.6));
    marked = mix(marked, vec3f(0.85, 0.05, 0.04), axis(p.y, p.x, footprint.y));
    return mix(marked, vec3f(0.04, 0.16, 0.90), axis(p.x, p.y, footprint.x));
}

@fragment
fn shade(in: Varyings) -> @location(0) vec4f {
    let uv = (in.world.xz + frame.half_size + 0.5 * frame.spacing)
        / (2.0 * frame.half_size + frame.spacing);
    let measured = textureSample(surface, surface_sampler, uv);
    let footprint = fwidth(in.world.xz);
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let away = length(in.world - frame.eye);
    let view = (frame.eye - in.world) / away;

    var normal = normalize(vec3f(-measured.x, 1.0, -measured.y));
    var open = measured.w;
    var colour = vec3f(0.0);
    var roughness = 0.95;
    var bump = vec3f(0.0);
    var shade_of_trees = 0.0;
    if in.wall == 1u {
        normal = normalize(cross(dy, dx));
        open = 0.8;
        let bands = patches(vec2f(in.world.y / 6.0, 0.5)) * 0.6 + patches(vec2f(in.world.y / 1.7, 9.5)) * 0.4;
        colour = mix(vec3f(0.080, 0.066, 0.052), vec3f(0.135, 0.112, 0.088), bands);
    } else {
        let on_map = in.world.xz / (2.0 * frame.half_size) + 0.5;
        let cover = textureSampleLevel(cover_map, plant_sampler, on_map, 0.0).r;
        let it = covering(Place(in.world, dx, dy, normal, away, cover), measured.z);
        let slow = patches(in.world.xz / 210.0 + 5.1) * 0.6 + patches(in.world.xz / 61.0) * 0.4;
        colour = it.colour * (0.82 + 0.36 * slow);
        bump = it.bump;
        // Gaps between stones and leaves see less of the sky.
        open *= 0.65 + 0.35 * smoothstep(0.05, 0.5, it.height);
        // The waves keep the lowest part of the beach wet.
        let wet = 1.0 - smoothstep(0.15, 0.9, in.world.y - frame.sea + 0.4 * it.height);
        colour *= 1.0 - 0.45 * wet;
        roughness = mix(it.roughness, 0.4, wet);
        shade_of_trees = cover;
        // Where trees are too small to be drawn, the ground takes on their looks.
        let forest = cover * smoothstep(0.55 * TREES_END, 0.95 * TREES_END, away);
        if forest > 0.0 {
            let crown = crowns(in.world.xz);
            // Crowns narrower than a pixel only leave their average.
            let blur = smoothstep(2.0, 7.0, max(footprint.x, footprint.y));
            let light = mix(crown.x, 0.8, blur);
            let green = mix(vec3f(0.030, 0.055, 0.014), vec3f(0.052, 0.082, 0.020), slow);
            colour = mix(colour, green * light, forest);
            bump = mix(bump, vec3f(crown.y, 0.0, crown.z) * (1.0 - blur), forest);
            open = mix(open, 0.9 * measured.w, forest);
            roughness = mix(roughness, 0.95, forest);
            shade_of_trees = cover - forest;
        }
    }
    if frame.grid > 0.0 {
        colour = measuring_grid(colour, in.world.xz, footprint);
    }

    // Far away the mesh is coarser than these normals, so some would face away from
    // the camera and draw dark outlines along crests. Turn those back to its side.
    normal = normalize(normal + view * max(0.05 - dot(normal, view), 0.0));
    let detailed = normalize(normal + bump);

    var lit = 0.0;
    if dot(detailed, frame.sun) > 0.0 {
        lit = sun_reaches(in.world, normal);
        // Shadow maps hold trees only up to some distance.
        lit *= 1.0 - 0.8 * shade_of_trees * smoothstep(600.0, 950.0, away);
    }
    open *= 1.0 - 0.5 * shade_of_trees;
    let seen = reflected(colour, roughness, detailed, view, open, lit, 1.0);
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    let finished = through_air(seen, screen, away) * light.exposure;
    return vec4f(with_brush(finished, in.world.xz), 1.0);
}
