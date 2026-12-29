// Kerbs, pavements and bridges. Their road is drawn like the one on the ground.

struct Corner {
    @location(0) position: vec3f,
    @location(1) material: u32,
    @location(2) normal: vec3f,
    @location(3) along: f32,
    @location(4) across: f32,
}

// Matches `material` in structures.rs.
const DECK = 0u;
const STONE = 1u;
const KERB_STONE = 2u;
const PAVEMENT = 3u;
const PALE = 4u;
const STEEL = 5u;
const LAMP = 6u;
const EDGE_STONE = 7u;
const BRICK_PAVEMENT = 8u;
const ORNATE_PAVEMENT = 9u;
const EARTH = 10u;
const RUBBLE = 11u;

struct Varyings {
    @builtin(position) position: vec4f,
    @location(0) world: vec3f,
    @location(1) normal: vec3f,
    @location(2) along: f32,
    @location(3) @interpolate(flat) material: u32,
    @location(4) across: f32,
}

@vertex
fn structure(corner: Corner) -> Varyings {
    return Varyings(
        frame.view_projection * vec4f(corner.position, 1.0),
        corner.position,
        corner.normal,
        corner.along,
        corner.material,
        corner.across,
    );
}

// Each shadow map is drawn as its own instance.
@vertex
fn structure_shadow(corner: Corner, @builtin(instance_index) cascade: u32) -> @builtin(position) vec4f {
    return frame.cascades[cascade].matrix * vec4f(corner.position, 1.0);
}

// Concrete is seen from the side it faces.
fn concrete(at: Place) -> Covering {
    let n = abs(at.normal);
    var spot = Spot(at.world.xz, at.dx.xz, at.dy.xz);
    if n.x > max(n.y, n.z) {
        spot = Spot(at.world.zy, at.dx.zy, at.dy.zy);
    } else if n.z > n.y {
        spot = Spot(at.world.xy, at.dx.xy, at.dy.xy);
    }
    let it = grain(CONCRETE, spot, at.away);
    var colour = it.colour;
    // Rain leaves dark streaks, and the sea a darker band above itself.
    let streaks = patches(vec2f(dot(at.world.xz, vec2f(0.7, 0.7)) / 1.3, at.world.y / 9.0));
    colour *= 0.75 + 0.35 * streaks;
    let splashed = 1.0 - smoothstep(0.5, 3.5, at.world.y - frame.sea);
    colour = mix(colour, colour * vec3f(0.42, 0.45, 0.40), splashed);
    return Covering(colour, it.height, vec3f(0.0), materials[CONCRETE].roughness);
}

@fragment
fn shade_structure(in: Varyings) -> @location(0) vec4f {
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let away = length(in.world - frame.eye);
    let view = (frame.eye - in.world) / away;
    var normal = normalize(in.normal);
    let here = Place(in.world, dx, dy, normal, away, 0.0);
    var it = Covering(vec3f(0.0), 0.0, vec3f(0.0), 0.9);
    var open = 0.55 + 0.4 * max(normal.y, 0.0);
    let material = in.material & 255u;
    // Whether rain makes it wet here. A road sees to that itself.
    var rained_on = true;
    // How broken it is, and which way it belongs to.
    let damage = f32((in.material >> 8u) & 255u) / 255.0;
    let way = in.material >> 16u;
    let spot = Spot(vec2f(in.along, in.across), dpdx(vec2f(in.along, in.across)), dpdy(vec2f(in.along, in.across)));
    switch material {
        case DECK: {
            let road = roads_at_level(in.world.xz, RIVER, in.world.y);
            it = road_surface(here, road);
            open = 0.95;
            rained_on = false;
        }
        case STEEL: {
            it = Covering(vec3f(0.36, 0.38, 0.39), 0.5, vec3f(0.0), 0.45);
        }
        case LAMP: {
            it = Covering(vec3f(0.75), 0.5, vec3f(0.0), 0.3);
        }
        case KERB_STONE, EDGE_STONE: {
            it = concrete(here);
            let p = in.world.xz;
            let fine = patches(p / 1.1 + 2.9) * 0.6 + patches(p / 0.31 + 7.7) * 0.4;
            let pixel = max(length(dx), length(dy));
            let bare = it.colour;
            let grain = clamp(bare.g / materials[CONCRETE].colour.g, 0.4, 1.4);
            it.colour = kerb_stone(in.along, pixel, f32(material == KERB_STONE), fine, way) * (0.35 + 0.65 * grain);
            // Where a corner broke off one sees the inside of it.
            let chip = damage * smoothstep(0.60, 0.72, patches(p / 0.13 + in.world.y * 5.0));
            it.colour = mix(it.colour, bare * 1.1, 0.85 * chip);
            it.colour *= 1.0 - 0.30 * damage * patches(p / 0.45 + 3.0);
            // Tyres rub along its face, and what the rain washes off the road stays there.
            let face = 1.0 - smoothstep(0.25, 0.80, normal.y);
            let rubbed = patches(vec2f(in.along * 0.8, in.world.y * 14.0)) * 0.6 + patches(vec2f(in.along * 3.1, in.world.y * 31.0)) * 0.4;
            it.colour *= 1.0 - face * mix(0.12, 0.55, smoothstep(0.35, 0.75, rubbed));
            // Here and there the water runs off through a hole in it.
            const EVERY = 11.4;
            let hole = stripe(in.along - (floor(in.along / EVERY) + 0.5) * EVERY, 0.19, pixel);
            it.colour = mix(it.colour, vec3f(0.006), smoothstep(0.55, 0.75, face) * hole);
        }
        case RUBBLE: {
            it = lay(SCREE, here);
            if normal.y > 0.7 {
                it = blended(lay(SOIL, here), it, smoothstep(0.35, 0.6, patches(in.world.xz / 0.3)));
            }
            open = 0.7;
        }
        case PAVEMENT, BRICK_PAVEMENT, ORNATE_PAVEMENT: {
            var pavement = BLOCK_PAVED;
            if material == BRICK_PAVEMENT {
                pavement = BRICK_PAVED;
            } else if material == ORNATE_PAVEMENT {
                pavement = ORNATE;
            }
            it = walkway(here, pavement, spot, damage, way);
            open = 0.9;
        }
        case EARTH: {
            it = blended(lay(SOIL, here), lay(GRASS, here), smoothstep(0.18, 0.40, patches(in.world.xz / 1.7 + 4.0)));
            // It lies in the shade of the blades.
            it.colour *= mix(0.55, 1.0, smoothstep(25.0, 80.0, away));
            // Far away one only sees the shrubs that grow on it.
            it.colour = mix(it.colour, vec3f(0.030, 0.062, 0.014), smoothstep(120.0, 220.0, away));
            open = 0.6;
        }
        default: {
            it = concrete(here);
            if material == PALE {
                it.colour = it.colour * 0.7 + vec3f(0.36, 0.36, 0.34);
            }
            if normal.y > 0.9 {
                // The rim of a deck that another road runs over belongs to that road.
                let road = roads_at_level(in.world.xz, RIVER, in.world.y);
                if road.edge < -0.05 {
                    it = road_surface(here, road);
                    open = 0.95;
                    rained_on = false;
                }
            }
        }
    }
    if rained_on && material != LAMP {
        // Stone turns darker, and water fills its pores.
        let water = water_of_rain(in.world, normal);
        it.colour *= 1.0 - 0.44 * water.x - 0.16 * water.y;
        it.roughness = mix(mix(it.roughness, 0.24, 0.9 * water.x), 0.07, water.y);
        it.bump *= (1.0 - 0.5 * water.x) * (1.0 - water.y);
    }
    let detailed = normalize(normal + it.bump);
    var lit = 0.0;
    if dot(detailed, frame.sun) > 0.0 {
        lit = sun_reaches(in.world, normal);
    }
    var sheen = 1.0;
    if sky_engine() {
        sheen -= 0.63 * smoothstep(0.22, 0.68, it.roughness);
    }
    var seen = reflected(in.world, it.colour, it.roughness, detailed, view, open, lit, sheen);
    if material == LAMP {
        // As structures.rs has it for the light of this lamp.
        seen += vec3f(1.0, 0.66, 0.30) * street_lamp(fract(in.along * 0.0193)) * 13.3 * own_light();
    }
    let clip = frame.view_projection * vec4f(in.world, 1.0);
    let screen = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
    let shine = wet_reflection(it.roughness, normal, view);
    return vec4f(through_air(seen, screen, away) * light.exposure, has_gloss(shine));
}
