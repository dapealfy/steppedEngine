// The LED screens on the streets. Far away one sees their picture. Closer by it falls apart into its
// lamps, one for each of its points, with black in between, and right in front of it each of
// those is a red, a green and a blue one. On average all of that is as bright as the picture.

// Matches `Wall` in screens.rs.
struct Wall {
    middle: vec3f,
    // Which of the pictures it shows.
    channel: u32,
    // From its middle to its right edge, and to its upper one.
    right: vec3f,
    luck: f32,
    up: vec3f,
}

@group(3) @binding(0) var<uniform> walls: array<Wall, 32>;
@group(3) @binding(1) var pictures: texture_2d_array<f32>;
@group(3) @binding(2) var picture_sampler: sampler;

// So many lamps are next to each other and on top of each other: on the whole screen, on one of the
// modules that it is made of, and on one of the cabinets that hold those.
const LAMPS = vec2f(320.0, 160.0);
const MODULE = 16.0;
const CABINET = vec2f(64.0, 32.0);
// How bright white is by day and at night, as a film shows it.
const BY_DAY = 0.92;
const AT_NIGHT = 1.55;
// How large a lamp is, and each of the three in it, in parts of the way to the next one.
const DOT = 0.35;
const THIRD = 0.2;
// How far the black visors stand out that keep the sun off each row, in the same parts.
const VISOR = 0.3;

struct ScreenVaryings {
    @builtin(position) clip: vec4f,
    @location(0) world: vec3f,
    // In lamps, from the upper left corner.
    @location(1) at: vec2f,
    @location(2) @interpolate(flat) number: u32,
}

@vertex
fn stand_screen(@builtin(vertex_index) index: u32, @builtin(instance_index) number: u32) -> ScreenVaryings {
    // Two triangles, whose front is where the lamps are.
    var corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let corner = corners[index];
    let wall = walls[number];
    var out: ScreenVaryings;
    out.world = wall.middle + wall.right * corner.x + wall.up * corner.y;
    out.clip = frame.view_projection * vec4f(out.world, 1.0);
    out.at = (vec2f(corner.x, -corner.y) * 0.5 + 0.5) * LAMPS;
    out.number = number;
    return out;
}

// Two numbers from 0 to 1 that belong to a place.
fn luck_of(at: vec2f, more: f32) -> vec2f {
    let q = vec3u(vec2u(at + 4096.0), u32(more * 65536.0)) * vec3u(1597334673u, 3812015801u, 2798796415u);
    let n = (q.x ^ q.y ^ q.z) * 1597334673u;
    let m = (n ^ (n >> 15u)) * 2798796415u;
    return vec2f(f32(n >> 8u), f32(m >> 8u)) / 16777216.0;
}

// How much of a pixel lies on a round lamp, for a pixel that is `off` its middle.
fn on_lamp(off: vec2f, radius: f32, dx: vec2f, dy: vec2f) -> f32 {
    let away = length(off);
    let out = off / max(away, 1e-4);
    let soft = max(length(vec2f(dot(out, dx), dot(out, dy))), 1e-4);
    return clamp((radius - away) / soft + 0.5, 0.0, 1.0);
}

// The three colours of the lamps are purer than those of the picture, and their black is blacker.
fn vivid(colour: vec3f) -> vec3f {
    return pow(max(colour, vec3f(0.0)), vec3f(1.22));
}

@fragment
fn shade_screen(in: ScreenVaryings) -> @location(0) vec4f {
    let wall = walls[in.number];
    let dx = dpdx(in.at);
    let dy = dpdy(in.at);
    // How many lamps a pixel covers.
    let covers = max(length(vec2f(dx.x, dy.x)), length(vec2f(dx.y, dy.y)));
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    let n = normalize(cross(wall.right, wall.up));
    let facing = max(dot(n, view), 0.02);

    let picture = vivid(textureSampleGrad(pictures, picture_sampler, in.at / LAMPS, wall.channel, dx / LAMPS, dy / LAMPS).rgb);
    var shines = picture;
    let apart = 1.0 - smoothstep(0.5, 0.95, covers);
    // Whoever looks up at it sees the lower edge of each lamp behind the visor below it.
    let below = VISOR * max(-view.y / facing, 0.0);
    let kept = 1.0 - smoothstep(0.5 - DOT, 1.4, below);
    var glass = 0.0;
    if apart > 0.0 {
        let cell = clamp(floor(in.at), vec2f(0.0), LAMPS - 1.0);
        let off = in.at - cell - 0.5;
        var own = vivid(textureLoad(pictures, vec2i(cell), wall.channel, 0).rgb);
        // A few of them are broken, and some have lost one of their three colours.
        let luck = luck_of(cell, wall.luck);
        if luck.x < 0.00012 {
            own *= 0.0;
        } else if luck.x < 0.00024 {
            own *= vec3f(vec3u(u32(luck.y * 3.0)) != vec3u(0u, 1u, 2u));
        }
        let whole = on_lamp(off, DOT, dx, dy);
        var single = own * (whole / (PI * DOT * DOT));
        glass = whole;
        let close = 1.0 - smoothstep(0.11, 0.2, covers);
        if close > 0.0 {
            let each = vec3f(
                on_lamp(off - vec2f(0.0, -0.2), THIRD, dx, dy),
                on_lamp(off - vec2f(-0.22, 0.17), THIRD, dx, dy),
                on_lamp(off - vec2f(0.22, 0.17), THIRD, dx, dy),
            );
            single = mix(single, own * each / (PI * THIRD * THIRD), close);
            glass = mix(whole, max(each.x, max(each.y, each.z)), close);
        }
        let shown = clamp((0.5 - off.y - below) / max(abs(dx.y) + abs(dy.y), 1e-4) + 0.5, 0.0, 1.0);
        single *= shown;
        glass *= shown * apart;
        shines = mix(picture * kept, single, apart);
    } else {
        shines *= kept;
    }
    // No two modules are equally bright, nor are two cabinets.
    let uneven = luck_of(floor(in.at / MODULE), wall.luck + 0.31) - 0.5;
    let older = luck_of(floor(in.at / CABINET), wall.luck + 0.67) - 0.5;
    shines *= 1.0 + 0.035 * uneven.x + 0.03 * older.x;
    shines *= vec3f(1.0 + 0.02 * older.y, 1.0, 1.0 - 0.02 * older.y + 0.012 * uneven.y);
    // Their lenses send most of the light straight ahead.
    shines *= mix(0.42, 1.0, smoothstep(0.08, 0.62, facing));
    shines *= mix(BY_DAY, AT_NIGHT, evening()) / light.exposure;

    // The resin around the lamps is black, and the visors keep most of the sun off it. A thin gap
    // runs around every module.
    let gap = abs(fract(in.at / MODULE + 0.5) - 0.5) * MODULE;
    let seam = apart * (1.0 - smoothstep(0.03, 0.03 + max(covers, 0.02), min(gap.x, gap.y)));
    let steep = max(dot(n, frame.sun), 0.02);
    let sunny = clamp(1.0 - VISOR * max(frame.sun.y, 0.0) / steep, 0.0, 1.0);
    let resin = (0.02 + 0.11 * glass) * (1.0 - 0.8 * seam);
    var lit = 0.0;
    if sunny > 0.0 && dot(n, frame.sun) > 0.0 {
        lit = sunny * sun_reaches(in.world, n);
    }
    let seen = shines + reflected(in.world, vec3f(resin), 0.7, n, view, 0.8, lit, 0.5);
    // Every frame shows another picture, so the frames before say little about it.
    let spot = frame.view_projection * vec4f(in.world, 1.0);
    let place = spot.xy / spot.w * vec2f(0.5, -0.5) + 0.5;
    return vec4f(through_air(seen, place, away) * light.exposure, LOOSE);
}
