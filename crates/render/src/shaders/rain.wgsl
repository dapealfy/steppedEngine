// Rain: drops of clear water, and each of them is a small lens. A drop has no colour of its own but shows whatever is
// around it, upside down: its lower end is as bright as the sky and its upper end as dark as the street, wherever it
// falls. Where drops land they throw up a few smaller ones. All of them are drawn over the finished picture, because
// they are somewhere else in each of the frames that are blended into it, and none would be left. Follows light.wgsl
// and output.wgsl. Matches rain.rs.

const KINDS = 4u;

struct Rain {
    // For each box of air around the camera and each kind of drops in it: how far these have come, seen from the
    // middle of the box and in parts of it.
    come: array<vec4f, 12>,
    // How fast each kind moves past the camera, in metres a second, and how thick half of a drop is, in metres.
    kinds: array<vec4f, 4>,
    // How wide each box is, how far ahead of the camera its middle is, and how far away its drops begin to fade and
    // are gone, all in metres.
    boxes: array<vec4f, 3>,
    // The number of the first drop in each box.
    first: vec4u,
    // The map of roofs: its middle, east and south, and between them how high its upper end is. Then how close to the
    // camera the first drops are, in metres.
    roofs: vec4f,
    // The square of ground on which one sees drops land: how far it has come, as the boxes have, and how far ahead of
    // the camera its middle is, east and south.
    ground: vec4f,
}

@group(0) @binding(13) var<uniform> rain: Rain;
// What one sees from straight above: where there is something, nothing falls below it.
@group(0) @binding(14) var roofs: texture_depth_2d;

// How wide the map of roofs is and how far down it reaches, and how wide that square of ground is, in metres.
const ROOFS_WIDE = 64.0;
const ROOFS_DEEP = 120.0;
const GROUND_WIDE = 24.0;

struct Drop {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    // Across the drop and along it, from -1 to 1. Its head is at 1.
    @location(1) at: vec2f,
    // Which way both of them point in the world.
    @location(2) @interpolate(flat) aside: vec3f,
    @location(3) @interpolate(flat) along: vec3f,
    // How many metres ahead of the camera it is, how many times as long as wide, how many pixels half of its width
    // has, and how much of them it covers.
    @location(4) @interpolate(flat) own: vec4f,
    // What it catches of the light of lamps.
    @location(5) @interpolate(flat) lamps: vec3f,
}

// Four numbers from 0 to 1 that belong to one drop.
fn four_of(number: u32) -> vec4f {
    var v = number * vec4u(1664525u, 2246822519u, 3266489917u, 668265263u) + vec4u(1013904223u, 374761393u, 2654435761u, 1103515245u);
    v ^= v >> vec4u(15u);
    v *= vec4u(2246822519u, 3266489917u, 668265263u, 1664525u);
    v ^= v >> vec4u(13u);
    return vec4f(v >> vec4u(8u)) / 16777216.0;
}

// Whether a roof or a bridge keeps the rain off a place.
fn is_dry(world: vec3f) -> bool {
    let at = (world.xz - rain.roofs.xz) / ROOFS_WIDE + 0.5;
    if any(at <= vec2f(0.0)) || any(at >= vec2f(1.0)) {
        return false;
    }
    let deep = textureLoad(roofs, vec2i(at * vec2f(textureDimensions(roofs))), 0);
    return rain.roofs.y - deep * ROOFS_DEEP > world.y + 0.05 && deep < 1.0;
}

@vertex
fn fall(@builtin(vertex_index) index: u32, @builtin(instance_index) number: u32) -> Drop {
    // For so many seconds a picture is open, and so far a drop is drawn out along its way: close to the camera hardly at
    // all, so that one sees what it is, and further away a little more, or those that are only dots would look like snow.
    const OPEN = vec2f(0.002, 0.009);
    var it: Drop;
    // Behind the camera, where nothing is drawn.
    it.position = vec4f(0.0, 0.0, -1.0, 1.0);
    let kind = number % KINDS;
    let box = u32(number >= rain.first.y) + u32(number >= rain.first.z);
    let size = rain.boxes[box];
    let luck = four_of(number);
    // The box is full of drops that come in again at its top, or in front of the camera, as they leave it.
    let offset = (fract(luck.xyz + rain.come[box * KINDS + kind].xyz) - 0.5) * size.x + frame.forward * size.y;
    let ahead = dot(offset, frame.forward);
    let away = length(offset);
    let nearest = rain.roofs.w;
    if ahead < nearest || away > size.w {
        return it;
    }
    // Where its head is on the picture one metre ahead, and where that was when the shutter opened.
    let plane = vec2f(length(frame.right), length(frame.up));
    let right = frame.right / plane.x;
    let above = frame.up / plane.y;
    let before = offset - rain.kinds[kind].xyz * mix(OPEN.x, OPEN.y, smoothstep(3.0, 14.0, ahead));
    let head = vec2f(dot(offset, right), dot(offset, above)) / ahead;
    let tail = vec2f(dot(before, right), dot(before, above)) / max(dot(before, frame.forward), 0.5 * nearest);
    let middle = 0.5 * (head + tail);
    if any(abs(middle) > plane + 0.08) || is_dry(frame.eye + offset) {
        return it;
    }
    let way = head - tail;
    let far = length(way);
    let along = select(vec2f(0.0, -1.0), way / far, far > 1e-5);
    let aside = vec2f(-along.y, along.x);
    // Never thinner than a pixel, or it would come and go: it covers only a part of that.
    let pixel = 2.0 * plane.y / f32(textureDimensions(scene).y);
    let round = rain.kinds[kind].w * (0.75 + 0.5 * luck.w) / ahead;
    let thick = max(round, 0.6 * pixel);
    let long = 0.5 * far + thick;
    // With room for its smooth edge.
    let corner = (vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0) * (vec2f(thick, long) + pixel);
    let on = (middle + aside * corner.x + along * corner.y) / plane;
    it.position = vec4f(on, 0.5, 1.0);
    it.uv = on * vec2f(0.5, -0.5) + 0.5;
    it.at = corner / vec2f(thick, long);
    it.aside = right * aside.x + above * aside.y;
    it.along = right * along.x + above * along.y;
    let shown = smoothstep(nearest, 2.0 * nearest, ahead) * (1.0 - smoothstep(size.z, size.w, away));
    // What is drawn out covers less of every place that it passes, and what is thinner than a pixel less of that. But far
    // away there are many more drops than one could draw, so each of those stands for a few.
    it.own = vec4f(ahead, long / thick, thick / pixel, sqrt(round / thick) * shown * pow(thick / long, 0.35));
    it.lamps = lamps_through(frame.eye + offset, offset / away);
    return it;
}

// What a drop catches of the light of lamps. Most of it goes on through the drop, so those behind it are the brightest,
// but some of it comes back.
fn lamps_through(world: vec3f, way: vec3f) -> vec3f {
    under_lamps(world, vec3f(0.0));
    return (from_lamps(way) + 0.4 * from_lamps(-way)) * (light.exposure / PI);
}

// The sky, and the ground, where neither is in the picture.
fn beyond(way: vec3f) -> vec3f {
    let sky = weathered(skylight(vec3f(0.0, 1.0, 0.0)) * (light.exposure / PI));
    let ground = weathered(light.ground.rgb * (light.exposure / PI));
    return mix(ground, sky, smoothstep(-0.12, 0.25, way.y));
}

// What there is in a direction: what the picture shows there as far as it reaches, `spread` parts of its height
// wide, and `sharp` from 0 to 1.
fn around(way: vec3f, spread: f32, sharp: f32) -> vec3f {
    let ahead = dot(way, frame.forward);
    let on = vec2f(dot(way, frame.right) / dot(frame.right, frame.right), dot(way, frame.up) / dot(frame.up, frame.up)) / max(ahead, 0.02);
    let inside = (1.0 - smoothstep(0.80, 1.0, max(abs(on.x), abs(on.y)))) * step(0.02, ahead);
    let own = beyond(way);
    if inside <= 0.0 {
        return own;
    }
    let uv = on * vec2f(0.5, -0.5) + 0.5;
    var sum = vec3f(0.0);
    for (var i = 0; i < 4; i++) {
        let corner = vec2f(f32(i & 1), f32(i >> 1u)) * 2.0 - 1.0;
        let off = vec2f(corner.x + 0.4 * corner.y, corner.y - 0.4 * corner.x) * 0.5 * spread;
        let at = clamp(uv + off / vec2f(frame.lens.y, 1.0), vec2f(0.001), vec2f(0.999));
        let soft = textureSampleLevel(glow, picture_sampler, at, 0.0).rgb;
        sum += mix(soft, textureSampleLevel(scene, picture_sampler, at, 0.0).rgb, sharp);
    }
    return mix(own, weathered(0.25 * sum), inside);
}

@fragment
fn shade_drop(in: Drop) -> @location(0) vec4f {
    let long = in.own.y;
    let pixels = in.own.z;
    // Its outline, as the square of how wide it is there: round at the head, and thin at the tail if it is long.
    let narrow = clamp(0.5 * (long - 1.0), 0.0, 1.0);
    let y = clamp(in.at.y, -0.999, 0.999);
    let left = pow(0.5 + 0.5 * y, narrow);
    let widest = narrow / (2.0 + narrow);
    let scale = 1.0 / ((1.0 - widest * widest) * pow(0.5 + 0.5 * widest, narrow));
    let wide = (1.0 - y * y) * left * scale;
    var cover = clamp((sqrt(wide) - abs(in.at.x)) * pixels + 0.5, 0.0, 1.0);
    cover *= clamp((1.0 - abs(in.at.y)) * long * pixels + 1.0, 0.0, 1.0) * in.own.w;
    // Nothing of it is seen behind what is closer.
    cover *= smoothstep(-0.10, 0.10, away_at(in.uv) - in.own.x);
    if cover < 0.004 {
        discard;
    }
    let above = vec3f(0.0, 1.0, 0.0);
    // Of a drop that is hardly larger than a pixel there is only the average of all that it shows.
    var own = 0.5 * (beyond(above) + beyond(-above));
    let detail = smoothstep(0.8, 2.2, pixels);
    var r = 0.6;
    if detail > 0.0 {
        // Which way its surface faces: across, along, and towards the camera. A pixel on its rim has more than the
        // rim in it.
        let inner = 1.0 - 0.5 / max(pixels, 1.0);
        let climbs = left * scale * (narrow * (1.0 - y) - 2.0 * y) * inner;
        let x = clamp(in.at.x, -sqrt(wide), sqrt(wide)) * inner;
        let n = normalize(vec3f(x, -0.5 * climbs / long, sqrt(wide - x * x) + 1e-3));
        r = length(n.xy);
        let out = (in.aside * n.x + in.along * n.y) / max(r, 1e-4);
        let view = normalize(frame.forward + frame.right * (in.uv.x * 2.0 - 1.0) + frame.up * (1.0 - in.uv.y * 2.0));
        // Water bends light towards its middle as it goes in, and once more by as much as it comes out.
        let into = r / 1.333;
        let once = r * sqrt(1.0 - into * into) - n.z * into;
        let bends = view * (1.0 - 2.0 * once * once) - out * (2.0 * once * sqrt(1.0 - once * once));
        let facing = out * r - view * n.z;
        let edge = 0.02 + 0.98 * pow(1.0 - n.z, 5.0);
        let sharp = smoothstep(5.0, 14.0, pixels);
        var shows = around(bends, 0.45 / pixels, sharp) * (1.0 - edge) * (1.0 - edge) + around(view + 2.0 * n.z * facing, 0.02, sharp) * edge;
        // The brightest part of the sky mirrors itself in its shoulder.
        shows += beyond(above) * (0.7 * pow(max(dot(facing, normalize(above - 0.8 * view)), 0.0), 60.0));
        own = mix(own, shows, detail);
    }
    // A lamp is a spark in it. Most of them hang above, and it shows them upside down: at the lower end of its rim, and
    // through its middle one still sees what is behind. Of a small drop only the head sparkles.
    let low = (0.5 + 0.5 * y) * (0.5 + 0.5 * y);
    let lamps = in.lamps * mix(0.15 + 1.3 * low, 0.06 + 2.3 * pow(r, 6.0) * (0.3 + 1.9 * low), detail);
    own += lamps;
    // The smaller it is, the more one sees through it, unless a lamp makes it sparkle.
    let sparkles = dot(lamps, BRIGHT) / max(dot(own, BRIGHT), 1e-5);
    cover *= mix(0.50 + 0.20 * sparkles, 0.92, smoothstep(0.8, 4.5, pixels));
    return vec4f(printed(Varyings(in.position, in.uv), own).rgb, cover);
}

// Half as wide as what a drop throws up can get, and as high, in metres.
const SPRAY = vec2f(0.045, 0.075);

struct Crown {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
    // Across and up from where the drop has landed, in metres.
    @location(1) at: vec2f,
    // How many seconds ago that was, a number of its own, how large a pixel is there, and how far ahead of the camera it
    // is, both in metres.
    @location(2) @interpolate(flat) own: vec4f,
    @location(3) @interpolate(flat) lamps: vec3f,
}

// How far ahead of the camera something is, and behind that how far what the picture shows there: less than nothing
// outside of the picture. `offset` is where it is, seen from the camera.
fn against_picture(offset: vec3f) -> vec2f {
    let ahead = dot(offset, frame.forward);
    let on = vec2f(dot(offset, frame.right) / dot(frame.right, frame.right), dot(offset, frame.up) / dot(frame.up, frame.up)) / max(ahead, 0.1);
    if ahead < 0.3 || any(abs(on) > vec2f(0.999)) {
        return vec2f(ahead, -1.0);
    }
    return vec2f(ahead, away_at(on * vec2f(0.5, -0.5) + 0.5));
}

// Where a pixel shows something, seen from the camera.
fn shown_at(uv: vec2f) -> vec3f {
    let ray = frame.forward + frame.right * (uv.x * 2.0 - 1.0) + frame.up * (1.0 - uv.y * 2.0);
    return ray * away_at(clamp(uv, vec2f(0.0), vec2f(0.999)));
}

// A drop that lands on whatever the picture shows there: streets, roofs, cars and people.
@vertex
fn land(@builtin(vertex_index) index: u32, @builtin(instance_index) number: u32) -> Crown {
    // For so many seconds one sees it, and after so many the next one lands somewhere else.
    const LASTS = 0.17;
    const EVERY = 0.40;
    // How far below the camera one looks for the ground, in metres, in so many steps.
    const DEEP = 9.0;
    const STEPS = 18;
    var it: Crown;
    it.position = vec4f(0.0, 0.0, -1.0, 1.0);
    let turns = frame.time / EVERY + four_of(number).w;
    let age = fract(turns) * EVERY;
    if age >= LASTS {
        return it;
    }
    let luck = four_of(number + 8192u * (u32(max(turns, 0.0)) % 65536u));
    let plan = (fract(luck.xy + rain.ground.xy) - 0.5) * GROUND_WIDE + rain.ground.zw;
    // From above down, the first place that is behind what the picture shows.
    var above = 0.0;
    var below = 0.0;
    var open = false;
    for (var i = 0; i < STEPS; i++) {
        let y = -0.2 - DEEP * pow(f32(i) / f32(STEPS - 1), 1.6);
        let seen = against_picture(vec3f(plan.x, y, plan.y));
        if open && seen.y >= 0.0 && seen.y < seen.x {
            below = y;
            break;
        }
        open = seen.y >= seen.x;
        above = y;
    }
    if below == 0.0 {
        return it;
    }
    for (var i = 0; i < 7; i++) {
        let y = 0.5 * (above + below);
        let seen = against_picture(vec3f(plan.x, y, plan.y));
        if seen.y >= seen.x { above = y; } else { below = y; }
    }
    let offset = vec3f(plan.x, above, plan.y);
    let seen = against_picture(offset);
    // Behind the edge of something closer there is no ground.
    if seen.y < 0.0 || seen.y - seen.x > 0.05 + 0.03 * seen.x || is_dry(frame.eye + offset + vec3f(0.0, 0.3, 0.0)) {
        return it;
    }
    let ahead = seen.x;
    let plane = vec2f(length(frame.right), length(frame.up));
    let right = frame.right / plane.x;
    let up = frame.up / plane.y;
    let foot = vec2f(dot(offset, right), dot(offset, up)) / ahead;
    let pixel = 2.0 * plane.y / f32(textureDimensions(scene).y);
    // On walls nothing lands.
    let uv = foot / plane * vec2f(0.5, -0.5) + 0.5;
    let step = 2.0 / vec2f(textureDimensions(depth));
    let here = shown_at(uv);
    let faces = normalize(cross(shown_at(uv + vec2f(step.x, 0.0)) - here, shown_at(uv + vec2f(0.0, step.y)) - here));
    if abs(faces.y) < 0.6 {
        return it;
    }
    let corner = vec2f(f32(index & 1u) * 2.0 - 1.0, f32(index >> 1u) * 1.25 - 0.25) * SPRAY * (0.7 + 0.6 * luck.z);
    let on = (foot + corner / ahead) / plane;
    it.position = vec4f(on, 0.5, 1.0);
    it.uv = on * vec2f(0.5, -0.5) + 0.5;
    it.at = corner / (0.7 + 0.6 * luck.z);
    it.own = vec4f(age, luck.w, pixel * ahead / (0.7 + 0.6 * luck.z), ahead);
    it.lamps = lamps_through(frame.eye + offset, offset / length(offset));
    return it;
}

@fragment
fn shade_crown(in: Crown) -> @location(0) vec4f {
    // So many small drops fly up and fall back, and this is half as thick as one is, in metres.
    const DROPS = 6;
    const SMALL = 0.0016;
    let t = in.own.x;
    let pixel = in.own.z;
    let p = in.at;
    // The water that they come from: a low heap that is soon gone, and a ring that runs away from it over the ground,
    // which one sees at a slant.
    let ray = normalize(frame.forward + frame.right * (in.uv.x * 2.0 - 1.0) + frame.up * (1.0 - in.uv.y * 2.0));
    let slant = max(-ray.y, 0.08);
    let heap = p / vec2f(0.007 + 0.10 * t, select(0.004, 0.005 + 0.35 * t, p.y > 0.0) + 0.3 * pixel);
    var cover = 0.42 * exp(-dot(heap, heap)) * smoothstep(0.10, 0.02, t);
    let ring = abs(length(vec2f(p.x, p.y / slant)) - 0.006 - 0.20 * t);
    let line = max(0.003, 0.8 * pixel / slant);
    cover = max(cover, 0.30 * (1.0 - smoothstep(0.0, line, ring)) * smoothstep(0.16, 0.05, t) * min(0.003 / line + 0.3, 1.0));
    for (var i = 0; i < DROPS; i++) {
        let luck = fract(vec2f(in.own.y * 7.13, in.own.y * 13.7) + f32(i) * vec2f(0.618, 0.755));
        let flies = vec2f(cos(6.2832 * (f32(i) + luck.x) / f32(DROPS)) * (0.12 + 0.20 * luck.y), 0.65 + 0.55 * luck.x);
        let there = vec2f(flies.x * t, flies.y * t - 4.9 * t * t);
        // Drawn out along its way, as the drops that fall are.
        let way = vec2f(flies.x, flies.y - 9.8 * t) * 0.0025;
        let off = p - there;
        let share = clamp(dot(off, way) / dot(way, way), -1.0, 1.0);
        let small = SMALL * (0.55 + 0.9 * fract(7.0 * luck.y));
        let thick = max(small, 0.6 * pixel);
        let thin = small / thick;
        cover = max(cover, (1.0 - smoothstep(0.3 * thick, 1.2 * thick, length(off - way * share))) * thin * step(0.0, there.y));
    }
    cover *= 0.62 * smoothstep(-0.25, 0.0, away_at(in.uv) - in.own.w) * smoothstep(0.022, 0.008, pixel);
    if cover < 0.004 {
        discard;
    }
    let above = vec3f(0.0, 1.0, 0.0);
    let own = 0.5 * (beyond(above) + beyond(-above)) + 0.8 * in.lamps;
    return vec4f(printed(Varyings(in.position, in.uv), own).rgb, cover);
}
