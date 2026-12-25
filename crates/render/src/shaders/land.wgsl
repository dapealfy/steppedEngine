// Halves the map of the land from above. Its colours are averaged. Of the
// heights the highest count most, or ridges would sink into the ground.

@group(0) @binding(0) var finer: texture_2d<f32>;
@group(0) @binding(1) var coarser: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn halve(@builtin(global_invocation_id) id: vec3u) {
    var sum = vec4f(0.0);
    var most = -1e4;
    for (var i = 0u; i < 4u; i++) {
        let it = textureLoad(finer, id.xy * 2u + vec2u(i & 1u, i >> 1u), 0);
        sum += 0.25 * it;
        most = max(most, it.a);
    }
    textureStore(coarser, id.xy, vec4f(sum.rgb, mix(sum.a, most, 0.6)));
}
