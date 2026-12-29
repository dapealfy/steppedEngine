// Scales the finished scene into the window, and develops its light into
// colours that a screen can show. Follows frame.wgsl, motion.wgsl, spots.wgsl and tone.wgsl.

@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var picture_sampler: sampler;

@group(0) @binding(3) var depth: texture_depth_multisampled_2d;
@group(0) @binding(4) var surface: texture_depth_2d;
// In Play: light that bright places spill over everything around them, and how far
// the eye is open.
@group(0) @binding(5) var glow: texture_2d<f32>;
@group(0) @binding(6) var<storage, read> eye: Eye;
// How fast the fastest things around each square of the picture move, in parts of the
// screen and in pixels, and how many pixels the slowest move if nothing moves past
// anything else there.
@group(0) @binding(7) var speeds: texture_2d<f32>;
// Only through a lens: what is soft behind its focus and in front of it. See lens.wgsl.
@group(0) @binding(8) var<uniform> lens: Lens;
@group(0) @binding(9) var behind: texture_2d<f32>;
@group(0) @binding(10) var before: texture_2d<f32>;
// How soft each pixel of the frame is, as it was drawn.
@group(0) @binding(11) var unsharp: texture_2d<f32>;

// What bends the light on its way here: the shock of an explosion, a shell of pressed air that has come so
// far from there, or hot air that rises so high and reaches so far to each side. Matches bend.rs.
struct Bend {
    place: vec3f,
    reach: f32,
    // 0 for a shock.
    high: f32,
    strong: f32,
    pad: vec2f,
}

struct Bends {
    count: vec4f,
    all: array<Bend, 5>,
}

@group(0) @binding(12) var<uniform> bends: Bends;

// Where in the picture the light comes from that gets here, and how much brighter a shock makes it: it whirls
// up dust as it runs over the ground.
fn bent(uv: vec2f) -> vec3f {
    let count = i32(bends.count.x);
    if count == 0 {
        return vec3f(uv, 0.0);
    }
    let ray = frame.forward + frame.right * (uv.x * 2.0 - 1.0) + frame.up * (1.0 - uv.y * 2.0);
    let across = normalize(frame.right);
    let above = normalize(frame.up);
    let far = away_at(uv);
    let solid = frame.eye + ray * far;
    var off = vec2f(0.0);
    var dust = 0.0;
    for (var i = 0; i < count; i++) {
        let it = bends.all[i];
        let to = it.place - frame.eye;
        if it.high <= 0.0 {
            // Where the shell runs over what is solid there, and where one looks along its rim.
            let wide = 0.7 + 0.09 * it.reach;
            let along = dot(to, ray) / dot(ray, ray);
            let places = array(solid - it.place, frame.eye + ray * max(along, 0.0) - it.place);
            for (var k = 0; k < 2; k++) {
                let away = max(length(places[k]), 0.01);
                let on = (away - it.reach) / wide;
                let there = exp(-on * on) * it.strong * f32(k == 0 || (along > 0.0 && along < far));
                off += vec2f(dot(places[k], across), dot(places[k], above)) / away * (there * on * 0.022);
                dust += there * select(0.10, 0.55, k == 0);
            }
            continue;
        }
        // Closest to the middle of the hot air, which one looks through.
        let along = dot(to.xz, ray.xz) / max(dot(ray.xz, ray.xz), 1e-4);
        if along < 0.3 || along > far {
            continue;
        }
        let at = frame.eye + ray * along - it.place;
        let up = at.y / it.high;
        let aside = length(at.xz) / (it.reach * (0.6 + 0.7 * clamp(up, 0.0, 1.0)));
        let there = smoothstep(0.0, 0.12, up) * (1.0 - smoothstep(0.4, 1.0, up)) * (1.0 - smoothstep(0.3, 1.0, aside)) * it.strong;
        let p = vec2f(dot(at.xz, across.xz), at.y - 2.8 * frame.time) * 1.7;
        let waves = vec2f(sin(p.x * 3.1 + 2.3 * sin(p.y * 1.9)), sin(p.y * 4.1 + 2.1 * sin(p.x * 2.7 + 1.3 * frame.time)));
        off += waves * there * 0.0028;
    }
    let to = uv + off * vec2f(0.5, -0.5) / vec2f(length(frame.right), length(frame.up));
    return vec3f(clamp(to, vec2f(0.0), vec2f(1.0)), dust);
}

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Varyings(vec4f(corner * 2.0 - 1.0, 0.0, 1.0), vec2f(corner.x, 1.0 - corner.y));
}

// Like film: contrast in the middle, and a soft end to both shadows and
// highlights. The channels leak into each other first, so that very bright
// colours turn white instead of garish.
fn film(light: vec3f) -> vec3f {
    const CONTRAST = 1.2;
    const GREY = 0.18;
    let mixed = vec3f(
        dot(light, vec3f(0.86, 0.10, 0.04)),
        dot(light, vec3f(0.07, 0.88, 0.05)),
        dot(light, vec3f(0.05, 0.12, 0.83)),
    );
    let response = pow(max(mixed, vec3f(0.0)), vec3f(CONTRAST));
    // Chosen so that middle grey stays where it is.
    let developed = response / (response + pow(GREY, CONTRAST) * (1.0 - GREY) / GREY);
    let brightness = dot(developed, vec3f(0.2126, 0.7152, 0.0722));
    return clamp(mix(vec3f(brightness), developed, 1.2), vec3f(0.0), vec3f(1.0));
}

// How far away what a pixel shows is, in metres.
fn away_at(uv: vec2f) -> f32 {
    let pixel = vec2i(uv * vec2f(textureDimensions(depth)));
    let d = max(textureLoad(depth, pixel, 0), textureLoad(surface, pixel, 0));
    return frame.clouds.z / max(d, 1e-6);
}

// The picture at a pixel: what the shutter saw while it was open if anything moved there,
// and else a little sharper than it is, because blending frames softens. Every place is
// blurred along its own motion, and what passes in front of it spreads its streak over
// that, never the other way round. So the player's own car stays sharp in front of a road
// that flies past ("A Fast and Stable Feature-Aware Motion Blur Filter", Guertin 2014).
fn exposed(uv: vec2f, noise: f32) -> vec3f {
    // It is open for less than half of the time between two frames.
    const SHUTTER = 0.42;
    // The width of the squares in glow.wgsl. No streak reaches further to one side.
    const SQUARE = 24;
    const LONGEST = 2.0 * f32(SQUARE);
    let size = vec2f(textureDimensions(scene));
    let pixel = vec2i(uv * size);
    let speed = textureLoad(speeds, pixel / SQUARE, 0);
    let long = min(speed.z * SHUTTER, LONGEST);
    // A picture that stands on its own is taken with a very short exposure.
    if long < 1.0 || frame.lens.x > 0.5 {
        return sharpened(uv, 0.42);
    }
    let own = textureLoad(scene, pixel, 0);
    let own_way = moved_by(own.a) * size * SHUTTER;
    let own_long = min(length(own_way), LONGEST);
    // Between a sharp place and a streak there is no border.
    let still = 1.0 - smoothstep(1.0, 3.0, own_long);
    var sharp = own.rgb;
    if still > 0.0 {
        sharp = mix(own.rgb, sharpened(uv, 0.42), still);
    }
    let streak = own_way * (own_long / max(length(own_way), 1e-3));
    if speed.w > 0.4 * speed.z {
        // Everything around moves alike, as a road does, and nothing is in front of
        // anything else.
        let count = i32(clamp(0.28 * own_long + 1.0, 3.0, 12.0));
        var sum = vec3f(0.0);
        for (var i = 0; i < count; i++) {
            let at = (f32(i) + noise) / f32(count) - 0.5;
            sum += textureSampleLevel(scene, picture_sampler, uv + streak / size * at, 0.0).rgb;
        }
        return mix(sum / f32(count), sharp, still);
    }
    let own_away = away_at(uv);
    let last = vec2i(size) - 1;
    // Its own streak: more of the same thing, and what lies behind it, but neither what is
    // in front nor what is as close and moves in another way, as a car does on a road.
    var behind = vec4f(sharp, 1.0) * 0.25;
    if still < 1.0 {
        let count = i32(clamp(0.2 * own_long + 1.0, 2.0, 8.0));
        for (var i = 0; i < count; i++) {
            let off = streak * ((f32(i) + noise) / f32(count) - 0.5);
            let at = clamp(pixel + vec2i(round(off)), vec2i(0), last);
            let there = textureLoad(scene, at, 0);
            let further = depths_apart(own_away, away_at((vec2f(at) + 0.5) / size));
            let other = length(moved_by(there.a) * size * SHUTTER - own_way) / (0.35 * own_long + 1.0);
            let alike = clamp(1.5 - other, 0.0, 1.0) * clamp(1.0 + further, 0.0, 1.0);
            behind += vec4f(there.rgb, 1.0) * max(alike, clamp(further, 0.0, 1.0));
        }
    }
    let place = mix(behind.rgb / behind.a, sharp, still);
    // What passes in front of it. Of something slow only a short piece can have been here,
    // but it stayed for longer.
    let way = normalize(speed.xy * size);
    let count = i32(clamp(0.25 * long + 1.0, 3.0, 10.0));
    var front = vec4f(0.0);
    for (var i = 0; i < count; i++) {
        let off = long * ((f32(i) + noise) / f32(count) - 0.5);
        let at = clamp(pixel + vec2i(round(way * off)), vec2i(0), last);
        let closer = clamp(-depths_apart(own_away, away_at((vec2f(at) + 0.5) / size)), 0.0, 1.0);
        if closer > 0.0 {
            let there = textureLoad(scene, at, 0);
            let their_long = min(abs(dot(moved_by(there.a) * size, way)) * SHUTTER, LONGEST);
            let reaches = clamp(0.5 * their_long - abs(off) + 0.5, 0.0, 1.0) * f32(their_long > 1.0);
            front += vec4f(there.rgb, 1.0) * closer * reaches * min(long / max(their_long, 1.0), 3.0);
        }
    }
    front /= max(f32(count), front.a);
    return front.rgb + (1.0 - front.a) * place;
}

// Lays the soft parts of the picture over the sharp one.
fn focused(uv: vec2f, sharp: vec3f) -> vec3f {
    // Where this pixel of the window lies in the shaken frame. The outline of something sharp
    // is as smooth as the four samples of the four pixels around it can make it.
    let at = uv + vec2f(lens.shake_x, -lens.shake_y) * 0.5;
    let soft = textureSampleLevel(unsharp, picture_sampler, at, 0.0).r;
    let far = textureSampleLevel(behind, picture_sampler, uv, 0.0);
    let near = textureSampleLevel(before, picture_sampler, uv, 0.0);
    let light = mix(sharp, far.rgb / max(far.a, 1e-3), soft * smoothstep(0.02, 0.2, far.a));
    return near.rgb + (1.0 - near.a) * light;
}

// How much further away one thing is than another: more than 1 if it is clearly behind it,
// less than -1 if it is clearly in front, and close to 0 on the same surface.
fn depths_apart(from_here: f32, there: f32) -> f32 {
    let apart = (there - from_here) / min(there, from_here);
    return sign(apart) * max(7.0 * abs(apart) - 0.4, 0.0);
}

// A light unsharp mask, which never makes a pixel darker than its darkest neighbour or
// brighter than its brightest.
fn sharpened(uv: vec2f, strength: f32) -> vec3f {
    let light = textureSampleLevel(scene, picture_sampler, uv, 0.0).rgb;
    let texel = 1.0 / vec2f(textureDimensions(scene));
    var low = light;
    var high = light;
    var around = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let way = vec2f(f32(i & 1) * 2.0 - 1.0, 0.0);
        let offset = select(way, way.yx, i >= 2) * texel;
        let near = textureSampleLevel(scene, picture_sampler, uv + offset, 0.0).rgb;
        around += near;
        low = min(low, near);
        high = max(high, near);
    }
    return clamp(light + strength * (light - 0.25 * around), low, high);
}

// Without the sun all colours are weaker. The haze of the rain is in the air (`mist` in sky_maps.wgsl), its clouds are in the
// sky (light.wgsl), and its drops are in rain.wgsl. Matches `taken` in hand.wgsl.
fn weathered(clear: vec3f) -> vec3f {
    return mix(clear, dot(clear, vec3f(0.21, 0.72, 0.07)) * vec3f(0.95, 1.0, 0.99), 0.48 * frame.weather.x);
}

// The glare of the sun: in a lens, as in an eye, a little of so much light goes astray and
// lies around the disc, also over whatever stands in front of the sky there. Most of it stays
// close to the disc, and a faint veil reaches some degrees further.
fn glare(uv: vec2f) -> vec3f {
    // Half the height of a picture, one metre ahead, through the lens that this is made for.
    const NORMAL = 0.4142;
    let off = vec2f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0) * eye.at.zw - eye.at.xy;
    let away = length(off);
    // On the film the glow at the disc is as wide whatever the lens. A long one shows the sun
    // large, with a narrow rim of it, and what passes in front of the disc keeps its shape.
    let wide = SUN_SHOWN * min(eye.at.w / NORMAL, 1.0);
    let rim = abs(away - SUN_SHOWN + wide) / wide;
    let far = away / SUN_SHOWN;
    let core = 40.0 / ((1.0 + rim * rim) * (1.0 + rim * rim)) + 0.5 / (1.0 + far * far / 16.0);
    // Dazzle measures the visible fraction of the disc through foliage.
    // Only that fraction can throw a broad veil across a silhouette.
    let low = low_sun();
    let radius = mix(0.076, 0.115, low);
    let roll = 1.0 + away * away / (radius * radius);
    let veil = mix(vec3f(0.78, 0.46, 0.86), vec3f(1.58, 1.36, 0.92), low);
    return eye.sun.rgb * (core + flare(off, far) + clear_day() * veil / (roll * roll));
}

// The flare of a sun that is partly hidden, between leaves or behind the edge of a roof: a
// star of rays from the blades of the lens, and faint discs on the other side of the picture
// from the light that is thrown back and forth between its glasses. The full disc has the
// glare alone, which would outshine all of that.
fn flare(off: vec2f, far: f32) -> f32 {
    let peeks = smoothstep(0.01, 0.10, eye.sun.a) * (1.0 - 0.8 * smoothstep(0.40, 0.95, eye.sun.a));
    if peeks < 0.01 { return 0.0; }
    let turn = atan2(off.y, off.x);
    let long = 6.5 * (1.0 + 0.35 * sin(3.0 * turn + 1.0));
    let rays = pow(abs(cos(4.0 * turn + 0.5)), 50.0) + 0.35 * pow(abs(cos(7.0 * turn + 1.9)), 70.0);
    var light = 5.0 * rays * exp(-far / long);
    // Where the discs are along the line from the sun through the middle, and how large.
    let places = array(vec2f(0.35, 0.022), vec2f(0.62, 0.050), vec2f(1.05, 0.085));
    let here = off + eye.at.xy;
    for (var i = 0; i < 3; i++) {
        let away = length(here + eye.at.xy * places[i].x) / (places[i].y * eye.at.w / 0.4142);
        light += 0.09 * (1.0 - smoothstep(0.88, 1.0, away)) * (0.45 + 0.55 * away * away);
    }
    return peeks * light;
}

@fragment
fn develop(in: Varyings) -> @location(0) vec4f {
    let noise = noise_at(in.position.xy);
    if !sky_engine() {
        return vec4f(srgb(film(sharpened(in.uv, 0.3))) + (noise - 0.5) / 255.0, 1.0);
    }
    let way = bent(in.uv);
    return developed(Varyings(in.position, way.xy), exposed(way.xy, noise) * (1.0 + way.z));
}

// The same for Play through a lens.
@fragment
fn develop_focused(in: Varyings) -> @location(0) vec4f {
    let way = bent(in.uv);
    return developed(Varyings(in.position, way.xy), focused(way.xy, exposed(way.xy, noise_at(in.position.xy))) * (1.0 + way.z));
}

fn developed(in: Varyings, seen: vec3f) -> vec4f {
    if frame.weather.x > 0.0 || frame.weather.y > 0.0 {
        return printed(in, weathered(seen));
    }
    return printed(in, seen);
}

// What becomes of light on its way through the lens and on the film.
fn printed(in: Varyings, seen: vec3f) -> vec4f {
    var light = seen;
    let halo = textureSampleLevel(glow, picture_sampler, in.uv, 0.0);
    let daylight = clear_day() * (1.0 - frame.lens.z);
    light = mix(light, halo.rgb, 0.05 - 0.026 * daylight);
    // Tint the bloom with the local light. Roll off the very brightest
    // sources so a reflection never erases the outline in front of it.
    let hue = halo.rgb / max(dot(halo.rgb, BRIGHT), 0.05);
    light += hue * daylight * (0.075 * halo.a / (1.0 + 0.52 * halo.a));
    if eye.sun.a > 0.002 {
        light += glare(in.uv);
    }
    light *= eye.exposure * exp2(frame.film.x) * gathered(in.uv);
    if frame.day.w > 0.0 {
        light = by_night(light);
    }
    var colour = srgb(stock(light));
    if frame.film.w > 0.0 {
        colour = drained(colour, in.uv);
    }
    return vec4f(grainy(colour, in.position.xy), 1.0);
}

// As it ends for somebody the colours go, as on film that has been bleached: what is left is hard, and dark in the
// corners. After that all of it turns as red as blood.
fn drained(colour: vec3f, uv: vec2f) -> vec3f {
    const MIDDLE = 0.42;
    let gone = min(frame.film.w, 1.0);
    let grey = dot(colour, BRIGHT);
    let hard = clamp((grey - MIDDLE) * (1.0 + 0.42 * gone) + MIDDLE - 0.05 * gone, 0.0, 1.0);
    let off = (uv - 0.5) * vec2f(frame.lens.y, 1.0) / length(0.5 * vec2f(frame.lens.y, 1.0));
    let bleached = mix(colour, hard * vec3f(1.0, 0.975, 0.945), gone) * (1.0 - 0.55 * gone * dot(off, off));
    let blood = vec3f(0.10, 0.0, 0.0) + hard * vec3f(1.05, 0.13, 0.10);
    return mix(bleached, blood, max(frame.film.w - 1.0, 0.0));
}
