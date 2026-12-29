// What the alpha of the picture says of a pixel besides its colour, for all that looks at the finished
// picture: reflections (sky_engine.wgsl), water (water_engine.wgsl) and the blending of frames
// (history.wgsl). All of these numbers are made and read here, and nowhere else.
//
//   upright glass    leaves   nothing  bodies  cloth  leaves   wet ground, water in pools   water
//   0.32 to 0.875    0.976      1      1.004   1.008  1.024          1.125 to 1.8             4
//
// Whatever covers only a part of a pixel says only that share of it, and 1 for the rest. A hair covers any
// share, so nothing else lies between 1 and what bodies say. Leaves swing both ways, and begin beyond that.
// A gloss begins so far out that even a quarter of a pixel of it, the least that an edge covers, lies
// beyond the leaves. The picture keeps all of it in half precision: 1024 steps above 1, 2048 below it.

// Somebody's body. Matches marks.rs.
const BODY = 1.00390625;
// Loose cloth that flutters, on them or elsewhere. Every frame shows something else of that.
const LOOSE = 1.0078125;
// How far from 1 leaves begin and end, and how many metres they have swung then in a single frame.
const SWUNG_FROM = 0.0087890625;
const SWUNG_TO = 0.0244140625;
const SWUNG_BY = 0.024;
// How far from 1 a gloss begins, and the weakest one that anybody sees.
const GLOSS_FROM = 0.1;
const WEAKEST = 0.025;
// Water. Spray, fire and smoke say more the thicker they are, and count as water from a sixth on.
const WATERY = 4.0;
// What of those is thinner than this nobody sees. It would only say something wrong.
const THINNEST = 0.0035;

fn is_watery(says: f32) -> bool {
    return says > 2.5;
}

fn somebody(says: f32) -> bool {
    return says > 1.0004 && says < 1.0 + 0.5 * (LOOSE - 1.0 + SWUNG_FROM);
}

fn flutters(says: f32) -> bool {
    return somebody(says) && says > 0.5 * (BODY + LOOSE);
}

// What a leaf says that has swung so many metres since the frame before, up and a little down the wind.
fn has_swung(by: f32) -> f32 {
    return 1.0 + sign(by) * mix(SWUNG_FROM, SWUNG_TO, min(abs(by) / SWUNG_BY, 1.0));
}

// How far something has swung that says this. Only leaves have.
fn swing_of(says: f32) -> f32 {
    let off = says - 1.0;
    let share = max((abs(off) - SWUNG_FROM) / (SWUNG_TO - SWUNG_FROM), 0.0);
    return select(0.0, sign(off) * share * SWUNG_BY, abs(off) < 0.028);
}

// What something says that mirrors so much of what is around it, below zero if it is upright glass.
fn has_gloss(gloss: f32) -> f32 {
    return select(1.0, 1.0 + gloss + sign(gloss) * GLOSS_FROM, abs(gloss) >= WEAKEST);
}

// How much something mirrors that says this.
fn gloss_of(says: f32) -> f32 {
    let off = says - 1.0;
    return sign(off) * max(abs(off) - GLOSS_FROM, 0.0);
}
