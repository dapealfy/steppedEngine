// How far a pixel has moved since the frame before, in parts of the screen, as the single
// number that is free in the alpha of a picture: 7 bits for each direction, finer for slow
// ones. They are the bits of a number of half precision between 2^-14 and 4, so a texture
// keeps them as they are.

const FASTEST = 0.08;

fn motion(by: vec2f) -> f32 {
    let share = clamp(by / FASTEST, vec2f(-1.0), vec2f(1.0));
    let steps = vec2u(round(sign(share) * sqrt(abs(share)) * 63.0) + 63.0);
    return unpack2x16float(0x0400u + steps.x + 128u * steps.y).x;
}

fn moved_by(alpha: f32) -> vec2f {
    let steps = (pack2x16float(vec2f(alpha, 0.0)) & 0xffffu) - 0x0400u;
    let share = (vec2f(f32(steps & 127u), f32((steps >> 7u) & 127u)) - 63.0) / 63.0;
    return FASTEST * share * abs(share);
}

// The same for four pixels at once: how far each moved across, and then down.
fn four_moved_by(alpha: vec4f) -> mat2x4f {
    let pairs = vec2u(pack2x16float(alpha.xy), pack2x16float(alpha.zw));
    let steps = vec4u(pairs.x & 0xffffu, pairs.x >> 16u, pairs.y & 0xffffu, pairs.y >> 16u) - 0x0400u;
    let across = (vec4f(steps & vec4u(127u)) - 63.0) / 63.0;
    let down = (vec4f((steps >> vec4u(7u)) & vec4u(127u)) - 63.0) / 63.0;
    return mat2x4f(FASTEST * across * abs(across), FASTEST * down * abs(down));
}
