// Rivers and the pools below waterfalls: water that flows, with white water
// where it is fast, along its banks and where a waterfall lands.

struct Flowing {
    @location(0) position: vec3f,
    @location(1) along: f32,
    @location(2) velocity: vec2f,
    @location(3) across: f32,
    @location(4) foam: f32,
}

struct River {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) velocity: vec2f,
    @location(2) across: f32,
    @location(3) foam: f32,
    @location(4) along: f32,
}

@vertex
fn river(corner: Flowing) -> River {
    return River(
        frame.view_projection * vec4f(corner.position, 1.0),
        corner.position,
        corner.velocity,
        corner.across,
        corner.foam,
        corner.along,
    );
}

struct Carried {
    slope: vec2f,
    rough: f32,
    // How much foam covers it, and how pale its bubbles are.
    foam: vec2f,
}

// Ripples and foam carried along by the water. Two copies take turns, so that
// the pattern never stretches out (flow maps, Vlachos 2010).
fn carried(p: vec2f, velocity: vec2f, dx: vec2f, dy: vec2f, share: vec3f, white: f32) -> Carried {
    const SECONDS = 2.4;
    var result = Carried(vec2f(0.0), 0.0, vec2f(0.0));
    var power = 0.0;
    // Not everywhere at once, or the whole river would seem to pulse.
    let late = patches(p / 11.0);
    for (var copy = 0; copy < 2; copy++) {
        let turns = frame.time / SECONDS + 0.5 * f32(copy) + late;
        let phase = fract(turns);
        let weight = 1.0 - abs(2.0 * phase - 1.0);
        // Every turn begins somewhere else, so that nothing seems to jump back.
        let start = vec2f(1.7, 3.1) * (floor(turns) % 16.0) + f32(copy) * vec2f(7.3, 2.9);
        let moved = p - velocity * ((phase - 0.5) * SECONDS) + start;
        let it = ruffled(moved, dx, dy, share);
        result.slope += weight * it.slope;
        result.rough += weight * weight * it.rough;
        result.foam += weight * churned(moved, dx, dy, white);
        power += weight * weight;
    }
    // Two patterns on top of each other partly cancel out.
    result.slope /= sqrt(power);
    result.rough /= power;
    return result;
}

@fragment
fn shade_river(in: River) -> @location(0) vec4f {
    let p = in.world.xz;
    let dx = dpdx(p);
    let dy = dpdy(p);
    // Metres across, and how many seconds fast water takes to get here.
    let lane = vec2f(in.across * 5.0, in.along / 6.5);
    let lane_dx = dpdx(lane);
    let lane_dy = dpdy(lane);
    let bed = in.world.y - ground_below(p);
    let speed = length(in.velocity);
    // Fast water is rough and throws up standing waves.
    let rapid = smoothstep(1.2, 5.0, speed);
    let calm = smoothstep(0.0, 0.5, bed);
    let share = vec3f(0.0, 0.16 + 0.55 * rapid, (0.36 + 0.75 * rapid) * mix(0.4, 1.0, calm));
    let bank = smoothstep(0.86, 1.0, abs(in.across)) * smoothstep(0.35, 0.0, bed);
    let view = normalize(frame.eye - in.world);
    let made = rippled(p, dx, dy);
    var froth = in.foam;
    var swell = vec2f(0.0);
    if in.along < 0.0 {
        // Below a waterfall: seething where it lands, and rings of waves that run
        // out from there, with foam that comes apart on the way.
        froth = smoothstep(0.30, 1.0, in.foam) * 0.55 + 0.42 * smoothstep(0.0, 0.55, in.foam);
        froth *= 0.75 + 0.5 * patches(p / 1.9 - in.velocity * frame.time * 0.4);
        let away = -in.along + 1.3 * patches(p / 2.3) + 0.7 * patches(p / 0.9 + 3.0);
        let fades = in.foam * (1.0 - 0.5 * in.foam);
        let ring = sin(away * 3.7 - frame.time * 6.0) + 0.6 * sin(away * 6.9 - frame.time * 8.2 + 1.0);
        swell = in.velocity / max(speed, 1e-3) * (0.17 * fades * ring);
    }
    let white = clamp(max(froth, made.w) + 0.10 * bank * smoothstep(0.7, 1.6, speed) + 0.08 * rapid, 0.0, 1.0);
    var moving = carried(p, in.velocity, dx, dy, share, white);
    // Where it shoots down a slope it is as torn as a waterfall: lumps and threads
    // of white with darker water between them, and waves that stay in their place.
    let torrent = smoothstep(2.4, 5.5, speed) * f32(in.along >= 0.0);
    if torrent > 0.0 {
        let push = 0.9 * (patches(p / 5.3) - 0.5) + 0.16 * (patches(p / 1.1 + 5.0) - 0.5);
        let it = strands(lane.x + push, lane.y - frame.time, lane_dx, lane_dy);
        // Rocks below throw them up here and there, not in rows.
        let turns = in.along * 1.12 + 9.0 * patches(p / 4.7 + 1.0);
        let stands = smoothstep(0.35, 0.75, patches(p / 6.1 + 9.0));
        let thick = it.x + 0.34 * (it.y - 0.5) + 0.12 * stands * sin(turns) + 0.16 * (froth - 0.5);
        moving.foam = mix(moving.foam, vec2f(0.95 * smoothstep(0.14, 0.52, thick), 0.0), torrent);
        moving.rough += 0.02 * torrent;
        let ahead = in.velocity / speed;
        swell += torrent * (ahead * (0.30 * stands * cos(turns)) - right_of(ahead) * (1.5 * it.z));
    }
    moving.slope += swell;

    // Where it runs down a slope, all of it leans.
    let face = cross(dpdy(in.world), dpdx(in.world));
    let incline = clamp(-face.xz / select(face.y, 1e-6, abs(face.y) < 1e-6), vec2f(-1.5), vec2f(1.5));
    var look: Look;
    look.slope = moving.slope + faced(made.yz, view) + rained(p, distance(in.world, frame.eye)) + incline;
    look.rough = moving.rough + 0.0001;
    look.absorbed = MURK_OF_RIVERS.absorbed;
    // Bubbles below its surface make fast water pale.
    look.scattered = mix(MURK_OF_RIVERS.scattered, vec3f(0.150, 0.170, 0.140), torrent) + moving.foam.y * BUBBLES;
    look.bed = bed;
    look.share = share;
    look.shine = smoothstep(0.0, 0.05, bed);
    look.skyline = 1e3;
    look.foam = moving.foam.x;
    look.heap = vec3f(0.0, 0.0, 0.85);
    let seen = below(in.position, in.world, view, look.slope, bed);
    return finished(in.position, in.world, look, seen);
}
