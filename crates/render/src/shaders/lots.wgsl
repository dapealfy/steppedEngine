// Where towns are built on, and where their parks are. Matches `Settled::map` in
// studio-town. Expects `town_map`, `surface_sampler` and `frame`.

struct Lots {
    // Metres to the nearest lot, negative on it. Further away than 8 m it stays
    // the same.
    room: f32,
    // From 0 in a village to 1 in the middle of a city.
    urban: f32,
    // 1 on the lawn of a park, and 0 elsewhere.
    lawn: f32,
}

fn lots_at(p: vec2f) -> Lots {
    const LAWN = 165.0 / 255.0;
    const CITY = 90.0 / 255.0;
    let texel = textureSampleLevel(town_map, surface_sampler, p / (2.0 * frame.half_size) + 0.5, 0.0).rg;
    let lawn = smoothstep(0.42, 0.58, texel.g);
    let urban = select(texel.g, texel.g - LAWN, lawn > 0.5) / CITY;
    return Lots(texel.r * 12.0 - 4.0, clamp(urban, 0.0, 1.0), lawn);
}

fn room_beside_lots(p: vec2f) -> f32 {
    return lots_at(p).room;
}
