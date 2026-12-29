// skyEngine runs at half the scene resolution. RGB holds scattered and
// reflected light, alpha the fraction of the original radiance to retain.
// Both are applied before temporal reconstruction so they follow motion.
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var depth: texture_depth_multisampled_2d;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) uv: vec2f,
}

@vertex
fn cover(@builtin(vertex_index) index: u32) -> Varyings {
    let p = vec2f(f32((index << 1u) & 2u), f32(index & 2u));
    return Varyings(vec4f(p * 2.0 - 1.0, 0.0, 1.0), vec2f(p.x, 1.0 - p.y));
}

fn metres(p: vec2i) -> f32 {
    // Infinite reversed depth. The sky is always outside the search radius.
    return frame.clouds.z / max(textureLoad(depth, p, 0), 1e-6);
}

// Choose the neighbour on the same face at a silhouette. Working in
// camera-relative metres keeps the slope stable far from the island origin.
fn slope(p: vec2i, size: vec2i, axis: vec2i, z: f32) -> f32 {
    let a = metres(max(p - axis, vec2i(0)));
    let b = metres(min(p + axis, size - 1));
    return select(z / a - 1.0, 1.0 - z / b, abs(z - b) < abs(z - a));
}

// Estimate how much of the hemisphere above a surface is hidden by nearby
// geometry. Per direction, only the highest obstruction counts. The same
// samples give a little diffuse colour reflected off those surfaces.
fn indirect(p: vec2i, size: vec2i, z: f32, base: vec3f) -> vec4f {
    if z > 70.0 { return vec4f(0.0, 0.0, 0.0, 1.0); }
    let uv = (vec2f(p) + 0.5) / vec2f(size);
    let view = ray_at(uv);
    let dx = 2.0 * frame.right / f32(size.x);
    let dy = -2.0 * frame.up / f32(size.y);
    let tangent = dx + view * slope(p, size, vec2i(1, 0), z);
    let bitangent = dy + view * slope(p, size, vec2i(0, 1), z);
    let normal = normalize(cross(tangent, bitangent));
    let n = select(normal, -normal, dot(view, normal) > 0.0);
    let pixel = length(dy) * z;
    let reach = clamp(1.25 / pixel, 6.0, 90.0);
    let jitter = fract(52.9829189 * fract(dot(vec2f(p), vec2f(0.06711056, 0.00583715))));
    var blocked = 0.0;
    var bounced = vec3f(0.0);
    let angle = jitter * PI / 3.0;
    var dir = vec2f(cos(angle), sin(angle));
    for (var i = 0; i < 6; i++) {
        var horizon = 0.0;
        var incoming = vec3f(0.0);
        for (var j = 0; j < 3; j++) {
            let t = (f32(j) + 0.6 + 0.38 * jitter) / 3.0;
            let step = vec2i(round(dir * (1.5 + reach * t * t)));
            let q = p + step;
            if any(q < vec2i(0)) || any(q >= size) { break; }
            let depth_at_q = metres(q);
            let delta = view * (depth_at_q - z) + (dx * f32(step.x) + dy * f32(step.y)) * depth_at_q;
            let d2 = dot(delta, delta);
            let rise = max(0.0, (dot(n, delta) - 0.002) * inverseSqrt(max(d2, 1e-8)) - 0.075);
            let cover = rise / (1.0 + d2 * 1.9);
            if cover > horizon {
                let radiance = min(textureLoad(scene, q, 0).rgb, vec3f(1.6));
                incoming += radiance * (cover - horizon);
                horizon = cover;
            }
        }
        blocked += horizon;
        bounced += incoming;
        dir = dir * 0.5 + vec2f(-dir.y, dir.x) * 0.8660254;
    }
    let weight = (1.0 - smoothstep(38.0, 70.0, z)) / 6.0;
    // Only a fraction of a sunlit pixel is indirect. Attenuate that fraction
    // less than in shade, and tint the bounce by the receiver's own colour.
    let lit = smoothstep(0.08, 0.68, dot(base, vec3f(0.2126, 0.7152, 0.0722)));
    let shade = min(0.65, blocked * weight * mix(1.28, 0.67, lit));
    let bounce = bounced * weight * min(0.55 * base, vec3f(0.21));
    return vec4f(bounce, 1.0 - shade);
}

// View rays with unit forward component. All the reflection arithmetic is
// relative to the camera to keep centimetre precision on the far coast.
fn ray_at(uv: vec2f) -> vec3f {
    let xy = uv * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0);
    return frame.forward + frame.right * xy.x + frame.up * xy.y;
}

// Walk the reflected ray in screen space. Reciprocal depth is linear along
// this projected line. Reject depth discontinuities and fade at the border
// so an unavailable reflection leaves the surface's sky lighting intact.
fn trace(origin: vec3f, direction: vec3f, uv: vec2f, z: f32, size: vec2i) -> vec4f {
    let forward = dot(direction, frame.forward);
    let reach = min(250.0, z * 0.8 / max(-forward, 0.001));
    let end = origin + direction * reach;
    let far = z + reach * forward;
    let scale = vec2f(dot(frame.right, frame.right), dot(frame.up, frame.up));
    let projected = vec2f(dot(end, frame.right), dot(end, frame.up)) / (scale * far);
    let delta = projected * vec2f(0.5, -0.5) + 0.5 - uv;
    let span = length(delta * vec2f(size));
    if span < 3.0 { return vec4f(0.0); }
    let start = vec3f(uv, 1.0 / z);
    let travel = vec3f(delta, 1.0 / far - start.z) * min(1.0, 0.46 / length(delta));
    var previous = start;
    const steps = 15;
    for (var i = 1; i <= steps; i++) {
        let t = f32(i) / f32(steps);
        var sample_at = start + travel * (t * (0.35 + 0.65 * t));
        let edge = min(sample_at.xy, 1.0 - sample_at.xy);
        if min(edge.x, edge.y) <= 0.0 { break; }
        var cell = vec2i(sample_at.xy * vec2f(size));
        var surface = metres(cell);
        if surface + 0.025 < 1.0 / sample_at.z {
            for (var j = 0; j < 4; j++) {
                let mid = (previous + sample_at) * 0.5;
                let here = vec2i(mid.xy * vec2f(size));
                let found = metres(here);
                if found < 1.0 / mid.z {
                    sample_at = mid;
                    cell = here;
                    surface = found;
                } else {
                    previous = mid;
                }
            }
            let gap = 1.0 / sample_at.z - surface;
            let thickness = 0.35 + 0.05 * surface;
            let hit = textureLoad(scene, cell, 0);
            if gap > thickness || abs(gloss_of(hit.a)) > 0.7 { break; }
            let confidence = smoothstep(0.0, 0.045, min(edge.x, edge.y))
                * (1.0 - smoothstep(0.4 * thickness, thickness, gap))
                * (1.0 - smoothstep(0.8, 1.0, t));
            return vec4f(min(hit.rgb, vec3f(3.0)), confidence);
        }
        previous = sample_at;
    }
    return vec4f(0.0);
}

// `material` is above zero for horizontal water or a wet surface, and below that
// for vertical glass. For glass reconstruct the pane's orientation from
// its horizontal tangent, using the neighbour closest in depth.
fn reflection(p: vec2i, size: vec2i, z: f32, material: f32) -> vec4f {
    if material == 0.0 || z > 280.0 { return vec4f(0.0); }
    let uv = (vec2f(p) + 0.5) / vec2f(size);
    let origin = ray_at(uv) * z;
    let incident = normalize(origin);
    var n = vec3f(0.0, 1.0, 0.0);
    var strength = abs(material);
    if material < 0.0 {
        let a = max(p - vec2i(1, 0), vec2i(0));
        let b = min(p + vec2i(1, 0), size - 1);
        let near = select(a, b, abs(metres(a) - z) > abs(metres(b) - z));
        let other = ray_at((vec2f(near) + 0.5) / vec2f(size)) * metres(near);
        let tangent = (other - origin).xz;
        if length(tangent) < 0.0001 || length(tangent) > 0.7 { return vec4f(0.0); }
        n = normalize(vec3f(-tangent.y, 0.0, tangent.x));
    } else {
        if incident.y >= -0.005 { return vec4f(0.0); }
        let world = origin.xz + frame.eye.xz;
        let wave = patches_and_slope((world - 0.2 * frame.gone.xy) * vec2f(0.8, 1.6)).yz;
        let wobble = 0.009 * smoothstep(0.45, 0.68, material) * (1.0 - smoothstep(40.0, 160.0, z));
        n = normalize(vec3f(wave.x * wobble, 1.0, wave.y * wobble));
        let fresnel = pow(1.0 - abs(incident.y), 4.0);
        strength = min(1.0, strength) * (0.13 + 0.78 * fresnel);
    }
    let reflected = reflect(incident, n);
    let hit = trace(origin, reflected, uv, z, size);
    return vec4f(hit.rgb, hit.a * strength * (1.0 - smoothstep(130.0, 280.0, z)));
}

// In humid backlight the bright gaps between branches throw shafts into
// the air. Integrate only visible sky along the projected solar direction.
// Stop at the screen edge and fade as the sun leaves the frame.
fn shafts(uv: vec2f, z: f32, size: vec2i) -> vec3f {
    let front = dot(frame.forward, frame.sun);
    if front < 0.55 || frame.sun.y < 0.0 || z < 2.0 || z >= 500.0 { return vec3f(0.0); }
    let sun = vec2f(dot(frame.sun, frame.right), dot(frame.sun, frame.up))
        / vec2f(dot(frame.right, frame.right), dot(frame.up, frame.up)) / front;
    let at = sun * vec2f(0.5, -0.5) + 0.5;
    let visibility = 1.0 - smoothstep(0.95, 1.3, max(abs(sun.x), abs(sun.y)));
    let alignment = max(dot(normalize(ray_at(uv)), frame.sun), 0.0);
    let beam = visibility * pow(alignment, 14.0) * smoothstep(0.0, 0.085, frame.sun.y);
    if beam < 0.01 { return vec3f(0.0); }
    let jitter = fract(52.9829189 * fract(dot(uv * vec2f(size), vec2f(0.06711056, 0.00583715))));
    // The gaps close to the sun are the bright ones, so they count the most.
    // That is what draws single beams from them instead of a haze.
    let aspect = vec2f(f32(size.x) / f32(size.y), 1.0);
    let by_moon = frame.moon.w > 0.0;
    var clear = 0.0;
    var whole = 1e-4;
    for (var i = 0; i < 16; i++) {
        let t = (f32(i) + jitter) / 16.0;
        let q = mix(uv, at, 0.97 * t);
        if any(q <= vec2f(0.0)) || any(q >= vec2f(1.0)) { break; }
        let off = (q - at) * aspect / 0.11;
        let weight = 1.0 / (1.0 + dot(off, off));
        whole += weight;
        let pixel = vec2i(q * vec2f(size));
        if textureLoad(depth, pixel, 0) == 0.0 {
            // A dark cloud is sky too, but sends no beam.
            let sky = dot(textureLoad(scene, pixel, 0).rgb, vec3f(0.2126, 0.7152, 0.0722));
            clear += weight * select(smoothstep(0.10, 0.45, sky), 1.0, by_moon);
        }
    }
    clear /= whole;
    // Under an open sky there are no beams to see, only a little haze.
    let strength = clear * mix(0.14, 0.46, smoothstep(0.0, 0.55, 1.0 - clear));
    let reach = smoothstep(1.0, 24.0, z) * (1.0 - smoothstep(100.0, 500.0, z));
    let sunny = vec3f(1.0, 0.81, 0.56) * (1.0 - smoothstep(0.0, 0.86, frame.weather.x));
    let hue = select(sunny, vec3f(0.08, 0.10, 0.14) * frame.moon.w, by_moon);
    return hue * (strength * beam * reach);
}

@fragment
fn sky_effects(in: Varyings) -> @location(0) vec4f {
    let size = vec2i(textureDimensions(scene));
    let p = min(vec2i(in.uv * vec2f(size)), size - 1);
    let z = metres(p);
    let sample_here = textureLoad(scene, p, 0);
    // Water has traced its own reflections, and nothing shades it from close by.
    let watery = is_watery(sample_here.a);
    var local = vec4f(0.0);
    if !watery {
        local = reflection(p, size, z, gloss_of(sample_here.a));
    }
    // Keep bright glints from the sun over a reflected silhouette.
    let share = local.a * (1.0 - smoothstep(1.0, 3.5, sample_here.g));
    var ambient = vec4f(0.0, 0.0, 0.0, 1.0);
    if !watery { ambient = indirect(p, size, z, sample_here.rgb); }
    let bounce = mix(ambient.rgb, local.rgb, share) + shafts(in.uv, z, size);
    return vec4f(bounce, ambient.a * (1.0 - share));
}
