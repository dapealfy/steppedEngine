// Waterfalls, and the rock that they keep wet.

@group(1) @binding(10) var<storage, read> falls: array<Fall>;

// The rock around a waterfall is wet and dark, and moss grows on it. Returns how
// wet a place is, from 0 to 1.
fn spray_at(world: vec3f) -> f32 {
    var wet = 0.0;
    for (var i = 0u; i < arrayLength(&falls); i++) {
        let fall = falls[i];
        if fall.height <= 0.0 {
            continue;
        }
        let landing = fall.lip + fall.ahead * fall.reach;
        let reach = 0.5 * fall.width + 0.6 * fall.height + 8.0;
        let flat = distance(world.xz, landing) / reach;
        let low = world.y - (fall.top - fall.height);
        let above = smoothstep(fall.height + 4.0, 0.3 * fall.height, low);
        wet = max(wet, (1.0 - smoothstep(0.35, 1.0, flat)) * above);
    }
    return wet;
}
