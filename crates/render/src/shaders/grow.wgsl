// Grows plants and rocks from rules, every frame anew, wherever the camera or a
// shadow map looks. Nothing is stored, so a whole island of forest takes no
// memory, and it grows back the same.
//
// Three steps: `grow` finds out what there is and how finely each has to be
// drawn, `arrange` works out how many of each version there are, and `sort`
// puts them in order, so that all of one version are drawn with a single call.

@group(1) @binding(0) var heights: texture_2d<f32>;
@group(1) @binding(1) var surface: texture_2d<f32>;
@group(1) @binding(2) var surface_sampler: sampler;
// Height of the water in lakes, and far below everything elsewhere.
@group(1) @binding(3) var lakes: texture_2d<f32>;
@group(1) @binding(4) var pages: texture_2d_array<f32>;
@group(1) @binding(5) var<storage, read> pieces: array<Piece>;
@group(1) @binding(6) var<storage, read> road_tiles: array<u32>;
@group(1) @binding(7) var<storage, read> falls: array<Fall>;
// Flow, wear and sediment that erosion left behind, with mip levels.
@group(1) @binding(8) var erosion: texture_2d<f32>;
// How far every place is from the nearest lot of a town. See lots.wgsl.
@group(1) @binding(9) var town_map: texture_2d<f32>;
// How far the rules of the rice accept every place. See `fields` below.
@group(1) @binding(10) var field_map: texture_2d<f32>;

@group(2) @binding(0) var<uniform> growth: Growth;
@group(2) @binding(1) var<storage, read> plantings: array<Planting>;
@group(2) @binding(2) var<uniform> models: array<Model, MODELS>;
@group(2) @binding(3) var<storage, read> tiles: array<Tile>;
@group(2) @binding(4) var<storage, read> choices: array<Choice>;
@group(2) @binding(5) var<storage, read> places: array<u32>;
@group(2) @binding(6) var<storage, read> objects: array<Instance>;
@group(2) @binding(7) var<storage, read_write> instances: array<Instance>;
@group(2) @binding(8) var<storage, read_write> uses: array<Use>;
@group(2) @binding(9) var<storage, read_write> counters: Counters;

// A tree that somebody has knocked over in Play: where it grows, east and south, and how
// it is turned around that place. Matches felled.rs.
struct Lying {
    place: vec2f,
    pad: vec2f,
    tip: vec4f,
}

// All of them are within `reach` of a place.
struct Felled {
    around: vec2f,
    reach: f32,
    count: u32,
    trees: array<Lying, 64>,
}

@group(2) @binding(10) var<uniform> felled: Felled;

fn height_sample(at: vec2i) -> f32 {
    let last = vec2i(textureDimensions(heights)) - 1;
    return textureLoad(heights, clamp(at, vec2i(0), last), 0).r;
}

fn spline(t: f32) -> vec4f {
    let t2 = t * t;
    let t3 = t2 * t;
    return 0.5 * vec4f(
        -t3 + 2.0 * t2 - t,
        3.0 * t3 - 5.0 * t2 + 2.0,
        -3.0 * t3 + 4.0 * t2 + t,
        t3 - t2,
    );
}

// The same smooth curve that the ground follows up close.
fn exact_height(p: vec2f) -> f32 {
    let at = (p + frame.half_size) / frame.spacing;
    let cell = vec2i(floor(at));
    let across = spline(fract(at.x));
    let down = spline(fract(at.y));
    var total = 0.0;
    for (var y = 0; y < 4; y++) {
        let row = vec4f(
            height_sample(cell + vec2i(-1, y - 1)),
            height_sample(cell + vec2i(0, y - 1)),
            height_sample(cell + vec2i(1, y - 1)),
            height_sample(cell + vec2i(2, y - 1)),
        );
        total += down[y] * dot(across, row);
    }
    // Between the four samples around it, as `HeightField::height`.
    let a = height_sample(cell);
    let b = height_sample(cell + vec2i(1, 0));
    let c = height_sample(cell + vec2i(0, 1));
    let d = height_sample(cell + vec2i(1, 1));
    return clamp(total, min(min(a, b), min(c, d)), max(max(a, b), max(c, d)));
}

fn painted(first: u32, p: vec2f) -> f32 {
    const TILE = 128u;
    const ACROSS = 8u;
    let at = vec2u(round((p + frame.half_size) / frame.spacing)) * growth.map_step;
    let tile = at / TILE;
    let place = places[first + tile.y * growth.map_tiles + tile.x];
    if place == 0u {
        return 0.0;
    }
    let corner = vec2u(place % ACROSS, place / ACROSS % ACROSS) * TILE;
    return clamp(textureLoad(pages, corner + at % TILE, place / (ACROSS * ACROSS), 0).r, 0.0, 1.0);
}

// How far the rules of the rice accept a place, and the most of that around it.
fn field_shares(p: vec2f) -> vec2f {
    return textureSampleLevel(field_map, surface_sampler, p / (2.0 * frame.half_size) + 0.5, 0.0).rg;
}

fn has_fields() -> bool {
    return textureDimensions(field_map).x > 1u;
}

// How far the rules of a planting accept a place.
fn accepted(planting: u32, p: vec2f, height: f32, uv: vec2f) -> f32 {
    var weight = 1.0;
    for (var i = 0u; i < plantings[planting].rules; i++) {
        let rule = plantings[planting].mask[i];
        var inside = 0.0;
        if rule.by == 4u {
            inside = painted(plantings[planting].painted, p);
        } else {
            var value = height;
            if rule.by == 1u {
                // Over some metres, so that single steps do not matter.
                let level = max(log2(8.0 / frame.spacing), 0.0);
                value = degrees(atan(length(textureSampleLevel(surface, surface_sampler, uv, level).xy)));
            } else if rule.by == 2u {
                value = textureSampleLevel(surface, surface_sampler, uv, 0.0).z;
            } else if rule.by == 3u {
                value = bumps(p / rule.size, 4.0, plantings[planting].seed + 303u);
            } else if rule.by >= 5u && rule.by <= 8u {
                // The erosion maps have texels on the same places as the heights, fewer.
                let side = f32(textureDimensions(erosion).x);
                let along = (p + frame.half_size) / (2.0 * frame.half_size);
                let on_map = (along * (side - 1.0) + 0.5) / side;
                let traces = textureSampleLevel(erosion, surface_sampler, on_map, 0.0);
                value = traces[rule.by - 5u];
                if rule.by == 8u {
                    // Moisture, as splat.wgsl works it out for materials.
                    let around = textureSampleLevel(erosion, surface_sampler, on_map, 2.0).x;
                    let shade = 1.0 - textureSampleLevel(surface, surface_sampler, uv, 0.0).w;
                    let sea = select(frame.sea, 0.0, frame.sea < -1e5);
                    value = 1.25 * max(traces.x, around) + 0.8 * shade - 0.1;
                    value = clamp(max(value, 1.0 - smoothstep(0.5, 4.0, height - sea)), 0.0, 1.0);
                }
            } else if rule.by == 9u {
                value = height - select(frame.sea, 0.0, frame.sea < -1e5);
            }
            let fade = max(rule.fade, 1e-3);
            inside = smoothstep(rule.low - fade, rule.low, value)
                * (1.0 - smoothstep(rule.high, rule.high + fade, value));
        }
        weight *= select(inside, 1.0 - inside, rule.invert != 0u);
        if weight <= 0.0 {
            return 0.0;
        }
    }
    return weight;
}

fn turned(q: vec4f, v: vec3f) -> vec3f {
    return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

// Adds something to every view that sees it. A tree that was knocked over lies where
// it stood.
fn show(grown: Instance, views: u32) {
    var it = grown;
    var air = wind_at(it.position.xz);
    if felled.count > 0u && distance(it.position.xz, felled.around) < felled.reach {
        for (var i = 0u; i < felled.count; i++) {
            let away = it.position.xz - felled.trees[i].place;
            if dot(away, away) < 1e-4 {
                let tip = felled.trees[i].tip;
                it.turn = vec4f(
                    tip.w * it.turn.xyz + it.turn.w * tip.xyz + cross(tip.xyz, it.turn.xyz),
                    tip.w * it.turn.w - dot(tip.xyz, it.turn.xyz),
                );
                // Close to the ground there is not much of it.
                air *= 0.3;
                break;
            }
        }
    }
    let model = models[it.model];
    let middle = it.position + turned(it.turn, model.centre) * it.scale;
    let radius = model.radius * it.scale;
    let away = max(distance(middle, frame.eye) - radius * 0.5, 0.1);
    // While the picture is drawn smaller for a moment, trees look as usual, or all of them would change
    // at once. Grass gets thinner, because it is what costs the most.
    let pixels = model.height * it.scale / away * select(growth.usual, growth.pixels, model.blades.x > 0.0);
    var index = 0xffffffffu;
    for (var view = 0u; view < VIEWS; view++) {
        if ((views >> view) & 1u) == 0u {
            continue;
        }
        var seen = true;
        for (var side = 0; side < 6; side++) {
            seen = seen && dot(growth.sides[view][side], vec4f(middle, 1.0)) > -radius;
        }
        if !seen {
            continue;
        }
        var version = 0u;
        if view == 0u {
            while version < model.versions && pixels < model.needs[version] {
                version++;
            }
            if version == model.versions {
                version = select(model.versions - 1u, SHEET, model.sheet >= 0.0);
            }
        } else {
            let class_of_map = growth.classes[view - 1u];
            version = model.shadows[class_of_map];
            if version == NONE {
                continue;
            }
            // Where one can tell leaf from leaf, each has to be shaded by those in
            // front of it, so the tree that throws the shadow is the one that is seen.
            if class_of_map == 0u && version == 1u {
                version = u32(pixels < model.needs[0]) + u32(pixels < model.needs[1]);
            }
        }
        if index == 0xffffffffu {
            index = atomicAdd(&counters.instances, 1u);
            if index >= growth.most_instances {
                return;
            }
            var kept = it;
            // All corners of a plant ask how the wind is there, so that is worked out once. And the
            // fewer pixels a tuft is high, the fewer of its blades blades.wgsl draws.
            kept.more = bitcast<f32>(pack2x16float(vec2f(air, min(pixels, 6e4))));
            instances[index] = kept;
        }
        let list = (view * MODELS + it.model) * VERSIONS + version;
        let slot = atomicAdd(&counters.uses, 1u);
        if slot < growth.most_uses {
            uses[slot] = Use(index | (view << 28u), list);
            atomicAdd(&counters.lists[list], 1u);
        }
    }
}

// How far a plant can stand outside its own square, in squares. Matches plants.rs.
const STRAY = 0.32;

// What a tuft of grass has in the place of a tone: before the point how dry the sward is and
// how long its blades get, both in sixteen steps, and behind it which of its greens it
// has. blades.wgsl takes that apart again.
fn tone_of(sward: Sward, long: f32) -> f32 {
    return floor(sward.dry * 15.99) + 16.0 * floor(clamp(long, 0.0, 1.0) * 15.99) + 0.999 * sward.tone;
}

@compute @workgroup_size(16, 16)
fn grow(@builtin(workgroup_id) group: vec3u, @builtin(local_invocation_id) local: vec3u) {
    let tile = tiles[group.x];
    let it = plantings[tile.planting];
    // The lowest bits are one for each view. Export supplies a sampling stride
    // instead, visiting one original candidate per block on very dense layers.
    let stride = i32(tile.views >> VIEWS);
    var cell = vec2i(tile.x, tile.z) * 16 + vec2i(local.xy);
    if stride > 1 {
        let offset = scramble(bitcast<vec2u>(cell) + vec2u(it.seed)) % vec2u(u32(stride));
        cell = cell * stride + vec2i(offset);
    }
    let first = scramble(bitcast<vec2u>(cell) + vec2u(it.seed * 7919u, it.seed * 104729u));
    let second = scramble(first);
    let third = scramble(second);
    let place = unit(first);
    let luck = unit(second);
    let more = unit(third);

    // They stray into the squares around their own, or they would stand in rows.
    var p = (vec2f(cell) + 0.5 + (place - 0.5) * (1.0 + 2.0 * STRAY)) * it.cell;
    if any(abs(p) >= vec2f(frame.half_size)) {
        return;
    }
    let uv = (p + frame.half_size + 0.5 * frame.spacing) / (2.0 * frame.half_size + frame.spacing);
    let nearest = vec2i(round((p + frame.half_size) / frame.spacing));
    let rough_height = height_sample(nearest);
    if rough_height < it.lowest {
        return;
    }
    let away = select(distance(vec3f(p.x, rough_height, p.y), frame.eye), 0.0, stride > 0);
    var chosen = 0u;
    for (var i = 0u; i < it.count; i++) {
        let choice = choices[it.choices + i];
        chosen = choice.model;
        if more.x < choice.until {
            break;
        }
    }
    let odds = unit(scramble(third));
    var size = mix(it.smallest, it.largest, odds.x);
    // In parks somebody mows the grass, and nothing else comes up by itself.
    let town = lots_at(p);
    if town.lawn > 0.5 {
        if it.habit == RICE || models[chosen].height > 0.6 || growth.turves == 0u {
            return;
        }
        chosen = growth.turf + u32(fract(more.x * 7.0) * f32(growth.turves));
        size = mix(0.95, 1.45, odds.x);
    }
    if it.habit == RICE {
        // The furthest that any of it is seen.
        if away > models[choices[it.choices + it.count - 1u].model].reach * it.largest {
            return;
        }
        let plot = field_at(p);
        // Fields that were just flooded or harvested have nothing standing in them.
        if plot.ripe < 0.09 || plot.ripe > 1.07 || plot.edge < plot.bank + 0.22 || !farmed(plot) {
            return;
        }
        // It stands in rows.
        let row = (floor(plot.across / ROW) + 0.5) * ROW;
        p += right_of(plot.rows) * (row - plot.across + (place.y - 0.5) * 0.05);
        // Young, lush or ripe, with two forms of each.
        let age = u32(plot.ripe > 0.34) + u32(plot.ripe > 0.84);
        chosen = choices[it.choices + min(age * 2u + u32(more.x > 0.5), it.count - 1u)].model;
    }
    // Towards the end of their reach plants get rare and small instead of vanishing.
    let reach = models[chosen].reach * size;
    let left = 1.0 - smoothstep(0.6 * reach, reach, away);
    if luck.y >= left {
        return;
    }
    if it.habit != RICE && luck.x >= accepted(tile.planting, p, rough_height, uv) {
        return;
    }
    // Nothing stands on roads. Trees keep more distance than grass, and only what
    // is low grows below bridges.
    let model = models[chosen];
    let tall = model.height * size;
    let beside = min(max(0.11 * tall, 0.6 * min(model.radius * size, 2.0)), 3.2);
    let room = room_beside_roads(p, pavement_back(town));
    if room.x < beside * (0.6 + 0.8 * odds.x) || (tall > 1.5 && room.y < beside + 1.0) {
        return;
    }
    if room.y < 0.8 && rough_height + tall > room.z - 1.4 {
        return;
    }
    // Nor does anything wild grow on somebody's land, or right in front of a door.
    let lots = town.room;
    if lots < 0.25 || (tall > 1.5 && lots < 1.2 + 0.45 * min(model.radius * size, 6.0)) || (tall > 0.25 && lots < 1.0) {
        return;
    }
    if it.habit == RICE && lots < 2.6 {
        return;
    }
    // Grass follows the sward: none where it is bare, short where people walk or mow, and
    // the long kind only where the rest is long as well.
    var tone = odds.y;
    if model.blades.x > 0.0 {
        let walked = walked_beside(min(lots, room.x));
        let sward = sward_at(p, walked, town.lawn);
        let chance = fract(vec2f(37.0, 91.0) * odds.x);
        let bare = max(sward.bare, packed_between(p, lots, town.urban) * (1.0 - 0.7 * town.lawn));
        if chance.x < bare || (model.height > 0.6 && chance.y > 0.1 + 0.9 * sward.long) {
            return;
        }
        // A lawn is mown, and whatever people walk on stays short.
        let long = mix(mix(0.25, 1.0, sward.long), 0.5, town.lawn) * (1.0 - 0.5 * sward.bare) * (1.0 - 0.4 * walked);
        tone = tone_of(sward, long);
    }
    if it.habit != RICE && has_fields() && field_shares(p).g > 0.05 {
        // Between paddies only grass grows, on their banks, and a palm here and
        // there beside the tracks.
        let plot = field_at(p);
        // On the bank that one can walk on there is only grass, and not everywhere.
        if raised(p) > 0.1 && (tall > 0.7 || kept_free(p, odds.x)) {
            return;
        }
        if farmed(plot) {
            let tracks = it.habit == SLENDER && plot.bank > 1.0 && plot.bank < 2.0 && plot.edge > 0.75 && odds.y < 0.5;
            let low = tall < 0.7 && (plot.bank < 1.0 || plot.edge > 0.5);
            if plot.edge > plot.bank * 1.1 || !(low || tracks) {
                return;
            }
        }
    }
    // Nothing grows in the pool below a waterfall, nor where its water falls.
    for (var i = 0u; i < arrayLength(&falls); i++) {
        let fall = falls[i];
        let along = dot(p - fall.lip, fall.ahead);
        let side = abs(dot(p - fall.lip, right_of(fall.ahead)));
        let below = along > -1.0 && along < fall.reach + 0.6 * fall.pool && side < 0.5 * fall.width + 1.5;
        if distance(p, pool_middle(fall)) < fall.pool + 0.5 || below {
            return;
        }
        // Nothing tall stands in the gorge, where it would hide the falls.
        let gorge = along > -6.0 && along < fall.reach + 2.0 * fall.pool && side < fall.pool + 4.0;
        if gorge && tall > 1.2 {
            return;
        }
    }
    let height = terraced(p, exact_height(p), 0.25, false).y + raised(p);
    // Nothing grows in water that is deeper than a step.
    let water = textureLoad(lakes, vec2i(uv * vec2f(textureDimensions(lakes))), 0).r;
    if height < water - 0.1 {
        return;
    }

    let rise = textureSampleLevel(surface, surface_sampler, uv, 0.0).xy;
    let up = normalize(vec3f(-rise.x * it.lean, 1.0, -rise.y * it.lean));
    // First around the vertical, then tipped over to the side.
    let half_turn = more.y * 3.14159265;
    let spin = vec4f(0.0, sin(half_turn), 0.0, cos(half_turn));
    let tip = normalize(vec4f(up.z, 0.0, -up.x, 1.0 + up.y));
    let turn = vec4f(
        tip.w * spin.xyz + spin.w * tip.xyz + cross(tip.xyz, spin.xyz),
        tip.w * spin.w - dot(tip.xyz, spin.xyz),
    );
    if stride > 0 {
        // Each batch has room for one plant per invocation, before view culling.
        let index = atomicAdd(&counters.instances, 1u);
        instances[index] = Instance(vec3f(p.x, height, p.y) - up * it.sink, size, turn, chosen, odds.y, place.x, 0.0);
        return;
    }
    let shown = size * smoothstep(0.0, 0.2, left - luck.y);
    let position = vec3f(p.x, height, p.y) - up * it.sink;
    show(Instance(position, shown, turn, chosen, tone, place.x, 0.0), tile.views);
}

// Adds what was placed by hand.
@compute @workgroup_size(64)
fn place(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= growth.objects {
        return;
    }
    var it = objects[id.x];
    if it.more > 0.0 {
        // What grows in gardens ends as far away as what grows wild.
        let reach = models[it.model].reach * it.scale * it.more;
        let left = 1.0 - smoothstep(0.75 * reach, reach, distance(it.position, frame.eye));
        if left <= 0.0 {
            return;
        }
        it.scale *= left;
    }
    if models[it.model].blades.x > 0.0 {
        it.tone = tone_of(sward_at(it.position.xz, 0.0, 1.0), 0.7);
    }
    show(it, (1u << VIEWS) - 1u);
}

// Finds out how much of the world suits each planting, in thousandths of the
// places that it looks at.
@compute @workgroup_size(8, 8)
fn census(@builtin(global_invocation_id) id: vec3u) {
    const PLACES = 512.0;
    let p = ((vec2f(id.xy) + 0.5) / PLACES - 0.5) * 2.0 * frame.half_size;
    let uv = (p + frame.half_size + 0.5 * frame.spacing) / (2.0 * frame.half_size + frame.spacing);
    let height = height_sample(vec2i(round((p + frame.half_size) / frame.spacing)));
    let water = textureLoad(lakes, vec2i(uv * vec2f(textureDimensions(lakes))), 0).r;
    if height < water - 0.1 {
        return;
    }
    for (var i = 0u; i < growth.plantings; i++) {
        if height >= plantings[i].lowest {
            atomicAdd(&counters.lists[i], u32(accepted(i, p, height, uv) * 1000.0));
        }
    }
}

// How far the rules of the rice accept every place of the world.
@compute @workgroup_size(8, 8)
fn fields(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(cover_map));
    if any(vec2f(id.xy) >= size) {
        return;
    }
    let p = ((vec2f(id.xy) + 0.5) / size - 0.5) * 2.0 * frame.half_size;
    let uv = (p + frame.half_size + 0.5 * frame.spacing) / (2.0 * frame.half_size + frame.spacing);
    let height = height_sample(vec2i(round((p + frame.half_size) / frame.spacing)));
    let water = textureLoad(lakes, vec2i(uv * vec2f(textureDimensions(lakes))), 0).r;
    var share = 0.0;
    if height > water + 0.4 {
        let town = lots_at(p);
        share = tillable(p) * smoothstep(-1.0, 4.0, town.room) * (1.0 - town.lawn);
    }
    // Plots reach further than the places that decide about them.
    var around = share;
    for (var i = 0; i < 8; i++) {
        let way = f32(i) * 0.7853982;
        around = max(around, tillable(p + vec2f(cos(way), sin(way)) * 30.0));
    }
    textureStore(cover_map, id.xy, vec4f(share, around, 0.0, 1.0));
}

// Which squares of the world a farmed plot reaches into. The ground is drawn much
// faster where there are none. See kinds.rs.
@compute @workgroup_size(8, 8)
fn tilled(@builtin(global_invocation_id) id: vec3u) {
    // Looks a little beyond the square, because the corner of a plot could lie
    // between two of the places it looks at.
    const LOOKS = 8;
    const BEYOND = 3.5;
    let size = textureDimensions(cover_map);
    if any(id.xy >= size) {
        return;
    }
    let wide = 2.0 * frame.half_size / f32(size.x);
    let middle = (vec2f(id.xy) + 0.5) * wide - frame.half_size;
    var around = 0.0;
    for (var i = 0; i < 9; i++) {
        let to = vec2f(vec2i(i % 3, i / 3) - 1);
        around = max(around, field_shares(middle + to * max(wide, 0.5 * wide + BEYOND)).g);
    }
    var found = 0.0;
    if around > 0.05 {
        for (var i = 0; i < LOOKS * LOOKS && found == 0.0; i++) {
            let at = vec2f(vec2i(i % LOOKS, i / LOOKS)) / f32(LOOKS - 1) - 0.5;
            let p = middle + at * (wide + 2.0 * BEYOND);
            if field_shares(p).g > 0.05 && farmed(field_at(p)) {
                found = 1.0;
            }
        }
    }
    textureStore(cover_map, id.xy, vec4f(found));
}

// How far the rules of any rice accept a place.
fn tillable(p: vec2f) -> f32 {
    let uv = (p + frame.half_size + 0.5 * frame.spacing) / (2.0 * frame.half_size + frame.spacing);
    let height = height_sample(vec2i(round((p + frame.half_size) / frame.spacing)));
    var share = 0.0;
    for (var i = 0u; i < growth.plantings; i++) {
        if plantings[i].habit == RICE && height >= plantings[i].lowest {
            share = max(share, accepted(i, p, height, uv));
        }
    }
    return share;
}

// How much of the ground lies below trees, for the whole world. The ground is
// darker there and covered with leaves, and far away it looks like their crowns.
@group(3) @binding(0) var cover_map: texture_storage_2d<rgba8unorm, write>;

@compute @workgroup_size(8, 8)
fn cover(@builtin(global_invocation_id) id: vec3u) {
    let size = vec2f(textureDimensions(cover_map));
    if any(vec2f(id.xy) >= size) {
        return;
    }
    let p = ((vec2f(id.xy) + 0.5) / size - 0.5) * 2.0 * frame.half_size;
    let uv = (p + frame.half_size + 0.5 * frame.spacing) / (2.0 * frame.half_size + frame.spacing);
    let height = height_sample(vec2i(round((p + frame.half_size) / frame.spacing)));
    var crowns = 0.0;
    for (var i = 0u; i < growth.plantings; i++) {
        if plantings[i].crowns > 0.0 && height >= plantings[i].lowest {
            crowns += plantings[i].crowns * accepted(i, p, height, uv);
        }
    }
    let town = lots_at(p);
    crowns *= smoothstep(1.5, 5.0, town.room) * (1.0 - town.lawn);
    if crowns > 0.0 && has_fields() && farmed(field_at(p)) {
        crowns = 0.0;
    }
    textureStore(cover_map, id.xy, vec4f(1.0 - exp(-crowns), 0.0, 0.0, 1.0));
}
