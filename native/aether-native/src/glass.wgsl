// Aether Transparent Blown Borosilicate Glass Shader (WGSL)
// Faithful port of src/shaders/ribbon.vert.glsl & ribbon.frag.glsl
// Zero noise loops, only 3 eval_spine calls per vertex, analytical outward normals.
// Supports all 9 Hero Visual Modes:
//   0 = Liquid Glass, 1 = Chrome Silk, 2 = Prism Crystal,
//   3 = Obsidian Knot, 4 = Orbital Rings, 5 = Glass Horizon,
//   6 = Liquid Lens, 7 = Mobius Glass, 8 = Traffic Aurora

struct Uniforms {
    time: f32,
    res_x: f32,
    res_y: f32,
    state: f32,         // 0.0 disconnected, 1.0 connecting, 2.0 connected
    pointer_x: f32,     // [-1, 1]
    pointer_y: f32,     // [-1, 1]
    energy: f32,        // [0.0, 1.0]
    traffic: f32,       // [0.0, 1.0]
    pulse: f32,         // [0.0, 1.0] shockwave from Connect Orb
    pass_mode: f32,     // 0.0 back inner wall, 1.0 front outer wall ("pass" is WGSL reserved)
    hero_mode: f32,     // 0..8
    tint_strength: f32, // [0.0, 1.0]
    brightness: f32,    // [0.45, 1.5]
    is_light: f32,      // 0.0 dark theme, 1.0 light theme
    speed: f32,         // motion speed multiplier (tracked on CPU, included for layout parity)
    is_srgb: f32,       // 1.0 when target swapchain is sRGB (converts sRGB shader output -> linear)
    tint_color: vec4<f32>, // xyz = normalized RGB, w unused
    bg_color: vec4<f32>,   // xyz = normalized RGB, w unused
};

@group(0) @binding(0)
var<uniform> u: Uniforms;

struct VertexInput {
    @location(0) uv: vec2<f32>,
    @location(1) part: f32,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) angle: f32,
    @location(2) part: f32,
    @location(3) world_pos: vec3<f32>,
    @location(4) tangent: vec3<f32>,
    @location(5) normal: vec3<f32>,
    @location(6) view_dir: vec3<f32>,
    @location(7) pulse_wave: f32,
    @location(8) curvature: f32,
    @location(9) depth: f32,
    @location(10) clip_uv: vec2<f32>,
};

const PI: f32 = 3.14159265359;
const TAU: f32 = 6.28318530718;
const REF_ASPECT: f32 = 380.0 / 580.0;

fn rot_x(a: f32) -> mat3x3<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat3x3<f32>(
        vec3<f32>(1.0, 0.0, 0.0),
        vec3<f32>(0.0, c, -s),
        vec3<f32>(0.0, s, c),
    );
}

fn rot_y(a: f32) -> mat3x3<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat3x3<f32>(
        vec3<f32>(c, 0.0, s),
        vec3<f32>(0.0, 1.0, 0.0),
        vec3<f32>(-s, 0.0, c),
    );
}

fn rot_z(a: f32) -> mat3x3<f32> {
    let c = cos(a);
    let s = sin(a);
    return mat3x3<f32>(
        vec3<f32>(c, -s, 0.0),
        vec3<f32>(s, c, 0.0),
        vec3<f32>(0.0, 0.0, 1.0),
    );
}

fn compute_pulse_wave(xy_norm: vec2<f32>) -> f32 {
    if (u.pulse <= 0.001) {
        return 0.0;
    }
    let orb_center = vec2<f32>(0.0, -0.44);
    let delta = vec2<f32>((xy_norm.x - orb_center.x) * REF_ASPECT, xy_norm.y - orb_center.y);
    let dist = length(delta);
    let radius = u.pulse * 1.52;
    let d = (dist - radius) * 5.6;
    let ring = exp(-d * d);
    let env = smoothstep(0.0, 0.08, u.pulse) * pow(max(1.0 - u.pulse, 1e-4), 1.3);
    return ring * env;
}

fn eval_spine(
    u_param: f32,
    part: f32,
    mode: f32,
    time: f32,
    state_amp: f32,
    traffic: f32,
    pointer: vec2<f32>,
) -> vec3<f32> {
    // Mode 3: 3D Blown-Glass Trefoil Knot
    if (abs(mode - 3.0) < 0.5) {
        let t = u_param * TAU;
        let k = vec3<f32>(
            sin(t) + 2.0 * sin(2.0 * t),
            cos(t) - 2.0 * cos(2.0 * t),
            -sin(3.0 * t),
        ) * 0.145;
        let breathe = 1.0 + 0.024 * sin(time * 0.7) + 0.018 * traffic * sin(time * 1.5);
        let m = rot_y(sin(time * 0.24) * 0.34 + pointer.x * 0.40)
            * rot_x(0.18 + cos(time * 0.19) * 0.16 - pointer.y * 0.32)
            * rot_z(time * 0.09);
        return m * (k * breathe) + vec3<f32>(0.0, 0.34, 0.0);
    }

    // Mode 4: Concentric Optical Gyroscope Rings
    if (abs(mode - 4.0) < 0.5) {
        let t = u_param * TAU;
        let r = select(select(0.22, 0.33, part < 1.5), 0.44, part < 0.5);
        let ring = vec3<f32>(cos(t) * r, sin(t) * r, 0.0);
        let ax = select(
            select(-0.72 + time * 0.22, 0.48 + time * 0.16, part < 1.5),
            1.02 + 0.16 * sin(time * 0.26),
            part < 0.5,
        );
        let ay = select(
            select(time * -0.24, -0.36 + 0.18 * cos(time * 0.20), part < 1.5),
            time * 0.12,
            part < 0.5,
        );
        let az = select(select(0.18 + time * 0.10, -0.52, part < 1.5), 0.35, part < 0.5);
        let m = rot_y(ay + pointer.x * 0.30) * rot_x(ax - pointer.y * 0.24) * rot_z(az);
        return m * ring + vec3<f32>(0.0, 0.33, 0.0);
    }

    // Mode 5: Tranquil Glass Horizon Wave
    if (abs(mode - 5.0) < 0.5) {
        var x = mix(-1.46, 1.46, u_param);
        let y = 0.32
            + 0.15 * sin(u_param * PI * 2.0 - time * 0.48)
            + 0.05 * cos(u_param * PI * 4.0 + time * 0.32) * state_amp
            + pointer.y * 0.045 * sin(u_param * PI);
        let z = 0.18 * cos(u_param * PI * 2.0 - time * 0.42)
            + 0.05 * sin(u_param * PI * 3.0 + time * 0.26);
        x += pointer.x * 0.05;
        return vec3<f32>(x * REF_ASPECT, y, z);
    }

    // Mode 7: Seamless Mobius Glass Ribbon
    if (abs(mode - 7.0) < 0.5) {
        let t = u_param * TAU;
        let r = 0.33 + 0.014 * sin(time * 0.65) + 0.016 * traffic * sin(t * 2.0 - time * 1.4);
        let ring = vec3<f32>(cos(t) * r, sin(t) * r, 0.055 * sin(t * 2.0 + time * 0.30));
        let m = rot_y(sin(time * 0.23) * 0.36 + pointer.x * 0.42)
            * rot_x(0.62 + cos(time * 0.18) * 0.18 - pointer.y * 0.32)
            * rot_z(time * 0.11);
        return m * ring + vec3<f32>(0.0, 0.34, 0.0);
    }

    // Mode 8: Traffic Aurora (3 concentric sweeping glass arcs)
    if (abs(mode - 8.0) < 0.5) {
        let base_r = select(select(0.26, 0.39, part < 1.5), 0.52, part < 0.5);
        let r_expand = traffic * select(select(0.048, 0.068, part < 1.5), 0.090, part < 0.5);
        let wave_amp = (0.018 + 0.045 * traffic) * state_amp;
        let phase = u_param * PI * 3.0 - time * (0.62 + 0.58 * traffic) + part * 1.45;
        let r = base_r + r_expand + wave_amp * sin(phase);
        let span = select(select(1.72, 1.98, part < 1.5), 2.24, part < 0.5) + 0.18 * traffic;
        let theta = PI * 0.5 + (u_param - 0.5) * span;
        let arc = vec3<f32>(
            cos(theta) * r,
            sin(theta) * r - 0.06,
            (0.055 + 0.055 * traffic) * sin(u_param * PI * 2.0 + time * 0.48 + part * 1.15)
                + (part - 1.0) * 0.075,
        );
        let breathe_y = 0.020 * sin(time * 0.55 + part * 0.9);
        let m = rot_y(sin(time * 0.19) * 0.22 + pointer.x * 0.26)
            * rot_x(0.20 + cos(time * 0.15) * 0.12 - pointer.y * 0.20);
        return m * arc + vec3<f32>(0.0, 0.10 + breathe_y, 0.0);
    }

    // Modes 0, 1, 2: Smooth Analytical Blown-Glass S-Ribbon (zero noise loops)
    let connecting_mask = 1.0 - min(abs(u.state - 1.0), 1.0);
    let speed_boost = 1.0 + 0.18 * traffic + 0.24 * connecting_mask;

    let x = -1.36 + 2.72 * u_param + 0.18 * sin(u_param * PI * 2.0 + 0.35)
        + 0.028 * sin(u_param * 2.6 - time * 0.26 * speed_boost) * state_amp + pointer.x * 0.045;
    var y = 0.02 + 0.96 * u_param + 0.29 * sin(u_param * PI * 2.15 - 0.12)
        + 0.036 * sin(u_param * 3.8 - time * 0.48 * speed_boost) * state_amp
        + 0.018 * cos(u_param * 6.2 + time * 0.32) * state_amp + pointer.y * 0.040;
    var z = 0.20 * sin(u_param * PI * 2.60 + 0.45)
        + 0.042 * cos(u_param * 3.4 - time * 0.38 * speed_boost) * state_amp;

    let sp_to_ptr = vec2<f32>((x - pointer.x) * REF_ASPECT, y - pointer.y);
    let ptr_influence = exp(-dot(sp_to_ptr, sp_to_ptr) * 3.2);
    y += ptr_influence * 0.028 * sin(time * 1.8) * length(pointer);
    z += ptr_influence * 0.065;

    let pw = compute_pulse_wave(vec2<f32>(x, y));
    y += pw * 0.032;
    z += pw * 0.080;

    return vec3<f32>(x * REF_ASPECT, y, z);
}

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let mode = u.hero_mode;
    let is_multi_part = (abs(mode - 4.0) < 0.5) || (abs(mode - 8.0) < 0.5);

    if (!is_multi_part && in.part > 0.5) {
        out.clip_pos = vec4<f32>(2.0, 2.0, 2.0, 1.0);
        out.uv = in.uv;
        out.angle = 0.0;
        out.part = in.part;
        out.world_pos = vec3<f32>(0.0);
        out.tangent = vec3<f32>(1.0, 0.0, 0.0);
        out.normal = vec3<f32>(0.0, 0.0, 1.0);
        out.view_dir = vec3<f32>(0.0, 0.0, 1.0);
        out.pulse_wave = 0.0;
        out.curvature = 0.0;
        out.depth = 0.0;
        out.clip_uv = vec2<f32>(2.0);
        return out;
    }

    let energy = clamp(u.energy, 0.0, 1.0);
    let traffic = clamp(u.traffic, 0.0, 1.0);
    let pointer = clamp(vec2<f32>(u.pointer_x, u.pointer_y), vec2<f32>(-1.0), vec2<f32>(1.0));
    let state_amp = mix(0.65, 1.0, energy);
    let angle = in.uv.y * TAU;
    let ca = cos(angle);
    let sa = sin(angle);

    var pos: vec3<f32>;
    var t_vec: vec3<f32>;
    var n_vec: vec3<f32>;
    var pw: f32 = 0.0;
    var curv: f32 = 0.0;

    // Mode 6: Biconvex Optical Glass Lens (fully analytical position + normal)
    if (abs(mode - 6.0) < 0.5) {
        let theta = mix(0.004, PI - 0.004, clamp(in.uv.x, 0.0, 1.0));
        let s = sin(theta);
        let c = cos(theta);
        let breathe = 1.0 + 0.032 * sin(u.time * 0.68) + 0.022 * traffic * sin(u.time * 1.45);
        pw = compute_pulse_wave(vec2<f32>(0.0, 0.34));
        let radius = 0.365 * breathe * (1.0 + pw * 0.09);
        let thick = 0.112 * (1.0 + 0.06 * sin(u.time * 0.92)) * (1.0 + pw * 0.14);

        let local = vec3<f32>(radius * s * ca, radius * s * sa, thick * c * (1.36 - 0.36 * c * c));
        let local_n = normalize(vec3<f32>(s * ca / radius, s * sa / radius, c / thick));
        let local_t = normalize(vec3<f32>(-sa, ca, 0.0));

        let m = rot_y(sin(u.time * 0.25) * 0.38 + pointer.x * 0.44)
            * rot_x(0.22 + cos(u.time * 0.20) * 0.20 - pointer.y * 0.34)
            * rot_z(sin(u.time * 0.14) * 0.12);

        pos = m * local + vec3<f32>(0.0, 0.34 + 0.014 * sin(u.time * 0.55), 0.0);
        n_vec = normalize(m * local_n);
        t_vec = normalize(m * local_t);
        curv = 1.0 - abs(c);
    } else {
        // Only 3 eval_spine calls per vertex + analytical lenticular normal
        let is_closed_loop = (abs(mode - 3.0) < 0.5) || (abs(mode - 4.0) < 0.5);
        let is_mobius = abs(mode - 7.0) < 0.5;
        let is_aurora = abs(mode - 8.0) < 0.5;
        let eps = 0.005;
        let u_prev = select(
            select(max(in.uv.x - eps, 0.0), fract(in.uv.x - eps + 1.0), is_closed_loop),
            in.uv.x - eps,
            is_mobius,
        );
        let u_next = select(
            select(min(in.uv.x + eps, 1.0), fract(in.uv.x + eps), is_closed_loop),
            in.uv.x + eps,
            is_mobius,
        );

        let c_pos = eval_spine(in.uv.x, in.part, mode, u.time, state_amp, traffic, pointer);
        let c_prev = eval_spine(u_prev, in.part, mode, u.time, state_amp, traffic, pointer);
        let c_next = eval_spine(u_next, in.part, mode, u.time, state_amp, traffic, pointer);

        let raw_fwd = c_next - c_pos;
        let raw_back = c_pos - c_prev;
        let t_fwd = select(vec3<f32>(1.0, 0.0, 0.0), normalize(raw_fwd), length(raw_fwd) > 1e-5);
        let t_back = select(t_fwd, normalize(raw_back), length(raw_back) > 1e-5);
        t_vec = normalize(t_fwd + t_back);
        curv = clamp(length(t_fwd - t_back) * 14.0, 0.0, 1.0);

        let needs_radial_up = (abs(mode - 3.0) < 0.5) || is_mobius || (abs(mode - 4.0) < 0.5);
        let radial = c_pos - vec3<f32>(0.0, 0.34, 0.0);
        let ref_up = select(
            vec3<f32>(0.0, 0.0, 1.0),
            select(vec3<f32>(0.0, 0.0, 1.0), normalize(radial), length(radial) > 1e-4),
            needs_radial_up,
        );

        let base_b = normalize(cross(t_vec, ref_up));
        let base_n = normalize(cross(base_b, t_vec));
        pw = compute_pulse_wave(vec2<f32>(c_pos.x / REF_ASPECT, c_pos.y));

        let connecting_mask = 1.0 - min(abs(u.state - 1.0), 1.0);
        var half_width: f32;
        var half_thick: f32;
        var twist: f32;

        if (abs(mode - 3.0) < 0.5) {
            half_width = 0.082 * (1.0 + pw * 0.08);
            half_thick = 0.017;
            twist = 0.55 + sin(in.uv.x * TAU * 3.0) * 0.22 + sin(u.time * 0.35) * 0.12;
        } else if (abs(mode - 4.0) < 0.5) {
            half_width = select(select(0.018, 0.025, in.part < 1.5), 0.032, in.part < 0.5) * (1.0 + pw * 0.10);
            half_thick = select(0.008, 0.010, in.part < 0.5);
            twist = in.part * 0.7 + sin(in.uv.x * TAU * 2.0 + u.time * 0.25) * 0.25;
        } else if (abs(mode - 5.0) < 0.5) {
            let taper = 0.65 + 0.35 * sin(in.uv.x * PI);
            half_width = 0.155 * taper * (1.0 + pw * 0.10);
            half_thick = 0.024 * taper;
            twist = 0.32 + in.uv.x * 3.2 + sin(in.uv.x * 4.2 - u.time * 0.28) * 0.45 + u.time * 0.08;
        } else if (is_mobius) {
            let breath = 1.0 + 0.04 * sin(u.time * 0.62) + 0.03 * traffic;
            half_width = 0.095 * breath * (1.0 + pw * 0.09);
            half_thick = 0.0145;
            twist = in.uv.x * PI + 0.35 + sin(u.time * 0.24) * 0.14;
        } else if (is_aurora) {
            let taper = pow(max(sin(in.uv.x * PI), 1e-4), 0.48);
            let part_width = select(select(0.044, 0.056, in.part < 1.5), 0.068, in.part < 0.5);
            half_width = part_width * taper * (1.0 + 0.28 * traffic + pw * 0.12);
            half_thick = select(select(0.011, 0.013, in.part < 1.5), 0.015, in.part < 0.5) * taper;
            twist = 0.28 + (in.uv.x - 0.5) * 1.15 + 0.22 * sin(in.uv.x * PI * 2.0 - u.time * 0.38 + in.part * 1.2);
        } else {
            let waist = 0.80 + 0.20 * sin(in.uv.x * TAU * 1.15 - 0.45) + 0.04 * cos(in.uv.x * 5.0 + u.time * 0.24);
            let breath = 1.0 + 0.03 * sin(u.time * 0.62 + in.uv.x * 3.4);
            half_width = 0.162 * waist * breath * (1.0 + pw * 0.10);
            half_thick = 0.026 * waist;
            twist =
                0.42
                + in.uv.x * 4.20
                + sin(in.uv.x * 3.1 - u.time * 0.24) * 0.38
                + u.time * (0.08 + 0.05 * connecting_mask)
                + pointer.x * 0.16 * sin(in.uv.x * PI)
                + pw * 0.28;
        }

        let ct = cos(twist);
        let st = sin(twist);
        let b_vec = normalize(base_b * ct + base_n * st);
        let fn_vec = normalize(-base_b * st + base_n * ct);

        pos = c_pos + b_vec * (ca * half_width) + fn_vec * (sa * half_thick);
        // Exact analytical outward elliptical normal: (ca/half_width)*B + (sa/half_thick)*FN
        n_vec = normalize(b_vec * (ca * half_thick) + fn_vec * (sa * half_width));
    }

    let cam_pos = vec3<f32>(0.0, 0.08, 2.55);
    let view_dir = normalize(cam_pos - pos);

    let persp = 2.55 / max(0.75, 2.55 - pos.z);
    let x_metric = pos.x * persp;
    let y_metric = (pos.y - 0.08) * persp + 0.08;

    let aspect = u.res_x / max(u.res_y, 1.0);
    // Isotropic aspect-locked projection: prevents vertical stretching on tall fullscreen panes.
    let iso_scale = min(1.0, aspect / REF_ASPECT);
    let focus_y = 0.28;
    let tall_shift = clamp((REF_ASPECT - aspect) * 0.45, 0.0, 0.14);
    let clip = vec2<f32>(
        x_metric * iso_scale / max(aspect, 0.001),
        (y_metric - focus_y) * iso_scale + (focus_y - tall_shift),
    );

    // Map WebGL clip depth [-0.95, 0.95] -> wgpu depth range [0.025, 0.975]
    let clip_z = clamp(-pos.z * 0.45, -0.95, 0.95) * 0.5 + 0.5;

    out.uv = in.uv;
    out.angle = angle;
    out.part = in.part;
    out.world_pos = pos;
    out.tangent = t_vec;
    out.normal = n_vec;
    out.view_dir = view_dir;
    out.pulse_wave = pw;
    out.curvature = curv;
    out.depth = pos.z;
    out.clip_uv = clip;
    out.clip_pos = vec4<f32>(clip, clip_z, 1.0);
    return out;
}

// ── Anti-banding dither (±0.5/255) ──
fn hash12(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, vec3<f32>(p3.y, p3.z, p3.x) + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

// ── High-contrast dark-studio softbox reflection environment ──
fn sample_studio_env(r_vec: vec3<f32>, shift: f32) -> vec3<f32> {
    // Primary curved overhead studio softbox strip
    let b1 = dot(r_vec, normalize(vec3<f32>(-0.34, 0.86, 0.36))) + shift * 0.05;
    let strip1 = smoothstep(0.60, 0.88, b1) * (1.0 - smoothstep(0.955, 0.995, b1));
    let core1 = pow(max(b1, 0.0), 16.0) * 1.28;

    // Razor side reflection slit
    let b2 = dot(r_vec, normalize(vec3<f32>(0.84, 0.18, 0.42))) - shift * 0.04;
    let strip2 = smoothstep(0.70, 0.92, b2);

    // Subtle lower opposing rim bounce
    let b3 = dot(r_vec, normalize(vec3<f32>(-0.62, -0.56, 0.44)));
    let strip3 = smoothstep(0.76, 0.94, b3) * 0.68;

    // Narrow diagonal caustic accent line inside the reflection sphere
    let diag = abs(r_vec.x * 0.72 + r_vec.y * 0.56 - 0.14 + shift * 0.06);
    let slit = exp(-diag * diag * 95.0) * smoothstep(-0.3, 0.65, r_vec.z) * 0.78;

    // Delicate secondary vertical highlight ribbon for silky curved sheen
    let diag2 = abs(r_vec.x * -0.45 + r_vec.y * 0.82 + 0.18 - shift * 0.05);
    let slit2 = exp(-diag2 * diag2 * 130.0) * smoothstep(-0.2, 0.7, r_vec.z) * 0.52;

    let lum = strip1 * 0.82 + core1 + strip2 * 0.95 + strip3 + slit + slit2;
    return vec3<f32>(lum);
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    let v_vec = normalize(in.view_dir);
    var n_vec = normalize(in.normal);
    let t_vec = normalize(in.tangent);

    let is_back = u.pass_mode < 0.5;
    let is_chrome = abs(u.hero_mode - 1.0) < 0.5;
    let is_prism = abs(u.hero_mode - 2.0) < 0.5;
    let is_knot_or_ring = (abs(u.hero_mode - 3.0) < 0.5) || (abs(u.hero_mode - 4.0) < 0.5);
    let is_lens = abs(u.hero_mode - 6.0) < 0.5;
    let is_mobius = abs(u.hero_mode - 7.0) < 0.5;
    let is_aurora = abs(u.hero_mode - 8.0) < 0.5;

    if (is_mobius) {
        // Non-orientable double-sided glass shading: face-forward normal avoids seam flips
        if (dot(n_vec, v_vec) < 0.0) {
            n_vec = -n_vec;
        }
    } else if (is_back) {
        n_vec = -n_vec;
    }

    let ndv = max(dot(n_vec, v_vec), 0.0);
    let inv_ndv = max(1.0 - ndv, 0.0);

    // ── Sharp blown-glass Fresnel (screen-space derivative AA at silhouettes) ──
    let ndv_fw = fwidth(ndv);
    let edge_aa = smoothstep(0.0, max(ndv_fw * 1.9, 0.055), ndv);
    let fresnel = pow(inv_ndv, select(3.8, 3.2, is_lens));
    let sharp_fresnel = pow(inv_ndv, select(7.6, 6.8, is_lens));

    // ── Closed lenticular double-bevel rim edges (polar rim for Liquid Lens) ──
    let rim_coord = select(abs(cos(in.angle)), sin(in.uv.x * PI), is_lens);
    let rim_fw = fwidth(rim_coord);
    let rim_outer = pow(max(rim_coord, 0.0), select(9.5, 11.0, is_lens));
    let rim_mid_d = (rim_coord - select(0.83, 0.88, is_lens)) * 22.0;
    let rim_inner = exp(-rim_mid_d * rim_mid_d) * select(0.56, 0.62, is_lens);
    let rim_fine_w = min(max(34.0, 1.2 / max(rim_fw, 0.008)), 38.0);
    let rim_fine_d = (rim_coord - select(0.94, 0.96, is_lens)) * rim_fine_w;
    let rim_razor = exp(-rim_fine_d * rim_fine_d) * 0.90;

    // ── Crisp studio softbox reflections with optical chromatic split ──
    let r_vec = reflect(-v_vec, n_vec);
    let disp_amt = select(select(select(0.45, 1.15, is_aurora), 1.65, is_lens), 1.8, is_prism);
    let env_r = sample_studio_env(r_vec, 0.22 * disp_amt);
    let env_g = sample_studio_env(r_vec, 0.0);
    let env_b = sample_studio_env(r_vec, -0.26 * disp_amt);
    let studio_env = vec3<f32>(env_r.r, env_g.g, env_b.b);

    // Thin-film concentric dispersion rings for Liquid Lens
    let traffic = clamp(u.traffic, 0.0, 1.0);
    var lens_rings: f32 = 0.0;
    if (is_lens) {
        let r_dist = sin(in.uv.x * PI);
        let opd = r_dist * 14.0 + inv_ndv * 6.5 - u.time * 0.35;
        lens_rings = pow(max(0.5 + 0.5 * sin(opd), 0.0), 4.0) * smoothstep(0.18, 0.92, r_dist) * 0.45;
    }

    // Subtle internal caustic ribbons modulated by curvature & live traffic
    let connecting_mask = 1.0 - min(abs(u.state - 1.0), 1.0);
    let caustic_arg = select(
        select(
            in.angle * 2.0 + in.uv.x * 16.0 - u.time * (0.45 + 0.35 * traffic) + in.part * 2.1,
            in.angle * 2.0 + in.uv.x * 12.5663706 - u.time * (0.45 + 0.35 * traffic),
            is_mobius,
        ),
        in.uv.x * 18.0 - u.time * (0.42 + 0.30 * traffic),
        is_lens,
    );
    let caustic_wave = pow(max(sin(caustic_arg) * 0.5 + 0.5, 0.0), 16.0);
    let caustic_thin = caustic_wave
        * smoothstep(0.35, 0.95, rim_coord)
        * (0.28 + 0.35 * in.curvature + select(0.0, 0.38 * traffic, is_aurora));

    // ── Tight wet studio specular highlights ──
    let pointer = clamp(vec2<f32>(u.pointer_x, u.pointer_y), vec2<f32>(-1.0), vec2<f32>(1.0));
    let l1 = normalize(vec3<f32>(-0.34 + pointer.x * 0.22, 0.84 + pointer.y * 0.16, 0.54));
    let l2 = normalize(vec3<f32>(0.78 - pointer.x * 0.18, -0.26, 0.48));
    let h1 = normalize(l1 + v_vec);
    let h2 = normalize(l2 + v_vec);

    let spec1 = pow(max(dot(n_vec, h1), 0.0), 128.0);
    let spec2 = pow(max(dot(n_vec, h2), 0.0), 96.0);

    // Anisotropic glint streaking lengthwise along glass crest
    let td_h = dot(t_vec, h1);
    let sin_th = sqrt(max(0.0, 1.0 - td_h * td_h));
    let aniso = pow(sin_th, 26.0) * pow(max(dot(n_vec, h1), 0.0), 14.0) * select(0.42, 0.54, is_lens);

    // ── State choreography ──
    let energy = clamp(u.energy, 0.0, 1.0);
    var state_lum = mix(0.84, 1.18, smoothstep(0.08, 0.92, energy)) * u.brightness;
    if (is_aurora) {
        state_lum *= 0.86 + 0.34 * traffic;
    }

    let surge_pos = fract(u.time * 0.44 + in.part * 0.33);
    let surge_dist = min(abs(in.uv.x - surge_pos), 1.0 - abs(in.uv.x - surge_pos));
    let surge_band = exp(-surge_dist * surge_dist * 58.0) * connecting_mask;

    // ── Chromatic dispersion & user color tint ──
    let tint_col = u.tint_color.xyz;
    let bg_col = u.bg_color.xyz;
    let c_pearl = vec3<f32>(0.96, 0.975, 0.99);
    let c_ice = vec3<f32>(0.62, 0.89, 0.98);
    let c_violet = vec3<f32>(0.81, 0.70, 0.99);

    let disp_phase = sin(inv_ndv * 4.2 + in.uv.x * 6.0 + in.curvature * 2.5);
    let prism_palette = mix(
        vec3<f32>(0.55, 0.88, 1.0),
        mix(vec3<f32>(0.96, 0.97, 1.0), vec3<f32>(0.84, 0.72, 1.0), 0.5 + 0.5 * sin(in.uv.x * 12.0 + u.time * 0.4)),
        0.5 + 0.5 * disp_phase,
    );

    // Rich pearl -> ice-cyan -> soft violet thin-film interference for Liquid Lens
    let film_shift = 0.5 + 0.5 * sin(rim_coord * 10.5 + inv_ndv * 5.2 - u.time * 0.28);
    let lens_palette = mix(
        mix(c_pearl, c_ice, smoothstep(0.0, 0.62, film_shift)),
        c_violet,
        smoothstep(0.48, 1.0, film_shift) * 0.78,
    );

    // Delicate per-arc aurora tint shift driven gently by traffic
    let aurora_palette = select(
        select(
            mix(c_pearl, c_violet, 0.34 + 0.28 * traffic),
            mix(c_ice, c_violet, 0.36 + 0.28 * sin(u.time * 0.3 + in.uv.x * 4.0) * 0.5 + 0.2),
            in.part < 1.5,
        ),
        mix(c_pearl, c_ice, 0.52 + 0.25 * traffic),
        in.part < 0.5,
    );

    let base_disp = select(
        select(
            select(mix(c_pearl, c_ice, 0.25 + 0.35 * fresnel), aurora_palette, is_aurora),
            prism_palette,
            is_prism,
        ),
        lens_palette,
        is_lens,
    );
    let tint_s = clamp(u.tint_strength, 0.0, 1.0);
    let rim_color = mix(base_disp, tint_col, tint_s);
    let highlight_color = mix(c_pearl, tint_col, clamp(u.tint_strength * 0.42, 0.0, 0.65));

    // Depth separation keeps rear loops receding gracefully
    let depth_atten = mix(0.62, 1.06, smoothstep(-0.65, 0.48, in.depth));

    // ── Clean Framing & Connect Orb Breathing Space ──
    var mask: f32 = 1.0;
    if (is_knot_or_ring || is_lens || is_mobius) {
        mask = smoothstep(0.28, 0.48, length(vec2<f32>(in.clip_uv.x * 0.70, in.clip_uv.y + 0.44)));
    } else if (is_aurora) {
        let orb_clear = smoothstep(0.28, 0.48, length(vec2<f32>(in.clip_uv.x * 0.72, in.clip_uv.y + 0.44)));
        let header_soft = 1.0 - 0.22 * smoothstep(0.84, 1.0, in.clip_uv.y);
        let u_fade = smoothstep(0.0, 0.14, in.uv.x) * (1.0 - smoothstep(0.86, 1.0, in.uv.x));
        mask = orb_clear * header_soft * u_fade;
    } else {
        let lower_fade = smoothstep(-0.36, -0.05, in.clip_uv.y);
        let orb_delta = vec2<f32>(in.clip_uv.x * 0.72, in.clip_uv.y + 0.44);
        let orb_clear = smoothstep(0.30, 0.50, length(orb_delta));
        let header_soft = 1.0 - 0.26 * smoothstep(0.84, 1.0, in.clip_uv.y);
        let u_fade = select(
            smoothstep(0.0, 0.03, in.uv.x) * (1.0 - smoothstep(0.97, 1.0, in.uv.x)),
            smoothstep(0.0, 0.08, in.uv.x) * (1.0 - smoothstep(0.92, 1.0, in.uv.x)),
            abs(u.hero_mode - 5.0) < 0.5,
        );
        mask = lower_fade * orb_clear * header_soft * u_fade;
    }

    // ── Compose Optical Glass vs Chrome Silk vs Light Mode ──
    var col: vec3<f32>;
    var alpha: f32;

    if (is_chrome) {
        let chrome_base = mix(bg_col * 0.8 + vec3<f32>(0.025), rim_color * 0.14, 0.35 + 0.65 * fresnel);
        let chrome_env = mix(studio_env, studio_env * rim_color, 0.35 + 0.65 * u.tint_strength);
        col = chrome_base
            + chrome_env * (0.72 + 0.48 * fresnel) * state_lum
            + highlight_color * (spec1 * 1.45 + spec2 * 0.72 + aniso * 0.85) * state_lum
            + rim_color * (rim_outer * 0.78 + rim_razor * 0.55) * state_lum
            + rim_color * (surge_band * 0.65 + in.pulse_wave * 0.85);
        col = col / (1.0 + col * 0.65);
        alpha = clamp(0.94 * mask, 0.0, 1.0);
    } else if (is_mobius) {
        // Double-sided seamless transparent blown glass (single pass, no face culling)
        let env_color = mix(studio_env, studio_env * rim_color, 0.24 + 0.76 * u.tint_strength);
        let glass_reflect =
            env_color * (0.16 + 0.76 * fresnel)
            + rim_color * (fresnel * 0.40 + sharp_fresnel * 0.62)
            + rim_color * (rim_outer * 0.88 + rim_inner * 0.46 + rim_razor * 0.82)
            + highlight_color * (spec1 * 1.50 + spec2 * 0.76 + aniso * 0.88)
            + rim_color * caustic_thin * (0.44 + 0.28 * traffic);

        col = glass_reflect * state_lum * depth_atten * 0.90;
        col += mix(c_pearl, rim_color, 0.4) * (surge_band * (0.32 + 0.60 * fresnel + 0.42 * rim_outer));
        col += mix(c_pearl, rim_color, 0.3) * (in.pulse_wave * (0.28 + 0.68 * fresnel + 0.58 * rim_outer));
        col = col / (1.0 + col * 0.78);

        let env_lum = dot(studio_env, vec3<f32>(0.299, 0.587, 0.114));
        let spec_lum = clamp(spec1 * 0.72 + spec2 * 0.42 + aniso * 0.32, 0.0, 1.0);
        let raw_alpha =
            0.018
            + fresnel * 0.32
            + sharp_fresnel * 0.26
            + rim_outer * 0.42
            + rim_inner * 0.18
            + rim_razor * 0.24
            + env_lum * 0.36
            + spec_lum * 0.44
            + caustic_thin * 0.16
            + (surge_band + in.pulse_wave) * 0.24;
        alpha = clamp(raw_alpha, 0.0, 0.76) * mask;
    } else if (is_back) {
        let refracted = rim_color * (fresnel * 0.28 + rim_outer * 0.48 + rim_razor * 0.32 + caustic_thin * 0.38 + lens_rings * 0.42)
            + studio_env * rim_color * (0.20 + 0.35 * fresnel);
        col = refracted * 0.58 * state_lum * depth_atten;
        col += rim_color * (surge_band * 0.22 + in.pulse_wave * 0.30);
        col = col / (1.0 + col * 0.90);

        let raw_alpha = 0.012
            + fresnel * 0.14
            + rim_outer * 0.20
            + caustic_thin * 0.16
            + lens_rings * 0.14
            + dot(studio_env, vec3<f32>(0.33)) * 0.14;
        alpha = clamp(raw_alpha, 0.0, 0.28) * mask;
    } else {
        let env_mix = select(0.22 + 0.78 * u.tint_strength, 0.42 + 0.58 * u.tint_strength, is_lens);
        let env_color = mix(studio_env, studio_env * rim_color, env_mix);
        let glass_reflect =
            env_color * (0.18 + 0.82 * fresnel) * (0.95 + 0.22 * select(0.0, 1.0, is_prism || is_lens))
            + rim_color * (fresnel * 0.42 + sharp_fresnel * 0.68 + lens_rings * 0.52)
            + rim_color * (rim_outer * 0.95 + rim_inner * 0.50 + rim_razor * 0.90)
            + highlight_color * (spec1 * 1.65 + spec2 * 0.82 + aniso * 0.95)
            + rim_color * caustic_thin * (0.48 + 0.30 * traffic);

        col = glass_reflect * state_lum * depth_atten;
        col += mix(c_pearl, rim_color, 0.4) * (surge_band * (0.35 + 0.65 * fresnel + 0.45 * rim_outer));
        col += mix(c_pearl, rim_color, 0.3) * (in.pulse_wave * (0.30 + 0.75 * fresnel + 0.65 * rim_outer));
        col = col / (1.0 + col * 0.72);

        let env_lum = dot(studio_env, vec3<f32>(0.299, 0.587, 0.114));
        let spec_lum = clamp(spec1 * 0.75 + spec2 * 0.45 + aniso * 0.35, 0.0, 1.0);
        let raw_alpha =
            0.022
            + fresnel * 0.38
            + sharp_fresnel * 0.30
            + rim_outer * 0.48
            + rim_inner * 0.20
            + rim_razor * 0.28
            + env_lum * 0.42
            + spec_lum * 0.52
            + caustic_thin * 0.18
            + lens_rings * 0.22
            + (surge_band + in.pulse_wave) * 0.28;
        alpha = clamp(raw_alpha, 0.0, 0.90) * mask;
    }

    // ── Light theme adaptation (Nordic Frost smoked slate) ──
    // Premultiplied alpha output so a single PREMULTIPLIED_ALPHA_BLENDING pipeline
    // handles both dark and light themes identically to WebGL2.
    if (u.is_light > 0.5) {
        let slate_rim = mix(vec3<f32>(0.11, 0.14, 0.20), tint_col * 0.55, u.tint_strength);
        let slate_spec = mix(vec3<f32>(0.96, 0.98, 1.0), vec3<f32>(0.75, 0.82, 0.92), 0.3);
        let light_rim_weight = clamp(
            fresnel * 0.65 + rim_outer * 0.85 + rim_inner * 0.38 + caustic_thin * 0.25 + lens_rings * 0.30,
            0.0,
            1.0,
        );
        let light_spec_weight = clamp(
            spec1 * 1.1 + spec2 * 0.55 + dot(studio_env, vec3<f32>(0.33)) * 0.55,
            0.0,
            1.0,
        );
        let light_color = mix(slate_rim, slate_spec, light_spec_weight * 0.68);
        let pass_cap = select(select(0.74, 0.56, is_mobius), 0.22, is_back);
        let light_alpha = clamp(
            pass_cap * (0.04 + light_rim_weight * 0.82 + light_spec_weight * 0.45) * state_lum * mask,
            0.0,
            0.82,
        ) * edge_aa;
        let out_c = select(light_color, srgb_to_linear(light_color), u.is_srgb > 0.5);
        return vec4<f32>(out_c * light_alpha, light_alpha);
    }

    // Dark theme: premultiplied alpha output with smooth silhouette AA
    let dither = (hash12(in.clip_pos.xy + fract(u.time) * 37.0) - 0.5) / 255.0;
    let final_alpha = alpha * edge_aa;
    let premul_srgb = max(col * mask * edge_aa + dither * mask * edge_aa, vec3<f32>(0.0));
    if (u.is_srgb > 0.5 && final_alpha > 0.0005) {
        let straight = clamp(premul_srgb / final_alpha, vec3<f32>(0.0), vec3<f32>(1.0));
        return vec4<f32>(srgb_to_linear(straight) * final_alpha, final_alpha);
    }
    return vec4<f32>(premul_srgb, final_alpha);
}

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + vec3<f32>(0.055)) / 1.055, vec3<f32>(2.4));
    return select(lo, hi, c > vec3<f32>(0.04045));
}
