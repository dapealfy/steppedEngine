// Rooms whose lamps are on all day, such as shops. What stands in one has a negative number
// where others say how much of the sky they see: how much it gets of the light there. See
// `Kit::indoors` in mesh.rs. That light looks the same on the screen at any hour, since eyes
// get used to it, only a little dimmer from out in the sun.

fn indoor_bright() -> f32 {
    return (1.16 + 0.06 * dusk_now()) / light.exposure;
}

// What long lamps in a white ceiling throw onto something that faces `n`. The white floor throws
// much of it back up.
fn tube_light(n: vec3f, share: f32) -> vec3f {
    return vec3f(1.0, 0.985, 0.95) * (0.86 + 0.14 * n.y) * share * PI * indoor_bright();
}

// What smooth things mirror there: the lamps overhead, white walls and a grey floor.
fn room_mirrored(ray: vec3f) -> vec3f {
    return room_glossed(ray, 0.0);
}

// The same for a surface of any roughness. Rough ones see all of it at once.
fn room_glossed(ray: vec3f, roughness: f32) -> vec3f {
    let spread = 0.18 + 0.7 * roughness;
    let lamps = smoothstep(0.74 - spread, 0.74 + spread, ray.y) * 0.18 / spread;
    return vec3f(1.0, 0.985, 0.95) * (0.42 + 0.18 * ray.y + 2.2 * lamps) * indoor_bright();
}

// The floor of a shop: smooth white tiles of 60 cm with thin joints. `uv` counts metres from the
// middle of the front.
fn shop_tiles(uv: vec2f, tint: vec3f, pixel: f32) -> vec3f {
    let cell = uv / 0.6;
    let inside = (0.5 - abs(fract(cell) - 0.5)) * 0.6;
    let wide = max(pixel, 0.004);
    let joint = (1.0 - smoothstep(0.0, wide, min(inside.x, inside.y))) * min(0.004 / wide, 1.0);
    let own = fract(sin(dot(floor(cell), vec2f(12.99, 78.23))) * 43758.5);
    let clouds = patches(uv * 3.1 + own * 17.0);
    return tint * (0.94 + 0.05 * own + 0.04 * clouds) * (1.0 - 0.55 * joint);
}

// How bright what such a floor mirrors is at a place: the lamps in the ceiling, 2.95 m above it.
// `ray` runs away from it, along both directions of `uv` and up. `room` says how many rows of
// lamps there are, and in decimetres half of the width and the depth of the room. Matches
// `Shop::ceiling` in room.rs.
fn ceiling_mirrored(uv: vec2f, ray: vec3f, room: vec3u) -> vec3f {
    let far = 2.95 / max(ray.y, 0.02);
    let at = uv + ray.xz * far;
    let soft = 0.02 + 0.015 * far;
    let row = at.x / 2.4 + select(0.5, 0.0, (room.x & 1u) == 1u);
    let across = abs(fract(row + 0.5) - 0.5) * 2.4;
    let along = abs(fract((at.y - 1.2) / 1.8 + 0.5) - 0.5) * 1.8;
    let lamp = (1.0 - smoothstep(0.3 - soft, 0.3 + soft, across)) * (1.0 - smoothstep(0.6 - soft, 0.6 + soft, along));
    let inside = abs(at.x) < 0.1 * f32(room.y) && at.y > 0.0 && at.y < 0.1 * f32(room.z);
    return vec3f(1.0, 0.985, 0.95) * select(0.45, 0.6 + 2.6 * lamp, inside) * indoor_bright();
}
