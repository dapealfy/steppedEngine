// Water in the air, where something hits it or drives through it, and what crashes
// throw around. The CPU throws every handful once, and from then on this knows where
// it flies. Matches splash.rs.

const SMOKE = 1.0;
const SPLINTERS = 2.0;
const SPARKS = 3.0;
const DUST = 4.0;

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
    @location(2) @interpolate(flat) picture: vec2f,
    @location(3) @interpolate(flat) age: f32,
    @location(4) @interpolate(flat) kind: vec4f,
    // Which way both of them point.
    @location(5) @interpolate(flat) aside: vec3f,
    @location(6) @interpolate(flat) along: vec3f,
}

@vertex
fn flying(@builtin(vertex_index) index: u32, it: Thrown) -> Flying {
    var result: Flying;
    // Behind the camera, where nothing is drawn.
    result.position = vec4f(0.0, 0.0, -1.0, 1.0);
    let seconds = frame.time - it.born;
    let size = it.kind.x;
    let stuff = floor(it.kind.z);
    var fine = fract(it.kind.z) / 0.99;
    if seconds < 0.0 || seconds >= it.lasts {
        return result;
    }
    // The air slows small drops down more than large ones.
    var drag = mix(0.7, 3.4, fine);
    var fall = vec3f(0.0, -9.81 * mix(1.0, 0.30, fine) / drag, 0.0);
    if stuff == SMOKE {
        // It rises, and the wind takes it along.
        drag = 1.6;
        fall = vec3f(0.75, 1.15 + 0.5 * it.kind.w, 0.42);
        fine = 1.0;
    } else if stuff == DUST {
        drag = 3.2;
        fall = vec3f(0.35, 0.10, 0.2);
        fine = 1.0;
    } else if stuff > 0.5 {
        drag = select(0.35, 0.9, stuff == SPARKS);
        fall = vec3f(0.0, -9.81 / drag, 0.0);
        fine = 0.0;
    }
    let left = exp(-drag * seconds);
    let velocity = fall + (it.velocity - fall) * left;
    let middle = it.place + fall * seconds + (it.velocity - fall) * ((1.0 - left) / drag);
    if middle.y < it.kind.y - size {
        return result;
    }
    let age = seconds / it.lasts;
    let offset = middle - frame.eye;
    let toward = offset / max(length(offset), 0.1);
    // Its long side follows its flight, as the camera sees that. It turns a little
    // to either side, so that no two of them look the same.
    let across_view = velocity - toward * dot(velocity, toward);
    let speed = length(across_view);
    let flight = select(normalize(frame.up), across_view / max(speed, 1e-4), speed > 0.05);
    let side = normalize(cross(flight, toward));
    let own = vec2i(i32(it.kind.w * 8191.0), i32(it.kind.w * 911.0));
    let lot = vec2f(hash(own), hash(own + vec2i(37, 11)));
    let turn = (lot.y - 0.5) * mix(0.9, 6.0, fine);
    let spun = select(turn, turn + 0.35 * seconds * (lot.x - 0.5), stuff == SMOKE);
    let tilt = select(spun, 0.0, stuff == SPARKS);
    let along = flight * cos(tilt) + side * sin(tilt);
    let aside = side * cos(tilt) - flight * sin(tilt);
    var wide = size * mix(0.70 + 0.75 * age, 0.7 + 2.6 * age, fine);
    var stretch = 1.0 + min(0.09 * speed, 0.9) * (1.0 - fine);
    if stuff == SPLINTERS || stuff == SPARKS {
        // Never thinner than about a pixel, a thousandth of the picture's height, or it
        // would come and go. Sparks leave a trail.
        let pixel = length(offset) * 0.002 * length(frame.up);
        wide = max(size, 0.55 * pixel);
        stretch = select(1.0, max(0.5 * speed * 0.022 / wide, 1.0), stuff == SPARKS);
    }
    let corner = vec2f(f32(index & 1u), f32((index >> 1u) & 1u)) * 2.0 - 1.0;
    let world = middle + aside * (corner.x * wide) + along * (corner.y * wide * stretch);
    result.position = frame.view_projection * vec4f(world, 1.0);
    result.world = world;
    result.corner = corner;
    result.picture = lot;
    result.age = age;
    result.kind = it.kind;
    result.aside = aside;
    result.along = along;
    return result;
}

@fragment
fn shade_flying(in: Flying) -> @location(0) vec4f {
    let size = in.kind.x;
    let stuff = floor(in.kind.z);
    let fine = fract(in.kind.z) / 0.99;
    let r = length(in.corner);
    let round = 1.0 - smoothstep(0.25, 1.0, r);
    // One of four pictures, or its mirror image.
    let turned = select(-1.0, 1.0, fract(in.picture.x * 8.0) < 0.5);
    let which = floor(vec2f(in.picture.x, fract(in.picture.x * 2.0)) * 2.0);
    let inside = vec2f(in.corner.x * turned, -in.corner.y) * 0.5 + 0.5;
    let sheet = textureSample(foam_map, wave_sampler, (which + inside) * 0.5, 2);
    let cloud = textureSample(foam_map, wave_sampler, in.picture + in.corner * 0.06 + vec2f(0.0, 0.05 * in.age), 0).b;
    // The thin parts of the sheet tear first.
    let torn = 0.05 + 0.85 * pow(in.age, 0.70);
    let close = smoothstep(torn, torn + 0.24, sheet.r) * (0.26 + 0.60 * smoothstep(0.15, 0.8, sheet.r));
    // From far away only its average is to be seen.
    let blur = smoothstep(0.05, 0.22, fwidth(in.corner.y));
    if stuff > 0.5 {
        return shade_dry(in, stuff, fine, round);
    }
    let water_left = mix(close, 0.75 * sheet.r * (1.0 - in.age), blur);
    let gone = 1.0 - smoothstep(0.60, 1.0, in.age);
    let heavy = max(water_left, 0.7 * sheet.g) * gone;
    let light_mist = 0.12 * round * smoothstep(0.25, 0.80, cloud + 0.30 * round) * (1.0 - in.age) * smoothstep(0.0, 0.08, in.age);
    var cover = mix(heavy, light_mist, fine);

    // It has no edge where it touches something, or falls back into the water.
    let screen = in.position.xy / vec2f(textureDimensions(solid));
    let behind = frame.clouds.z / max(textureLoad(solid_depth, vec2i(in.position.xy), 0), 1e-7);
    let here = frame.clouds.z / in.position.z;
    cover *= smoothstep(0.0, 0.3 * size + 0.02, behind - here) * smoothstep(0.35, 1.3, here);
    // Mist thins out towards the water, or one would see a straight edge there.
    let soft = mix(0.04, 0.55 * size * (0.7 + 2.6 * in.age), fine);
    cover *= smoothstep(-0.10, soft, in.world.y - in.kind.y);
    if cover < 0.004 {
        discard;
    }
    let metres = distance(frame.eye, in.world);
    let view = (frame.eye - in.world) / metres;
    let lit = sun_on_leaves(in.world, vec3f(0.0, 1.0, 0.0));
    let leans = (sheet.zw * 2.0 - 1.0) * vec2f(turned, 1.0) * (1.0 - fine);
    let normal = normalize(view + 1.1 * (in.aside * leans.x + in.along * leans.y));
    // It is full of bubbles, so light goes around in it, and through it. Close to
    // the water and where it is thick, other drops are in the way.
    let buried = mix(0.55, 1.0, smoothstep(0.0, 1.1, in.world.y - in.kind.y)) * (1.0 - 0.35 * smoothstep(0.2, 0.9, sheet.r));
    let onto = mix((0.20 + 0.75 * max(dot(normal, frame.sun), 0.0)) * buried, 0.5, fine);
    let through = 1.5 * pow(max(dot(-view, frame.sun), 0.0), 5.0);
    under_lamps(in.world, vec3f(0.0));
    let around = skylight(normalize(normal + vec3f(0.0, 0.7, 0.0))) + from_lamps(normal);
    let middle = normalize(view + frame.sun);
    let glint = pow(max(dot(normal, middle), 0.0), 90.0) * 1.6 * (1.0 - fine);
    let falling = light.sun * lit * (onto + through) + around * mix(0.5 + 0.5 * buried, 1.0, fine);
    let own = falling / PI * vec3f(0.76, 0.82, 0.85) + light.sun * lit * glint;
    let colour = through_air(own, screen, metres) * light.exposure;
    return vec4f(min(colour, vec3f(6.0e4)), clamp(cover, 0.0, 1.0));
}

// Smoke, dust, sparks and splinters.
fn shade_dry(in: Flying, stuff: f32, dark: f32, round: f32) -> vec4f {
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
        let core = 1.0 - smoothstep(0.3, 1.0, abs(in.corner.x));
        return vec4f(glow * own_light() / 0.6 * light.exposure, core * smoothstep(0.0, 0.15, hot));
    }
    let lit = sun_on_leaves(in.world, vec3f(0.0, 1.0, 0.0));
    if stuff == SPLINTERS {
        if behind < here || abs(in.corner.x) + abs(in.corner.y) > 1.1 { discard; }
        // They turn as they fly, and flash whenever they mirror the sun. What is
        // smaller than a pixel covers only a part of it.
        let turn = frame.time * (9.0 + 14.0 * in.picture.x) + 40.0 * in.picture.y;
        let flash = pow(abs(sin(turn)), 30.0);
        let own = above / PI * (0.30 + 0.35 * abs(cos(turn * 0.7))) + light.sun * lit * flash * 0.22;
        let colour = through_air(own * vec3f(0.80, 1.0, 0.94), screen, metres) * light.exposure;
        let share = clamp(in.kind.x / max(0.0011 * metres * length(frame.up), 1e-4), 0.25, 1.0);
        return vec4f(min(colour, vec3f(6.0e4)), (0.22 + 0.6 * flash) * share);
    }
    let puff = textureSampleLevel(foam_map, wave_sampler, in.picture + in.corner * 0.11 + vec2f(0.02 * in.age, 0.05 * in.age), 0, 1.0).b;
    let shape = smoothstep(0.18, 0.75, puff * 0.75 + 0.55 * round - 0.16) * round;
    let fades = smoothstep(0.0, 0.10, in.age) * pow(1.0 - in.age, 1.3);
    var cover = shape * fades * select(0.34 + 0.40 * dark, 0.30, stuff == DUST);
    cover *= smoothstep(0.0, 0.5 * in.kind.x + 0.05, behind - here) * smoothstep(0.5, 1.8, here);
    if cover < 0.004 { discard; }
    let white = mix(vec3f(0.78, 0.80, 0.82), vec3f(0.035, 0.033, 0.032), dark);
    let colour = select(white, vec3f(0.42, 0.37, 0.30), stuff == DUST);
    // Light goes around in a cloud, so that it is bright from all sides.
    let through = 0.35 * pow(max(dot(-view, frame.sun), 0.0), 4.0) * (1.0 - dark);
    let side = 0.5 + 0.35 * dot(normalize(in.aside * in.corner.x + in.along * in.corner.y + 0.4 * view), frame.sun);
    let falls = light.sun * lit * (0.42 * side + through) + 0.8 * above + 0.2 * light.ground.rgb;
    return vec4f(through_air(falls * colour / PI, screen, metres) * light.exposure, cover);
}
