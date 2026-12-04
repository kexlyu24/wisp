// Analytical SDF silhouette composite for Classic Notch, Floating Island + side bubbles, and Settings.
// Outputs premultiplied RGBA suitable for DirectComposition `CompositeAlphaMode::PreMultiplied`.

struct SilhouetteUniforms {
    // [canvas_w_px, canvas_h_px, scale, use_island (0.0 | 1.0)]
    canvas_scale_mode: vec4<f32>,
    // [pill_x_px, pill_y_px, pill_w_px, pill_h_px]
    pill_rect: vec4<f32>,
    // [top_r_px, bot_r_px, shoulder_r_px, progress]
    pill_radii: vec4<f32>,
    // [cx_px, cy_px, r_px, alpha]
    bubble_l: vec4<f32>,
    // [cx_px, cy_px, r_px, alpha]
    bubble_r: vec4<f32>,
    // [bg_mode (0=solid, 1=backdrop_tex, 2=translucent), l_hover, r_hover, 0.0]
    bg_params: vec4<f32>,
    // Linear premultiplied solid/fallback background RGBA
    bg_color_premul: vec4<f32>,
}

@group(0) @binding(0) var scene_tex: texture_2d<f32>;
@group(0) @binding(1) var backdrop_tex: texture_2d<f32>;
@group(0) @binding(2) var lin_samp: sampler;
@group(0) @binding(3) var<uniform> u: SilhouetteUniforms;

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

// Signed distance to a rounded rectangle with independent top and bottom corner radii.
fn sdf_rounded_rect(p: vec2<f32>, rect: vec4<f32>, top_r: f32, bot_r: f32) -> f32 {
    let half = rect.zw * 0.5;
    let center = rect.xy + half;
    let q = p - center;
    let r_raw = select(bot_r, top_r, q.y < 0.0);
    let r = clamp(r_raw, 0.0, min(half.x, half.y));
    let d = abs(q) - (half - vec2<f32>(r, r));
    return length(max(d, vec2<f32>(0.0, 0.0))) + min(max(d.x, d.y), 0.0) - r;
}

// Signed distance for Classic Notch attached flush to y = 0 with concave top outer shoulders.
fn sdf_classic_notch(p: vec2<f32>, rect: vec4<f32>, bot_r: f32, shoulder_r: f32) -> f32 {
    let body = sdf_rounded_rect(p, rect, 0.0, bot_r);
    if (shoulder_r <= 0.5) {
        return body;
    }
    var d = body;
    let inner_cap = min(shoulder_r, rect.z * 0.5);
    // Left concave shoulder smoothly blended across the interior seam at rect.x
    if (p.y >= 0.0 && p.y <= shoulder_r && p.x >= rect.x - shoulder_r && p.x <= rect.x + inner_cap) {
        let c = vec2<f32>(rect.x - shoulder_r, shoulder_r);
        let sd = shoulder_r - length(p - c);
        d = min(d, sd);
    }
    // Right concave shoulder smoothly blended across the interior seam at rect.x + rect.z
    let right_x = rect.x + rect.z;
    if (p.y >= 0.0 && p.y <= shoulder_r && p.x >= right_x - inner_cap && p.x <= right_x + shoulder_r) {
        let c = vec2<f32>(right_x + shoulder_r, shoulder_r);
        let sd = shoulder_r - length(p - c);
        d = min(d, sd);
    }
    return d;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let p = in.pos.xy;
    let use_island = u.canvas_scale_mode.w > 0.5;
    let top_r = u.pill_radii.x;
    let bot_r = u.pill_radii.y;
    let shoulder_r = u.pill_radii.z;
    let progress = clamp(u.pill_radii.w, 0.0, 1.0);

    var main_sdf: f32;
    if (use_island) {
        main_sdf = sdf_rounded_rect(p, u.pill_rect, top_r, bot_r);
    } else {
        main_sdf = sdf_classic_notch(p, u.pill_rect, bot_r, shoulder_r);
    }
    let main_cov = clamp(0.5 - main_sdf, 0.0, 1.0);

    var bubble_cov = 0.0;
    var bubble_hover = 0.0;
    if (use_island && u.bubble_l.w > 0.001 && u.bubble_l.z > 0.5) {
        let dl = length(p - u.bubble_l.xy) - u.bubble_l.z;
        let cl = clamp(0.5 - dl, 0.0, 1.0) * clamp(u.bubble_l.w, 0.0, 1.0);
        if (cl > bubble_cov) {
            bubble_cov = cl;
            bubble_hover = u.bg_params.y;
        }
    }
    if (use_island && u.bubble_r.w > 0.001 && u.bubble_r.z > 0.5) {
        let dr = length(p - u.bubble_r.xy) - u.bubble_r.z;
        let cr = clamp(0.5 - dr, 0.0, 1.0) * clamp(u.bubble_r.w, 0.0, 1.0);
        if (cr > bubble_cov) {
            bubble_cov = cr;
            bubble_hover = u.bg_params.z;
        }
    }

    let cov = max(main_cov, bubble_cov);
    if (cov <= 0.0001) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }

    // Background color: collapsed pill and side bubbles stay pure opaque black (with subtle bubble hover lift).
    var bg: vec4<f32>;
    if (bubble_cov > main_cov) {
        let lift = clamp(bubble_hover, 0.0, 1.0) * 0.04;
        bg = vec4<f32>(lift, lift, lift, 1.0);
    } else if (u.bg_params.x > 0.5 && u.bg_params.x < 1.5 && progress > 0.001) {
        let bd = textureSampleLevel(backdrop_tex, lin_samp, in.uv, 0.0).rgb;
        // Fade from pure black (closed) into blurred backdrop as `progress` opens.
        bg = vec4<f32>(bd * progress, 1.0);
    } else {
        bg = u.bg_color_premul;
    }

    // Premultiplied Porter-Duff SrcOver: scene OVER bg, then masked by SDF coverage.
    let scene = textureSampleLevel(scene_tex, lin_samp, in.uv, 0.0);
    let out_rgb = scene.rgb + bg.rgb * (1.0 - scene.a);
    let out_a = scene.a + bg.a * (1.0 - scene.a);
    return vec4<f32>(out_rgb * cov, out_a * cov);
}
