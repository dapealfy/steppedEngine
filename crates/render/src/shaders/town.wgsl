// Buildings, and the poles and cables between them. Every corner knows what it
// is made of: see mesh.rs of studio-town.

@group(1) @binding(13) var town_colours: texture_2d_array<f32>;
@group(1) @binding(14) var town_normals: texture_2d_array<f32>;
// For every look: the layer of its picture, how many metres that covers, its
// roughness, and how strong its relief is. A layer below 0 stands for none.
@group(1) @binding(16) var<uniform> skins: array<vec4f, 32>;

// These numbers match `look` in mesh.rs.
const PLASTERED = 0u;
const PARAS = 1u;
const BRICKS = 2u;
const CARVED = 3u;
const CARVED_PANEL = 4u;
const ROOF_TILES = 5u;
const FINE_TILES = 6u;
const THATCH = 7u;
const TIMBER = 8u;
const PAINT = 9u;
const IRON = 10u;
const SHUTTER = 11u;
const RUBBLE = 12u;
const ASHLAR = 13u;
const FLOOR_TILES = 14u;
const BAMBOO = 15u;
const PAVERS = 16u;
const JOINERY = 17u;
const SIGN = 18u;
const SHELVES = 19u;
const CLOTH = 20u;
const POOL = 21u;
const LAWN = 22u;
const EARTH = 23u;
const CEMENT = 24u;
const LAMP = 25u;
const LEAF = 26u;
const INSIDE = 27u;
const COPPER = 28u;
const SIGNAL = 29u;
const NEON = 30u;
const GLAZED = 31u;
// The third extra number of a tube that is a flame instead, and that of paint on the
// kitchen door of Merak, which turns around its hinge.
const FLAME = 2u;
const SWINGS = 1u;

// Traffic lights: how long yellow lasts, and how long everybody waits after it, in
// seconds. They match signals.rs of studio-core.
const SIGNAL_YELLOW = 3.0;
const SIGNAL_PAUSE = 2.0;

const SIGNS_LAYER = 16u;

struct TownCorner {
    @location(0) position: vec3f,
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) tint: vec4f,
    @location(4) look: vec4u,
}

struct TownVaryings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // How much of the sky it sees comes last.
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) @interpolate(flat) tint: vec4f,
    @location(4) @interpolate(flat) look: vec4u,
}

// A tongue of fire, which knows how far up in it a corner is, and its own number. It sways
// and leaps, and there is none by day.
fn flickering(corner: TownCorner) -> vec3f {
    let up = corner.uv.x;
    let own = corner.uv.y;
    let tall = f32(corner.look.y) * 0.01;
    let burns = dusk_now();
    let t = frame.time;
    let sway = vec2f(
        sin(t * 5.3 + own * 3.7 - up * 3.6) + 0.6 * sin(t * 11.7 + own * 1.9 - up * 5.0),
        sin(t * 4.7 + own * 5.1 - up * 3.1) + 0.6 * sin(t * 10.3 + own * 2.7 - up * 5.4),
    ) * (0.16 * tall * up * up);
    let leap = 0.72 + 0.22 * sin(t * 6.1 + own * 2.3) + 0.16 * sin(t * 13.9 + own * 4.9);
    return corner.position + vec3f(sway.x, tall * up * (leap * burns - 1.0), sway.y);
}

// On the plan, as far around as that door has turned.
fn swung(way: vec2f) -> vec2f {
    let turned = frame.hinge.zw;
    return vec2f(way.x * turned.y - way.y * turned.x, way.x * turned.x + way.y * turned.y);
}

fn swings(corner: TownCorner) -> bool {
    return corner.look.x == PAINT && corner.look.w == SWINGS && distance(corner.position.xz, frame.hinge.xy) < 2.0;
}

@vertex
fn town(corner: TownCorner) -> TownVaryings {
    var place = corner.position;
    var normal = corner.normal;
    if corner.look.x == NEON && corner.look.w == FLAME {
        place = flickering(corner);
    } else if swings(corner) {
        let at = frame.hinge.xy + swung(place.xz - frame.hinge.xy);
        let out = swung(normal.xz);
        place = vec3f(at.x, place.y, at.y);
        normal = vec4f(out.x, normal.y, out.y, normal.w);
    }
    var clip = frame.view_projection * vec4f(place, 1.0);
    // The two sides of a mat, a cloth or a sheet lie in the same place. The one that looks
    // away steps back by a hair, so that they never fight for a pixel.
    if dot(normal.xyz, frame.eye - place) < 0.0 {
        clip.z *= 1.0 - 3e-5 - 0.0004 / max(clip.w, 0.05);
    }
    return TownVaryings(
        clip,
        place,
        normal,
        corner.uv,
        corner.tint,
        corner.look,
    );
}

@vertex
fn town_shadow(corner: TownCorner, @builtin(instance_index) cascade: u32) -> @builtin(position) vec4f {
    var place = corner.position;
    if swings(corner) {
        let at = frame.hinge.xy + swung(place.xz - frame.hinge.xy);
        place = vec3f(at.x, place.y, at.y);
    }
    return frame.cascades[cascade].matrix * vec4f(place, 1.0);
}

// What a surface turns out to be at a place.
struct Finish {
    colour: vec3f,
    roughness: f32,
    // How it leans, along the picture's right and its top.
    lean: vec2f,
    // From 0 for matt to 1 for glass, which mirrors the sky.
    mirror: f32,
    // Light of its own.
    glow: vec3f,
}

// How much of a pixel a band from `from` to `to` covers.
fn band_of(x: f32, low: f32, high: f32, pixel: f32) -> f32 {
    return clamp((min(x + 0.5 * pixel, high) - max(x - 0.5 * pixel, low)) / pixel, 0.0, 1.0);
}

// Windows and doors, drawn from the size of their panes. `at` counts metres from
// the upper left corner.
fn joinery(at: vec2f, look: vec4u, tint: vec3f, world: vec3f, pixel: f32) -> Finish {
    let pane = max(vec2f(f32(look.y), f32(look.z)) * 0.02, vec2f(0.05));
    let kind = look.w;
    let cell = floor(at / pane);
    let f = at - cell * pane;
    let luck = hash(vec2i(floor(world.xz * 0.31)) + vec2i(cell) * 7 + vec2i(i32(floor(world.y * 0.4)) * 13, 0));
    // To the nearest edge of the pane, and which way that is.
    let to_side = min(f.x, pane.x - f.x);
    let to_level = min(f.y, pane.y - f.y);
    let inner = min(to_side, to_level);
    var way = vec2f(sign(0.5 * pane.x - f.x), 0.0);
    if to_level < to_side {
        way = vec2f(0.0, -sign(0.5 * pane.y - f.y));
    }
    let soft = max(pixel, 0.002);
    if kind == 1u {
        // A leaf of a door with three carved fields, one above the other.
        let rim = 0.09;
        let rows = array<vec2f, 3>(vec2f(0.05, 0.40), vec2f(0.44, 0.60), vec2f(0.64, 0.95));
        var colour = tint * (0.85 + 0.3 * patches(vec2f(at.x * 22.0, at.y * 1.6)));
        var lean = vec2f(0.0);
        let seam = 1.0 - smoothstep(0.004, 0.004 + soft, f.x);
        colour *= 1.0 - 0.75 * seam;
        for (var i = 0; i < 3; i++) {
            var row = rows[0];
            if i == 1 { row = rows[1]; } else if i == 2 { row = rows[2]; }
            let q = vec2f(min(f.x, pane.x - f.x) - rim, min(f.y - row.x * pane.y, row.y * pane.y - f.y));
            let depth = min(q.x, q.y);
            if depth > 0.0 {
                let bevel = 1.0 - smoothstep(0.012, 0.030, depth);
                var toward = vec2f(sign(f.x - 0.5 * pane.x), 0.0);
                if q.y < q.x {
                    toward = vec2f(0.0, -sign(f.y - 0.5 * (row.x + row.y) * pane.y));
                }
                lean += toward * bevel * 0.7 * (1.0 - smoothstep(0.01, 0.04, pixel));
                colour *= 1.0 - 0.45 * bevel;
                // Ornaments in the middle of each field, a little brighter.
                let o = patches(at * 26.0) * 0.6 + patches(at * 53.0) * 0.4;
                let field = smoothstep(0.03, 0.05, depth);
                colour = mix(colour, tint * (0.7 + 1.1 * o), 0.6 * field);
            }
        }
        // A knob of brass.
        let knob = length(f - vec2f(pane.x - 0.05, 0.52 * pane.y));
        colour = mix(vec3f(0.42, 0.28, 0.08), colour, smoothstep(0.018, 0.018 + soft, knob));
        return Finish(colour, 0.55, lean, 0.0, vec3f(0.0));
    }
    if kind == 2u {
        // Louvres in a frame.
        let rim = 0.055;
        let slat = fract(at.y / 0.052);
        let shut = smoothstep(rim - soft, rim + soft, inner);
        let slats = tint * mix(1.0, 0.25, smoothstep(0.62, 0.95, slat));
        let flatter = smoothstep(0.03, 0.08, pixel);
        let colour = mix(tint * 0.95, mix(slats, tint * 0.72, flatter), shut);
        return Finish(colour, 0.6, vec2f(0.0, 0.5 * shut * (1.0 - flatter)), 0.0, vec3f(0.0));
    }
    // Glass, with whatever is behind it: a dark room, or a curtain.
    let rim = select(0.045, 0.06, kind == 3u);
    let glass = smoothstep(rim - soft, rim + soft, inner);
    var room = vec3f(0.012, 0.012, 0.011);
    let drawn = hash(vec2i(floor(world.xz * 0.31)) + vec2i(91, 17));
    if drawn < 0.55 {
        let folds = 0.75 + 0.25 * sin(at.x * 48.0 + 4.0 * patches(at * 3.0));
        let cloth = mix(vec3f(0.42, 0.38, 0.30), vec3f(0.30, 0.24, 0.16), luck);
        // Some are pulled to the side, some hang half way down.
        let share = fract(drawn * 13.7);
        let covered = select(
            step(at.y, pane.y * (0.35 + 0.65 * share)),
            step(abs(f.x / pane.x - 0.5), 0.5) * step(0.5 - 0.42 * share, abs(f.x / pane.x - 0.5)),
            share > 0.5,
        );
        room = mix(room, cloth * folds * 0.32, covered);
    }
    if sky_engine() {
        // The frame cuts the light that reaches the edges of the recess.
        let reveal = smoothstep(rim - soft, rim + 0.095 + soft, inner);
        room *= mix(0.38, 1.0, reveal);
    }
    // Bulbs in most rooms, and white tubes in others. Late at night most people sleep.
    let late = evening();
    let bulb = mix(vec3f(1.0, 0.66, 0.33), vec3f(0.80, 0.92, 0.94), step(0.74, fract(luck * 19.7)));
    // It hangs from the ceiling, and lights up the curtains.
    let shed = (1.2 - 0.65 * smoothstep(0.0, pane.y, f.y)) * (0.75 + 1.6 * dot(room, vec3f(1.0)));
    var glow = mix(vec3f(1.0, 0.62, 0.28), bulb * shed, late);
    glow *= dusk_now() * step(0.45 + 0.42 * frame.lamps.z, luck) * 0.9;
    let bevel = (1.0 - glass) * smoothstep(rim * 0.3, rim, inner) * (1.0 - smoothstep(0.01, 0.03, pixel));
    return Finish(
        mix(tint, room, glass),
        mix(0.5, 0.08, glass),
        way * bevel * 0.5,
        glass,
        glow * glass,
    );
}

fn cloth_of(at: vec2f, look: vec4u, tint: vec3f, pixel: f32) -> Finish {
    var colour = tint;
    if look.y == 1u {
        // Black, white and the grey between them: the cloth that wards off evil.
        let cell = floor(at / 0.075);
        let odd = abs(cell - 2.0 * floor(cell * 0.5));
        let sum = odd.x + odd.y;
        let squares = select(select(0.55, 0.16, sum > 0.5), 0.02, sum > 1.5);
        colour = vec3f(mix(squares, 0.22, smoothstep(0.03, 0.09, pixel)));
    } else if look.y == 2u {
        let white = band_of(fract(at.x / 0.5) * 0.5, 0.0, 0.25, max(pixel, 0.004));
        colour = mix(tint, vec3f(0.62, 0.60, 0.55), white);
    } else if look.y == 3u {
        // Staggered indigo print, in cloth coordinates so the pattern
        // moves with the shoulders and sleeves.
        var repeat = at / 0.13;
        repeat.x += 0.5 * floor(repeat.y);
        let phase = patches(floor(repeat) * 1.71);
        let q = fract(repeat) - 0.5;
        let angle = atan2(q.y, q.x + 0.00001) + phase * 5.0;
        let radius = length(q);
        let petals = 0.21 + 0.115 * cos(5.0 * angle + radius * 4.0);
        let width = max(0.01, pixel / 0.13);
        let outline = 1.0 - smoothstep(0.012, 0.012 + width, abs(radius - petals));
        let dye = 1.0 - smoothstep(petals - width, petals + width, radius);
        let centre = 1.0 - smoothstep(0.04, 0.04 + width, radius);
        let ink = mix(0.28 * dye + 0.51 * outline + centre, 0.10, smoothstep(0.008, 0.045, pixel));
        colour = mix(tint, vec3f(0.59, 0.51, 0.36), ink * (0.38 + phase * 0.57));
    }
    let folds = patches(vec2f(at.x * 6.0, at.y * 0.8)) - 0.5;
    return Finish(colour * (1.0 + 0.25 * folds), 0.9, vec2f(folds * 0.3, 0.0), 0.0, vec3f(0.0));
}

// Rain and time: streaks below edges, dirt near the ground, moss where it stays wet.
fn weathered(base: vec3f, world: vec3f, normal: vec3f, open: f32, age: f32, height: f32, look: u32) -> vec3f {
    let along = dot(world.xz, vec2f(0.78, 0.63));
    let broad = patches(vec2f(along, world.y * 0.9) / 2.6 + 3.7) * 0.6 + patches(vec2f(along, world.y) / 0.71 + 9.1) * 0.4;
    let wall = 1.0 - smoothstep(0.25, 0.6, abs(normal.y));
    let streaks = patches(vec2f(along * 2.9, world.y * 0.24) + 5.3) * 0.65 + patches(vec2f(along * 8.3, world.y * 0.5) + 1.9) * 0.35;
    let dirt = 1.0 - smoothstep(0.55, 0.9, open);
    var colour = base * (0.86 + 0.28 * broad);
    let soot = age * (wall * smoothstep(0.45, 0.85, streaks + 0.25 * broad) * 0.62 + 0.35 * dirt * wall + (1.0 - wall) * 0.35 * broad);
    colour = mix(colour, colour * vec3f(0.30, 0.29, 0.26), clamp(soot, 0.0, 0.85));
    // Stone, brick and tiles grow green and black. Plaster only near the ground.
    let porous = f32(look == PARAS || look == BRICKS || look == CARVED || look == RUBBLE || look == CARVED_PANEL);
    let roof = f32(look == ROOF_TILES || look == FINE_TILES);
    let damp = porous * (0.35 + 0.65 * max(normal.y, dirt)) + roof * 0.5 + (1.0 - porous) * (1.0 - roof) * 0.4 * dirt * wall;
    let moss = damp * age * smoothstep(0.52, 0.80, broad + 0.35 * (1.0 - height) - 0.1);
    return mix(colour, vec3f(0.040, 0.046, 0.022) * (0.7 + 0.6 * streaks), clamp(moss, 0.0, 0.8));
}

// Rooms behind glass. Nothing is built inside a building, yet its glass shows a
// room: the eye's ray goes through the pane into a box as deep as the room, and
// what it meets there (the floor, the ceiling, the back wall, a column, a row of
// seats) is what the pane shows. It moves the way a real room would as one walks
// or drives past.

// These numbers match `joinery` in mesh.rs.
const HALL = 4u;
const CHECK_IN = 5u;

const WARM = vec3f(1.0, 0.86, 0.66);

// A pane of such glass, and how one looks through it.
struct Pane {
    // Metres along the wall, and up from the foot of the building.
    at: vec2f,
    // The eye's ray, and the way to the sun: along the wall, up, and into the room.
    ray: vec3f,
    sun: vec3f,
    // The place on the glass, which way `at` runs along it, and out of the wall.
    world: vec3f,
    across: vec3f,
    normal: vec3f,
    // Metres per pixel on the glass, and how far it is from the eye.
    pixel: f32,
    away: f32,
}

// The storey of the room behind a pane.
struct Storey {
    kind: u32,
    // Counted from 0 at the foot of the building.
    level: f32,
    // How high its floor is above the foot, and its ceiling above its floor.
    foot: f32,
    high: f32,
    deep: f32,
    // How high a storey is, how far apart the mullions are, and how high a pane.
    storey: f32,
    mullions: f32,
    transoms: f32,
}

// What the eye meets in the room: how far along the ray, its colour, light of
// its own, which way it faces, how much it mirrors, and how far it is from the
// nearest inside corner.
struct Meet {
    t: f32,
    colour: vec3f,
    glow: vec3f,
    normal: vec3f,
    gloss: f32,
    corner: f32,
}

// The same direction, without parts so small that dividing by them overflows.
fn steady(d: vec3f) -> vec3f {
    let least = select(vec3f(1e-5), vec3f(-1e-5), d < vec3f(0.0));
    return select(d, least, abs(d) < vec3f(1e-5));
}

// How much of a pixel `fw` metres wide lies on lines `width` wide and `period` apart.
fn on_lines(x: f32, period: f32, width: f32, wide: f32) -> f32 {
    let fw = max(wide, 1e-4);
    let d = abs(fract(x / period + 0.5) - 0.5) * period;
    let sharp = 1.0 - smoothstep(0.5 * (width - fw), 0.5 * (width + fw), d);
    return mix(sharp, width / period, smoothstep(0.25 * period, 0.7 * period, fw));
}

// How much of a pixel lies in a rectangle.
fn in_box(p: vec2f, low: vec2f, high: vec2f, fw: f32) -> f32 {
    let f = max(fw, 1e-4);
    return band_of(p.x, low.x, high.x, f) * band_of(p.y, low.y, high.y, f);
}

// A round spot, or what it adds up to where it is smaller than a pixel.
fn spot(r: f32, radius: f32, wide: f32, share: f32) -> f32 {
    let fw = max(wide, 1e-4);
    let sharp = 1.0 - smoothstep(radius - 0.5 * fw, radius + 0.5 * fw, r);
    return mix(sharp, share, smoothstep(radius, 4.0 * radius, fw));
}

// Letters too small to read, made of the strokes of a display. `at` and `fw`
// are in letters; some places are left empty, as between words.
fn lettering(at: vec2f, fw: f32, seed: i32) -> f32 {
    let cell = floor(at);
    let f = at - cell;
    let luck = hash(vec2i(cell) + vec2i(seed * 7, seed));
    if luck < 0.17 {
        return 0.0;
    }
    if fw > 0.5 {
        return 0.28;
    }
    let bits = u32(luck * 8191.0) | 1u;
    let s = max(fw, 0.03);
    var ink = 0.0;
    for (var i = 0u; i < 7u; i++) {
        if ((bits >> i) & 1u) == 0u {
            continue;
        }
        var low = vec2f(0.18, 0.12);
        var high = vec2f(0.78, 0.24);
        if i == 1u {
            low.y = 0.45;
            high.y = 0.57;
        } else if i == 2u {
            low.y = 0.78;
            high.y = 0.9;
        } else if i >= 3u {
            let right = f32((i - 3u) & 1u);
            let upper = f32((i - 3u) >> 1u);
            low = vec2f(0.18 + 0.48 * right, 0.12 + 0.39 * upper);
            high = low + vec2f(0.12, 0.39);
        }
        ink = max(ink, band_of(f.x, low.x, high.x, s) * band_of(f.y, low.y, high.y, s));
    }
    return ink;
}

// Capital letters, each of five by six points: the rows from the top, and in each the left
// point in the highest bit.
fn points_of(letter: u32) -> u32 {
    var capitals = array<u32, 27>(
        0x0u, 0x1d18fe31u, 0x3d1f463eu, 0x1d18422eu, 0x3d18c63eu, 0x3f0f421fu, 0x3f0f4210u, 0x1d185e2eu, 0x231fc631u,
        0x1c42108eu, 0xe210a4cu, 0x233f7251u, 0x2108421fu, 0x23bfd631u, 0x239ede71u, 0x1d18c62eu, 0x3d18fa10u, 0x1d18d66fu,
        0x3d18fad3u, 0x1f0f3c3eu, 0x3e421084u, 0x2318c62eu, 0x231da9c4u, 0x231aff71u, 0x23b73b71u, 0x23b71084u, 0x3e33331fu,
    );
    return capitals[min(letter, 26u)];
}

// A word of up to twelve of them, five bits each, the first one in the lowest. `at` and `fw`
// are in letters, seen from the lower left corner of the first one.
fn written(at: vec2f, fw: f32, word: vec2u) -> f32 {
    let index = i32(floor(at.x));
    if index < 0 || index > 11 || at.y < 0.0 || at.y > 1.0 {
        return 0.0;
    }
    let half = select(word.x, word.y, index > 5);
    let letter = (half >> u32((index % 6) * 5)) & 31u;
    if letter == 0u {
        return 0.0;
    }
    if fw > 0.5 {
        return 0.36;
    }
    // Between four points the ink fades, which makes round corners of steps.
    let points = points_of(letter);
    let p = vec2f((fract(at.x) - 0.08) / 0.84 * 5.0, (0.97 - at.y) / 0.94 * 6.0) - 0.5;
    let corner = vec2i(floor(p));
    let f = p - vec2f(corner);
    var ink = 0.0;
    for (var i = 0; i < 4; i++) {
        let it = corner + vec2i(i & 1, i / 2);
        if any(it < vec2i(0)) || any(it > vec2i(4, 5)) {
            continue;
        }
        let share = select(1.0 - f.x, f.x, (i & 1) == 1) * select(1.0 - f.y, f.y, i > 1);
        ink += share * f32((points >> u32(29 - it.y * 5 - it.x)) & 1u);
    }
    let soft = clamp(fw * 3.0, 0.08, 0.5);
    return smoothstep(0.5 - soft, 0.5 + soft, ink);
}

// Where a ray enters a box: how far along, and the outside of the face it enters by.
fn into_box(o: vec3f, d: vec3f, low: vec3f, high: vec3f) -> vec4f {
    let a = (low - o) / d;
    let b = (high - o) / d;
    let near = min(a, b);
    let far = max(a, b);
    let enter = max(max(near.x, near.y), near.z);
    let leave = min(min(far.x, far.y), far.z);
    if enter > leave || enter < 0.0 {
        return vec4f(1e6, 0.0, 0.0, 0.0);
    }
    if enter == near.x {
        return vec4f(enter, -sign(d.x), 0.0, 0.0);
    }
    if enter == near.y {
        return vec4f(enter, 0.0, -sign(d.y), 0.0);
    }
    return vec4f(enter, 0.0, 0.0, -sign(d.z));
}

// Where a ray meets an upright round column.
fn into_column(o: vec3f, d: vec3f, centre: vec2f, radius: f32) -> f32 {
    let p = o.xz - centre;
    let a = dot(d.xz, d.xz);
    let b = dot(p, d.xz);
    let disc = b * b - a * (dot(p, p) - radius * radius);
    if disc < 0.0 || a < 1e-6 {
        return 1e6;
    }
    let t = (-b - sqrt(disc)) / a;
    return select(1e6, t, t > 0.0);
}

// Where a ray meets a ball.
fn into_ball(o: vec3f, d: vec3f, centre: vec3f, radius: f32) -> f32 {
    let p = o - centre;
    let b = dot(p, d);
    let disc = b * b - dot(p, p) + radius * radius;
    if disc < 0.0 {
        return 1e6;
    }
    let t = -b - sqrt(disc);
    return select(1e6, t, t > 0.0);
}

// The lamps of a ceiling: x along the wall, y into the room.
fn lamps_at(c: vec2f, s: Storey, fw: f32) -> vec3f {
    if s.kind == CHECK_IN {
        // Lines of light between the beams.
        return WARM * 2.4 * on_lines(c.y - 2.0, 4.0, 0.2, fw);
    }
    if s.level < 0.5 {
        // Strips along the hall, three metres apart.
        return WARM * 2.6 * on_lines(c.y - 1.5, 3.0, 0.16, fw);
    }
    // Rows of round lights.
    let size = vec2f(2.5, 3.0);
    let r = length(c - (floor(c / size) + 0.5) * size);
    return WARM * 3.4 * spot(r, 0.13, fw, 0.007);
}

fn ceiling_at(c: vec2f, s: Storey, fw: f32) -> Meet {
    var m: Meet;
    m.normal = vec3f(0.0, -1.0, 0.0);
    if s.kind == CHECK_IN {
        // Beams across the room every four metres, and slats along it between them.
        let beam = on_lines(c.y, 4.0, 0.5, fw);
        let slat = on_lines(c.x, 0.2, 0.12, fw);
        m.colour = mix(mix(vec3f(0.03, 0.02, 0.015), vec3f(0.42, 0.27, 0.15), slat), vec3f(0.16, 0.09, 0.05), beam);
    } else if s.level < 0.5 {
        // Panels with a grid between them.
        let grid = max(on_lines(c.x, 0.6, 0.02, fw), on_lines(c.y, 0.6, 0.02, fw));
        m.colour = vec3f(0.62, 0.62, 0.6) * (1.0 - 0.35 * grid);
    } else {
        // Wooden slats running into the room.
        m.colour = mix(vec3f(0.02), vec3f(0.40, 0.25, 0.13), on_lines(c.x, 0.3, 0.2, fw));
    }
    m.glow = lamps_at(c, s, fw);
    return m;
}

fn floor_at(f: vec2f, s: Storey, fw: f32) -> Meet {
    var m: Meet;
    m.normal = vec3f(0.0, 1.0, 0.0);
    m.gloss = 1.0;
    let size = select(1.2, 1.5, s.kind == CHECK_IN);
    let tile = floor(f / size);
    let luck = hash(vec2i(tile) + vec2i(17, i32(s.level) * 31));
    var stone = vec3f(0.56, 0.53, 0.48) * (0.93 + 0.12 * luck);
    if s.kind == CHECK_IN {
        // Bands of dark stone across the hall.
        stone = mix(vec3f(0.58, 0.52, 0.44) * (0.93 + 0.12 * luck), vec3f(0.11, 0.1, 0.09), on_lines(f.y - 3.75, 7.5, 0.6, fw));
    }
    let joints = max(on_lines(f.x, size, 0.01, fw), on_lines(f.y, size, 0.01, fw));
    m.colour = stone * (1.0 - 0.4 * joints);
    if s.kind == HALL && s.level > 0.5 {
        // Carpet where people wait at the gates.
        let carpet = 1.0 - smoothstep(6.9 - 0.5 * fw, 6.9 + 0.5 * fw, f.y);
        let weave = patches(f * 3.0) * 0.5 + patches(f * 11.0) * 0.5;
        m.colour = mix(m.colour, vec3f(0.07, 0.10, 0.13) * (0.85 + 0.3 * weave), carpet);
        m.gloss = 1.0 - carpet;
    }
    return m;
}

// A lit picture of the island: sky, sea and sand, and the sun low over the sea.
fn poster(u: vec2f, seed: f32) -> vec3f {
    let sky = mix(vec3f(0.95, 0.55, 0.3), vec3f(0.25, 0.45, 0.8), smoothstep(0.45, 1.0, u.y));
    var colour = sky;
    colour = mix(colour, vec3f(1.0, 0.9, 0.6), 1.0 - smoothstep(0.07, 0.09, length((u - vec2f(0.3 + 0.4 * seed, 0.58)) * vec2f(1.6, 1.0))));
    colour = select(colour, vec3f(0.04, 0.3, 0.45) * (0.8 + 0.4 * u.y), u.y < 0.45);
    colour = select(colour, vec3f(0.85, 0.74, 0.55), u.y < 0.45 - 0.25 * u.x + 0.1 * seed);
    return colour;
}

fn back_at(w: vec2f, s: Storey, fw: f32) -> Meet {
    var m: Meet;
    m.normal = vec3f(0.0, 0.0, -1.0);
    m.corner = min(w.y, s.high - w.y);
    var brands = array<vec3f, 6>(
        vec3f(0.62, 0.05, 0.04), vec3f(0.03, 0.14, 0.42), vec3f(0.02, 0.32, 0.22),
        vec3f(0.75, 0.38, 0.02), vec3f(0.5, 0.06, 0.3), vec3f(0.6, 0.6, 0.58),
    );
    if s.kind == CHECK_IN {
        // Dark timber, with the lit boards of the airlines behind the counters.
        let bay = floor(w.x / 3.6);
        let u = vec2f(w.x - bay * 3.6, w.y);
        let luck = hash(vec2i(i32(bay), 5));
        let brand = brands[min(u32(luck * 6.0), 5u)];
        // Nirwana, Sagara, Langit, Kirana, Angin, Senja.
        var airlines = array<vec2u, 6>(
            vec2u(0x1c1bc92eu, 0x1u), vec2u(0x3209c33u, 0x0u),
            vec2u(0x2893b82cu, 0x0u), vec2u(0x2e0c92bu, 0x0u),
            vec2u(0xe49dc1u, 0x0u), vec2u(0x1538b3u, 0x0u),
        );
        let board = in_box(u, vec2f(0.25, 1.45), vec2f(3.35, 2.75), fw);
        let logo = spot(length(u - vec2f(0.95, 2.1)), 0.3, fw, 0.1);
        let name = written((u - vec2f(1.45, 1.92)) / vec2f(0.25, 0.36), fw / 0.25, airlines[min(u32(luck * 6.0), 5u)]);
        let face = mix(brand, vec3f(0.95), max(logo, name));
        let streak = 0.8 + 0.4 * patches(w * vec2f(0.6, 9.0));
        m.colour = mix(vec3f(0.17, 0.10, 0.06) * streak, face, board);
        m.glow = face * board * 1.5;
        if w.y > 3.3 {
            // Carved panels, and the board of departures.
            let carved = patches(w * 2.2) * 0.6 + patches(w * 5.1) * 0.4;
            m.colour = vec3f(0.28, 0.17, 0.09) * (0.55 + 0.7 * carved);
            m.glow = vec3f(0.0);
            let x = w.x - floor(w.x / 24.0) * 24.0;
            let screen = in_box(vec2f(x, w.y), vec2f(7.0, 4.3), vec2f(14.6, 6.5), fw);
            if screen > 0.0 {
                // Rows of flights: the number, where to, when, and the gate.
                let line = (vec2f(x, w.y) - vec2f(7.3, 4.42)) / vec2f(0.15, 0.24);
                let row = i32(floor(line.y));
                let col = line.x;
                let words = f32(col < 6.0)
                    + f32(col >= 8.0 && col < 14.0 + 9.0 * hash(vec2i(row, 3)))
                    + f32(col >= 26.0 && col < 31.0)
                    + f32(col >= 34.0 && col < 38.0 + 6.0 * hash(vec2i(row, 8)));
                let yellow = f32(col < 6.0 || col >= 34.0);
                let text = lettering(line, fw / 0.15, 3) * step(fract(line.y), 0.78) * step(0.0, col) * step(col, 48.0) * min(words, 1.0);
                let lit = mix(vec3f(0.01, 0.02, 0.06), mix(vec3f(0.9), vec3f(1.0, 0.75, 0.1), yellow), text);
                m.colour = mix(m.colour, lit, screen);
                m.glow = lit * screen * 1.3;
            }
        }
        return m;
    }
    // Shops, cafés, posters, screens and doors, a different one in every bay.
    let bay = floor(w.x / 10.0);
    let u = vec2f(w.x - bay * 10.0, w.y);
    let luck = hash(vec2i(i32(bay), 11 + i32(s.level) * 7));
    let brand = brands[min(u32(fract(luck * 37.0) * 6.0), 5u)];
    m.colour = vec3f(0.5, 0.48, 0.45);
    if luck < 0.36 {
        // A shop: shelves of goods behind its window, and its name above.
        let front = in_box(u, vec2f(0.6, 0.0), vec2f(9.4, 3.0), fw);
        let shelf = floor(u.y / 0.42);
        let item = floor(u.x / 0.17);
        let which = vec2i(i32(item), i32(shelf) + i32(bay) * 13);
        let tall = 0.13 + 0.2 * hash(which + vec2i(3, 1));
        let goods = mix(vec3f(0.45), brands[min(u32(hash(which) * 6.0), 5u)] * 1.2, 0.55) * (0.75 + 0.5 * hash(which + vec2i(9, 4)));
        let stocked = step(0.22, hash(which + vec2i(1, 7))) * band_of(u.y - shelf * 0.42, 0.03, tall, max(fw, 0.01))
            * band_of(u.x - item * 0.17, 0.015, 0.155, max(fw, 0.01));
        var inside = mix(vec3f(0.62, 0.6, 0.56), goods, mix(stocked, 0.4, smoothstep(0.05, 0.2, fw)));
        inside = mix(inside, vec3f(0.85), on_lines(u.y, 0.42, 0.03, fw));
        inside *= 1.0 - 0.7 * on_lines(u.x, 1.1, 0.05, fw);
        let plate = in_box(u, vec2f(1.2, 3.15), vec2f(8.8, 3.75), fw);
        // Kopi, Batik, Buku, Roti, Perak, Sarung, Oleh oleh, Kain.
        var shops = array<vec2u, 8>(
            vec2u(0x4c1ebu, 0x0u), vec2u(0xb4d022u, 0x0u),
            vec2u(0xaaea2u, 0x0u), vec2u(0x4d1f2u, 0x0u),
            vec2u(0xb0c8b0u, 0x0u), vec2u(0xeeac833u, 0x0u),
            vec2u(0x1e04158fu, 0x20acu), vec2u(0x7242bu, 0x0u),
        );
        let name = written((u - vec2f(1.5, 3.27)) / vec2f(0.29, 0.36), fw / 0.29, shops[u32(luck * 8191.0) % 8u]);
        let board = mix(brand, vec3f(0.95), name);
        m.colour = mix(mix(m.colour, inside, front), board, plate);
        m.glow = inside * front * 0.55 + board * plate * 1.2;
    } else if luck < 0.5 {
        // A café: a counter, a board of what it sells, and warm lamps.
        let wall = vec3f(0.42, 0.27, 0.16) * (0.8 + 0.4 * patches(u * vec2f(0.5, 6.0)));
        m.colour = wall;
        let counter = in_box(u, vec2f(1.0, 0.0), vec2f(9.0, 1.05), fw);
        m.colour = mix(m.colour, vec3f(0.12, 0.07, 0.04), counter);
        let menu = in_box(u, vec2f(2.5, 2.0), vec2f(7.5, 2.85), fw);
        let text = lettering((u - vec2f(2.7, 2.1)) / vec2f(0.1, 0.16), fw / 0.1, i32(bay) + 5) * step(fract((u.y - 2.1) / 0.16), 0.8);
        let board = mix(vec3f(0.03, 0.03, 0.025), vec3f(0.9, 0.88, 0.8), text);
        m.colour = mix(m.colour, board, menu);
        let lamp = spot(length(vec2f(fract(u.x / 2.0) * 2.0 - 1.0, u.y - 3.3) * vec2f(1.0, 1.6)), 0.16, fw, 0.03);
        m.glow = WARM * 0.35 * wall * (1.0 - counter) * (1.0 - menu) + board * menu * 0.9 + WARM * 2.5 * lamp;
    } else if luck < 0.64 {
        // A lit poster.
        let border = in_box(u, vec2f(1.8, 0.7), vec2f(8.2, 3.2), fw);
        let picture = poster((u - vec2f(1.9, 0.8)) / vec2f(6.2, 2.3), fract(luck * 13.0));
        m.colour = mix(m.colour, picture, border);
        m.glow = picture * border * 1.5;
    } else if luck < 0.8 {
        // Screens of flights.
        let x = u.x - 2.2;
        let screen = in_box(vec2f(fract(x / 1.45) * 1.45, u.y), vec2f(0.0, 1.7), vec2f(1.3, 2.45), fw) * step(0.0, x) * step(x, 5.8);
        let text = lettering((vec2f(x, u.y) - vec2f(0.0, 1.75)) / vec2f(0.07, 0.1), fw / 0.07, i32(bay)) * step(fract((u.y - 1.75) / 0.1), 0.85);
        let lit = mix(vec3f(0.01, 0.03, 0.14), vec3f(0.95, 0.95, 0.9), text);
        m.colour = mix(m.colour, lit, screen);
        m.glow = lit * screen * 1.1;
    } else {
        // Timber panels with two doors, and a sign above them.
        m.colour = mix(vec3f(0.5, 0.48, 0.45), vec3f(0.36, 0.23, 0.13) * (0.85 + 0.3 * patches(u * vec2f(0.4, 7.0))), step(u.y, 3.0));
        let doors = in_box(vec2f(abs(u.x - 5.0), u.y), vec2f(0.4, 0.0), vec2f(1.5, 2.3), fw);
        m.colour = mix(m.colour, vec3f(0.1, 0.09, 0.08), doors);
        let plate = in_box(u, vec2f(4.4, 2.55), vec2f(5.6, 2.95), fw);
        m.colour = mix(m.colour, vec3f(0.02, 0.15, 0.5), plate);
        m.glow = vec3f(0.02, 0.15, 0.5) * plate;
    }
    // A bulkhead under the ceiling.
    let bulkhead = smoothstep(3.95 - fw, 3.95 + fw, w.y);
    m.colour = mix(m.colour, vec3f(0.6, 0.6, 0.58), bulkhead);
    m.glow *= 1.0 - bulkhead;
    return m;
}

// How much sun reaches a place in the room, through the glass of its storey.
fn sunny(p: Pane, s: Storey, q: vec3f) -> f32 {
    let toward = p.sun;
    if toward.z > -0.03 || toward.y < 0.02 {
        return 0.0;
    }
    // Where its beam passed the glass.
    let g = q + toward * (q.z / -toward.z);
    let open = smoothstep(0.25, 0.35, g.y) * smoothstep(0.0, 0.1, s.high - g.y);
    if open <= 0.0 {
        return 0.0;
    }
    // The mullions and transoms throw thin shadows.
    let fx = abs(fract(g.x / s.mullions + 0.5) - 0.5) * s.mullions;
    let fy = abs(fract((g.y + s.foot) / s.transoms + 0.5) - 0.5) * s.transoms;
    let frames = smoothstep(0.03, 0.06, fx) * smoothstep(0.03, 0.06, fy);
    // Eaves and canopies outside: the shadow map, where the beam came in.
    let entry = p.world + p.across * (g.x - p.at.x) + vec3f(0.0, g.y + s.foot - p.at.y, 0.0);
    return open * frames * sun_reaches(entry + p.normal * 0.1, p.normal);
}

// The light that comes out of the room behind a pane, in the units of `glow`.
fn room_light(p: Pane, s: Storey, dusk: f32) -> vec3f {
    let check_in = s.kind == CHECK_IN;
    let lamps = 1.0 + 2.5 * dusk;
    let o = vec3f(p.at.x, p.at.y - s.foot, 0.0);
    if o.y < 0.0 {
        // The edge of a floor.
        return vec3f(0.035) * lamps;
    }
    // Seen from far away, a room is its average.
    let near = 1.0 - smoothstep(0.1, 0.35, p.pixel);
    let average = select(vec3f(0.17, 0.15, 0.12), vec3f(0.19, 0.14, 0.1), check_in) * lamps;
    if near <= 0.0 {
        return average;
    }
    let d = steady(p.ray);

    // The floor, the ceiling and the back wall.
    let to_floor = select(1e6, -o.y / d.y, d.y < 0.0);
    let to_ceiling = select(1e6, (s.high - o.y) / d.y, d.y > 0.0);
    let to_back = s.deep / d.z;
    let t = min(min(to_floor, to_ceiling), to_back);
    var q = o + d * t;
    var fw = p.pixel * (1.0 + t / p.away);
    var m: Meet;
    if t == to_back {
        m = back_at(q.xy, s, fw);
    } else if t == to_floor {
        m = floor_at(q.xz, s, fw);
        m.corner = s.deep - q.z;
    } else {
        m = ceiling_at(q.xz, s, fw);
        m.corner = s.deep - q.z;
    }
    m.t = t;

    // Columns.
    let column = select(vec3f(10.0, 5.0, 3.9), vec3f(12.0, 6.0, 2.6), check_in);
    let radius = select(0.32, 0.42, check_in);
    let x = o.x + d.x * column.z / d.z;
    let centre = vec2f(round((x - column.y) / column.x) * column.x + column.y, column.z);
    let to_column = into_column(o, d, centre, radius);
    if to_column < m.t {
        let at = o + d * to_column;
        let n = vec3f(at.x - centre.x, 0.0, at.z - centre.y) / radius;
        m = Meet(to_column, vec3f(0.66, 0.65, 0.62), vec3f(0.0), n, 0.0, at.y);
        if check_in {
            m.colour = select(vec3f(0.2, 0.12, 0.065), vec3f(0.45, 0.43, 0.4), at.y < 0.7);
            m.colour = mix(m.colour, vec3f(0.62, 0.45, 0.12), in_box(at.xy, vec2f(-99.0, 2.3), vec2f(99.0, 2.45), fw));
        } else if at.y < 0.12 {
            m.colour = vec3f(0.08);
        }
    }

    if check_in {
        // A row of counters, and lamps hanging over the queues.
        let hit = into_box(o, d, vec3f(-1e4, 0.0, 8.0), vec3f(1e4, 1.05, 8.9));
        let at = o + d * hit.x;
        if hit.x < m.t && fract(at.x / 2.6) < 0.86 {
            let top = smoothstep(0.93, 0.95, at.y) + f32(hit.z > 0.5);
            let streak = 0.85 + 0.3 * patches(at.xy * vec2f(0.8, 12.0));
            m = Meet(hit.x, mix(vec3f(0.34, 0.19, 0.09) * streak, vec3f(0.72, 0.7, 0.66), min(top, 1.0)), vec3f(0.0), hit.yzw, 0.3, 9.0);
        }
        let lamp = vec3f(0.0, s.high - 3.0, 5.5);
        let lx = o.x + d.x * lamp.z / d.z;
        let ball = vec3f(round((lx - 3.0) / 6.0) * 6.0 + 3.0, lamp.y, lamp.z);
        let to_ball = into_ball(o, d, ball, 0.42);
        if to_ball < m.t {
            // Woven shades, lit from inside.
            let n = (o + d * to_ball - ball) / 0.42;
            let weave = 0.75 + 0.25 * on_lines(n.y * 0.42, 0.06, 0.03, fw);
            m = Meet(to_ball, vec3f(0.55, 0.38, 0.2), vec3f(1.0, 0.6, 0.28) * 1.7 * weave * (0.35 + 0.65 * max(-dot(n, d), 0.0)), n, 0.0, 9.0);
        }
    } else {
        // Rows of seats facing the window: two at the gates, one in some bays below.
        let rows = select(1, 2, s.level > 0.5);
        for (var i = 0; i < rows; i++) {
            let z = select(3.2, 2.0 + 1.6 * f32(i), s.level > 0.5);
            let seat = into_box(o, d, vec3f(-1e4, 0.0, z), vec3f(1e4, 0.45, z + 0.5));
            let back = into_box(o, d, vec3f(-1e4, 0.0, z + 0.42), vec3f(1e4, 0.88, z + 0.56));
            let hit = select(seat, back, back.x < seat.x);
            let at = o + d * hit.x;
            let group = fract(at.x / 5.0) * 5.0;
            let used = s.level > 0.5 || hash(vec2i(i32(floor(at.x / 10.0)), 41)) < 0.5;
            if hit.x < m.t && group > 0.4 && group < 4.6 && used {
                let arm = on_lines(at.x - 0.4, 0.6, 0.05, fw);
                let fabric = vec3f(0.035, 0.09, 0.12) * (1.0 + 0.5 * f32(hit.z > 0.5));
                m = Meet(hit.x, mix(fabric, vec3f(0.5), arm), vec3f(0.0), hit.yzw, 0.0, 9.0);
            }
        }
        // Signs of the gates, hanging from the ceiling.
        if s.level > 0.5 {
            let to_sign = 6.0 / d.z;
            let at = o + d * to_sign;
            let gx = at.x - floor(at.x / 20.0) * 20.0;
            let plate = in_box(vec2f(gx, at.y), vec2f(7.0, s.high - 1.15), vec2f(13.0, s.high - 0.6), 0.001);
            if to_sign < m.t && plate > 0.0 {
                let sfw = p.pixel * (1.0 + to_sign / p.away);
                let text = lettering((vec2f(gx, at.y) - vec2f(7.8, s.high - 1.05)) / vec2f(0.24, 0.36), sfw / 0.24, 9);
                let number = in_box(vec2f(gx, at.y), vec2f(7.15, s.high - 1.08), vec2f(7.65, s.high - 0.67), sfw);
                let lit = mix(vec3f(0.015), vec3f(1.0, 0.72, 0.05), max(text * step(gx, 12.6), number));
                m = Meet(to_sign, lit, lit * 1.3, vec3f(0.0, 0.0, -1.0), 0.0, 9.0);
            }
        }
    }

    q = o + d * m.t;
    fw = p.pixel * (1.0 + m.t / p.away);
    // The lamps light the room evenly, a little less at the back and into the
    // corners. Daylight comes in through the glass.
    let back = clamp(q.z / s.deep, 0.0, 1.0);
    var shed = 0.36 * lamps * mix(1.0, 0.7, back) + 0.24 * (1.0 - dusk) / (1.0 + 0.35 * q.z);
    shed *= 0.6 + 0.4 * smoothstep(0.0, 1.4, m.corner);
    // Things facing the glass see more of it.
    shed *= 0.85 + 0.25 * max(-m.normal.z, 0.0);
    var seen = m.colour * shed;
    // Sunlight falls in through the glass.
    let toward = max(dot(m.normal, p.sun), 0.0);
    if toward > 0.0 {
        seen += m.colour * light.sun / max(own_light(), 1e-6) / PI * toward * sunny(p, s, q);
    }
    // Polished floors mirror the lamps above them.
    if m.gloss > 0.0 && m.normal.y > 0.5 && d.y < 0.0 {
        let up = vec3f(d.x, -d.y, d.z);
        let c = q + up * ((s.high - q.y) / up.y);
        let fresnel = 0.04 + 0.96 * pow(1.0 - min(-d.y, 1.0), 5.0);
        let mirrored = select(lamps_at(c.xz, s, fw * 2.0 + 0.03), vec3f(0.08), c.z > s.deep);
        seen += mirrored * fresnel * m.gloss * 0.6;
    }
    seen += m.glow;
    return mix(average, seen, near);
}

// Glass in a grid of mullions and transoms, with a room behind it.
fn glazed(p: Pane, look: vec4u, tint: vec3f) -> Finish {
    var s: Storey;
    s.kind = look.w;
    s.storey = max(f32(look.z) * 0.1, 2.5);
    s.mullions = max(f32(look.y) * 0.02, 0.5);
    s.transoms = s.storey / max(round(s.storey / 2.4), 1.0);
    s.level = floor(max(p.at.y, 0.0) / s.storey);
    s.foot = s.level * s.storey + select(0.0, 0.45, s.level > 0.5);
    s.high = (s.level + 1.0) * s.storey - s.foot - 0.06;
    s.deep = select(11.0, 13.5, s.kind == CHECK_IN);
    let dusk = dusk_now();
    // Mullions and transoms seven centimetres wide.
    let soft = max(p.pixel, 0.002);
    let fx = abs(fract(p.at.x / s.mullions + 0.5) - 0.5) * s.mullions;
    let fy = abs(fract(p.at.y / s.transoms + 0.5) - 0.5) * s.transoms;
    let glass = smoothstep(0.035 - 0.5 * soft, 0.035 + 0.5 * soft, min(fx, fy));
    let tinted_by = mix(vec3f(1.0), tint / max(max(tint.r, tint.g), max(tint.b, 0.01)), 0.35);
    let behind = room_light(p, s, dusk) * tinted_by;
    return Finish(mix(vec3f(0.04, 0.045, 0.05), tint * 0.2, glass), mix(0.4, 0.05, glass), vec2f(0.0), glass, behind * glass);
}

// Copper gone green, as on a statue of beaten plates: mint where the rain runs
// down it, dark bronze where it stays dry, in patches, with seams between the
// plates in rows offset like bricks. A feather (look.z of 1) has barbs that run
// from its quill out towards its tip; look.w is its width in decimetres.
fn copper_of(p: vec3f, uv: vec2f, look: vec4u, tint: vec3f, normal: vec3f, pixel: f32, close: f32) -> Finish {
    let across = vec2f(-normal.z, normal.x);
    let flat_way = select(vec2f(1.0, 0.0), normalize(across), dot(across, across) > 1e-4);
    // Metres on the surface: along it and up, or on the plan where it faces up or down.
    var q = vec2f(dot(p.xz, flat_way), p.y);
    if abs(normal.y) > 0.7 {
        q = p.xz;
    }
    let broad = patches(q / 3.3 + vec2f(1.7, 4.1));
    let fine = patches(q / 0.62 + vec2f(5.2, 0.3));
    let runs = patches(vec2f(q.x * 2.7, p.y * 0.21) + 2.9);
    var colour = tint * (0.80 + 0.40 * broad) * (0.93 + 0.14 * fine);
    let bronze = vec3f(0.085, 0.060, 0.032) * (0.7 + 0.6 * fine);
    let dry = smoothstep(0.55, 0.85, 0.65 * broad + 0.45 * runs) * (1.0 - 0.6 * max(normal.y, 0.0));
    colour = mix(colour, bronze, 0.3 * dry);
    let washed = smoothstep(0.58, 0.9, runs) * (0.4 + 0.6 * max(normal.y, 0.0));
    colour = mix(colour, tint * vec3f(1.3, 1.45, 1.4), 0.35 * washed);
    // Plates about 2.4 by 1.6 m, each row a little longer or shorter.
    let row = floor(q.y / 1.6);
    let size = vec2f(2.4 * (0.8 + 0.4 * hash(vec2i(i32(row), 17))), 1.6);
    var cell = q / size;
    cell.x += hash(vec2i(i32(row), 3));
    let edge = abs(fract(cell) - 0.5) * size;
    let to_seam = min(size.x * 0.5 - edge.x, size.y * 0.5 - edge.y);
    let seam = (1.0 - smoothstep(0.01, 0.01 + pixel, to_seam)) * (1.0 - smoothstep(0.02, 0.07, pixel));
    colour *= 1.0 - 0.32 * seam;
    var lean = vec2f(0.0);
    if look.z == 1u && close > 0.0 {
        let off = uv.x - 0.05 * f32(look.w);
        let phase = (uv.y - abs(off) * 0.8) / 0.42;
        let rise = 3.14159 * sin(phase * 6.2831853) / 0.42;
        let quill = 1.0 - smoothstep(0.08, 0.16, abs(off));
        let fade = (1.0 - smoothstep(0.03, 0.12, pixel)) * close;
        lean = (vec2f(sign(off) * 0.8 * rise, rise) * 0.035 * (1.0 - quill) + vec2f(sign(off) * 0.5 * quill, 0.0)) * fade;
        colour *= 1.0 - 0.14 * fade * (1.0 - quill) * (0.5 + 0.5 * cos(phase * 6.2831853));
    }
    return Finish(colour, 0.9 - 0.75 * f32(look.y) / 255.0, lean, 0.0, vec3f(0.0));
}

// Whether a lamp of a traffic light is on. `look` says how long a round takes, when
// its green begins and how long that lasts, in seconds. The first three lamps are red,
// yellow and green, as `Timing` of studio-core has them. The others are for people
// who cross in front of the cars that wait: one stands, and one walks, which
// flashes before the cars may go again.
fn shines(lamp: u32, look: vec4u) -> bool {
    let round = max(f32(look.y), 1.0);
    let since = fract((frame.time - f32(look.z)) / round) * round;
    let green = f32(look.w);
    let yellow = green + SIGNAL_YELLOW;
    let left = round - since;
    let walking = since > yellow + SIGNAL_PAUSE && left > 4.0;
    switch lamp {
        case 0u: { return since >= yellow; }
        case 1u: { return since >= green && since < yellow; }
        case 2u: { return since < green; }
        case 3u: { return !walking; }
        default: { return walking && (left > 10.0 || fract(since * 1.6) < 0.5); }
    }
}

// How far a place is from a line between two others.
fn from_line(at: vec2f, a: vec2f, b: vec2f) -> f32 {
    let along = b - a;
    return length(at - a - along * clamp(dot(at - a, along) / dot(along, along), 0.0, 1.0));
}

// The figure of somebody who stands or walks, 1 inside of it. `at` is 1 at the rim.
fn pedestrian(at: vec2f, walks: bool, fw: f32) -> f32 {
    var away = length(at - vec2f(0.0, 0.62)) - 0.15;
    away = min(away, from_line(at, vec2f(0.0, 0.30), vec2f(0.0, -0.05)) - 0.15);
    if walks {
        away = min(away, from_line(at, vec2f(0.0, -0.10), vec2f(-0.30, -0.70)) - 0.09);
        away = min(away, from_line(at, vec2f(0.0, -0.10), vec2f(0.26, -0.72)) - 0.09);
        away = min(away, from_line(at, vec2f(0.0, 0.34), vec2f(-0.36, 0.02)) - 0.07);
        away = min(away, from_line(at, vec2f(0.0, 0.34), vec2f(0.34, 0.08)) - 0.07);
    } else {
        away = min(away, from_line(at, vec2f(-0.09, -0.10), vec2f(-0.09, -0.74)) - 0.08);
        away = min(away, from_line(at, vec2f(0.09, -0.10), vec2f(0.09, -0.74)) - 0.08);
        away = min(away, from_line(at, vec2f(-0.21, 0.34), vec2f(-0.21, -0.12)) - 0.06);
        away = min(away, from_line(at, vec2f(0.21, 0.34), vec2f(0.21, -0.12)) - 0.06);
    }
    return 1.0 - smoothstep(-0.5 * fw, 0.5 * fw, away);
}

// A lamp of a traffic light: many small lights behind a dark lens.
fn signal_of(at: vec2f, look: vec4u, tint: vec3f, age: f32, pixel: f32) -> Finish {
    let lamp = u32(round(age * 8.0));
    let fw = max(pixel, 1e-4);
    // The small lights stand in rows, which nobody can tell apart from far away.
    let row = at * 9.0;
    let cell = fract(vec2f(row.x + 0.5 * floor(row.y), row.y)) - 0.5;
    let blur = smoothstep(0.02, 0.10, pixel);
    let dots = mix(1.0 - smoothstep(0.18, 0.46, length(cell)), 0.42, blur);
    var inside = 1.0 - smoothstep(0.90 - fw, 0.90 + fw, length(at));
    if lamp > 2u {
        inside = pedestrian(at, lamp == 4u, fw);
    }
    let dark = tint * 0.045 + 0.012;
    var glow = vec3f(0.0);
    if shines(lamp, look) {
        // Brightest in the middle, and never quite dark between its lights.
        let middle = 1.0 - 0.35 * dot(at, at);
        let dusk = dusk_now();
        glow = tint * inside * (0.35 + 1.55 * dots) * middle * mix(2.5, 4.5, dusk);
    }
    return Finish(dark, 0.25, vec2f(0.0), 0.0, glow);
}

// A tube of light. Those of the tail of Merak come on when that is lit so far, and flicker
// while they start. See `NEON` in mesh.rs.
fn tube_of(look: vec4u, uv: vec2f, tint: vec3f, toward_eye: f32) -> Finish {
    let dusk = dusk_now();
    var on = dusk;
    if look.w == FLAME {
        // White hot at its foot and in its middle, red where it ends.
        let heat = toward_eye * (1.0 - 0.75 * uv.x);
        let hue = mix(vec3f(1.0, 0.10, 0.012), vec3f(1.0, 0.46, 0.10), smoothstep(0.05, 0.75, heat));
        return Finish(vec3f(0.02), 1.0, vec2f(0.0), 0.0, hue * dusk * f32(look.z) * 0.1 * (0.12 + heat * heat));
    }
    if look.w == 0u {
        let since = frame.tail.w * 1.02 - f32(look.y) / 250.0;
        let beat = fract(sin(floor(frame.time * 21.0) * 12.9 + f32(look.y) * 3.7) * 437.5);
        on = smoothstep(0.0, 0.010, since) * select(1.0, step(0.45, beat), since < 0.022);
        // Once all feathers shine, slow waves of light run through them from the middle outwards.
        let feather = f32(look.y < 236u) * smoothstep(0.985, 1.0, frame.tail.w);
        on *= 1.0 + 0.17 * feather * sin(frame.time * 1.7 - f32(look.y) * 0.05);
    }
    // Without light it is milky glass.
    let glass = mix(vec3f(0.42), tint, 0.28) * 0.75;
    return Finish(glass, 0.18, vec2f(0.0), 0.12, tint * on * f32(look.z) * 0.1);
}

// Large slabs of dark stone, polished until they mirror what stands on them.
fn slabs_of(uv: vec2f, wide: f32, tint: vec3f, pixel: f32) -> Finish {
    let size = vec2f(wide, wide * 0.5);
    var at = uv / size;
    at.x += 0.5 * abs(floor(at.y) % 2.0);
    let own = vec2i(floor(at));
    let border = min(fract(at), 1.0 - fract(at)) * size;
    let joint = (1.0 - smoothstep(0.003, 0.006 + pixel, min(border.x, border.y))) / (1.0 + 60.0 * pixel);
    let cloudy = 0.62 * patches(uv * 1.7 + f32(own.x) * 3.1) + 0.38 * patches(uv * 9.0 + f32(own.y) * 7.7);
    let dull = smoothstep(0.55, 0.9, patches(uv * 0.23 + 11.0));
    let colour = tint * (0.70 + 0.45 * cloudy + 0.22 * hash(own)) * (1.0 - 0.7 * joint);
    return Finish(colour, 0.14 + 0.16 * dull + 0.5 * joint, vec2f(0.0), (0.62 - 0.25 * dull) * (1.0 - joint), vec3f(0.0));
}

// Glazed tiles that overlap like the scales of a fish, each a little domed, and tilted and
// coloured a little differently from the next one. The row above lies on the one below.
fn scales_of(uv: vec2f, look: vec4u, tint: vec3f, pixel: f32) -> Finish {
    let wide = max(f32(look.y) * 0.01, 0.04);
    let p = uv / wide;
    if look.z == 1u {
        return slabs_of(uv, wide, tint, pixel);
    }
    var row = floor(p.y * 2.0);
    var middle = vec2f(floor(p.x + 0.5 * (1.0 - abs(row % 2.0))) + 0.5 * abs(row % 2.0), row * 0.5);
    var at = p - middle;
    let above = length(at);
    if above > 0.5 {
        row += 1.0;
        middle = vec2f(floor(p.x + 0.5 * (1.0 - abs(row % 2.0))) + 0.5 * abs(row % 2.0), row * 0.5);
        at = p - middle;
    }
    let own = vec2i(vec2f(middle.x * 2.0, row));
    let luck = vec2f(hash(own), hash(own + 57));
    let blur = smoothstep(0.08, 0.5, pixel / wide);
    // A dark joint where one ends, and glaze that ran together above it.
    let rim = abs(above - 0.5);
    let joint = (1.0 - smoothstep(0.012, 0.05 + pixel / wide, rim)) * (1.0 - blur);
    let pooled = smoothstep(0.30, 0.48, above) * f32(above <= 0.5);
    let tone = mix(0.72 + 0.56 * luck.x, 1.0, blur) * (1.0 - 0.30 * pooled * (1.0 - blur));
    let shifted = mix(tint, tint.xzy * vec3f(1.0, 1.0, 1.15), 0.35 * luck.y);
    var it = Finish(shifted * tone * (1.0 - 0.75 * joint), 0.16 + 0.5 * joint, vec2f(0.0), 0.42 * (1.0 - joint), vec3f(0.0));
    it.lean = (at * vec2f(0.34, 0.22) + (luck - 0.5) * 0.16) * (1.0 - blur);
    return it;
}

@fragment
fn shade_town(in: TownVaryings) -> @location(0) vec4f {
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    let look = in.look.x;
    let skin = skins[look];
    let tint = pow(in.tint.rgb, vec3f(2.2));
    let age = in.tint.a;
    let open = clamp(in.normal.w, 0.0, 1.0);
    // How much it gets of the light in a room with lamps: see rooms.wgsl.
    let lamplit = clamp(-in.normal.w, 0.0, 1.0);
    var normal = normalize(in.normal.xyz);
    let pixel = max(length(ux), length(uy));
    let close = 1.0 - smoothstep(140.0, 260.0, away);

    var it = Finish(tint, skin.z, vec2f(0.0), 0.0, vec3f(0.0));
    var height = 0.5;
    if look == JOINERY && in.look.w >= HALL {
        if abs(normal.y) < 0.1 {
            // The way the picture runs along the wall, which a mirrored kit turns around.
            let flat_way = normalize(vec3f(-normal.z, 0.0, normal.x));
            let turn = ux.x * dot(dx, flat_way) + uy.x * dot(dy, flat_way);
            let across = flat_way * select(-1.0, 1.0, turn >= 0.0);
            let pane = Pane(
                vec2f(in.uv.x, -in.uv.y),
                vec3f(-dot(view, across), -view.y, dot(view, normal)),
                vec3f(dot(frame.sun, across), frame.sun.y, -dot(frame.sun, normal)),
                in.world,
                across,
                normal,
                pixel,
                away,
            );
            it = glazed(pane, in.look, tint);
        } else {
            it = Finish(tint * 0.2, 0.08, vec2f(0.0), 1.0, vec3f(0.0));
        }
    } else if look == JOINERY {
        it = joinery(in.uv, in.look, tint, in.world, pixel);
    } else if look == SIGN {
        let layer = SIGNS_LAYER + in.look.y;
        it.colour = textureSampleGrad(town_colours, scan_sampler, in.uv, layer, ux, uy).rgb;
        // When the shops have closed, some are switched off. Those with pages from 41 on, mini
        // markets and gas stations, never close.
        let burns = f32(in.look.y >= 41u || hash(vec2i(i32(in.look.y), 29)) >= 0.45 * frame.lamps.z);
        it.glow = it.colour * dusk_now() * burns * select(0.7, 0.0, in.look.z != 0u);
        it.roughness = 0.45;
    } else if look == CLOTH {
        it = cloth_of(in.uv, in.look, tint, pixel);
    } else if look == POOL {
        let ripple = patches_and_slope(in.world.xz * 1.9 + frame.time * 0.35).yz * 0.05
            + patches_and_slope(in.world.xz * 4.3 - frame.time * 0.5).yz * 0.03;
        let tiles = fract((in.world.xz + ripple * 3.0) / 0.32);
        // A pond has mud on its ground instead of tiles.
        let tiled = f32(in.look.y == 0u) * (1.0 - smoothstep(0.03, 0.09, pixel));
        let grout = max(step(tiles.x, 0.06), step(tiles.y, 0.06)) * tiled;
        it.colour = tint * (1.0 - 0.35 * grout) * 0.8;
        it.roughness = 0.05;
        it.mirror = 0.9;
        normal = normalize(vec3f(-ripple.x, 1.0, -ripple.y));
    } else if look == LAWN || look == EARTH || look == CEMENT {
        // The same scans as the ground around it.
        var kind = GRASS;
        if look == EARTH {
            kind = SOIL;
        } else if look == CEMENT {
            // Airport pavement variants use the first extra byte.
            kind = select(CONCRETE, ASPHALT, in.look.y == 1u || in.look.y == 2u);
        }
        let ground = grain(kind, Spot(in.uv, ux, uy), away);
        let usual = materials[kind].colour;
        it.colour = ground.colour * mix(vec3f(1.0), tint / max(usual, vec3f(0.01)), 0.75);
        if look == CEMENT && in.look.y > 0u {
            let p = in.uv;
            let fleck = patches(p * 0.34);
            let weather = patches(p / 19.0);
            it.colour = tint * clamp(ground.colour / max(usual, vec3f(0.01)), vec3f(0.74), vec3f(1.26))
                * (0.85 + 0.17 * weather + 0.13 * fleck);
            if in.look.y == 2u {
                // Rubber accumulates under the main gear at both thresholds.
                let track = abs(abs(p.y) - 3.8);
                let rubber = patches(p * vec2f(0.045, 3.7));
                let zone = smoothstep(152.0, 352.0, abs(p.x)) * (1.0 - smoothstep(412.0, 460.0, abs(p.x)));
                it.colour *= 1.0 - zone * (1.0 - smoothstep(0.45, 4.6, track)) * (0.19 + 0.55 * rubber);
            } else if in.look.y == 3u {
                it.colour = mix(tint * (0.94 + 0.1 * weather), it.colour, 0.48);
                let slab = p / 5.5;
                let edge = abs(fract(slab + 0.5) - 0.5) * 5.5;
                let joint = 1.0 - smoothstep(0.012, 0.04 + pixel, min(edge.x, edge.y));
                it.colour *= (0.91 + 0.18 * hash(vec2i(floor(slab)))) *
                    (1.0 - 0.52 * joint / (1.0 + pixel * 6.0));
                if in.look.z == 2u {
            // Dust and fine grit caught in the reflective sheeting.
            let grit = patches(in.world.xz * 17.0 + in.world.y * 11.0);
            let dirt = smoothstep(0.48, 0.79, patches(in.world.xz * 3.8 + in.world.y * 2.7)) * 0.24;
            it.colour = mix(tint * (0.91 + 0.12 * grit), vec3f(0.30, 0.25, 0.17), dirt);
            it.roughness = 0.28 + dirt * 1.2;
        } else if in.look.z == 1u {
                    // Fuel lanes, wheel wear and faded safety paint around the islands.
                    let lane = abs(p.x);
                    let tyre = abs(abs(lane - 1.25) - 0.76);
                    it.colour *= 1.0 - 0.21 * (1.0 - smoothstep(0.06, 0.23, tyre)) *
                        (1.0 - smoothstep(7.0, 10.0, p.y)) * (0.6 + fleck);
                    let edge_of_pad = abs(vec2f(lane - 3.3, p.y - 5.25)) - vec2f(0.73, 2.61);
                    let stripe = abs(length(max(edge_of_pad, vec2f(0.0))) - 0.16);
                    let paint = 1.0 - smoothstep(0.035, 0.055 + pixel, stripe);
                    it.colour = mix(it.colour, vec3f(0.88, 0.54, 0.045), paint * (0.65 + 0.3 * fleck));
                }
            }
        }
        if look == LAWN {
            // Retaining banks continue the terrain's grass in world coordinates.
            if in.look.y == 1u {
                it.colour = ground.colour;
            } else {
            // Some gardens are greener than others.
            it.colour = mown(in.world.xz, ground.colour) * mix(vec3f(1.0), tint / vec3f(0.139, 0.212, 0.051), 0.3);
            }
        }
        it.lean = ground.lean;
        it.roughness = 0.95;
        height = ground.height;
    } else if skin.x >= 0.0 {
        let paper = u32(skin.x);
        var uv = in.uv / skin.y;
        if look != CARVED && look != CARVED_PANEL && look != SHELVES {
            // Every house begins somewhere else in the picture.
            let own = vec2i(round(in.tint.rg * 255.0)) + vec2i(i32(round(in.tint.b * 255.0)) * 3, 0);
            uv += vec2f(hash(own), hash(own + 31));
        }
        let brick = look == BRICKS || look == ASHLAR || look == RUBBLE;
        let roof = look == ROOF_TILES || look == FINE_TILES;
        let relief_map = sky_engine() && (brick || roof) && pixel < 0.045;
        var texel = textureSampleGrad(town_colours, scan_sampler, uv, paper, ux / skin.y, uy / skin.y);
        var occlusion = 0.0;
        if relief_map {
            // Project eye and sun into the scan, including mirrored faces.
            // Look under the tile lip or into a mortar joint at oblique angles.
            let a = cross(dy, normal);
            let b = cross(normal, dx);
            let determinant = dot(a, dx);
            let basis = mat2x3f(a * ux.x + b * uy.x, a * ux.y + b * uy.y);
            let relief = select(0.012, 0.038, roof) * (1.0 - smoothstep(0.012, 0.045, pixel));
            let scale = relief / skin.y * sign(determinant) / max(abs(determinant), 1e-9);
            let parallax = (view * basis) * scale / max(0.45, abs(dot(view, normal)));
            uv += parallax * (texel.a - 0.55);
            texel = textureSampleGrad(town_colours, scan_sampler, uv, paper, ux / skin.y, uy / skin.y);
            let facing = dot(frame.sun, normal);
            if facing > 0.0 {
                let along = (frame.sun * basis) * scale * 0.44;
                let toward = textureSampleGrad(town_colours, scan_sampler, uv + along, paper, ux / skin.y, uy / skin.y);
                occlusion = smoothstep(0.02, 0.28, toward.a - texel.a - facing * 0.44);
            }
        }
        height = texel.a;
        let rubbed = select(1.0, 0.55 + 0.45 * age, look == PLASTERED || look == PARAS);
        var pattern = texel.rgb * 2.0;
        if look == FLOOR_TILES {
            // Tiles come in other colours than those that were scanned.
            pattern = vec3f(dot(pattern, vec3f(0.33)));
        }
        it.colour = tint * mix(vec3f(1.0), pattern, rubbed);
        if sky_engine() && close > 0.0 {
            if brick || roof {
                // Preserve the mortar and course boundaries even in shade.
                let contrast = 1.0 + close * 0.34 * (dot(pattern, vec3f(0.333)) - 1.0);
                it.colour *= contrast * (1.0 - 0.56 * occlusion);
            } else if look == PLASTERED || look == PARAS {
                // A second scale of worn render breaks up the repeating scan.
                // Rain follows porous streaks, especially under sheltered ledges.
                let weather_uv = in.uv * vec2f(0.31, 0.19) + uv * 0.16;
                let weather = textureSampleGrad(town_colours, scan_sampler, weather_uv, 1u,
                    ux * vec2f(0.39, 0.27), uy * vec2f(0.39, 0.27));
                let worn = close * clamp(0.06 + 0.49 * age + 0.27 * (1.0 - open), 0.0, 0.86);
                let grain = clamp(2.0 * weather.rgb, vec3f(0.25), vec3f(1.5));
                it.colour *= mix(vec3f(1.0), grain, worn);
                let damp = worn * (1.0 - smoothstep(0.18, 0.55, weather.a));
                it.colour *= 1.0 - vec3f(0.45, 0.39, 0.49) * damp;
            }
        }
        if look == SHELVES {
            it.colour = texel.rgb;
        } else if look == THATCH {
            // It lies in courses, and each one's edge throws a little shadow.
            let ragged = 0.35 * patches(in.uv * vec2f(5.0, 1.0)) + 0.25 * patches(in.uv * vec2f(17.0, 2.0));
            let course = fract(in.uv.y / 0.34 + ragged);
            let blur = smoothstep(0.06, 0.25, pixel);
            it.colour *= mix(mix(0.62, 1.12, smoothstep(0.0, 0.35, course)) * (1.0 - 0.25 * smoothstep(0.9, 1.0, course)), 0.94, blur);
            it.colour *= 0.78 + 0.44 * patches(in.uv * vec2f(2.3, 0.35) + 4.0);
        }
        if close > 0.0 && skin.w > 0.0 {
            let relief = textureSampleGrad(town_normals, scan_sampler, uv, paper, ux / skin.y, uy / skin.y).xy * 2.0 - 1.0;
            it.lean = relief * skin.w * close;
        }
    } else if look == PAINT {
        it.roughness = 0.9 - 0.75 * f32(in.look.y) / 255.0;
        if in.look.z == 1u {
            // Powder-coated metal cladding on the imported canopy.
            let h = in.uv.y;
            let seam = abs(fract(in.uv.x / 1.5 + 0.5) - 0.5) * 1.5;
            let joints = (1.0 - smoothstep(0.003, 0.009 + pixel, seam)) / (1.0 + 28.0 * pixel);
            let red = in_box(vec2f(0.0,h), vec2f(-1.0,4.01), vec2f(1.0,4.41), pixel);
            let gold = 1.0 - smoothstep(0.022, 0.028 + pixel, abs(h - 3.94));
            let base = 1.0 - smoothstep(0.32, 0.34 + pixel, h);
            it.colour = mix(tint, vec3f(0.66, 0.014, 0.009), red);
            it.colour = mix(it.colour, vec3f(0.98, 0.52, 0.018), gold);
            it.colour = mix(it.colour, vec3f(0.058, 0.064, 0.07), base);
            it.colour *= (0.91 + 0.12 * patches(in.uv * 3.0)) * (1.0 - 0.68 * joints);
            it.roughness = 0.32 + 0.18 * patches(in.uv * 6.0);
        }
    } else if look == COPPER {
        it = copper_of(in.world, in.uv, in.look, tint, normal, pixel, close);
    } else if look == LAMP {
        // Those of the streets have an age, which says when they come on.
        let on = select(dusk_now(), street_lamp(age), age > 0.0);
        it.colour = vec3f(0.75);
        it.glow = tint * (0.15 + 9.0 * on) * f32(in.look.y == 0u);
    } else if look == SIGNAL {
        it = signal_of(in.uv, in.look, tint, age, pixel);
    } else if look == NEON {
        it = tube_of(in.look, in.uv, tint, abs(dot(normal, view)));
    } else if look == GLAZED {
        it = scales_of(in.uv, in.look, tint, pixel);
    }
    let washed = look != JOINERY && look != SIGN && look != POOL && look != SHELVES && look != LAMP && look != SIGNAL
        && look != NEON && look != GLAZED && look != INSIDE && look != LEAF && look != CLOTH && look != LAWN;
    if washed && close > 0.0 {
        let old = weathered(it.colour, in.world, normal, max(open, lamplit), age, height, look);
        it.colour = mix(it.colour * (1.0 - 0.18 * age), old, close);
    } else if washed {
        it.colour *= 1.0 - 0.18 * age;
    }

    // The clean floor of a shop shines.
    let polished = look == FLOOR_TILES && lamplit > 0.0;
    if polished {
        it = Finish(shop_tiles(in.uv, tint, pixel), 0.2, vec2f(0.0), 0.0, vec3f(0.0));
    }

    if sky_engine() && close > 0.0 {
        // Rain darkens recesses and leaves the exposed grains brighter.
        // Keep the engraved panels, bricks and roof tiles legible in shade.
        let porous = look == PLASTERED || look == PARAS || look == BRICKS || look == CARVED
            || look == CARVED_PANEL || look == ROOF_TILES || look == FINE_TILES || look == ASHLAR;
        if porous {
            let recess = 1.0 - smoothstep(0.18, 0.58, height);
            let micro = close * (1.0 - smoothstep(0.04, 0.19, pixel));
            it.colour *= 1.0 - micro * 0.33 * recess;
            it.lean *= 1.0 + micro * 0.5;
            it.roughness = clamp(it.roughness + micro * (0.18 * recess - 0.08), 0.32, 1.0);
        }
    }

    // The normal with the relief. The directions in which the picture runs
    // follow from how it changes across the screen.
    var detailed = normal;
    if any(it.lean != vec2f(0.0)) {
        let a = cross(dy, normal);
        let b = cross(normal, dx);
        let right = a * ux.x + b * uy.x;
        let down = a * ux.y + b * uy.y;
        let scale = inverseSqrt(max(max(dot(right, right), dot(down, down)), 1e-20));
        detailed = normalize(normal + (right * it.lean.x - down * it.lean.y) * scale);
    }
    // Leaves and cloth are seen from both sides.
    if (look == LEAF || look == CLOTH) && dot(detailed, view) < 0.0 {
        detailed = -detailed;
        normal = -normal;
    }

    var lit = 0.0;
    if dot(detailed, frame.sun) > 0.0 && look != INSIDE {
        lit = sun_reaches(in.world, normal);
    }
    // Where little of the sky is seen, little light arrives at all.
    let shade = mix(0.16, 1.0, smoothstep(0.05, 0.75, open)) * (0.72 + 0.28 * smoothstep(0.0, 0.45, height));
    let toward_sun = max(dot(detailed, frame.sun), 0.0);
    let toward_eye = max(dot(detailed, view), 0.05);
    let middle = normalize(view + frame.sun);
    let a = it.roughness * it.roughness;
    let facing = max(dot(detailed, middle), 0.0);
    let spread = facing * facing * (a * a - 1.0) + 1.0;
    let bounced = 0.04 + 0.96 * pow(1.0 - max(dot(view, middle), 0.0), 5.0);
    let hidden = mix(2.0 * toward_sun * toward_eye, toward_sun + toward_eye, a);
    let gloss = min(a * a / (PI * spread * spread) * bounced * 0.5 / max(hidden, 0.01), 30.0);
    // The tiny pores on mineral surfaces trap much of the broad highlight.
    // Keep the clean specular response of metal and window glass.
    let mineral = look <= FINE_TILES || look == RUBBLE || look == ASHLAR || look == CEMENT;
    let sheen = select(1.0, 0.36, sky_engine() && mineral);
    if lamplit == 0.0 {
        under_lamps(in.world, normal);
    }
    var seen = light.sun * toward_sun * lit * (it.colour / PI + gloss * sheen);
    seen += it.colour / PI * surroundings(detailed, open) * shade;
    if it.roughness < 0.6 {
        seen += lamp_gloss(in.world, detailed, view, it.roughness) * open * sheen;
    }
    let grazing = 0.04 + max(0.96 - it.roughness, 0.0) * pow(1.0 - toward_eye, 5.0);
    // What lies behind glass is seen less where the glass mirrors more.
    var passed = 1.0;
    if it.mirror > 0.0 {
        // Glass and water show the sky, and dark houses and trees below it.
        var back = reflect(-view, detailed);
        let horizon = smoothstep(-0.02, 0.20, back.y);
        back.y = max(back.y, 0.04);
        let sky = reflected_sky(normalize(back), in.world);
        let around = light.ground.rgb * 0.10;
        let base = select(0.05, 0.105, sky_engine() && look == JOINERY);
        let share = (base + (1.0 - base) * pow(1.0 - toward_eye, 5.0)) * it.mirror;
        seen = seen * (1.0 - share) + mix(around, sky, horizon) * share * mix(0.35, 1.0, open);
        passed = 1.0 - share;
    } else {
        seen += skylight(reflect(-view, detailed)) * grazing * open * shade * sheen / PI;
    }
    if look == LEAF {
        let through = it.colour * vec3f(1.2, 1.25, 0.6) / PI;
        seen += light.sun * through * max(dot(-detailed, frame.sun), 0.0) * 0.6 * sun_reaches(in.world, normal);
        seen += from_lamps(-detailed) * through * 0.6;
    }
    if look == SIGN && in.look.z == 0u {
        // Printed cloth lets some of the sun through from behind, if nothing
        // but the board itself is in its way.
        let behind = max(dot(-normal, frame.sun), 0.0);
        if behind > 0.0 {
            seen += light.sun * it.colour / PI * behind * 0.32 * sun_reaches(in.world - normal * 0.5, -normal);
        }
    }
    if look == INSIDE {
        seen = tint * 0.2 * surroundings(normal, 0.5) / PI;
    }
    if any(it.glow > vec3f(0.0)) {
        seen += it.glow * passed * own_light();
    }
    if lamplit > 0.0 {
        seen += it.colour / PI * tube_light(detailed, lamplit);
        let ray = reflect(-view, detailed);
        if polished {
            // From the world into the directions of its picture.
            let pixels = vec2f(ray.x * dy.z - ray.z * dy.x, dx.x * ray.z - dx.z * ray.x) / (dx.x * dy.z - dx.z * dy.x);
            let along = ux * pixels.x + uy * pixels.y;
            let share = 0.045 + 0.955 * pow(1.0 - toward_eye, 5.0);
            seen += ceiling_mirrored(in.uv, vec3f(along.x, ray.y, along.y), in.look.yzw) * share;
        } else {
            seen += room_mirrored(ray) * grazing;
        }
    }
    if (look == SIGN && in.look.z == 2u) || (look == LAMP && in.look.y == 1u) {
        // Light boxes and the lamps of shops are on all day.
        seen = select(it.colour * 1.3, tint * 3.2, look == LAMP) * indoor_bright();
    }
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    // Below one marks upright glass. Above one marks horizontal water.
    var reflection = 0.0;
    if sky_engine() {
        if look == JOINERY && abs(normal.y) < 0.1 {
            reflection = -it.mirror * (0.12 + 0.46 * pow(1.0 - toward_eye, 3.0));
        } else if look == POOL {
            reflection = 0.68;
        } else if look == GLAZED && normal.y > 0.9 {
            reflection = 0.7 * it.mirror;
        } else if polished {
            reflection = 0.6;
        }
    }
    return vec4f(through_air(seen, screen, away) * light.exposure, 1.0 + reflection);
}

// A sheet of glass, seen from both sides. Its colour is already multiplied with how much it
// covers of what is behind it.
@fragment
fn shade_pane(in: TownVaryings) -> @location(0) vec4f {
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    let front = normalize(in.normal.xyz);
    let outside = dot(front, view) > 0.0;
    let normal = select(-front, front, outside);
    let toward_eye = max(dot(normal, view), 0.03);
    // Both of its faces mirror.
    let share = 0.08 + 0.92 * pow(1.0 - toward_eye, 5.0);
    let ray = reflect(-view, normal);
    let lamplit = clamp(-in.normal.w, 0.0, 1.0);
    var mirrored = room_mirrored(ray);
    if outside && lamplit == 0.0 {
        let horizon = smoothstep(-0.02, 0.20, ray.y);
        let sky = reflected_sky(normalize(vec3f(ray.x, max(ray.y, 0.04), ray.z)), in.world);
        mirrored = mix(light.ground.rgb * 0.12, sky, horizon) * mix(0.45, 1.0, in.normal.w);
        let glint = smoothstep(0.99988, 0.99997, dot(ray, frame.sun));
        if glint > 0.0 {
            mirrored += light.sun * 60.0 * glint * sun_reaches(in.world, normal);
        }
    }
    // Hands and rain leave a thin film on it.
    let film = 0.012 + 0.04 * smoothstep(0.5, 0.85, patches(in.uv * vec2f(1.9, 0.8)));
    let dusty = vec3f(0.6) / PI * (surroundings(normal, 0.5 * clamp(in.normal.w, 0.0, 1.0)) + tube_light(normal, lamplit));
    let clear = dot(pow(in.tint.rgb, vec3f(2.2)), vec3f(0.2126, 0.7152, 0.0722));
    let covers = 1.0 - (1.0 - share) * (1.0 - film) * clear;
    let seen = mirrored * share + dusty * film;
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let air = air_until(clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5, away);
    return vec4f((seen * air.a + air.rgb * covers) * light.exposure, covers);
}

// Cables: ribbons that turn to the camera. They never get thinner than a pixel,
// but the thinner they should be, the more one sees through them.

struct Cable {
    @location(0) from_: vec4f,
    @location(1) to_: vec4f,
    // How bright it is, and a random number for its swing in the wind.
    @location(2) look: vec2f,
}

struct CableVaryings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // Across it, from -1 to 1.
    @location(1) across: f32,
    @location(2) covered: f32,
    @location(3) @interpolate(flat) bright: f32,
}

@vertex
fn cable(@builtin(vertex_index) index: u32, it: Cable) -> CableVaryings {
    // Those far away have fewer parts, and begin at another number.
    let few = index >= 64u;
    let parts = select(14.0, 5.0, few);
    let own = select(index, index - 64u, few);
    let t = f32(own / 2u) / parts;
    let side = f32(own & 1u) * 2.0 - 1.0;
    let sag = it.from_.w;
    let span = it.to_.xyz - it.from_.xyz;
    let hang = 4.0 * t * (1.0 - t);
    var world = it.from_.xyz + span * t;
    world.y -= sag * hang;
    let swing = sin(frame.time * 0.9 + it.look.y * 6.28 + world.x * 0.02) * 0.05 * sag * hang;
    world += vec3f(0.86, 0.0, 0.5) * swing;
    var along = span;
    along.y -= sag * 4.0 * (1.0 - 2.0 * t);
    let offset = frame.eye - world;
    let away = length(offset);
    let aside = normalize(cross(normalize(along), offset / away) + vec3f(1e-5));
    let radius = it.to_.w;
    // Half a pixel, one metre ahead, is this wide. The image is some 800 rows high.
    let least = away * length(frame.up) / 800.0 * 0.75;
    let wide = max(radius, least);
    world += aside * side * wide;
    let covered = min(radius / wide, 1.0);
    return CableVaryings(frame.view_projection * vec4f(world, 1.0), world, side, covered, it.look.x);
}

@fragment
fn shade_cable(in: CableVaryings) -> @location(0) vec4f {
    let away = length(in.world - frame.eye);
    let round = sqrt(max(1.0 - in.across * in.across, 0.0));
    let sky = skylight(vec3f(0.0, 1.0, 0.0));
    let colour = vec3f(in.bright);
    let sun = light.sun * max(frame.sun.y, 0.1) * 0.55 * cloud_shadow(in.world);
    let seen = colour / PI * (sky * 0.8 + light.ground.rgb * 0.5 + sun * round);
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    // Fades out before it ends.
    let left = 1.0 - smoothstep(420.0, 640.0, away);
    return vec4f(through_air(seen, screen, away) * light.exposure, sqrt(in.covered) * 0.95 * left);
}
