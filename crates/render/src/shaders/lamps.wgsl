// The haze that shines around every lamp, and the lamp itself from so far away that nobody
// draws its glass any more. Follows light.wgsl.

struct Haze {
    // Where the lamp is, and how much haze there is.
    @location(0) place: vec4f,
    // The last number is the cosine of its cone's rim, or less than -1.5 without one.
    @location(1) colour: vec4f,
    @location(2) way: vec4f,
}

struct HazeVaryings {
    @builtin(position) position: vec4f,
    @location(0) corner: vec2f,
    @location(1) @interpolate(flat) haze: vec3f,
    // The lamp in the middle of it, and how large that is in parts of the haze.
    @location(2) @interpolate(flat) core: vec4f,
    // Where the lamp is on the screen, and how far away.
    @location(3) @interpolate(flat) at: vec3f,
}

@vertex
fn haze(@builtin(vertex_index) index: u32, it: Haze) -> HazeVaryings {
    // How far the haze reaches, and how large a lamp is, in metres.
    const HAZE = 2.4;
    const GLASS = 0.2;
    let corner = vec2f(f32(index & 1u), f32(index >> 1u)) * 2.0 - 1.0;
    let offset = frame.eye - it.place.xyz;
    let away = length(offset);
    let view = offset / max(away, 1e-3);
    // The picture is some 800 pixels high.
    let pixel = away * length(frame.up) / 400.0;
    let wide = HAZE * it.place.w;
    let radius = max(wide, 2.0 * pixel);
    // Whoever does not stand in its cone sees little of a lamp.
    var shown = 1.0;
    if it.colour.w > -1.5 {
        shown = 0.03 + 0.97 * smoothstep(it.colour.w - 0.1, mix(it.colour.w, 1.0, 0.6), dot(view, it.way.xyz));
    }
    // It is a flat disc, which would cut through whoever stands beside a bulb in a small room.
    shown *= smoothstep(1.2, 2.6, away / max(wide, 1e-3));
    let colour = it.colour.rgb * shown;
    let damp = 1.0 + 0.8 * frame.weather.x + 2.5 * frame.weather.y;
    // What is smaller than a pixel gets fainter instead.
    let share = wide / radius;
    let glass = max(GLASS, 0.75 * pixel);
    let far = smoothstep(40.0, 140.0, away);
    // In front of its own glass.
    let middle = it.place.xyz + view * min(0.3, 0.3 * away);
    let place = middle + (normalize(frame.right) * corner.x + normalize(frame.up) * corner.y) * radius;
    let clip = frame.view_projection * vec4f(middle, 1.0);
    return HazeVaryings(
        frame.view_projection * vec4f(place, 1.0),
        corner,
        colour * (0.019 * damp * share * share),
        vec4f(colour * (0.42 * far * (GLASS * GLASS) / (glass * glass)), glass / radius),
        vec3f(clip.xy / max(clip.w, 1e-3) * vec2f(0.5, -0.5) + 0.5, away),
    );
}

@fragment
fn shade_haze(in: HazeVaryings) -> @location(0) vec4f {
    let out = dot(in.corner, in.corner);
    let left = max(1.0 - out, 0.0);
    let glass = in.core.rgb * exp(-out / (in.core.w * in.core.w)) * left;
    let seen = in.haze * (left * left / (1.0 + 9.0 * out)) + glass;
    return vec4f(seen * air_until(in.at.xy, in.at.z).a, 0.0);
}
