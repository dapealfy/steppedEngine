// What grow.wgsl and arrange.wgsl have in common. Matches plants.rs.

struct Rule {
    by: u32,
    invert: u32,
    low: f32,
    high: f32,
    fade: f32,
    size: f32,
    pad: vec2f,
}

struct Planting {
    // The ground is cut into squares this wide, with room for one plant each.
    cell: f32,
    seed: u32,
    // Where its models begin in `choices`, and how many there are.
    choices: u32,
    count: u32,
    smallest: f32,
    largest: f32,
    lean: f32,
    sink: f32,
    rules: u32,
    // Where the tiles of its painted map begin in `places`.
    painted: u32,
    // Further away than this nothing of it is shown.
    reach: f32,
    // It does not grow below this height.
    lowest: f32,
    // How much of the ground the crowns of its trees cover, where all of them grow.
    crowns: f32,
    // Rice, palms, or anything else: see below.
    habit: u32,
    // Not a vector, because those begin at multiples of 16 bytes.
    pad_b: f32,
    pad_c: f32,
    mask: array<Rule, 4>,
}

// It grows in paddies, or it may stand on the tracks between them.
const RICE = 1u;
const SLENDER = 2u;

struct Model {
    // The ball around it.
    centre: vec3f,
    radius: f32,
    height: f32,
    // Layer of the pictures that stand in for it far away, or -1.
    sheet: f32,
    // The ball that is in those pictures.
    sheet_radius: f32,
    // How many versions it has, from fine to coarse.
    versions: u32,
    sheet_centre: vec3f,
    // Further away than this it is not shown, in metres at its usual size.
    reach: f32,
    // How many pixels high it has to be for each version.
    needs: vec4f,
    // The version for each class of shadow maps, or 9 for none.
    shadows: vec4u,
    // For a tuft of grass: how many blades it has, how long the longest are, how far from its
    // middle they stand, and how far they lie down. See blades.wgsl.
    blades: vec4f,
}

struct Version {
    corner: i32,
    solid_first: u32,
    solid_count: u32,
    cutout_first: u32,
    cutout_count: u32,
}

// A model, and up to which random number it is chosen.
struct Choice {
    until: f32,
    model: u32,
}

// A square of 16 by 16 cells.
struct Tile {
    x: i32,
    z: i32,
    planting: u32,
    // One bit for each view that can see it.
    views: u32,
}

struct Instance {
    position: vec3f,
    scale: f32,
    // How it is turned, as a quaternion.
    turn: vec4f,
    model: u32,
    // Random numbers for its colour and its swing in the wind.
    tone: f32,
    phase: f32,
    // For what stands somewhere by hand how far away it ends, see `place`. In what is drawn how fast
    // the wind is there and how many pixels high it is, as two halves of a number.
    more: f32,
}

struct Use {
    instance: u32,
    list: u32,
}

struct Draw {
    index_count: u32,
    instance_count: u32,
    first_index: u32,
    base_vertex: i32,
    first_instance: u32,
}

const VIEWS = 5u;
const MODELS = 96u;
// Three versions, and the pictures from all sides.
const VERSIONS = 4u;
const SHEET = 3u;
const NONE = 9u;

struct Growth {
    // For the camera and each shadow map, the sides of what it sees.
    sides: array<array<vec4f, 6>, VIEWS>,
    // Pixels that a metre covers one metre ahead.
    pixels: f32,
    models: u32,
    objects: u32,
    // How many tiles a painted map has along each side, and its samples for
    // each sample of the terrain.
    map_tiles: u32,
    map_step: u32,
    most_instances: u32,
    most_uses: u32,
    // The first index of the square that shows a picture.
    square: u32,
    plantings: u32,
    // The first model of the turf that lawns are made of, and how many there are.
    turf: u32,
    turves: u32,
    // Like `pixels`, at the size that the picture usually has.
    usual: f32,
    // For each shadow map which class it is: how wide its texels are.
    classes: vec4u,
}

struct Counters {
    instances: atomic<u32>,
    uses: atomic<u32>,
    pad: vec2u,
    lists: array<atomic<u32>, VIEWS * MODELS * VERSIONS>,
}

