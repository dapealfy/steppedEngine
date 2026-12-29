// His hand with the phone, close to the camera. It has a picture of its own, which lies in front of
// the world. Follows light.wgsl, noise.wgsl, gloss.wgsl and tone.wgsl. Matches hand.rs, and hand.rs in
// studio-assets.

struct Grip {
    // From the phone's own frame into that of the camera, whose z points backwards, and from there
    // into the picture.
    place: mat4x4f,
    lens: mat4x4f,
    // How far the thumb goes along with each thing that it can do.
    thumb: array<vec4f, 2>,
    // Where in the world the camera is as far as light goes, and how bright the glass shines on what
    // is close to it.
    stands: vec4f,
    // Where the picture begins in the window, and how large one of its pixels is there.
    window: vec4f,
    // How much of what it feels is new in this frame.
    fresh: vec4f,
}

@group(1) @binding(0) var<uniform> grip: Grip;

@group(3) @binding(0) var<storage, read> carried: array<array<vec4f, 10>>;
@group(3) @binding(1) var skin: texture_2d<f32>;
@group(3) @binding(2) var relief: texture_2d<f32>;
@group(3) @binding(3) var fine_sampler: sampler;
@group(3) @binding(4) var page: texture_2d<f32>;
@group(3) @binding(5) var<storage, read> eye: Eye;
// How much of the sun reaches him, in a single pixel.
@group(3) @binding(6) var felt: texture_2d<f32>;

const SKIN = 0u;
const CASE = 1u;
const GLASS = 2u;
// Half the size of the phone, and how far behind the glass its middle is, in metres.
const HALF = vec2f(0.0357, 0.0772);
const MIDDLE = -0.0045;
const SHEET = vec2f(0.03405, 0.0681);
// The sun on the glass: how much of a wide sheen the grease of his thumb adds to the streak in
// which it mirrors, how much of it the layers below the glass throw back in all directions, how
// bright that veil is when the page behind it has faded as far as it does, and how far that is.
const SMEARED = 0.30;
const VEILED = 0.20;
const FULL_VEIL = 0.16;
const FADES = 0.45;
// How much brighter that veil is at the edge of the glass that is closest to the sun.
const SLANTS = 0.35;

struct HeldCorner {
    @location(0) place: vec3f,
    @location(1) normal: vec4f,
    @location(2) tangent: vec4f,
    @location(3) uv: vec2f,
    @location(4) colour: vec4f,
    @location(5) look: vec4u,
}

struct HeldVaryings {
    @builtin(position) position: vec4f,
    // In the world, as if the camera were where he is, and in the phone's own frame.
    @location(0) world: vec3f,
    @location(1) own: vec3f,
    @location(2) normal: vec3f,
    @location(3) tangent: vec4f,
    @location(4) uv: vec2f,
    // The last number says how open it is to the light.
    @location(5) colour: vec4f,
    @location(6) rough: f32,
    @location(7) @interpolate(flat) stuff: u32,
}

// From the camera's frame into the world.
fn into_world(way: vec3f) -> vec3f {
    return normalize(frame.right) * way.x + normalize(frame.up) * way.y - normalize(frame.forward) * way.z;
}

@vertex
fn grasp(corner: HeldCorner, @builtin(vertex_index) number: u32) -> HeldVaryings {
    var place = corner.place;
    var normal = corner.normal.xyz;
    if number < arrayLength(&carried) {
        for (var i = 0; i < 5; i++) {
            let share = grip.thumb[i / 4][i % 4];
            place += share * carried[number][i].xyz;
            normal += share * carried[number][i + 5].xyz;
        }
    }
    let seen = grip.place * vec4f(place, 1.0);
    let turn = mat3x3f(grip.place[0].xyz, grip.place[1].xyz, grip.place[2].xyz);
    var out: HeldVaryings;
    out.position = grip.lens * seen;
    out.world = grip.stands.xyz + into_world(seen.xyz);
    out.own = place;
    out.normal = into_world(turn * normal);
    out.tangent = vec4f(into_world(turn * corner.tangent.xyz), corner.tangent.w);
    out.uv = corner.uv;
    out.colour = vec4f(corner.colour.rgb, f32(corner.look.y) / 255.0);
    out.rough = f32(corner.look.z) / 255.0;
    out.stuff = corner.look.x;
    return out;
}

struct Whole {
    @builtin(position) position: vec4f,
}

@vertex
fn everywhere(@builtin(vertex_index) index: u32) -> Whole {
    return Whole(vec4f(vec2f(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0, 0.0, 1.0));
}

// How much of the sun reaches him, from some places close in front of him. It goes from sun to shade
// within a moment, and the shadows of leaves do not flicker over his whole hand.
@fragment
fn feel_the_sun(in: Whole) -> @location(0) vec4f {
    let ahead = normalize(vec3f(frame.forward.x, 0.0, frame.forward.z) + vec3f(1e-5, 0.0, 0.0));
    let beside = vec3f(-ahead.z, 0.0, ahead.x);
    var lit = 0.0;
    const LOOKS = 12;
    for (var i = 0; i < LOOKS; i++) {
        let turn = 2.4 * f32(i);
        let away = 0.30 * sqrt((f32(i) + 0.5) / f32(LOOKS));
        let place = grip.stands.xyz + grip.fresh.y * ahead + away * (cos(turn) * beside + sin(turn) * vec3f(0.0, 1.0, 0.0));
        enter(place, vec3f(0.0, 1.0, 0.0));
        lit += sun_reaches(place, frame.sun);
    }
    return vec4f(lit / f32(LOOKS), 0.0, 0.0, grip.fresh.x);
}

// How much light comes past the phone from `way`, in its own frame, to something behind or before it.
fn past_the_phone(own: vec3f, way: vec3f) -> f32 {
    let along = (MIDDLE - own.z) / way.z;
    if along <= 0.004 {
        return 1.0;
    }
    let off = abs(own.xy + along * way.xy) - HALF + 0.004;
    let outside = length(max(off, vec2f(0.0))) + min(max(off.x, off.y), 0.0) - 0.004;
    let soft = 0.0012 + 0.05 * along;
    return smoothstep(-soft, soft, outside);
}

fn into_light(colour: vec3f) -> vec3f {
    return pow(max(colour, vec3f(0.0)), vec3f(2.2));
}

// What the lit glass sheds on something close in front of it that faces `n`, both in its own frame.
fn from_the_glass(own: vec3f, n: vec3f) -> vec3f {
    let above = own.z;
    if above < -0.002 || above > 0.08 {
        return vec3f(0.0);
    }
    let at = own.xy / (2.0 * SHEET) * vec2f(1.0, -1.0) + 0.5;
    let wide = (0.006 + 1.3 * max(above, 0.0)) / (2.0 * SHEET);
    var sum = vec3f(0.0);
    for (var i = 0; i < 6; i++) {
        let turn = 2.4 * f32(i);
        let off = sqrt((f32(i) + 0.5) / 6.0) * vec2f(cos(turn), sin(turn));
        let there = at + off * wide;
        let on = step(abs(there.x - 0.5), 0.5) * step(abs(there.y - 0.5), 0.5);
        sum += on * into_light(textureSampleLevel(page, smooth_sampler, there, 0.0).rgb);
    }
    let faces = clamp(0.25 - 0.75 * n.z, 0.0, 1.0);
    return sum / 6.0 * faces * exp(-max(above, 0.0) / 0.035);
}

// As skin is done in people.wgsl, but all that is fine is in its pictures. Nobody has to be able to read
// his face from it after sunset, so it gets less of the light that is only there for that.
fn shaded_skin(in: HeldVaryings, n0: vec3f, view: vec3f, sun: f32, open: f32) -> vec3f {
    let picture = textureSampleBias(skin, fine_sampler, in.uv, -0.6);
    let bumps = textureSampleBias(relief, fine_sampler, in.uv, -0.6).xy * 2.0 - 1.0;
    let right = normalize(in.tangent.xyz - n0 * dot(n0, in.tangent.xyz));
    let up = cross(n0, right) * sign(in.tangent.w);
    let n = normalize(right * bumps.x + up * bumps.y + n0 * sqrt(max(1.0 - dot(bumps, bumps), 0.04)));
    const GLOWS = vec3f(0.13, 0.065, 0.045);
    let rough = clamp(picture.a, 0.25, 1.0);
    let lit = sun * smoothstep(0.10, 0.55, open);
    let toward_sun = dot(n, frame.sun);
    let matt = clamp((vec3f(toward_sun) + GLOWS) / ((1.0 + GLOWS) * (1.0 + GLOWS)), vec3f(0.0), vec3f(1.0));
    let through = pow(vec3f(lit), vec3f(1.0) / (1.0 + 1.6 * GLOWS));
    // Lamps stand behind him or above him, and he is in their way.
    let shade = mix(0.45, 1.0, open) * (1.0 - 0.42 * evening());
    let soft = normalize(mix(n, n0, 0.4));
    let around = around_people(soft, view, open, true, 20.0) * shade;
    var seen = picture.rgb / PI * (light.sun * through * matt + around);
    // Two layers of gloss: the skin, and grease on top of it, which fills its lines by half.
    const LEAST = 0.026;
    let slick = normalize(mix(n, n0, 0.5));
    let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
    let gloss = 0.7 * sun_gloss(n, view, rough) + 0.3 * sun_gloss(slick, view, 0.62 * rough);
    seen += light.sun * lit * min(gloss, 12.0) * fresnel(vec3f(LEAST), halfway);
    let facing = max(dot(n, view), 0.03);
    let share = LEAST + max(1.0 - rough - LEAST, 0.0) * pow(1.0 - facing, 5.0);
    seen += (share * mix(1.0, 0.5, rough) * surroundings(reflect(-view, n), open) / PI + 0.7 * lamp_gloss(in.world, n, view, rough)) * shade * open;
    return seen;
}

// Its case: black glass around the screen, and a dark frame.
fn shaded_case(in: HeldVaryings, n: vec3f, view: vec3f, sun: f32) -> vec3f {
    // Its edges are so narrow that many ways to look lie in one pixel.
    let bends = dot(dpdx(n), dpdx(n)) + dot(dpdy(n), dpdy(n));
    let rough = sqrt(sqrt(min(pow(clamp(in.rough, 0.06, 1.0), 4.0) + min(0.5 * bends, 0.2), 1.0)));
    var seen = in.colour.rgb / PI * (light.sun * max(dot(n, frame.sun), 0.0) * sun + surroundings(n, 1.0));
    let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
    seen += light.sun * sun * min(sun_gloss(n, view, max(rough, 0.12)), 20.0) * fresnel(vec3f(0.04), halfway);
    let ray = reflect(-view, n);
    let facing = max(dot(n, view), 0.03);
    let share = 0.04 + max(0.96 - rough, 0.0) * pow(1.0 - facing, 5.0);
    return seen + share * seen_in(ray, in.world, rough) + lamp_gloss(in.world, n, view, max(rough, 0.1));
}

// The page as the screen shows it, from four looks at it.
fn page_at(uv: vec2f) -> vec3f {
    let right = dpdx(uv);
    let down = dpdy(uv);
    var sum = vec3f(0.0);
    sum += textureSampleLevel(page, smooth_sampler, uv + 0.125 * right + 0.375 * down, 0.0).rgb;
    sum += textureSampleLevel(page, smooth_sampler, uv - 0.125 * right - 0.375 * down, 0.0).rgb;
    sum += textureSampleLevel(page, smooth_sampler, uv + 0.375 * right - 0.125 * down, 0.0).rgb;
    sum += textureSampleLevel(page, smooth_sampler, uv - 0.375 * right + 0.125 * down, 0.0).rgb;
    return 0.25 * sum;
}

// Light as the camera of Play takes it.
fn taken(seen: vec3f, uv: vec2f) -> vec3f {
    var it = seen * light.exposure;
    if frame.weather.x > 0.0 {
        it = mix(it, dot(it, vec3f(0.21, 0.72, 0.07)) * vec3f(0.95, 1.0, 0.99), 0.48 * frame.weather.x);
    }
    // It is held closer than the corners of the picture, and stays a little brighter there.
    it *= eye.exposure * exp2(frame.film.x) * mix(1.0, gathered(uv), 0.6);
    if frame.day.w > 0.0 {
        it = by_night(it);
    }
    return it;
}

@fragment
fn hold(in: HeldVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let view = normalize(grip.stands.xyz - in.world);
    let n = normalize(select(-in.normal, in.normal, front));
    let uv = grip.window.xy + in.position.xy * grip.window.zw;
    enter(in.world, n);
    let turn = mat3x3f(into_world(grip.place[0].xyz), into_world(grip.place[1].xyz), into_world(grip.place[2].xyz));
    let sun = textureLoad(felt, vec2i(0), 0).r;
    if in.stuff == GLASS {
        let ray = reflect(-view, n);
        let share = fresnel(vec3f(0.035), max(dot(n, view), 0.03)).x;
        let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
        let glints = min(sun_gloss(n, view, 0.12), 20.0) + SMEARED * min(sun_gloss(n, view, 0.5), 3.0);
        let mirrors = share * seen_in(ray, in.world, 0.08) + light.sun * sun * glints * fresnel(vec3f(0.035), halfway);
        // One reads on it, so it gives back less than such glass does.
        let shine = stock(taken(0.6 * mirrors, uv));
        // In the sun a pale veil lies on it, and the page is hard to read behind that. In the shade,
        // or with the sun behind the phone, there is none. It is brighter towards where the sun
        // stands, and has little colour of its own.
        let own_sun = frame.sun * turn;
        let leans = 1.0 + SLANTS * dot(normalize(own_sun.xy + vec2f(1e-4, 0.0)), in.own.xy / HALF);
        let warm = stock(taken(VEILED / PI * light.sun * sun * max(dot(n, frame.sun), 0.0) * leans, uv));
        let veil = mix(vec3f(dot(warm, BRIGHT)), warm, 0.3);
        let faded = 1.0 - FADES * clamp(dot(veil, BRIGHT) / FULL_VEIL, 0.0, 1.0);
        return vec4f(srgb(clamp(faded * into_light(page_at(in.uv)) + shine + veil, vec3f(0.0), vec3f(1.0))), 1.0);
    }
    let own_sun = frame.sun * turn;
    let lit = sun * past_the_phone(in.own, own_sun);
    var seen: vec3f;
    var albedo: vec3f;
    if in.stuff == SKIN {
        seen = shaded_skin(in, n, view, lit, in.colour.w);
        albedo = textureSampleLevel(skin, fine_sampler, in.uv, 3.0).rgb;
    } else {
        seen = shaded_case(in, n, view, sun);
        albedo = in.colour.rgb;
    }
    var it = taken(seen, uv);
    it += grip.stands.w * albedo * from_the_glass(in.own, n * turn);
    return vec4f(grainy(srgb(stock(it)), in.position.xy), 1.0);
}
