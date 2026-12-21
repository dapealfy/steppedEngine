// Buildings, and the poles and cables between them. Every corner knows what it
// is made of: see mesh.rs of studio-town.

@group(1) @binding(13) var town_colours: texture_2d_array<f32>;
@group(1) @binding(14) var town_normals: texture_2d_array<f32>;
// For every look: the layer of its picture, how many metres that covers, its
// roughness, and how strong its relief is. A layer below 0 stands for none.
@group(1) @binding(16) var<uniform> skins: array<vec4f, 28>;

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

@vertex
fn town(corner: TownCorner) -> TownVaryings {
    return TownVaryings(
        frame.view_projection * vec4f(corner.position, 1.0),
        corner.position,
        corner.normal,
        corner.uv,
        corner.tint,
        corner.look,
    );
}

@vertex
fn town_shadow(corner: TownCorner, @builtin(instance_index) cascade: u32) -> @builtin(position) vec4f {
    return frame.cascades[cascade].matrix * vec4f(corner.position, 1.0);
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
    let dusk = 1.0 - smoothstep(0.02, 0.17, frame.sun.y);
    let glow = vec3f(1.0, 0.62, 0.28) * dusk * step(0.45, luck) * 0.9;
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
    var normal = normalize(in.normal.xyz);
    let pixel = max(length(ux), length(uy));
    let close = 1.0 - smoothstep(140.0, 260.0, away);

    var it = Finish(tint, skin.z, vec2f(0.0), 0.0, vec3f(0.0));
    var height = 0.5;
    if look == JOINERY {
        it = joinery(in.uv, in.look, tint, in.world, pixel);
    } else if look == SIGN {
        let layer = SIGNS_LAYER + in.look.y;
        it.colour = textureSampleGrad(town_colours, scan_sampler, in.uv, layer, ux, uy).rgb;
        let dusk = 1.0 - smoothstep(0.02, 0.17, frame.sun.y);
        it.glow = it.colour * dusk * 0.7;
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
            kind = CONCRETE;
        }
        let ground = grain(kind, Spot(in.uv, ux, uy), away);
        let usual = materials[kind].colour;
        it.colour = ground.colour * mix(vec3f(1.0), tint / max(usual, vec3f(0.01)), 0.75);
        if look == LAWN {
            // Some gardens are greener than others.
            it.colour = mown(in.world.xz, ground.colour) * mix(vec3f(1.0), tint / vec3f(0.139, 0.212, 0.051), 0.3);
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
        let texel = textureSampleGrad(town_colours, scan_sampler, uv, paper, ux / skin.y, uy / skin.y);
        height = texel.a;
        let rubbed = select(1.0, 0.55 + 0.45 * age, look == PLASTERED || look == PARAS);
        var pattern = texel.rgb * 2.0;
        if look == FLOOR_TILES {
            // Tiles come in other colours than those that were scanned.
            pattern = vec3f(dot(pattern, vec3f(0.33)));
        }
        it.colour = tint * mix(vec3f(1.0), pattern, rubbed);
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
    } else if look == LAMP {
        let dusk = 1.0 - smoothstep(0.02, 0.17, frame.sun.y);
        it.colour = vec3f(0.75);
        it.glow = tint * (0.15 + 9.0 * dusk);
    }
    let washed = look != JOINERY && look != SIGN && look != POOL && look != SHELVES && look != LAMP
        && look != INSIDE && look != LEAF && look != CLOTH && look != LAWN;
    if washed && close > 0.0 {
        let old = weathered(it.colour, in.world, normal, open, age, height, look);
        it.colour = mix(it.colour * (1.0 - 0.18 * age), old, close);
    } else if washed {
        it.colour *= 1.0 - 0.18 * age;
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
    var seen = light.sun * toward_sun * lit * (it.colour / PI + gloss);
    seen += it.colour / PI * surroundings(detailed, open) * shade;
    let grazing = 0.04 + max(0.96 - it.roughness, 0.0) * pow(1.0 - toward_eye, 5.0);
    if it.mirror > 0.0 {
        // Glass and water show the sky, and dark houses and trees below it.
        var back = reflect(-view, detailed);
        let horizon = smoothstep(-0.02, 0.20, back.y);
        back.y = max(back.y, 0.04);
        let sky = sky_light(sky_map, smooth_sampler, normalize(back));
        let around = light.ground.rgb * 0.10;
        let share = (0.05 + 0.95 * pow(1.0 - toward_eye, 5.0)) * it.mirror;
        seen = seen * (1.0 - share) + mix(around, sky, horizon) * share * mix(0.35, 1.0, open);
    } else {
        seen += skylight(reflect(-view, detailed)) * grazing * open * shade / PI;
    }
    if look == LEAF {
        let through = it.colour * vec3f(1.2, 1.25, 0.6) / PI;
        seen += light.sun * through * max(dot(-detailed, frame.sun), 0.0) * 0.6 * sun_reaches(in.world, normal);
    }
    if look == SIGN {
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
    seen += it.glow * dot(light.ground.rgb + skylight(vec3f(0.0, 1.0, 0.0)), vec3f(0.33)) * 0.6;
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    return vec4f(through_air(seen, screen, away) * light.exposure, 1.0);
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
