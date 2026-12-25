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

// Stars in the squares of a grid on the six sides of a cube: `often` of them have one.
// `pixel` is how wide a pixel is, in radians, and `sun` how many degrees high the sun is.
fn stars(way: vec3f, pixel: f32, sun: f32) -> vec3f {
    const CELLS = 74.0;
    const OFTEN = 0.20;
    let size = abs(way);
    var side = 0;
    var p = way.yzx;
    if size.y >= max(size.x, size.z) {
        side = 1;
        p = way.xzy;
    } else if size.z > size.x {
        side = 2;
        p = way.xyz;
    }
    let cell = floor((p.xy / abs(p.z) * 0.5 + 0.5) * CELLS);
    let own = vec2i(cell) + vec2i(911, 353) * (side + select(3, 0, p.z >= 0.0));
    if cloud_hash(own) > OFTEN {
        return vec3f(0.0);
    }
    let luck = vec4f(cloud_hash(own + 101), cloud_hash(own + 307), cloud_hash(own + 701), cloud_hash(own + 1301));
    let spot = vec3f((cell + 0.12 + 0.76 * luck.xy) / CELLS * 2.0 - 1.0, select(-1.0, 1.0, p.z >= 0.0));
    let off = length(normalize(spot) - p) / (0.62 * max(pixel, 0.0007));
    if off > 4.0 {
        return vec3f(0.0);
    }
    // There are ever more of them the fainter they are. The brightest come out first.
    let bright = min(pow(max(luck.z, 1e-3), -0.62), 26.0);
    let out = -3.2 - 8.0 * pow(luck.z, 0.45);
    let shown = 1.0 - smoothstep(out - 1.3, out, sun);
    // The air makes them twinkle and fade, most of all near the horizon.
    let thick = 1.0 / (max(way.y, 0.0) + 0.06);
    let twinkle = 1.0 + min(0.03 * thick, 0.4) * sin(frame.time * (4.0 + 7.0 * luck.w) + 40.0 * luck.x);
    // Lamps and the moon outshine the faint ones.
    let glare = 0.75 * frame.moon.w * pow(max(dot(way, frame.moon.xyz), 0.0), 6.0) + frame.lens.w;
    let seen = max(bright - 3.5 * glare, 0.0) * exp(-0.11 * thick);
    let hue = mix(vec3f(1.0, 0.80, 0.62), vec3f(0.74, 0.86, 1.0), smoothstep(0.05, 0.65, luck.w));
    return hue * 0.060 * seen * shown * twinkle * exp(-off * off);
}

// The band of the Milky Way with its dark lanes.
fn milky_way(way: vec3f, sun: f32) -> vec3f {
    let shown = (1.0 - smoothstep(-14.0, -9.5, sun)) * (1.0 - clamp(1.4 * frame.lens.w, 0.0, 1.0)) * smoothstep(0.04, 0.35, way.y);
    if shown <= 0.0 {
        return vec3f(0.0);
    }
    const POLE = vec3f(0.5866, 0.3088, -0.7487);
    const CENTRE = vec3f(0.2196, 0.8241, 0.5120);
    let up = dot(way, POLE);
    if abs(up) > 0.45 {
        // Nothing is left of it there.
        return vec3f(0.0);
    }
    let along = atan2(dot(way, cross(POLE, CENTRE)), dot(way, CENTRE));
    let q = vec2f(along * 2.6, up * 7.0);
    let clumps = 0.6 * cloud_noise(q * 1.7 + 3.1) + 0.4 * cloud_noise(q * 4.1 + 11.0);
    let lane = up - 0.05 * (cloud_noise(vec2f(along * 3.1, 7.7)) - 0.5) - 0.012;
    let dark = exp(-lane * lane / 0.0016) * (0.35 + 0.65 * cloud_noise(q * 2.9 + 23.0));
    let wide = 0.105 + 0.075 * exp(-along * along);
    let band = exp(-up * up / (wide * wide)) * (0.45 + 0.9 * clumps) * (1.0 - 0.8 * dark) * (0.55 + 0.75 * exp(-0.8 * along * along));
    let grains = 0.75 + 0.5 * cloud_noise(q * 34.0) * cloud_noise(q * 61.0 + 5.0);
    return vec3f(0.96, 0.95, 1.0) * 0.021 * band * grains * shown * (1.0 - 0.45 * frame.moon.w);
}

// The moon with its seas, three quarters full, and how much it hides of what is behind it.
// It is drawn about twice as large as it is, as in most films.
fn moon_disc(way: vec3f, sun: f32, pixel: f32) -> vec4f {
    const RADIUS = 0.0098;
    let toward = frame.moon.xyz;
    if dot(way, toward) < 0.99 {
        return vec4f(0.0);
    }
    let across = normalize(cross(vec3f(0.0, 1.0, 0.0), toward));
    let up = cross(toward, across);
    let at = vec2f(dot(way, across), dot(way, up)) / RADIUS;
    let off = length(at);
    let edge = 1.0 - smoothstep(1.0 - 0.7 * pixel / RADIUS, 1.0 + 0.7 * pixel / RADIUS, off);
    if edge <= 0.0 {
        return vec4f(0.0);
    }
    let n = vec3f(at, sqrt(max(1.0 - off * off, 0.0)));
    // The sun lights it from the side where it went down.
    let sunward = normalize(vec2f(dot(frame.day.xyz, across), dot(frame.day.xyz, up)));
    let lit = dot(n, vec3f(sunward * 0.866, 0.5));
    let seas = 0.60 * cloud_noise(at * 1.55 + vec2f(4.3, 8.1)) + 0.28 * cloud_noise(at * 3.4 + 2.2) + 0.12 * cloud_noise(at * 9.0);
    let ground = mix(0.50, 1.0, smoothstep(0.36, 0.60, seas));
    let day = smoothstep(-0.03, 0.22, lit) * (0.72 + 0.28 * max(lit, 0.0));
    let shown = 1.0 - smoothstep(-1.5, 2.0, sun);
    // While the sky is still light one sees only what is lit of it.
    return vec4f(vec3f(1.0, 0.95, 0.86) * 1.55 * ground * day * shown, edge * shown * smoothstep(0.0, 0.3, day + 0.3 * frame.day.w));
}

// How bright the screen may show the sun at most, so many degrees above the horizon. Dust and
// vapour lie low over the sea: down there it no longer blinds, and gets yellow. Every degree
// higher it is more than twice as bright, and from some seven degrees on nothing holds it
// back.
fn brightest_sun(rise: f32) -> f32 {
    return 30.0 * exp2(1.2 * max(degrees(asin(clamp(rise, -1.0, 1.0))), -1.0));
}

// The colour of the sun where it stands so high, with 1 for the strongest of red, green and
// blue, and how bright the screen shows that one on its disc.
fn sunshine(rise: f32) -> vec4f {
    // All of its light comes from a disc of this size.
    let area = PI * SUN_SHOWN * SUN_SHOWN;
    let shine = sunlight(transmittance_map, smooth_sampler, camera_altitude(), rise);
    let most = max(shine.r, max(shine.g, shine.b));
    let bright = min(most / area * light.exposure, brightest_sun(rise)) * pow(1.0 - frame.weather.x, 6.0);
    return vec4f(shine / max(most, 1e-9), bright);
}

// The disc of the sun, with nothing in front of it.
fn sun_disc(direction: vec3f, pixel: f32) -> vec3f {
    let off_centre = length(cross(direction, frame.day.xyz)) / SUN_SHOWN;
    let wide = 0.7 * pixel / SUN_SHOWN;
    let edge = 1.0 - smoothstep(1.0 - wide, 1.0 + wide, off_centre);
    if dot(direction, frame.day.xyz) <= 0.0 || edge <= 0.0 || to_ground(camera_altitude(), direction.y) >= 0.0 {
        return vec3f(0.0);
    }
    // It is darker towards its edge.
    let limb = 0.4 + 0.6 * sqrt(max(1.0 - off_centre * off_centre, 0.0));
    let shine = sunshine(direction.y);
    return shine.rgb * (shine.a * limb * edge / light.exposure);
}

// The sun as the sky shows it. The air right around it glows in its colour, wider the lower
// it stands. Clouds hide that as much as they hide the sky behind them, which is `hide`: a
// thin one lets the disc through and scatters its light into a bright blur, a thick one
// leaves a glow at its rim.
fn sun_in_sky(direction: vec3f, pixel: f32, hide: f32) -> vec3f {
    let toward = dot(direction, frame.day.xyz);
    if toward < 0.94 {
        return vec3f(0.0);
    }
    let shine = sunshine(frame.day.y);
    // The angle to its middle, squared.
    let off = 2.0 * (1.0 - toward);
    let low = 1.0 - smoothstep(0.0, 0.21, frame.day.y);
    let reach = mix(0.021, 0.052, low);
    let around = 1.0 + off / (reach * reach);
    var glow = mix(1.6, 9.0, low) * shine.a / (shine.a + 6.0) / (around * sqrt(around)) * (1.0 - hide);
    // Most where a third of the light is lost, and within a few degrees of the sun.
    let thin = 6.75 * hide * (1.0 - hide) * (1.0 - hide);
    let blurred = 1.0 + off / (0.021 * 0.021);
    glow += 40.0 * shine.a / (shine.a + 60.0) * thin / (blurred * sqrt(blurred));
    let above = smoothstep(-0.004, 0.004, direction.y);
    return sun_disc(direction, pixel) * pow(max(1.0 - hide / 0.97, 0.0), 3.0) + shine.rgb * (glow * above / light.exposure);
}

@fragment
fn draw_sky(in: Varyings) -> @location(0) vec4f {
    let direction = normalize(frame.forward + in.screen.x * frame.right + in.screen.y * frame.up);
    let pixel = length(fwidth(direction)) * 0.7;
    var colour = sky_light(sky_map, smooth_sampler, direction);
    if frame.day.y < 0.0349 {
        let sun = degrees(asin(frame.day.y));
        let moon = moon_disc(direction, sun, pixel);
        let above = smoothstep(-0.004, 0.004, direction.y);
        // Whatever makes the blue deeper takes from these as well.
        let far = (stars(direction, pixel, sun) + milky_way(direction, sun)) * (1.0 - moon.a) + moon.rgb;
        colour += far * above * NIGHT_WHITE / max(deepened(vec3f(1.0), direction), vec3f(0.05));
    }

    if !sky_engine() {
        colour = held_back(colour, dot(direction, frame.day.xyz)) + sun_in_sky(direction, pixel, 0.0);
    }
    // Clouds, lit from above and from the side of the sun, thinning into the
    // haze towards the horizon.
    if sky_engine() {
        colour = cloudy_sky(colour, direction, frame.eye);
        colour += sun_in_sky(direction, pixel, clouds_hide);
    } else if direction.y > 0.002 && frame.clouds.x > 0.0 {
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
    if frame.tail.w > 0.0 {
        colour += glow_of_tail(direction, 4000.0);
    }
    // Half-precision colours end at 65504.
    return vec4f(min(colour * light.exposure, vec3f(6.0e4)), 1.0);
}
