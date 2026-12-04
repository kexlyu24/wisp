// Dual Kawase blur + style tint/opacity shader for Frost/Aura/Slate and custom Image backdrops.

struct BlurUniforms {
    texel_size: vec2<f32>,
    offset: f32,
    opacity: f32,
    tint_rgb: vec3<f32>,
    pass_mode: u32,
}

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_samp: sampler;
@group(0) @binding(2) var<uniform> u: BlurUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var out: VsOut;
    let x = f32((idx & 1u) * 4u) - 1.0;
    let y = 1.0 - f32((idx & 2u) * 2u);
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>((x + 1.0) * 0.5, (1.0 - y) * 0.5);
    return out;
}

fn kawase_down(uv: vec2<f32>, hp: vec2<f32>) -> vec3<f32> {
    var sum = textureSample(src_tex, src_samp, uv).rgb * 4.0;
    sum += textureSample(src_tex, src_samp, uv - hp).rgb;
    sum += textureSample(src_tex, src_samp, uv + hp).rgb;
    sum += textureSample(src_tex, src_samp, uv + vec2<f32>(hp.x, -hp.y)).rgb;
    sum += textureSample(src_tex, src_samp, uv - vec2<f32>(hp.x, -hp.y)).rgb;
    return sum * 0.125;
}

fn kawase_up(uv: vec2<f32>, hp: vec2<f32>) -> vec3<f32> {
    var sum = textureSample(src_tex, src_samp, uv + vec2<f32>(-hp.x * 2.0, 0.0)).rgb;
    sum += textureSample(src_tex, src_samp, uv + vec2<f32>(-hp.x, hp.y)).rgb * 2.0;
    sum += textureSample(src_tex, src_samp, uv + vec2<f32>(0.0, hp.y * 2.0)).rgb;
    sum += textureSample(src_tex, src_samp, uv + vec2<f32>(hp.x, hp.y)).rgb * 2.0;
    sum += textureSample(src_tex, src_samp, uv + vec2<f32>(hp.x * 2.0, 0.0)).rgb;
    sum += textureSample(src_tex, src_samp, uv + vec2<f32>(hp.x, -hp.y)).rgb * 2.0;
    sum += textureSample(src_tex, src_samp, uv + vec2<f32>(0.0, -hp.y * 2.0)).rgb;
    sum += textureSample(src_tex, src_samp, uv + vec2<f32>(-hp.x, -hp.y)).rgb * 2.0;
    return sum / 12.0;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let hp = u.texel_size * u.offset;
    var rgb: vec3<f32>;
    if (u.pass_mode == 0u) {
        rgb = kawase_down(in.uv, hp);
    } else if (u.pass_mode == 1u) {
        rgb = kawase_up(in.uv, hp);
    } else if (u.pass_mode == 2u) {
        let blurred = kawase_up(in.uv, hp);
        let a = clamp(u.opacity, 0.0, 1.0);
        rgb = blurred * (1.0 - a) + u.tint_rgb * a;
    } else if (u.pass_mode == 3u) {
        let base = textureSample(src_tex, src_samp, in.uv).rgb;
        let a = clamp(u.opacity, 0.0, 1.0);
        rgb = base * (1.0 - a) + u.tint_rgb * a;
    } else if (u.pass_mode == 4u) {
        let blurred = kawase_up(in.uv, hp);
        let dim = clamp(u.opacity, 0.0, 1.0);
        rgb = blurred * dim;
    } else {
        let base = textureSample(src_tex, src_samp, in.uv).rgb;
        let dim = clamp(u.opacity, 0.0, 1.0);
        rgb = base * dim;
    }
    return vec4<f32>(rgb, 1.0);
}
