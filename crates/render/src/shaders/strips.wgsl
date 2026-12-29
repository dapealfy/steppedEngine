// Close to the camera the waves that one can surf get finer water: a strip that follows the crest, so that it
// is as sharp as it should be, and the lip that falls over in front of it. See breakers.wgsl.

// So many columns a strip has, so far it reaches to both sides, behind the crest and ahead of it, and so far
// below it lies the rest of the sea, all in metres. The columns match water.rs.
const STRIP_COLUMNS = 200u;
const STRIP_REACH = 150.0;
const STRIP_BEHIND = 14.0;
const STRIP_AHEAD = 12.0;
const SINKS = 0.8;
// The same for a lip. The first rows are its upper side, and the others the lower one.
const LIP_COLUMNS = 64u;
const LIP_OVER = 60.0;
// How far a lip gets ahead of the crest until it lands, for every metre that the wave is high. Matches surf.rs.
const THROWN = 1.05;

// How much of a place of the sea lies below a strip.
fn under_strips(beach: i32, own: vec2f) -> f32 {
    var most = 0.0;
    for (var i = 0; i < 4; i++) {
        let it = water.strips[i];
        if i32(it.x) != beach {
            continue;
        }
        let ahead = water.beaches[beach].rollers[i32(it.y)].at + bows(own.x) - own.y;
        most = max(most, eased(-STRIP_BEHIND, 4.0 - STRIP_BEHIND, ahead) * eased(STRIP_AHEAD, STRIP_AHEAD - 3.0, ahead)
            * eased(STRIP_REACH, STRIP_REACH - 30.0, abs(own.x - it.z)));
    }
    return most;
}

struct Breaking {
    // How steeply the waves climb to the east and to the south.
    slope: vec2f,
    // How much white water tumbles there, and how much foam they have left behind.
    white: f32,
    left: f32,
    // How much light shines through the crest, and how much of it a lip keeps away.
    clear: f32,
    shade: f32,
    // Which way they run, and where that is on the wave: metres to the right, and behind its crest.
    along: vec2f,
    place: vec2f,
    // Where the foam that they have left behind is on the beach, and a number of the wave that it comes from.
    old: vec3f,
}

// What tumbles there for the eye alone: see `tumbles`. Its front runs out into tongues, its back is torn, and
// it gets broader the longer it has been tumbling.
fn frayed(it: Face, right: f32, lot: f32, torn: f32) -> f32 {
    if it.white * it.near <= 0.0 {
        return 0.0;
    }
    let tongue = patches(vec2f(right / 1.9 + 61.0 * lot, it.ahead / 3.0 + 0.7 * frame.time)) - 0.5;
    let clump = patches(vec2f(right / 6.7 + 61.0 * lot, it.ahead / 9.0 + 0.25 * frame.time)) - 0.5;
    let front = it.ahead - (0.8 * tongue + clump) * it.high;
    let back = it.ahead + (1.1 * tongue + 2.2 * clump) * min(it.high, 1.6) + 1.3 * (torn - 0.5);
    let share = it.white + 4.0 * it.white * (1.0 - it.white) * (0.55 * (torn - 0.5) + 0.35 * clump);
    let broad = mix(0.30, 1.0, eased(-2.0, 34.0, it.passed + 26.0 * clump));
    let long = max(broad, it.shallow) * it.long;
    return it.near * eased(0.22, 0.72, share) * eased(-(1.9 * it.high + 1.6) * broad, -0.1, back) * eased(1.10 * long, 0.75 * long, front);
}

// All of that at a place of the sea, for cells of a grid that are so wide.
fn breaking(p: vec2f, depth: f32, cell: f32) -> Breaking {
    var result = Breaking(vec2f(0.0), 0.0, 0.0, 0.0, 0.0, vec2f(0.0, 1.0), vec2f(0.0), vec3f(0.0));
    let beach = beach_at(p);
    if beach < 0 {
        return result;
    }
    let own = own_of(beach, p);
    let way = water.beaches[beach].way;
    result.along = way;
    let last = last_past(beach, own);
    let step = max(0.10, 0.5 * cell);
    var closest = 1e9;
    // Further out they do not break.
    var torn = vec3f(0.5);
    if own.y < water.beaches[beach].breaks + 130.0 {
        torn = torn_at(own);
    }
    for (var i = max(last, 0); i <= min(last + 1, ROLLERS - 1); i++) {
        let it = water.beaches[beach].rollers[i];
        let here = face_of(beach, it, own, depth, cell);
        let left = left_behind(beach, it, here, own, torn);
        if left > result.left {
            result.left = left;
            result.old = vec3f(own, it.lot);
        }
        if here.ahead > 4.0 * here.long || here.ahead < -40.0 {
            continue;
        }
        let right = face_of(beach, it, own + vec2f(step, 0.0), depth, cell).up;
        let ahead = face_of(beach, it, own - vec2f(0.0, step), depth, cell).up;
        var climbs = vec2f(right - here.up, ahead - here.up) / step;
        let white = tumbles(here);
        if white > 0.0 {
            let heap = tumbling(own.x, here.ahead, it.lot, frame.time);
            climbs += white * min(here.high, 1.5) * eased(3.0, 0.8, cell) * heap.yz;
        }
        result.slope += vec2f(-way.y, way.x) * climbs.x + way * climbs.y;
        // Just before it falls over, a crest gets white.
        let caps = here.near * eased(-11.0, -1.0, here.passed) * eased(-0.40, -0.06, here.ahead) * eased(0.55, 0.12, here.ahead);
        if 0.8 * caps > result.left {
            result.left = 0.8 * caps;
            result.old = vec3f(own, it.lot);
        }
        result.white = max(result.white, frayed(here, own.x, it.lot, torn.y));
        let thin = eased(0.25, 0.95, here.up / max(here.high, 0.05)) * eased(-70.0, -6.0, here.passed) * here.near;
        result.clear = max(result.clear, thin * (1.0 - white) * min(here.high, 1.0));
        result.shade = max(result.shade, here.tube * eased(-0.1, 0.35, here.ahead) * eased(1.35 * here.high, 0.8 * here.high, here.ahead));
        if abs(here.ahead) < closest {
            closest = abs(here.ahead);
            result.place = vec2f(own.x, -here.ahead);
        }
    }
    return result;
}

// The foam that the waves of a beach have left behind. It tears into threads and clumps, with holes between
// them, and into other ones behind every wave. Takes a place of the beach, and what a pixel covers there, and
// returns the same as `churned`.
fn dragged(own: vec2f, one: vec2f, two: vec2f, amount: f32, lot: f32) -> vec2f {
    if amount <= 0.004 {
        return vec2f(0.0);
    }
    let covers = max(length(one), length(two));
    let other = 61.0 * lot;
    var q = own + 8.0 * (vec2f(patches(own / vec2f(19.0, 23.0) + other), patches(own / vec2f(17.0, 21.0) + other + 3.0)) - 0.5);
    q += 2.6 * (vec2f(patches(own / vec2f(5.7, 6.9) + other), patches(own / vec2f(6.1, 5.3) + other + 7.0)) - 0.5);
    let broad = patches(q / vec2f(13.0, 19.0) + other);
    let narrow = mix(patches(q / vec2f(4.7, 7.3) + other), 0.5, smoothstep(1.5, 5.0, covers));
    let fine = mix(patches(q / vec2f(1.7, 2.3) + other), 0.5, smoothstep(0.5, 1.7, covers));
    let cloud = 0.46 * broad + 0.32 * narrow + 0.22 * fine;
    let large = vec2f(13.0, 17.0);
    let small = vec2f(4.7, 5.6);
    let holes = strewn(q / large, one / large, two / large, 3.0 * broad + 3.0 * narrow + other).r;
    let net = strewn(q / small + other, one / small, two / small, 3.0 * broad + 4.0 * narrow).r;
    let close = textureSampleGrad(foam_map, wave_sampler, own / 1.7, 0, one / 1.7, two / 1.7);
    let tiny = textureSampleGrad(foam_map, wave_sampler, own / 0.43, 0, one / 0.43, two / 0.43);
    let thick = clamp(amount * (0.02 + 1.86 * cloud), 0.0, 1.0);
    let sum = 0.46 * holes + 0.30 * net + 0.12 * close.r + 0.05 * close.g + 0.07 * tiny.g;
    let left = 0.97 - 0.80 * thick;
    let cover = smoothstep(left, left + 0.24, sum) * (0.42 + 0.50 * thick) * (0.30 + 0.62 * holes * holes + 0.34 * net * net + 0.10 * tiny.r);
    return vec2f(clamp(cover, 0.0, 1.0), smoothstep(0.0, 0.8, amount) * (0.15 + 1.3 * cloud));
}

// What light adds that comes through a thin crest from behind it: most where one looks towards the sun.
fn shining_through(view: vec3f) -> vec3f {
    let sun = frame.sun.xz / max(length(frame.sun.xz), 1e-3);
    let flat = view.xz / max(length(view.xz), 1e-3);
    let towards = max(-dot(sun, flat), 0.0) * length(frame.sun.xz);
    return vec3f(0.012, 0.150, 0.118) * (0.55 + 1.9 * towards * towards);
}

// How steeply the land rises ahead of a place, as far as a strip has to know it: see `skyline`.
fn skyline_ahead(place: vec3f, ahead: vec2f) -> f32 {
    let side = 2.0 * frame.half_size;
    let texel = side / f32(textureDimensions(land_map).x);
    var most = 0.0;
    var t = 8.0;
    for (var i = 0; i < 9; i++) {
        let uv = clamp((place.xz + ahead * t) / side + 0.5, vec2f(0.001), vec2f(0.999));
        let top = textureSampleLevel(land_map, wave_sampler, uv, log2(max(0.5 * t / texel, 1.0))).a;
        most = max(most, (top - place.y) / t);
        t *= 1.95;
    }
    return 1.5 * most + 0.05;
}

@vertex
fn strip(@builtin(vertex_index) index: u32, @builtin(instance_index) which: u32) -> Still {
    let it = water.strips[which];
    let beach = i32(it.x);
    let roller = water.beaches[beach].rollers[i32(it.y)];
    // The columns stand closest in the middle, which is where the camera is.
    let t = 2.0 * f32(index / (SPOKES + 1u)) / f32(STRIP_COLUMNS) - 1.0;
    let row = f32(index % (SPOKES + 1u));
    let bent = pow(abs(t), 1.6);
    let right = it.z + STRIP_REACH * t * (0.12 + 0.88 * bent);
    let spacing = STRIP_REACH * (0.12 + 2.288 * bent) * 2.0 / f32(STRIP_COLUMNS);
    let crest = vec2f(right, roller.at + bows(right));
    let at_crest = world_of(beach, crest);
    // At its ends it has to be like the rest of the sea.
    let finest = 0.12 * clamp(0.5 * abs(frame.eye.y - frame.sea), 1.0, 250.0);
    let wide = (finest + GROWTH * distance(at_crest, frame.eye.xz)) * eased(0.60, 1.0, abs(t));
    let front = min(1.15 * face_of(beach, roller, crest, sea_depth(at_crest), wide).long, 0.75 * STRIP_AHEAD);
    var ahead = -STRIP_BEHIND * pow(max(1.0 - row / 26.0, 0.0), 1.8);
    if row > 26.0 {
        ahead = select(mix(front, STRIP_AHEAD, (row - 72.0) / 24.0), front * (row - 26.0) / 46.0, row < 72.0);
    }
    let own = vec2f(right, crest.y - ahead);
    let p = world_of(beach, own);
    let depth = sea_depth(p);
    var moved = heaved(p, max(spacing, 0.2), sea_waves(p, depth));
    let here = face_of(beach, roller, own, depth, wide);
    let white = tumbles(here);
    moved.y += raised_by(beach, own, depth, wide) + white * min(here.high, 1.5) * tumbling(right, ahead, roller.lot, frame.time).x;
    moved.y += surf(p, depth).height + rippled(p, vec2f(max(spacing, 0.2), 0.0), vec2f(0.0, max(spacing, 0.2))).x;
    // Its rim dips below the rest of the sea.
    moved.y -= 0.45 * (1.0 - eased(0.0, 0.6, under_strips(beach, own)));
    let world = vec3f(p.x, frame.sea, p.y) + moved;
    let away = p - frame.eye.xz;
    let land = skyline_ahead(vec3f(p.x, frame.sea, p.y), away / max(length(away), 1e-3));
    return Still(frame.view_projection * vec4f(world, 1.0), world, p, 0u, land, wide);
}

// The lip of a wave: a sheet of water that its crest throws ahead. It begins where the wave breaks, and the
// further back that was, the further it has come down.

struct Lip {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) faces: vec3f,
    // Metres along the crest, and along the lip from there, how close that is to its rim, and how close to
    // the water that it falls into: both from 0 to 1.
    @location(2) place: vec4f,
    @location(3) rest: vec2f,
}

@vertex
fn lip(@builtin(vertex_index) index: u32, @builtin(instance_index) which: u32) -> Lip {
    let it = water.strips[which / 2u];
    let to_the_right = which % 2u == 1u;
    let beach = i32(it.x);
    let roller = water.beaches[beach].rollers[i32(it.y)];
    let falls = water.beaches[beach].falls * sqrt(roller.high);
    let share = f32(index / (SPOKES + 1u)) / f32(LIP_COLUMNS);
    let row = f32(index % (SPOKES + 1u));
    let broken = select(roller.broken.x, roller.broken.y, to_the_right);
    let passed = min(mix(-0.8, 1.4 * falls, share), broken);
    let right = roller.peak + (broken - passed) * select(-1.0, 1.0, to_the_right);
    let crest = vec2f(right, roller.at + bows(right));
    let p = world_of(beach, crest);
    let depth = sea_depth(p);
    let here = face_of(beach, roller, crest, depth, 0.0);

    // Its rim is ragged, and none of it is where the water is too shallow to throw anything.
    let ragged = patches(vec2f(1.9 * right + 23.0 * roller.lot, 0.8 * frame.time)) + 0.5 * patches(vec2f(6.1 * right, 1.7 * frame.time)) - 0.75;
    let rim = clamp(passed / falls, 0.0, 1.0) * here.near * (1.0 - here.shallow) * (1.0 + 0.22 * ragged);
    let over = row <= LIP_OVER;
    let along = select(1.0 - (row - LIP_OVER) / (f32(SPOKES) - LIP_OVER), row / LIP_OVER, over);
    let s = rim * along;
    let high = here.high;
    let faces = normalize(vec2f(2.0 * s, THROWN));
    let wobbles = 0.10 * along * (patches(vec2f(2.3 * right, 5.0 * s - 2.2 * frame.time)) - 0.5);
    let thick = mix(0.13, 0.025, along) * min(rim * 6.0, 1.0);
    let place = high * (vec2f(THROWN * s, 1.0 - s * s) + faces * (wobbles - select(thick, 0.0, over)));

    let rest = world_of(beach, vec2f(right, crest.y - place.x));
    let heaves = heaved(p, 0.2, sea_waves(p, depth));
    let world = vec3f(rest.x, frame.sea + place.y, rest.y) + heaves;
    let way = water.beaches[beach].way;
    let outwards = vec3f(way.x * faces.x, faces.y, way.y * faces.x) * select(-1.0, 1.0, over);
    // Almost straight at first, and then as long as it has come down.
    let length_of_it = high * s * sqrt(THROWN * THROWN + s * s);
    return Lip(frame.view_projection * vec4f(world, 1.0), world, outwards, vec4f(right, length_of_it, along, s), rest);
}

@fragment
fn shade_lip(in: Lip) -> @location(0) vec4f {
    let lane = in.place.xy;
    let one = dpdx(lane);
    let two = dpdy(lane);
    // Water runs down in threads from the crest, faster than the lip itself.
    let flows = vec2f(lane.x, lane.y - 2.6 * (frame.time % 512.0));
    let wide = vec2f(1.0 / 4.7, 1.0 / 3.1);
    let threads = textureSampleGrad(foam_map, wave_sampler, flows * wide, 1, one * wide, two * wide);
    let torn = 0.55 * threads.r + 0.45 * threads.g;
    // Its rim tears into drops, and where it lands it is full of holes.
    if in.place.z > 0.84 && torn < 2.2 * (in.place.z - 0.84) {
        discard;
    }
    let metres = distance(in.world, frame.eye);
    let view = (frame.eye - in.world) / metres;
    var normal = normalize(in.faces);
    normal *= select(-1.0, 1.0, dot(normal, view) > 0.0);
    let ripples = 0.35 * (vec2f(threads.b, threads.a) - 0.5);
    let murk = murk_of_sea(5.0);
    let white = clamp(0.95 * eased(0.45, 1.0, in.place.z) + 1.3 * in.place.w * torn - 0.18, 0.0, 1.0);
    let bubbles = churned(flows, one, two, white);
    var look: Look;
    look.slope = clamp(-normal.xz / max(normal.y, 0.14), vec2f(-7.0), vec2f(7.0)) + ripples;
    look.rough = 0.004;
    look.absorbed = murk.absorbed;
    look.scattered = 1.15 * murk.scattered + shining_through(view) + bubbles.y * BUBBLES;
    look.bed = 3.0;
    look.share = vec3f(0.0);
    look.shine = 0.85;
    look.skyline = 1e3;
    look.foam = max(bubbles.x, white * white * (0.55 + 0.45 * torn));
    if look.foam > 0.0 {
        look.heap = heaped(flows, one, two);
    }
    return finished(in.position, in.world, look, hides(in.position));
}
