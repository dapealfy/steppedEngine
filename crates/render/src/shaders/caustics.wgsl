// The nets of light that ripples throw onto the ground below them. A grid of
// rays goes down from the surface. Where its squares get smaller, the light
// gathers. The picture repeats like the smallest square of wind waves. Matches
// caustics.rs.

@group(0) @binding(0) var wave_leaning: texture_2d_array<f32>;
@group(0) @binding(1) var wave_sampler: sampler;

// Cells of the grid across the picture, and more around it, whose light may
// still fall into it.
const ACROSS = 128u;
const AROUND = 10u;
// How wide the picture is, in metres. Matches SIZES in waves.rs.
const SIZE = 5.3;

struct Ray {
    @builtin(position) position: vec4f,
    // Where it went through the surface, in pixels of the picture.
    @location(0) began: vec2f,
    @location(1) @interpolate(flat) deep: u32,
}

@vertex
fn ray(@builtin(vertex_index) index: u32, @builtin(instance_index) deep: u32) -> Ray {
    // Corners of cells in a row. One more than cells.
    const ROW = ACROSS + 2u * AROUND + 1u;
    let at = (vec2f(vec2u(index % ROW, index / ROW)) - f32(AROUND)) / f32(ACROSS);
    // The finest ripples would only blur the light.
    let slope = textureSampleLevel(wave_leaning, wave_sampler, at, 2, 1.0).xy;
    // Water bends light by a quarter of how much its surface leans.
    let depth = select(0.75, 2.8, deep == 1u);
    let lands = at - slope * (0.25 * depth / SIZE);
    return Ray(vec4f(lands * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), at * 256.0, deep);
}

// How much of the surface sends its light to this pixel. All squares that end
// up there are added.
@fragment
fn gathered(in: Ray) -> @location(0) vec4f {
    let across = dpdx(in.began);
    let down = dpdy(in.began);
    let light = min(abs(across.x * down.y - across.y * down.x), 12.0);
    return select(vec4f(light, 0.0, 0.0, 0.0), vec4f(0.0, light, 0.0, 0.0), in.deep == 1u);
}
