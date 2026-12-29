// Water in the air, where something hits it or drives through it, and what crashes
// throw around. The CPU throws every handful once, and from then on this knows where
// it flies. A handful of water is no picture. Most of it leaves as a thread, whose tip is
// faster than its end: it gets longer and thinner and comes apart into drops, each of which
// falls by itself. The rest are single drops that fly wherever they like. Matches splash.rs.

const SPLINTERS = 1.0;
const SPARKS = 2.0;
const DUST = 3.0;

// How many pieces the thread of a handful has, and how many drops there are beside it. With one
// more for mist, dust, sparks and splinters they are the pieces of a handful. Match splash.rs.
const STRUNG = 34u;
const STRAY = 20u;
// For how many seconds a picture is open: so far a drop is drawn out along its way.
const OPEN = 0.007;

struct Thrown {
    // Where it left the water, and when.
    @location(0) place: vec3f,
    @location(1) born: f32,
    @location(2) velocity: vec3f,
    // Seconds until it is gone.
    @location(3) lasts: f32,
    // How large it is, how high the water stands there, what it is made of with how
    // fine its drops are behind the point, from 0 for lumps to 1 for mist, and a
    // number of its own.
    @location(4) kind: vec4f,
}

struct Flying {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // From -1 to 1, across and along its flight.
    @location(1) corner: vec2f,
    // Two numbers of its own.
    @location(2) @interpolate(flat) lot: vec2f,
    // As a share of its life.
    @location(3) @interpolate(flat) age: f32,
    @location(4) @interpolate(flat) kind: vec4f,
    // Which way both of them point.
    @location(5) @interpolate(flat) aside: vec3f,
    @location(6) @interpolate(flat) along: vec3f,
    // For a drop how much of its pixels it covers. Less than nothing for all else.
    @location(7) @interpolate(flat) drop: f32,
    // From 0 for a round drop to 1 for a piece of a thread.
    @location(8) @interpolate(flat) drawn: f32,
}

// Where something is after so many seconds, and how fast.
struct Flight {
    place: vec3f,
    velocity: vec3f,
}

// The air takes along by `drag` in every second what flies through it, while it falls with so
// much of its weight: fine drops end up as fast as the wind, large ones hardly feel it.
fn flown(place: vec3f, velocity: vec3f, drag: f32, weight: f32, air: vec3f, seconds: f32) -> Flight {
    let ends = air - vec3f(0.0, 9.81 * weight / drag, 0.0);
    let left = exp(-drag * seconds);
    return Flight(place + ends * seconds + (velocity - ends) * ((1.0 - left) / drag), ends + (velocity - ends) * left);
}

fn ball(a: f32, b: f32) -> vec3f {
    let up = 2.0 * a - 1.0;
    let flat = sqrt(max(1.0 - up * up, 0.0));
    return vec3f(flat * cos(6.2832 * b), up, flat * sin(6.2832 * b));
}

@vertex
fn flying(@builtin(vertex_index) index: u32, it: Thrown) -> Flying {
    var result: Flying;
    // Behind the camera, where nothing is drawn.
    result.position = vec4f(0.0, 0.0, -1.0, 1.0);
    let seconds = frame.time - it.born;
    let size = it.kind.x;
    let level = it.kind.y;
    let stuff = floor(it.kind.z);
    let fine = fract(it.kind.z) / 0.99;
    let piece = index / 6u;
    let water = stuff < 0.5;
    let mist = water && fine > 0.98;
    // The first piece is mist or what is dry, and the others are water.
    if seconds < 0.0 || seconds >= it.lasts || (piece == 0u) == (water && !mist) {
        return result;
    }
    let whole = vec2i(i32(it.kind.w * 8191.0), i32(it.kind.w * 911.0));
    let own = whole + vec2i(i32(piece) * 57, i32(piece) * 131);
    let lot = vec2f(hash(own), hash(own + vec2i(37, 11)));
    var corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let corner = corners[index % 6u];
    // As wide as a pixel is there.
    let away = length(it.place - frame.eye);
    let pixel = away * 2.0 * length(frame.up) / f32(textureDimensions(solid).y);

    let blows = frame.wind.xy * wind_at(it.place.xz);
    let air = vec3f(blows.x, 0.0, blows.y);
    let fast = length(it.velocity);
    var flight: Flight;
    var half = vec2f(size);
    var tilt = 0.0;
    result.drop = -1.0;
    if piece > 0u {
        let more = vec4f(hash(own + vec2i(5, 71)), hash(own + vec2i(83, 29)), hash(own + vec2i(61, 3)), hash(own + vec2i(17, 97)));
        let n = piece - 1u;
        // The larger the handful, the thicker its thread, and the finer it is torn, the thinner.
        let large = clamp(size, 0.02, 0.40) * mix(1.0, 0.45, fine);
        var round = 0.0008 + large * (0.004 + 0.026 * pow(more.x, 5.0));
        var start = it.place;
        var velocity = it.velocity;
        var gap = 0.0;
        if n < STRUNG {
            // From its slow end to its fast tip. The end is still in the water as the tip leaves.
            let s = (f32(n) + lot.x) / f32(STRUNG);
            let turn = 6.2832 * vec2f(hash(whole + vec2i(3, 5)), hash(whole + vec2i(7, 2)));
            let bends = 0.05 + 0.15 * hash(whole + vec2i(19, 23));
            let forward = it.velocity / max(fast, 0.05);
            let beside = normalize(cross(forward, vec3f(0.31, 0.17, 0.93)));
            let across = cross(forward, beside);
            velocity = it.velocity * (0.55 + 0.52 * s)
                + fast * bends * (beside * sin(turn.x + 2.3 * s) + across * sin(turn.y + 3.1 * s))
                + ball(more.y, more.z) * (0.12 + 0.045 * fast);
            let breaks = smoothstep(0.03, 0.17, seconds * (0.7 + 0.6 * lot.y));
            // As it comes apart its water gathers in a few larger drops, and the rest gets thin.
            let bead = large * (0.005 + 0.021 * more.x * more.x);
            let strand = large * (0.028 - 0.013 * s) * (0.5 + 1.0 * more.w) / sqrt(1.0 + 7.0 * seconds);
            round = mix(strand, bead, breaks) + 0.0008;
            gap = 0.42 * fast * seconds / f32(STRUNG) * (1.0 - breaks);
        } else {
            start += ball(lot.x, lot.y) * (0.35 * size * more.z);
            velocity = it.velocity * (0.55 + 0.60 * lot.x) + ball(more.y, more.z) * ((0.07 + 0.30 * more.w * more.w) * fast + 0.10 + 0.40 * more.w);
        }
        flight = flown(start, velocity, 0.8 + 0.0013 / round, 1.0, air, seconds);
        if flight.place.y < level - round {
            return result;
        }
        // Never thinner than a pixel, or it would come and go: it covers only a part of that.
        half = vec2f(max(round, 0.60 * pixel));
        half.y += gap;
        result.drop = round / half.x;
        result.drawn = gap / (gap + round);
    } else if mist {
        flight = flown(it.place, it.velocity, 3.4, 0.30, air, seconds);
        half = vec2f(size * (0.7 + 2.6 * seconds / it.lasts));
        tilt = 6.0 * (lot.y - 0.5);
        if flight.place.y < level - half.x {
            return result;
        }
    } else {
        // Dust hangs in the air and rises a little.
        let dusty = stuff == DUST;
        let drag = select(select(0.35, 0.9, stuff == SPARKS), 3.2, dusty);
        half = vec2f(select(max(size, 0.55 * pixel), size * (0.7 + 2.6 * seconds / it.lasts), dusty));
        tilt = select(0.0, 6.0 * (lot.y - 0.5), dusty);
        flight = flown(it.place, it.velocity, drag, select(1.0, -0.03, dusty), select(vec3f(0.0), air, dusty), seconds);
        if flight.place.y < level - size {
            return result;
        }
    }
    let offset = flight.place - frame.eye;
    let toward = offset / max(length(offset), 0.1);
    // Its long side follows its flight, as the camera sees that.
    let across_view = flight.velocity - toward * dot(flight.velocity, toward);
    let speed = length(across_view);
    let ahead = select(normalize(frame.up), across_view / max(speed, 1e-4), speed > 0.05);
    let side = normalize(cross(ahead, toward));
    let along = ahead * cos(tilt) + side * sin(tilt);
    let aside = side * cos(tilt) - ahead * sin(tilt);
    if piece > 0u {
        let round = half.y;
        half.y += 0.5 * speed * OPEN;
        // What is drawn out covers less of every place that it passes.
        result.drop *= pow(round / half.y, 0.55);
    } else if stuff == SPARKS {
        half.y = max(0.5 * speed * 0.022, half.x);
    }
    let world = flight.place + aside * (corner.x * half.x) + along * (corner.y * half.y);
    result.position = frame.view_projection * vec4f(world, 1.0);
    result.world = world;
    result.corner = corner;
    result.lot = lot;
    result.age = seconds / it.lasts;
    result.kind = it.kind;
    result.aside = aside;
    result.along = along;
    return result;
}

@fragment
fn shade_flying(in: Flying) -> @location(0) vec4f {
    let stuff = floor(in.kind.z);
    if in.drop >= 0.0 {
        return shade_drop(in);
    }
    let round = 1.0 - smoothstep(0.25, 1.0, length(in.corner));
    if stuff > 0.5 {
        return shade_dry(in, stuff, round);
    }
    return shade_haze(in, round);
}

// A single drop, or a piece of a thread. It turns what is behind it upside down: its lower half is
// as bright as the sky and its upper half as dark as the water, and somewhere on it stands the sun.
fn shade_drop(in: Flying) -> vec4f {
    // A thread has no ends between its pieces.
    let y = in.corner.y * mix(1.0, 0.45, in.drawn);
    let r = length(vec2f(in.corner.x, y));
    let cover = (1.0 - smoothstep(0.60, 1.0, r)) * in.drop * (1.0 - smoothstep(0.90, 1.0, in.age));
    let metres = distance(frame.eye, in.world);
    let near = smoothstep(0.25, 0.9, metres);
    if cover * near < THINNEST {
        discard;
    }
    let view = (frame.eye - in.world) / metres;
    let normal = in.aside * in.corner.x + in.along * y + view * sqrt(max(1.0 - r * r, 0.0));
    let lit = sun_on_leaves(in.world, vec3f(0.0, 1.0, 0.0));
    let sky = skylight(vec3f(0.0, 1.0, 0.0)) / PI;
    let sea = 0.30 * sky + light.sun * lit * 0.035;
    under_lamps(in.world, vec3f(0.0));
    let through = mix(sky, sea, smoothstep(-0.7, 0.6, normal.y));
    let edge = fresnel(max(dot(normal, view), 0.0));
    // Most of the sun goes on almost the way it came, so drops in front of it are the brightest.
    let behind = max(dot(-view, frame.sun), 0.0);
    let glint = pow(max(dot(normal, normalize(view + frame.sun)), 0.0), 60.0);
    let sun = light.sun * lit / PI * (0.20 + 1.9 * pow(behind, 7.0) + 2.6 * glint);
    let own = mix(0.85 * through, sky, edge) + sun + from_lamps(normal) * 0.4 / PI;
    let screen = in.position.xy / vec2f(textureDimensions(solid));
    let colour = through_air(own, screen, metres) * light.exposure;
    return vec4f(min(colour, vec3f(6.0e4)), clamp(cover * near * mix(0.75, 1.0, edge), 0.0, 1.0));
}

// Drops too small to be seen by themselves: a cloud that the wind takes along and thins out.
fn shade_haze(in: Flying, round: f32) -> vec4f {
    let cloud = textureSampleLevel(foam_map, wave_sampler, in.lot + in.corner * 0.09 + vec2f(0.03, 0.07) * in.age, 0, 1.0).b;
    var cover = 0.075 * round * smoothstep(0.22, 0.75, cloud + 0.25 * round) * pow(1.0 - in.age, 1.3) * smoothstep(0.0, 0.10, in.age);
    let screen = in.position.xy / vec2f(textureDimensions(solid));
    let behind = frame.clouds.z / max(textureLoad(solid_depth, vec2i(in.position.xy), 0), 1e-7);
    let here = frame.clouds.z / in.position.z;
    // It has no edge where it touches something, or the water.
    cover *= smoothstep(0.0, 0.6 * in.kind.x + 0.05, behind - here) * smoothstep(0.5, 2.0, here);
    cover *= smoothstep(-0.05, 0.9 * in.kind.x, in.world.y - in.kind.y);
    if cover < THINNEST {
        discard;
    }
    let metres = distance(frame.eye, in.world);
    let view = (frame.eye - in.world) / metres;
    let lit = sun_on_leaves(in.world, vec3f(0.0, 1.0, 0.0));
    under_lamps(in.world, vec3f(0.0));
    let around = skylight(vec3f(0.0, 1.0, 0.0)) + from_lamps(vec3f(0.0, 1.0, 0.0));
    let falling = light.sun * lit * (0.42 + 1.3 * pow(max(dot(-view, frame.sun), 0.0), 5.0)) + around;
    let colour = through_air(falling / PI * vec3f(0.82, 0.86, 0.88), screen, metres) * light.exposure;
    return vec4f(min(colour, vec3f(6.0e4)), cover);
}
// Dust, sparks and splinters.
fn shade_dry(in: Flying, stuff: f32, round: f32) -> vec4f {
    let metres = distance(frame.eye, in.world);
    let view = (frame.eye - in.world) / metres;
    let screen = in.position.xy / vec2f(textureDimensions(solid));
    let behind = frame.clouds.z / max(textureLoad(solid_depth, vec2i(in.position.xy), 0), 1e-7);
    let here = frame.clouds.z / in.position.z;
    under_lamps(in.world, vec3f(0.0));
    let above = skylight(vec3f(0.0, 1.0, 0.0)) + from_lamps(vec3f(0.0, 1.0, 0.0));
    if stuff == SPARKS {
        if behind < here { discard; }
        let hot = 1.0 - in.age;
        let glow = mix(vec3f(1.0, 0.20, 0.03), vec3f(1.0, 0.72, 0.36), hot) * (3.0 + 5.0 * hot);
        let core = (1.0 - smoothstep(0.3, 1.0, abs(in.corner.x))) * smoothstep(0.0, 0.15, hot);
        if core < THINNEST { discard; }
        return vec4f(glow * own_light() / 0.6 * light.exposure, core);
    }
    let lit = sun_on_leaves(in.world, vec3f(0.0, 1.0, 0.0));
    if stuff == SPLINTERS {
        if behind < here || abs(in.corner.x) + abs(in.corner.y) > 1.1 { discard; }
        // They turn as they fly, and flash whenever they mirror the sun. What is
        // smaller than a pixel covers only a part of it.
        let turn = frame.time * (9.0 + 14.0 * in.lot.x) + 40.0 * in.lot.y;
        let flash = pow(abs(sin(turn)), 30.0);
        let own = above / PI * (0.30 + 0.35 * abs(cos(turn * 0.7))) + light.sun * lit * flash * 0.22;
        let colour = through_air(own * vec3f(0.80, 1.0, 0.94), screen, metres) * light.exposure;
        let share = clamp(in.kind.x / max(0.0011 * metres * length(frame.up), 1e-4), 0.25, 1.0);
        return vec4f(min(colour, vec3f(6.0e4)), (0.22 + 0.6 * flash) * share);
    }
    let puff = textureSampleLevel(foam_map, wave_sampler, in.lot + in.corner * 0.11 + vec2f(0.02 * in.age, 0.05 * in.age), 0, 1.0).b;
    let shape = smoothstep(0.18, 0.75, puff * 0.75 + 0.55 * round - 0.16) * round;
    let fades = smoothstep(0.0, 0.10, in.age) * pow(1.0 - in.age, 1.3);
    var cover = shape * fades * 0.30;
    cover *= smoothstep(0.0, 0.5 * in.kind.x + 0.05, behind - here) * smoothstep(0.5, 1.8, here);
    if cover < THINNEST { discard; }
    let colour = vec3f(0.42, 0.37, 0.30);
    // Light goes around in a cloud, so that it is bright from all sides.
    let through = 0.35 * pow(max(dot(-view, frame.sun), 0.0), 4.0);
    let side = 0.5 + 0.35 * dot(normalize(in.aside * in.corner.x + in.along * in.corner.y + 0.4 * view), frame.sun);
    let falls = light.sun * lit * (0.42 * side + through) + 0.8 * above + 0.2 * light.ground.rgb;
    return vec4f(through_air(falls * colour / PI, screen, metres) * light.exposure, cover);
}
