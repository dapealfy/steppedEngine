// How light becomes the colours of a picture in Play. Follows frame.wgsl.

// Matches glow.wgsl.
struct Eye {
    exposure: f32,
    time: f32,
    seen: f32,
    pad: f32,
    sun: vec4f,
    at: vec4f,
}

const BRIGHT = vec3f(0.2126, 0.7152, 0.0722);

fn srgb(linear: vec3f) -> vec3f {
    let low = linear * 12.92;
    let high = 1.055 * pow(linear, vec3f(1.0 / 2.4)) - 0.055;
    return select(high, low, linear <= vec3f(0.0031308));
}

// The film in the camera of Play. Its layers leak into each other, so that nothing gets
// garish, its shadows are deep but never quite black, and it renders leaves olive and
// sunlight a little warmer than shade.
fn stock(light: vec3f) -> vec3f {
    const CONTRAST = 1.42;
    const GREY = 0.18;
    let leaked = max(vec3f(
        dot(light, vec3f(0.835, 0.115, 0.050)),
        dot(light, vec3f(0.040, 0.885, 0.075)),
        dot(light, vec3f(0.030, 0.140, 0.830)),
    ), vec3f(0.0));
    let response = pow(leaked, vec3f(CONTRAST));
    var colour = response / (response + pow(GREY, CONTRAST) * (1.0 - GREY) / GREY);
    // Green that nothing else in the picture balances is what gives leaves of a
    // computer away. Some of it goes over to red.
    let day = clear_day() * (1.0 - frame.lens.z);
    let green = max(colour.g - max(colour.r, colour.b), 0.0);
    colour += green * vec3f(0.16, -0.30, 0.02) * (1.0 - 0.75 * day);
    let brightness = dot(colour, BRIGHT);
    // Strong colours lose more than faint ones, and get darker: dyes swallow light.
    let strong = (max(colour.r, max(colour.g, colour.b)) - min(colour.r, min(colour.g, colour.b))) / max(brightness, 0.02);
    colour = mix(vec3f(brightness), colour, 1.10 - 0.18 * smoothstep(0.6, 3.0, strong));
    colour *= 1.0 - 0.26 * smoothstep(1.0, 3.4, strong);
    let tone = mix(vec3f(1.015, 0.985, 1.005), vec3f(1.012, 1.000, 0.985), smoothstep(0.01, 0.30, brightness));
    // Separate sunlit midtones from shade while retaining the roll-off
    // to white. Keep some sky colour in shadow, even on neutral stone.
    let cool = mix(vec3f(0.91, 0.95, 1.035), vec3f(0.95, 0.95, 0.91), low_sun());
    let shade = mix(cool, vec3f(1.0), smoothstep(0.015, 0.19, brightness));
    let sunlit = colour + 0.31 * colour * (1.0 - colour) * smoothstep(0.07, 0.42, brightness);
    let warm = mix(vec3f(1.0), vec3f(1.020, 1.012, 0.985), low_sun() * smoothstep(0.16, 0.80, brightness));
    let print = mix(colour * tone, sunlit * shade * warm, day);
    return clamp(0.0012 + 0.9988 * print, vec3f(0.0), vec3f(1.0));
}

// What eyes make of a night. In little light they hardly see colours, blue ones best and red
// ones worst, and they find their way in the dark. What a lamp shines on keeps its colours.
fn by_night(light: vec3f) -> vec3f {
    let seen = max(dot(light, vec3f(0.08, 0.52, 0.40)), 1e-5);
    let colourless = 0.60 * frame.day.w * (1.0 - smoothstep(0.02, 0.12, seen));
    let colour = mix(light, seen * vec3f(0.70, 0.97, 1.42), colourless);
    return colour * pow(min(seen / 0.10, 1.0), -0.10 * frame.day.w);
}

// Half a step of it hides the bands that 8 bits leave in a smooth sky.
fn noise_at(pixel: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(pixel, vec2f(0.06711056, 0.00583715))));
}

// A lens gathers less light for the corners.
fn gathered(uv: vec2f) -> f32 {
    let off = (uv - 0.5) * vec2f(frame.lens.y, 1.0) / length(0.5 * vec2f(frame.lens.y, 1.0));
    let corner = dot(off, off);
    return 1.0 - 0.40 * corner * corner * (1.0 - 0.25 * corner) - 0.08 * corner;
}

// Grain, another one in every frame, most of it in the middle tones.
fn grainy(colour: vec3f, pixel: vec2f) -> vec3f {
    let seed = pixel + 17.31 * frame.clouds.w;
    let grain = fract(52.9829189 * fract(dot(seed, vec2f(0.06711056, 0.00583715))))
        + fract(sin(dot(seed, vec2f(12.9898, 78.233))) * 43758.5453) - 1.0;
    let middle = dot(colour, BRIGHT);
    return colour + grain * (0.004 + 0.030 * middle * (1.0 - middle));
}
