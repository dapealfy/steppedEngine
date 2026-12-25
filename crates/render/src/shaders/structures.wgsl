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
    // How broken it is.
    let damage = f32((in.material >> 8u) & 255u) / 255.0;
    switch material {
        case DECK: {
            let road = roads_at_level(in.world.xz, RIVER, in.world.y);
            it = road_surface(here, road);
            open = 0.95;
        }
        case STEEL: {
            it = Covering(vec3f(0.36, 0.38, 0.39), 0.5, vec3f(0.0), 0.45);
        }
        case LAMP: {
            it = Covering(vec3f(0.75), 0.5, vec3f(0.0), 0.3);
        }
        case KERB_STONE: {
            it = concrete(here);
            let fine = patches(in.world.xz / 1.1 + 2.9);
            let pixel = max(length(dx), length(dy));
            let bare = it.colour;
            it.colour = kerb_paint(in.along, pixel, 0.4 + 0.8 * damage, fine) * (0.85 + 0.3 * it.height);
            // Where a corner broke off one sees the concrete, and dirt lies at its foot.
            let chip = damage * smoothstep(0.60, 0.72, patches(in.world.xz / 0.13 + in.world.y * 5.0));
            it.colour = mix(it.colour, bare * 1.1, 0.85 * chip);
            it.colour *= 1.0 - 0.30 * damage * patches(in.world.xz / 0.45 + 3.0);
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
            it = walkway(here, pavement, vec2f(in.along, in.across), damage, 7u);
            open = 0.9;
        }
        case EDGE_STONE: {
            it = concrete(here);
            it.colour *= 0.42 + 0.25 * patches(in.world.xz / 1.1 + 2.9);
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
                }
            }
        }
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
    return vec4f(through_air(seen, screen, away) * light.exposure, 1.0 + select(0.0, shine, sky_engine()));
}
