// The scene as seen from the camera: a plain sky, and a measured ground plane
// until there is terrain. Both are worked out per pixel from the view ray.

struct View {
    eye: vec3f,
    half_size: f32,
    // Image plane one metre ahead: `right` and `up` reach from its centre to its edges.
    right: vec3f,
    grid: f32,
    up: vec3f,
    forward: vec3f,
    sun: vec3f,
}

@group(0) @binding(0) var<uniform> view: View;

const HORIZON = vec3f(0.56, 0.66, 0.76);
const ZENITH = vec3f(0.12, 0.25, 0.52);
const BELOW = vec3f(0.30, 0.37, 0.44);
const SUNLIGHT = vec3f(1.0, 0.93, 0.82);
const EAST = vec3f(0.85, 0.12, 0.10);
const SOUTH = vec3f(0.10, 0.30, 0.90);

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) screen: vec2f,
}

// One triangle that covers the whole image.
@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let screen = vec2f(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    return Varyings(vec4f(screen, 0.0, 1.0), screen);
}

fn sky(direction: vec3f) -> vec3f {
    let above = mix(HORIZON, ZENITH, pow(max(direction.y, 0.0), 0.55));
    let below = mix(HORIZON, BELOW, pow(max(-direction.y, 0.0), 0.55));
    let toward_sun = max(dot(direction, view.sun), 0.0);
    // A glow, then the disc, which is about half a degree across.
    let glow = SUNLIGHT * (0.18 * pow(toward_sun, 48.0) + 0.5 * pow(toward_sun, 1500.0));
    let disc = SUNLIGHT * 4.0 * smoothstep(0.999985, 0.999992, toward_sun);
    return select(below, above, direction.y > 0.0) + glow + disc;
}

// How much of the pixel is covered by lines `width` wide, every `spacing` metres.
// Lines thinner than a pixel stay a pixel wide and fade instead, so they never shimmer.
fn lines(position: vec2f, footprint: vec2f, spacing: f32, width: f32) -> f32 {
    let pixel = footprint / spacing;
    let wanted = vec2f(width / spacing);
    let drawn = clamp(wanted, pixel, vec2f(0.5));
    let offset = abs(fract(position / spacing + 0.5) - 0.5) * 2.0;
    var line = 1.0 - smoothstep(drawn - pixel, drawn + pixel, offset);
    line *= clamp(wanted / drawn, vec2f(0.0), vec2f(1.0));
    // Once a cell is smaller than a pixel, only the average is left.
    line = mix(line, wanted, clamp(pixel * 2.0 - 1.0, vec2f(0.0), vec2f(1.0)));
    return mix(line.x, 1.0, line.y);
}

// A single line along one axis, from the origin outwards.
fn axis(across: f32, along: f32, across_footprint: f32) -> f32 {
    let half_width = max(0.5, across_footprint);
    let line = 1.0 - smoothstep(half_width - across_footprint, half_width + across_footprint, abs(across));
    return line * step(0.0, along);
}

fn ground(position: vec2f, footprint: vec2f) -> vec3f {
    let light = SUNLIGHT * max(view.sun.y, 0.0) * 2.2 + HORIZON * 0.6;
    var color = vec3f(0.135, 0.14, 0.145) * light;
    if view.grid > 0.0 {
        color = mix(color, color * 1.7, lines(position, footprint, 10.0, 0.12));
        color = mix(color, color * 2.4, lines(position, footprint, 100.0, 0.5));
        color = mix(color, EAST, axis(position.y, position.x, footprint.y));
        color = mix(color, SOUTH, axis(position.x, position.y, footprint.x));
    }
    return color;
}

@fragment
fn draw(in: Varyings) -> @location(0) vec4f {
    let ray = view.forward + in.screen.x * view.right + in.screen.y * view.up;
    let direction = normalize(ray);

    // Where the ray meets y = 0. Derivatives have to be taken before branching.
    let reach = -view.eye.y / ray.y;
    let position = view.eye.xz + ray.xz * reach;
    let footprint = fwidth(position);
    let to_edge = view.half_size - max(abs(position.x), abs(position.y));
    let edge = clamp(to_edge / max(fwidth(to_edge), 1e-6) + 0.5, 0.0, 1.0);

    var color = sky(direction);
    if reach > 0.0 && edge > 0.0 {
        let haze = 1.0 - exp(-reach * length(ray) / 20000.0);
        color = mix(color, mix(ground(position, footprint), HORIZON, haze), edge);
    }
    return vec4f(color, 1.0);
}
