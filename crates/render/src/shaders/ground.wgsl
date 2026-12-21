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

// A grid point, slid towards the next coarser grid: where it is, and how far
// apart the points of the grid are that it ended up on.
fn slid(tile: Patch, cell: vec2f) -> vec3f {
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
    return vec3f(p, quad);
}

// Its position in the world.
fn place(tile: Patch, cell: vec2f) -> vec3f {
    let it = slid(tile, cell);
    return terraced(it.xy, height_at(it.xy, it.z), it.z, true);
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
    // The ground that the camera sees. A coarser one would cut across hollows and
    // shade the real ground below it. Where terraces may be cut into it, it lies
    // below all of them instead: that is much faster, and nobody misses the
    // shadows of those steps.
    let cascade = (tile.bits >> 8u) & 255u;
    let it = slid(tile, cell_of(index));
    var height = height_at(it.xy, it.z);
    if it.z <= 5.0 && has_terraces() {
        height -= 0.9 * smoothstep(0.02, 0.05, field_shares(it.xy).g);
    }
    return frame.cascades[cascade].matrix * vec4f(it.x, height, it.y, 1.0);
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
// How far the rules of the rice accept every place.
@group(3) @binding(9) var field_map: texture_2d<f32>;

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

// What the ground is made of, baked from the scene's materials (splat.wgsl):
// two layers of four materials each, and which look each of them shows.
@group(1) @binding(11) var splat: texture_2d_array<f32>;
@group(1) @binding(12) var<uniform> looks: array<vec4u, 2>;

// How much there is of each look here.
fn shares(at: Place) -> array<f32, NATURAL> {
    let side = f32(textureDimensions(splat).x);
    let spacing = 2.0 * frame.half_size / (side - 1.0);
    let uv = (at.world.xz + frame.half_size + 0.5 * spacing) / (2.0 * frame.half_size + spacing);
    // Where a pixel covers more than a texel, a coarser level stands in.
    let footprint = max(length(at.dx.xz), length(at.dy.xz));
    let level = max(log2(footprint / spacing), 0.0);
    let low = textureSampleLevel(splat, surface_sampler, uv, 0, level);
    let high = textureSampleLevel(splat, surface_sampler, uv, 1, level);
    var result = array<f32, NATURAL>();
    for (var i = 0u; i < 4u; i++) {
        result[min(looks[0][i], NATURAL - 1u)] += low[i];
        result[min(looks[1][i], NATURAL - 1u)] += high[i];
    }
    return result;
}

// The two materials that there is most of. Where they meet, the higher one
// shows, the way stones stick out of sand.
fn covering(at: Place) -> Covering {
    var all = shares(at);
    var first = 0u;
    var second = 1u;
    if all[1] > all[0] {
        first = 1u;
        second = 0u;
    }
    for (var i = 2u; i < NATURAL; i++) {
        if all[i] > all[first] {
            second = first;
            first = i;
        } else if all[i] > all[second] {
            second = i;
        }
    }
    let top = lay(first, at);
    // The maps change over metres. Up close, edges between materials are ragged.
    let ragged = (patches(at.world.xz / 1.7 + 5.1) - 0.5) * 0.3 + (patches(at.world.xz / 0.55) - 0.5) * 0.12;
    let even = all[second] / max(all[first] + all[second], 1e-4);
    let share = even + ragged * smoothstep(0.02, 0.2, even) * smoothstep(60.0, 20.0, at.away);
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

// Between houses

// How far every place is from the nearest lot of a town, and how much of a city
// it is there. See lots.wgsl.
@group(1) @binding(15) var town_map: texture_2d<f32>;

// Where people walk every day, nothing grows: packed earth in villages, and
// concrete in cities. In parks there is a lawn instead of what grows wild.
fn trodden(at: Place, wild: Covering) -> Covering {
    let near = lots_at(at.world.xz);
    let metres = near.room;
    var natural = wild;
    if near.lawn > 0.0 {
        let grass = lay(GRASS, at);
        natural.colour = mix(wild.colour, mown(at.world.xz, grass.colour), near.lawn);
        natural.height = mix(wild.height, grass.height, near.lawn);
        natural.bump = mix(wild.bump, 0.6 * grass.bump, near.lawn);
        natural.roughness = mix(wild.roughness, grass.roughness, near.lawn);
    }
    if metres > 3.4 {
        return natural;
    }
    let broad = patches(at.world.xz / 2.7 + 11.0);
    let fine = patches(at.world.xz / 0.5 + 3.0);
    let ragged = 0.9 * (broad - 0.5) + 0.5 * (fine - 0.5);
    let share = (1.0 - smoothstep(0.7, 2.4, metres + ragged)) * (1.0 - 0.7 * near.lawn);
    if share <= 0.0 {
        return natural;
    }
    var ground = lay(SOIL, at);
    ground.colour *= 1.25;
    let poured = smoothstep(0.42, 0.52, near.urban + 0.28 * (broad - 0.5));
    if poured > 0.0 {
        var slab = lay(CONCRETE, at);
        slab.colour *= 0.62 + 0.35 * broad;
        ground = Covering(
            mix(ground.colour, slab.colour, poured),
            mix(ground.height, slab.height, poured),
            mix(ground.bump, slab.bump, poured),
            mix(ground.roughness, slab.roughness, poured),
        );
    }
    return Covering(
        mix(natural.colour, ground.colour, share),
        mix(natural.height, ground.height, share),
        mix(natural.bump, ground.bump, share),
        mix(natural.roughness, ground.roughness, share),
    );
}

// Rice fields

// How far the rules of the rice accept a place, and the most of that around it.
fn field_shares(p: vec2f) -> vec2f {
    return textureSampleLevel(field_map, plant_sampler, p / (2.0 * frame.half_size) + 0.5, 0.0).rg;
}

struct Paddy {
    it: Covering,
    // How much open water there is, and how level the ground is.
    water: f32,
    level: f32,
}

// The colour of a field of rice from above, by how far it has got.
fn rice_colour(ripe: f32) -> vec3f {
    const YOUNG = vec3f(0.165, 0.300, 0.042);
    const LUSH = vec3f(0.080, 0.180, 0.016);
    const TURNING = vec3f(0.180, 0.210, 0.032);
    const GOLDEN = vec3f(0.330, 0.245, 0.060);
    var colour = mix(YOUNG, LUSH, smoothstep(0.16, 0.46, ripe));
    colour = mix(colour, TURNING, smoothstep(0.62, 0.82, ripe));
    return mix(colour, GOLDEN, smoothstep(0.80, 0.98, ripe));
}

fn paddy(at: Place, plot: Plot) -> Paddy {
    let p = at.world.xz;
    let pixel = max(length(at.dx.xz), length(at.dy.xz));
    let broad = patches(p / 7.3 + 8.1);
    let fine = patches(p / 0.8 + 3.7);
    let ripe = plot.ripe + 0.06 * (broad - 0.5);
    let bare = smoothstep(1.06, 1.10, plot.ripe);

    // Mud, which dries as the rice gets ripe.
    var it = lay(SOIL, at);
    let wet = 1.0 - smoothstep(0.35, 0.8, ripe);
    // Under water it is stirred up, and paler than its own wet colour.
    it.colour = mix(it.colour * 1.1, it.colour * 0.45 + vec3f(0.060, 0.050, 0.032), wet);
    // Its shine is that of the water on it, which comes later.
    it.roughness = 0.93;

    // Rows of plants. From further away than a row is wide only their average is left.
    let grown = smoothstep(0.05, 0.45, ripe) * (1.0 - bare);
    let row = abs(fract(plot.across / ROW) - 0.5) * 2.0;
    let half_row = mix(0.16, 1.0, grown);
    let soft = max(2.0 * pixel / ROW, 0.12);
    let blur = smoothstep(0.25, 0.8, pixel / ROW);
    let line = mix(1.0 - smoothstep(half_row - soft, half_row + soft, row), half_row, blur);
    let planted = smoothstep(0.05, 0.11, plot.ripe) * (1.0 - bare);
    // Up close the plants themselves stand there, over the mud that they shade.
    let drawn = 1.0 - smoothstep(38.0, 64.0, at.away);
    let gust = patches((p + frame.time * vec2f(2.3, 1.1)) / 13.0);
    var green = rice_colour(ripe) * (0.80 + 0.40 * broad) * (0.88 + 0.24 * plot.tone);
    green *= 0.92 + 0.16 * gust * grown;
    let covered = planted * line * mix(1.0, 0.55 * grown, drawn);
    it.colour = mix(it.colour, green * mix(1.0, 0.45, drawn), covered);
    it.roughness = mix(it.roughness, 0.9, covered);
    it.height = mix(0.35, 0.6, covered);
    // What the harvest leaves: straw in rows.
    let straw = bare * mix(1.0 - smoothstep(0.35, 0.65, row), 0.5, blur);
    it.colour = mix(it.colour, vec3f(0.30, 0.235, 0.115) * (0.7 + 0.6 * fine), 0.85 * straw);
    it.bump *= 0.4;

    // Water stands between the plants until they close their rows.
    var water = (1.0 - smoothstep(0.30, 0.46, ripe)) * (1.0 - bare) * (1.0 - 0.9 * covered);
    water *= smoothstep(0.02, 0.10, plot.edge - plot.bank);

    // The bank: earth with grass on it. The tracks between districts are worn
    // bare in the middle.
    let ragged = 0.30 * (fine - 0.5) * min(plot.bank, 0.7);
    let wide = max(plot.bank, 0.6 * pixel);
    let bank = 1.0 - smoothstep(0.80 * wide, 1.15 * wide + 0.5 * pixel, plot.edge + ragged);
    if bank > 0.0 {
        var ridge = lay(GRASS, at);
        ridge.colour *= vec3f(0.95, 1.0, 0.75) * (0.7 + 0.5 * broad);
        let earth = lay(SOIL, at);
        var worn = 0.35 * smoothstep(0.45, 0.75, fine);
        if plot.bank > 1.0 {
            worn = max(worn, 1.0 - smoothstep(0.35, 0.75, plot.edge + ragged));
        }
        ridge = blended(ridge, earth, worn);
        it = blended(it, ridge, bank * min(plot.bank / wide, 1.0));
        water *= 1.0 - bank;
        // It is rounded, and falls off towards the field.
        let falls = smoothstep(0.35 * wide, 0.9 * wide, plot.edge) * bank;
        let near = 1.0 - smoothstep(0.1, 0.5, pixel);
        it.bump -= vec3f(plot.toward.x, 0.0, plot.toward.y) * 0.85 * falls * near;
    }
    // From far away the sides of a bank are smaller than what draws them.
    return Paddy(it, water, max(0.9 * (1.0 - bank), smoothstep(35.0, 110.0, at.away)));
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
    var water = 0.0;
    if in.wall == 1u {
        normal = normalize(cross(dy, dx));
        open = 0.8;
        let bands = patches(vec2f(in.world.y / 6.0, 0.5)) * 0.6 + patches(vec2f(in.world.y / 1.7, 9.5)) * 0.4;
        colour = mix(vec3f(0.080, 0.066, 0.052), vec3f(0.135, 0.112, 0.088), bands);
    } else {
        let on_map = in.world.xz / (2.0 * frame.half_size) + 0.5;
        let cover = textureSampleLevel(cover_map, plant_sampler, on_map, 0.0).r;
        let here = Place(in.world, dx, dy, normal, away, cover);
        let road = roads_at(in.world.xz, BRIDGE | RIVER);
        // Seen from afar a road is narrower than a pixel, and only covers a part of it.
        let right = right_of(road.ahead);
        let pixel = abs(dot(dx.xz, right)) + abs(dot(dy.xz, right));
        var paved = 0.0;
        if road.edge < 3.5 {
            let worn = mix(0.25, 1.1, road.wear) * f32(pavement_of(road.flags) == UNPAVED);
            let ragged = (patches(in.world.xz / 1.1 + 4.0) - 0.5) * 0.34
                + (patches(in.world.xz / 0.27) - 0.5) * 0.17;
            let close = smoothstep(0.02 + 0.5 * pixel, -0.02 - 0.5 * pixel, road.edge + worn * ragged);
            paved = mix(close, stripe(road.across, road.half, max(pixel, 0.01)), smoothstep(1.0, 3.0, pixel));
        }
        var it = Covering(vec3f(0.0), 0.0, vec3f(0.0), 0.95);
        if paved < 0.999 {
            var plot: Plot;
            var field = false;
            if textureDimensions(field_map).x > 1u && field_shares(in.world.xz).g > 0.05 {
                plot = field_at(in.world.xz);
                field = farmed(plot);
            }
            if field {
                // The bank of a terrace can be steep, and shows what lies on slopes.
                var face = normalize(cross(dy, dx));
                face *= sign(face.y + 1e-6);
                let laid = paddy(Place(in.world, dx, dy, face, away, cover), plot);
                it = trodden(here, laid.it);
                water = laid.water;
                normal = normalize(mix(face, vec3f(0.0, 1.0, 0.0), laid.level));
            } else {
                it = trodden(here, covering(here));
            }
            if road.edge < 3.5 {
                let beside = roadside(here, road);
                let t = beside.share * smoothstep(3.0, 1.0, pixel);
                it = blended(it, beside.it, smoothstep(0.0, 1.0, t + 0.5 * t * (1.0 - t) * (beside.it.height - it.height)));
            }
        }
        if paved > 0.001 && (road.flags & PATH) != 0u {
            // It lies on the ground as it is.
            it = blended(it, path_surface(here, road), paved);
            water *= 1.0 - paved;
        } else if paved > 0.001 {
            it = blended(it, road_surface(here, road), paved);
            water *= 1.0 - paved;
            // The road is flatter than the samples of the ground around it.
            let side = sign(road.across) * 0.02 * min(abs(road.across) * 2.0, 1.0);
            let rise = road.ahead * road.grade - right * side;
            let level = normalize(vec3f(-rise.x, 1.0, -rise.y));
            normal = normalize(mix(normal, level, paved * smoothstep(0.0, -0.6, road.edge)));
        }
        // Near a waterfall the rock is wet and dark, with moss on it.
        let spray = spray_at(in.world);
        if spray > 0.0 {
            let moss = materials[MOSSY].colour * (0.6 + 0.8 * patches(in.world.xz / 1.7));
            it.colour = mix(it.colour, moss, 0.35 * spray * smoothstep(0.3, 0.7, normal.y + 0.3));
            it.colour *= 1.0 - 0.5 * spray;
            it.roughness = mix(it.roughness, 0.3, spray);
        }
        let slow = patches(in.world.xz / 210.0 + 5.1) * 0.6 + patches(in.world.xz / 61.0) * 0.4;
        colour = it.colour * mix(0.82 + 0.36 * slow, 1.0, 0.7 * paved);
        bump = it.bump;
        // Gaps between stones and leaves see less of the sky.
        open *= 0.65 + 0.35 * smoothstep(0.05, 0.5, it.height);
        // The waves keep the lowest part of the beach wet.
        let wet = 1.0 - smoothstep(0.15, 0.9, in.world.y - frame.sea + 0.4 * it.height);
        colour *= 1.0 - 0.45 * wet;
        roughness = mix(it.roughness, 0.4, wet);
        shade_of_trees = cover;
        // Where trees are too small to be drawn, the ground takes on their looks.
        let forest = cover * smoothstep(0.55 * TREES_END, 0.95 * TREES_END, away) * (1.0 - paved);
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
    var seen = reflected(colour, roughness, detailed, view, open, lit, 1.0);
    if water > 0.0 {
        // The sky, and the sun in ripples that the wind makes.
        let ripple = (vec2f(
            patches(in.world.xz * 1.7 + frame.time * 0.31),
            patches(in.world.xz * 1.7 - frame.time * 0.27 + 19.0),
        ) - 0.5) * 0.05;
        let surface = normalize(vec3f(ripple.x, 1.0, ripple.y));
        var back = reflect(-view, surface);
        back.y = max(back.y, 0.02);
        let sky = sky_light(sky_map, smooth_sampler, normalize(back));
        // Mud makes it a dull mirror. Around the sun it would blind otherwise.
        let mirrored = 0.03 + 0.62 * pow(1.0 - max(dot(surface, view), 0.0), 4.0);
        let usual = skylight(vec3f(0.0, 1.0, 0.0)) * 0.9;
        let seen_sky = min(sky, usual);
        let glint = min(pow(max(dot(normalize(back), frame.sun), 0.0), 700.0) * 16.0, 16.0) * lit;
        seen = mix(seen, seen * 0.8 * (1.0 - mirrored) + seen_sky * mirrored + light.sun * glint * 0.02, water);
    }
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    let finished = through_air(seen, screen, away) * light.exposure;
    return vec4f(with_brush(finished, in.world.xz), 1.0);
}
