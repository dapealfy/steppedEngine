// Sheets of water in the air. A sheet is made of ribs: lines of water that left at one moment,
// the lower end slowly and the upper one fast. Every place on a rib flies its own way, so a
// sheet gets wider and thinner by itself. Where it is too thin it tears, first at its upper
// edge, into threads that run the way it flies. Matches fans.rs. Follows splash.wgsl.

// Pieces from the lower to the upper edge, and seconds until nothing is left of a rib. Match fans.rs.
const PIECES = 12u;
const FAN_LASTS = 1.5;

struct RibA {
    // Where it left the water, and when.
    @location(0) place: vec4f,
    // How fast its lower end is, and how much water is in it.
    @location(1) low: vec4f,
    // How fast its upper end is, and how high the water stands there.
    @location(2) high: vec4f,
    // Metres along the sheet, whether it goes on from here, and a number of its own.
    @location(3) more: vec4f,
}

// The rib after it.
struct RibB {
    @location(4) place: vec4f,
    @location(5) low: vec4f,
    @location(6) high: vec4f,
    @location(7) more: vec4f,
}

struct Fan {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    // From 0 at its lower edge to 1 at its upper one, and metres along it.
    @location(1) at: vec2f,
    // Seconds since it left, and how much water was in it.
    @location(2) since: f32,
    @location(3) thick: f32,
    @location(4) level: f32,
    @location(5) @interpolate(flat) luck: f32,
}

@vertex
fn fan(@builtin(vertex_index) index: u32, a: RibA, b: RibB) -> Fan {
    var result: Fan;
    // Behind the camera, where nothing is drawn.
    result.position = vec4f(0.0, 0.0, -1.0, 1.0);
    if a.more.y < 0.5 {
        return result;
    }
    var corners = array(vec2f(0.0, 0.0), vec2f(1.0, 0.0), vec2f(1.0, 1.0), vec2f(0.0, 0.0), vec2f(1.0, 1.0), vec2f(0.0, 1.0));
    let corner = corners[index % 6u];
    let next = corner.x > 0.5;
    let place = select(a.place, b.place, next);
    let low = select(a.low, b.low, next);
    let high = select(a.high, b.high, next);
    let seconds = clamp(frame.time - place.w, 0.0, FAN_LASTS);
    let up = (f32(index / 6u) + corner.y) / f32(PIECES);
    // Its lower part goes out more than its upper one: seen from ahead it is bent.
    let velocity = mix(low.xyz, high.xyz, vec3f(up, up * (1.35 - 0.35 * up), up));
    let blows = frame.wind.xy * wind_at(place.xz);
    let flight = flown(place.xyz, velocity, 0.75, 1.0, vec3f(blows.x, 0.0, blows.y), seconds);
    result.position = frame.view_projection * vec4f(flight.place, 1.0);
    result.world = flight.place;
    result.at = vec2f(up, mix(a.more.x, b.more.x, corner.x));
    result.since = seconds;
    result.thick = low.w;
    result.level = high.w;
    result.luck = a.more.z;
    return result;
}

@fragment
fn shade_fan(in: Fan) -> @location(0) vec4f {
    let face = cross(dpdx(in.world), dpdy(in.world));
    // Threads run up through it the way it flies, some of them aslant, and between them are holes.
    let own = vec2f(7.0 * in.luck, 3.0 * in.luck);
    let broad = textureSample(foam_map, wave_sampler, own.yx + vec2f(0.23 * in.at.y, 0.20 * in.at.x - 0.07 * in.since), 0).b;
    let sways = in.at.y + 0.9 * (broad - 0.5) * in.at.x;
    let threads = textureSample(foam_map, wave_sampler, own + vec2f(0.34 * sways, 0.21 * in.at.x - 0.10 * in.since), 1);
    let slanted = textureSample(foam_map, wave_sampler, own.yx + vec2f(0.83 * sways + 0.22 * in.at.x, 0.34 * in.at.x - 0.16 * in.since), 1);
    let holes = textureSample(foam_map, wave_sampler, own.yx + vec2f(0.55 * sways, 0.42 * in.at.x - 0.16 * in.since), 0);
    let metres = distance(frame.eye, in.world);
    let view = (frame.eye - in.world) / metres;

    // It gets thinner as it gets wider, and more so towards its upper edge.
    let left = in.thick / (1.0 + 5.0 * in.since + 14.0 * in.since * in.since) * (1.0 - 0.55 * in.at.x);
    let stuff = 0.34 * threads.g + 0.28 * slanted.g + 0.26 * holes.r + 0.34 * broad;
    let torn = 0.86 - 0.62 * left + 0.14 * in.at.x;
    let whole = smoothstep(torn, torn + 0.30, stuff + 0.10);
    // Its upper edge is ragged, and so is the line where it leaves the water.
    let rim = 1.0 - smoothstep(0.45, 1.0, in.at.x + 0.9 * (broad - 0.5) + 0.35 * (threads.g - 0.5));
    let ends = 1.0 - smoothstep(0.5 * FAN_LASTS, 0.85 * FAN_LASTS, in.since);
    let above = in.world.y - in.level;
    var cover = whole * rim * ends * smoothstep(-0.02, 0.10, above + 0.10 * (holes.b - 0.5));
    let behind = frame.clouds.z / max(textureLoad(solid_depth, vec2i(in.position.xy), 0), 1e-7);
    let here = frame.clouds.z / in.position.z;
    cover *= smoothstep(0.0, 0.05, behind - here) * smoothstep(0.35, 1.3, here);

    // Where it is full of bubbles it is white, and between them as clear as glass.
    let white = clamp(1.7 * (0.5 * threads.g * threads.g + 0.5 * holes.r + 0.4 * slanted.g * slanted.g) - 0.32 + 0.25 * left, 0.0, 1.0);
    var normal = normalize(face + vec3f(0.0, 1e-9, 0.0));
    normal = select(-normal, normal, dot(normal, view) > 0.0);
    // Its threads are round.
    let across = normalize(cross(normal, vec3f(0.0, 1.0, 0.0)) + vec3f(1e-5, 0.0, 0.0));
    normal = normalize(normal + across * (1.3 * (threads.b * 2.0 - 1.0)) + vec3f(0.0, 0.5 * (holes.b - 0.5), 0.0));
    let mirrors = fresnel(max(dot(normal, view), 0.0));
    let alpha = clamp(cover * mix(0.10 + mirrors, 0.74, white), 0.0, 1.0);
    if alpha < THINNEST {
        discard;
    }
    let lit = sun_on_leaves(in.world, vec3f(0.0, 1.0, 0.0));
    under_lamps(in.world, vec3f(0.0));
    let toward = max(dot(-view, frame.sun), 0.0);
    let around = skylight(normalize(normal + vec3f(0.0, 0.7, 0.0))) + from_lamps(normal);
    // Light falls on it from both sides, and comes through it.
    let matt = light.sun * lit * (0.26 + 0.52 * abs(dot(normal, frame.sun)) + 0.9 * pow(toward, 4.0)) + around;
    let glint = pow(max(dot(normal, normalize(view + frame.sun)), 0.0), 140.0) * 3.0;
    let clear = 0.8 * around + light.sun * lit * (glint + 0.8 * pow(toward, 6.0));
    let own_light_of_it = mix(clear, matt * vec3f(0.78, 0.83, 0.85) + 0.5 * light.sun * lit * glint, white) / PI;
    let screen = in.position.xy / vec2f(textureDimensions(solid));
    let colour = through_air(own_light_of_it, screen, metres) * light.exposure;
    return vec4f(min(colour, vec3f(6.0e4)), alpha);
}
