// The sea and the lakes.

@group(1) @binding(0) var heights: texture_2d<f32>;

// Corners along every ring of the grid, less one, and how much wider its cells
// get with every metre. Both match water.rs.
const SPOKES = 96u;
const GROWTH = 0.02;
// Radius of the Earth, in metres.
const EARTH = 6.36e6;

struct Still {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // Where it would be without waves.
    @location(1) rest: vec2f,
    // 0 for the sea, otherwise the number of a lake.
    @location(2) @interpolate(flat) lake: u32,
    // How steeply the land rises behind it: see `skyline`.
    @location(3) skyline: f32,
    // How wide the cells of the grid are there: waves that one can surf are never steeper than those can show.
    @location(4) cell: f32,
}

fn level_of(lake: u32) -> f32 {
    if lake == 0u {
        return frame.sea;
    }
    return water.levels[(lake - 1u) / 4u][(lake - 1u) % 4u];
}

// How deep the sea is. Its floor at the edge of the world continues outside it.
// Where land reaches the edge, the sea beyond it still has some depth.
fn sea_depth(p: vec2f) -> f32 {
    let depth = frame.sea - ground_below(p);
    return select(max(depth, 7.0), depth, all(abs(p) <= vec2f(frame.half_size)));
}

// Gusts ruffle some patches of water and leave others smooth. They are those that bend the palms
// on the shore once they get there.
fn gusts(p: vec2f) -> f32 {
    let q = p - frame.gone.xy;
    let bent = q + 30.0 * vec2f(patches(q / 61.0), patches(q / 53.0 + 7.7));
    return 0.40 * gust(q) + 0.30 * patches(bent / vec2f(190.0, 120.0)) + 0.30 * patches(bent / vec2f(47.0, 33.0) + 3.1);
}

// How strong the waves of each square are. The sea floor holds up long waves
// first, and lakes are too small for them.
fn sea_waves(p: vec2f, depth: f32) -> vec3f {
    let gust = gusts(p);
    return open_at(p).xyy * vec3f(
        smoothstep(0.4, 9.0, depth),
        smoothstep(0.1, 3.0, depth) * mix(0.75, 1.15, gust),
        mix(0.35, 1.0, smoothstep(0.0, 0.9, depth)) * mix(0.55, 1.2, gust),
    );
}

fn lake_waves(p: vec2f) -> vec3f {
    let gust = smoothstep(0.30, 0.74, gusts(p));
    return vec3f(0.0, mix(0.035, 0.20, gust), mix(0.09, 0.42, gust));
}

// Waves that break on a beach. They come in one after the other, follow its
// shape, get steep and white where it is shallow, and run up the sand.

const SURF_PERIOD = 8.0;
// How far apart they are: turns for the square root of the depth.
const SURF_CROWDED = 1.7;

struct Surf {
    height: f32,
    foam: f32,
}

fn surf(p: vec2f, depth: f32) -> Surf {
    if depth > 5.0 || depth < -0.6 {
        return Surf(0.0, 0.0);
    }
    // No two stretches of the beach have their waves at the same time.
    let shift = 0.55 * patches(p / 83.0) + 0.16 * patches(p / 21.0 + 4.0);
    let turns = frame.time / SURF_PERIOD + SURF_CROWDED * sqrt(max(depth, 0.0) + 0.01) + shift;
    let number = floor(turns);
    let u = turns - number;
    let along = dot(p, vec2f(0.013, 0.011));
    let strength = 0.55 + 0.75 * patches(vec2f(number * 3.7, along));

    // Its front is steep, its back long. In the middle of its turn it is highest.
    let ahead = u - 0.5;
    let width = select(0.30, mix(0.05, 0.16, smoothstep(0.5, 3.0, depth)), ahead < 0.0);
    let shape = exp(-(ahead * ahead) / (width * width));
    // None of them reaches a harbour. Along the sand beside it the water still comes and goes. Where one can
    // surf, larger ones come in.
    let outside = smoothstep(water.surface.w, 1.5 * water.surface.w, distance(p, water.surface.yz)) * (1.0 - surfed(p));
    let most = min(0.42, 0.55 * max(depth, 0.0) + 0.05) * strength * outside;
    let rising = 1.0 - smoothstep(1.4, 5.0, depth);
    var height = most * (shape - 0.28) * rising;

    // Where the sand begins, the water runs up and slides back.
    let since = fract(turns - SURF_CROWDED * (sqrt(max(depth, 0.0) + 0.01) - 0.1) + 0.5);
    let run = 4.0 * pow(since, 0.62) * (1.0 - pow(since, 0.62));
    let climbed = 0.24 * strength * run - 0.05;
    let beach = 1.0 - smoothstep(0.02, 0.45, depth);
    height = mix(height, climbed, beach);

    // It breaks where it is too high for the depth, and leaves a net of foam behind.
    let breaks = 1.0 - smoothstep(0.75, 1.5, depth / strength);
    let passed = fract(u + 0.5);
    let roller = smoothstep(-0.09, -0.015, ahead) * (1.0 - smoothstep(0.03, 0.16, ahead));
    let net = (1.0 - smoothstep(0.0, 0.85, passed)) * (1.0 - smoothstep(0.5, 1.4, depth));
    var foam = breaks * max(roller, 0.62 * net) * outside;
    // The tongue of water on the sand carries it along at its rim.
    let film = climbed + depth;
    let rim = (1.0 - smoothstep(0.012, 0.06, film)) * smoothstep(0.0, 0.006, film);
    foam = mix(foam, max(0.42 * (1.0 - 0.7 * since), rim * (1.0 - 0.6 * since)), beach);
    return Surf(height, foam);
}

@vertex
fn still(@builtin(vertex_index) index: u32, @builtin(instance_index) lake: u32) -> Still {
    let level = level_of(lake);
    // From higher up, the water needs fewer cells.
    let finest = 0.12 * clamp(0.5 * abs(frame.eye.y - level), 1.0, 250.0);
    let ring = f32(index / (SPOKES + 1u));
    let radius = finest / GROWTH * (exp(GROWTH * ring) - 1.0);
    let cell = finest + GROWTH * radius;
    var wide = 0.0;
    let angle = (f32(index % (SPOKES + 1u)) / f32(SPOKES) * 2.0 - 1.0) * water.spread;
    let side = vec2f(-water.heading.y, water.heading.x);
    let way = water.heading * cos(angle) + side * sin(angle);
    // Waves move the first corners, so those lie a little behind the camera.
    let behind = select(0.0, 20.0 * finest + 1.0, water.spread < 3.1);
    var p = frame.eye.xz - water.heading * behind + way * radius;

    var up = 0.0;
    var moved = vec3f(0.0);
    if lake == 0u {
        let depth = sea_depth(p);
        moved = heaved(p, cell, sea_waves(p, depth));
        if cell < 1.6 {
            moved.y += surf(p, depth).height * (1.0 - smoothstep(0.8, 1.6, cell));
        }
        let beach = beach_at(p);
        if beach >= 0 {
            let own = own_of(beach, p);
            wide = cell;
            moved.y += raised_by(beach, own, depth, cell) - SINKS * under_strips(beach, own);
        }
        // Around the world the sea is flat like the ground. Further out it bends
        // with the Earth.
        let beyond = max(distance(p, frame.eye.xz) - length(frame.eye.xz) - 1.5 * frame.half_size, 0.0);
        up = -beyond * beyond / (2.0 * EARTH);
    } else {
        let box = water.boxes[lake - 1u];
        p = clamp(p, box.xy, box.zw);
        moved = heaved(p, cell, lake_waves(p));
    }
    if cell < 2.4 {
        moved.y += rippled(p, vec2f(cell, 0.0), vec2f(0.0, cell)).x;
    }
    let world = vec3f(p.x, level + up, p.y) + moved;
    // From far away water mirrors what is low.
    var land = 1e3;
    if radius < 400.0 {
        land = skyline(vec3f(p.x, level, p.y), way);
    }
    return Still(frame.view_projection * vec4f(world, 1.0), world, p, lake, land, wide);
}

@fragment
fn shade_sea(in: Still) -> @location(0) vec4f {
    let p = in.rest;
    let depth = sea_depth(p);
    let breaks = breaking(p, depth, in.cell);
    let covers = covered(in.world, breaks.slope);
    let dx = covers.xy;
    let dy = covers.zw;
    let share = sea_waves(p, depth);
    var ruffle = ruffled(p, dx, dy, share);
    var white = smoothstep(0.52, 0.95, ruffle.crest) * smoothstep(2.0, 8.0, depth);
    // Up to where a wave on the beach is smaller than a pixel.
    let metres = distance(in.world, frame.eye);
    let near = 1.0 - smoothstep(500.0, 1100.0, metres);
    if near > 0.0 && depth < 5.0 {
        const STEP = 0.3;
        let here = surf(p, depth);
        let east = p + vec2f(STEP, 0.0);
        let south = p + vec2f(0.0, STEP);
        let rise = vec2f(surf(east, sea_depth(east)).height, surf(south, sea_depth(south)).height);
        ruffle.slope += near * clamp((rise - here.height) / STEP, vec2f(-0.6), vec2f(0.6));
        // Foam gathers in some places and leaves others free. Only where a wave is just falling over it has
        // no gaps.
        let slanted = vec2f(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y);
        let gathers = 0.48 * patches(slanted / 19.0 + 0.02 * frame.time) + 0.32 * patches(p / 8.7 - 0.03 * frame.time)
            + 0.20 * patches(slanted / 3.9 + 0.05 * frame.time);
        white = max(white, near * here.foam * mix(smoothstep(0.32, 0.68, gathers), 1.0, here.foam * here.foam));
    }
    ruffle.slope += breaks.slope;
    let view = (frame.eye - in.world) / metres;
    let made = rippled(p, dx, dy);
    let own = faced(made.yz, view);
    ruffle.slope += own + rained(p, metres);
    let churn = churned(p, dx, dy, made.w);

    let murk = murk_of_sea(depth);
    var look: Look;
    look.slope = ruffle.slope;
    look.rough = ruffle.rough + 0.0006;
    look.absorbed = murk.absorbed;
    // A crest holds more water that light can shine through than a hollow.
    look.scattered = murk.scattered * clamp(1.0 + 1.6 * made.x, 0.6, 1.8) + churn.y * BUBBLES + breaks.clear * shining_through(view);
    look.bed = depth + in.world.y - frame.sea;
    look.share = share;
    look.shine = smoothstep(0.0, 0.05, look.bed) * (1.0 - 0.45 * breaks.shade);
    look.skyline = in.skyline;
    // What is below them would be torn to pieces if they bent it as much as they are steep.
    let seen = below(in.position, in.world, view, look.slope - 0.5 * own, look.bed);
    // It laps against whatever stands in it. What somebody does to it, `made` knows better.
    let touching = 1.0 - smoothstep(0.01, select(0.20, 0.05, seen.somebody), seen.gap);
    if water.sunken == 0.0 {
        white = max(white, select(0.56, 0.24, seen.somebody) * touching * smoothstep(0.35, 0.9, look.bed) * near);
    }
    // The small waves push it to and fro.
    let pushed = 0.25 * (ruffle.slope - breaks.slope);
    let washed = churned(p - pushed, dx, dy, white);
    let to_right = vec2f(-breaks.along.y, breaks.along.x);
    let old = dragged(
        breaks.old.xy - vec2f(dot(pushed, to_right), -dot(pushed, breaks.along)),
        vec2f(dot(dx, to_right), -dot(dx, breaks.along)),
        vec2f(dot(dy, to_right), -dot(dy, breaks.along)),
        breaks.left,
        breaks.old.z,
    );
    look.foam = max(max(washed.x, old.x), churn.x);
    if look.foam > 0.0 {
        look.heap = heaped(p, dx, dy);
    }
    look.scattered += max(washed.y, old.y) * BUBBLES;
    if breaks.white > 0.0 {
        // White water moves along with its wave, and faster than that: it tumbles down in front of it.
        let along = breaks.along;
        let q = breaks.place + vec2f(0.0, 1.7 * (frame.time % 512.0));
        let across = vec2f(along.y, -along.x);
        let one = vec2f(dot(dx, across), dot(dx, -along));
        let two = vec2f(dot(dy, across), dot(dy, -along));
        let rolls = churned(q, one, two, 1.0);
        let heap = heaped(q, one, two);
        let covers_all = breaks.white * mix(0.62 + 0.38 * rolls.x, 1.0, breaks.white * breaks.white);
        look.heap = mix(look.heap, heap, breaks.white);
        look.foam = max(look.foam, covers_all);
        look.scattered += breaks.white * BUBBLES;
    }
    look.scattered *= 1.0 - 0.55 * breaks.shade;
    return finished(in.position, in.world, look, seen);
}

@fragment
fn shade_lake(in: Still) -> @location(0) vec4f {
    let covers = covered(in.world, vec2f(0.0));
    let dx = covers.xy;
    let dy = covers.zw;
    let p = in.rest;
    // Behind its rim the ground may lie lower than the lake.
    let square = vec2i(floor((p + frame.half_size) / frame.spacing));
    if textureLoad(lake_map, clamp(square, vec2i(0), vec2i(textureDimensions(lake_map)) - 1), 0).r != in.lake {
        discard;
    }
    let share = lake_waves(p);
    var ruffle = ruffled(p, dx, dy, share);
    let metres = distance(in.world, frame.eye);
    let view = (frame.eye - in.world) / metres;
    let made = rippled(p, dx, dy);
    let own = faced(made.yz, view);
    ruffle.slope += own + rained(p, metres);
    var look: Look;
    look.slope = ruffle.slope;
    look.rough = ruffle.rough + 0.00005;
    look.absorbed = MURK_OF_LAKES.absorbed;
    let churn = churned(p, dx, dy, made.w);
    look.scattered = MURK_OF_LAKES.scattered + churn.y * BUBBLES;
    look.bed = in.world.y - ground_below(p);
    look.share = share;
    look.shine = smoothstep(0.0, 0.04, look.bed);
    look.skyline = in.skyline;
    let seen = below(in.position, in.world, view, look.slope - 0.5 * own, look.bed);
    look.foam = churn.x;
    if look.foam > 0.0 {
        look.heap = heaped(p, dx, dy);
    }
    return finished(in.position, in.world, look, seen);
}
