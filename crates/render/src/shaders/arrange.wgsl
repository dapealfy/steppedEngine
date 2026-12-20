// Puts what has grown in order, so that each version of each model is drawn
// with a single call. Follows grow.wgsl, whose declarations it shares.

struct Order {
    // Where each list begins, and how far it has been filled.
    starts: array<u32, VIEWS * MODELS * VERSIONS>,
    filled: array<atomic<u32>, VIEWS * MODELS * VERSIONS>,
}

@group(0) @binding(0) var<uniform> growth: Growth;
@group(0) @binding(1) var<storage, read> versions: array<Version>;
@group(0) @binding(2) var<storage, read_write> counters: Counters;
@group(0) @binding(3) var<storage, read_write> order: Order;
// For each view: the solid parts of all versions, then the parts with holes,
// then the pictures from all sides.
@group(0) @binding(4) var<storage, read_write> draws: array<Draw>;
// How many groups `sort` needs.
@group(0) @binding(5) var<storage, read_write> groups: array<u32, 3>;

@compute @workgroup_size(1)
fn arrange() {
    var start = 0u;
    for (var view = 0u; view < VIEWS; view++) {
        let first = view * MODELS * 7u;
        for (var model = 0u; model < growth.models; model++) {
            for (var i = 0u; i < VERSIONS; i++) {
                let list = (view * MODELS + model) * VERSIONS + i;
                let count = atomicLoad(&counters.lists[list]);
                order.starts[list] = start;
                atomicStore(&order.filled[list], 0u);
                if i == SHEET {
                    draws[first + MODELS * 6u + model] = Draw(6u, count, growth.square, 0, start);
                } else {
                    let it = versions[model * 3u + i];
                    let at = first + model * 3u + i;
                    draws[at] = Draw(it.solid_count, count, it.solid_first, it.corner, start);
                    draws[at + MODELS * 3u] = Draw(it.cutout_count, count, it.cutout_first, it.corner, start);
                }
                start += count;
            }
        }
    }
    groups[0] = (min(atomicLoad(&counters.uses), growth.most_uses) + 63u) / 64u;
    groups[1] = 1u;
    groups[2] = 1u;
}

@group(0) @binding(6) var<storage, read> uses: array<Use>;
@group(0) @binding(7) var<storage, read_write> sorted: array<u32>;

@compute @workgroup_size(64)
fn sort(@builtin(global_invocation_id) id: vec3u) {
    if id.x >= min(atomicLoad(&counters.uses), growth.most_uses) {
        return;
    }
    let it = uses[id.x];
    sorted[order.starts[it.list] + atomicAdd(&order.filled[it.list], 1u)] = it.instance;
}
