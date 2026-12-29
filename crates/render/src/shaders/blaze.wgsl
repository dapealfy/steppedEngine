// Fire, smoke, embers and explosions, and the black marks that they leave on the ground.
// Follows frame.wgsl, light.wgsl and noise.wgsl. Matches blaze.rs.

const FIRE = 1.0;
const FIRE_TOO = 2.0;
const SMOKE = 3.0;
const EMBER = 4.0;
const FLASH = 5.0;
// Two kinds of these: a whole explosion, and the same seen from another side.
const BURST = 6.0;
// A black splinter.
const CHIP = 8.0;

struct Sprite {
    place: vec3f,
    // Half of its width, in metres.
    wide: f32,
    // Which way its height points, half as long as that is. What only faces the camera is
    // turned on the screen by it.
    along: vec3f,
    // One of those above, below zero for one that is seen in a mirror.
    kind: f32,
    // How much of it is there, how black its smoke is, how hot it is, and which of its pictures it
    // shows. An explosion is always as black, and says how much of its foot has gone instead.
    look: vec4f,
}

struct Mark {
    place: vec3f,
    reach: f32,
    luck: vec4f,
}

@group(3) @binding(0) var<storage, read> sprites: array<Sprite>;
@group(3) @binding(1) var<storage, read> marks: array<Mark>;
// How far away everything solid is.
@group(3) @binding(2) var solid_depth: texture_depth_multisampled_2d;
// Sheets of small pictures, 8 in a row and 8 rows of them. A ball of fire that turns into smoke:
// how much of the light from its right, its left, above and below it sends to the camera, then of
// that from the front and from behind, how solid it is, and how hot. And two flames, each with its
// heat and how solid it is. See blaze.rs in studio-assets.
@group(3) @binding(3) var blaze_sheets: texture_2d_array<f32>;
@group(3) @binding(4) var blaze_sampler: sampler;
// The same two sheets of a whole explosion as of a ball of fire, and then two from another side of it. And
// how far each of its pixels moves until the next picture: see burst.rs in studio-assets.
@group(3) @binding(5) var burst_sheets: texture_2d_array<f32>;
@group(3) @binding(6) var burst_moves: texture_2d_array<f32>;

const ROW = 8.0;
const PICTURES = 64.0;
// Matches `FAR` in burst.rs.
const FAR = 0.25;

struct FireVaryings {
    @builtin(position) position: vec4f,
    @location(0) corner: vec2f,
    @location(1) @interpolate(flat) kind: f32,
    @location(2) @interpolate(flat) look: vec4f,
    // How wide it is, and which of the smaller sheets has a pixel for each of the screen.
    @location(3) @interpolate(flat) size: vec2f,
    // Which way the sun is for whoever looks at it: to the right, up and towards the camera, and
    // what of it gets there.
    @location(4) @interpolate(flat) toward_sun: vec3f,
    @location(5) @interpolate(flat) sun: vec3f,
    // What it gets from everywhere else: from its right and its left, from above and below, and
    // from the camera's side and from behind.
    @location(6) @interpolate(flat) right: vec3f,
    @location(7) @interpolate(flat) left: vec3f,
    @location(8) @interpolate(flat) up: vec3f,
    @location(9) @interpolate(flat) down: vec3f,
    @location(10) @interpolate(flat) front: vec3f,
    @location(11) @interpolate(flat) back: vec3f,
    // What the air in front of it adds to what one sees, and how much it lets through.
    @location(12) air: vec4f,
    // How bright what shines by itself is there.
    @location(13) @interpolate(flat) bright: f32,
}

@vertex
fn rise(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> FireVaryings {
    let it = sprites[instance];
    let kind = abs(it.kind);
    // Nothing of a picture is in its corners, so they are left out.
    var corners = array(
        vec2f(-0.5, -1.0), vec2f(0.5, -1.0), vec2f(-1.0, -0.5), vec2f(1.0, -0.5),
        vec2f(-1.0, 0.5), vec2f(1.0, 0.5), vec2f(-0.5, 1.0), vec2f(0.5, 1.0),
    );
    var corner = corners[index];
    let is_burst = kind >= BURST && kind < CHIP;
    if is_burst {
        corner = vec2f(f32(index & 1u), f32(min(index >> 1u, 1u))) * 2.0 - 1.0;
    }
    let offset = frame.eye - it.place;
    let away = length(offset);
    let view = offset / max(away, 1e-3);
    // How large a pixel is there.
    let pixel = away * 2.0 * length(frame.up) / f32(textureDimensions(solid_depth).y);
    var along = it.along;
    var aside = vec3f(0.0);
    var wide = it.wide;
    if kind == SMOKE || kind == FLASH || kind == CHIP {
        let across = normalize(frame.right);
        let above = normalize(frame.up);
        aside = normalize(across * it.along.y - above * it.along.x) * wide;
        along = above * it.along.y + across * it.along.x;
    } else {
        if kind == EMBER {
            // Never thinner than about a pixel.
            wide = max(wide, 0.6 * pixel);
            along *= max(1.0, wide / max(length(along), 1e-5));
        }
        // Flames stand upright, whoever looks at them, and only lie down for somebody right above.
        let facing = cross(along, view);
        let lies = length(facing) / max(length(along), 1e-5);
        aside = facing / max(length(facing), 1e-5) * wide;
        if kind != EMBER {
            along = mix(normalize(frame.up) * length(along), along, smoothstep(0.15, 0.6, lies));
        }
    }
    var out: FireVaryings;
    out.position = frame.view_projection * vec4f(it.place + aside * corner.x + along * corner.y, 1.0);
    out.corner = vec2f(corner.x * sign(it.kind), corner.y);
    out.kind = kind;
    out.look = it.look;
    if kind == EMBER {
        out.look.x *= clamp(it.wide / wide, 0.15, 1.0);
    }
    let screen = out.position.xy / max(out.position.w, 1e-3) * vec2f(0.5, -0.5) + 0.5;
    out.air = air_until(clamp(screen, vec2f(0.0), vec2f(1.0)), away) * vec4f(vec3f(light.exposure), 1.0);
    out.bright = own_light() * light.exposure;
    let side = f32(select(textureDimensions(blaze_sheets).x, textureDimensions(burst_sheets).x, is_burst)) / ROW;
    // Thin smoke and dust have no crisp creases as a ball of fire has.
    let soft = select(0.0, 2.7 * (1.0 - it.look.z), kind == SMOKE);
    out.size = vec2f(it.wide, clamp(max(log2(side * pixel / (2.0 * wide)), soft), 0.0, 4.0));
    if kind == SMOKE || kind >= BURST {
        let x = normalize(aside) * sign(it.kind);
        let y = normalize(along);
        under_lamps(it.place, vec3f(0.0));
        out.toward_sun = vec3f(dot(x, frame.sun), dot(y, frame.sun), dot(view, frame.sun));
        out.sun = light.sun * sun_on_leaves(it.place, vec3f(0.0, 1.0, 0.0));
        // What burns lights its own black smoke from inside, where hardly any of that gets out again.
        let lamps = mix(0.45, 0.30, select(it.look.y, 1.0, is_burst));
        out.right = falls_on(x, lamps);
        out.left = falls_on(-x, lamps);
        out.up = falls_on(y, lamps);
        out.down = falls_on(-y, lamps);
        out.front = falls_on(view, lamps);
        out.back = falls_on(-view, lamps);
    }
    return out;
}

// What a side of a cloud of smoke gets that faces `n`, apart from the sun, and with such a share of what lamps
// shed on it.
fn falls_on(n: vec3f, lamps: f32) -> vec3f {
    return skylight(n) + light.ground.rgb * (0.5 - 0.5 * n.y) + from_lamps(n) * lamps;
}

// The colour of something that is so hot: dark red first, then orange, and yellow in the end.
fn glowing(hot: f32) -> vec3f {
    let t = clamp(hot, 0.0, 1.4);
    let red = vec3f(0.26, 0.016, 0.002) * smoothstep(0.02, 0.30, t);
    let orange = vec3f(0.95, 0.165, 0.010) * smoothstep(0.20, 0.62, t);
    let yellow = vec3f(1.25, 0.62, 0.060) * smoothstep(0.55, 1.02, t);
    return red + orange + yellow + vec3f(1.6, 1.5, 0.75) * smoothstep(1.02, 1.4, t);
}

// The same for a large explosion, as a film shows burning petrol: a deep orange, nearly red where it is cooler,
// yellow in its creases, and white only in the first moment. What is twice as hot shines about twenty times
// as bright.
fn blazing(hot: f32) -> vec3f {
    let t = clamp(hot, 0.0, 1.35);
    let shines = 7.5 * pow(t, 4.3);
    let white = smoothstep(0.98, 1.30, t);
    let green = 0.020 + 0.195 * smoothstep(0.35, 1.0, t) + 0.33 * white;
    let blue = 0.0006 + 0.010 * smoothstep(0.6, 1.0, t) + 0.26 * white;
    return shines * vec3f(1.0, green, blue);
}

// One of the pictures of a sheet, or some of two of them.
fn pictured(sheet: i32, corner: vec2f, picture: f32, level: f32) -> vec4f {
    // Not quite up to its edge, where the next one begins.
    let within = clamp(vec2f(corner.x, -corner.y) * 0.5 + 0.5, vec2f(0.012), vec2f(0.988));
    let first = floor(picture);
    let next = min(first + 1.0, select(PICTURES - 1.0, 1e3, sheet == 2)) % PICTURES;
    let at = (vec2f(first % ROW, floor(first / ROW)) + within) / ROW;
    let then = (vec2f(next % ROW, floor(next / ROW)) + within) / ROW;
    return mix(
        textureSampleLevel(blaze_sheets, blaze_sampler, at, sheet, level),
        textureSampleLevel(blaze_sheets, blaze_sampler, then, sheet, level),
        picture - first,
    );
}

// What is in a pixel of a ball of fire or of smoke: the light that it sends on, how solid it is and how hot.
struct Billow {
    sides: vec4f,
    body: vec4f,
}

// A whole explosion between two of its pictures: each of them is moved to where it would be by then.
fn bursting(which: i32, corner: vec2f, picture: f32, level: f32) -> Billow {
    let first = floor(picture);
    let share = picture - first;
    let next = min(first + 1.0, PICTURES - 1.0);
    let within = vec2f(corner.x, -corner.y) * 0.5 + 0.5;
    let inside = clamp(within, vec2f(0.01), vec2f(0.99));
    let now = vec2f(first % ROW, floor(first / ROW));
    let soon = vec2f(next % ROW, floor(next / ROW));
    let went = (textureSampleLevel(burst_moves, blaze_sampler, (now + inside) / ROW, which, 0.0).xy - 0.5) * vec2f(FAR, -FAR);
    let goes = (textureSampleLevel(burst_moves, blaze_sampler, (soon + inside) / ROW, which, 0.0).xy - 0.5) * vec2f(FAR, -FAR);
    let at = (now + clamp(within - share * went, vec2f(0.004), vec2f(0.996))) / ROW;
    let then = (soon + clamp(within + (1.0 - share) * goes, vec2f(0.004), vec2f(0.996))) / ROW;
    let sheet = 2 * which;
    return Billow(
        mix(textureSampleLevel(burst_sheets, blaze_sampler, at, sheet, level), textureSampleLevel(burst_sheets, blaze_sampler, then, sheet, level), share),
        mix(textureSampleLevel(burst_sheets, blaze_sampler, at, sheet + 1, level), textureSampleLevel(burst_sheets, blaze_sampler, then, sheet + 1, level), share),
    );
}

// The light that smoke sends to the camera, which is so black.
fn sooty(in: FireVaryings, it: Billow, dark: f32) -> vec3f {
    let sides = it.sides;
    let around = in.right * sides.x + in.left * sides.y + in.up * sides.z + in.down * sides.w + in.front * it.body.x + in.back * it.body.y;
    // The sun shines on three of its sides at once.
    let w = in.toward_sun * in.toward_sun;
    let lit = w.x * select(sides.y, sides.x, in.toward_sun.x > 0.0)
        + w.y * select(sides.w, sides.z, in.toward_sun.y > 0.0)
        + w.z * select(it.body.y, it.body.x, in.toward_sun.z > 0.0);
    let own = mix(vec3f(0.62, 0.62, 0.61), vec3f(0.030, 0.028, 0.027), pow(dark, 0.55));
    return (around * 0.24 + in.sun * lit) * own / PI * light.exposure;
}

@fragment
fn shade_fire(in: FireVaryings) -> @location(0) vec4f {
    // It has no edge where it touches something.
    let solid = frame.clouds.z / max(textureLoad(solid_depth, vec2i(in.position.xy), 0), 1e-7);
    let here = frame.clouds.z / in.position.z;
    let near = smoothstep(0.25, 1.1, here);
    if in.kind == EMBER {
        if solid < here { discard; }
        let core = (1.0 - smoothstep(0.35, 1.0, abs(in.corner.x))) * (1.0 - smoothstep(0.6, 1.0, abs(in.corner.y)));
        return vec4f(glowing(0.45 + 0.5 * in.look.z) * (6.0 * in.bright * core * in.look.x), 0.0);
    }
    if in.kind == FLASH {
        // White in the middle, with rays that are never alike.
        let away = length(in.corner);
        let left = max(1.0 - away, 0.0);
        let turn = atan2(in.corner.y, in.corner.x);
        let rays = smoothstep(0.56, 0.92, patches(vec2f(turn * 4.6 + 60.0 * in.look.y, 2.0 * away))) * left * left / (away + 0.12);
        let core = left * left * left * (1.0 + 0.10 / (away * away + 0.02));
        let free = smoothstep(0.0, 0.5 * in.size.x, solid - here) * near;
        return vec4f(vec3f(1.0, 0.84, 0.60) * ((16.0 * core + 5.0 * rays) * in.look.x * in.bright * free), 0.0);
    }
    if in.kind < SMOKE {
        let it = pictured(2, in.corner, in.look.w, in.size.y);
        let flame = select(it.zw, it.xy, in.kind == FIRE);
        // Its foot has no edge either.
        let foot = smoothstep(-0.97, -0.62, in.corner.y);
        let free = smoothstep(0.0, 0.16 * in.size.x + 0.05, solid - here) * near * foot * in.look.x;
        let cover = flame.y * free;
        if max(cover, flame.x * free) < 0.003 { discard; }
        let colour = glowing(flame.x * in.look.z * 1.12) * (in.bright * 2.4 * smoothstep(0.02, 0.5, flame.x) * free);
        let covers = select(0.0, 0.55 * cover, 0.55 * cover > THINNEST);
        return vec4f(colour * in.air.a + in.air.rgb * covers, covers);
    }
    if in.kind == CHIP {
        if solid < here { discard; }
        // No two of them have the same corners.
        let corner = abs(in.corner + vec2f(0.0, 0.35 * (in.look.y - 0.5) * in.corner.x));
        let cover = (1.0 - smoothstep(0.70, 0.95, corner.x)) * (1.0 - smoothstep(0.70, 0.95, corner.y + 0.4 * corner.x * in.look.y)) * in.look.x;
        if cover < THINNEST { discard; }
        let own = (in.front * 0.24 + in.sun * 0.35) * vec3f(0.045, 0.042, 0.040) / PI * light.exposure + glowing(in.look.z) * in.bright;
        return vec4f((own * in.air.a + in.air.rgb) * cover, cover);
    }
    if in.kind >= BURST {
        let it = bursting(i32(in.kind - BURST), in.corner, in.look.w, in.size.y);
        // It is a ball, and not a picture: what stands in it is hidden by the part in front of it.
        let thick = 0.6 * in.size.x * sqrt(max(1.0 - dot(in.corner, in.corner), 0.04));
        let begins = max(here - thick, 0.0);
        let part = clamp((solid - begins) / max(here + thick - begins, 0.01), 0.0, 1.0);
        let foot = smoothstep(-0.97, mix(-0.92, 0.1, in.look.y), in.corner.y);
        let cover = (1.0 - pow(1.0 - min(it.body.z, 0.998), 1.5 * part)) * foot * in.look.x * smoothstep(0.12, 0.65, here / in.size.x);
        if cover < THINNEST { discard; }
        let colour = sooty(in, it, 0.97) + blazing(it.body.w * in.look.z) * (in.bright * (1.3 + 1.2 * evening()));
        return vec4f((colour * in.air.a + in.air.rgb) * cover, cover);
    }
    let body = pictured(1, in.corner, in.look.w, in.size.y);
    // Nobody sees a large cloud end right in front of the camera.
    let close = smoothstep(0.1 * in.size.x, 0.9 * in.size.x + 0.4, here);
    let cover = body.z * in.look.x * smoothstep(0.0, 0.5 * in.size.x + 0.02, solid - here) * near * close;
    if cover < THINNEST { discard; }
    var colour = sooty(in, Billow(pictured(0, in.corner, in.look.w, in.size.y), body), in.look.y);
    // What still burns in it. The later it is, the more of it has a crust that no longer glows.
    // At night a ball of fire is brighter than anything that it shines on.
    let late = smoothstep(8.0, 32.0, in.look.w);
    let blinds = 1.25 + 1.5 * evening() * (1.0 - late);
    colour += glowing((body.w - 0.02 - 0.22 * late) * (1.02 + 0.40 * late) * in.look.z) * in.bright * blinds;
    return vec4f((colour * in.air.a + in.air.rgb) * cover, cover);
}

struct MarkVaryings {
    @builtin(position) position: vec4f,
    // How far the camera has shaken, on a screen from -1 to 1.
    @location(0) @interpolate(flat) shake: vec2f,
    @location(1) @interpolate(flat) which: u32,
}

// The far sides of a box around a mark: the camera may stand inside.
@vertex
fn lie_scorched(@builtin(vertex_index) index: u32, @builtin(instance_index) instance: u32) -> MarkVaryings {
    let it = marks[instance];
    var corners = array(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let side = index / 6u;
    let corner = corners[index % 6u];
    let end = f32(side & 1u) * 2.0 - 1.0;
    var at = vec3f(end, corner);
    var faces = vec3f(end, 0.0, 0.0);
    if (side >> 1u) == 1u {
        at = vec3f(corner.y, end, corner.x);
        faces = vec3f(0.0, end, 0.0);
    } else if (side >> 1u) == 2u {
        at = vec3f(corner, end);
        faces = vec3f(0.0, 0.0, end);
    }
    let world = it.place + at * vec3f(it.reach, 0.9, it.reach);
    let ahead = frame.view_projection * vec4f(frame.eye + 4000.0 * frame.forward, 1.0);
    var out: MarkVaryings;
    out.position = frame.view_projection * vec4f(world, 1.0);
    if dot(faces, frame.eye - world) > 0.0 {
        out.position = vec4f(0.0);
    }
    out.shake = ahead.xy / ahead.w;
    out.which = instance;
    return out;
}

@fragment
fn shade_scorched(in: MarkVaryings) -> @location(0) vec4f {
    let it = marks[in.which];
    let depth = textureLoad(solid_depth, vec2i(in.position.xy), 0);
    if depth <= 0.0 { discard; }
    let there = in.position.xy / vec2f(textureDimensions(solid_depth)) * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0) - in.shake;
    let world = frame.eye + (frame.forward + frame.right * there.x + frame.up * there.y) * (frame.clouds.z / depth);
    let off = (world - it.place) / it.reach;
    let high = 1.0 - smoothstep(0.10, 0.45, abs(world.y - it.place.y));
    let r = length(off.xz);
    let at = off.xz * 3.1 + it.luck.x * 40.0;
    // Rays run outwards from the middle, where it is blackest.
    let turn = atan2(off.z, off.x);
    let rays = patches(vec2f(turn * 5.5 + it.luck.x * 9.0, r * 1.6));
    let uneven = 0.6 * patches(at) + 0.4 * patches(at * 2.7 + 5.0);
    let edge = r + (rays - 0.5) * 0.42 + (uneven - 0.5) * 0.30;
    let dark = pow(1.0 - smoothstep(0.22, 0.98, edge), 0.7) * (0.78 + 0.22 * uneven) * high;
    if dark < 0.004 { discard; }
    return vec4f(0.0, 0.0, 0.0, 0.94 * dark);
}
