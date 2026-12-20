// Draws the terrain as a grid of patches. Each patch has the same number of
// quads, so patches near the camera are small and fine. Between two levels of
// detail the finer grid slides onto the coarser one, which leaves no cracks
// and no visible switch (CDLOD, Strugar 2010).

@group(1) @binding(0) var heights: texture_2d<f32>;
@group(1) @binding(1) var surface: texture_2d<f32>;
@group(1) @binding(2) var surface_sampler: sampler;

const QUADS = 64u;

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
    return vec3f(p.x, height_at(p, tile.quad), p.y);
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

// Colours. These are plain stand-ins until there are materials.

fn hash(cell: vec2i) -> f32 {
    var v = bitcast<vec2u>(cell) * 1664525u + 1013904223u;
    v.x += v.y * 1664525u;
    v.y += v.x * 1664525u;
    v ^= v >> vec2u(16u);
    v.x += v.y * 1664525u;
    return f32(v.x ^ (v.x >> 16u)) / 4294967296.0;
}

// Random patches, from 0 to 1.
fn patches(p: vec2f) -> f32 {
    let cell = vec2i(floor(p));
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash(cell), hash(cell + vec2i(1, 0)), u.x),
        mix(hash(cell + vec2i(0, 1)), hash(cell + vec2i(1, 1)), u.x),
        u.y,
    );
}

fn ground_colour(world: vec3f, normal: vec3f, curvature: f32) -> vec3f {
    let p = world.xz;
    let broad = patches(p / 90.0) * 0.6 + patches(p / 23.0 + 7.3) * 0.4;
    let fine = patches(p / 3.1) * 0.6 + patches(p / 0.7 + 3.1) * 0.4;
    let rock = mix(vec3f(0.150, 0.138, 0.125), vec3f(0.245, 0.228, 0.205), broad * 0.6 + fine * 0.4);
    let grass = mix(vec3f(0.060, 0.078, 0.026), vec3f(0.120, 0.118, 0.048), broad);
    let soil = mix(vec3f(0.135, 0.108, 0.075), vec3f(0.190, 0.160, 0.115), fine);
    let snow = vec3f(0.78, 0.81, 0.85);

    let rough = (broad - 0.5) * 0.10 + (fine - 0.5) * 0.05 - curvature * 0.05;
    let flat_enough = normal.y + rough;
    var colour = mix(rock, soil, smoothstep(0.74, 0.82, flat_enough));
    let alpine = smoothstep(250.0, 400.0, world.y + (broad - 0.5) * 160.0);
    colour = mix(colour, mix(grass, soil, alpine * 0.8), smoothstep(0.82, 0.90, flat_enough));
    let cold = smoothstep(400.0, 470.0, world.y + (broad - 0.5) * 140.0 + (fine - 0.5) * 30.0);
    return mix(colour, snow, cold * smoothstep(0.66, 0.78, flat_enough));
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
    let facing = cross(dpdy(in.world), dpdx(in.world));

    var normal = normalize(vec3f(-measured.x, 1.0, -measured.y));
    var open = measured.w;
    var colour = ground_colour(in.world, normal, measured.z);
    if frame.grid > 0.0 {
        colour = measuring_grid(colour, in.world.xz, footprint);
    }
    if in.wall == 1u {
        normal = normalize(facing);
        open = 0.8;
        let bands = patches(vec2f(in.world.y / 6.0, 0.5)) * 0.6 + patches(vec2f(in.world.y / 1.7, 9.5)) * 0.4;
        colour = mix(vec3f(0.080, 0.066, 0.052), vec3f(0.135, 0.112, 0.088), bands);
    }

    // Far away the mesh is coarser than these normals, so some would face away from
    // the camera and draw dark outlines along crests. Turn those back to its side.
    let view = normalize(frame.eye - in.world);
    normal = normalize(normal + view * max(0.05 - dot(normal, view), 0.0));

    let toward_sun = max(dot(normal, frame.sun), 0.0);
    var arriving = surroundings(normal, open);
    if toward_sun > 0.0 {
        arriving += light.sun * toward_sun * sun_reaches(in.world, normal);
    }
    let distance = length(in.world - frame.eye);
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    let seen = through_air(colour / PI * arriving, screen, distance);
    return vec4f(seen * light.exposure, 1.0);
}
