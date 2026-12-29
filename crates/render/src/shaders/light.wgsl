// The light that surfaces and the sky are drawn with.

struct Light {
    sun: vec3f,
    exposure: f32,
    // What level ground throws back. The last number is unused.
    ground: vec4f,
    sky: array<vec4f, 9>,
    // What the sun, or at night the moon, sheds on clouds and on the ice above them: when it
    // has set for us, it still shines up there.
    clouds: vec4f,
    ice: vec4f,
}

@group(2) @binding(0) var smooth_sampler: sampler;
@group(2) @binding(1) var transmittance_map: texture_2d<f32>;
@group(2) @binding(2) var sky_map: texture_2d<f32>;
@group(2) @binding(3) var air_map: texture_3d<f32>;
@group(2) @binding(4) var<uniform> light: Light;
@group(2) @binding(5) var shadow_maps: texture_depth_2d_array;
@group(2) @binding(6) var shadow_sampler: sampler_comparison;
// How thick the clouds are in front of the sun, seen from sea level. In Play it shows
// where they are instead: how high they reach, squared, and how thick the ice above is.
@group(2) @binding(7) var cloud_map: texture_2d<f32>;

// The night club that the camera is close to. Matches `ClubData` in club.rs.
struct Club {
    // Its own axes in the world: x to the right as seen from the street, y up, z inwards.
    // The last number of the first one is 1 once its light is known, that of the second
    // one says how bright the day is, and that of the third counts the seconds.
    origin: vec4f,
    right: vec4f,
    into: vec4f,
    // The grid of places in its air: the first one, how far they are apart, how many.
    low: vec4f,
    step: vec4f,
    count: vec4f,
    // What the lamps that wash over the dance floor shine with, in two groups.
    wash: array<vec4f, 2>,
    // Where the mirror ball hangs, how large it is, and how bright its spots are, how far
    // it has turned, how long the last beat is ago, and how many beats there were.
    ball: vec4f,
    party: vec4f,
    // The moving lamps: where they are, which way they shine, and in which colour. The
    // last one is the projector in the cinema. `way.w` is the cosine of how wide each is.
    heads: array<ClubHead, 7>,
    // The wall whose mirrors show people: which way it faces, to the right and inwards, how
    // far it is along that, and how many mirrors hang there. Then the middle of each along
    // the wall and upwards, and half of its size. See mirrors.rs.
    wall: vec4f,
    panes: array<vec4f, 3>,
}

struct ClubHead {
    at: vec4f,
    way: vec4f,
    colour: vec4f,
}

// The light in its air, which Blender worked out: six grids side by side, for what faces
// right, left, up, down, in and out. The second map has how much of the sky one sees
// there, and how much of each wash gets there, as roots.
@group(2) @binding(8) var club_lamps: texture_3d<f32>;
@group(2) @binding(9) var club_others: texture_3d<f32>;
@group(2) @binding(10) var<uniform> club: Club;
// Two pictures of all clouds, one of which slowly gives way to the other. See dome.wgsl.
@group(2) @binding(11) var cloud_dome: texture_2d_array<f32>;

// A lamp close to what the camera sees. Matches `Shining` in lamps.rs.
struct Shining {
    place: vec3f,
    reach: f32,
    colour: vec3f,
    // The cosines of its cone, where it ends and where it is as bright as it gets. Below -1.5
    // it shines all around.
    rim: f32,
    way: vec3f,
    core: f32,
    // Which of the maps below has its shadows, counted from 1, or 0 if it throws none.
    shade: u32,
}

// What a lamp sees that throws shadows. Matches `Shaded` in lamps.rs.
struct LampShade {
    matrix: mat4x4f,
    place: vec3f,
    // How wide a texel of its map is a metre away from it, in metres.
    texel: f32,
    // How much of its shadows is there, from 0 to 1, and how far away they end, in metres.
    dark: f32,
    far: f32,
    // How close to it its map begins, and how far the light comes from around its place, in metres.
    near: f32,
    broad: f32,
}

// All of them, and a grid over the ground whose squares know which of them reach into them:
// the bytes of a square are their numbers from 1 on, and then 0. Matches `Field` in lamps.rs.
struct LampField {
    corner: vec2f,
    cell: f32,
    count: u32,
    squares: array<vec4u, 4096>,
    lamps: array<Shining, 256>,
    shades: array<LampShade, 4>,
}

@group(2) @binding(12) var<storage, read> lamp_field: LampField;
// How far it is from each lamp that throws shadows to what it shines on.
@group(2) @binding(13) var lamp_maps: texture_depth_2d_array;

// What lamps shed on the place that is being drawn, and by how much more on what faces
// right, up and south. Only `under_lamps` changes them.
var<private> lamps_known: bool;
// Which way the place faces if it belongs to somebody, or else nothing.
var<private> lamps_face: vec3f;
var<private> lamps_shed: vec3f;
var<private> lamps_lean: mat3x3f;
// How much of the light of each lamp that throws shadows something keeps from that place, from
// 0 to 1.
var<private> lamps_hidden: array<f32, 4>;

fn lamps_near(world: vec3f) -> vec4u {
    if lamp_field.count == 0u {
        return vec4u(0u);
    }
    let square = floor((world.xz - lamp_field.corner) / lamp_field.cell);
    if any(square < vec2f(0.0)) || any(square > vec2f(63.0)) {
        return vec4u(0u);
    }
    return lamp_field.squares[u32(square.y) * 64u + u32(square.x)];
}

// How much of its light a lamp sheds over a distance, squared and as a share of its reach,
// on something that is `way` from it, seen from there.
fn sheds(lamp: Shining, share: f32, way: vec3f) -> f32 {
    let left = 1.0 - share * share;
    var light = left * left / (1.0 + 16.0 * share);
    if lamp.rim > -1.5 {
        light *= smoothstep(lamp.rim, lamp.core, -dot(way, lamp.way));
    }
    return light;
}

// How much of the light of a lamp gets past the body that somebody has. A small one, such as
// their phone, is so close to them that nothing of it gets around to their back.
fn gets_past(reach: f32, way: vec3f) -> f32 {
    if all(lamps_face == vec3f(0.0)) {
        return 1.0;
    }
    let edge = mix(vec2f(-0.10, 0.25), vec2f(-0.75, -0.45), smoothstep(2.5, 4.0, reach));
    return smoothstep(edge.x, edge.y, dot(lamps_face, way));
}

// The same for a whole wall of lamps, whose light gets around whatever is small and hangs close to
// it, such as wires: only what stands closer to the place than to the wall throws a shadow on it.
fn hidden_from_wall(map: u32, uv: vec2f, depth: f32, away: f32) -> f32 {
    let shade = lamp_field.shades[map];
    let at = uv * vec2f(textureDimensions(lamp_maps)) - 0.5;
    let corner = floor(at);
    var hidden = 0.0;
    for (var i = 0; i < 16; i++) {
        let texel = vec2f(f32(i & 3) - 1.0, f32(i >> 2u) - 1.0);
        let there = textureLoad(lamp_maps, vec2i(corner + texel), map, 0);
        if there < depth {
            let beside = max(1.0 - 0.5 * abs(corner + texel - at), vec2f(0.0));
            let around = shade.broad * (mix(1.0 / shade.near, 1.0 / shade.far, there) - 1.0 / away);
            hidden += 0.25 * beside.x * beside.y * (1.0 - smoothstep(0.04, 0.16, around));
        }
    }
    return hidden;
}

// How much of the light of a lamp something keeps from a place, from 0 to 1, as the map of
// what that lamp sees tells. `side` is which way the place faces, if it faces any. Where the
// lamp is `bright`, the edges of its shadows are worth a closer look.
fn hidden_from(map: u32, world: vec3f, side: vec3f, bright: bool) -> f32 {
    let shade = lamp_field.shades[map];
    let toward = shade.place - world;
    let away = length(toward);
    if away >= shade.far {
        return 0.0;
    }
    // Looking up a little off the surface keeps it from shading itself: on the side that the
    // camera sees, so that what faces away from the lamp is behind itself.
    var off = toward / away;
    if dot(side, side) > 0.0 {
        off = select(-side, side, dot(side, frame.eye - world) >= 0.0);
    }
    let at = shade.matrix * vec4f(world + off * (2.0 * shade.texel * away + 0.01), 1.0);
    if at.w <= 0.0 {
        return 0.0;
    }
    let spot = at.xyz / at.w;
    let border = max(abs(spot.x), abs(spot.y));
    if border >= 1.0 {
        return 0.0;
    }
    let uv = spot.xy * vec2f(0.5, -0.5) + 0.5;
    var lit = 0.0;
    if shade.broad > 0.0 {
        lit = 1.0 - hidden_from_wall(map, uv, spot.z, at.w);
    } else if bright {
        let step = vec2f(0.6 / f32(textureDimensions(lamp_maps).x));
        lit = 0.5 * textureSampleCompareLevel(lamp_maps, shadow_sampler, uv + step, map, spot.z)
            + 0.5 * textureSampleCompareLevel(lamp_maps, shadow_sampler, uv - step, map, spot.z);
    } else {
        lit = textureSampleCompareLevel(lamp_maps, shadow_sampler, uv, map, spot.z);
    }
    // Its shadows end softly where its map does, to the sides and far away, where little of
    // its light is left: so none of them is there all at once when the lamp comes closer.
    let kept = (1.0 - smoothstep(0.86, 1.0, border)) * (1.0 - smoothstep(0.7 * shade.far, shade.far, away));
    return (1.0 - lit) * shade.dark * kept;
}

// Has to be called first for whatever lamps shine on. `side` is which way it faces, or
// nothing for what hangs in the air.
fn under_lamps(world: vec3f, side: vec3f) {
    if lamps_known {
        return;
    }
    lamps_known = true;
    var near = lamps_near(world);
    if near.x == 0u {
        return;
    }
    // One bit for each map that was looked at: two lamps of a car share one.
    var looked = 0u;
    for (var i = 0u; i < 16u; i++) {
        let number = (near[i >> 2u] >> (8u * (i & 3u))) & 255u;
        if number == 0u {
            break;
        }
        // Most of what there is to know about one does not matter if it is too far away.
        let off = lamp_field.lamps[number - 1u].place - world;
        let reach = lamp_field.lamps[number - 1u].reach;
        let squared = max(dot(off, off), 1e-3);
        let share = squared / (reach * reach);
        if share < 1.0 {
            let lamp = lamp_field.lamps[number - 1u];
            let way = off * inverseSqrt(squared);
            var gets = sheds(lamp, share, way) * gets_past(reach, way);
            // Where hardly any of its light arrives, nobody sees whether something is in its way.
            if lamp.shade > 0u && gets > 0.02 {
                let map = lamp.shade - 1u;
                if (looked & (1u << map)) == 0u {
                    looked |= 1u << map;
                    lamps_hidden[map] = hidden_from(map, world, side, gets > 0.06);
                }
                gets *= 1.0 - lamps_hidden[map];
            }
            let colour = lamp.colour * gets;
            lamps_shed += colour;
            lamps_lean += mat3x3f(colour * way.x, colour * way.y, colour * way.z);
        }
    }
    // Only a few of them throw shadows, so their light is soft: what faces away from a lamp
    // gets nothing, but what it only grazes still a third. It fades towards the border of the grid.
    let off_centre = abs((world.xz - lamp_field.corner) / (32.0 * lamp_field.cell) - 1.0);
    let left = 1.0 - smoothstep(0.8, 1.0, max(off_centre.x, off_centre.y));
    let bright = (1.0 - indoors) * left / (3.0 * light.exposure);
    lamps_shed *= bright;
    lamps_lean *= 2.0 * bright;
}

// What lamps shed on a matt surface that faces `n`.
fn from_lamps(n: vec3f) -> vec3f {
    return max(lamps_shed + lamps_lean * n, vec3f(0.0));
}

// How lamps mirror themselves in something smooth.
fn lamp_gloss(world: vec3f, n: vec3f, view: vec3f, roughness: f32) -> vec3f {
    var near = lamps_near(world);
    if near.x == 0u {
        return vec3f(0.0);
    }
    let a = roughness * roughness;
    let toward_eye = max(dot(n, view), 0.05);
    var sum = vec3f(0.0);
    for (var i = 0u; i < 16u; i++) {
        let number = (near[i >> 2u] >> (8u * (i & 3u))) & 255u;
        if number == 0u {
            break;
        }
        let off = lamp_field.lamps[number - 1u].place - world;
        let reach = lamp_field.lamps[number - 1u].reach;
        let squared = max(dot(off, off), 1e-3);
        let share = squared / (reach * reach);
        let way = off * inverseSqrt(squared);
        let toward = dot(n, way);
        if share >= 1.0 || toward <= 0.0 {
            continue;
        }
        let lamp = lamp_field.lamps[number - 1u];
        let middle = normalize(view + way);
        let facing = max(dot(n, middle), 0.0);
        let spread = facing * facing * (a * a - 1.0) + 1.0;
        let hidden = mix(2.0 * toward * toward_eye, toward + toward_eye, a);
        let mirrored = 0.04 + 0.96 * pow(1.0 - max(dot(view, middle), 0.0), 5.0);
        let gloss = min(a * a / (PI * spread * spread) * 0.5 / max(hidden, 0.01), 60.0);
        var gets = sheds(lamp, share, way) * toward * gloss * mirrored;
        if lamp.shade > 0u {
            gets *= 1.0 - lamps_hidden[lamp.shade - 1u];
        }
        sum += lamp.colour * gets;
    }
    return sum * (1.0 - indoors) / light.exposure;
}

// How bright what shines by itself looks next to what does not: by day hardly, and at night
// as bright as a film shows a lamp, however dark it gets around it.
fn own_light() -> f32 {
    let around = dot(light.ground.rgb + skylight(vec3f(0.0, 1.0, 0.0)), vec3f(0.33)) * 0.6;
    let late = evening();
    if late <= 0.0 {
        return around;
    }
    return max(around, 0.55 * late / light.exposure);
}

// How far inside of the club the place is that is being drawn, from 0 to 1, what reaches
// it from six sides, and how much of the sky it sees there. Only `enter` changes them.
var<private> indoors: f32 = 0.0;
var<private> lamps_around: array<vec3f, 6>;
var<private> sky_around: array<f32, 6>;
var<private> spots_here: vec3f;

fn into_club(world: vec3f) -> vec3f {
    let offset = world - club.origin.xyz;
    return vec3f(dot(offset, club.right.xyz), offset.y, dot(offset, club.into.xyz));
}

fn turned_into_club(way: vec3f) -> vec3f {
    return vec3f(dot(way, club.right.xyz), way.y, dot(way, club.into.xyz));
}

// Whether a thing shows in one of the mirrors, with the eye as far behind them as the camera
// is in front.
fn in_a_mirror(world: vec3f) -> bool {
    let own = into_club(world);
    let eye = into_club(frame.eye);
    let faces = vec3f(club.wall.x, 0.0, club.wall.y);
    let before = dot(faces, own) - club.wall.z;
    let behind = dot(faces, eye) - club.wall.z;
    if before <= 0.0 || behind >= 0.0 {
        return false;
    }
    let on = mix(eye, own, behind / (behind - before));
    let at = vec2f(on.x * faces.z - on.z * faces.x, on.y);
    for (var i = 0; i < i32(club.wall.w); i++) {
        if all(abs(at - club.panes[i].xy) < club.panes[i].zw) {
            return true;
        }
    }
    return false;
}

// Old silver behind glass gives back this much of the light.
const MIRRORED = vec4f(0.73, 0.73, 0.72, 1.0);

// Finds out what reaches a place in the club's own axes from all sides.
fn feel(own: vec3f) {
    let count = club.count.xyz;
    let at = clamp((own - club.low.xyz) / club.step.xyz, vec3f(0.0), count - 1.0) + 0.5;
    for (var side = 0; side < 6; side++) {
        let uv = vec3f(at.x + f32(side) * count.x, at.yz) / vec3f(6.0 * count.x, count.yz);
        let others = textureSampleLevel(club_others, smooth_sampler, uv, 0.0).rgb;
        lamps_around[side] = textureSampleLevel(club_lamps, smooth_sampler, uv, 0.0).rgb
            + 4.0 * (others.y * others.y * club.wash[0].rgb + others.z * others.z * club.wash[1].rgb);
        sky_around[side] = others.x * others.x;
    }
}

// What lamps throw onto something that faces `n`, in the club's own axes: the brightness
// of white paper there, as the screen shows it.
fn lamplight(n: vec3f) -> vec3f {
    let share = n * n;
    return share.x * lamps_around[select(0, 1, n.x < 0.0)]
        + share.y * lamps_around[select(2, 3, n.y < 0.0)]
        + share.z * lamps_around[select(4, 5, n.z < 0.0)];
}

fn open_sky(n: vec3f) -> f32 {
    let share = n * n;
    return share.x * sky_around[select(0, 1, n.x < 0.0)]
        + share.y * sky_around[select(2, 3, n.y < 0.0)]
        + share.z * sky_around[select(4, 5, n.z < 0.0)];
}

fn club_luck(x: f32) -> f32 {
    return fract(sin(x * 127.1) * 43758.5453);
}

// The spots that a turning mirror ball throws around: one for each of its little mirrors.
fn mirror_ball_spots(own: vec3f, n: vec3f) -> vec3f {
    let offset = own - club.ball.xyz;
    let away = length(offset);
    let way = offset / away;
    // The gallery is in the way.
    if own.y < 4.4 && offset.y < 0.0 {
        let share = (4.7 - club.ball.y) / offset.y;
        let through = club.ball.xyz + offset * share;
        if through.z < 28.9 || through.x < -10.8 {
            return vec3f(0.0);
        }
    }
    let row = floor(asin(clamp(way.y, -1.0, 1.0)) * 7.0);
    let count = max(floor(44.0 * cos((row + 0.5) / 7.0)), 6.0);
    let turn = atan2(way.z, way.x) / 6.28318 + club.party.x + club_luck(row) * 0.7;
    let at = fract(turn) * count;
    let cell = floor(at);
    let luck = club_luck(row * 31.0 + cell);
    // Not every mirror sees one of the lamps.
    if luck > 0.5 {
        return vec3f(0.0);
    }
    let off = vec2f(fract(at) - 0.5, fract(asin(clamp(way.y, -1.0, 1.0)) * 7.0) - 0.5) - 0.2 * (vec2f(club_luck(luck), club_luck(luck + 3.0)) - 0.5);
    let spot = 1.0 - smoothstep(0.10, 0.17, length(off * vec2f(1.0, 0.85)));
    let hue = select(club.wash[1].rgb, vec3f(1.0, 0.72, 0.30), club_luck(luck + 7.0) < 0.75);
    let bright = club.ball.w * max(dot(n, -way), 0.0) * min(30.0 / (away * away), 2.0);
    return hue / max(dot(hue, vec3f(0.2126, 0.7152, 0.0722)), 0.15) * spot * bright;
}

// The round spots of the moving lamps on floors and people.
fn head_spots(own: vec3f, n: vec3f) -> vec3f {
    var sum = vec3f(0.0);
    for (var i = 0; i < 6; i++) {
        let head = &club.heads[i];
        let offset = own - (*head).at.xyz;
        let away = length(offset);
        let along = dot(offset / away, (*head).way.xyz);
        let inside = smoothstep((*head).way.w, mix((*head).way.w, 1.0, 0.45), along);
        sum += (*head).colour.rgb * inside * max(dot(n, -offset / away), 0.0) * 22.0 / (away * away + 6.0);
    }
    return sum;
}

// What moves over the dance floor. Matches the walls of the hall in scripts/club/plan.py.
fn party_spots(own: vec3f, n: vec3f) -> vec3f {
    if own.x < -13.6 || own.x > 6.8 || own.z < 26.0 || own.z > 42.6 {
        return vec3f(0.0);
    }
    return mirror_ball_spots(own, n) + head_spots(own, n);
}

// Has to be called first for whatever may stand in the club, such as people. From then on
// skylight, surroundings and sun_reaches know about its walls and lamps.
fn enter(world: vec3f, n: vec3f) {
    into_the_club(world, n);
    under_lamps(world, n);
}

fn into_the_club(world: vec3f, n: vec3f) {
    if club.origin.w < 0.5 {
        return;
    }
    let own = into_club(world);
    let at = (own - club.low.xyz) / club.step.xyz;
    let edge = min(at + 0.5, club.count.xyz - 0.5 - at);
    let inside = clamp(min(edge.x, min(edge.y, edge.z)), 0.0, 1.0);
    if inside <= 0.0 {
        return;
    }
    // Just in front of walls and floors, or their insides would count.
    feel(own + turned_into_club(n) * 0.25);
    spots_here = party_spots(own, turned_into_club(n));
    indoors = inside;
}

// What the sky sheds on a matt surface that faces `n`.
fn skylight(n: vec3f) -> vec3f {
    let total = light.sky[0].rgb * 0.282095
        + light.sky[1].rgb * 0.488603 * n.y
        + light.sky[2].rgb * 0.488603 * n.z
        + light.sky[3].rgb * 0.488603 * n.x
        + light.sky[4].rgb * 1.092548 * n.x * n.y
        + light.sky[5].rgb * 1.092548 * n.y * n.z
        + light.sky[6].rgb * 0.315392 * (3.0 * n.z * n.z - 1.0)
        + light.sky[7].rgb * 1.092548 * n.x * n.z
        + light.sky[8].rgb * 0.546274 * (n.x * n.x - n.y * n.y);
    if indoors > 0.0 {
        return max(total, vec3f(0.0)) * mix(1.0, open_sky(turned_into_club(n)), indoors);
    }
    return max(total, vec3f(0.0));
}

// Light on a matt surface from everywhere but the sun. `open` is how much of
// the sky it can see; the rest of its view is filled with sunlit ground.
fn surroundings(n: vec3f, open: f32) -> vec3f {
    var ground = 1.0 - open * (0.5 + 0.5 * n.y);
    if indoors > 0.0 {
        let own = turned_into_club(n);
        ground *= mix(1.0, open_sky(own), indoors);
        // By day nobody sees what lamps do outside.
        let shown = mix(1.0, 1.0 - 0.7 * club.right.w, open_sky(vec3f(0.0, 1.0, 0.0)));
        let lamps = (lamplight(own) + spots_here) * mix(0.45, 1.0, open) * (indoors * shown * PI / light.exposure);
        let access = select(1.0, mix(0.42, 1.0, open), sky_engine());
        return skylight(n) * open + light.ground.rgb * ground * access + lamps + from_lamps(n) * access;
    }
    if sky_engine() {
        // A sheltered recess sees less of the ground as well as less sky.
        let access = mix(0.42, 1.0, open);
        return skylight(n) * open + (light.ground.rgb * ground + from_lamps(n)) * access;
    }
    return skylight(n) * open + light.ground.rgb * ground + from_lamps(n);
}

// What reaches people from around them, so many metres away. After sunset that is much more
// than on what stands beside them, as if somebody held up a white sheet next to the camera:
// faces have to be seen in front of a bright sky, and at night one has to find oneself in the
// dark. Whoever is further away gets less of it.
fn around_people(n: vec3f, view: vec3f, open: f32, skin: bool, away: f32) -> vec3f {
    let around = surroundings(n, open);
    let late = evening() * (1.0 - indoors);
    if late <= 0.0 {
        return around;
    }
    let night = frame.day.w;
    let sheet = mix(vec3f(1.5), vec3f(2.8, 2.5, 2.1), f32(skin)) * (1.0 + 1.3 * night);
    let fill = mix(sheet, vec3f(1.2 + 0.4 * night), smoothstep(8.0, 30.0, away)) * late;
    return around + skylight(vec3f(0.0, 1.0, 0.0)) * fill * (open * (0.6 + 0.4 * dot(n, view)));
}

// What a surface throws back towards the camera. `open` is how much of the sky
// it can see, `lit` how much of the sun reaches it, and `sheen` how much of its
// gloss is left.
fn reflected(
    world: vec3f,
    colour: vec3f,
    roughness: f32,
    n: vec3f,
    view: vec3f,
    open: f32,
    lit: f32,
    sheen: f32,
) -> vec3f {
    under_lamps(world, n);
    let toward_sun = max(dot(n, frame.sun), 0.0);
    let toward_eye = max(dot(n, view), 0.05);
    let middle = normalize(view + frame.sun);
    // Gloss of the sun (GGX, with Hammon's approximation for its shadowing).
    let a = roughness * roughness;
    let facing = max(dot(n, middle), 0.0);
    let spread = facing * facing * (a * a - 1.0) + 1.0;
    let mirrored = 0.04 + 0.96 * pow(1.0 - max(dot(view, middle), 0.0), 5.0);
    let hidden = mix(2.0 * toward_sun * toward_eye, toward_sun + toward_eye, a);
    let gloss = a * a / (PI * spread * spread) * mirrored * 0.5 / max(hidden, 0.01);
    // Behind clouds the sun is no longer a disc that anything could mirror.
    let sun = light.sun * toward_sun * lit * (colour / PI + gloss * sheen * (1.0 - frame.weather.x));
    // Gloss of the sky, as if all of it were as bright as that part of it.
    let grazing = 0.04 + max(0.96 - roughness, 0.0) * pow(1.0 - toward_eye, 5.0);
    var sky = skylight(reflect(-view, n)) * grazing * open * sheen / PI;
    if sky_engine() && roughness < 0.4 && n.y > 0.88 {
        // Fallback for damp ground wherever no local object can be traced.
        let ray = reflect(-view, n);
        let reflected_light = reflected_sky(normalize(vec3f(ray.x, max(ray.y, 0.03), ray.z)), world);
        sky = mix(sky, reflected_light * grazing * open * sheen, 1.0 - smoothstep(0.12, 0.4, roughness));
    }
    if roughness < 0.93 {
        sky += lamp_gloss(world, n, view, roughness) * open * sheen;
    }
    return sun + sky + colour / PI * surroundings(n, open);
}

// Which of the shadow maps knows about a place, and how much of its shadow the next one has
// instead, from 0 to 1: each map gives way to the next one little by little, so that nothing
// shows where that is. Matches `OVERLAP` in frame.rs.
struct ShadowMap {
    index: u32,
    next: f32,
}

fn map_of(world: vec3f) -> ShadowMap {
    let ahead = dot(world - frame.eye, frame.forward);
    var index = 0u;
    while frame.cascades[index].last < 0.5 && ahead > frame.cascades[index].end {
        index++;
    }
    if frame.cascades[index].last > 0.5 {
        return ShadowMap(index, 0.0);
    }
    let end = frame.cascades[index].end;
    return ShadowMap(index, smoothstep(0.85 * end, end, ahead));
}

// The one that takes in all that the camera sees.
fn widest_map() -> u32 {
    var index = 0u;
    while frame.cascades[index].last < 0.5 {
        index++;
    }
    return index;
}

// How much of the shadows at a place come from maps that are too coarse to have plants in them,
// from 0 to 1. Matches plants.rs.
fn without_trees(world: vec3f) -> f32 {
    let map = map_of(world);
    let here = f32(frame.cascades[map.index].texel > 2.5);
    if map.next <= 0.0 {
        return here;
    }
    return mix(here, f32(frame.cascades[map.index + 1u].texel > 2.5), map.next);
}

// One look at a shadow map, for a place that is lifted a little towards the sun.
fn look_at_map(index: u32, world: vec3f, metres: f32) -> f32 {
    let cascade = frame.cascades[index];
    let at = (cascade.matrix * vec4f(world + frame.sun * (metres + 2.0 * cascade.texel), 1.0)).xyz;
    return textureSampleCompareLevel(shadow_maps, shadow_sampler, at.xy * vec2f(0.5, -0.5) + 0.5, index, at.z);
}

// Whether anything but clouds keeps the sun from a place, for what is so small or so soft that one
// look is enough.
fn sun_at_a_glance(world: vec3f, metres: f32) -> f32 {
    let map = map_of(world);
    let lit = look_at_map(map.index, world, metres);
    if map.next <= 0.0 {
        return lit;
    }
    return mix(lit, look_at_map(map.index + 1u, world, metres), map.next);
}

fn cascade_shadow(index: u32, world: vec3f, normal: vec3f) -> f32 {
    let cascade = frame.cascades[index];
    // Looking up a little off the surface keeps it from shading itself.
    let grazing = 1.0 - clamp(dot(normal, frame.sun), 0.0, 1.0);
    let lifted = world + normal * cascade.texel * (0.8 + 2.2 * grazing);
    let at = (cascade.matrix * vec4f(lifted, 1.0)).xyz;
    let uv = at.xy * vec2f(0.5, -0.5) + 0.5;
    let texel = 1.0 / vec2f(textureDimensions(shadow_maps));
    var lit = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y)));
            let spread = select(1.25, 0.90, sky_engine() && index < 3u);
            let offset = vec2f(f32(x), f32(y)) * spread * texel;
            lit += weight
                * textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + offset, index, at.z);
        }
    }
    return lit / 16.0;
}

// How much of the sun reaches a place, from 0 to 1.
fn sun_reaches(world: vec3f, normal: vec3f) -> f32 {
    if indoors > 0.5 && max(sky_around[2], max(open_sky(turned_into_club(normal)), sky_around[5])) < 0.012 {
        return 0.0;
    }
    let map = map_of(world);
    var lit = cascade_shadow(map.index, world, normal);
    if map.next > 0.0 {
        lit = mix(lit, cascade_shadow(map.index + 1u, world, normal), map.next);
    }
    return lit * cloud_shadow(world);
}

// The same for leaves, whose shadows hide behind so much detail that a few looks
// at the shadow map are enough.
fn sun_on_leaves(world: vec3f, normal: vec3f) -> f32 {
    let map = map_of(world);
    var lit = map_on_leaves(map.index, world, normal);
    if map.next > 0.0 {
        lit = mix(lit, map_on_leaves(map.index + 1u, world, normal), map.next);
    }
    return lit * cloud_shadow(world);
}

fn map_on_leaves(index: u32, world: vec3f, normal: vec3f) -> f32 {
    let cascade = frame.cascades[index];
    let lifted = world + normal * cascade.texel * 1.5 + frame.sun * cascade.texel * 1.5;
    let at = (cascade.matrix * vec4f(lifted, 1.0)).xyz;
    let uv = at.xy * vec2f(0.5, -0.5) + 0.5;
    let step = 0.8 / vec2f(textureDimensions(shadow_maps));
    var lit = 0.0;
    for (var i = 0; i < 4; i++) {
        let offset = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1u) * 2.0 - 1.0) * step;
        lit += textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + offset, index, at.z);
    }
    return lit * 0.25;
}

// A number from 0 to 1 for every pixel, and another one in each frame, so that
// blending the frames evens it out ("Next Generation Post Processing", Jimenez 2014).
fn dithered(pixel: vec2f) -> f32 {
    let p = floor(pixel) + 5.588238 * frame.clouds.w;
    return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
}

// How much of the sun reaches a place whose light comes from some metres around it.
fn sun_from_around(world: vec3f, metres: f32, pixel: vec2f) -> f32 {
    let map = map_of(world);
    let turn = 6.2832 * dithered(pixel);
    var lit = 0.0;
    const SAMPLES = 10;
    for (var i = 0; i < SAMPLES; i++) {
        // Where one map gives way to the next, so many of the samples ask that one.
        let index = map.index + u32((f32(i) + 0.5) / f32(SAMPLES) < map.next);
        let cascade = frame.cascades[index];
        let widest = max(metres, 1.5 * cascade.texel);
        let angle = turn + 2.4 * f32(i);
        let away = widest * sqrt((f32(i) + 0.5) / f32(SAMPLES));
        let p = world + vec3f(cos(angle) * away, 0.0, sin(angle) * away) + frame.sun * cascade.texel * 2.0;
        let at = (cascade.matrix * vec4f(p, 1.0)).xyz;
        lit += textureSampleCompareLevel(shadow_maps, shadow_sampler, at.xy * vec2f(0.5, -0.5) + 0.5, index, at.z);
    }
    return lit / f32(SAMPLES) * cloud_shadow(world);
}

// The same on the floor of the sea. Waves and the water scatter the light on its
// way down, so shadows lose their edges there, and are never quite dark.
fn sun_under_water(world: vec3f, depth: f32, pixel: vec2f) -> f32 {
    let lit = sun_from_around(world, 0.4 * depth, pixel);
    return lit + (1.0 - lit) * 0.5 * (1.0 - exp(-0.2 * depth));
}

// What the screen shows as white, and how much brighter than that `held_back` lets the air be.
const HELD_FROM = 1.3;
const HELD_ROOM = 0.5;

// How much brighter than white the screen would show some air, with the stops of a film.
fn glaring(air: vec3f) -> f32 {
    return dot(air, vec3f(0.2126, 0.7152, 0.0722)) * light.exposure * frame.film.z - HELD_FROM;
}

// Towards a low sun the haze is many times brighter than white, and a film would show a white
// wall where the sun is. As behind the grey filter that a photographer holds over that part of
// the sky, the air keeps its colour, and one sees the sun in it. `toward` is the cosine of the
// angle between the line of sight and the sun. Nothing changes where the air is not that
// bright, far from the sun, under a grey sky, and once the sun has set.
fn held_back(air: vec3f, toward: f32) -> vec3f {
    let over = glaring(air);
    if over <= 0.0 {
        return air;
    }
    let near = smoothstep(0.5, 0.85, toward) * smoothstep(-0.0175, 0.0175, frame.day.y) * (1.0 - smoothstep(0.0, 0.6, frame.weather.x));
    return air * mix(1.0, (HELD_FROM + over / (1.0 + over / HELD_ROOM)) / (HELD_FROM + over), near);
}

// What the air adds between the camera and a place, and how much it lets through.
fn air_until(screen: vec2f, metres: f32) -> vec4f {
    if frame.haze == 0.0 {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let depth = sqrt(clamp(metres * 0.001 / AIR_REACH, 0.0, 1.0));
    // The first slice fades in from nothing at the camera.
    let near = clamp(depth * AIR_SLICES, 0.0, 1.0);
    let at = vec3f(screen, depth - 0.5 / AIR_SLICES);
    let air = textureSampleLevel(air_map, smooth_sampler, at, 0.0);
    var shed = air.rgb * near;
    if glaring(shed) > 0.0 {
        let ahead = frame.forward + frame.right * (2.0 * screen.x - 1.0) + frame.up * (1.0 - 2.0 * screen.y);
        shed = held_back(shed, dot(normalize(ahead), frame.day.xyz));
    }
    return vec4f(shed, mix(1.0, air.a, near));
}

// The damp air in front of Merak glows in the colours of its tail. The closer a line of sight
// passes by that, the more of its light it gathers up to something so many metres away. The
// house keeps the light from the air behind it: from the field one sees it over a dark roof.
fn glow_of_tail(way: vec3f, metres: f32) -> vec3f {
    let offset = frame.tail.xyz - frame.eye;
    let span = frame.bank.xy - frame.bank.zw;
    let out = span / max(length(span), 1.0);
    // Where the line of sight passes the front of the house, and whether it leaves it there.
    let toward = dot(way.xz, out);
    let leaves = toward >= 0.0;
    let steep = max(abs(toward), 1e-4);
    let passes = dot(offset.xz, out) / select(-steep, steep, leaves);
    let begins = select(0.0, max(passes, 0.0), leaves);
    let ends = select(min(metres, passes), metres, leaves);
    if ends <= begins {
        return vec3f(0.0);
    }
    let ahead = dot(offset, way);
    let aside = sqrt(max(dot(offset, offset) - ahead * ahead, 0.0) + 16.0);
    var gathered = (atan((ends - ahead) / aside) - atan((begins - ahead) / aside)) / aside;
    // Above the tips of the feathers it goes on as a fan of faint rays.
    let there = frame.eye + way * passes - frame.tail.xyz;
    let over = vec2f(dot(there.xz, vec2f(-out.y, out.x)), there.y + 3.4);
    let far = length(over);
    if passes > 0.0 && passes < metres && over.y > 0.0 {
        let rays = 0.5 + 0.5 * cos(28.0 * atan2(over.x, over.y));
        gathered *= 1.0 + smoothstep(7.0, 11.0, far) * (1.0 - smoothstep(24.0, 60.0, far)) * (0.7 * rays * rays - 0.26);
    }
    // Damp air passes most of the light on, and sends little of it back.
    let strong = mix(0.38, 1.2, smoothstep(-0.3, 0.6, toward));
    return vec3f(0.16, 1.0, 0.48) * (strong * frame.tail.w * dusk_now() * own_light() * gathered);
}

// What is left of a colour after the air between it and the camera.
fn through_air(colour: vec3f, screen: vec2f, metres: f32) -> vec3f {
    let air = air_until(screen, metres);
    var clear = colour * air.a + air.rgb;
    if frame.tail.w > 0.0 {
        let ahead = frame.forward + frame.right * (2.0 * screen.x - 1.0) + frame.up * (1.0 - 2.0 * screen.y);
        clear += glow_of_tail(normalize(ahead), metres);
    }
    if club.party.w > 0.0 {
        return smoky(clear, screen, metres);
    }
    return clear;
}

// The smoke over the dance floor, and the beams in it, up to something so many metres away.
fn smoky(colour: vec3f, screen: vec2f, metres: f32) -> vec3f {
    let ahead = frame.forward + frame.right * (2.0 * screen.x - 1.0) + frame.up * (1.0 - 2.0 * screen.y);
    let way = turned_into_club(normalize(ahead));
    let eye = into_club(frame.eye);
    var sum = vec3f(0.0);
    for (var i = 0; i < 7; i++) {
        let head = &club.heads[i];
        let hue = (*head).colour.rgb;
        if max(hue.r, max(hue.g, hue.b)) < 0.004 {
            continue;
        }
        let axis = (*head).way.xyz;
        let offset = eye - (*head).at.xyz;
        // Where the line of sight comes closest to the middle of the beam.
        let along = dot(way, axis);
        let slant = max(1.0 - along * along, 0.02);
        let t = clamp((along * dot(axis, offset) - dot(way, offset)) / slant, 0.0, metres);
        let near = offset + way * t;
        let far = dot(near, axis);
        if far < 0.0 || far > (*head).at.w {
            continue;
        }
        let wide = 0.045 + far * sqrt(1.0 - (*head).way.w * (*head).way.w) / (*head).way.w;
        let off = length(near - axis * far) / wide;
        if off > 1.0 {
            continue;
        }
        let through = (1.0 - off * off) * (1.0 - off * off);
        let place = near + (*head).at.xyz;
        let time = club.into.w;
        let smoke = 0.72 + 0.28 * sin(place.x * 1.9 + time * 0.31 + 2.0 * sin(place.y * 1.3 - time * 0.23)) * sin(place.z * 2.3 - time * 0.27 + place.y);
        // Thicker where one looks along it, and thinner the further its light has gone.
        sum += hue * through * smoke * wide * inverseSqrt(slant) / (far * far * 0.35 + 0.35);
    }
    var seen = colour;
    if club.party.w > 1.5 {
        // Inside of the smoke everything far away fades a little.
        let thick = 1.0 - exp(-0.016 * metres);
        let glow = 0.030 * (club.wash[0].rgb + club.wash[1].rgb) + vec3f(0.050, 0.026, 0.020);
        seen = mix(seen, glow / light.exposure, thick);
    }
    return seen + 0.42 * sum / light.exposure;
}

// How much of the sun the clouds let through at a place. It comes from a map of
// the ground below them, and only far outside the world is it worked out anew.
fn cloud_shadow(world: vec3f) -> f32 {
    if frame.clouds.x <= 0.0 || frame.sun.y <= 0.02 {
        return 1.0;
    }
    if sky_engine() {
        return 1.0 - 0.72 * heap_shade(cloud_map, smooth_sampler, world);
    }
    let below = world.xz - frame.sun.xz * (world.y / frame.sun.y);
    let at = below / cloud_map_side() + 0.5;
    if all(abs(at - 0.5) < vec2f(0.498)) {
        return 1.0 - 0.72 * textureSampleLevel(cloud_map, smooth_sampler, at, 0.0).r;
    }
    return 1.0 - 0.72 * cloud_cover(below + frame.sun.xz * (CLOUD_BASE / frame.sun.y));
}

fn cloudy_sky(base: vec3f, ray: vec3f, origin: vec3f) -> vec3f {
    return softened_sky(base, ray, origin, 0.0);
}

// How much of the sky behind them the clouds hide along the ray that `softened_sky` followed
// last, from 0 to 1.
var<private> clouds_hide: f32;

// The sky with its clouds, as seen along a ray from anywhere below them. What mirrors it
// sees the same clouds. `spread` is the angle that a rough mirror blurs it by.
fn softened_sky(base: vec3f, ray: vec3f, origin: vec3f, spread: f32) -> vec3f {
    let toward = dot(ray, frame.day.xyz);
    let day = clear_day();
    let low = low_sun();
    // Let the aureole expose above white, before clouds obscure it. Water,
    // wet ground and windows see it at the same angle as the camera.
    let aureole = day * smoothstep(0.925, 1.0, toward) * mix(0.27, 1.65, low);
    let clear = under_clouds(held_back(deepened(base, ray), toward));
    clouds_hide = 0.0;
    // A closed sky shines by itself, much brighter than the wet ground below it.
    let shines = 1.0 + 0.9 * closed_sky();
    if ray.y < 0.006 || frame.clouds.x <= 0.0 || origin.y >= CLOUD_BASE {
        return clear * (1.0 + aureole) * shines;
    }
    // The middle of the clouds, in metres.
    const MIDDLE = CLOUD_BASE + 700.0;
    // Texels of the picture for a radian.
    const FINE = 850.0;
    let level = clamp(log2(max(spread * FINE, 1.0)), 0.0, 6.0);
    var it = vec4f(0.0);
    for (var i = 0; i < 2; i++) {
        let dome = frame.domes[i];
        if dome.w <= 0.0 {
            continue;
        }
        // As the camera passes below them and the wind moves them, they shift.
        let shifted = ray + (origin - dome.xyz) * (ray.y / (MIDDLE - origin.y));
        let uv = dome_uv(shifted);
        let whole = floor(level);
        var seen = textureSampleLevel(cloud_dome, smooth_sampler, uv, i, whole);
        if level > whole {
            seen = mix(seen, textureSampleLevel(cloud_dome, smooth_sampler, uv, i, whole + 1.0), level - whole);
        }
        it += dome.w * seen;
    }
    clouds_hide = it.a;
    let sunward = max(dot(ray, select(frame.day.xyz, frame.moon.xyz, frame.moon.w > 0.0)), 0.0);
    // Ice crystals high above are too thin to hide the blue, but much paler than it.
    let ice = light.ice.rgb * vec3f(0.76, 1.0, 1.34) * (0.034 + 0.15 * pow(sunward, 10.0)) * it.b * frame.clouds.x;
    // Up there the sun is whiter than on the ground. In their shade they are as blue as the
    // sky, and from below they get light that the land and the sea throw back.
    var lit = it.r * it.r * DOME_BRIGHTEST;
    // In front of the moon their edges would glare in a night that is otherwise so dark.
    lit /= 1.0 + 0.95 * lit * frame.moon.w;
    // Bright tops scatter nearly white light on a clear day. The heavier
    // undersides stay cool except in the amber light of a low sun.
    let top = smoothstep(0.055, 0.155, lit / max(it.a, 0.01));
    let white = vec3f(1.36, 1.53, 1.84) * mix(0.57, 1.85, top);
    let gold = vec3f(0.76, 0.86, 0.78) * mix(0.32, 1.04, top);
    let sunny = light.clouds.rgb * mix(vec3f(0.94, 1.0, 1.07), mix(white, gold, low), day) * lit;
    let blue = mix(vec3f(0.52, 0.76, 1.08), vec3f(0.71, 0.74, 0.73), frame.weather.x);
    let around = (0.86 * skylight(vec3f(0.0, 1.0, 0.0)) * blue + 0.10 * light.ground.rgb) / PI;
    let shade = mix(vec3f(1.04, 1.20, 1.42), vec3f(1.03, 0.95, 0.74), low);
    // A distant cloud fades into foreground haze, but only a clear gap
    // passes the bright forward lobe from behind the cloud.
    let gap = 1.0 - it.a;
    let sky = clear * gap * (1.0 + aureole * gap * gap);
    return (sky + ice * gap + sunny + around * it.g * mix(vec3f(1.0), shade, day)) * shines;
}

fn reflected_sky(ray: vec3f, world: vec3f) -> vec3f {
    return roughly_reflected_sky(ray, world, 0.0);
}

// The same in a mirror that blurs it by an angle.
fn roughly_reflected_sky(ray: vec3f, world: vec3f, spread: f32) -> vec3f {
    let clear = sky_light(sky_map, smooth_sampler, ray);
    if sky_engine() {
        return softened_sky(clear, ray, world, spread);
    }
    return held_back(clear, dot(ray, frame.day.xyz));
}

// Polished horizontal surfaces carry the intensity of the local reflection
// above 1 in the HDR alpha channel. Rough stone and dry roads stay diffuse.
fn wet_reflection(roughness: f32, normal: vec3f, view: vec3f) -> f32 {
    let gloss = 1.0 - smoothstep(0.12, 0.40, roughness);
    let grazing = 1.0 - clamp(dot(normal, view), 0.0, 1.0);
    return gloss * smoothstep(0.88, 0.99, normal.y) * (0.07 + 0.47 * grazing * grazing);
}
