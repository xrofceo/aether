//! Pure-Rust transparent blown-glass `egui-wgpu` paint callback renderer.
//!
//! Targets: `eframe = "0.31"`, `egui_wgpu = "0.31"`, `wgpu = "24"`.
//!
//! Usage in `eframe::App`:
//! - Optional eager registration in `App::new` (recommended when enabling `depth_buffer: 24`):
//!   ```rust,ignore
//!   if let Some(rs) = cc.wgpu_render_state.as_ref() {
//!       shader_view::register_glass_resources(rs, Some(wgpu::TextureFormat::Depth24Plus));
//!   }
//!   ```
//! - Each frame inside `ui`:
//!   ```rust,ignore
//!   let cb = shader_view::glass_paint_callback(rect, params, target_format, depth_format);
//!   ui.painter().add(cb);
//!   ```
//!
//! If `register_glass_resources` was not called, `GlassPaintCallback::prepare` lazily
//! creates the mesh buffers, uniform buffers, and all 4 render pipelines using the
//! callback's `target_format` and `depth_format`.

use eframe::egui;
use eframe::egui_wgpu::{self, wgpu};

const U_SEGS: u32 = 144;
const V_SEGS: u32 = 28;
const PART_COUNT: u32 = 3;

const UNIFORM_SIZE_BYTES: usize = 96;

/// CPU-side parameters packed directly into the 16-byte aligned WGSL `Uniforms` struct.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GlassUniformParams {
    /// Elapsed animation time in seconds (already scaled by speed/state flow on CPU).
    pub time: f32,
    /// Viewport width in physical pixels.
    pub res_x: f32,
    /// Viewport height in physical pixels.
    pub res_y: f32,
    /// Connection state: `0.0` disconnected, `1.0` connecting, `2.0` connected.
    pub state: f32,
    /// Normalized pointer X in `[-1.0, 1.0]`.
    pub pointer_x: f32,
    /// Normalized pointer Y in `[-1.0, 1.0]` (up = `+1.0`).
    pub pointer_y: f32,
    /// Continuous energy in `[0.0, 1.0]`.
    pub energy: f32,
    /// Live throughput reactivity in `[0.0, 1.0]`.
    pub traffic: f32,
    /// Expanding shockwave progress in `[0.0, 1.0]`.
    pub pulse: f32,
    /// Hero visual mode `0..=8`:
    /// 0 Liquid Glass, 1 Chrome Silk, 2 Prism Crystal, 3 Obsidian Knot,
    /// 4 Orbital Rings, 5 Glass Horizon, 6 Liquid Lens, 7 Mobius Glass, 8 Traffic Aurora.
    pub hero_mode: f32,
    /// Color tint strength in `[0.0, 1.0]`.
    pub tint_strength: f32,
    /// Luminance multiplier in `[0.45, 1.5]`.
    pub brightness: f32,
    /// `0.0` for dark theme, `1.0` for light theme (Nordic Frost smoked slate).
    pub is_light: f32,
    /// Motion speed multiplier (stored in uniform buffer for layout parity).
    pub speed: f32,
    /// Normalized RGB tint color.
    pub tint_color: [f32; 3],
    /// Normalized RGB background color.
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

impl GlassUniformParams {
    /// Serializes the struct into the exact 96-byte little-endian WGSL uniform layout.
    pub fn to_wgsl_bytes(&self, pass_mode: f32, is_srgb: bool) -> [u8; UNIFORM_SIZE_BYTES] {
        let mut out = [0u8; UNIFORM_SIZE_BYTES];
        let mut write = |offset: usize, v: f32| {
            out[offset..offset + 4].copy_from_slice(&v.to_le_bytes());
        };
        // Row 0 (0..16)
        write(0, self.time);
        write(4, self.res_x.max(1.0));
        write(8, self.res_y.max(1.0));
        write(12, self.state);
        // Row 1 (16..32)
        write(16, self.pointer_x);
        write(20, self.pointer_y);
        write(24, self.energy);
        write(28, self.traffic);
        // Row 2 (32..48)
        write(32, self.pulse);
        write(36, pass_mode);
        write(40, self.hero_mode);
        write(44, self.tint_strength);
        // Row 3 (48..64)
        write(48, self.brightness);
        write(52, self.is_light);
        write(56, self.speed);
        write(60, if is_srgb { 1.0 } else { 0.0 }); // is_srgb
        // tint_color: vec4<f32> (64..80)
        write(64, self.tint_color[0]);
        write(68, self.tint_color[1]);
        write(72, self.tint_color[2]);
        write(76, 1.0);
        // bg_color: vec4<f32> (80..96)
        write(80, self.bg_color[0]);
        write(84, self.bg_color[1]);
        write(88, self.bg_color[2]);
        write(92, 1.0);
        out
    }
}

/// GPU resources stored inside `egui_wgpu::Renderer::callback_resources`.
pub struct GlassGpuResources {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    single_index_count: u32,

    back_uniform_buffer: wgpu::Buffer,
    front_uniform_buffer: wgpu::Buffer,
    back_bind_group: wgpu::BindGroup,
    front_bind_group: wgpu::BindGroup,

    /// Pass 0: back inner wall (cull Front, premultiplied alpha blend, no depth write).
    glass_back_pipeline: wgpu::RenderPipeline,
    /// Pass 1: front outer wall (cull Back, premultiplied alpha blend, no depth write).
    glass_front_pipeline: wgpu::RenderPipeline,
    /// Mobius Glass (mode 7): no face culling, double-sided shading, premultiplied alpha.
    mobius_pipeline: wgpu::RenderPipeline,
    /// Chrome Silk (mode 1): cull Back, depth test/write enabled when `depth_format` is `Some`.
    chrome_pipeline: wgpu::RenderPipeline,

    target_format: wgpu::TextureFormat,
    depth_format: Option<wgpu::TextureFormat>,
}

impl GlassGpuResources {
    /// Creates all GPU buffers and the 4 render pipelines for the given attachment formats.
    pub fn new(
        device: &wgpu::Device,
        target_format: wgpu::TextureFormat,
        depth_format: Option<wgpu::TextureFormat>,
    ) -> Self {
        let (vertex_bytes, index_bytes, index_count, single_index_count) =
            build_closed_lenticular_mesh_bytes();

        let vertex_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aether_glass_vbo"),
            size: vertex_bytes.len() as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        vertex_buffer
            .slice(..)
            .get_mapped_range_mut()
            .copy_from_slice(&vertex_bytes);
        vertex_buffer.unmap();

        let index_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aether_glass_ibo"),
            size: index_bytes.len() as u64,
            usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: true,
        });
        index_buffer
            .slice(..)
            .get_mapped_range_mut()
            .copy_from_slice(&index_bytes);
        index_buffer.unmap();

        let back_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aether_glass_uniform_back"),
            size: UNIFORM_SIZE_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let front_uniform_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("aether_glass_uniform_front"),
            size: UNIFORM_SIZE_BYTES as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("aether_glass_bgl"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: wgpu::BufferSize::new(UNIFORM_SIZE_BYTES as u64),
                },
                count: None,
            }],
        });

        let back_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("aether_glass_bg_back"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: back_uniform_buffer.as_entire_binding(),
            }],
        });

        let front_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("aether_glass_bg_front"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: front_uniform_buffer.as_entire_binding(),
            }],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("aether_glass_pipeline_layout"),
            bind_group_layouts: &[&bind_group_layout],
            push_constant_ranges: &[],
        });

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("aether_glass_wgsl"),
            source: wgpu::ShaderSource::Wgsl(include_str!("glass.wgsl").into()),
        });

        let make_depth_state = |depth_write: bool, compare: wgpu::CompareFunction| {
            depth_format.map(|format| wgpu::DepthStencilState {
                format,
                depth_write_enabled: depth_write,
                depth_compare: compare,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            })
        };

        let glass_back_pipeline = create_pipeline(
            device,
            &pipeline_layout,
            &shader,
            "aether_glass_back_pipeline",
            target_format,
            Some(wgpu::Face::Front),
            make_depth_state(false, wgpu::CompareFunction::Always),
        );

        let glass_front_pipeline = create_pipeline(
            device,
            &pipeline_layout,
            &shader,
            "aether_glass_front_pipeline",
            target_format,
            Some(wgpu::Face::Back),
            make_depth_state(false, wgpu::CompareFunction::Always),
        );

        let mobius_pipeline = create_pipeline(
            device,
            &pipeline_layout,
            &shader,
            "aether_glass_mobius_pipeline",
            target_format,
            None,
            make_depth_state(false, wgpu::CompareFunction::Always),
        );

        let chrome_pipeline = create_pipeline(
            device,
            &pipeline_layout,
            &shader,
            "aether_glass_chrome_pipeline",
            target_format,
            Some(wgpu::Face::Back),
            make_depth_state(true, wgpu::CompareFunction::Less),
        );

        Self {
            vertex_buffer,
            index_buffer,
            index_count,
            single_index_count,
            back_uniform_buffer,
            front_uniform_buffer,
            back_bind_group,
            front_bind_group,
            glass_back_pipeline,
            glass_front_pipeline,
            mobius_pipeline,
            chrome_pipeline,
            target_format,
            depth_format,
        }
    }
}

/// Registers (or replaces) `GlassGpuResources` in `egui_wgpu::RenderState::renderer`.
pub fn register_glass_resources(
    render_state: &egui_wgpu::RenderState,
    depth_format: Option<wgpu::TextureFormat>,
) {
    let resources = GlassGpuResources::new(&render_state.device, render_state.target_format, depth_format);
    render_state
        .renderer
        .write()
        .callback_resources
        .insert(resources);
}

/// Convenience helper returning an `egui::PaintCallback` ready for `ui.painter().add(...)`.
pub fn glass_paint_callback(
    rect: egui::Rect,
    params: GlassUniformParams,
    target_format: wgpu::TextureFormat,
    depth_format: Option<wgpu::TextureFormat>,
) -> egui::PaintCallback {
    egui_wgpu::Callback::new_paint_callback(
        rect,
        GlassPaintCallback {
            params,
            target_format,
            depth_format,
        },
    )
}

/// `egui_wgpu::CallbackTrait` implementation rendering Aether's blown-glass shader.
pub struct GlassPaintCallback {
    pub params: GlassUniformParams,
    pub target_format: wgpu::TextureFormat,
    pub depth_format: Option<wgpu::TextureFormat>,
}

impl GlassPaintCallback {
    #[allow(dead_code)]
    pub fn new(
        params: GlassUniformParams,
        target_format: wgpu::TextureFormat,
        depth_format: Option<wgpu::TextureFormat>,
    ) -> Self {
        Self {
            params,
            target_format,
            depth_format,
        }
    }
}

impl egui_wgpu::CallbackTrait for GlassPaintCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let needs_init = match callback_resources.get::<GlassGpuResources>() {
            Some(res) => {
                res.target_format != self.target_format || res.depth_format != self.depth_format
            }
            None => true,
        };

        if needs_init {
            let res = GlassGpuResources::new(device, self.target_format, self.depth_format);
            callback_resources.insert(res);
        }

        if let Some(res) = callback_resources.get::<GlassGpuResources>() {
            let is_srgb = self.target_format.is_srgb();
            let back_bytes = self.params.to_wgsl_bytes(0.0, is_srgb);
            let front_bytes = self.params.to_wgsl_bytes(1.0, is_srgb);
            queue.write_buffer(&res.back_uniform_buffer, 0, &back_bytes);
            queue.write_buffer(&res.front_uniform_buffer, 0, &front_bytes);
        }

        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(res) = callback_resources.get::<GlassGpuResources>() else {
            return;
        };

        let mode = self.params.hero_mode.round().max(0.0) as i32;
        let is_chrome = mode == 1;
        let is_mobius = mode == 7;
        let is_multi_part = mode == 4 || mode == 8;
        let is_light = self.params.is_light > 0.5;
        let draw_count = if is_multi_part {
            res.index_count
        } else {
            res.single_index_count
        };

        render_pass.set_vertex_buffer(0, res.vertex_buffer.slice(..));
        render_pass.set_index_buffer(res.index_buffer.slice(..), wgpu::IndexFormat::Uint32);

        if is_chrome && !is_light {
            // Liquid Chrome: single metallic pass (depth-tested when depth_format is Some)
            render_pass.set_pipeline(&res.chrome_pipeline);
            render_pass.set_bind_group(0, &res.front_bind_group, &[]);
            render_pass.draw_indexed(0..draw_count, 0, 0..1);
        } else if is_mobius {
            // Non-orientable Mobius Glass: single double-sided pass, no culling
            render_pass.set_pipeline(&res.mobius_pipeline);
            render_pass.set_bind_group(0, &res.front_bind_group, &[]);
            render_pass.draw_indexed(0..draw_count, 0, 0..1);
        } else {
            // Transparent blown borosilicate glass: back inner wall -> front outer wall
            render_pass.set_pipeline(&res.glass_back_pipeline);
            render_pass.set_bind_group(0, &res.back_bind_group, &[]);
            render_pass.draw_indexed(0..draw_count, 0, 0..1);

            render_pass.set_pipeline(&res.glass_front_pipeline);
            render_pass.set_bind_group(0, &res.front_bind_group, &[]);
            render_pass.draw_indexed(0..draw_count, 0, 0..1);
        }
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    layout: &wgpu::PipelineLayout,
    shader: &wgpu::ShaderModule,
    label: &str,
    target_format: wgpu::TextureFormat,
    cull_mode: Option<wgpu::Face>,
    depth_stencil: Option<wgpu::DepthStencilState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: 12, // vec2<f32> uv (8 bytes) + f32 part (4 bytes)
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &[
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32x2,
                        offset: 0,
                        shader_location: 0,
                    },
                    wgpu::VertexAttribute {
                        format: wgpu::VertexFormat::Float32,
                        offset: 8,
                        shader_location: 1,
                    },
                ],
            }],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                // Both dark and light paths emit premultiplied alpha.
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            strip_index_format: None,
            front_face: wgpu::FrontFace::Ccw,
            cull_mode,
            unclipped_depth: false,
            polygon_mode: wgpu::PolygonMode::Fill,
            conservative: false,
        },
        depth_stencil,
        multisample: wgpu::MultisampleState::default(),
        multiview: None,
        cache: None,
    })
}

/// Generates the closed lenticular cross-section mesh matching `useRibbonShader.ts`:
/// `U_SEGS = 96`, `V_SEGS = 18`, `PART_COUNT = 3`.
///
/// Interleaved vertex layout: `[u: f32, v: f32, part: f32]` (12 bytes/vertex).
/// Returns `(vertex_bytes, index_bytes, total_index_count, single_index_count)`.
fn build_closed_lenticular_mesh_bytes() -> (Vec<u8>, Vec<u8>, u32, u32) {
    let cols = U_SEGS + 1;
    let rows = V_SEGS + 1;
    let verts_per_part = cols * rows;
    let total_verts = verts_per_part * PART_COUNT;
    let indices_per_part = U_SEGS * V_SEGS * 6;
    let total_indices = indices_per_part * PART_COUNT;

    let mut vertex_bytes = Vec::with_capacity(total_verts as usize * 12);
    let mut index_bytes = Vec::with_capacity(total_indices as usize * 4);

    for part in 0..PART_COUNT {
        let base_vertex = part * verts_per_part;
        let part_f = part as f32;

        for ui in 0..cols {
            let u = ui as f32 / U_SEGS as f32;
            for vi in 0..rows {
                let v = vi as f32 / V_SEGS as f32;
                vertex_bytes.extend_from_slice(&u.to_le_bytes());
                vertex_bytes.extend_from_slice(&v.to_le_bytes());
                vertex_bytes.extend_from_slice(&part_f.to_le_bytes());
            }
        }

        for ui in 0..U_SEGS {
            for vi in 0..V_SEGS {
                let a = base_vertex + ui * rows + vi;
                let b = base_vertex + (ui + 1) * rows + vi;
                let c = base_vertex + (ui + 1) * rows + (vi + 1);
                let d = base_vertex + ui * rows + (vi + 1);

                // Outward CCW winding matching vertex shader frame (T x dA points outward)
                index_bytes.extend_from_slice(&a.to_le_bytes());
                index_bytes.extend_from_slice(&b.to_le_bytes());
                index_bytes.extend_from_slice(&d.to_le_bytes());

                index_bytes.extend_from_slice(&b.to_le_bytes());
                index_bytes.extend_from_slice(&c.to_le_bytes());
                index_bytes.extend_from_slice(&d.to_le_bytes());
            }
        }
    }

    (vertex_bytes, index_bytes, total_indices, indices_per_part)
}
