// The people in the streets: heads, bodies, clothes and shoes that hang on bones, for
// everybody as tall and as heavy as they are, and in their own colours.
// Matches crowd.rs, and crowd.rs in studio-assets.

struct Walker {
    // From their own frame into the world.
    place: mat4x4f,
    // Where their bones begin in the list, and which picture their skin has. For the people
    // of the story also which fine pictures they have, and where the rows of `moves` begin.
    first: vec4u,
    // How tall they are compared to the shared body, how heavy, how high their soles lift
    // them, and how thick clothes lie on their shoulders.
    shape: vec4f,
    // Weight distribution, muscularity, tan, garment wear.
    body: vec4f,
    // The height from which on something is pressed to the body because something else is
    // worn over it: the top if the next number is 1, what is worn below if it is -1. Then
    // how high and how far ahead the neck is.
    tuck: vec4f,
    // The colour that the fabric of the top has now, and how far the hues of what is
    // printed on it are turned. Then the colour that it has in its picture, and how much of
    // that may differ from it without being a print.
    top: vec4f,
    top_was: vec4f,
    below: vec4f,
    below_was: vec4f,
    shoes: vec4f,
    // How bright skin and hair are compared to their pictures, how grey the hair is, and how light
    // the eyes are, from brown to blue.
    tint: vec4f,
    // How far the eyes are shut, how far the mouth is open, what the brows do, and how far
    // the corners of the mouth are up.
    face: vec4f,
    // Where both eyes and the line between the lips are at rest. After the eyes, how high a skirt
    // begins and ends, or 0 without one, and after the lips 1 for somebody with a fine head.
    left: vec4f,
    right: vec4f,
    mouth: vec4f,
    // How the picture lies on the skin above each eye: for metres to the side and up, how far
    // to the right and down, and then where the eyes are in it. For the people of the story,
    // where the left eyeball is and how large, the right one, and the tip of the nose, with 1
    // for somebody whose nape is seen down to the body.
    lids: array<vec4f, 3>,
    // Which way the air goes that comes at them, and how many metres a second: the wind less
    // their own way.
    air: vec4f,
}

// How a bone has moved since the person stood relaxed, as a dual quaternion.
struct CrowdBone {
    real: vec4f,
    dual: vec4f,
}

@group(3) @binding(0) var<storage, read> walkers: array<Walker>;
@group(3) @binding(1) var<storage, read> bones: array<CrowdBone>;
// Whom an instance shows, and in the last three bits in which shadow map.
@group(3) @binding(2) var<storage, read> order: array<u32>;
// How the corners of fine heads move: for each of six shapes a place and a way.
@group(3) @binding(3) var<storage, read> moves: array<u32>;
@group(3) @binding(4) var pictures: texture_2d_array<f32>;
// The colours of fine heads, and which way their skin faces.
@group(3) @binding(5) var fine_pictures: texture_2d_array<f32>;
@group(3) @binding(6) var fine_bumps: texture_2d_array<f32>;
@group(3) @binding(7) var picture_sampler: sampler;

const HEAD = 0u;
const SKIN = 1u;
const TOP = 2u;
const BELOW = 3u;
const SHOE = 4u;
const SOLE = 5u;
const LACES = 6u;
const PHONE = 7u;
const FINE = 8u;
const CAP = 9u;
const EYE = 10u;
const LASH = 11u;
const TOOTH = 12u;
const GUM = 13u;
const GOLD = 14u;
const HORN = 15u;
const WOVEN = 16u;
const HAND = 17u;

// Metres that the largest numbers of a corner stand for.
const MOST_HEAVIER = 0.1;
const MOST_OFF = 0.2;
const MOST_MOVED = 0.03;
// What a fine face can do: shut the eyes, open the mouth, raise and knit the brows, smile, sulk.
const SHAPES = 6u;

// The bones of the arms come before those of the legs. Matches bones.rs in studio-play.
const HEAD_BONE = 5u;
const FIRST_ARM = 6u;
const FIRST_LEG = 18u;

struct CrowdCorner {
    @location(0) position: vec3f,
    // Which way the surface faces, and how open the place is.
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) bones: vec4u,
    @location(4) weights: vec4f,
    // Which picture it has, for clothes, and in the end what it is made of. On fine heads
    // how wet it is, then in two parts which row of `moves` it has.
    @location(5) look: vec4f,
    // Where it goes when somebody is heavier, and how far it lies above the skin.
    @location(6) heavier: vec4f,
}

struct CrowdVaryings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec4f,
    // Where it is and which way it faces at rest, on the shared body.
    @location(2) own: vec3f,
    @location(3) faced: vec3f,
    @location(4) uv: vec2f,
    // Who it is, what it is made of, and which picture that has.
    @location(5) @interpolate(flat) who: vec3u,
    // The second number of its look, or how wet it is.
    @location(6) look: f32,
}

struct Strolled {
    place: vec3f,
    normal: vec3f,
}

// Somebody's corner before any bone moves it.
struct Shaped {
    place: vec3f,
    normal: vec3f,
}

fn turned(q: vec4f, v: vec3f) -> vec3f {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

fn is_arm(bone: u32) -> bool {
    return bone >= FIRST_ARM && bone < FIRST_LEG;
}

fn stuff_of(corner: CrowdCorner) -> u32 {
    return u32(corner.look.w * 255.0 + 0.5);
}

// How far the lips part so far to the side of the middle of a mouth, compared to there.
fn mouth_opens(aside: f32) -> f32 {
    return 1.0 - smoothstep(0.0050, 0.0215, abs(aside));
}

// What a face does: the jaw goes down below the line between the lips, and the brows move.
fn moved_face(rest: vec3f, who: u32) -> vec3f {
    var p = rest;
    let face = walkers[who].face;
    let lips = rest - walkers[who].mouth.xyz;
    if face.y > 0.0 {
        // The corners of the mouth stay together. Further down, all of the jaw moves.
        let parted = mix(mouth_opens(lips.x), 1.0, 1.0 - smoothstep(-0.034, -0.006, lips.y));
        let much = (1.0 - smoothstep(-0.0030, 0.0008, lips.y)) * smoothstep(-0.088, -0.045, lips.y)
            * smoothstep(-0.080, -0.030, lips.z) * (1.0 - smoothstep(0.045, 0.075, abs(lips.x))) * parted;
        p += vec3f(0.0, -0.0115, -0.0040) * face.y * much;
        // The corners of the mouth come closer to each other.
        p.x -= 0.10 * face.y * lips.x * exp(-pow(lips.y / 0.012, 2.0)) * smoothstep(-0.030, -0.005, lips.z);
    }
    if face.w != 0.0 {
        // The corners go up, out and back, and take the cheeks along. Or they go down.
        let aside = abs(lips.x);
        let ahead = smoothstep(-0.060, -0.025, lips.z);
        let corner = exp(-pow((aside - 0.026) / 0.012, 2.0) - pow(lips.y / 0.013, 2.0)) * ahead;
        let cheek = exp(-pow((aside - 0.040) / 0.017, 2.0) - pow((lips.y - 0.026) / 0.018, 2.0)) * ahead;
        let glad = max(face.w, 0.0);
        let sad = max(-face.w, 0.0);
        p += vec3f(sign(lips.x) * 0.0046, 0.0062, -0.0030) * glad * corner;
        p += vec3f(sign(lips.x) * 0.0010, 0.0034, 0.0022) * glad * cheek;
        p += vec3f(sign(lips.x) * -0.0006, -0.0052, -0.0006) * sad * corner;
    }
    if face.z != 0.0 {
        for (var side = 0; side < 2; side++) {
            let eye = select(walkers[who].right.xyz, walkers[who].left.xyz, side == 0);
            let at = rest - eye - vec3f(0.0, 0.019, 0.0);
            let much = exp(-pow(at.x / 0.021, 2.0) - pow(at.y / 0.010, 2.0)) * smoothstep(-0.05, -0.02, at.z);
            // Anger pulls their inner ends down and together, shock lifts all of them.
            let inner = clamp(0.5 - at.x * sign(eye.x) / 0.034, 0.0, 1.0);
            p.y += much * select(0.0085 * face.z * inner, 0.0065 * face.z, face.z > 0.0);
            p.x += much * select(0.0040 * face.z * inner * sign(eye.x), 0.0, face.z > 0.0);
        }
    }
    return p;
}

// What a fine face does with one of its corners.
fn moved_fine(rest: Shaped, row: u32, who: u32) -> Shaped {
    var it = rest;
    let face = walkers[who].face;
    let first = 3u * SHAPES * (walkers[who].first.w + row);
    let much = array<f32, 6>(face.x, face.y, max(face.z, 0.0), max(-face.z, 0.0), max(face.w, 0.0), max(-face.w, 0.0));
    for (var shape = 0u; shape < SHAPES; shape++) {
        if much[shape] != 0.0 {
            let at = first + 3u * shape;
            let a = unpack2x16snorm(moves[at]);
            let b = unpack2x16snorm(moves[at + 1u]);
            let c = unpack2x16snorm(moves[at + 2u]);
            it.place += vec3f(a, b.x) * (MOST_MOVED * much[shape]);
            it.normal += vec3f(b.y, c) * (2.0 * much[shape]);
        }
    }
    if face.x != 0.0 && face.x < 1.0 {
        // Lids go around the eye, and not straight through it.
        let left = walkers[who].lids[0].xyz;
        let right = walkers[who].lids[1].xyz;
        let ball = select(right, left, distance(rest.place, left) < distance(rest.place, right));
        let way = vec3f(unpack2x16snorm(moves[first]), unpack2x16snorm(moves[first + 1u]).x) * MOST_MOVED;
        let open = rest.place - ball;
        let straight = open + way * face.x;
        let far = mix(length(open), length(open + way), face.x);
        it.place += normalize(straight) * far - straight;
    }
    it.normal = normalize(it.normal);
    return it;
}

// Where a corner is before any bone moves it: as tall and as heavy as the person is.
fn shaped(corner: CrowdCorner, who: u32) -> Shaped {
    let shape = walkers[who].shape;
    let tuck = walkers[who].tuck;
    let stuff = stuff_of(corner);
    let off = corner.heavier.w * MOST_OFF;
    let body = walkers[who].body;
    let h = corner.position.y;
    let waist = 1.0 - smoothstep(0.02, 0.24, abs(h - 1.08));
    let hip = 1.0 - smoothstep(0.02, 0.22, abs(h - 0.87));
    let chest = 1.0 - smoothstep(0.02, 0.18, abs(h - 1.33));
    let build = shape.y + 0.27 * body.x * (waist - hip) + 0.16 * body.y * chest;
    var p = corner.position + corner.heavier.xyz * (MOST_HEAVIER * build);
    // Keep skin and sleeves together. Forearm rotation relative to the
    // upper arm measures elbow flexion even when the whole body turns.
    if body.y > 0.0 && (stuff == SKIN || stuff == TOP) {
        let first = walkers[who].first.x;
        var flex = 0.0;
        for (var i = 0u; i < 4u; i++) {
            let joint = corner.bones[i];
            if (joint == 7u || joint == 13u) && corner.weights[i] > 0.0 {
                let a = bones[first + joint].real;
                let b = bones[first + joint + 1u].real;
                flex += corner.weights[i] * smoothstep(0.02, 0.47, 1.0 - abs(dot(a, b)));
            }
        }
        p += corner.normal.xyz * body.y * flex * 0.010;
    }
    var n = corner.normal.xyz;
    if stuff >= FINE && stuff < WOVEN {
        let row = u32(corner.look.y * 255.0 + 0.5) + 256u * u32(corner.look.z * 255.0 + 0.5);
        if row > 0u {
            let it = moved_fine(Shaped(p, n), row, who);
            p = it.place;
            n = it.normal;
        }
    } else if stuff == HEAD {
        p = moved_face(p, who);
        if off > -0.9 * MOST_OFF {
            // Long hair falls over what is worn, wherever that is.
            let much = 1.0 - smoothstep(tuck.z - 0.01, tuck.z + 0.06, p.y);
            let out = (p - vec3f(0.0, tuck.z - 0.17, tuck.w)) * vec3f(0.6, 1.0, 1.3);
            p += normalize(out) * max(shape.w + 0.007 - off, 0.0) * much;
        }
    } else if stuff == WOVEN {
        // It hangs over what is worn below.
    } else if (stuff == TOP && tuck.y > 0.0) || (stuff == BELOW && tuck.y < 0.0) {
        // Whatever is worn inside of something else lies close to the skin. Trousers do so
        // from a little below the hem of a shirt, or their pockets would come through it.
        let inside = select(smoothstep(tuck.x - 0.06, tuck.x - 0.01, p.y), 1.0 - smoothstep(tuck.x + 0.004, tuck.x + 0.075, p.y), stuff == TOP);
        let out = vec3f(p.x, 0.0, p.z - tuck.w) + vec3f(0.0, 0.0, 1e-5);
        // Behind the hem they lie deeper still, where a thigh that comes up would push them out.
        let deeper = select(0.013 * smoothstep(tuck.x - 0.015, tuck.x + 0.035, p.y), 0.0, stuff == TOP);
        p -= normalize(out) * (max(off - 0.0025, 0.0) * inside + deeper);
    } else if stuff == SKIN && walkers[who].left.w > 0.0 && !is_arm(corner.bones.x) {
        // Legs are a little thinner where a skirt hides them, and never come through it.
        let top = walkers[who].left.w;
        let low = walkers[who].right.w;
        let much = smoothstep(low + 0.02, low + 0.12, p.y) * (1.0 - smoothstep(top - 0.05, top + 0.02, p.y));
        p -= corner.normal.xyz * (0.014 + 0.012 * max(shape.y, 0.0)) * much;
    }
    return Shaped(p * shape.x + vec3f(0.0, shape.z, 0.0), n);
}

// How freely something moves in the air: cloth as far as it stands off the skin, unless it is worn inside of
// something else, and long hair the further down it hangs. Skirts stand off so far that they move more.
fn freedom(corner: CrowdCorner, stuff: u32, who: u32) -> f32 {
    let off = corner.heavier.w * MOST_OFF;
    let tuck = walkers[who].tuck;
    if stuff == HEAD {
        return select(0.0, 1.0 - smoothstep(tuck.z - 0.18, tuck.z + 0.06, corner.position.y), off > -0.9 * MOST_OFF);
    }
    let inside = (stuff == TOP && tuck.y > 0.0 && corner.position.y < tuck.x + 0.03) || (stuff == BELOW && tuck.y < 0.0 && corner.position.y > tuck.x - 0.06);
    if inside || !(stuff == TOP || stuff == BELOW || stuff == WOVEN) {
        return 0.0;
    }
    return smoothstep(0.014, 0.040, off) + 1.2 * smoothstep(0.05, 0.14, off);
}

// Where the bones have taken a corner, in the world. Mixing dual quaternions keeps
// elbows and shoulders full where mixing matrices would pinch them.
fn strolled(corner: CrowdCorner, who: u32) -> Strolled {
    let first = walkers[who].first.x;
    let lead = bones[first + corner.bones.x];
    var real = lead.real * corner.weights.x;
    var dual = lead.dual * corner.weights.x;
    for (var i = 1; i < 4; i++) {
        let weight = corner.weights[i];
        if weight > 0.0 {
            let bone = bones[first + corner.bones[i]];
            let same = select(-weight, weight, dot(bone.real, lead.real) >= 0.0);
            real += bone.real * same;
            dual += bone.dual * same;
        }
    }
    let scale = 1.0 / length(real);
    real *= scale;
    dual *= scale;
    let shift = 2.0 * (real.w * dual.xyz - dual.w * real.xyz + cross(real.xyz, dual.xyz));
    let rest = shaped(corner, who);
    let place = (walkers[who].place * vec4f(turned(real, rest.place) + shift, 1.0)).xyz;
    let normal = (walkers[who].place * vec4f(turned(real, rest.normal), 0.0)).xyz;
    let air = walkers[who].air;
    let free = freedom(corner, stuff_of(corner), who);
    if free == 0.0 || air.w < 0.05 {
        return Strolled(place, normal);
    }
    // The inside of cloth faces the body, and away from that is out: from both legs, or from the middle.
    let own = corner.position;
    let middle = select(0.0, 0.1 * sign(own.x), own.y < 0.8 && walkers[who].left.w == 0.0);
    let inner = dot(rest.normal, vec3f(own.x - middle, 0.0, own.z)) < 0.0;
    let out = normalize(select(normal, -normal, inner));
    // Nobody's clothes flutter in step with those of others. What each has for themselves is how bright
    // their skin and their hair are.
    let luck = fract(dot(walkers[who].tint.xy, vec2f(31.7, 17.3)));
    let blown = in_the_air(own, out, air, vec3f(0.0), 400.0 / (length(frame.up) * distance(frame.eye, place)), luck);
    var by = free * blown.by;
    // Not further than half way to the skin, nor into the arms.
    let room = 0.4 * max(corner.heavier.w * MOST_OFF, 0.0);
    let off = dot(by, out);
    by += out * (clamp(off, -room, room_outside(own, rest.normal)) - off);
    let slope = (walkers[who].place * vec4f(turned(real, free * blown.slope), 0.0)).xyz;
    return Strolled(place + by, leaned(normal, out, slope));
}

@vertex
fn stroll(corner: CrowdCorner, @builtin(instance_index) instance: u32) -> CrowdVaryings {
    let who = order[instance] >> 3u;
    let it = strolled(corner, who);
    let stuff = stuff_of(corner);
    var out: CrowdVaryings;
    out.position = frame.view_projection * vec4f(it.place, 1.0);
    out.world = it.place;
    out.normal = vec4f(it.normal, corner.normal.w);
    out.own = corner.position;
    out.faced = corner.normal.xyz;
    out.uv = corner.uv;
    let has_own = stuff == TOP || stuff == BELOW || stuff >= WOVEN;
    out.who = vec3u(who, stuff, select(walkers[who].first.y, u32(corner.look.x * 255.0 + 0.5), has_own));
    out.look = select(corner.look.y, corner.look.x, stuff >= FINE && stuff < WOVEN);
    return out;
}

@vertex
fn stroll_shadow(corner: CrowdCorner, @builtin(instance_index) instance: u32) -> @builtin(position) vec4f {
    let entry = order[instance];
    let who = entry >> 3u;
    let it = strolled(corner, who);
    // The skin of the neck reaches over that of the body, and must not shade it.
    let stuff = stuff_of(corner);
    let is_neck = (stuff == HEAD || stuff == FINE) && corner.position.y < walkers[who].tuck.z + 0.06;
    let place = it.place - it.normal * select(0.0, 0.0035, is_neck);
    return frame.cascades[entry & 7u].matrix * vec4f(place, 1.0);
}

// The gloss of the sun (GGX, with Hammon's approximation for its shadowing).
fn gleam(n: vec3f, view: vec3f, roughness: f32) -> f32 {
    let toward_sun = max(dot(n, frame.sun), 0.0);
    let toward_eye = max(dot(n, view), 0.05);
    let facing = max(dot(n, normalize(view + frame.sun)), 0.0);
    let a = roughness * roughness;
    let spread = facing * facing * (a * a - 1.0) + 1.0;
    let hidden = mix(2.0 * toward_sun * toward_eye, toward_sun + toward_eye, a);
    return min(a * a / (PI * spread * spread) * 0.5 / max(hidden, 0.01), 40.0) * toward_sun;
}

// Whether somebody has a fine head. The skin below its neck looks like that of the face.
fn is_fine(who: u32, stuff: u32) -> bool {
    return stuff == FINE || stuff == HAND || (stuff == SKIN && walkers[who].mouth.w > 0.0);
}

// The slope of a random relief at a place on the body, seen from all three sides.
// `finest` says how many bumps there are to a metre.
fn grain(own: vec3f, n: vec3f, finest: f32) -> vec3f {
    let p = own * finest;
    let w = n * n;
    let x = patches_and_slope(p.yz + 11.0).yz * w.x;
    let y = patches_and_slope(p.zx + 37.0).yz * w.y;
    let z = patches_and_slope(p.xy + 73.0).yz * w.z;
    let slope = vec3f(y.y + z.x, x.x + z.y, x.y + y.x);
    return slope - n * dot(slope, n);
}

fn shown_at(world: vec3f) -> vec2f {
    let clip = frame.view_projection * vec4f(world, 1.0);
    return clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
}

// How much of a stripe lies below a pixel. There is one from every whole number on,
// `share` of the way to the next, and the pixel is `wide`.
fn striped(x: f32, share: f32, wide: f32) -> f32 {
    let w = max(wide, 1e-4);
    let a = x - 0.5 * w;
    let b = x + 0.5 * w;
    let before = floor(a) * share + min(fract(a), share);
    let after = floor(b) * share + min(fract(b), share);
    return clamp((after - before) / w, 0.0, 1.0);
}

// A colour whose hue is turned, which keeps greys as they are.
fn hued(colour: vec3f, turn: f32) -> vec3f {
    let axis = vec3f(0.57735);
    return colour * cos(turn) + cross(axis, colour) * sin(turn) + axis * dot(axis, colour) * (1.0 - cos(turn));
}

// The colour of clothes. `picture.a` says how much of a place is fabric that can be dyed,
// and how bright that is, up to twice as bright as the fabric on the whole. `was.w` is how
// much of the picture may differ from the fabric without being a print.
fn dyed(picture: vec4f, now: vec4f, was: vec4f) -> vec3f {
    let grey = vec3f(0.30, 0.55, 0.15);
    let fabric = 2.0 * picture.a;
    let rest = picture.rgb - fabric * was.rgb;
    let bright = dot(picture.rgb, grey) + 0.002;
    let print = smoothstep(was.w, was.w + 0.35, dot(abs(rest), grey) / bright);
    let cloth = now.rgb * bright / (dot(was.rgb, grey) + 0.002);
    let printed = select(hued(rest, now.w), rest, now.w == 0.0) + fabric * now.rgb;
    return max(mix(cloth, printed, print), vec3f(0.0));
}

struct Finish {
    colour: vec3f,
    normal: vec3f,
    roughness: f32,
    // How much it mirrors straight ahead, and how much fluff catches the light at the rim.
    least: f32,
    fluff: f32,
    // How far light spreads below the surface, for each colour.
    glows: vec3f,
    // What it shines with by itself, compared to a white wall in the shade.
    shines: vec3f,
    // How much of it is hair.
    hair: f32,
    // How much light gets into its folds.
    open: f32,
}

// The way that a surface faces whose picture of bumps says `bump` there. All else is how its
// place in the world and in the picture changes from this pixel to the next ones.
fn bumpy(n: vec3f, across: vec3f, along: vec3f, rightward: vec2f, downward: vec2f, bump: vec2f) -> vec3f {
    let a = cross(along, n);
    let b = cross(n, across);
    let u = a * rightward.x + b * downward.x;
    let v = a * rightward.y + b * downward.y;
    let scale = sign(dot(cross(across, along), n)) / sqrt(max(max(dot(u, u), dot(v, v)), 1e-24));
    return normalize(n * sqrt(max(1.0 - dot(bump, bump), 0.0)) + (u * bump.x + v * bump.y) * scale);
}

// Shuts the eyes of a face, and shows what is between its lips.
// `layer` is their picture, and the last two say how far a pixel reaches in it.
fn expression(colour: vec3f, own: vec3f, who: u32, layer: u32, rightward: vec2f, downward: vec2f) -> vec3f {
    var it = colour;
    let face = walkers[who].face;
    if face.x > 0.0 {
        for (var side = 0; side < 2; side++) {
            let eye = select(walkers[who].right.xyz, walkers[who].left.xyz, side == 0);
            let at = own - eye;
            let across = abs(at.x) / 0.0180;
            if across < 1.08 && abs(at.y) < 0.013 && at.z > -0.03 {
                let half = 0.0076 * max(1.0 - across * across, 0.0);
                // The lid is the skin above the lashes of the open eye, which comes down over them.
                let top = half + 0.0046;
                let edge = mix(half, -1.10 * half, face.x);
                let shut = smoothstep(0.0, 0.12, face.x);
                let up = clamp((at.y - edge) / (top - edge), 0.0, 1.0);
                let turn = walkers[who].lids[side];
                let middle = select(walkers[who].lids[2].zw, walkers[who].lids[2].xy, side == 0);
                let spot = vec2f(at.x, top - 0.0024 * (1.0 - up));
                let above = textureSampleGrad(pictures, picture_sampler, middle + vec2f(dot(turn.xy, spot), dot(turn.zw, spot)), layer, rightward, downward).rgb;
                // It is round over the eye, and has a fold where it goes in when the eye opens.
                let fold = 1.0 - smoothstep(0.0002, 0.0018, abs(at.y - half - 0.0004));
                let lid = above * walkers[who].tint.x * mix(0.86, 1.0, smoothstep(0.0, 0.5, up)) * (1.0 - 0.12 * fold);
                let within = shut * (1.0 - smoothstep(0.84, 1.06, across)) * smoothstep(edge - 0.0005, edge + 0.0005, at.y) * step(at.y, top);
                it = mix(it, lid, within);
                let lashes = 1.0 - smoothstep(0.0005, 0.0015, abs(at.y - edge));
                it *= 1.0 - 0.72 * shut * lashes * (1.0 - smoothstep(0.80, 1.02, across));
            }
        }
    }
    if face.y > 0.0 {
        let lips = own - walkers[who].mouth.xyz;
        let wide = 0.0215;
        if abs(lips.x) < wide && lips.z > -0.02 {
            let opens = mouth_opens(lips.x);
            // What is stretched between the lips is what lies behind them.
            let gap = smoothstep(-0.0032, -0.0022, lips.y) * (1.0 - smoothstep(-0.0004, 0.0004, lips.y)) * smoothstep(0.08, 0.35, opens);
            let teeth = smoothstep(-0.0012, -0.0007, lips.y) * smoothstep(0.35, 0.7, opens);
            let within = mix(vec3f(0.020, 0.0045, 0.0040), vec3f(0.36, 0.33, 0.28), 0.75 * teeth);
            it = mix(it, within, gap * smoothstep(0.02, 0.25, face.y));
        }
    }
    return it;
}

// What a phone shows: a bar with a name in it, and below that what people write.
fn screen(uv: vec2f, luck: f32) -> vec3f {
    let within = step(0.045, uv.x) * step(uv.x, 0.955) * step(0.022, uv.y) * step(uv.y, 0.978);
    let hue = fract(luck * 71.0);
    let bar = 0.35 + 0.35 * cos(6.2832 * (hue + vec3f(0.0, 0.33, 0.67)));
    let row = floor(uv.y * 11.0);
    let mine = fract(sin(row * 12.99 + luck * 78.2) * 437.6) > 0.5;
    let along = select(uv.x, 1.0 - uv.x, mine);
    let long = 0.35 + 0.45 * fract(sin(row * 39.3 + luck * 11.1) * 143.7);
    let bubble = step(0.10, along) * step(along, long) * step(0.18, fract(uv.y * 11.0));
    let paper = vec3f(0.80, 0.83, 0.86);
    let written = mix(paper, select(vec3f(0.98), bar + 0.2, mine), bubble);
    return within * mix(written, bar, step(uv.y, 0.12));
}

fn finish_of(in: CrowdVaryings, smooth_side: vec3f) -> Finish {
    var it = Finish(vec3f(0.5), smooth_side, 0.6, 0.04, 0.0, vec3f(0.0), vec3f(0.0), 0.0, 1.0);
    let pixel = max(length(dpdx(in.own)), length(dpdy(in.own)));
    // What is finer than a pixel evens out.
    let close = 1.0 - smoothstep(0.0004, 0.0014, pixel);
    let pores = 1.0 - smoothstep(0.0002, 0.0005, pixel);
    let stuff = in.who.y;
    let who = in.who.x;
    // Both ways to a colour are taken, for the size of a pixel in the picture.
    let picture = textureSample(pictures, picture_sampler, in.uv, in.who.z);
    let rightward = dpdx(in.uv);
    let downward = dpdy(in.uv);
    let across = dpdx(in.world);
    let along = dpdy(in.world);
    if stuff == FINE || stuff == CAP || stuff >= WOVEN {
        let layer = select(walkers[who].first.z, in.who.z, stuff >= WOVEN);
        let own = textureSampleGrad(fine_pictures, picture_sampler, in.uv, layer, rightward, downward);
        let bump = textureSampleGrad(fine_bumps, picture_sampler, in.uv, layer, rightward, downward).xy * 2.0 - 1.0;
        it.normal = bumpy(smooth_side, across, along, rightward, downward, bump);
        it.colour = own.rgb;
        if stuff == WOVEN {
            // Silk and nylon shine, and cotton has fluff.
            it.roughness = mix(0.88, 0.36, in.look);
            it.least = mix(0.03, 0.055, in.look);
            it.fluff = mix(0.05, 0.02, in.look);
            it.normal = normalize(it.normal - close * mix(0.10, 0.03, in.look) * grain(in.own, abs(in.faced), 1500.0));
            it.open = own.a;
            return it;
        }
        if stuff == HAND {
            // Nails shine, and palms a little.
            it.roughness = mix(0.60, 0.24, own.a);
            it.least = mix(0.026, 0.045, own.a);
            it.glows = vec3f(0.22, 0.08, 0.045);
            it.normal = normalize(it.normal - pores * 0.035 * (1.0 - own.a) * grain(in.own, abs(in.faced), 1650.0));
            return it;
        }
        if stuff == CAP {
            it.roughness = 0.9;
            it.least = 0.03;
            it.fluff = 0.04;
            return it;
        }
        it.hair = own.a;
        // Only what is wet shines, and a nose a little.
        it.roughness = mix(0.62, 0.28, in.look);
        it.least = mix(0.026, 0.034, in.look);
        it.glows = vec3f(0.22, 0.08, 0.045) * (1.0 - it.hair);
        if pores > 0.0 && it.hair < 0.5 {
            it.normal = normalize(it.normal - pores * 0.035 * grain(in.own, abs(in.faced), 1650.0));
        }
    } else if stuff == HEAD || stuff == SKIN {
        let tint = walkers[who].tint;
        it.hair = select(0.0, picture.a, stuff == HEAD);
        var skin = picture.rgb * tint.x;
        if stuff == SKIN {
            let sun = walkers[who].body.z;
            let arms = smoothstep(0.21, 0.28, abs(in.own.x));
            let exposed = mix(1.0 - smoothstep(0.51, 0.54, in.own.y), 1.0 - smoothstep(1.20, 1.23, in.own.y), arms);
            skin *= mix(vec3f(1.0), vec3f(0.89, 0.79, 0.73), sun * exposed);
        }
        if stuff == HEAD && it.hair < 0.9 {
            skin = expression(skin, in.own, who, in.who.z, rightward, downward);
        }
        let hair = picture.rgb * tint.y;
        let grey = 0.13 + 3.2 * dot(hair, vec3f(0.30, 0.55, 0.15));
        it.colour = mix(skin, mix(hair, vec3f(grey), tint.z), it.hair);
        it.roughness = 0.50;
        it.least = 0.027;
        it.glows = vec3f(0.20, 0.075, 0.04) * (1.0 - it.hair);
        if is_fine(who, stuff) {
            it.roughness = 0.62;
            it.least = 0.026;
            it.glows = vec3f(0.22, 0.08, 0.045);
            it.normal = normalize(smooth_side - pores * 0.035 * grain(in.own, abs(in.faced), 1650.0));
        } else if close > 0.0 && it.hair < 0.5 {
            it.normal = normalize(smooth_side - close * 0.07 * grain(in.own, abs(in.faced), 1050.0));
        }
    } else if stuff == TOP || stuff == BELOW {
        if stuff == TOP {
            it.colour = dyed(picture, walkers[who].top, walkers[who].top_was);
        } else {
            it.colour = dyed(picture, walkers[who].below, walkers[who].below_was);
        }
        let fade = walkers[who].body.w * smoothstep(0.46, 0.98, abs(in.faced.y));
        let damp = frame.weather.y * (0.32 + 0.68 * smoothstep(0.0, 0.7, in.normal.y));
        it.colour = mix(it.colour, vec3f(0.35, 0.31, 0.27), 0.13 * fade) * (1.0 - 0.28 * damp);
        it.roughness = 0.85 - 0.22 * damp;
        it.least = 0.03;
        it.fluff = 0.05;
        if close > 0.0 {
            it.normal = normalize(smooth_side - close * 0.15 * grain(in.own, abs(in.faced), 1000.0));
        }
    } else if stuff == SHOE {
        it.colour = walkers[who].shoes.rgb;
        it.roughness = 0.55;
        it.normal = normalize(smooth_side - close * 0.06 * grain(in.own, abs(in.faced), 640.0));
    } else if stuff == SOLE {
        // Trainers have white soles, and sandals some of the same kind as their straps.
        it.colour = mix(vec3f(0.62, 0.61, 0.585), walkers[who].shoes.rgb, walkers[who].shoes.w);
        it.roughness = 0.72;
    } else if stuff == PHONE {
        it.colour = 0.02 + 0.8 * walkers[who].shoes.rgb;
        it.roughness = 0.45;
        if in.look > 0.5 {
            it.colour = vec3f(0.008);
            it.roughness = 0.12;
            it.shines = screen(in.uv, walkers[who].tint.x);
        }
    } else {
        it.colour = mix(vec3f(0.68, 0.67, 0.65), walkers[who].shoes.rgb, step(0.9, walkers[who].shoes.w));
        let lace = striped(in.own.z * 68.0 + abs(in.own.x) * 9.0, 0.62, pixel * 68.0);
        it.colour = mix(walkers[who].shoes.rgb * 0.7, it.colour, lace);
        it.roughness = 0.85;
    }
    return it;
}

// Hair: every thread is a mirror that is bent around itself, so that its gloss lies
// across it (Kajiya and Kay), once off its surface and once, tinted, off its inside.
fn shaded_hair(in: CrowdVaryings, n: vec3f, view: vec3f, own: vec3f, lit: f32, open: f32) -> vec3f {
    // It hangs down on the whole.
    let flat = vec3f(0.0, -1.0, 0.0) + n * n.y;
    let along = flat / max(length(flat), 1e-3);
    // Even black hair is not black: light goes through it, and out again.
    let colour = own + 0.004;
    // Its picture is brighter where threads catch the light.
    let threads = clamp(dot(own, vec3f(0.33)) * 9.0, 0.0, 1.0);
    let to_sun = dot(along, frame.sun);
    let halfway = normalize(view + frame.sun);
    let wrapped = clamp((dot(n, frame.sun) + 0.35) / 1.35, 0.0, 1.0);
    let matt = sqrt(max(1.0 - to_sun * to_sun, 0.0)) * wrapped;
    let a = dot(normalize(along - n * 0.05), halfway);
    let b = dot(normalize(along + n * 0.12), halfway);
    let sharp = pow(max(1.0 - a * a, 0.0), 60.0) * 0.016;
    let soft = pow(max(1.0 - b * b, 0.0), 14.0) * 0.07;
    let gloss = (vec3f(sharp) + soft * (colour * 1.6 + 0.015)) * wrapped * (0.4 + threads);
    var seen = light.sun * lit * mix(0.35, 1.0, open) * (colour / PI * matt + gloss);
    // The sky lies on it as a broad, faint gloss.
    let around = around_people(n, view, open, false, distance(frame.eye, in.world)) / PI * mix(0.35, 1.0, open);
    let rim = pow(1.0 - clamp(dot(n, view), 0.0, 1.0), 3.0);
    seen += around * (colour * 1.15 + (0.016 + 0.06 * rim) * (0.3 + threads));
    return seen;
}

// Which way an eye looks, in the frame of the head: ahead, with the small jumps that eyes make
// all the time, and both of them at something that is not far away.
fn gaze(who: u32, side: f32) -> vec3f {
    let own = i32(walkers[who].first.y) * 131;
    let beat = frame.time * 1.1 + f32(own) * 0.37;
    let step = i32(floor(beat));
    let before = vec2f(hash(vec2i(step - 1, own)), hash(vec2i(step - 1, own + 7))) - 0.5;
    let now = vec2f(hash(vec2i(step, own)), hash(vec2i(step, own + 7))) - 0.5;
    let at = mix(before, now, smoothstep(0.0, 0.05, fract(beat)));
    return normalize(vec3f(0.10 * at.x - 0.022 * side, 0.055 * at.y - 0.012, 1.0));
}

// What a mirror shows in this direction: the sky or the ground, or indoors what light there is.
fn seen_in_mirror(ray: vec3f, world: vec3f, spread: f32) -> vec3f {
    if indoors > 0.0 {
        return surroundings(ray, 1.0) / PI;
    }
    let above = roughly_reflected_sky(normalize(vec3f(ray.x, max(ray.y, 0.02), ray.z)), world, spread);
    return mix(light.ground.rgb / PI, above, smoothstep(-0.06, 0.10, ray.y));
}

// An eye: a white ball that is a little soft, and in front a clear bulge, through which one
// sees the iris some way behind it.
fn shaded_eye(in: CrowdVaryings, smooth_side: vec3f, view: vec3f, lit: f32, open: f32) -> vec3f {
    // Metres from the middle of an eye of usual size, and how far a bulge goes to the side.
    const IRIS = 0.49;
    const BULGE = 0.39;
    let who = in.who.x;
    let is_left = in.uv.x < 0.5;
    let ball = select(walkers[who].lids[1], walkers[who].lids[0], is_left);
    let side = select(-1.0, 1.0, is_left);
    let way = normalize(in.own - ball.xyz);
    let ahead = gaze(who, side);
    let right = normalize(cross(vec3f(0.0, 1.0, 0.0), ahead));
    let up = cross(ahead, right);
    // From the frame of the head into the world, and back.
    let head = bones[walkers[who].first.x + HEAD_BONE].real;
    let back = vec4f(-head.xyz, head.w);
    let place = mat3x3f(walkers[who].place[0].xyz, walkers[who].place[1].xyz, walkers[who].place[2].xyz);
    let eye = turned(back, view * place);
    let sun = turned(back, frame.sun * place);
    let flat = vec2f(dot(way, right), dot(way, up)) / IRIS;
    let far = select(9.0, length(flat), dot(way, ahead) > 0.0);
    let bulge = 1.0 - smoothstep(0.86, 1.14, far);
    let clear = normalize(way - BULGE * bulge * ahead);
    let n = normalize(place * turned(head, clear));
    let white_side = normalize(mix(smooth_side, place * turned(head, way), 0.7));

    // The white, with fine veins towards the corners, and redder there.
    let aside = clamp(abs(way.x) * 1.25 - 0.18, 0.0, 1.0);
    let nose = clamp(-way.x * side * 1.7 - 0.55, 0.0, 1.0);
    let threads = 1.0 - abs(2.0 * patches(vec2f(way.y * 46.0 + 3.0 * way.x, way.x * 13.0 + 19.0 * side)) - 1.0);
    let finer = 1.0 - abs(2.0 * patches(vec2f(way.y * 97.0 - 9.0 * way.x, way.x * 31.0 + 7.0 * side)) - 1.0);
    let veins = (pow(threads, 9.0) * 0.5 + pow(finer, 9.0) * 0.35) * aside;
    var white = mix(vec3f(0.43, 0.375, 0.325), vec3f(0.37, 0.265, 0.225), 0.55 * aside);
    white = mix(white, vec3f(0.32, 0.10, 0.075), veins);
    white = mix(white, vec3f(0.37, 0.155, 0.13), nose);
    // The upper lid and its lashes throw a soft shadow, and take it along when they shut.
    let edge_of_lid = mix(0.36 - 0.34 * way.x * way.x, -0.25, clamp(walkers[who].face.x, 0.0, 1.0));
    let shadow = 1.0 - 0.62 * smoothstep(edge_of_lid - 0.36, edge_of_lid, way.y);
    // Light on it, which comes a little further around than on something hard.
    let toward_sun = dot(white_side, frame.sun);
    let glows = vec3f(0.24, 0.12, 0.09);
    let matt = clamp((vec3f(toward_sun) + glows) / ((1.0 + glows) * (1.0 + glows)), vec3f(0.0), vec3f(1.0));
    let sky = around_people(white_side, view, open, true, distance(frame.eye, in.world));
    var seen = white / PI * (light.sun * lit * matt + sky) * mix(0.35, 1.0, open) * shadow;

    if far < 1.25 {
        // Bent at the bulge, the ray meets the iris where it lies.
        let into = refract(-eye, clear, 0.75);
        let begin = way * (1.0 + 0.045 * bulge);
        let deep = max(dot(begin, ahead) - 0.835, 0.0) / max(-dot(into, ahead), 0.25);
        let hit = begin + into * deep;
        let spot = vec2f(dot(hit, right), dot(hit, up)) / IRIS;
        let r = length(spot);
        let ray = spot / max(r, 1e-4);
        let fibre = 0.55 * patches(ray * 13.0 + 1.5 * r + 31.0) + 0.45 * patches(ray * 33.0 + 2.5 * r);
        let ring = smoothstep(0.34, 0.50, r) * (1.0 - smoothstep(0.52, 0.80, r));
        var iris = mix(vec3f(0.013, 0.0058, 0.0032), vec3f(0.040, 0.0165, 0.0075), ring) * (0.45 + 1.1 * fibre);
        let blue = mix(vec3f(0.050, 0.074, 0.092), vec3f(0.150, 0.170, 0.168), ring) * (0.55 + 0.9 * fibre);
        iris = mix(iris, blue, walkers[in.who.x].tint.w);
        iris *= 1.0 - 0.80 * smoothstep(0.74, 1.0, r);
        // In the evening pupils are wider.
        let pupil = mix(0.44, 0.34, smoothstep(0.0, 0.4, frame.sun.y));
        iris *= smoothstep(pupil - 0.03, pupil + 0.05, r);
        // Light falls through the bulge onto the side across from where it comes from.
        let sunny = max(dot(ahead, sun), 0.0) * clamp(1.0 - 0.9 * dot(spot, vec2f(dot(sun, right), dot(sun, up))), 0.0, 2.0);
        let above = clamp(1.0 - 0.75 * spot.y, 0.2, 2.0);
        let shown = iris / PI * (light.sun * lit * sunny + sky * above) * mix(0.45, 1.0, open) * mix(1.0, shadow, 0.6);
        // The white goes over into it softly, through a darker ring.
        let edge = smoothstep(0.93, 1.09, far);
        seen = mix(shown, seen * mix(vec3f(0.55, 0.52, 0.52), vec3f(1.0), smoothstep(1.0, 1.22, far)), edge);
    }
    // It is wet all over: the sun is a sharp point in it, and one sees the sky.
    let toward_eye = max(dot(n, view), 0.03);
    let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
    seen += light.sun * lit * gleam(n, view, 0.13) * (0.024 + 0.976 * pow(1.0 - halfway, 5.0));
    let mirrored = reflect(-view, n);
    let share = 0.024 + 0.5 * pow(1.0 - toward_eye, 5.0);
    let around = seen_in_mirror(mirrored, in.world, 0.06);
    // The upper lid and its lashes hide what is high up there.
    let lashes = 1.0 - 0.8 * smoothstep(0.45, 0.85, turned(back, mirrored * place).y);
    seen += share * around * lashes * smoothstep(0.15, 0.6, open);
    return seen;
}

// Teeth, gums and the tongue: the further back and the less open the mouth, the darker.
fn shaded_mouth(in: CrowdVaryings, n: vec3f, view: vec3f, lit: f32) -> vec3f {
    let face = walkers[in.who.x].face;
    let aside = in.uv.x;
    let away = fract(min(in.uv.y, 0.999) * 2.0);
    var colour = vec3f(0.34, 0.105, 0.085);
    if in.who.y == TOOTH {
        colour = mix(vec3f(0.60, 0.545, 0.445), vec3f(0.50, 0.405, 0.28), smoothstep(0.25, 0.9, away));
    }
    // Between lips that are hardly parted it is dark: teeth are no light line there.
    let parted = clamp(face.y + 0.5 * max(face.w, 0.0), 0.0, 1.0);
    let reaches = mix(0.02 + 0.08 * smoothstep(0.02, 0.25, parted), 0.85, smoothstep(0.08, 0.95, parted)) * (1.0 - 0.82 * aside) * (1.0 - 0.35 * away);
    let toward_sun = clamp((dot(n, frame.sun) + 0.2) / 1.44, 0.0, 1.0);
    let sky = around_people(n, view, 0.8, true, distance(frame.eye, in.world));
    var seen = colour / PI * (light.sun * lit * toward_sun + sky) * reaches;
    let share = 0.035 + 0.3 * pow(1.0 - max(dot(n, view), 0.03), 5.0);
    seen += (light.sun * lit * gleam(n, view, 0.22) * 0.035 + share * surroundings(reflect(-view, n), 0.7) / PI) * reaches * reaches;
    return seen;
}

// A golden chain, and the frame of glasses.
fn shaded_thing(in: CrowdVaryings, n: vec3f, view: vec3f, lit: f32, open: f32) -> vec3f {
    let rim = pow(1.0 - max(dot(n, view), 0.03), 5.0);
    let mirrored = seen_in_mirror(reflect(-view, n), in.world, 0.12) * open;
    if in.who.y == GOLD {
        let gold = mix(vec3f(0.94, 0.58, 0.20), vec3f(1.0), rim);
        // It mirrors lamps, too, and whatever else lights up who wears it.
        let around = around_people(n, view, open, true, distance(frame.eye, in.world));
        let lamps = from_lamps(reflect(-view, n)) * open;
        return gold * (light.sun * lit * gleam(n, view, 0.23) + 0.85 * mirrored + (0.35 * around + 0.9 * lamps) / PI);
    }
    // Dark horn, with lighter streaks where light goes through.
    let streaks = smoothstep(0.45, 0.80, patches(vec2f(in.own.x + in.own.z, in.own.y * 0.6) * 150.0));
    var horn = mix(vec3f(0.015, 0.0065, 0.0038), vec3f(0.105, 0.036, 0.011), streaks);
    var share = 0.04 + 0.96 * rim;
    if max(in.uv.x, in.uv.y) < 0.002 {
        // The glass of sunglasses mirrors more than that, and one hardly sees through it.
        horn = vec3f(0.010, 0.0075, 0.0055);
        share = 0.09 + 0.91 * rim;
    }
    return horn / PI * (light.sun * lit * max(dot(n, frame.sun), 0.0) + surroundings(n, open))
        + share * (light.sun * lit * gleam(n, view, 0.20) + mirrored);
}

// How far a way goes through the ball around 0 whose radius is 1.
fn through_ball(begin: vec3f, way: vec3f) -> f32 {
    let a = dot(way, way);
    let b = dot(begin, way);
    let inside = b * b - a * (dot(begin, begin) - 1.0);
    let ends = max((vec2f(-1.0, 1.0) * sqrt(max(inside, 0.0)) - b) / a, vec2f(0.0));
    return ends.y - ends.x;
}

// Some direction in the world, seen from the head of somebody that hasn't moved.
fn seen_from_head(who: u32, way: vec3f) -> vec3f {
    let head = bones[walkers[who].first.x + HEAD_BONE].real;
    let place = mat3x3f(walkers[who].place[0].xyz, walkers[who].place[1].xyz, walkers[who].place[2].xyz);
    return turned(vec4f(-head.xyz, head.w), way * place);
}

// How much of the sun gets past the nose of a face, from 0 to 1. The shadow maps are too coarse
// for what lies right beside it.
fn past_nose(who: u32, own: vec3f) -> f32 {
    // About as large as any nose, whose tip lies in front of the middle.
    const SIZE = vec3f(0.0185, 0.0220, 0.0210);
    let begin = own - walkers[who].lids[2].xyz - vec3f(0.0, 0.002, -SIZE.z);
    return 1.0 - smoothstep(0.004, 0.011, through_ball(begin / SIZE, seen_from_head(who, frame.sun) / SIZE));
}

// How much of what is mirrored at the edge of a jaw gets past the neck below it. Without that
// the sky would draw a bright line around each chin.
fn past_neck(who: u32, own: vec3f, ray: vec3f) -> f32 {
    const SIZE = vec3f(0.064, 0.130, 0.066);
    let begin = own - vec3f(0.0, walkers[who].tuck.z + 0.03, walkers[who].tuck.w + 0.01);
    let way = seen_from_head(who, ray);
    // A nape that is seen down to the body mirrors as much as that does: it is not in its own way.
    let clear = walkers[who].lids[2].w * smoothstep(0.0, 0.5, dot(normalize(begin), way));
    return 1.0 - 0.9 * (1.0 - clear) * smoothstep(0.004, 0.035, through_ball(begin / SIZE, way / SIZE));
}

fn finished(in: CrowdVaryings, seen: vec3f, away: f32) -> vec4f {
    let loose = (in.who.y == TOP || in.who.y == BELOW || in.who.y == WOVEN) && walkers[in.who.x].air.w > 0.4;
    return vec4f(through_air(seen, shown_at(in.world), away) * light.exposure, select(BODY, LOOSE, loose));
}

fn walker_pixel(in: CrowdVaryings, front: bool) -> vec4f {
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    let smooth_side = normalize(select(-in.normal.xyz, in.normal.xyz, front));
    lamps_face = smooth_side;
    enter(in.world, smooth_side);
    let it = finish_of(in, smooth_side);
    // Inside clothes it is dark, though never black: light comes through cloth. Around a collar its
    // layers lie so close to each other that one comes through another here and there, and the shirts
    // of the story do so wherever they crumple. In the dark that would look like a hole.
    let woven = in.who.y == WOVEN;
    let beside_collar = smoothstep(-0.17, -0.09, in.own.y - walkers[in.who.x].tuck.z);
    let on_trunk = select(0.0, 1.0 - smoothstep(0.19, 0.23, abs(in.own.x)), woven);
    let layered = select(0.0, max(beside_collar, on_trunk), (woven || in.who.y == TOP) && !front);
    let least = max(select(0.0, 0.22, woven), 0.55 * layered);
    let open = max(clamp(in.normal.w, 0.0, 1.0) * it.open * select(0.25, 1.0, front), least);
    // Skin is lit a little beyond where it turns away from the sun. The shadow maps are too coarse
    // to tell there what lies in its own shadow, and would leave stripes.
    let turned_away = 1.0 - smoothstep(-0.2, 0.45, dot(smooth_side, frame.sun));
    var lit = sun_reaches(in.world + smooth_side * (0.004 + 0.035 * turned_away), smooth_side);
    if in.who.y == FINE && lit > 0.0 {
        lit *= past_nose(in.who.x, in.own);
    }
    if in.who.y == EYE {
        return finished(in, shaded_eye(in, smooth_side, view, lit, open), away);
    }
    if in.who.y == TOOTH || in.who.y == GUM {
        return finished(in, shaded_mouth(in, smooth_side, view, lit), away);
    }
    if in.who.y == GOLD || in.who.y == HORN {
        return finished(in, shaded_thing(in, smooth_side, view, lit, open), away);
    }
    if in.who.y == LASH {
        let around = light.sun * lit * 0.3 + surroundings(smooth_side, open);
        return finished(in, vec3f(0.011, 0.0085, 0.0075) / PI * around, away);
    }
    var threads = vec3f(0.0);
    if it.hair > 0.0 {
        // The finer pictures say how each strand of it lies.
        let lies = select(smooth_side, normalize(mix(smooth_side, it.normal, 0.7)), in.who.y == FINE);
        threads = shaded_hair(in, lies, view, it.colour, lit, open);
        if it.hair >= 0.98 {
            return finished(in, threads, away);
        }
    }
    let n = it.normal;
    let toward_sun = dot(n, frame.sun);
    let toward_eye = max(dot(n, view), 0.03);
    // Light that enters skin comes out again some millimetres on, most of all the red:
    // the edge of a shadow is warm, and lies a little further round.
    var toward = vec3f(toward_sun);
    let fine = is_fine(in.who.x, in.who.y);
    if fine {
        // For the same reason pores and wrinkles are softer in red light than in blue.
        toward = mix(toward, vec3f(dot(smooth_side, frame.sun)), vec3f(0.62, 0.30, 0.12) * (1.0 - it.hair));
    }
    let matt = clamp((toward + it.glows) / ((1.0 + it.glows) * (1.0 + it.glows)), vec3f(0.0), vec3f(1.0));
    let through = pow(vec3f(lit), vec3f(1.0) / (1.0 + 1.6 * it.glows));
    let shade = mix(0.45, 1.0, open);
    let is_skin = in.who.y <= SKIN || in.who.y == FINE || in.who.y == HAND;
    let around = around_people(n, view, open, is_skin, away) * shade;
    var seen = it.colour / PI * (light.sun * through * matt + around);
    let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
    // Two layers of gloss: grease on top of the skin, and the skin itself.
    var gloss = gleam(n, view, it.roughness);
    if fine {
        gloss = 0.75 * gloss + 0.25 * gleam(n, view, it.roughness - 0.14);
    } else if in.who.y <= SKIN {
        gloss = 0.72 * gloss + 0.28 * gleam(n, view, 0.33);
    }
    seen += light.sun * lit * gloss * (it.least + (1.0 - it.least) * pow(1.0 - halfway, 5.0));
    let ray = reflect(-view, n);
    // The sides of pores, wrinkles and folds that turn away from the eye are no edge of the body.
    let edge = select(toward_eye, max(toward_eye, 0.75 * dot(smooth_side, view)), in.who.y == FINE || in.who.y >= WOVEN);
    // What a wrinkle mirrors at its edge is the cheek beside it rather than the sky.
    let most = max(1.0 - it.roughness - it.least, 0.0) * select(1.0, 0.45, in.who.y == FINE);
    let share = it.least + most * pow(1.0 - edge, 5.0);
    var mirrored = share * mix(1.0, 0.5, it.roughness) * surroundings(ray, open) / PI * shade * open;
    if in.who.y == FINE {
        mirrored *= past_neck(in.who.x, in.own, ray);
    }
    seen += mirrored;
    if in.who.y == PHONE {
        let dusk = dusk_now();
        let white = own_light() / (0.6 * PI);
        seen += it.shines * white * mix(0.8, 2.6, dusk);
    }
    // Fluff catches light at the rim of cloth.
    let rim = pow(1.0 - toward_eye, 3.0) * it.fluff;
    seen += rim * (0.3 + it.colour) / PI * (light.sun * lit * clamp(toward_sun + 0.15, 0.0, 1.0) + around);
    return finished(in, mix(seen, threads, it.hair), away);
}

@fragment
fn shade_walker(in: CrowdVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return walker_pixel(in, front);
}

// The same in the mirrors of the club.
@fragment
fn shade_walker_mirrored(in: CrowdVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    if !in_a_mirror(in.world) {
        discard;
    }
    return walker_pixel(in, front) * MIRRORED;
}
