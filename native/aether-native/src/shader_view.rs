//! Ultra-lightweight pure-Rust OpenGL 3.3 Core glass shader renderer (`eframe::egui_glow`).
//! Reuses `src/shaders/ribbon.vert.glsl` & `src/shaders/ribbon.frag.glsl` directly — zero
//! duplication with the web frontend, zero `wgpu`/`naga`/`vulkan`/`dx12` memory overhead.

use eframe::egui;
use eframe::egui_glow::{
    self,
    glow::{self, HasContext},
};
use std::sync::{Arc, Mutex, OnceLock};

const U_SEGS: usize = 144;
const V_SEGS: usize = 28;
const PART_COUNT: usize = 3;

const VERT_RAW: &str = include_str!("../../../src/shaders/ribbon.vert.glsl");
const FRAG_RAW: &str = include_str!("../../../src/shaders/ribbon.frag.glsl");

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassUniformParams {
    pub time: f32,
    pub res_x: f32,
    pub res_y: f32,
    pub state: f32,
    pub pointer_x: f32,
    pub pointer_y: f32,
    pub energy: f32,
    pub traffic: f32,
    pub pulse: f32,
    pub hero_mode: f32,
    pub tint_strength: f32,
    pub brightness: f32,
    pub is_light: f32,
    pub speed: f32,
    pub tint_color: [f32; 3],
    pub bg_color: [f32; 3],
}

impl Default for GlassUniformParams {
    fn default() -> Self {
        Self {
            time: 0.0,
            res_x: 380.0,
            res_y: 580.0,
            state: 0.0,
            pointer_x: 0.0,
            pointer_y: 0.0,
            energy: 0.24,
            traffic: 0.0,
            pulse: 0.0,
            hero_mode: 0.0,
            tint_strength: 0.18,
            brightness: 1.0,
            is_light: 0.0,
            speed: 1.0,
            tint_color: [0.75, 0.90, 0.95],
            bg_color: [0.023_529, 0.023_529, 0.031_373],
        }
    }
}

struct GlowState {
    program: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ibo: glow::Buffer,
    index_count: i32,
    single_index_count: i32,
    u_time: Option<glow::UniformLocation>,
    u_resolution: Option<glow::UniformLocation>,
    u_pointer: Option<glow::UniformLocation>,
    u_state: Option<glow::UniformLocation>,
    u_energy: Option<glow::UniformLocation>,
    u_traffic: Option<glow::UniformLocation>,
    u_pulse: Option<glow::UniformLocation>,
    u_pass: Option<glow::UniformLocation>,
    u_hero_mode: Option<glow::UniformLocation>,
    u_tint_color: Option<glow::UniformLocation>,
    u_tint_strength: Option<glow::UniformLocation>,
    u_brightness: Option<glow::UniformLocation>,
    u_bg_color: Option<glow::UniformLocation>,
    u_is_light: Option<glow::UniformLocation>,
}

static GL_STATE: OnceLock<Mutex<Option<GlowState>>> = OnceLock::new();

fn state_slot() -> &'static Mutex<Option<GlowState>> {
    GL_STATE.get_or_init(|| Mutex::new(None))
}

/// Desktop GL 3.3 Core crystal-glass optical tuning (does NOT modify shared web/Android shader).
/// Eliminates the milky interior haze while keeping Fresnel edges, bevel slits, and wet softbox
/// specular highlights crisp and luminous.
const FRAG_CRYSTAL_REPLACEMENTS: &[(&str, &str)] = &[
    // Lower milky base alpha constants for pure see-through glass centers
    ("0.022 +", "0.004 +"),
    ("0.018 +", "0.003 +"),
    ("0.012 +", "0.002 +"),
    // Lower broad interior haze
    ("envLum * 0.42", "envLum * 0.24"),
    ("envLum * 0.36", "envLum * 0.20"),
    (
        "dot(studioEnv, vec3(0.33)) * 0.14",
        "dot(studioEnv, vec3(0.33)) * 0.08",
    ),
    // Whisper-transparent back wall so rear loops stay delicate instead of graying out the front
    (
        "clamp(rawAlpha, 0.0, 0.28)",
        "clamp(rawAlpha * 0.62, 0.0, 0.16)",
    ),
    // Tighten front glass wall transparency & sharpen edge/spec clarity
    ("fresnel * 0.38", "fresnel * 0.24"),
    ("sharpFresnel * 0.30", "sharpFresnel * 0.42"),
    ("      rimOuter * 0.48 +", "      rimOuter * 0.56 +"),
    ("rimRazor * 0.28", "rimRazor * 0.46"),
    ("specLum * 0.52", "specLum * 0.68"),
    ("clamp(rawAlpha, 0.0, 0.90)", "clamp(rawAlpha, 0.0, 0.86)"),
    ("clamp(rawAlpha, 0.0, 0.76)", "clamp(rawAlpha, 0.0, 0.68)"),
    // Sharper Fresnel falloff so the body stays crystal clear
    (
        "pow(invNdv, isLens ? 3.2 : 3.8)",
        "pow(invNdv, isLens ? 4.2 : 5.0)",
    ),
    (
        "pow(invNdv, isLens ? 6.8 : 7.6)",
        "pow(invNdv, isLens ? 8.2 : 9.4)",
    ),
    // Tighter wet studio specular highlights & less tone-mapping flattening
    (
        "pow(max(dot(N, H1), 0.0), 128.0)",
        "pow(max(dot(N, H1), 0.0), 192.0)",
    ),
    (
        "pow(max(dot(N, H2), 0.0), 96.0)",
        "pow(max(dot(N, H2), 0.0), 144.0)",
    ),
    (
        "col = col / (1.0 + col * 0.72);",
        "col = col / (1.0 + col * 0.58);",
    ),
];

fn to_gl33(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 32);
    out.push_str("#version 330 core\n");
    for line in src.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("#version") || trimmed.starts_with("precision ") {
            continue;
        }
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn build_gl33_frag(src: &str) -> String {
    let mut out = to_gl33(src);
    for &(from, to) in FRAG_CRYSTAL_REPLACEMENTS {
        debug_assert_eq!(
            out.matches(from).count(),
            1,
            "Expected exactly 1 occurrence of shader pattern `{from}`"
        );
        out = out.replacen(from, to, 1);
    }
    out
}

unsafe fn compile_shader(
    gl: &glow::Context,
    shader_type: u32,
    source: &str,
) -> Result<glow::Shader, String> {
    let shader = gl.create_shader(shader_type)?;
    gl.shader_source(shader, source);
    gl.compile_shader(shader);
    if !gl.get_shader_compile_status(shader) {
        let log = gl.get_shader_info_log(shader);
        gl.delete_shader(shader);
        return Err(log);
    }
    Ok(shader)
}

unsafe fn init_gl_state(gl: &glow::Context) -> Result<GlowState, String> {
    let vert_src = to_gl33(VERT_RAW);
    let frag_src = build_gl33_frag(FRAG_RAW);
    let vs = compile_shader(gl, glow::VERTEX_SHADER, &vert_src)?;
    let fs = compile_shader(gl, glow::FRAGMENT_SHADER, &frag_src)?;

    let program = gl.create_program()?;
    gl.attach_shader(program, vs);
    gl.attach_shader(program, fs);
    gl.link_program(program);
    gl.delete_shader(vs);
    gl.delete_shader(fs);
    if !gl.get_program_link_status(program) {
        let log = gl.get_program_info_log(program);
        gl.delete_program(program);
        return Err(log);
    }

    let cols = U_SEGS + 1;
    let rows = V_SEGS + 1;
    let verts_per_part = cols * rows;
    let indices_per_part = U_SEGS * V_SEGS * 6;

    let mut vertices: Vec<f32> = Vec::with_capacity(verts_per_part * PART_COUNT * 3);
    let mut indices: Vec<u32> = Vec::with_capacity(indices_per_part * PART_COUNT);

    for part in 0..PART_COUNT {
        let base = (part * verts_per_part) as u32;
        for ui in 0..cols {
            let u = ui as f32 / U_SEGS as f32;
            for vi in 0..rows {
                let v = vi as f32 / V_SEGS as f32;
                vertices.push(u);
                vertices.push(v);
                vertices.push(part as f32);
            }
        }
        for ui in 0..U_SEGS {
            for vi in 0..V_SEGS {
                let a = base + (ui * rows + vi) as u32;
                let b = base + ((ui + 1) * rows + vi) as u32;
                let c = base + ((ui + 1) * rows + vi + 1) as u32;
                let d = base + (ui * rows + vi + 1) as u32;
                indices.push(a);
                indices.push(b);
                indices.push(d);
                indices.push(b);
                indices.push(c);
                indices.push(d);
            }
        }
    }

    let vao = gl.create_vertex_array()?;
    let vbo = gl.create_buffer()?;
    let ibo = gl.create_buffer()?;
    gl.bind_vertex_array(Some(vao));

    gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
    let v_bytes = std::slice::from_raw_parts(
        vertices.as_ptr() as *const u8,
        vertices.len() * std::mem::size_of::<f32>(),
    );
    gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, v_bytes, glow::STATIC_DRAW);

    // location 0: vec2 aUV
    gl.enable_vertex_attrib_array(0);
    gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 12, 0);
    // location 1: float aPart
    gl.enable_vertex_attrib_array(1);
    gl.vertex_attrib_pointer_f32(1, 1, glow::FLOAT, false, 12, 8);

    gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
    let i_bytes = std::slice::from_raw_parts(
        indices.as_ptr() as *const u8,
        indices.len() * std::mem::size_of::<u32>(),
    );
    gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, i_bytes, glow::STATIC_DRAW);
    gl.bind_vertex_array(None);

    Ok(GlowState {
        u_time: gl.get_uniform_location(program, "uTime"),
        u_resolution: gl.get_uniform_location(program, "uResolution"),
        u_pointer: gl.get_uniform_location(program, "uPointer"),
        u_state: gl.get_uniform_location(program, "uState"),
        u_energy: gl.get_uniform_location(program, "uEnergy"),
        u_traffic: gl.get_uniform_location(program, "uTrafficIntensity"),
        u_pulse: gl.get_uniform_location(program, "uPulse"),
        u_pass: gl.get_uniform_location(program, "uPass"),
        u_hero_mode: gl.get_uniform_location(program, "uHeroMode"),
        u_tint_color: gl.get_uniform_location(program, "uTintColor"),
        u_tint_strength: gl.get_uniform_location(program, "uTintStrength"),
        u_brightness: gl.get_uniform_location(program, "uBrightness"),
        u_bg_color: gl.get_uniform_location(program, "uBgColor"),
        u_is_light: gl.get_uniform_location(program, "uIsLight"),
        program,
        vao,
        vbo,
        ibo,
        index_count: indices.len() as i32,
        single_index_count: indices_per_part as i32,
    })
}

pub fn init_glass_resources(gl: &glow::Context) {
    if let Ok(mut guard) = state_slot().lock() {
        if guard.is_none() {
            match unsafe { init_gl_state(gl) } {
                Ok(state) => *guard = Some(state),
                Err(err) => {
                    eprintln!("[Aether] OpenGL shader init failed: {err}");
                }
            }
        }
    }
}

pub fn destroy_glass_resources(gl: &glow::Context) {
    if let Ok(mut guard) = state_slot().lock() {
        if let Some(st) = guard.take() {
            unsafe {
                gl.delete_vertex_array(st.vao);
                gl.delete_buffer(st.vbo);
                gl.delete_buffer(st.ibo);
                gl.delete_program(st.program);
            }
        }
    }
}

pub fn glass_paint_callback(rect: egui::Rect, params: GlassUniformParams) -> egui::PaintCallback {
    egui::PaintCallback {
        rect,
        callback: Arc::new(egui_glow::CallbackFn::new(move |info, painter| {
            let gl = painter.gl();
            init_glass_resources(gl);
            let Ok(guard) = state_slot().lock() else {
                return;
            };
            let Some(st) = guard.as_ref() else {
                return;
            };

            let vp = info.viewport_in_pixels();
            let (res_x, res_y) = if vp.width_px > 0 && vp.height_px > 0 {
                (vp.width_px as f32, vp.height_px as f32)
            } else {
                (params.res_x, params.res_y)
            };

            let mode = params.hero_mode.round() as i32;
            let is_chrome = mode == 1;
            let is_mobius = mode == 7;
            let is_multi_part = mode == 4 || mode == 8;
            let draw_count = if is_multi_part {
                st.index_count
            } else {
                st.single_index_count
            };
            let is_light_pass = params.is_light > 0.5;

            unsafe {
                gl.use_program(Some(st.program));
                gl.uniform_1_f32(st.u_time.as_ref(), params.time);
                gl.uniform_2_f32(st.u_resolution.as_ref(), res_x, res_y);
                gl.uniform_2_f32(st.u_pointer.as_ref(), params.pointer_x, params.pointer_y);
                gl.uniform_1_f32(st.u_state.as_ref(), params.state);
                gl.uniform_1_f32(st.u_energy.as_ref(), params.energy);
                gl.uniform_1_f32(st.u_traffic.as_ref(), params.traffic);
                gl.uniform_1_f32(st.u_pulse.as_ref(), params.pulse);
                gl.uniform_1_f32(st.u_hero_mode.as_ref(), mode as f32);
                gl.uniform_3_f32(
                    st.u_tint_color.as_ref(),
                    params.tint_color[0],
                    params.tint_color[1],
                    params.tint_color[2],
                );
                gl.uniform_1_f32(st.u_tint_strength.as_ref(), params.tint_strength);
                gl.uniform_1_f32(st.u_brightness.as_ref(), params.brightness);
                gl.uniform_3_f32(
                    st.u_bg_color.as_ref(),
                    params.bg_color[0],
                    params.bg_color[1],
                    params.bg_color[2],
                );
                gl.uniform_1_f32(st.u_is_light.as_ref(), params.is_light);

                gl.enable(glow::MULTISAMPLE);
                gl.enable(glow::BLEND);
                gl.blend_equation_separate(glow::FUNC_ADD, glow::FUNC_ADD);
                if is_light_pass {
                    gl.blend_func_separate(
                        glow::SRC_ALPHA,
                        glow::ONE_MINUS_SRC_ALPHA,
                        glow::ONE,
                        glow::ONE_MINUS_SRC_ALPHA,
                    );
                } else {
                    gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
                }

                gl.bind_vertex_array(Some(st.vao));

                if is_chrome && !is_light_pass {
                    gl.enable(glow::DEPTH_TEST);
                    gl.depth_mask(true);
                    gl.clear(glow::DEPTH_BUFFER_BIT);
                    gl.enable(glow::CULL_FACE);
                    gl.cull_face(glow::BACK);
                    gl.uniform_1_f32(st.u_pass.as_ref(), 1.0);
                    gl.draw_elements(glow::TRIANGLES, draw_count, glow::UNSIGNED_INT, 0);
                } else if is_mobius {
                    gl.disable(glow::DEPTH_TEST);
                    gl.depth_mask(false);
                    gl.disable(glow::CULL_FACE);
                    gl.uniform_1_f32(st.u_pass.as_ref(), 1.0);
                    gl.draw_elements(glow::TRIANGLES, draw_count, glow::UNSIGNED_INT, 0);
                } else {
                    gl.disable(glow::DEPTH_TEST);
                    gl.depth_mask(false);
                    gl.enable(glow::CULL_FACE);
                    gl.cull_face(glow::FRONT);
                    gl.uniform_1_f32(st.u_pass.as_ref(), 0.0);
                    gl.draw_elements(glow::TRIANGLES, draw_count, glow::UNSIGNED_INT, 0);
                    gl.cull_face(glow::BACK);
                    gl.uniform_1_f32(st.u_pass.as_ref(), 1.0);
                    gl.draw_elements(glow::TRIANGLES, draw_count, glow::UNSIGNED_INT, 0);
                }

                gl.bind_vertex_array(None);
                gl.disable(glow::CULL_FACE);
                gl.disable(glow::DEPTH_TEST);
                gl.depth_mask(false);
                gl.use_program(None);
            }
        })),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gl33_shaders_transform_cleanly() {
        let vert = to_gl33(VERT_RAW);
        assert!(vert.starts_with("#version 330 core\n"));
        assert!(!vert.contains("#version 300 es"));
        assert!(!vert.contains("precision "));
        assert!(vert.contains("layout(location = 0) in vec2 aUV;"));
        assert!(vert.contains("layout(location = 1) in float aPart;"));

        let base_frag = to_gl33(FRAG_RAW);
        assert!(base_frag.starts_with("#version 330 core\n"));
        assert!(!base_frag.contains("#version 300 es"));
        assert!(!base_frag.contains("precision "));
        assert!(base_frag.contains("fwidth("));
        for &(from, _) in FRAG_CRYSTAL_REPLACEMENTS {
            assert_eq!(
                base_frag.matches(from).count(),
                1,
                "Expected exactly 1 occurrence of `{from}` in FRAG_RAW"
            );
        }

        let crystal_frag = build_gl33_frag(FRAG_RAW);
        for &(_, to) in FRAG_CRYSTAL_REPLACEMENTS {
            assert!(
                crystal_frag.contains(to),
                "Missing crystal replacement `{to}` in GL 3.3 fragment shader"
            );
        }
        // Preserve chrome opacity and unrelated 0.72 constants (framing/diagonals/chrome)
        assert!(crystal_frag.contains("alpha = clamp(0.94 * mask, 0.0, 1.0);"));
        assert!(crystal_frag.contains("R.x * 0.72 + R.y * 0.56"));
        assert!(crystal_frag.contains("rimOuter * 0.48 + rimRazor * 0.32"));
    }
}
