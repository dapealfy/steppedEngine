// How large the round spot gets that a lens makes of a point which it is not focused on.

struct Lens {
    // How many metres away everything is sharp, and how wide a point gets that is infinitely
    // far away, as a part of the picture's height.
    focus: f32,
    blur: f32,
    // The near plane, in metres.
    near: f32,
    // As the camera shakes from frame to frame, in parts of the screen.
    shake_x: f32,
    shake_y: f32,
}

// No spot reaches further than this around its middle.
const WIDEST = 0.045;

// How far it reaches around its middle, in parts of the picture's height, for something with
// a depth. Less than 0 for what is closer than the focus.
fn spot(depth: f32, lens: Lens) -> f32 {
    let away = lens.near / max(depth, 1e-6);
    return clamp(0.5 * lens.blur * (1.0 - lens.focus / away), -WIDEST, WIDEST);
}
