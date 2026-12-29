// People: a skin that hangs on bones, with eyes, clothes, shoes and hair. Matches
// people.rs, and people.rs in studio-assets.

struct Person {
    // From their own frame into the world.
    place: mat4x4f,
    // Where their bones begin in the list, and how many corners go along with the face now. Then
    // how many pixels a metre fills that is one metre away, and what has happened to their skin.
    // The highest byte of that says whether they wear a helmet.
    first: vec4u,
    // How much the face does of each thing that it can do, see SHAPES in studio-assets.
    face: array<vec4f, 2>,
    // Where the eyes look: so many radians to the left, and up. Then how far they are shut,
    // and how far the mouth is open.
    eyes: vec4f,
    // Which way the air goes that comes at them, and how many metres a second: the wind less
    // their own way.
    air: vec4f,
    // How far the hem of what they wear above the waist lags behind the body, and those of the
    // left and the right leg of their trousers, in metres.
    lags: array<vec4f, 3>,
}

// How a bone has moved since the person was at rest, as a dual quaternion.
struct Bone {
    real: vec4f,
    dual: vec4f,
}

@group(3) @binding(0) var<storage, read> people: array<Person>;
@group(3) @binding(1) var<storage, read> bones: array<Bone>;
@group(3) @binding(2) var skin_colours: texture_2d<f32>;
@group(3) @binding(3) var skin_sampler: sampler;
// How the first corners go along with the face. Matches `Carried` in studio-assets: for each
// thing that it can do how far it takes them, how much more open to the light they get, and
// half of how much their normals change.
@group(3) @binding(4) var<storage, read> faces: array<array<u32, 24>>;
// Random numbers from 0 to 1: in each place that of a cell, and those of the cells to its right,
// below it, and below that one. To look them up takes far less time than to work them out.
@group(3) @binding(5) var chances: texture_2d<f32>;

const SKIN = 0u;
const EYE = 1u;
const LASH = 2u;
const JERSEY = 3u;
const TWILL = 4u;
const LEATHER = 5u;
const RUBBER = 6u;
const MESH = 7u;
const LACES = 8u;
const SEAM = 9u;
const CURLS = 10u;
const FADE = 11u;
const BROWS = 12u;
const BEARD = 13u;
const HAIR = 14u;
const TEETH = 15u;
const MOUTH = 16u;

const TAU = 6.2831853;

// Millimetres, and metres, that the first number of `uv` counts for hair and cloth.
const THICKEST = 16.0;
// How many single hairs one can tell apart across a ribbon of them.
const LANES = 9.0;
const FROM_HEM = 0.5;
// Metres that the largest number in `faces` counts for.
const FURTHEST = 0.05;
// The room for a head in his helmet, in the frame of whoever wears it: its middle, and how far away
// its lining is. Matches ride/helmet.rs, where his is 1.15 times as large as the others.
const HAT = vec3f(0.0, 1.640, 0.018);
const HAT_ROOM = vec3f(0.1162, 0.1357, 0.138);
// Where the skin and the cloth lie that span from his trunk to his arms, in metres and at rest: from which
// height to which they begin, where they end higher up, and where they end at the inside of his arms.
const SPANS = vec4f(1.18, 1.24, 1.28, 1.38);
const SPANS_ASIDE = vec2f(0.20, 0.24);

struct PersonCorner {
    @location(0) position: vec3f,
    // Which way the surface faces or the hair goes, and how open the place is.
    @location(1) normal: vec4f,
    @location(2) uv: vec2f,
    @location(3) bones: vec4u,
    @location(4) weights: vec4f,
    // What it is made of, and then for a hair its side and two numbers of its own, for an eye
    // how far away the lids are, for the skin how wet and how thin it is, and for cloth in two
    // numbers which way is out, and how loosely it hangs.
    @location(5) look: vec4u,
}

struct PersonVaryings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec4f,
    // Where it is at rest, for patterns that stay on the cloth and the skin. In the mouth where
    // the face has taken it.
    @location(2) own: vec3f,
    @location(3) uv: vec2f,
    // From -1 to 1 across a hair, and how much of what is behind it it hides, or else the next two
    // numbers of `look`.
    @location(4) more: vec2f,
    @location(5) @interpolate(flat) look: vec4u,
    @location(6) @interpolate(flat) eyes: vec4f,
    // Which way is left and up for the head, only for the eyes and the inside of the mouth.
    @location(7) @interpolate(flat) left: vec3f,
    @location(8) @interpolate(flat) up: vec3f,
    // How wet with sweat, how bruised, and how muddy they are.
    @location(9) @interpolate(flat) worn: vec3f,
    // Which way the surface faces at rest.
    @location(10) faces: vec3f,
    // Whether the hair is dyed, and whether this is cloth that flutters.
    @location(11) @interpolate(flat) marks: u32,
}

const DYED = 0x02000000u;
const FLUTTERS = 1u;

struct Posed {
    place: vec3f,
    normal: vec3f,
    // How it has turned in the person's own frame.
    turn: vec4f,
}

fn turned(q: vec4f, v: vec3f) -> vec3f {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// A corner after the face has moved it, with a new normal, and as open to the light as it is then.
fn faced(corner: PersonCorner, number: u32, who: u32) -> PersonCorner {
    var it = corner;
    if (people[who].first.w & 0x01000000u) != 0u && is_hair(corner.look.x) {
        // Hair that finds no room in a helmet lies flat below its lining.
        let own = (it.position - HAT) / HAT_ROOM;
        it.position = HAT + HAT_ROOM * own * min(0.97 / length(own), 1.0);
    }
    if number >= people[who].first.y {
        return it;
    }
    for (var shape = 0u; shape < 8u; shape++) {
        let much = people[who].face[shape >> 2u][shape & 3u];
        if much == 0.0 {
            continue;
        }
        let first = unpack2x16snorm(faces[number][3u * shape]);
        let second = unpack2x16snorm(faces[number][3u * shape + 1u]);
        let bend = unpack4x8snorm(faces[number][3u * shape + 2u]);
        it.position += much * FURTHEST * vec3f(first, second.x);
        it.normal += much * vec4f(2.0 * bend.xyz, second.y);
    }
    return it;
}

// How far a dual quaternion of length one moves things after it has turned them.
fn shifted(real: vec4f, dual: vec4f) -> vec3f {
    return 2.0 * (real.w * dual.xyz - dual.w * real.xyz + cross(real.xyz, dual.xyz));
}

// Where the bones have taken a corner, in the world. Mixing dual quaternions keeps
// elbows and shoulders full where mixing matrices would pinch them.
fn posed(corner: PersonCorner, person: Person) -> Posed {
    let lead = bones[person.first.x + corner.bones.x];
    var real = lead.real * corner.weights.x;
    var dual = lead.dual * corner.weights.x;
    for (var i = 1; i < 4; i++) {
        let weight = corner.weights[i];
        if weight > 0.0 {
            let bone = bones[person.first.x + corner.bones[i]];
            let same = select(-weight, weight, dot(bone.real, lead.real) >= 0.0);
            real += bone.real * same;
            dual += bone.dual * same;
        }
    }
    let scale = 1.0 / length(real);
    real *= scale;
    dual *= scale;
    var own = turned(real, corner.position) + shifted(real, dual);
    // Below his arms they would swell like a sail as soon as an arm goes up. There the places are mixed and
    // not the turns, and so they run straight from the trunk to the arm.
    let high = corner.position.y;
    let spans = (smoothstep(SPANS.x, SPANS.y, high) - smoothstep(SPANS.z, SPANS.w, high))
        * (1.0 - smoothstep(SPANS_ASIDE.x, SPANS_ASIDE.y, abs(corner.position.x)));
    if spans > 0.0 && corner.weights.y > 0.0 {
        var straight = vec3f(0.0);
        for (var i = 0; i < 4; i++) {
            let bone = bones[person.first.x + corner.bones[i]];
            straight += corner.weights[i] * (turned(bone.real, corner.position) + shifted(bone.real, bone.dual));
        }
        own = mix(own, straight / dot(corner.weights, vec4f(1.0)), spans);
    }
    let place = person.place * vec4f(own, 1.0);
    let normal = person.place * vec4f(turned(real, corner.normal.xyz), 0.0);
    return Posed(place.xyz, normal.xyz, real);
}

// How loosely cloth hangs at a corner, from 0 where it cannot move. Nothing else has such a number.
fn looseness(corner: PersonCorner) -> f32 {
    return select(0.0, f32(corner.look.w) / 255.0, corner.look.x == SKIN || corner.look.x == JERSEY || corner.look.x == TWILL);
}

// Which way is away from the body there. Takes apart what drape.rs has packed.
fn outward(corner: PersonCorner) -> vec3f {
    let p = vec2f(corner.look.yz) / 127.5 - 1.0;
    let z = 1.0 - abs(p.x) - abs(p.y);
    return normalize(vec3f(p - max(-z, 0.0) * select(vec2f(1.0), vec2f(-1.0), p < vec2f(0.0)), z));
}

// What the air and their own motion make of loose cloth: see drape.wgsl. It never comes more than a
// millimetre or two closer to them than it hangs at rest, so nothing shows through: his vest has hardly
// more room above the waistband.
fn draped(corner: PersonCorner, it: Posed, person: Person) -> Posed {
    let loose = looseness(corner);
    if loose == 0.0 {
        return it;
    }
    let away = outward(corner);
    let out = normalize((person.place * vec4f(turned(it.turn, away), 0.0)).xyz);
    let own = corner.position;
    let lag = person.lags[select(0u, select(2u, 1u, own.x > 0.0), own.y < 0.88)].xyz;
    let blown = in_the_air(own, out, person.air, lag, bitcast<f32>(person.first.z) / distance(frame.eye, it.place), 0.0);
    let by = loose * blown.by;
    let slope = (person.place * vec4f(turned(it.turn, loose * blown.slope), 0.0)).xyz;
    let off = dot(by, out);
    let kept = clamp(off, -0.0015 * loose, room_outside(own, away));
    return Posed(it.place + by + out * (kept - off), leaned(it.normal, out, slope), it.turn);
}

// The ends of curls go along with the air, unless a helmet holds them.
fn blown(corner: PersonCorner, it: Posed, person: Person) -> vec3f {
    if corner.look.x != CURLS || (person.first.w & 0x01000000u) != 0u {
        return it.place;
    }
    let fast = person.air.w;
    let trembles = 0.0012 * min(fast / 3.0, 2.5) * sin(13.0 * frame.time + 0.0246 * f32(corner.look.z));
    return it.place + corner.uv.y * corner.uv.y * (person.air.xyz * (0.0012 * min(fast, 10.0) + trembles) + 0.2 * person.lags[0].xyz);
}

fn is_hair(stuff: u32) -> bool {
    return stuff == CURLS || stuff == FADE || stuff == HAIR;
}

// Whether something is drawn hair by hair. Hair that is modelled as a whole is not.
fn is_strand(stuff: u32) -> bool {
    return stuff >= CURLS && stuff < HAIR;
}

// Half of how wide a hair is drawn, and how much it hides of what is behind it. One that is narrower
// than `least` on each side would flicker. It is as wide as that and lets the more through.
fn width_of(corner: PersonCorner, least: f32) -> vec2f {
    // Every hair ends in a point.
    let thin = 1.0 - smoothstep(0.72, 1.0, corner.uv.y);
    let own = corner.uv.x * THICKEST * 0.001 * (0.25 + 0.75 * thin);
    let drawn = max(own, least);
    return vec2f(drawn, own / drawn);
}

// Hairs are ribbons that show their flat side to whoever looks along `toward`.
fn spread(it: Posed, corner: PersonCorner, toward: vec3f, radius: f32) -> vec3f {
    let aside = cross(it.normal, toward);
    let side = f32(corner.look.y) / 127.5 - 1.0;
    return it.place + aside * (side * radius / max(length(aside), 1e-4));
}

@vertex
fn walk(at_rest: PersonCorner, @builtin(vertex_index) number: u32, @builtin(instance_index) instance: u32) -> PersonVaryings {
    let person = people[instance >> 3u];
    let corner = faced(at_rest, number, instance >> 3u);
    var it = draped(corner, posed(corner, person), person);
    var out: PersonVaryings;
    let is_cloth = looseness(corner) > 0.0;
    // Cloth is neither wet nor thin.
    out.more = select(vec2f(corner.look.yz) / 255.0, vec2f(0.0), is_cloth);
    it.place = blown(corner, it, person);
    var world = it.place;
    if is_strand(corner.look.x) {
        let toward = frame.eye - it.place;
        let width = width_of(corner, 0.6 * length(toward) / bitcast<f32>(person.first.z));
        world = spread(it, corner, normalize(toward), width.x);
        out.more = vec2f(f32(corner.look.y) / 127.5 - 1.0, width.y);
    }
    out.position = frame.view_projection * vec4f(world, 1.0);
    out.world = world;
    out.normal = vec4f(it.normal, corner.normal.w);
    let in_mouth = corner.look.x >= TEETH;
    out.own = select(at_rest.position, corner.position, in_mouth);
    out.faces = at_rest.normal.xyz;
    out.uv = corner.uv;
    out.look = corner.look;
    out.eyes = person.eyes;
    out.worn = unpack4x8unorm(person.first.w).xyz;
    out.marks = select(person.first.w & DYED, FLUTTERS, is_cloth && person.air.w > 0.4);
    if corner.look.x == EYE || in_mouth {
        out.left = normalize((person.place * vec4f(turned(it.turn, vec3f(1.0, 0.0, 0.0)), 0.0)).xyz);
        out.up = normalize((person.place * vec4f(turned(it.turn, vec3f(0.0, 1.0, 0.0)), 0.0)).xyz);
    }
    return out;
}

@vertex
fn walk_shadow(
    at_rest: PersonCorner,
    @builtin(vertex_index) number: u32,
    @builtin(instance_index) instance: u32,
) -> @builtin(position) vec4f {
    let person = people[instance >> 3u];
    let corner = faced(at_rest, number, instance >> 3u);
    var it = draped(corner, posed(corner, person), person);
    it.place = blown(corner, it, person);
    let cascade = &frame.cascades[instance & 7u];
    var world = it.place;
    if is_strand(corner.look.x) {
        // In a shadow map a hair is there or it isn't. Of those that are too narrow for it only so
        // many are.
        let width = width_of(corner, 0.6 * (*cascade).texel);
        let number = (256.0 * f32(corner.look.z) + f32(corner.look.w)) / 65536.0;
        world = spread(it, corner, frame.sun, width.x * clamp(10.0 * (1.05 * width.y - number), 0.0, 1.0));
    }
    return (*cascade).matrix * vec4f(world, 1.0);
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

fn mirrors(least: f32, facing: f32) -> f32 {
    return least + (1.0 - least) * pow(1.0 - clamp(facing, 0.0, 1.0), 5.0);
}

// The same for the sky all around, of which rough things mirror little even at the rim: there
// one bump hides the next.
fn mirrors_around(least: f32, facing: f32, roughness: f32) -> f32 {
    return least + max(1.0 - roughness - least, 0.0) * pow(1.0 - clamp(facing, 0.4 * roughness, 1.0), 5.0);
}

// What `patches_and_slope` in noise.wgsl says, but out of a table, so that it begins anew after 256 cells.
fn spots_and_slope(p: vec2f) -> vec3f {
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let du = 6.0 * f * (1.0 - f);
    let four = textureLoad(chances, vec2i(floor(p)) & vec2i(255), 0);
    let grows = four.yz - four.x;
    let twist = four.x - four.y - four.z + four.w;
    return vec3f(four.x + dot(grows, u) + twist * u.x * u.y, du * (grows + twist * u.yx));
}

fn spots(p: vec2f) -> f32 {
    return spots_and_slope(p).x;
}

// Four random numbers that belong to a cell alone.
fn chances_of(cell: vec2i) -> vec4f {
    return textureLoad(chances, (2 * cell) & vec2i(255), 0);
}

// How much of a surface one sees from each of the three sides. One from which it is hardly seen
// counts nothing, and saves its work.
fn sides(n: vec3f) -> vec3f {
    let w = max(n * n - 0.06, vec3f(0.0));
    return w / (w.x + w.y + w.z);
}

// The slope of a random relief at a place on the body, seen from all three sides, and how high it is
// there, from 0 to 1. `finest` says how many bumps there are to a metre.
fn grain(own: vec3f, n: vec3f, finest: f32) -> vec4f {
    let p = own * finest;
    let w = sides(n);
    var x = vec3f(0.0);
    var y = vec3f(0.0);
    var z = vec3f(0.0);
    if w.x > 0.0 {
        x = spots_and_slope(p.yz + 11.0) * w.x;
    }
    if w.y > 0.0 {
        y = spots_and_slope(p.zx + 37.0) * w.y;
    }
    if w.z > 0.0 {
        z = spots_and_slope(p.xy + 73.0) * w.z;
    }
    let slope = vec3f(y.z + z.y, x.y + z.z, x.z + y.y);
    return vec4f(slope - n * dot(slope, n), x.x + y.x + z.x);
}

// Which way a surface faces at rest, and how far it goes on there and in the world from one pixel to
// the next.
struct Lie {
    faces: vec3f,
    own_aside: vec3f,
    own_below: vec3f,
    aside: vec3f,
    below: vec3f,
}

// A direction along the surface at rest, as the body holds it now.
fn held(way: vec3f, lie: Lie) -> vec3f {
    let a = dot(lie.own_aside, lie.own_aside);
    let b = dot(lie.own_below, lie.own_below);
    let both = dot(lie.own_aside, lie.own_below);
    let across = dot(way, lie.own_aside);
    let down = dot(way, lie.own_below);
    return ((across * b - down * both) * lie.aside + (down * a - across * both) * lie.below) / max(a * b - both * both, 1e-20);
}

fn shown_at(world: vec3f) -> vec2f {
    let clip = frame.view_projection * vec4f(world, 1.0);
    return clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
}

// How much of the sun reaches a hair, as `sun_reaches` says it. Short hairs are so many and so thin
// that one look at the shadows is enough for each of them, where a long one takes nine.
fn sun_on_hair(world: vec3f, normal: vec3f, short_hair: bool) -> f32 {
    if indoors > 0.5 && max(sky_around[2], max(open_sky(turned_into_club(normal)), sky_around[5])) < 0.012 {
        return 0.0;
    }
    let map = map_of(world);
    var lit = map_on_hair(map.index, world, normal, short_hair);
    if map.next > 0.0 {
        lit = mix(lit, map_on_hair(map.index + 1u, world, normal, short_hair), map.next);
    }
    return lit * cloud_shadow(world);
}

fn map_on_hair(index: u32, world: vec3f, normal: vec3f, short_hair: bool) -> f32 {
    let cascade = frame.cascades[index];
    let grazing = 1.0 - clamp(dot(normal, frame.sun), 0.0, 1.0);
    let at = (cascade.matrix * vec4f(world + normal * cascade.texel * (0.8 + 2.2 * grazing), 1.0)).xyz;
    let uv = at.xy * vec2f(0.5, -0.5) + 0.5;
    let texel = select(1.25, 0.90, sky_engine() && index < 3u) / vec2f(textureDimensions(shadow_maps));
    let reach = select(1, 0, short_hair);
    var lit = 0.0;
    var all = 0.0;
    for (var y = -reach; y <= reach; y++) {
        for (var x = -reach; x <= reach; x++) {
            let weight = f32((2 - abs(x)) * (2 - abs(y)));
            lit += weight * textureSampleCompareLevel(shadow_maps, shadow_sampler, uv + vec2f(f32(x), f32(y)) * texel, index, at.z);
            all += weight;
        }
    }
    return lit / all;
}

// Hair: every thread is a mirror that is bent around itself, so that its gloss lies
// across it (Kajiya and Kay), once off its surface and once, tinted, off its inside. The last
// number is how much of a ribbon is hair at a place.
fn shaded_hair(in: PersonVaryings, view: vec3f) -> vec4f {
    let along = normalize(in.normal.xyz);
    let aside = normalize(cross(along, view));
    let across = clamp(in.more.x, -1.0, 1.0);
    let front = normalize(cross(aside, along));
    let open = clamp(in.normal.w, 0.0, 1.0);
    let seed = vec2f(f32(in.look.z), f32(in.look.w)) / 255.0;
    // A ribbon is a bundle of finer hairs, which part a little along the way.
    let threads = spots(vec2f(across * 3.6 + seed.x * 40.0, in.uv.y * 5.0 + seed.y * 90.0));
    let short_hair = in.look.x != CURLS;
    // Each of those lies a little differently, as long as a pixel can tell them apart.
    let told = 1.0 - smoothstep(0.3, 0.7, LANES * fwidth(in.more.x));
    let fibre = mix(0.5, spots(vec2f(across * LANES + seed.y * 70.0, in.uv.y * 1.5 + seed.x * 30.0)), told);
    let lean = clamp(0.6 * across + 0.7 * (fibre - 0.5), -0.95, 0.95);
    let n = normalize(aside * lean + front * sqrt(1.0 - lean * lean));
    // No two locks have quite the same colour, and what lies on top is lighter than what is below.
    let pale = (0.2 + 0.8 * threads) * (0.25 + 0.75 * seed.y) + 0.35 * (fibre - 0.5);
    var colour = mix(vec3f(0.0044, 0.0040, 0.0040), vec3f(0.0144, 0.0123, 0.0116), clamp(pale, 0.0, 1.0))
        * mix(0.6, 1.2, smoothstep(0.2, 0.9, open));
    if short_hair {
        colour = vec3f(0.0085, 0.0075, 0.0068) * mix(0.8, 1.25, seed.y);
    }
    if in.marks == DYED && is_hair(in.look.x) { colour *= vec3f(9.4, 5.1, 2.5); }
    let lit = sun_on_hair(in.world, n, short_hair) * mix(0.3, 1.0, open);
    let to_sun = dot(along, frame.sun);
    let halfway = normalize(view + frame.sun);
    let wrapped = clamp((dot(n, frame.sun) + 0.35) / 1.35, 0.0, 1.0);
    let matt = sqrt(max(1.0 - to_sun * to_sun, 0.0)) * wrapped;
    // Every hair has its gloss at a place of its own along it.
    let shifted = normalize(along + front * (0.10 * (threads - 0.5) - 0.05 + 0.14 * (fibre - 0.5)));
    let deeper = normalize(along + front * (0.16 * (threads - 0.5) + 0.12 + 0.22 * (fibre - 0.5)));
    let a = dot(shifted, halfway);
    let b = dot(deeper, halfway);
    // Wet hair sticks together, and is darker and smoother.
    let wet = in.worn.x;
    colour *= 1.0 - 0.35 * wet;
    let glints = 0.45 + 1.1 * fibre;
    let sharp = pow(max(1.0 - a * a, 0.0), 60.0) * select(0.030, 0.014, short_hair) * (1.0 + 1.6 * wet) * glints;
    let soft = pow(max(1.0 - b * b, 0.0), 14.0) * select(0.028, 0.010, short_hair) * glints;
    var gloss = (vec3f(sharp) + soft * vec3f(0.30, 0.28, 0.26)) * wrapped;
    if short_hair && in.worn.z > 0.0 {
        // Earth sticks between short hairs as it does on the skin below them.
        let outward = normalize(vec3f(in.own.x, 0.2 * (in.own.y - 1.62), in.own.z));
        let earth = muddy(in.own, outward, in.worn.z, 1.0);
        let covers = 0.8 * earth.film;
        colour = mix(colour, soil(in.own, outward, 0.7), covers);
        gloss *= 1.0 - covers;
    }
    var seen = light.sun * lit * (colour / PI * matt + gloss);
    // The sky lies on it as a sheen along each hair, less so further inside: in the shade that is
    // all that tells one black hair from the next.
    let around = around_people(n, view, open, false, distance(frame.eye, in.world)) / PI * open;
    let above = dot(shifted, normalize(view + vec3f(0.0, 1.0, 0.0)));
    let sheen = pow(max(1.0 - above * above, 0.0), 8.0) * select(1.0, 0.3, short_hair);
    seen += around * (colour + (0.008 + 0.040 * sheen * glints) * (0.4 + threads));
    // Towards its edges a ribbon is single hairs, with air between them.
    let frays = smoothstep(0.45, 1.0, abs(across)) * told * select(1.0, 0.0, short_hair);
    return vec4f(seen, 1.0 - frays * (1.0 - smoothstep(0.35, 0.6, fibre)));
}

// Between his eyes at rest, and how far to each side they are.
const EYES = vec3f(-0.0014, 1.6387, 0.0952);
const EYES_APART = 0.0324;

// How much a place on the skin belongs to an upper lid that is down: the skin that lay in the fold
// above it is stretched then.
fn on_shut_lid(in: PersonVaryings) -> f32 {
    let own = in.own - EYES;
    let far = length(vec3f(abs(own.x) - EYES_APART, own.yz));
    return clamp(in.eyes.z, 0.0, 1.0) * (1.0 - smoothstep(0.0165, 0.0215, far)) * smoothstep(0.0005, 0.0025, own.y);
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
    hidden: f32,
    // How much of its gloss is a second, smoother layer on top, and which way that faces. Then how
    // much of it is covered by water, which faces the same way.
    grease: f32,
    slick: vec3f,
    water: f32,
    // How rough that layer on top is.
    smear: f32,
}

// Where the lips meet, and half of how far they are apart from side to side and, wide open, from
// top to bottom.
const LIPS = vec3f(-0.0014, 1.5726, 0.128);
const APART = vec2f(0.026, 0.011);

// How much a place on his skin at rest belongs to his lips, from 0 to 1: they are widest in the
// middle, the upper one with a dip there, and end in the corners of the mouth.
fn on_lips(own: vec3f) -> f32 {
    let up = own.y - LIPS.y;
    if abs(own.x) > APART.x + 0.0005 || abs(up) > 0.014 || own.z < 0.09 {
        return 0.0;
    }
    let across = own.x / (APART.x + 0.0005);
    let wide = 1.0 - across * across;
    let round = sqrt(wide) * sqrt(sqrt(wide));
    let high = select(0.0105, 0.0092 * (1.0 - 0.10 * exp(-own.x * own.x / 2.0e-5)), up > 0.0) * round;
    return (1.0 - smoothstep(high - 0.0020, high + 0.0012, abs(up))) * smoothstep(0.0, 0.08, wide);
}

// Where hair grows in his face, from 0 to 1: in his brows, and from below his nose down to his neck.
fn grown(own: vec3f) -> f32 {
    let above = own.y - EYES.y;
    let brows = min(333.0 * (above - 0.0085), 200.0 * (0.034 - above));
    let beard = min(333.0 * (LIPS.y + 0.0246 - own.y), 50.0 * (own.y - 1.455));
    return clamp(min(max(brows, beard), 25.0 * own.z + 0.5), 0.0, 1.0);
}

// How many of them there are to a metre across short hairs, and along them.
const BRISTLES = vec2f(4100.0, 470.0);

// One short hair for each cell of a sheet, which lies along the second number of a place on it: how
// much of a pixel that is `wide` it covers there, and a number of its own from 0 to 1. It begins
// somewhere in its cell, leans to one side, and ends in a point. `thick` is half of how wide it is.
fn bristle(at: vec2f, wide: f32, thick: f32) -> vec2f {
    let row = floor(at.x);
    let along = at.y + chances_of(vec2i(i32(row), 7)).x;
    let own = chances_of(vec2i(i32(row), i32(floor(along))));
    let share = fract(along);
    let middle = 0.3 + 0.4 * own.x + 0.35 * (own.y - 0.5) * share;
    let half = thick * (1.0 - 0.75 * share * share);
    let pixel = max(wide, 0.06);
    return vec2f(clamp((half - abs(fract(at.x) - middle)) / pixel + 0.5, 0.0, 1.0) * min(2.0 * half / pixel, 1.0), own.z);
}

// The short hairs of his face, seen from the side that a place faces most: how much of a pixel one of
// them covers, and its number. Those of his brows lie across and rise towards the temples, all
// others go down and away from the middle.
fn bristles(own: vec3f, n: vec3f, pixel: f32) -> vec2f {
    let brow = own.y > EYES.y;
    let out = abs(own.x);
    let side = abs(n);
    var lies = select(vec2f(out + 0.4 * own.y, -own.y), vec2f(own.y - 0.3 * out, out), brow) + vec2f(0.012 * step(0.0, own.x), 0.0);
    if side.z < max(side.x, side.y) {
        lies = select(vec2f(own.x, -own.z), select(vec2f(own.z, -own.y), vec2f(own.y, -own.z), brow), side.x >= side.y);
    }
    return bristle(lies * BRISTLES, pixel * BRISTLES.x, 0.36);
}

// How much skin shows between short hairs that lie downwards and back to the ears. Beyond the edge of
// the hair hairline.py has painted the same on the skin.
fn between_hairs(own: vec3f, thin: f32) -> f32 {
    let lying = vec2f(0.407 * own.y - 0.914 * own.z, 0.256 * own.y + 0.114 * own.z);
    let streaks = 0.6 * spots(lying / 0.0011) + 0.4 * spots(lying / 0.0035);
    return smoothstep(0.0, 1.0, thin - 0.5 * (streaks - 0.5));
}

fn finish_of(in: PersonVaryings, smooth_side: vec3f, away: f32) -> Finish {
    var it = Finish(vec3f(0.5), smooth_side, 0.6, 0.04, 0.0, vec3f(0.0), 1.0, 0.0, smooth_side, 0.0, 0.36);
    let lie = Lie(normalize(in.faces), dpdx(in.own), dpdy(in.own), dpdx(in.world), dpdy(in.world));
    let pixel = max(length(lie.own_aside), length(lie.own_below));
    // What is finer than a pixel evens out.
    let close = 1.0 - smoothstep(0.0004, 0.0013, pixel);
    let near = 1.0 - smoothstep(0.004, 0.012, pixel);
    let stuff = in.look.x;
    if stuff == SKIN {
        let lid = on_shut_lid(in);
        // Frames that are put together show finer things than one of them.
        let picture = textureSampleBias(skin_colours, skin_sampler, in.uv, 3.0 * lid - 0.7);
        // What lies tight on the skin is in the same picture. Alpha says what is bare.
        let bare = smoothstep(0.3, 0.7, picture.a);
        // The skin of a lid is so thin that the blood below it shows.
        it.colour = picture.rgb * mix(vec3f(1.0), vec3f(0.90, 0.80, 0.78), lid);
        // Below that it says how much cloth shines, as leather, nylon and zips do.
        let gloss = clamp(4.0 * picture.a, 0.0, 1.0) * (1.0 - bare);
        it.roughness = mix(mix(0.88, 0.36, gloss), 0.56, bare);
        it.least = mix(mix(0.03, 0.055, gloss), 0.026, bare);
        it.fluff = 0.020 * (1.0 - bare) * (1.0 - gloss);
        it.glows = vec3f(0.17, 0.08, 0.05) * bare;
        // Lips are wet where they meet, and so are the edges of the lids.
        let wet = in.more.x * bare;
        it.roughness = mix(it.roughness, 0.36, wet);
        it.grease = mix(0.3, 0.7, wet) * bare;
        it.smear = mix(0.44, 0.26, wet);
        // A wrinkle that bends the skin within a millimetre does not glint like a scratch: the fine
        // hairs on it and what lies below spread its gloss.
        let bends = (length(dpdx(in.normal.xyz)) + length(dpdy(in.normal.xyz))) / max(pixel, 1e-5);
        let spread = min(bends * bends * 1.6e-6, 0.3) * bare * (1.0 - wet);
        it.roughness = sqrt(it.roughness * it.roughness + spread);
        it.smear = sqrt(it.smear * it.smear + spread);
        // The picture of his skin has his lips, with their own outline and creases. Here they only get a
        // little darker where they meet, and a little more of a sheen than skin, which their folds break up.
        let lips = bare * on_lips(in.own);
        if lips > 0.0 {
            let inner = 1.0 - smoothstep(0.0, 0.006, abs(in.own.y - LIPS.y));
            it.colour *= mix(1.0, 0.90, inner * lips);
            it.roughness = mix(it.roughness, 0.50, lips);
            it.smear = mix(it.smear, 0.38, lips);
            it.grease = mix(it.grease, 0.5, lips);
        }
        // Hair that is painted on it is no smoother than hair.
        var painted = bare * (1.0 - smoothstep(0.012, 0.045, picture.g));
        // From close by his brows, his moustache and his beard are no blur of paint but single hairs:
        // as many of them as the paint is dark, with skin between them.
        let single = 1.0 - smoothstep(0.00022, 0.0006, pixel);
        if picture.g < 0.135 && single > 0.0 {
            let hairy = clamp((0.14 - picture.g) / 0.128, 0.0, 1.0) * grown(in.own) * bare * (1.0 - wet) * (1.0 - lips);
            if hairy > 0.03 {
                // Where the paint is all dark, hairs lie on hairs.
                let one = bristles(in.own, lie.faces, pixel);
                let hair = max(one.x * step(one.y, 1.8 * hairy), smoothstep(0.5, 0.9, hairy));
                let between = it.colour / max(1.0 - 0.6 * hairy, 0.3);
                it.colour = mix(it.colour, mix(between, vec3f(0.022, 0.015, 0.0115), hair), single);
                painted = mix(painted, hair, single);
            }
        }
        it.roughness = mix(it.roughness, 0.78, painted);
        it.least = mix(it.least, 0.014, painted);
        it.grease *= 1.0 - 0.9 * painted;
        // Skin is soft: its pores are only seen from much closer than the threads of cloth.
        let fine_enough = mix(close, 1.0 - smoothstep(0.00012, 0.00040, pixel), bare);
        if fine_enough > 0.0 {
            // Threads, or fine lines and pores, which grease fills by half. Where skin is wet,
            // water fills them.
            let lines = 0.034 * (1.0 - 0.8 * wet) * bare;
            let fine = grain(in.own, lie.faces, 1150.0);
            var relief = mix(0.17 * (1.0 - 0.8 * gloss), lines, bare) * fine.xyz;
            let closest = 1.0 - smoothstep(0.0001, 0.00025, pixel);
            if closest * lines > 0.0 {
                relief += closest * lines * grain(in.own, lie.faces, 2600.0).xyz;
            }
            relief = fine_enough * held(relief, lie);
            it.normal = normalize(smooth_side - relief);
            it.slick = normalize(smooth_side - 0.5 * relief);
            it.roughness += fine_enough * 0.05 * (0.5 - fine.w) * bare * (1.0 - wet);
            // Pores are a little darker than what is between them, and the blood below shows here more,
            // there less.
            let blood = stains(in.own, lie.faces, 270.0) - 0.5;
            it.colour *= mix(vec3f(1.0), 1.0 + 0.07 * (fine.w - 0.5) + vec3f(0.03, -0.025, -0.025) * blood, fine_enough * bare);
        }
        if lips * single > 0.0 {
            // Fine folds run across his lips, from the line where they meet to their edges.
            let folds = spots_and_slope(vec2f(in.own.x * 1500.0, in.own.y * 110.0) + 5.0);
            let bent = lips * single * 0.2 * held(vec3f(folds.y, 0.0, 0.0), lie);
            it.normal = normalize(it.normal - bent);
            it.slick = normalize(it.slick - bent);
            it.colour *= 1.0 - 0.14 * lips * single * (1.0 - folds.x);
        }
    } else if stuff == HAIR {
        // Modelled in one piece, what lies between and below the hairs that one can tell
        // apart. The first number of `uv` is how bright it is there.
        it.colour = mix(vec3f(0.0045, 0.0036, 0.0032), vec3f(0.022, 0.017, 0.015), in.uv.x);
        if in.marks == DYED { it.colour *= vec3f(9.4, 5.1, 2.5); }
        it.roughness = 0.74;
        it.least = 0.022;
        if close > 0.0 {
            // Short hair lies downwards all around the head, one hair beside the other.
            let lies = vec2f(atan2(in.own.x, in.own.z + 0.01) * 0.085, in.own.y);
            let combed = 0.6 * spots_and_slope(lies * vec2f(1300.0, 55.0)) + 0.4 * spots_and_slope(lies * vec2f(3100.0, 90.0) + 7.0);
            let aside = normalize(cross(vec3f(0.0, 1.0, 0.0), lie.faces) + vec3f(1e-5, 0.0, 0.0));
            it.colour *= mix(1.0, 0.5 + 1.2 * combed.x, close);
            it.normal = normalize(smooth_side - close * 0.45 * held(aside * combed.y, lie));
            it.slick = it.normal;
        }
        if in.uv.y > 0.0 {
            // The second one says how thin it gets in front of the ears, until it is skin.
            let skin = smoothstep(0.0, 0.25, in.uv.y) * between_hairs(in.own, in.uv.y);
            it.colour = mix(it.colour, vec3f(0.36, 0.157, 0.082), skin);
            it.roughness = mix(it.roughness, 0.52, skin);
            it.least = mix(it.least, 0.026, skin);
            it.glows = skin * vec3f(0.13, 0.065, 0.045);
            it.grease = 0.3 * skin;
        }
    } else if stuff == TEETH {
        it.colour = vec3f(0.36, 0.33, 0.28);
        it.roughness = 0.30;
        it.least = 0.045;
        it.glows = vec3f(0.12, 0.09, 0.06);
    } else if stuff == MOUTH {
        // The hollow of the mouth, its gums, and the tongue.
        it.colour = mix(vec3f(0.130, 0.036, 0.030), vec3f(0.38, 0.130, 0.115), smoothstep(0.05, 0.6, in.uv.x));
        it.roughness = 0.38;
        it.glows = vec3f(0.16, 0.05, 0.04);
    } else if stuff == LASH {
        it.colour = vec3f(0.012, 0.009, 0.008);
    } else if stuff == JERSEY || stuff == TWILL {
        let hem = in.uv.x * FROM_HEM;
        let jersey = stuff == JERSEY;
        let band = select(0.030, 0.021, jersey);
        let wide = max(pixel, 0.0006);
        let inside = 1.0 - smoothstep(band - wide, band + wide, hem);
        it.colour = select(vec3f(0.0125, 0.0130, 0.0150), vec3f(0.0100, 0.0105, 0.0120), jersey);
        it.colour = mix(it.colour, it.colour * select(0.78, 1.28, jersey), inside);
        it.roughness = 0.86;
        it.least = 0.03;
        it.fluff = select(0.022, 0.032, jersey);
        // Creases, then threads, then the seam that holds the hem.
        let creases = grain(in.own * vec3f(1.0, 0.55, 1.0), lie.faces, 15.0).xyz * 0.045
            + grain(in.own * vec3f(1.0, 0.5, 1.0), lie.faces, 38.0).xyz * 0.022;
        var n = smooth_side - near * held(creases, lie) * smoothstep(0.0, 0.03, hem);
        if close > 0.0 {
            n -= close * 0.20 * held(grain(in.own, lie.faces, select(1300.0, 850.0, jersey)).xyz, lie);
            let threads = spots(vec2f(in.own.x + in.own.z, in.own.y) * select(vec2f(1500.0, 400.0), vec2f(420.0, 1200.0), inside > 0.5));
            it.colour *= 1.0 + close * 0.5 * (threads - 0.5);
        }
        it.normal = normalize(n);
        let seam = 1.0 - smoothstep(0.0006, 0.0006 + 1.5 * wide, abs(hem - band));
        it.hidden = 1.0 - 0.5 * seam * near;
    } else {
        // His white shoes.
        it.roughness = 0.5;
        if stuff == LEATHER {
            it.colour = vec3f(0.70, 0.70, 0.69);
            it.normal = normalize(smooth_side - close * 0.06 * held(grain(in.own, lie.faces, 620.0).xyz, lie));
        } else if stuff == RUBBER {
            it.colour = vec3f(0.63, 0.635, 0.63);
            it.roughness = 0.68;
        } else if stuff == MESH {
            let cell = abs(fract(vec2f(in.own.x + in.own.z, in.own.y + 0.5 * in.own.z) * 420.0) - 0.5);
            let holes = mix(0.22, smoothstep(0.10, 0.24, length(cell)), close);
            it.colour = vec3f(0.60, 0.61, 0.62) * mix(1.0, 0.45 + 0.55 * holes, close);
            it.roughness = 0.85;
        } else if stuff == LACES {
            let twist = spots(vec2f(in.own.x - in.own.z, in.own.x + in.own.y) * 900.0);
            it.colour = vec3f(0.76, 0.755, 0.74) * (1.0 - close * 0.25 * twist);
            it.roughness = 0.82;
        } else {
            it.colour = vec3f(0.33, 0.355, 0.365);
            it.roughness = 0.7;
        }
    }
    if any(in.worn > vec3f(0.0)) && ((stuff < HAIR && stuff != LASH) || it.grease > 0.0) {
        it = worn_down(it, in, lie, pixel);
    }
    return it;
}

// Patches on the body, seen from all three sides.
fn stains(own: vec3f, n: vec3f, finest: f32) -> f32 {
    let p = own * finest;
    let w = sides(n);
    var it = 0.0;
    if w.x > 0.0 {
        it += spots(p.yz + 5.0) * w.x;
    }
    if w.y > 0.0 {
        it += spots(p.zx + 41.0) * w.y;
    }
    if w.z > 0.0 {
        it += spots(p.xy + 83.0) * w.z;
    }
    return it;
}

// Drops that stand on a surface: how they bend it, and how much of a drop there is. Each cell of the
// room has one in it, and one sees where the surface cuts through that.
fn drops(own: vec3f, n: vec3f, share: f32) -> vec4f {
    let p = own * 230.0;
    let cell = floor(p);
    let key = vec2i(vec2f(cell.x + 61.0 * cell.z, cell.y));
    let one = chances_of(key);
    let size = mix(0.15, 0.38, one.x * one.y);
    let middle = size + (1.0 - 2.0 * size) * chances_of(key + 37).xyz;
    let off = p - cell - middle;
    let deep = dot(off, n);
    let wide = sqrt(max(size * size - deep * deep, 0.0001));
    let aside = (off - n * deep) / wide;
    let covers = step(one.z, share) * step(0.10, wide) * (1.0 - smoothstep(0.75, 1.0, length(aside)));
    return vec4f(aside, 1.0) * covers;
}

// Where sweat runs down a face and a neck: how far aside of the middle of its way a place is, from
// -1 to 1, and whether there is any.
fn trickles(own: vec3f) -> vec2f {
    let bends = 0.0045 * (spots(vec2f(own.y * 42.0, 3.0)) - 0.5) + 0.0016 * (spots(vec2f(own.y * 150.0, 7.0)) - 0.5);
    let around = (atan2(own.x, own.z) * 0.09 + bends) / 0.012;
    let key = vec2i(i32(floor(around)), 9);
    let one = chances_of(key);
    let off = (fract(around) - mix(0.25, 0.75, one.x)) * 0.012 / 0.0011;
    let runs = smoothstep(0.60, 0.68, spots(vec2f(f32(key.x) * 5.7, own.y * 19.0 + 40.0 * one.y)));
    return vec2f(clamp(off, -1.0, 1.0), runs * (1.0 - smoothstep(0.7, 1.0, abs(off))));
}

// How much a place belongs to one that was hit, which is so wide. It has no clear edge.
fn struck(own: vec3f, middle: vec3f, wide: vec3f, ragged: f32) -> f32 {
    return 1.0 - smoothstep(0.2, 1.0, length((own - middle) / wide) + 1.3 * (ragged - 0.5));
}

// What a fight leaves on the skin: a swollen cheekbone below his right eye, scratches there and on
// his left temple, a split lip, and raw knuckles. The last number says how open the skin is.
fn bruised(own: vec3f, n: vec3f, much: f32) -> vec4f {
    let ragged = 0.6 * stains(own, n, 55.0) + 0.4 * stains(own, n, 170.0);
    let dots = stains(own, n, 620.0);
    // The blood below the skin: red all around, dark in the middle, and blue under the eye.
    var tint = mix(vec3f(1.0), vec3f(0.92, 0.70, 0.66), struck(own, vec3f(-0.0500, 1.6050, 0.1080), vec3f(0.034, 0.024, 0.036), ragged));
    tint *= mix(vec3f(1.0), vec3f(0.62, 0.40, 0.45), struck(own, vec3f(-0.0530, 1.6090, 0.1070), vec3f(0.018, 0.010, 0.026), ragged) * (0.55 + 0.7 * dots));
    tint *= mix(vec3f(1.0), vec3f(0.70, 0.56, 0.68), struck(own, vec3f(-0.0390, 1.6180, 0.1110), vec3f(0.021, 0.007, 0.024), ragged));
    tint *= mix(vec3f(1.0), vec3f(0.84, 0.56, 0.54), struck(own, vec3f(0.0090, 1.5560, 0.1350), vec3f(0.014, 0.011, 0.020), ragged));
    // Around the eyes, and on the nose, it shows too.
    let eye = length((own - EYES) * vec3f(1.0, 1.25, 0.6) - vec3f(sign(own.x - EYES.x) * EYES_APART, 0.0, 0.0));
    tint *= mix(vec3f(1.0), vec3f(0.92, 0.75, 0.73), 1.0 - smoothstep(0.017, 0.027, eye));
    tint *= mix(vec3f(1.0), vec3f(0.96, 0.80, 0.77), struck(own, vec3f(0.0, 1.5980, 0.1480), vec3f(0.024, 0.018, 0.030), 0.5));
    // Scratches lie beside each other, and none of them is whole.
    let lines = spots(vec2f(own.x * 640.0 + own.y * 1400.0, own.y * 95.0 - own.x * 44.0));
    let there = max(
        struck(own, vec3f(0.0410, 1.6700, 0.1100), vec3f(0.017, 0.012, 0.030), ragged),
        struck(own, vec3f(-0.0560, 1.6060, 0.1050), vec3f(0.013, 0.009, 0.026), ragged),
    );
    var raw = smoothstep(0.60, 0.72, lines) * smoothstep(0.15, 0.50, dots) * smoothstep(0.1, 0.5, there);
    // The lower lip has split, from where the lips meet half the way down.
    let along = (own.y - 1.5562) / 0.0050;
    let split = abs(own.x - 0.0090 - 0.0022 * (ragged - 0.5)) / (0.0024 * dots * (1.0 - along * along) + 1e-5);
    raw = max(raw, (1.0 - smoothstep(0.5, 1.2, split)) * step(abs(along), 1.0) * step(0.11, own.z));
    // From the knuckle of the index to that of the little finger. He hits with his right hand.
    let mirrored = vec3f(abs(own.x), own.yz);
    let first = vec3f(0.2996, 0.8476, 0.1076);
    let way = vec3f(0.0501, -0.0014, -0.0542);
    let share = clamp(dot(mirrored - first, way) / dot(way, way), 0.0, 1.0);
    let knuckle = 1.0 - smoothstep(0.004, 0.015, distance(mirrored, first + share * way) + 0.016 * (ragged - 0.5));
    let bony = 0.35 + 0.65 * cos(18.85 * share) * cos(18.85 * share);
    let hits = select(0.45, 1.0, own.x < 0.0) * knuckle * bony;
    tint *= mix(vec3f(1.0), vec3f(0.86, 0.50, 0.46), hits);
    raw = max(raw, smoothstep(0.50, 0.66, dots) * smoothstep(0.35, 0.9, hits));
    return vec4f(mix(vec3f(1.0), tint, much), raw * smoothstep(0.2, 0.8, much));
}

// Wet earth that sticks to a place: how much its film and its crumbs hide there, and how they bend
// the surface.
struct Earth {
    film: f32,
    crumbs: f32,
    bends: vec3f,
}

// One layer of crumbs. Each cell of the room has a ball in it, and one sees where the surface cuts
// through that: which way it bends the surface, and whether there is one.
fn crumbs(own: vec3f, n: vec3f, finest: f32, share: f32) -> vec4f {
    let p = own * finest;
    let cell = floor(p);
    let key = vec2i(vec2f(cell.x + 61.0 * cell.z, cell.y));
    let one = chances_of(key);
    let size = mix(0.12, 0.40, one.x * one.y);
    let middle = size + (1.0 - 2.0 * size) * chances_of(key + 41).xyz;
    let off = p - cell - middle;
    let deep = dot(off, n);
    let wide = sqrt(max(size * size - deep * deep, 0.0001));
    let aside = (off - n * deep) / wide;
    let covers = step(one.z, share) * step(0.08, wide) * (1.0 - smoothstep(0.85, 1.0, length(aside)));
    return vec4f(aside, covers);
}

// How much a place belongs to one that he has lain on, which is so wide. Its edge is ragged.
fn pressed(own: vec3f, middle: vec3f, wide: vec3f, ragged: f32) -> f32 {
    return 1.0 - smoothstep(0.25, 1.15, length((own - middle) / wide) + 2.4 * (ragged - 0.5));
}

// How much earth there is on a place of the body. He has lain in it on his front, with his left
// cheek, his brow and his mouth, and it is on his hands and below his knees.
fn muddy(own: vec3f, n: vec3f, much: f32, pixel: f32) -> Earth {
    let arm = 0.65 * smoothstep(0.17, 0.21, abs(own.x)) * (1.0 - smoothstep(0.88, 1.17, own.y));
    let leg = 0.75 * (1.0 - smoothstep(0.50, 0.85, own.y));
    let chest = 0.65 * smoothstep(0.0, 0.05, own.z) * (1.0 - smoothstep(1.25, 1.47, own.y));
    let body = max(max(arm, leg), chest) * (0.2 + 1.6 * stains(own, n, 9.0));
    let broad = grain(own, n, 26.0);
    let middle = grain(own, n, 95.0);
    let ragged = 0.6 * broad.w + 0.4 * middle.w;
    let cheek = 1.35 * pressed(own, vec3f(0.0560, 1.5860, 0.0900), vec3f(0.036, 0.050, 0.055), ragged);
    let brow = 1.20 * pressed(own, vec3f(0.0300, 1.6700, 0.1080), vec3f(0.046, 0.024, 0.050), ragged);
    let mouth = 1.05 * pressed(own, vec3f(0.0150, 1.5440, 0.1250), vec3f(0.038, 0.032, 0.040), ragged);
    let nose = pressed(own, vec3f(0.0070, 1.6000, 0.1500), vec3f(0.013, 0.018, 0.022), ragged);
    // He had shut his eyes.
    let eye = length((own - EYES) * vec3f(1.0, 1.0, 0.5) - vec3f(sign(own.x - EYES.x) * EYES_APART, 0.0, 0.0));
    let face = max(max(cheek, brow) * smoothstep(0.012, 0.024, eye), max(mouth, nose));
    let most = 1.15 * max(max(body, 0.10), face) * much;
    let fine = grain(own, n, 330.0);
    let grit = grain(own, n, 900.0);
    let some = smoothstep(0.0, 0.1, much);
    // He was dragged through it a little, so there are streaks from side to side in his face.
    let bent = own.y + 0.3 * own.z + 0.2 * own.x + 0.020 * broad.w + 0.006 * middle.w;
    var streaks = 0.0;
    if face > 0.0 {
        streaks = 0.45 * min(face, 1.0) * (stains(vec3f(45.0 * own.x, 300.0 * bent, 45.0 * own.z), n, 1.0) - 0.5);
    }
    let uneven = streaks + 0.60 * (broad.w + middle.w) + 0.55 * fine.w + 0.45 * grit.w - 1.10;
    let film = some * smoothstep(0.20, 0.85, most + uneven);
    let seen = 1.0 - smoothstep(0.0006, 0.0020, pixel);
    var it = Earth(film, 0.0, -0.45 * seen * film * (fine.xyz + grit.xyz));
    let share = some * smoothstep(0.15, 0.85, most + 0.7 * (broad.w + middle.w) - 0.7);
    if seen * share > 0.0 {
        let place = own + 0.0012 * fine.xyz;
        var top = crumbs(place + 0.53, n, 700.0, 0.8 * share);
        for (var i = 0u; i < 3u; i++) {
            let next = crumbs(place + 0.17 * f32(i), n, array(430.0, 250.0, 140.0)[i], array(0.8, 0.65, 0.4)[i] * share);
            top = select(top, next, next.w > 0.3);
        }
        it.crumbs = top.w * seen;
        it.bends = mix(it.bends, seen * (1.2 * top.xyz - 0.25 * grit.xyz), top.w);
    }
    return it;
}

// How wet earth looks: darker where it lies thick, and no two grains of it are the same.
fn soil(own: vec3f, n: vec3f, thick: f32) -> vec3f {
    let grains = clamp(0.94 * stains(own, n, 460.0) + 0.76 * stains(own, n, 1250.0) - 0.35, 0.0, 1.0);
    return mix(vec3f(0.136, 0.057, 0.023), vec3f(0.077, 0.032, 0.013), thick) * (0.35 + 1.3 * grains);
}

// What sweat, blows and mud make of a surface.
fn worn_down(finish: Finish, in: PersonVaryings, lie: Lie, pixel: f32) -> Finish {
    var it = finish;
    let bare = it.grease > 0.0;
    let n = lie.faces;
    let takes = min(it.grease / 0.3, 1.0) * select(1.0, 0.4, in.look.x == HAIR);
    let wet = in.worn.x * smoothstep(0.10, 0.75, 0.30 + stains(in.own, n, 34.0)) * takes;
    if in.look.x == SKIN && !bare {
        // The shirt soaks it up at the neck, down the middle and below the arms.
        let middle = 1.0 - smoothstep(0.03, 0.13, abs(in.own.x) + 0.35 * max(1.30 - in.own.y, 0.0));
        let below = smoothstep(0.10, 0.15, abs(in.own.x)) * smoothstep(1.13, 1.27, in.own.y);
        let soaked = in.worn.x * smoothstep(0.42, 0.62, max(middle, below) * smoothstep(1.02, 1.2, in.own.y) * (0.5 + stains(in.own, n, 30.0)));
        it.colour *= 1.0 - 0.45 * soaked;
        it.roughness = mix(it.roughness, 0.66, soaked);
    }
    if bare {
        it.colour *= 1.0 - 0.10 * wet;
        it.roughness = mix(it.roughness, 0.42, 0.8 * wet);
        it.grease = mix(it.grease, 0.75, wet);
        it.smear = mix(it.smear, 0.26, wet);
        it.water = 0.30 * wet;
        let seen = 1.0 - smoothstep(0.0005, 0.0013, pixel);
        if wet * seen > 0.0 {
            // The skin below a drop stays as it is. Only what the water mirrors is bent.
            let high = smoothstep(1.36, 1.46, in.own.y);
            let drop = drops(in.own, n, 0.5 * wet * mix(0.35, 1.0, high));
            let run = trickles(in.own) * vec2f(1.0, high * smoothstep(0.35, 0.7, in.worn.x));
            let aside = normalize(vec3f(in.own.z, 0.0, -in.own.x) + vec3f(1e-4)) * run.x * run.y;
            it.slick = normalize(it.slick + seen * held(0.8 * drop.xyz + 0.5 * aside, lie));
            it.water = mix(it.water, 1.0, seen * max(drop.w, 0.8 * run.y));
        }
        // Nobody hit him anywhere but in the face, and he hits with his knuckles.
        let struck_there = select(in.own.y < 0.90 && abs(in.own.x) > 0.26, in.own.z > 0.04, in.own.y > 1.52);
        if in.worn.y > 0.0 && struck_there {
            let hit = bruised(in.own, n, in.worn.y);
            it.colour = mix(it.colour * hit.rgb, vec3f(0.115, 0.017, 0.014), 0.85 * hit.a);
            it.water = max(it.water, 0.35 * hit.a);
        }
    }
    if in.worn.z > 0.0 {
        let earth = muddy(in.own, n, in.worn.z, pixel);
        let covers = max(0.92 * earth.film, 0.97 * earth.crumbs);
        if covers > 0.0 {
            it.colour = mix(it.colour, soil(in.own, n, max(earth.crumbs, 0.6 * earth.film)), covers);
            it.normal = normalize(it.normal + held(earth.bends, lie));
            it.slick = normalize(mix(it.slick, it.normal, covers));
            // Here and there it still glistens.
            let damp = smoothstep(0.48, 0.72, stains(in.own, n, 150.0));
            it.roughness = mix(it.roughness, mix(0.80, 0.54, damp), covers);
            // It is full of holes, so little of a lamp comes back, or it looks like leaf gold.
            it.least = mix(it.least, 0.018, covers);
            it.grease *= 1.0 - covers;
            it.water = mix(it.water, 0.12 * damp, covers);
            it.glows *= 1.0 - covers;
            it.fluff *= 1.0 - covers;
        }
    }
    return it;
}

// Shares of the radius of the ball: how wide the iris is, how strongly the cornea in front of
// it is bent, and where the middle of that lies. The iris is flat, a little further inside.
const IRIS = 0.37;
const CORNEA = 0.50;
const CORNEA_MIDDLE = 0.593;
const IRIS_PLANE = 0.874;

// How far below the upper and above the lower lid a place on an eye is, in millimetres.
fn from_lids(in: PersonVaryings) -> vec2f {
    let at_rest = in.more * 12.0 - 2.0;
    let gap = at_rest.x + at_rest.y;
    return at_rest - in.eyes.z * vec2f(0.86 * gap + 0.5, 0.14 * gap);
}

// An eye. The ball stays where it is, and what is painted on it turns to where the eye looks.
fn shaded_eye(in: PersonVaryings, n: vec3f, view: vec3f, lit: f32) -> vec3f {
    let look = in.eyes.xy;
    let straight = cross(in.left, in.up);
    let ahead = normalize(in.left * (sin(look.x) * cos(look.y)) + in.up * sin(look.y) + straight * (cos(look.x) * cos(look.y)));
    let left = normalize(cross(in.up, ahead));
    let up = cross(ahead, left);
    let aside = vec2f(dot(n, left), dot(n, up));
    let r = select(2.0 - length(aside), length(aside), dot(n, ahead) > 0.0);
    let wide = max(fwidth(r), 0.004);
    // The cornea stands out from the ball, and mirrors in its own way.
    let bulge = 1.0 - smoothstep(IRIS - 0.06, IRIS + 0.05, r);
    let film = normalize(n - ahead * CORNEA_MIDDLE * bulge);
    // Through it one sees the iris, which lies behind it.
    let inward = refract(-view, film, 1.0 / 1.336);
    let top = mix(dot(n, ahead), CORNEA_MIDDLE + sqrt(max(CORNEA * CORNEA - r * r, 0.0)), bulge);
    let deep = max(top - IRIS_PLANE, 0.0) / max(-dot(inward, ahead), 0.3);
    let at = aside + deep * vec2f(dot(inward, left), dot(inward, up));
    let far = length(at);
    let turn = atan2(at.y, at.x);
    let fibres = spots(vec2f(turn * 13.0, far * 9.0)) * 0.6 + spots(vec2f(turn * 31.0, far * 5.0 + 9.0)) * 0.4;
    var iris = mix(vec3f(0.0175, 0.0072, 0.0033), vec3f(0.066, 0.027, 0.0100), fibres * smoothstep(0.358, 0.138, far));
    iris = mix(iris, vec3f(0.0050, 0.0036, 0.0030), smoothstep(0.305, 0.354, far));
    iris = mix(vec3f(0.003), iris, smoothstep(0.134 - wide, 0.134 + wide, far));
    // Towards the nose it is pink. Which eye it is one can tell from its place.
    let own = in.uv * 2.0 - 1.0;
    let inner = -own.x * sign(in.own.x);
    var white = vec3f(0.42, 0.37, 0.335) * (1.0 - 0.45 * smoothstep(0.375, 0.90, r));
    let threads = spots(vec2f(own.x * 9.0 + 4.0, own.y * 34.0) + 3.0 * spots(own * 7.0));
    // They are red when he has been hit, or has cried.
    let sore = in.worn.y;
    white *= mix(vec3f(1.0), vec3f(0.96, 0.80, 0.77), sore);
    white = mix(white, white * vec3f(1.0, 0.62, 0.55), (0.5 + 0.4 * sore) * smoothstep(0.55 - 0.2 * sore, 0.9, r) * smoothstep(0.62 - 0.12 * sore, 0.80, threads));
    white = mix(white, vec3f(0.36, 0.135, 0.105), smoothstep(0.74, 0.86, inner));
    let open = clamp(in.normal.w, 0.0, 1.0);
    // The lids keep most of the light away, and the upper one throws a shadow, which its lashes make
    // longer and softer.
    let lids = from_lids(in);
    let reach = 2.4 * max(dot(frame.sun, in.up), 0.0) / max(dot(frame.sun, n), 0.15);
    let sunny = lit * smoothstep(reach - 1.2, reach + 1.0, lids.x);
    // They throw back some of what they keep away from the ball, in the colour of the skin. Below the
    // lashes it is darkest.
    let free = sqrt(open);
    let away = distance(frame.eye, in.world);
    let around = around_people(n, view, free, true, away) * mix(vec3f(0.30, 0.20, 0.165), vec3f(0.92), free)
        * mix(0.32, 1.15, smoothstep(-0.3, 4.2, lids.x));
    let matt = clamp((dot(n, frame.sun) + 0.25) / 1.25, 0.0, 1.0);
    // The cornea gathers light on the side of the iris that is away from the sun.
    let toward = vec2f(dot(frame.sun, left), dot(frame.sun, up));
    let gathered = clamp(1.0 - 1.5 * dot(at / IRIS, toward), 0.2, 2.4) * clamp(dot(frame.sun, ahead) + 0.35, 0.0, 1.0);
    let share = smoothstep(0.440 - wide, 0.475 + wide, r);
    // Light from all around falls through it onto the lower half of the iris, so that even in the shade
    // an eye is no dark hole.
    let lifted = clamp(1.3 - 1.1 * at.y / IRIS, 0.5, 2.3);
    var seen = mix(iris * gathered, white * matt, share) / PI * light.sun * sunny + mix(iris * lifted, white, share) / PI * around;
    // Tears stand along the lower lid, where their surface goes up to it.
    let tears = exp(-lids.y * lids.y / (0.2 + 0.35 * sore));
    let wet = normalize(film + 0.9 * tears * in.up);
    let ray = reflect(-view, wet);
    var mirrored = roughly_reflected_sky(normalize(vec3f(ray.x, max(ray.y, 0.02), ray.z)), in.world, 0.03);
    mirrored = mix(light.ground.rgb / PI * 0.4, mirrored, smoothstep(-0.10, 0.25, ray.y));
    mirrored = mix(mirrored, surroundings(ray, open) / PI, indoors);
    // Brows, lids and lashes stand in front of the sky high above.
    let clear = (1.0 - 0.9 * smoothstep(0.55, 0.9, dot(ray, in.up))) * smoothstep(-0.2, 1.2, lids.x) * mix(0.5, 1.0, free);
    let mirrors_here = mirrors(mix(0.036, 0.055, tears), dot(wet, view)) * clear;
    seen += mirrors_here * mirrored;
    // Where they stand highest, right at the lid, they mirror the sky as a bright line.
    let line = exp(-(lids.y - 0.3) * (lids.y - 0.3) / 0.05) * smoothstep(-0.2, 1.2, lids.x) * mix(0.5, 1.0, free);
    seen += 0.22 * line * mirrored;
    // So does the white sheet of `around_people`, beside the camera and a little above it. As a
    // spot of light next to the pupil it is what makes eyes look alive: by day it is the bright
    // sky, in the evening far brighter than that, and at night and indoors the lamps around.
    let sheet = normalize(view + 0.32 * normalize(frame.up) + 0.22 * normalize(frame.right));
    let spot = smoothstep(0.960, 0.986, dot(ray, sheet));
    let sky = skylight(vec3f(0.0, 1.0, 0.0)) * mix(vec3f(2.2, 2.2, 2.3), vec3f(10.0, 9.0, 7.6) * (1.0 + 1.6 * frame.day.w), evening()) * (1.0 - indoors);
    seen += mirrors_here * (sky + 1.6 * surroundings(sheet, 1.0)) * spot;
    seen += light.sun * sunny * mix(0.028, 0.05, tears) * gleam(wet, view, 0.13);
    // Nose and brows keep most lamps away from the corners.
    seen += lamp_gloss(in.world, wet, view, 0.13) * clear * mix(0.15, 1.0, smoothstep(3.0, 7.0, lids.x + lids.y));
    // Between lids that are all but shut it is dark.
    return seen * smoothstep(-0.4, 0.8, lids.x + lids.y);
}

// How much of the sun gets in between the lips to a place in the mouth, for which a shadow map is
// too coarse, and how much gets in at all.
fn between_lips(in: PersonVaryings) -> vec2f {
    let own = in.own - LIPS;
    let ahead = dot(frame.sun, cross(in.left, in.up));
    // The lips bend back towards their corners.
    let away = max(-18.0 * own.x * own.x - own.z, 0.0) / max(ahead, 0.05);
    let apart = vec2f(APART.x, 0.0005 + APART.y * in.eyes.w);
    let there = own.xy + away * vec2f(dot(frame.sun, in.left), dot(frame.sun, in.up)) + vec2f(0.0, apart.y);
    let through = 1.0 - smoothstep(0.75, 1.2, length(there / apart));
    let comes = sun_reaches(in.world + (away + 0.012) * frame.sun, frame.sun) * smoothstep(0.0, 0.1, ahead);
    return comes * vec2f(through, ahead);
}

fn person_pixel(in: PersonVaryings, towards: bool) -> vec4f {
    let offset = frame.eye - in.world;
    let away = length(offset);
    let view = offset / away;
    // Where an arm swings far back the deepest fold of the armpit turns inside out and comes
    // through the skin beside it. Its normals still say which side is the outside.
    let front = towards || dot(in.normal.xyz, view) > 0.0;
    var seen = vec3f(0.0);
    var thick = 1.0;
    let strand = is_strand(in.look.x);
    enter(in.world, select(normalize(in.normal.xyz), view, strand));
    if strand {
        let hair = shaded_hair(in, view);
        seen = hair.rgb;
        thick = hair.a;
    } else {
        let smooth_side = normalize(select(-in.normal.xyz, in.normal.xyz, front));
        // Inside clothes it is dark.
        var open = clamp(in.normal.w, 0.0, 1.0) * select(0.25, 1.0, front);
        var lit = 0.0;
        var bounces = 0.0;
        if in.look.x >= TEETH {
            // Light goes back and forth between all that is red and wet, and little of it gets far.
            let enters = between_lips(in);
            let far = max(LIPS.z - 0.010 - in.own.z, 0.0) / select(0.026, 0.012, in.look.x == TEETH);
            open = sqrt(min(1.4 * open + 0.22 * in.eyes.w, 1.0)) * (0.25 + 1.05 * exp(-far)) * select(0.45, 1.0, front);
            open = min(open, 1.0);
            // The cheeks keep the sun off the teeth at the back, and lips that hardly part off all of them.
            lit = enters.x * (0.15 + 0.85 * exp(-1.2 * far)) * smoothstep(0.05, 0.35, in.eyes.w);
            bounces = 0.75 * enters.y * open * sqrt(in.eyes.w);
        } else {
            lit = sun_reaches(in.world, smooth_side);
        }
        if in.look.x == EYE {
            seen = shaded_eye(in, smooth_side, view, lit);
        } else {
            let it = finish_of(in, smooth_side, away);
            let n = it.normal;
            if in.look.x == SKIN && it.grease == 0.0 {
                // The collar stands off from his neck, and light falls behind it from above.
                open = max(open, 0.45 * smoothstep(1.36, 1.42, in.own.y));
            }
            let toward_sun = dot(n, frame.sun);
            let toward_eye = max(dot(n, view), 0.03);
            // Light that enters skin comes out again some millimetres on, most of all
            // the red: the edge of a shadow is warm, and lies a little further round.
            let matt = clamp((vec3f(toward_sun) + it.glows) / ((1.0 + it.glows) * (1.0 + it.glows)), vec3f(0.0), vec3f(1.0));
            let through = pow(vec3f(lit), vec3f(1.0) / (1.0 + 1.6 * it.glows));
            let shade = it.hidden * mix(0.45, 1.0, open);
            let ray = reflect(-view, n);
            var around: vec3f;
            var mirrored: vec3f;
            if in.look.x >= TEETH {
                // All light comes in between the lips, that of lamps too.
                let ahead = cross(in.left, in.up);
                let comes = min(1.3 * open, 1.0);
                around = around_people(normalize(n + 2.0 * ahead), view, 1.0, true, away) * comes * shade;
                mirrored = surroundings(ray, 1.0) * comes * clamp(dot(ray, ahead), 0.0, 1.0);
            } else {
                // Light from everywhere, which skin spreads below its surface, hardly shows its pores.
                let bare = it.grease > 0.0;
                let soft = normalize(mix(n, smooth_side, 0.4 * min(it.grease / 0.3, 1.0)));
                around = around_people(soft, view, open, bare, away) * shade;
                mirrored = surroundings(ray, open);
            }
            seen = it.colour / PI * (light.sun * (through * matt + bounces) + around);
            if in.look.x == SKIN && in.more.y > 0.02 {
                // Ears and nostrils glow red when the sun stands behind them, less where they are thicker.
                let behind = 0.5 * (sun_reaches(in.world + 0.010 * frame.sun, frame.sun) + sun_reaches(in.world + 0.024 * frame.sun, frame.sun));
                seen += light.sun * behind * clamp(0.25 - toward_sun, 0.0, 1.0) * in.more.y * vec3f(0.26, 0.065, 0.026) / PI;
            }
            let halfway = max(dot(view, normalize(view + frame.sun)), 0.0);
            // Two layers of gloss: grease on top of the skin, or water, which is smoother, and the
            // skin itself.
            var gloss = gleam(n, view, it.roughness);
            if it.grease > 0.0 {
                gloss = (1.0 - it.grease) * gloss + it.grease * gleam(it.slick, view, it.smear);
            }
            seen += light.sun * lit * gloss * mirrors(it.least, halfway);
            let share = mirrors_around(it.least, toward_eye, it.roughness) * mix(1.0, 0.5, it.roughness);
            let lamps = lamp_gloss(in.world, n, view, it.roughness) * (it.least / 0.04);
            seen += (share * mirrored / PI + lamps * select(1.0, open, in.look.x >= TEETH)) * shade * open;
            if it.water > 0.0 {
                // It is as smooth as water, and a little brighter, or nobody would see it at dusk. But sweat
                // lies between the pores, and only drops mirror the sun or a lamp as a point. Else his
                // cheek looks gilded next to a lantern, and a wrinkle of his brow like a scratch.
                let drop = smoothstep(0.4, 1.0, it.water);
                let film = mirrors(0.045, dot(it.slick, view)) * surroundings(reflect(-view, it.slick), open) / PI;
                let bright = light.sun * lit * gleam(it.slick, view, mix(0.28, 0.19, drop)) * mirrors(0.03, halfway);
                let flame = 0.8 * lamp_gloss(in.world, it.slick, view, mix(0.38, 0.22, drop));
                seen += it.water * ((film + flame) * shade * open + bright);
            }
            // Fluff catches light at the rim of cloth.
            let rim = pow(1.0 - toward_eye, 3.0) * it.fluff;
            seen += rim / PI * (light.sun * lit * clamp(toward_sun + 0.15, 0.0, 1.0) + around);
        }
    }
    return vec4f(through_air(seen, shown_at(in.world), away) * light.exposure, select(select(BODY, LOOSE, in.marks == FLUTTERS), in.more.y * thick, strand));
}

@fragment
fn shade_person(in: PersonVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    return person_pixel(in, front);
}

@fragment
fn shade_person_mirrored(in: PersonVaryings, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    if !in_a_mirror(in.world) {
        discard;
    }
    return person_pixel(in, front) * MIRRORED;
}
