// Draws the terrain as a grid of patches. Each patch has the same number of
// quads, so patches near the camera are small and fine. Between two levels of
// detail the finer grid slides onto the coarser one, which leaves no cracks
// and no visible switch (CDLOD, Strugar 2010).

@group(1) @binding(0) var heights: texture_2d<f32>;
@group(1) @binding(1) var surface: texture_2d<f32>;
@group(1) @binding(2) var surface_sampler: sampler;

const QUADS = 32u;

// What there may be on the patches of a pipeline. Without roads or fields it is
// much faster, even where the others have none. See kinds.rs.
override ROADS = true;
override FIELDS = true;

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

// The curve stays between the four samples around it, so that it does not ring
// beside a step, as at the mouth of a tunnel. Matches `HeightField::height`.
fn between_samples(curve: f32, cell: vec2i) -> f32 {
    let a = height_sample(cell);
    let b = height_sample(cell + vec2i(1, 0));
    let c = height_sample(cell + vec2i(0, 1));
    let d = height_sample(cell + vec2i(1, 1));
    return clamp(curve, min(min(a, b), min(c, d)), max(max(a, b), max(c, d)));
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
        return between_samples(total, cell);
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
const TREES_END = 1900.0;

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

// How the rock of a volcano looks at a place, whatever it is covered with: all
// of this is noise, which is worked out once for the materials that meet there.
struct Stone {
    // Slow changes from place to place and quicker ones, from 0 to 1.
    broad: f32,
    broken: f32,
    // How bright the bed of lava is that crops out in a face, and its seams and
    // the streaks that water has drawn down it. 1 on ground that is no face.
    beds: f32,
    // How much creepers and ferns cover of what is not sheer, from 0 to 1.
    cover: f32,
}

fn stone_at(at: Place) -> Stone {
    let world = at.world;
    let broad = patches(world.xz / 105.0 + world.y / 180.0);
    let broken = patches(world.xz / 24.0 + vec2f(world.y / 43.0, -world.y / 57.0));
    var beds = 1.0;
    let face = smoothstep(0.82, 0.52, at.normal.y);
    // What is narrower than a pixel leaves its average.
    let pixel = max(length(at.dx), length(at.dy));
    if face > 0.0 && pixel < 7.0 {
        // The beds dip and bend a little, and none is as thick as the next.
        let level = world.y + 0.11 * world.x - 0.06 * world.z + 16.0 * broad + 7.0 * broken;
        var shade = mix(0.72 + 0.56 * patches(vec2f(level / 7.0, 3.5)), 1.0, smoothstep(2.5, 7.0, pixel));
        let near = 1.0 - smoothstep(0.3, 0.8, pixel);
        if near > 0.0 {
            let thin = patches(vec2f(level / 1.7, 8.5));
            // Seen from above, a face is drawn out: so are these, down the face.
            let streaks = patches(world.xz / 1.9);
            let seam = 1.0 - smoothstep(0.0, 0.06, abs(thin - 0.5));
            shade *= 1.0 + near * (0.30 * (thin - 0.5) + 0.40 * (streaks - 0.5) - 0.40 * seam);
        }
        beds = mix(1.0, shade, face);
    }
    // They like the lava least that air has burnt red: see `volcanic`.
    let cover = smoothstep(0.36, 0.62, 0.55 * (1.0 - broad) + 0.45 * broken);
    return Stone(broad, broken, beds, cover);
}

fn of_stone(kind: u32) -> bool {
    return kind == ROCK || kind == MOSSY || kind == SCREE;
}

// What grows on the ledges of a wall, and hangs down from them.
fn on_ledge(grass: Covering, at: Place) -> Covering {
    var it = grass;
    it.colour *= mix(vec3f(0.62, 0.72, 0.55), vec3f(1.0), smoothstep(0.55, 0.85, at.normal.y));
    it.colour.r = min(it.colour.r, 0.92 * it.colour.g);
    return it;
}

// A kind of ground as it lies on the slopes of the island: where that is steep, its stone stands in
// walls. See crags.wgsl.
fn on_slope(kind: u32, at: Place, walked: f32, stone: Stone, wall: Wall, steep: f32) -> Covering {
    let bare = steep * f32(of_stone(kind));
    // Of what lies loose in front of the wall and what grows on it only the larger part shows. So
    // no more than one of them has to be laid.
    let loose = 1.0 - bare;
    let green = bare * wall.green;
    let part = max(loose, green);
    if part <= 0.0 {
        return wall.it;
    }
    let grows = green > loose;
    var it = laid(select(kind, GRASS, grows), at, walked);
    if grows {
        it = on_ledge(it, at);
    } else {
        it = volcanic(it, at, kind, stone);
    }
    if bare <= 0.0 {
        return it;
    }
    return blended(wall.it, it, part / (part + bare - green));
}

// The rock of a volcano, where it lies on natural ground. Scans from all over
// the world are pale and the same everywhere; this rock is dark above the
// reach of the sea, and burnt red in places. On its faces beds of lava lie one
// above the other. Further down, where it is warm and wet, creepers and ferns
// cover much of it.
fn volcanic(it: Covering, at: Place, kind: u32, stone: Stone) -> Covering {
    let above = at.world.y - frame.sea;
    var result = it;
    if kind == GRASS {
        // High up the grass is coarse and dry, and has no more gloss than the rock beside it.
        result.roughness = mix(it.roughness, 1.0, smoothstep(330.0, 480.0, above));
        return result;
    }
    if !of_stone(kind) {
        return it;
    }
    let high = smoothstep(2.0, 45.0, above);
    let lava = lava_at(above, stone);
    // Ash and cinders are no paler than the rock that they come from.
    var tint = vec3f(mix(1.0, select(0.55, 0.80, kind == MOSSY), high));
    // Where the lava was full of iron, air has turned it red, most of all near
    // the mouth that it came from.
    let iron = 0.7 * stone.broad + 0.3 * stone.broken + 0.2 * smoothstep(560.0, 860.0, above);
    let burnt = lava * smoothstep(0.56, 0.80, iron) * f32(kind != MOSSY);
    tint *= mix(vec3f(1.0), vec3f(1.30, 0.86, 0.66), 0.75 * burnt);
    // Further down it is the same pale stone as the walls that it has come from.
    let pale = high * (1.0 - lava) * f32(kind != MOSSY);
    let bright = dot(it.colour, vec3f(0.2126, 0.7152, 0.0722));
    result.colour = mix(it.colour * tint, 0.95 * bright * vec3f(1.07, 1.0, 0.89), 0.85 * pale);
    result.colour *= mix(1.0, 1.7, pale * reef_at(at.world, stone));
    result.colour *= select(stone.beds, 1.0, kind == SCREE);
    // It is rougher than anything else, which leaves it without gloss: see `ground_surface`.
    result.roughness = mix(it.roughness, 1.0, high);
    let lush = (1.0 - smoothstep(380.0, 600.0, above)) * f32(kind != MOSSY);
    if lush > 0.0 {
        let green = materials[GRASS].colour * (0.7 + 0.6 * stone.broken);
        result.colour = mix(result.colour, green, lush * stone.cover * select(0.3, 0.8, kind == SCREE));
    }
    return result;
}

// The two materials that there is most of. Where they meet, the higher one
// shows, the way stones stick out of sand. `walked` is how much people walk there.
fn covering(at: Place, walked: f32) -> Covering {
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
    // The maps change over metres. Up close, edges between materials are ragged.
    let ragged = (patches(at.world.xz / 1.7 + 5.1) - 0.5) * 0.3 + (patches(at.world.xz / 0.55) - 0.5) * 0.12;
    let even = all[second] / max(all[first] + all[second], 1e-4);
    let share = even + ragged * smoothstep(0.02, 0.2, even) * smoothstep(60.0, 20.0, at.away);
    let alone = share < 0.14;
    var stone = Stone(0.5, 0.5, 1.0, 0.0);
    var wall = Wall(Covering(vec3f(0.0), 0.0, vec3f(0.0), 1.0), 0.0);
    var steep = 0.0;
    if of_stone(first) || (!alone && of_stone(second)) {
        stone = stone_at(at);
        steep = smoothstep(0.86, 0.74, at.normal.y) * smoothstep(0.3, 1.5, at.world.y - frame.sea);
        if steep > 0.0 {
            wall = crag(at, stone);
        }
    }
    let top = on_slope(first, at, walked, stone, wall, steep);
    if alone {
        return top;
    }
    let other = on_slope(second, at, walked, stone, wall, steep);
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

// Where people walk every day nothing grows. It is the same earth that shows wherever the grass wore away, but walls keep
// the sun off it, so that it is darker and damp.
fn trodden(at: Place, natural: Covering) -> Covering {
    let near = lots_at(at.world.xz);
    let share = packed_between(at.world.xz, near.room, near.urban) * (1.0 - 0.7 * near.lawn);
    if share <= 0.0 {
        return natural;
    }
    var earth = worn_earth(at);
    earth.colour *= mix(vec3f(0.56, 0.64, 0.72), vec3f(0.84, 0.88, 0.92), patches(at.world.xz / 2.7 + 11.0));
    // Its edge follows whatever sticks out of the ground.
    return blended(natural, earth, smoothstep(0.0, 1.0, share + 0.7 * share * (1.0 - share) * (earth.height - natural.height)));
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
    // Small waves within every gust that runs across the field.
    let waves = 0.5 * patches((p - frame.gone.xy) / 13.0) + 0.5 * gust(p - frame.gone.xy);
    var green = rice_colour(ripe) * (0.80 + 0.40 * broad) * (0.88 + 0.24 * plot.tone);
    green *= 0.92 + 0.16 * waves * grown;
    if sky_engine() {
        // Low sun lights the tops of the rows, leaving their roots dark.
        let row_light = (line - half_row) * (1.0 - blur);
        let wind = (waves - 0.5) * grown;
        green *= 1.0 + 0.53 * row_light + 0.32 * wind;
        green *= mix(vec3f(0.88, 1.0, 0.82), vec3f(1.12, 1.0, 0.86), smoothstep(0.35, 0.92, ripe));
        it.colour *= 1.0 - planted * 0.32 * line;
        let tilt = right_of(plot.rows) * (0.16 * wind + 0.20 * row_light) * grown;
        it.bump += vec3f(tilt.x, 0.0, tilt.y);
    }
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

// A fixed footprint and viewing distance keep adjacent Unity tiles continuous.
// The camera pass and the bake share every material, road and field decision.
@vertex
fn tile_vertex(@builtin(vertex_index) index: u32, tile: Patch) -> Varyings {
    let uv = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    let p = tile.origin + uv * tile.quad;
    return Varyings(vec4f(uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0),
                    vec3f(p.x, 0.0, p.y), 0u);
}

@fragment
fn tile_height(in: Varyings) -> @location(0) f32 {
    let p = in.world.xz;
    let natural = height_at(p, frame.spacing);
    return terraced(p, natural, frame.spacing, false).y - natural;
}

@fragment
fn tile_colour(in: Varyings) -> @location(0) vec4f {
    var land = in;
    land.world.y = height_at(in.world.xz, frame.spacing);
    return ground_surface(land, dpdx(land.world), dpdy(land.world), true);
}

// For what water mirrors: the colour of the land from above, and how high it
// reaches with its trees and houses.
@fragment
fn land_above(in: Varyings) -> @location(0) vec4f {
    var land = in;
    land.world.y = height_at(in.world.xz, frame.spacing);
    var colour = ground_surface(land, dpdx(land.world), dpdy(land.world), true).rgb;
    let cover = textureSampleLevel(cover_map, plant_sampler, in.world.xz / (2.0 * frame.half_size) + 0.5, 0.0).r;
    let slow = patches(in.world.xz / 61.0) * 0.5 + patches(in.world.xz / 17.0) * 0.5;
    // Half of a crown is in its own shade.
    // From the side, trees hide the ground between them.
    let hidden = 1.0 - pow(1.0 - cover, 3.0);
    colour = mix(colour, mix(vec3f(0.015, 0.028, 0.007), vec3f(0.031, 0.050, 0.012), slow), hidden);
    let lots = lots_at(in.world.xz);
    let built = (1.0 - smoothstep(-2.0, 0.5, lots.room)) * (1.0 - lots.lawn);
    colour = mix(colour, vec3f(0.24, 0.13, 0.085), 0.6 * built);
    let top = max(10.0 * hidden, built * (4.5 + 7.0 * lots.urban));
    return vec4f(colour, land.world.y + top);
}

@fragment
fn shade(in: Varyings) -> @location(0) vec4f {
    return ground_surface(in, dpdx(in.world), dpdy(in.world), false);
}

// How steep it is in both directions, and from their alpha how much of the sky it sees.
fn measured_at(p: vec2f, dx: vec3f, dy: vec3f) -> vec4f {
    let wide = 2.0 * frame.half_size + frame.spacing;
    let uv = (p + frame.half_size + 0.5 * frame.spacing) / wide;
    return textureSampleGrad(surface, surface_sampler, uv, dx.xz / wide, dy.xz / wide);
}

// The floor of the sea and of deep lakes: the average colour of what lies there.
fn deep_ground(in: Varyings, dx: vec3f, dy: vec3f) -> vec4f {
    let p = in.world.xz;
    let measured = measured_at(p, dx, dy);
    let normal = normalize(vec3f(-measured.x, 1.0, -measured.y));
    let away = length(in.world - frame.eye);
    let all = shares(Place(in.world, dx, dy, normal, away, 0.0));
    var colour = vec3f(0.0);
    for (var i = 0u; i < NATURAL; i++) {
        colour += all[i] * materials[i].colour;
    }
    let slow = patches(p / 210.0 + 5.1) * 0.6 + patches(p / 61.0) * 0.4;
    // As ground_surface has it for what the sea keeps wet, and for its grain.
    colour *= (0.82 + 0.36 * slow) * (0.80 + 0.40 * patches(p / 1.3)) * 0.55;
    // Lakes stand higher than the sea, but here all water is a few metres deep.
    let lit = sun_under_water(in.world, max(frame.sea - in.world.y, 4.0), in.position.xy)
        * max(dot(normal, frame.sun), 0.0);
    let seen = colour / PI * (light.sun * lit + surroundings(normal, measured.w * 0.85));
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    return vec4f(with_brush(through_air(seen, screen, away) * light.exposure, p, abs(dx.xz) + abs(dy.xz)), 1.0);
}

// Standing water collects in shallow depressions at the foot of the road
// crown. Sample in road coordinates so the pools follow bends and stay put
// as the waterline recedes. Bridges and tunnels are excluded by roads_at.
fn gutter_pool(road: RoadPlace, at: Place, pixel: f32) -> f32 {
    let kind = road.flags & 3u;
    let inside = -road.edge;
    let grade = abs(road.grade);
    if inside < 0.0 || inside > 1.25 || grade >= 0.035 || at.away > 95.0
        || kind == LANE || (road.flags & BLOCKS) != 0u {
        return 0.0;
    }
    let mark = road_marks[road.marks + u32(max(road.along, 0.0))];
    if (mark & (JUNCTION | ZEBRA | STOP | STOP_BACK)) != 0u {
        return 0.0;
    }
    // Wider carriageways shed more water towards their kerbs. Unkerbed
    // shoulders drain into the soil and steep sections drain downhill.
    let large = max(f32(kind == MAIN || kind == HIGHWAY), smoothstep(3.8, 6.5, road.half));
    let drains = 0.24 * smoothstep(0.006, 0.035, grade)
        + 0.13 * f32(pavement_of(road.flags) == UNPAVED);
    let side = f32(road.way) * 2.0 + step(0.0, road.across);
    let hollow = patches(vec2f(road.along / 4.6, side) + vec2f(9.3, 31.0));
    let depth = hollow + 0.13 * road.wear + 0.18 * large - drains
        - mix(1.03, 0.85, frame.weather.z);
    if depth < -0.12 {
        return 0.0;
    }
    let p = vec2f(road.along, inside);
    let rim = 0.18 * (patches(p / vec2f(0.94, 0.38) + side) - 0.5)
        + 0.07 * (patches(at.world.xz * 6.2) - 0.5);
    let bank = (inside - 0.19) / mix(0.48, 0.86, large);
    let level = depth + rim - 0.52 * bank * bank;
    let blur = 0.012 + min(pixel * 0.45, 0.09);
    return smoothstep(-blur, blur, level) * smoothstep(0.0, 0.065, inside)
        * smoothstep(0.12, 0.58, frame.weather.z) * (1.0 - smoothstep(55.0, 95.0, at.away));
}

// A drop sends a short pair of rings across the otherwise level surface.
fn rain_rings(p: vec2f) -> vec3f {
    let grid = p * 2.2;
    let seed = dice(vec2i(floor(grid)), 901u);
    let age = fract(frame.time * (1.4 + seed.z) + seed.w);
    let offset = fract(grid) - (0.34 + 0.32 * seed.xy);
    let r = length(offset);
    let wave = r - 0.32 * age;
    let slope = sin(92.0 * wave) * exp(-480.0 * wave * wave) * (1.0 - age);
    let tilt = offset / max(r, 0.002) * slope * 0.062;
    return vec3f(tilt.x, 0.0, tilt.y);
}

// The same near the mouths of tunnels, where the ground has holes. Only patches
// there are drawn so, because a shader that may discard keeps the GPU from
// hiding what lies behind the ground before shading it.
@fragment
fn shade_holed(in: Varyings) -> @location(0) vec4f {
    let colour = ground_surface(in, dpdx(in.world), dpdy(in.world), false);
    if in_tunnel(in.world) {
        discard;
    }
    return colour;
}

// `dx` and `dy` lead from this pixel to the ones beside it.
fn ground_surface(in: Varyings, dx: vec3f, dy: vec3f, bake: bool) -> vec4f {
    let measured = measured_at(in.world.xz, dx, dy);
    let footprint = abs(dx.xz) + abs(dy.xz);
    let away = select(length(in.world - frame.eye), 110.0, bake);
    let view = (frame.eye - in.world) / away;

    var normal = normalize(vec3f(-measured.x, 1.0, -measured.y));
    var open = measured.w;
    var colour = vec3f(0.0);
    var roughness = 0.95;
    var bump = vec3f(0.0);
    var shade_of_trees = 0.0;
    var pool = 0.0;
    var sheen = 1.0;
    var water = 0.0;
    if in.wall == 1u {
        normal = normalize(cross(dy, dx));
        open = 0.8;
        let bands = patches(vec2f(in.world.y / 6.0, 0.5)) * 0.6 + patches(vec2f(in.world.y / 1.7, 9.5)) * 0.4;
        colour = mix(vec3f(0.080, 0.066, 0.052), vec3f(0.135, 0.112, 0.088), bands);
    } else {
        let on_map = in.world.xz / (2.0 * frame.half_size) + 0.5;
        let cover = textureSampleLevel(cover_map, plant_sampler, on_map, 0.0).r;
        // Where a river or a road is cut into the ground, it does not lean the way the
        // map of its slopes says.
        if !bake && away < 160.0 {
            var cut = normalize(cross(dy, dx));
            cut *= sign(cut.y + 1e-6);
            // On a wall of rock two of its folds can meet between a pixel and the next, which then
            // seem to lean any way at all, and draw thin lines on it.
            let differs = smoothstep(0.92, 0.80, dot(normal, cut)) * smoothstep(160.0, 110.0, away)
                * smoothstep(0.62, 0.80, normal.y);
            normal = normalize(mix(normal, cut, differs));
        }
        let here = Place(in.world, dx, dy, normal, away, cover);
        var road = RoadPlace(1e3, 1e3, 0.0, 0.0, 0.0, vec2f(1.0, 0.0), 0.0, 0.0, 0u, NO_WAY, 0u, 0.0, 0.0);
        if ROADS {
            road = roads_at(in.world.xz, BRIDGE | RIVER | TUNNEL);
        }
        // Seen from afar a road is narrower than a pixel, and only covers a part of it.
        let right = right_of(road.ahead);
        let pixel = abs(dot(dx.xz, right)) + abs(dot(dy.xz, right));
        var paved = 0.0;
        if ROADS && road.edge < 3.5 {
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
            if FIELDS && textureDimensions(field_map).x > 1u && field_shares(in.world.xz).g > 0.05 {
                plot = field_at(in.world.xz);
                field = farmed(plot);
            }
            if FIELDS && field {
                // The bank of a terrace can be steep, and shows what lies on slopes.
                var face = normalize(cross(dy, dx));
                face *= sign(face.y + 1e-6);
                let laid = paddy(Place(in.world, dx, dy, face, away, cover), plot);
                it = trodden(here, laid.it);
                water = laid.water;
                normal = normalize(mix(face, vec3f(0.0, 1.0, 0.0), laid.level));
            } else {
                it = trodden(here, grown(here, road.edge));
            }
            if ROADS && road.edge < 3.5 {
                let beside = roadside(here, road, pavement_back(lots_at(in.world.xz)));
                let t = beside.share * smoothstep(3.0, 1.0, pixel);
                it = blended(it, beside.it, smoothstep(0.0, 1.0, t + 0.5 * t * (1.0 - t) * (beside.it.height - it.height)));
            }
        }
        if ROADS && paved > 0.001 && (road.flags & PATH) != 0u {
            // It lies on the ground as it is.
            it = blended(it, path_surface(here, road), paved);
            water *= 1.0 - paved;
        } else if ROADS && paved > 0.001 {
            it = blended(it, road_surface(here, road), paved);
            if sky_engine() {
                sheen = 1.0 - 0.78 * paved * smoothstep(0.22, 0.68, it.roughness);
            }
            water *= 1.0 - paved;
            // The road is flatter than the samples of the ground around it.
            let side = sign(road.across) * 0.02 * min(abs(road.across) * 2.0, 1.0);
            let rise = road.ahead * road.grade - right * side;
            let level = normalize(vec3f(-rise.x, 1.0, -rise.y));
            normal = normalize(mix(normal, level, paved * smoothstep(0.0, -0.6, road.edge)));
            if frame.weather.z > 0.12 && !bake {
                pool = paved * gutter_pool(road, here, pixel);
                if pool > 0.0 {
                    normal = normalize(mix(normal, vec3f(0.0, 1.0, 0.0), pool));
                    it.colour *= 1.0 - 0.53 * pool;
                    it.roughness = mix(it.roughness, 0.065, pool);
                    it.bump *= 1.0 - pool;
                    if frame.weather.y > 0.0 && away < 20.0 {
                        it.bump += rain_rings(in.world.xz) * pool * frame.weather.y
                            * (1.0 - smoothstep(7.0, 20.0, away));
                    }
                    sheen = mix(sheen, 1.0, pool);
                }
            }
        }
        // Rain turns soil, grass and paths darker. A paved road sees to that itself.
        let film = water_of_rain(in.world, normal).x * (1.0 - paved * f32((road.flags & PATH) == 0u));
        it.colour *= 1.0 - 0.34 * film;
        it.roughness = mix(it.roughness, min(it.roughness, 0.56), film);
        // Near a waterfall the rock is wet and dark, with moss on it.
        let spray = spray_at(in.world);
        if spray > 0.0 {
            let moss = materials[MOSSY].colour * (0.6 + 0.8 * patches(in.world.xz / 1.7));
            it.colour = mix(it.colour, moss, 0.35 * spray * smoothstep(0.3, 0.7, normal.y + 0.3));
            it.colour *= 1.0 - 0.5 * spray;
            it.roughness = mix(it.roughness, 0.58, spray);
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
        // Below the water it has no gloss: that lies on the surface.
        sheen *= 1.0 - smoothstep(0.0, 0.3, frame.sea - in.world.y);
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
    if bake {
        // Keep a little sky colour in the flooded plots. Unity supplies lighting.
        return vec4f(mix(colour, vec3f(0.13, 0.18, 0.20), 0.42 * water), 1.0);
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
        let under = frame.sea - in.world.y;
        if under > 0.3 {
            lit = sun_under_water(in.world, under, in.position.xy);
        } else {
            // A wall of rock is a few long triangles, and these normals are smoother than that. So
            // it is asked a little in front of it, or its own folds would draw lines on it.
            let folds = 0.4 * smoothstep(0.80, 0.45, normal.y);
            lit = sun_reaches(in.world + folds * normal, normal);
        }
        // The shadow maps of what is far away hold no trees.
        lit *= 1.0 - 0.8 * shade_of_trees * without_trees(in.world);
        lit *= sun_between_blades;
    }
    open *= 1.0 - 0.5 * shade_of_trees;
    // Rock and ash are full of holes. Towards a low sun they stay as dark as they
    // are, where smoother ground turns pale.
    sheen *= 1.0 - 0.85 * smoothstep(0.96, 0.995, roughness);
    var seen = reflected(in.world, colour, roughness, detailed, view, open, lit, sheen);
    if FIELDS && water > 0.0 {
        // The sky, and the sun in ripples that the wind makes.
        let ripple = (vec2f(
            patches((in.world.xz - 0.05 * frame.gone.xy) * 1.7),
            patches((in.world.xz - 0.03 * frame.gone.xy) * 1.7 + 19.0),
        ) - 0.5) * 0.05;
        let surface = normalize(vec3f(ripple.x, 1.0, ripple.y));
        var back = reflect(-view, surface);
        back.y = max(back.y, 0.02);
        let sky = reflected_sky(normalize(back), in.world);
        // Mud makes it a dull mirror. Around the sun it would blind otherwise.
        let mirrored = 0.03 + 0.62 * pow(1.0 - max(dot(surface, view), 0.0), 4.0);
        let usual = skylight(vec3f(0.0, 1.0, 0.0)) * 0.9;
        let seen_sky = min(sky, usual * select(1.0, 1.7, sky_engine()));
        let glint = min(pow(max(dot(normalize(back), frame.sun), 0.0), 700.0) * 16.0, 16.0) * lit;
        seen = mix(seen, seen * 0.8 * (1.0 - mirrored) + seen_sky * mirrored + light.sun * glint * 0.02, water);
    }
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    let finished = through_air(seen, screen, away) * light.exposure;
    let shine = max(max(water, pool) * 0.66, wet_reflection(roughness, normal, view));
    return vec4f(with_brush(finished, in.world.xz, footprint), has_gloss(shine));
}
