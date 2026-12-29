// Cloth that somebody wears, in the wind and while they move. It is held back on the side that the air comes
// from and stands off on the other, and waves run through it down to the hem. Follows frame.wgsl.

// How many metres of a wave through cloth lie between two of its crests: long ones, the ones between them
// and, in a fast air, short ones. Then how often each of them passes in a second.
const CRESTS = vec3f(0.20, 0.13, 0.085);
const PASSES = vec3f(1.25, 2.0, 4.3);
// Which way each of them runs, for somebody who looks along z.
const RUNS = mat3x3f(vec3f(0.35, -0.85, 0.39), vec3f(-0.50, -0.70, 0.51), vec3f(0.20, -0.42, -0.885));

// What becomes of a place on cloth that hangs as loosely as can be: how far it moves, and how much steeper it
// gets in each direction. All of it goes by where that place is at rest and not by which way it faces: so
// both sides of a hem stay together.
struct Blown {
    by: vec3f,
    slope: vec3f,
}

// `own` is where the place is at rest, `out` which way is away from the body there, `air` which way the air
// comes at them and how fast, all but the first in the world. `lag` is how far the cloth stays behind, and
// `seen` how many pixels a metre fills: waves that nobody could see are left out. `luck` is a number that
// is not the same for two people. The slope is in the frame of `own`.
fn in_the_air(own: vec3f, out: vec3f, air: vec4f, lag: vec3f, seen: f32, luck: f32) -> Blown {
    let fast = air.w;
    let lee = dot(out, air.xyz);
    // It fills and falls back again, never quite at the same pace.
    let fills = 1.0 + 0.45 * sin(5.1 * frame.time + 6.3 * luck) + 0.25 * sin(8.3 * frame.time + 14.0 * luck);
    let push = min(fast * fast / 25.0, 1.2) * fills;
    var by = lag + push * (0.018 * max(lee + 0.3, 0.0) * out + 0.020 * (air.xyz - lee * out));
    let high = (0.0070 * min(fast / 3.0, 2.0) + 0.25 * length(lag)) * (0.6 + 0.4 * smoothstep(-0.6, 0.4, lee)) * smoothstep(30.0, 90.0, seen);
    let turns = 6.2831853 / CRESTS;
    let at = turns * (own * RUNS) - 6.2831853 * (PASSES * frame.time + luck);
    let share = high * vec3f(0.55, 0.45, 0.35 * smoothstep(4.0, 10.0, fast));
    by += out * dot(share, sin(at));
    return Blown(by, RUNS * (share * turns * cos(at)));
}

// How far cloth may stand off at a place, in metres. Beside the hips and the waist an arm hangs that would vanish
// in it. `own` is where the place is at rest, and `out` which way is away from the body then.
fn room_outside(own: vec3f, out: vec3f) -> f32 {
    let aside = smoothstep(0.50, 0.85, abs(out.x)) * (1.0 - smoothstep(0.21, 0.27, abs(own.x)));
    return mix(0.05, 0.004, aside * smoothstep(0.55, 0.70, own.y) * (1.0 - smoothstep(1.30, 1.40, own.y)));
}

// The same normal once the cloth has got steeper by `slope`, in the world, away from the body along `out`.
fn leaned(normal: vec3f, out: vec3f, slope: vec3f) -> vec3f {
    return normalize(normal - dot(normal, out) * (slope - normal * dot(slope, normal)));
}
