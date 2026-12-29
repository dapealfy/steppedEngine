// Grass as the ground shows it: the picture of a lawn in the greens of the place, and earth
// where it wore away. Expects surfaces.wgsl, sward.wgsl, lots.wgsl and `blended` of roads.wgsl.

// How much of the sun gets down between the blades of what is being drawn, from 0 to 1. Only
// `grassy` changes it.
var<private> sun_between_blades: f32 = 1.0;

// What shows where the grass wore away: earth that feet have packed, and from close by the
// grit in it.
fn worn_earth(at: Place) -> Covering {
    var earth = lay(SOIL, at);
    earth.colour *= vec3f(2.6, 2.1, 1.7);
    if at.away > 28.0 {
        return earth;
    }
    var grit = lay(SCREE, at);
    grit.colour *= vec3f(1.25, 0.95, 0.72);
    let fine = patches(at.world.xz / 0.43 + 3.1);
    let share = smoothstep(-0.25, 0.25, fine - 0.5 + 0.5 * (grit.height - earth.height));
    return blended(earth, grit, share * (1.0 - smoothstep(18.0, 28.0, at.away)));
}

// Grass where the sward is like that. `grass` is the picture of it as it was laid there.
fn grassy(at: Place, grass: Covering, sward: Sward) -> Covering {
    var it = grass;
    it.colour = greens(grass.colour, sward);
    // The lower the sun, the less of it gets down to the roots, and the more of it the tips
    // catch, which stand up to it. Far away one sees no single blade, and what is left of
    // that is how bright all of them are together.
    let low = 1.0 - smoothstep(0.0, 0.6, frame.sun.y);
    let close = 1.0 - smoothstep(5.0, 16.0, at.away);
    let tips = mix(0.5, smoothstep(0.35, 0.85, grass.height), close);
    sun_between_blades = mix(mix(0.92, 0.70, low), smoothstep(0.6 * low - 0.25, 0.6 * low + 0.3, grass.height), close);
    it.bump += vec3f(frame.sun.x, 0.0, frame.sun.z) * (low * (0.35 + 0.75 * tips));
    // The longest blades hold out where the rest is gone.
    let gone = (sward.bare - 0.5) * 2.2 + (0.5 - grass.height) * 0.8;
    if gone > -0.2 {
        let share = smoothstep(-0.2, 0.2, gone);
        it = blended(it, worn_earth(at), share);
        sun_between_blades = mix(sun_between_blades, 1.0, share);
    }
    return it;
}

// A material as it lies on open land: grass with all that wears it down. `walked` is how much
// people walk there, from 0 to 1.
fn laid(kind: u32, at: Place, walked: f32) -> Covering {
    let it = lay(kind, at);
    if kind != GRASS {
        return it;
    }
    return grassy(at, it, sward_at(at.world.xz, walked, 0.0));
}

// What grows on land that nobody farms: what the materials of the scene say, and in parks a
// lawn. `to_road` is how far it is to the nearest road or path, in metres.
fn grown(at: Place, to_road: f32) -> Covering {
    let near = lots_at(at.world.xz);
    let walked = walked_beside(min(near.room, to_road));
    if near.lawn <= 0.0 {
        return covering(at, walked);
    }
    let lawn = grassy(at, lay(GRASS, at), sward_at(at.world.xz, walked, 1.0));
    if near.lawn >= 1.0 {
        return lawn;
    }
    return blended(covering(at, walked), lawn, near.lawn);
}
