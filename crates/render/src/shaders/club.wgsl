// The night club: old walls, wood, brass and bottles in the light that Blender worked out
// for its lamps. Matches club.rs, and club.rs in studio-assets.

struct ClubStuff {
    // The stack and the layer of its colours, and those of its surface, or less than 0.
    pictures: vec4f,
    // Its kind, how rough it is and how much of a metal, less than 0 if its picture says
    // so, and how deep its relief is.
    nature: vec4f,
}

// A lamp that shows in what is polished: where it is, how large, how bright, and which way
// it shines, with the cosine of how far to the side.
struct Bulb {
    at: vec4f,
    light: vec4f,
    way: vec4f,
}

// The box that the walls of a room make, and from where its picture was taken.
struct ClubRoom {
    low: vec4f,
    high: vec4f,
    eye: vec4f,
}

// The same numbers as in light.wgsl, which shadow passes do not have.
@group(3) @binding(0) var<uniform> stands: Club;
@group(3) @binding(1) var<uniform> stuffs: array<ClubStuff, 256>;
// The strongest lamps of every room, BULBS for each.
@group(3) @binding(2) var<storage, read> bulbs: array<Bulb>;
@group(3) @binding(3) var large_colours: texture_2d_array<f32>;
@group(3) @binding(4) var small_colours: texture_2d_array<f32>;
@group(3) @binding(5) var large_surfaces: texture_2d_array<f32>;
@group(3) @binding(6) var small_surfaces: texture_2d_array<f32>;
@group(3) @binding(7) var lamp_map: texture_2d<f32>;
@group(3) @binding(8) var other_map: texture_2d<f32>;
@group(3) @binding(9) var picture_sampler: sampler;
// What one sees all around from the middle of each room: see scripts/club/rooms.py.
@group(3) @binding(10) var surroundings_of: texture_2d_array<f32>;
@group(3) @binding(11) var<uniform> rooms: array<ClubRoom, 11>;

const PLAIN = 0u;
const HOLES = 1u;
const GLOWS = 2u;
const GLASS = 3u;
const VELVET = 4u;
const MIRROR = 5u;
const SCREEN = 6u;
const WATER = 7u;

const BULBS = 12u;
const HALL = 5u;

struct ClubCorner {
    @location(0) position: vec3f,
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    // Its place in the light map, or the root of the light of the lamps.
    @location(3) light: vec4f,
    // The roots of how much it sees of the sky and of both washes, and 1 if all of this is
    // its own light instead of the map's.
    @location(4) wash: vec4f,
    // Its material, its room, how many times brighter it is than its tint, and how loose.
    @location(5) look: vec4u,
    @location(6) tint: vec4f,
}

struct ClubVaryings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) own: vec3f,
    @location(2) normal: vec3f,
    @location(3) uv: vec2f,
    @location(4) light: vec3f,
    @location(5) wash: vec3f,
    @location(6) tint: vec3f,
    // Its material, its room, and whether its light is in the map.
    @location(7) @interpolate(flat) look: vec3u,
}

fn out_of_club(own: vec3f) -> vec3f {
    return stands.origin.xyz + stands.right.xyz * own.x + vec3f(0.0, own.y, 0.0) + stands.into.xyz * own.z;
}

@vertex
fn stand(corner: ClubCorner) -> ClubVaryings {
    var out: ClubVaryings;
    // Flames sway, the more the further up, each in its own time.
    let loose = f32(corner.look.w) / 255.0;
    let time = frame.time + 7.3 * corner.position.x + 4.1 * corner.position.z;
    let sway = vec3f(sin(2.3 * time) + 0.5 * sin(7.9 * time), 0.6 * sin(5.1 * time), sin(1.9 * time + 1.0) + 0.5 * sin(6.7 * time));
    out.own = corner.position + 0.0028 * loose * loose * sway;
    out.world = out_of_club(out.own);
    out.position = frame.view_projection * vec4f(out.world, 1.0);
    out.normal = corner.normal.xyz;
    out.uv = corner.uv;
    let mapped = corner.wash.w < 0.5;
    out.light = select(16.0 * corner.light.xyz * corner.light.xyz, corner.light.xyz, mapped);
    out.wash = vec3f(1.0, 4.0, 4.0) * corner.wash.xyz * corner.wash.xyz;
    out.tint = corner.tint.rgb * exp2(4.0 * f32(corner.look.z) / 255.0);
    out.look = vec3u(corner.look.x, corner.look.y, select(0u, 1u, mapped));
    return out;
}

@vertex
fn stand_shadow(corner: ClubCorner, @builtin(instance_index) cascade: u32) -> @builtin(position) vec4f {
    return frame.cascades[cascade].matrix * vec4f(out_of_club(corner.position), 1.0);
}

struct Found {
    colour: vec4f,
    // Its slope along the picture, how rough it is, and how much of a metal.
    surface: vec4f,
}

fn found(it: ClubStuff, uv: vec2f, dx: vec2f, dy: vec2f) -> Found {
    var out = Found(vec4f(1.0), vec4f(0.0, 0.0, it.nature.y, max(it.nature.z, 0.0)));
    if it.pictures.x < 0.0 {
        return out;
    }
    let layer = i32(it.pictures.y + 0.5);
    if it.pictures.x < 0.5 {
        out.colour = textureSampleGrad(large_colours, picture_sampler, uv, layer, dx, dy);
    } else {
        out.colour = textureSampleGrad(small_colours, picture_sampler, uv, layer, dx, dy);
    }
    let below = i32(it.pictures.w + 0.5);
    var surface: vec4f;
    if it.pictures.z < 2.5 {
        surface = textureSampleGrad(large_surfaces, picture_sampler, uv, below, dx, dy);
    } else {
        surface = textureSampleGrad(small_surfaces, picture_sampler, uv, below, dx, dy);
    }
    let metal = select(it.nature.z, surface.w, it.nature.z < 0.0);
    out.surface = vec4f((surface.xy * 2.0 - 1.0) * it.nature.w, clamp(surface.z * it.nature.y, 0.045, 1.0), metal);
    return out;
}

// Which way a relief faces, from how its picture lies on the screen (Schüler 2013).
fn embossed(n: vec3f, px: vec3f, py: vec3f, dx: vec2f, dy: vec2f, slope: vec2f) -> vec3f {
    let up = cross(n, py);
    let side = cross(px, n);
    let t = up * dx.x + side * dy.x;
    let b = up * dx.y + side * dy.y;
    let size = max(dot(t, t), dot(b, b));
    if size < 1e-20 {
        return n;
    }
    let scale = inverseSqrt(size);
    let z = sqrt(max(1.0 - dot(slope, slope), 0.04));
    return normalize(t * (scale * slope.x) + b * (scale * slope.y) + n * z);
}

fn grey(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

// How much a surface mirrors, seen along `view` (Karis 2014).
fn mirrors(base: vec3f, rough: f32, facing: f32) -> vec3f {
    let r = rough * vec4f(-1.0, -0.0275, -0.572, 0.022) + vec4f(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * facing)) * r.x + r.y;
    let two = vec2f(-1.04, 1.04) * a + r.zw;
    return base * two.x + two.y;
}

// The gloss of one lamp (GGX).
fn glint(n: vec3f, view: vec3f, way: vec3f, rough: f32, base: vec3f) -> vec3f {
    let lit = dot(n, way);
    if lit <= 0.0 {
        return vec3f(0.0);
    }
    let middle = normalize(view + way);
    let facing = max(dot(n, middle), 0.0);
    let toward_eye = max(dot(n, view), 0.05);
    let a = rough * rough;
    let spread = facing * facing * (a * a - 1.0) + 1.0;
    let hidden = mix(2.0 * lit * toward_eye, lit + toward_eye, a);
    let rim = base + (1.0 - base) * pow(1.0 - max(dot(view, middle), 0.0), 5.0);
    return rim * (a * a / (PI * spread * spread) * 0.5 / max(hidden, 0.01) * lit);
}

// What is polished shows the lamps of its room.
fn glints(own: vec3f, n: vec3f, view: vec3f, rough: f32, base: vec3f, room: u32) -> vec3f {
    var sum = vec3f(0.0);
    for (var i = room * BULBS; i < (room + 1u) * BULBS; i++) {
        let bulb = bulbs[i];
        let offset = bulb.at.xyz - own;
        let away = dot(offset, offset);
        let near = max(away, 0.04);
        let aimed = dot(offset, bulb.way.xyz) * -inverseSqrt(near);
        let light = bulb.light.rgb / near * smoothstep(bulb.way.w, mix(bulb.way.w, 1.0, 0.4), aimed);
        if max(light.r, light.g) < 0.02 {
            continue;
        }
        // A lamp has a size, which widens its reflection.
        let wide = clamp(rough + 0.35 * bulb.at.w * inverseSqrt(near), 0.06, 1.0);
        let gain = (rough * rough) / (wide * wide);
        sum += light * min(glint(n, view, offset * inverseSqrt(max(away, 1e-6)), wide, base), vec3f(24.0)) * max(gain, 0.05);
    }
    return sum;
}

// What one sees of a room from a place in it along `ray`, sharp or washed out, as if all of
// it were painted onto its walls. Alpha is 0 where the sky begins.
fn around(own: vec3f, ray: vec3f, rough: f32, room: u32) -> vec4f {
    let it = rooms[room];
    let within = clamp(own, it.low.xyz + 0.02, it.high.xyz - 0.02);
    let safe = select(ray, vec3f(1e-4), abs(ray) < vec3f(1e-4));
    let far = (select(it.low.xyz, it.high.xyz, safe > vec3f(0.0)) - within) / safe;
    let hit = normalize(within + ray * min(far.x, min(far.y, far.z)) - it.eye.xyz);
    let level = 5.0 * pow(rough, 0.6667);
    let edge = 0.5 * exp2(level) / 256.0;
    let uv = vec2f(0.5 - atan2(hit.z, hit.x) / (2.0 * PI), clamp(acos(clamp(hit.y, -1.0, 1.0)) / PI, edge, 1.0 - edge));
    return textureSampleLevel(surroundings_of, picture_sampler, uv, room, level) * vec4f(8.0, 8.0, 8.0, 1.0);
}

// The same, as bright and in the colours that the light has right here. `usual` is what
// something matt sees that way.
fn mirrored_room(own: vec3f, ray: vec3f, rough: f32, room: u32, usual: vec3f) -> vec4f {
    let sharp = around(own, ray, rough, room);
    let washed = around(own, ray, 1.0, room);
    return vec4f(sharp.rgb * clamp((usual + 0.006) / (washed.rgb + 0.006), vec3f(0.4), vec3f(3.0)), sharp.a);
}

// Small waves that run over a pond, as far as a pixel of this size can show them.
fn ripples(p: vec2f, time: f32, pixel: f32) -> vec2f {
    var slope = vec2f(0.0);
    var way = vec2f(1.0, 0.0);
    var long = 5.3;
    for (var i = 0; i < 9; i++) {
        let bends = 0.7 * sin(dot(way.yx, p) * long * 0.31 + f32(i));
        slope += way * cos(dot(way, p) * long + bends + time * sqrt(long) * 1.6 + f32(i) * 1.7) * exp(-pow(long * pixel * 0.7, 2.0));
        way = vec2f(way.x * 0.362 - way.y * 0.932, way.x * 0.932 + way.y * 0.362);
        long *= 1.37;
    }
    return slope * 0.017;
}

struct Shown {
    colour: vec3f,
    // Whether it comes out of an old projector.
    old: bool,
}

// What a screen shows. Its sheet has pictures side by side and one above the other. Either
// they are a film that goes with the beat of the music, or numbers that count down, one a
// second: then the film follows, which is the next material.
fn on_screen(number: u32, uv: vec2f, dx: vec2f, dy: vec2f) -> Shown {
    let time = club.into.w;
    var it = stuffs[number];
    let old = it.nature.w < 0.5;
    var at = uv;
    var picture = floor(time % 40.0);
    if old {
        // The strip of film never lies quite still.
        let shot = floor(time * 18.0);
        at += (vec2f(club_luck(shot), club_luck(shot + 7.3)) - 0.5) * vec2f(0.003, 0.006);
    }
    if !old || picture >= it.nature.y * it.nature.z {
        if old {
            it = stuffs[number + 1u];
        }
        // Four beats, and it starts over.
        let sheet = it.nature.y * it.nature.z;
        picture = floor(fract((club.party.z + club.party.y) * it.nature.w / sheet) * sheet);
    }
    let sheet = it.nature.yz;
    let cell = vec2f(picture % sheet.x, floor(picture / sheet.x));
    // Never quite at the border, where another picture begins.
    let safe = clamp(at, vec2f(0.012), vec2f(0.988));
    return Shown(found(it, (cell + safe) / sheet, dx / sheet, dy / sheet).colour.rgb, old);
}

struct Standing {
    seen: vec3f,
    // Of the sky.
    share: f32,
    shine: f32,
}

fn shaded(in: ClubVaryings, front: bool, it: ClubStuff, kind: u32, here: Found, px: vec3f, py: vec3f, dx: vec2f, dy: vec2f, view: vec3f, away: f32) -> Standing {
    let room = in.look.y;
    var n = normalize(in.normal);
    let own_view = turned_into_club(view);
    if kind == HOLES && !front {
        n = -n;
    }
    // Smooth shading must not turn a surface away from whoever sees it.
    let turned_away = dot(n, own_view);
    if turned_away < 0.0 {
        n = normalize(n - own_view * (turned_away - 0.02));
    }
    var relief = embossed(n, turned_into_club(px), turned_into_club(py), dx, dy, here.surface.xy);
    if kind == WATER {
        let slope = ripples(in.own.xz, club.into.w, max(length(px), length(py)));
        relief = normalize(vec3f(slope.x, 1.0, slope.y));
    }
    var lamps = in.light;
    var wash = in.wash;
    if in.look.z == 1u {
        lamps = textureSampleLevel(lamp_map, smooth_sampler, in.light.xy, 0.0).rgb;
        let others = textureSampleLevel(other_map, smooth_sampler, in.light.xy, 0.0).rgb;
        wash = vec3f(1.0, 4.0, 4.0) * others * others;
    }
    let outside = smoothstep(0.03, 0.3, wash.x);
    lamps *= mix(1.0, 1.0 - 0.7 * club.right.w, outside);
    // Right next to a lamp it is so bright that every colour would become white.
    let glare = max(grey(lamps) - 1.0, 0.0);
    lamps *= (1.0 + glare / (1.0 + 0.7 * glare)) / (1.0 + glare);
    var light_here = lamps + wash.y * club.wash[0].rgb + wash.z * club.wash[1].rgb;
    // The relief is lit from where most of the light in the air comes from.
    feel(in.own + n * 0.3);
    let usual = grey(lamplight(n)) + 0.01;
    let ratio = clamp((grey(lamplight(relief)) + 0.01) / usual, 0.5, 1.7);
    var direct = vec3f(0.0);
    if room == HALL {
        direct = party_spots(in.own, relief);
    }
    var colour = here.colour.rgb * in.tint;
    let rough = here.surface.z;
    let metal = select(here.surface.w, 1.0, kind == MIRROR);
    let facing = max(dot(relief, own_view), 0.03);
    if kind == VELVET {
        // The pile shows its colour where one looks along it.
        colour *= 0.55 + 1.9 * pow(1.0 - facing, 2.0);
    }
    let base = mix(vec3f(0.04), colour, metal);
    let matt = colour * (1.0 - metal);
    var seen = matt * (light_here * ratio + direct);
    // What it mirrors: the room as it is around there, darker in corners.
    let ray = reflect(-own_view, relief);
    let hidden = clamp((grey(light_here) + 0.01) / usual, 0.0, 1.25);
    let glossy = mirrors(base, rough, facing);
    let washed = lamplight(ray);
    let shown = mirrored_room(in.own, ray, rough, room, washed);
    seen += glossy * mix(shown.rgb, washed * mix(1.0, 0.6, rough), smoothstep(0.55, 0.9, rough)) * hidden;
    seen += glints(in.own, relief, own_view, max(rough, 0.09), base, room) * min(hidden, 1.0);
    seen /= light.exposure;
    // The sky and the sun, where they get in.
    if wash.x > 0.004 {
        let world_n = normalize(stands.right.xyz * relief.x + vec3f(0.0, relief.y, 0.0) + stands.into.xyz * relief.z);
        seen += matt / PI * surroundings(world_n, 1.0) * wash.x;
        // By day what it mirrors is lit by the sky too.
        let open = mix(1.0 - shown.a, max(open_sky(ray), 0.3 * wash.x), smoothstep(0.55, 0.9, rough));
        let mirrored = reflect(-view, world_n);
        seen += glossy * skylight(normalize(mirrored + vec3f(0.0, 0.05, 0.0))) / PI * open;
        seen += glossy * shown.a * 0.16 * wash.x * skylight(vec3f(0.0, 1.0, 0.0)) / PI;
        let toward_sun = dot(world_n, frame.sun);
        if toward_sun > 0.0 && wash.x > 0.02 {
            let lit = sun_reaches(in.world, normalize(stands.right.xyz * n.x + vec3f(0.0, n.y, 0.0) + stands.into.xyz * n.z)) * smoothstep(0.02, 0.10, wash.x);
            let gloss = glint(world_n, view, frame.sun, max(rough, 0.12), base) / max(toward_sun, 0.05);
            seen += light.sun * toward_sun * lit * (matt / PI + gloss);
        } else if toward_sun < 0.0 && kind == HOLES && wash.x > 0.02 {
            // Leaves glow with the sun behind them.
            seen += light.sun * -toward_sun * sun_reaches(in.world, -world_n) * matt / PI * vec3f(0.5, 0.62, 0.18);
        }
    }
    return Standing(seen, wash.x, wet_reflection(rough + 0.10 * metal, vec3f(relief.x, relief.y, relief.z), own_view));
}

fn place_on_screen(world: vec3f) -> vec2f {
    let clip = frame.view_projection * vec4f(world, 1.0);
    return clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
}

fn club_pixel(in: ClubVaryings, front: bool, cut: bool) -> vec4f {
    let px = dpdx(in.world);
    let py = dpdy(in.world);
    let dx = dpdx(in.uv);
    let dy = dpdy(in.uv);
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    let it = stuffs[in.look.x];
    let kind = u32(it.nature.x + 0.5);
    if kind == SCREEN {
        // Lines, a little flicker, and glass in front of it. A projector has scratches instead.
        let what = on_screen(in.look.x, in.uv, dx, dy);
        let luck = club_luck(floor(club.into.w * 24.0) + f32(in.look.y));
        var shows = what.colour * in.tint * 1.7;
        if what.old {
            let grey = dot(shows, vec3f(0.30, 0.59, 0.11));
            let scratch = smoothstep(0.0016, 0.0, abs(in.uv.x - 0.15 - 0.7 * luck)) * step(0.55, club_luck(luck * 31.0));
            let edge = in.uv * (1.0 - in.uv);
            shows = mix(shows, vec3f(1.10, 0.98, 0.76) * grey, 0.6) * (0.86 + 0.14 * luck) * (1.0 + 0.5 * scratch);
            shows *= smoothstep(-0.03, 0.09, edge.x * edge.y * 4.0);
        } else {
            shows *= (0.86 + 0.14 * sin(in.uv.y * 520.0)) * (0.94 + 0.06 * luck);
        }
        return vec4f(through_air(shows / light.exposure, place_on_screen(in.world), away) * light.exposure, 1.0);
    }
    var here = found(it, in.uv, dx, dy);
    if cut && here.colour.a < 0.5 {
        discard;
    }
    if kind == GLOWS {
        // A shade is brightest where one looks straight into it.
        let facing = abs(dot(normalize(in.normal), turned_into_club(view)));
        let seen = here.colour.rgb * in.tint * (0.42 + 0.78 * facing);
        return vec4f(through_air(seen / light.exposure, place_on_screen(in.world), away) * light.exposure, 1.0);
    }
    let it_is = shaded(in, front, it, kind, here, px, py, dx, dy, view, away);
    let finished = through_air(it_is.seen, place_on_screen(in.world), away) * light.exposure;
    return vec4f(finished, 1.0 + select(0.0, it_is.shine, sky_engine() && !cut));
}

@fragment
fn shade_club(in: ClubVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return club_pixel(in, front, false);
}

@fragment
fn shade_leaves(in: ClubVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return club_pixel(in, front, true);
}

// Glass lies over what is behind it. The colour is already multiplied with how much of
// that it covers. `strong` says how much of its own colour one sees.
fn glass_pixel(in: ClubVaryings, rough: f32, strong: f32) -> vec4f {
    let offset = frame.eye - in.world;
    let away = length(offset);
    let own_view = turned_into_club(offset / away);
    var n = normalize(in.normal);
    if dot(n, own_view) < 0.0 {
        n = -n;
    }
    feel(in.own + n * 0.3);
    let facing = max(dot(n, own_view), 0.04);
    let rim = 0.04 + 0.96 * pow(1.0 - facing, 5.0);
    let ray = reflect(-own_view, n);
    var seen = mirrored_room(in.own, ray, 0.08, in.look.y, lamplight(ray)).rgb * rim * 1.3;
    seen += glints(in.own, n, own_view, max(rough, 0.08), vec3f(0.04), in.look.y);
    seen += open_sky(ray) * skylight(vec3f(0.0, 1.0, 0.0)) / PI * light.exposure * rim;
    // The thicker the glass one looks through, the more of its colour one sees.
    let body = (0.10 + 0.32 * pow(1.0 - facing, 2.0)) * strong;
    let bent = normalize(-own_view - n * 0.35);
    seen += in.tint * mirrored_room(in.own, bent, 0.3, in.look.y, lamplight(-own_view)).rgb * body;
    return vec4f(seen, clamp(rim + body * 0.55, 0.0, 1.0));
}

@fragment
fn shade_glass(in: ClubVaryings) -> @location(0) vec4f {
    let it = stuffs[in.look.x];
    return glass_pixel(in, it.nature.y, it.nature.w);
}

// What people hold in their hands. Matches `Corner` and `Thing` in glasses.rs.
struct HeldCorner {
    @location(0) position: vec3f,
    // Which way it faces, and how much of a metal it is, or -1 for something to drink.
    @location(1) normal: vec4f,
    // The root of its colour, and how rough it is.
    @location(2) tint: vec4f,
    // The rows of what takes it into the world, and its room.
    @location(3) x: vec4f,
    @location(4) y: vec4f,
    @location(5) z: vec4f,
    @location(6) room: u32,
}

// From the world into the club's own axes. The numbers in light.wgsl are only there for
// pixels.
fn turned_into_stand(way: vec3f) -> vec3f {
    return vec3f(dot(way, stands.right.xyz), way.y, dot(way, stands.into.xyz));
}

@vertex
fn hold(corner: HeldCorner) -> ClubVaryings {
    var out: ClubVaryings;
    let at = vec4f(corner.position, 1.0);
    let way = corner.normal.xyz;
    out.world = vec3f(dot(corner.x, at), dot(corner.y, at), dot(corner.z, at));
    out.own = turned_into_stand(out.world - stands.origin.xyz);
    out.position = frame.view_projection * vec4f(out.world, 1.0);
    out.normal = turned_into_stand(vec3f(dot(corner.x.xyz, way), dot(corner.y.xyz, way), dot(corner.z.xyz, way)));
    out.uv = vec2f(corner.tint.a, corner.normal.w);
    out.tint = corner.tint.rgb * corner.tint.rgb;
    out.look = vec3u(0u, corner.room, 0u);
    return out;
}

fn held_pixel(in: ClubVaryings) -> vec4f {
    let offset = frame.eye - in.world;
    let away = length(offset);
    let n = normalize(in.normal);
    let rough = in.uv.x;
    let metal = max(in.uv.y, 0.0);
    feel(in.own + n * 0.12);
    var it = in;
    it.light = lamplight(n);
    if in.uv.y < -0.5 {
        // Light comes into drinks from all sides.
        it.light = 0.8 * (it.light + lamplight(-n));
    }
    it.wash = vec3f(open_sky(n), 0.0, 0.0);
    let nature = ClubStuff(vec4f(-1.0), vec4f(0.0, rough, metal, 0.0));
    let here = Found(vec4f(1.0), vec4f(0.0, 0.0, rough, metal));
    let none = vec3f(0.0);
    let seen = shaded(it, true, nature, PLAIN, here, none, none, none.xy, none.xy, offset / away, away).seen;
    return vec4f(through_air(seen, place_on_screen(in.world), away) * light.exposure, 1.0);
}

@fragment
fn shade_held(in: ClubVaryings) -> @location(0) vec4f {
    return held_pixel(in);
}

@fragment
fn shade_held_mirrored(in: ClubVaryings) -> @location(0) vec4f {
    if !in_a_mirror(in.world) {
        discard;
    }
    return held_pixel(in) * MIRRORED;
}

@fragment
fn shade_held_glass(in: ClubVaryings) -> @location(0) vec4f {
    return glass_pixel(in, 0.05, 0.35);
}
