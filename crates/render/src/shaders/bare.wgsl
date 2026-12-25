// Gives the ground its colour, once for every pixel that shows it. To somebody who stands on it
// most of its triangles are so flat that several of them share a pixel, and each of them would
// be shaded there on its own. So the scene is drawn without that colour first, and the alpha of
// the picture says how much of a pixel is ground. See ground.rs.

// The scene like that, and how far away everything in it is.
@group(3) @binding(20) var bare: texture_2d<f32>;
@group(3) @binding(21) var bare_depth: texture_depth_multisampled_2d;

// What the ground leaves in the alpha. Everything else has one there, or a little more.
const BARE = -32.0;
// Nobody sees details of the ground so far below the sea, in metres.
const DEEP = 4.0;

@fragment
fn leave_bare() -> @location(0) vec4f {
    return vec4f(0.0, 0.0, 0.0, BARE);
}

struct Everywhere {
    @builtin(position) position: vec4f,
    // How far the camera has shaken, on a screen from -1 to 1.
    @location(0) @interpolate(flat) shake: vec2f,
}

@vertex
fn everywhere(@builtin(vertex_index) index: u32) -> Everywhere {
    // Far ahead, so that the large numbers of the world do not blur it.
    let ahead = frame.view_projection * vec4f(frame.eye + 4000.0 * frame.forward, 1.0);
    let corner = vec2f(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    return Everywhere(vec4f(corner, 0.0, 1.0), ahead.xy / ahead.w);
}

// Where one of the four samples of a pixel is in it.
fn sample_in_pixel(i: i32) -> vec2f {
    var places = array(vec2f(0.375, 0.125), vec2f(0.875, 0.375), vec2f(0.125, 0.625), vec2f(0.625, 0.875));
    return places[i];
}

// The way from the eye through a place in the picture, one metre ahead.
fn ray_through(at: vec2f, shake: vec2f) -> vec3f {
    let there = at / vec2f(textureDimensions(bare)) * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0) - shake;
    return frame.forward + frame.right * there.x + frame.up * there.y;
}

// Where something else covers a part of a pixel: the sample that shows the ground.
fn sample_of_ground(pixel: vec2i, shake: vec2f) -> i32 {
    var found = 0;
    var least = 1e9;
    for (var i = 0; i < 4; i++) {
        let depth = textureLoad(bare_depth, pixel, i);
        if depth > 0.0 {
            let at = frame.eye + ray_through(vec2f(pixel) + sample_in_pixel(i), shake) * (frame.clouds.z / depth);
            let off = abs(at.y - height_at(at.xz, frame.spacing));
            if off < least {
                least = off;
                found = i;
            }
        }
    }
    return found;
}

// How a depth goes on from one pixel to the next: on the side where that changes less, because
// on the other one there may be something else.
fn goes_on(before: f32, here: f32, after: f32) -> f32 {
    return select(after - here, here - before, abs(here - before) < abs(after - here));
}

@fragment
fn colour_ground(in: Everywhere) -> @location(0) vec4f {
    let pixel = vec2i(in.position.xy);
    let seen = textureLoad(bare, pixel, 0);
    if seen.a > 0.4 {
        return seen;
    }
    let share = clamp((1.0 - seen.a) / (1.0 - BARE), 0.0, 1.0);
    var i = 0;
    if seen.a > BARE + 0.1 {
        i = sample_of_ground(pixel, in.shake);
    }
    let depth = max(textureLoad(bare_depth, pixel, i), 1e-7);
    let size = vec2i(textureDimensions(bare));
    var beside = array(-1e3, -1e3, -1e3, -1e3);
    if pixel.x > 0 {
        beside[0] = textureLoad(bare_depth, pixel - vec2i(1, 0), i);
    }
    if pixel.x + 1 < size.x {
        beside[1] = textureLoad(bare_depth, pixel + vec2i(1, 0), i);
    }
    if pixel.y > 0 {
        beside[2] = textureLoad(bare_depth, pixel - vec2i(0, 1), i);
    }
    if pixel.y + 1 < size.y {
        beside[3] = textureLoad(bare_depth, pixel + vec2i(0, 1), i);
    }
    // The depth of a plane changes by the same amount from each pixel to the next, so this is
    // exact however far away it is.
    let across = goes_on(beside[0], depth, beside[1]) / depth;
    let down = goes_on(beside[2], depth, beside[3]) / depth;
    let ray = ray_through(vec2f(pixel) + sample_in_pixel(i), in.shake);
    let metres = frame.clouds.z / depth;
    let world = frame.eye + ray * metres;
    let dx = (frame.right * (2.0 / f32(size.x)) - ray * across) * metres;
    let dy = (frame.up * (-2.0 / f32(size.y)) - ray * down) * metres;
    let place = Varyings(in.position, world, 0u);
    var it: vec4f;
    if frame.sea - world.y > DEEP {
        it = deep_ground(place, dx, dy);
    } else {
        it = ground_surface(place, dx, dy, false);
    }
    return vec4f(seen.rgb + share * it.rgb, seen.a + share * (it.a - BARE));
}
