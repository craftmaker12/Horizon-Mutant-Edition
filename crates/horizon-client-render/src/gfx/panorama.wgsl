// CubeMap's position-only cube and panorama.vsh/fsh: sample its untransformed
// direction, with Horizon's living title painting on top.
struct Projection {
    view_proj: mat4x4<f32>,
    // Seconds, parallax x and y (-0.5..0.5), dive into the chasm (0..1).
    fx: vec4<f32>,
}
@group(0) @binding(0) var<uniform> projection: Projection;
@group(0) @binding(1) var panorama: texture_cube<f32>;
@group(0) @binding(2) var panorama_sampler: sampler;
struct Out {
    @builtin(position) clip: vec4<f32>,
    @location(0) direction: vec3<f32>,
}
// The glowing chasm of the painting, as a direction of the cube.
const CHASM = vec3<f32>(0.275, 1.05, 0.83);

@vertex fn vs_panorama(@location(0) position: vec3<f32>) -> Out {
    var out: Out;
    var clip = projection.view_proj * vec4(position, 1.0);
    let time = projection.fx.x;
    let dive = projection.fx.w;
    let chasm = projection.view_proj * vec4(CHASM, 1.0);
    let aim = chasm.xy / max(chasm.w, 0.1);
    let zoom = 1.04 + 0.025 * sin(time * 0.25) + 3.5 * dive * dive;
    let drift = vec2(-projection.fx.y, projection.fx.z) * 0.035;
    let xy = (clip.xy - aim * clip.w * min(dive * 1.3, 1.0)) * zoom + drift * clip.w;
    out.clip = vec4(xy, clip.z, clip.w);
    out.direction = position;
    return out;
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453);
}
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), u.x),
        mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), u.x), u.y);
}
fn glow(p: vec2<f32>, centre: vec2<f32>, radius: f32) -> f32 {
    let d = (p - centre) / radius;
    return exp(-dot(d, d));
}
// Floating spores: one in some cells of a drifting grid.
fn spores(p: vec2<f32>, time: f32, cells: f32, seed: f32) -> f32 {
    let q = p * cells + vec2(sin(time * 0.3 + seed) * 0.4, time * 0.25);
    let cell = floor(q);
    let h = hash(cell + seed);
    if h < 0.82 { return 0.0; }
    let at = vec2(hash(cell + 3.1 + seed), hash(cell + 7.7 + seed)) * 0.6 + 0.2;
    let d = length(fract(q) - at);
    return smoothstep(0.09, 0.0, d) * (0.6 + 0.4 * sin(time * 2.0 + h * 40.0));
}

@fragment fn fs_panorama(in: Out) -> @location(0) vec4<f32> {
    var color = textureSample(panorama, panorama_sampler, in.direction).rgb;
    let time = projection.fx.x;
    let dive = projection.fx.w;
    let d = in.direction;
    // The painting's own coordinates, in its 16:9 pixels over its height.
    let depth = max(0.1736 * d.y + 0.9848 * d.z, 0.05);
    let uv = vec2(0.5 + d.x / depth / 4.4,
        0.5 + (0.9848 * d.y - 0.1736 * d.z) / depth / 2.475);
    let p = vec2(uv.x * 1.7778, uv.y);
    let front = step(0.0, d.z);
    // A heartbeat: two quick beats, then rest.
    let cycle = fract(time * 0.55);
    let beat = exp(-pow((cycle - 0.1) * 14.0, 2.0)) + 0.6 * exp(-pow((cycle - 0.3) * 14.0, 2.0));
    // Blood moon.
    let moon = glow(p, vec2(0.631, 0.194), 0.12) * front;
    color += vec3(0.20, 0.03, 0.02) * moon * (0.35 + beat);
    // The titan's eyes.
    let eyes = (glow(p, vec2(1.098, 0.323), 0.007) + glow(p, vec2(1.118, 0.323), 0.007)) * front;
    color += vec3(1.0, 0.12, 0.05) * eyes * (0.5 + 0.5 * sin(time * 1.7));
    // Green fissures: only what is already bright green.
    let green = smoothstep(0.08, 0.3, color.g - color.r) * smoothstep(0.3, 0.6, color.g);
    color += vec3(0.05, 0.4, 0.18) * green * (0.5 + 0.5 * sin(time * 2.2 + p.x * 9.0));
    // Drifting mist over the valley.
    let band = smoothstep(0.3, 0.55, uv.y) * smoothstep(0.95, 0.6, uv.y);
    let mist = noise(p * 3.0 + vec2(time * 0.06, 0.0)) * noise(p * 7.0 - vec2(time * 0.09, 0.0));
    color = mix(color, vec3(0.34, 0.32, 0.40), band * mist * 0.45);
    color += vec3(0.15, 0.9, 0.35) * spores(p, time, 14.0, 1.0) * smoothstep(0.4, 0.8, uv.y) * 0.7;
    color += vec3(0.9, 0.12, 0.10) * spores(p, time * 0.8, 10.0, 9.0) * 0.5;
    // Vignette, closing in during the dive.
    let edge = length((uv - vec2(0.5)) * vec2(1.2, 1.4));
    color *= 1.0 - smoothstep(0.55, 1.1, edge) * 0.35;
    color *= 1.0 - smoothstep(0.55, 1.0, dive);
    return vec4(color, 1.0);
}
