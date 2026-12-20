// Draws the sky behind everything else.

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) screen: vec2f,
}

// One triangle that covers the whole image, as far away as depth goes.
@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let screen = vec2f(f32((index << 1u) & 2u), f32(index & 2u)) * 2.0 - 1.0;
    return Varyings(vec4f(screen, 0.0, 1.0), screen);
}

@fragment
fn draw_sky(in: Varyings) -> @location(0) vec4f {
    let direction = normalize(frame.forward + in.screen.x * frame.right + in.screen.y * frame.up);
    var colour = sky_light(sky_map, smooth_sampler, direction);

    // The disc is darker towards its edge.
    let off_centre = length(cross(direction, frame.sun)) / SUN_RADIUS;
    if dot(direction, frame.sun) > 0.0 && off_centre < 1.0
        && to_ground(camera_altitude(), direction.y) < 0.0 {
        let limb = 0.4 + 0.6 * sqrt(1.0 - off_centre * off_centre);
        let area = PI * SUN_RADIUS * SUN_RADIUS;
        colour += sunlight(transmittance_map, smooth_sampler, camera_altitude(), direction.y) * limb / area;
    }
    // Half-precision colours end at 65504.
    return vec4f(min(colour * light.exposure, vec3f(6.0e4)), 1.0);
}
