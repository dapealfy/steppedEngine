// Rooms whose lamps are on all day, such as shops. What stands in one has a negative number
// where others say how much of the sky they see: how much it gets of the light there. See
// `Kit::indoors` in mesh.rs. That light looks the same on the screen at any hour, since eyes
// get used to it, only a little dimmer from out in the sun.

fn indoor_bright() -> f32 {
    return (0.96 + 0.06 * dusk_now()) / light.exposure;
}

// The colour of those lamps: white, with some of the warmth that walls and goods throw back.
const LAMPLIGHT = vec3f(1.0, 0.965, 0.900);

// What long lamps in a white ceiling throw onto something that faces `n`. The floor throws some of
// it back up, so that what looks down is darker, but never black.
fn tube_light(n: vec3f, share: f32) -> vec3f {
    return LAMPLIGHT * (0.74 + 0.24 * n.y) * share * PI * indoor_bright();
}

// What smooth things mirror there: the lamps overhead, white walls and a grey floor.
fn room_mirrored(ray: vec3f) -> vec3f {
    return room_glossed(ray, 0.0);
}

// The same for a surface of any roughness. Rough ones see all of it at once.
fn room_glossed(ray: vec3f, roughness: f32) -> vec3f {
    let spread = 0.18 + 0.7 * roughness;
    let lamps = smoothstep(0.74 - spread, 0.74 + spread, ray.y) * 0.18 / spread;
    return LAMPLIGHT * (0.42 + 0.18 * ray.y + 2.2 * lamps) * indoor_bright();
}

// What a floor, a wall or a ceiling in there is like at a place: its colour, how rough it is, which way it leans
// along both directions of its picture, and how much of the room it mirrors.
struct Surface {
    colour: vec3f,
    roughness: f32,
    lean: vec2f,
    mirrors: f32,
}

// What tiles are like. All of it is in metres.
struct Tiles {
    side: f32,
    // Half of the joint between two of them, and how wide its rounded edge is.
    joint: f32,
    bevel: f32,
    // How far one may lie askew, how much their tones differ, and how much of them is flecks.
    askew: f32,
    tones: f32,
    flecks: f32,
    // How rough they are where nobody walks, and how much they mirror there.
    roughness: f32,
    mirrors: f32,
}

// What a paint in a room covers, as its second number says: a wall, or panels with grooves.
// These match `room` in mesh.rs.
const ROLLED = 4u;
const GROOVED = 6u;

// Polished granite, tiles of clay, concrete that was ground and sealed, boards of wood, and white tiles. A floor says
// which it has in the upper half of its first number. These match `floor` in mesh.rs.
const GRANITE = 0u;
const CLAY = 1u;
const SEALED = 2u;
const PLANKS = 3u;
const CERAMIC = 4u;

fn tiles_of(kind: u32) -> Tiles {
    if kind == CLAY {
        return Tiles(0.3, 0.0032, 0.011, 0.020, 0.34, 0.35, 0.42, 0.22);
    }
    if kind == SEALED {
        return Tiles(3.0, 0.0024, 0.004, 0.0, 0.05, 0.25, 0.26, 0.45);
    }
    if kind == CERAMIC {
        return Tiles(0.6, 0.0030, 0.004, 0.007, 0.09, 0.05, 0.12, 0.9);
    }
    return Tiles(0.6, 0.0016, 0.005, 0.010, 0.08, 1.0, 0.10, 0.85);
}

// The floor of a shop. `uv` counts metres from the middle of the front.
fn shop_floor(uv: vec2f, kind: u32, tint: vec3f, pixel: f32) -> Surface {
    let tiles = tiles_of(kind);
    let number = vec2i(floor(uv / tiles.side));
    let own = vec3f(hash(number), hash(number + 57), hash(number + 131));
    let within = (fract(uv / tiles.side) - 0.5) * tiles.side;
    let edge = 0.5 * tiles.side - abs(within);
    // Each was cut from another place of the stone, and some lie the other way round.
    let at = select(uv, uv.yx, own.x > 0.5) + own.yz * 23.0;
    let fine = 1.0 - smoothstep(0.0016, 0.0046, pixel);
    let some = 1.0 - smoothstep(0.005, 0.016, pixel);

    // Dark, brown and pale grains in it, softer and larger clouds between them. What is too small to be seen
    // leaves its mean.
    let dark = mix(0.13, smoothstep(0.62, 0.76, patches(at / 0.0031)), fine);
    let brown = mix(0.12, smoothstep(0.60, 0.84, 0.6 * patches(at / 0.0047 + 4.0) + 0.4 * patches(at.yx / 0.0083)), some);
    let pale = mix(0.14, 1.0 - smoothstep(0.20, 0.36, patches(at / 0.0042 + 9.0)), fine);
    let clouds = 0.6 * patches(at / 0.11) + 0.4 * patches(at / 0.46 + 5.0);
    var colour = tint * (1.0 + tiles.tones * (own.x - 0.5)) * (1.0 + mix(0.05, 0.20, tiles.flecks) * (clouds - 0.5));
    if kind == CERAMIC {
        // Faint streaks along each tile, as of pale wood or marble.
        colour *= 1.0 - 0.07 * smoothstep(0.48, 0.86, patches(at * vec2f(2.6, 31.0))) * some;
    }
    colour *= vec3f(1.0) - tiles.flecks * (0.46 * dark + vec3f(0.14, 0.20, 0.27) * brown - 0.15 * pale);

    // Feet make it dull where many of them go, and rubber leaves dark streaks.
    let trodden = 0.6 * patches(uv / 1.35 + 3.0) + 0.4 * patches(uv / 0.38);
    let film = smoothstep(0.36, 0.74, trodden);
    let slanting = vec2f(dot(uv, vec2f(0.8, 0.6)), dot(uv, vec2f(-0.6, 0.8)));
    let streak = smoothstep(0.80, 0.95, patches(slanting * vec2f(3.4, 52.0))) * smoothstep(0.60, 0.86, patches(uv * 1.9 + 11.0)) * some;
    colour *= (1.0 - 0.07 * film) * (1.0 - 0.32 * streak);

    // The joints hold dirt. From afar each covers only a part of a pixel.
    let wide = max(pixel, 0.0009);
    let joint = (1.0 - smoothstep(tiles.joint, tiles.joint + wide, min(edge.x, edge.y))) * min(2.0 * tiles.joint / wide, 1.0);
    let grout = mix(vec3f(0.10, 0.093, 0.080), tint, select(0.16, 0.0, kind == CERAMIC)) * (0.75 + 0.5 * patches(uv / 0.09 + 2.0));
    colour = mix(colour, grout, 0.92 * joint);

    // Its edges are rounded, it lies a little askew, and nothing that was ground is quite flat. So the lamps that it
    // mirrors break at every joint.
    let rounded = (vec2f(1.0) - smoothstep(vec2f(0.0), vec2f(tiles.bevel), edge)) * (1.0 - smoothstep(0.4, 1.6, pixel / tiles.bevel));
    let waves = patches_and_slope(at / 0.24).yz * 0.0032;
    var lean = 0.32 * rounded * sign(within) + (own.yz - 0.5) * tiles.askew + waves;
    if kind == CLAY {
        // Pressed by hand.
        lean += patches_and_slope(at / 0.037).yz * 0.016 * some;
    }
    let rough = tiles.roughness + 0.16 * film + 0.25 * streak;
    return Surface(colour, mix(rough, 0.95, joint), vec2f(lean.x, -lean.y), tiles.mirrors * (1.0 - 0.55 * film) * (1.0 - joint));
}

// Boards of oak that run into the room, 15 cm wide. Each comes from another tree, and they end at different places.
fn plank_floor(uv: vec2f, tint: vec3f, pixel: f32) -> Surface {
    let size = vec2f(0.15, 1.9);
    let row = i32(floor(uv.x / size.x));
    let at = vec2f(uv.x, uv.y + size.y * hash(vec2i(row, 3)));
    let number = vec2i(floor(at / size));
    let own = vec3f(hash(number), hash(number + 57), hash(number + 131));
    let within = (fract(at / size) - 0.5) * size;
    let edge = 0.5 * size - abs(within);
    let fine = 1.0 - smoothstep(0.0009, 0.0036, pixel);
    let some = 1.0 - smoothstep(0.004, 0.014, pixel);

    // Its grain runs along it, bends around knots, and has dark pores in it.
    let p = within + own.yz * 19.0;
    let bent = p.x + 0.030 * (patches(p * vec2f(7.0, 1.3)) - 0.5) + 0.006 * (patches(p * vec2f(31.0, 5.0)) - 0.5);
    let rings = mix(0.5, patches(vec2f(bent * 118.0, p.y * 1.1)), some);
    let hairs = mix(0.5, patches(vec2f(bent * 560.0, p.y * 7.0)), fine);
    let pores = smoothstep(0.70, 0.90, patches(vec2f(bent * 760.0, p.y * 31.0))) * fine;
    let tone = 0.80 + 0.30 * own.x + 0.10 * (patches(p * vec2f(3.0, 0.9)) - 0.5);
    var colour = tint * tone * mix(vec3f(0.80, 0.74, 0.66), vec3f(1.12, 1.12, 1.10), 0.65 * rings + 0.35 * hairs);
    colour *= 1.0 - 0.38 * pores;

    // Feet have made it dull and a little paler where they go.
    let film = smoothstep(0.34, 0.74, 0.6 * patches(uv / 1.35 + 3.0) + 0.4 * patches(uv / 0.38));
    colour = mix(colour, vec3f(dot(colour, vec3f(0.33))), 0.10 * film);

    let wide = max(pixel, 0.0008);
    let joint = (1.0 - smoothstep(0.0011, 0.0011 + wide, min(edge.x, edge.y))) * min(0.0022 / wide, 1.0);
    colour *= 1.0 - 0.80 * joint;
    let rounded = (vec2f(1.0) - smoothstep(vec2f(0.0), vec2f(0.0045), edge)) * (1.0 - smoothstep(0.4, 1.6, pixel / 0.0045));
    let lean = 0.26 * rounded * sign(within) + vec2f(within.x / size.x * 0.010 + (hairs - 0.5) * 0.035 * fine, (own.z - 0.5) * 0.006);
    return Surface(colour, mix(0.30 + 0.20 * film + 0.12 * (1.0 - rings), 0.95, joint), vec2f(lean.x, -lean.y), 0.42 * (1.0 - 0.5 * film) * (1.0 - joint));
}

// A plastered wall that was painted with a roller. `uv` counts metres along it, and from its floor downwards. `kind` says
// whether it is in a home, and whether its lower part has a darker tone, as many walls have it that hands and shoulders
// touch. That matches `room` in mesh.rs.
fn rolled_wall(uv: vec2f, tint: vec3f, roughness: f32, kind: u32, pixel: f32) -> Surface {
    const BAND = 1.06;
    let high = -uv.y;
    let at_home = (kind & 1u) != 0u;
    let fine = 1.0 - smoothstep(0.0013, 0.0045, pixel);
    // The skin of the paint, and where whoever has plastered it began anew.
    let skin = patches_and_slope(uv / 0.0042).yz * 0.030 * fine;
    let uneven = patches_and_slope(uv / vec2f(0.46, 0.33)).yz * 0.006;
    // Shoes, trolleys and cartons touch it below.
    let touched = (1.0 - smoothstep(0.06, 0.62, high)) * smoothstep(0.62, 0.88, patches(uv * vec2f(6.0, 27.0)))
        * smoothstep(0.35, 0.7, patches(uv * 1.3 + 4.0)) * select(1.0, 0.2, at_home);
    let hands = smoothstep(0.55, 0.85, patches(uv / 0.55 + 8.0)) * smoothstep(0.5, 1.0, high) * (1.0 - smoothstep(1.2, 1.7, high));
    let tone = 0.93 + 0.12 * patches(uv / vec2f(1.3, 0.9));
    var paint = tint;
    if (kind & 2u) != 0u {
        let lower = max(mix(vec3f(dot(tint, vec3f(0.2126, 0.7152, 0.0722))), tint, 1.7), vec3f(0.02)) * vec3f(0.50, 0.49, 0.46);
        let edge = max(pixel, 0.002);
        paint = mix(lower, tint, smoothstep(BAND - 0.5 * edge, BAND + 0.5 * edge, high));
        // A thin line of a brush where both meet.
        paint *= 1.0 - 0.62 * (1.0 - smoothstep(0.009, 0.009 + edge, abs(high - BAND))) * min(0.018 / edge, 1.0);
    }
    let colour = paint * tone * (vec3f(1.0) - 0.34 * touched - vec3f(0.03, 0.04, 0.06) * hands);
    let lean = skin + uneven;
    return Surface(colour, roughness, vec2f(lean.x, -lean.y), 0.0);
}

// Panels with a groove every ten centimetres, into which one hooks whatever carries the goods.
fn grooved_panels(uv: vec2f, tint: vec3f, roughness: f32, pixel: f32) -> Surface {
    let high = -uv.y;
    let row = fract(high / 0.1) * 0.1;
    let blur = max(pixel, 0.0012);
    let groove = smoothstep(0.0, blur, row) * (1.0 - smoothstep(0.012, 0.012 + blur, row));
    // The lower lip catches the light, and below the upper one it is dark.
    let lip = (1.0 - smoothstep(0.0, 0.004 + blur, abs(row - 0.0985))) / (1.0 + 60.0 * pixel);
    let sheet = floor(uv.x / 1.2);
    let seam = (1.0 - smoothstep(0.0012, 0.0012 + blur, (0.5 - abs(fract(uv.x / 1.2) - 0.5)) * 1.2)) * min(0.0024 / blur, 1.0);
    let tone = 0.965 + 0.05 * hash(vec2i(i32(sheet), 7)) + 0.03 * patches(uv / 0.6);
    var colour = tint * tone * (1.0 - 0.80 * groove) * (1.0 + 0.10 * lip);
    colour *= 1.0 - 0.45 * seam;
    return Surface(colour, mix(roughness, 0.9, groove), vec2f(0.0, 0.35 * lip), 0.0);
}

// How bright what such a floor mirrors is at a place: the lamps in the ceiling, 2.95 m above it.
// `ray` runs away from it, along both directions of `uv` and up. `room` says how many rows of
// lamps there are, and in decimetres half of the width and the depth of the room. The lamps are panels in a ceiling of
// boards, or thin lines that run into the room: see `floor::LINES` in mesh.rs and `Shop::ceiling` in room.rs.
fn ceiling_mirrored(uv: vec2f, ray: vec3f, room: vec3u, roughness: f32) -> vec3f {
    let far = 2.95 / max(ray.y, 0.02);
    let at = uv + ray.xz * far;
    let soft = 0.02 + (0.008 + 0.16 * roughness * roughness) * far;
    let lines = (room.x & 8u) != 0u;
    let apart = select(vec2f(2.4, 1.8), vec2f(1.8, 3.0), lines);
    let half = select(vec2f(0.3, 0.6), vec2f(0.03, 1.22), lines);
    let row = at.x / apart.x + select(0.5, 0.0, (room.x & 1u) == 1u);
    let across = abs(fract(row + 0.5) - 0.5) * apart.x;
    let along = abs(fract((at.y - select(1.2, 1.8, lines)) / apart.y + 0.5) - 0.5) * apart.y;
    // A lamp that is wider than sharp gets darker.
    let thin = 2.0 * half.x / max(2.0 * half.x, 1.3 * soft) * select(1.0, 3.2, lines);
    let lamp = (1.0 - smoothstep(half.x - soft, half.x + soft, across)) * (1.0 - smoothstep(half.y - soft, half.y + soft, along)) * thin;
    let inside = abs(at.x) < 0.1 * f32(room.y) && at.y > 0.0 && at.y < 0.1 * f32(room.z);
    return LAMPLIGHT * select(0.45, 0.55 + 2.8 * lamp, inside && room.x > 0u) * indoor_bright();
}
