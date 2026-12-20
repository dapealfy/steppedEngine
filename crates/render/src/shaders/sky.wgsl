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
    // Clouds, lit from above and from the side of the sun, thinning into the
    // haze towards the horizon.
    if direction.y > 0.002 && frame.clouds.x > 0.0 {
        let ahead = (CLOUD_BASE - frame.eye.y) / direction.y;
        if ahead > 0.0 {
            let p = frame.eye.xz + direction.xz * ahead;
            let thick = cloud_cover(p);
            if thick > 0.0 {
                let toward_sun = cloud_cover(p + frame.sun.xz * 420.0);
                let glow = 0.55 + 1.6 * pow(max(dot(direction, frame.sun), 0.0), 12.0);
                let sunlit = light.sun * max(frame.sun.y, 0.05) * glow * (1.0 - 0.7 * toward_sun);
                let cloud = (sunlit * 0.9 + skylight(vec3f(0.0, 1.0, 0.0)) * 0.8) / PI;
                let far = 1.0 - exp(-ahead / 26000.0);
                let shown = thick * (1.0 - smoothstep(30000.0, 80000.0, ahead));
                colour = mix(colour, mix(cloud, colour, far), shown);
            }
        }
    }
    // Half-precision colours end at 65504.
    return vec4f(min(colour * light.exposure, vec3f(6.0e4)), 1.0);
}
