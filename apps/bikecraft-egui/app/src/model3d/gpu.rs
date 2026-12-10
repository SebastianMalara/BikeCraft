//! The wgpu renderer: an egui paint callback whose `prepare` draws the bodies into
//! an offscreen colour texture with its own depth buffer (4× MSAA where the
//! adapter allows it, resolved into an Rgba8Unorm texture egui samples as an
//! image). Lighting is computed in linear light and written gamma-encoded,
//! because egui reads native textures as gamma (not sRGB-aware) colours.
//! The same code runs on native (Metal, Vulkan, DX12) and in the browser (WebGPU,
//! or WebGL2 through wgpu's GL backend): one uniform buffer, 32-bit indices,
//! colours baked into the vertices, no storage buffers.
//!
//! Buffers are uploaded on the UI thread when the mesh or its style (colours,
//! hidden bodies, selection) changes; a frame only writes 192 bytes of uniforms.

use std::sync::Arc;

use eframe::egui_wgpu::{self, wgpu, CallbackTrait, RenderState};
use egui::{Color32, Rect};
use wgpu::util::DeviceExt;

use super::{cpu::LIGHT, Frame};

// egui-wgpu samples native textures as gamma-encoded Rgba8Unorm.
const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth24Plus;
const UNIFORM_FLOATS: usize = 48;

const SHADER: &str = r"
struct U {
    mvp: mat4x4<f32>,
    rot: mat4x4<f32>,
    plane: vec4<f32>,
    light: vec4<f32>,
    // Line pass: target width and height in pixels, half width in pixels, depth bias.
    line: vec4<f32>,
    line_color: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: U;

fn linear(c: vec3<f32>) -> vec3<f32> {
    let lo = c / 12.92;
    let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
    return select(hi, lo, c <= vec3<f32>(0.04045));
}

fn gamma(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(hi, lo, c <= vec3<f32>(0.0031308));
}

struct VOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color: vec3<f32>,
};

@vertex
fn vs(@location(0) pos: vec3<f32>, @location(1) normal: vec3<f32>, @location(2) color: vec4<f32>) -> VOut {
    var o: VOut;
    o.clip = u.mvp * vec4<f32>(pos, 1.0);
    o.world = pos;
    o.normal = (u.rot * vec4<f32>(normal, 0.0)).xyz;
    o.color = linear(color.rgb);
    return o;
}

@fragment
fn fs(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    if dot(in.world, u.plane.xyz) > u.plane.w {
        discard;
    }
    var n = normalize(in.normal);
    var k = 1.0;
    if !front {
        n = -n;
        k = 0.5;
    }
    let l = max(dot(n, u.light.xyz), 0.0);
    let h = normalize(u.light.xyz + vec3<f32>(0.0, 0.0, 1.0));
    let spec = pow(max(dot(n, h), 0.0), 40.0) * 0.18;
    let c = min((in.color * (0.38 + 0.66 * l) + vec3<f32>(spec)) * k, vec3<f32>(1.0));
    return vec4<f32>(gamma(c), 1.0);
}

@vertex
fn line_vs(@location(0) a: vec3<f32>, @location(1) b: vec3<f32>, @location(2) end_side: vec2<f32>) -> @builtin(position) vec4<f32> {
    let pa = u.mvp * vec4<f32>(a, 1.0);
    let pb = u.mvp * vec4<f32>(b, 1.0);
    let half_px = u.line.xy * 0.5;
    var d = (pb.xy - pa.xy) * half_px;
    if dot(d, d) < 1e-12 {
        d = vec2<f32>(1.0, 0.0);
    }
    let perp = normalize(vec2<f32>(-d.y, d.x));
    var p = mix(pa, pb, end_side.x);
    p = vec4<f32>(p.xy + perp * end_side.y * u.line.z / half_px, p.z - u.line.w, 1.0);
    return p;
}

@fragment
fn line_fs() -> @location(0) vec4<f32> {
    return vec4<f32>(gamma(u.line_color.rgb), 1.0);
}
";

struct Target {
    size: [u32; 2],
    msaa: Option<wgpu::TextureView>,
    resolve: wgpu::TextureView,
    depth: wgpu::TextureView,
    texture: egui::TextureId,
}

struct Mesh {
    /// The tab, the model and its style generation.
    key: (u64, Arc<super::Model>, u64, super::Tokens),
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

struct Lines {
    key: Arc<Vec<[f32; 3]>>,
    buffer: wgpu::Buffer,
    count: u32,
}

/// The renderer's GPU objects, kept in egui-wgpu's callback resources.
struct Gpu {
    pipeline: wgpu::RenderPipeline,
    lines: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bind: wgpu::BindGroup,
    samples: u32,
    target: Option<Target>,
    mesh: Option<Mesh>,
    outline: Option<Lines>,
}

impl Gpu {
    fn new(rs: &RenderState) -> Self {
        let device = &rs.device;
        let ok = |f: wgpu::TextureFormat| rs.adapter.get_texture_format_features(f).flags.sample_count_supported(4);
        let samples = if ok(COLOR) && ok(DEPTH) { 4 } else { 1 };
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("bikecraft-3d"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("bikecraft-3d"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("bikecraft-3d-uniforms"),
            size: (UNIFORM_FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("bikecraft-3d"),
            layout: &layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniforms.as_entire_binding() }],
        });
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("bikecraft-3d"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let depth = |write: bool| wgpu::DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(write),
            depth_compare: Some(wgpu::CompareFunction::LessEqual),
            stencil: wgpu::StencilState::default(),
            bias: wgpu::DepthBiasState::default(),
        };
        let multisample = wgpu::MultisampleState { count: samples, mask: !0, alpha_to_coverage_enabled: false };
        let targets = [Some(wgpu::ColorTargetState { format: COLOR, blend: None, write_mask: wgpu::ColorWrites::ALL })];
        let mesh_layout = wgpu::VertexBufferLayout {
            array_stride: 28,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4],
        };
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bikecraft-3d-mesh"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(mesh_layout)],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(depth(true)),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        let line_layout = wgpu::VertexBufferLayout {
            array_stride: 32,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x2],
        };
        let lines = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("bikecraft-3d-lines"),
            layout: Some(&pl),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("line_vs"),
                compilation_options: Default::default(),
                buffers: &[Some(line_layout)],
            },
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(depth(false)),
            multisample,
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("line_fs"),
                compilation_options: Default::default(),
                targets: &targets,
            }),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline, lines, uniforms, bind, samples, target: None, mesh: None, outline: None }
    }

    /// Size the offscreen textures and point egui's texture at the resolved one.
    fn ensure_target(&mut self, rs: &RenderState, renderer: &mut egui_wgpu::Renderer, size: [u32; 2]) -> egui::TextureId {
        if let Some(t) = &self.target {
            if t.size == size {
                return t.texture;
            }
        }
        let device = &rs.device;
        let extent = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        let texture = |label, samples, format, usage| {
            device
                .create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: samples,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&wgpu::TextureViewDescriptor::default())
        };
        let resolve =
            texture("bikecraft-3d-color", 1, COLOR, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let msaa = (self.samples > 1).then(|| texture("bikecraft-3d-msaa", self.samples, COLOR, wgpu::TextureUsages::RENDER_ATTACHMENT));
        let depth = texture("bikecraft-3d-depth", self.samples, DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT);
        let id = match &self.target {
            Some(t) => {
                renderer.update_egui_texture_from_wgpu_texture(device, &resolve, wgpu::FilterMode::Linear, t.texture);
                t.texture
            }
            None => renderer.register_native_texture(device, &resolve, wgpu::FilterMode::Linear),
        };
        self.target = Some(Target { size, msaa, resolve, depth, texture: id });
        id
    }

    /// Upload the visible bodies with their colours when the mesh or its style changed.
    fn ensure_mesh(&mut self, device: &wgpu::Device, f: &Frame) {
        if self
            .mesh
            .as_ref()
            .is_some_and(|m| m.key.0 == f.doc && Arc::ptr_eq(&m.key.1, &f.model) && m.key.2 == f.style && m.key.3 == f.tokens)
        {
            return;
        }
        let key = (f.doc, f.model.clone(), f.style, f.tokens);
        let m = &*f.model;
        let mut colors = vec![[0u8; 4]; m.vertices.len()];
        let mut indices: Vec<u32> = Vec::with_capacity(m.indices.len());
        for (bi, b) in m.bodies.iter().enumerate() {
            let c = f.color(bi).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
            let range = &m.indices[b.start..b.start + b.count];
            for &i in range {
                colors[i as usize] = [c[0], c[1], c[2], 255];
            }
            if f.visible[bi] {
                indices.extend_from_slice(range);
            }
        }
        let mut bytes = Vec::with_capacity(m.vertices.len() * 28);
        for (v, c) in m.vertices.iter().zip(&colors) {
            for x in v {
                bytes.extend_from_slice(&x.to_le_bytes());
            }
            bytes.extend_from_slice(c);
        }
        let ibytes: Vec<u8> = indices.iter().flat_map(|i| i.to_le_bytes()).collect();
        // An empty buffer is not allowed: keep one index for an all-hidden model.
        let ibytes = if ibytes.is_empty() { vec![0; 4] } else { ibytes };
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bikecraft-3d-vertices"),
            contents: &bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bikecraft-3d-indices"),
            contents: &ibytes,
            usage: wgpu::BufferUsages::INDEX,
        });
        self.mesh = Some(Mesh { key, vertices, indices: index_buffer, count: indices.len() as u32 });
    }

    /// Upload the section outline as screen-wide quads (two triangles per segment).
    fn ensure_outline(&mut self, device: &wgpu::Device, segs: Option<&Arc<Vec<[f32; 3]>>>) {
        let Some(segs) = segs.filter(|s| !s.is_empty()) else {
            self.outline = None;
            return;
        };
        if self.outline.as_ref().is_some_and(|l| Arc::ptr_eq(&l.key, segs)) {
            return;
        }
        let key = segs.clone();
        let mut bytes = Vec::with_capacity(segs.len() / 2 * 6 * 32);
        for pair in segs.as_chunks::<2>().0 {
            for (end, side) in [(0.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (0.0, -1.0), (1.0, 1.0), (0.0, 1.0)] {
                for x in pair[0].iter().chain(&pair[1]).chain(&[end, side]) {
                    bytes.extend_from_slice(&x.to_le_bytes());
                }
            }
        }
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("bikecraft-3d-outline"),
            contents: &bytes,
            usage: wgpu::BufferUsages::VERTEX,
        });
        self.outline = Some(Lines { key, buffer, count: (segs.len() / 2 * 6) as u32 });
    }
}

/// Column-major 4 × 4 matrices and the rest of the uniform block.
fn uniforms(f: &Frame, work: Rect, px: [u32; 2], ppp: f32, line: Color32) -> [f32; UNIFORM_FLOATS] {
    let v = &f.view;
    let (w, h) = (work.width(), work.height());
    let t = v.target;
    let ax = 2.0 * v.ppm / w;
    let ay = 2.0 * v.ppm / h;
    let bx = (v.origin.x - work.left()) * 2.0 / w - 1.0 - ax * super::dot(v.right, t);
    let by = 1.0 - (v.origin.y - work.top()) * 2.0 / h - ay * super::dot(v.up, t);
    // Depth: 0 nearest, 1 farthest, the whole model inside.
    let (lo, hi) = f.model.bounds();
    let reach =
        super::corners(lo, hi).iter().map(|c| super::dot(super::sub(*c, t), super::sub(*c, t)).sqrt()).fold(1.0f32, f32::max) * 1.05;
    let az = -0.5 / reach;
    let bz = 0.5 - az * super::dot(v.toward, t);
    // Rows of the matrix, written column by column.
    let rows = [
        [ax * v.right[0], ax * v.right[1], ax * v.right[2], bx],
        [ay * v.up[0], ay * v.up[1], ay * v.up[2], by],
        [az * v.toward[0], az * v.toward[1], az * v.toward[2], bz],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let rot = [
        [v.right[0], v.right[1], v.right[2], 0.0],
        [v.up[0], v.up[1], v.up[2], 0.0],
        [v.toward[0], v.toward[1], v.toward[2], 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let mut out = [0.0f32; UNIFORM_FLOATS];
    for c in 0..4 {
        for r in 0..4 {
            out[c * 4 + r] = rows[r][c];
            out[16 + c * 4 + r] = rot[r][c];
        }
    }
    let (n, pw) = f.section.plane().unwrap_or(([0.0; 3], f32::MAX));
    out[32..36].copy_from_slice(&[n[0], n[1], n[2], pw]);
    out[36..40].copy_from_slice(&[LIGHT[0], LIGHT[1], LIGHT[2], 0.0]);
    out[40..44].copy_from_slice(&[px[0] as f32, px[1] as f32, 1.1 * ppp, 0.0005]);
    let lc = egui::Rgba::from(line);
    out[44..48].copy_from_slice(&[lc.r(), lc.g(), lc.b(), 1.0]);
    out
}

/// The paint callback: everything it needs is uploaded; `prepare` records the pass.
struct Draw {
    uniforms: [f32; UNIFORM_FLOATS],
    mesh: bool,
    lines: bool,
}

impl CallbackTrait for Draw {
    fn prepare(
        &self,
        _device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen: &egui_wgpu::ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(gpu) = resources.get::<Gpu>() else { return Vec::new() };
        let Some(target) = &gpu.target else { return Vec::new() };
        let bytes: Vec<u8> = self.uniforms.iter().flat_map(|x| x.to_le_bytes()).collect();
        queue.write_buffer(&gpu.uniforms, 0, &bytes);
        let (view, resolve) = match &target.msaa {
            Some(m) => (m, Some(&target.resolve)),
            None => (&target.resolve, None),
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("bikecraft-3d"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: resolve,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &target.depth,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, &gpu.bind, &[]);
        if let (true, Some(m)) = (self.mesh, &gpu.mesh) {
            if m.count > 0 {
                pass.set_pipeline(&gpu.pipeline);
                pass.set_vertex_buffer(0, m.vertices.slice(..));
                pass.set_index_buffer(m.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.count, 0, 0..1);
            }
        }
        if let (true, Some(l)) = (self.lines, &gpu.outline) {
            pass.set_pipeline(&gpu.lines);
            pass.set_vertex_buffer(0, l.buffer.slice(..));
            pass.draw(0..l.count, 0..1);
        }
        Vec::new()
    }

    fn paint(&self, _info: egui::PaintCallbackInfo, _pass: &mut wgpu::RenderPass<'static>, _resources: &egui_wgpu::CallbackResources) {}
}

/// Draw the frame on the GPU over `work`; false when the canvas has no room.
pub(crate) fn paint(ui: &egui::Ui, painter: &egui::Painter, rs: &RenderState, work: Rect, f: &Frame) -> bool {
    let ppp = ui.pixels_per_point();
    let max = rs.device.limits().max_texture_dimension_2d;
    let px = [((work.width() * ppp).round() as u32).clamp(1, max), ((work.height() * ppp).round() as u32).clamp(1, max)];
    if work.width() < 1.0 || work.height() < 1.0 {
        return false;
    }
    let texture = {
        let mut renderer = rs.renderer.write();
        let mut gpu = renderer.callback_resources.remove::<Gpu>().unwrap_or_else(|| Gpu::new(rs));
        let id = gpu.ensure_target(rs, &mut renderer, px);
        gpu.ensure_mesh(&rs.device, f);
        gpu.ensure_outline(&rs.device, f.outline.as_ref());
        let lines = gpu.outline.is_some();
        renderer.callback_resources.insert(gpu);
        (id, lines)
    };
    let draw = Draw { uniforms: uniforms(f, work, px, ppp, f.tokens.accent), mesh: true, lines: texture.1 };
    painter.add(egui_wgpu::Callback::new_paint_callback(work, draw));
    painter.image(texture.0, work, Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), super::theme::TEXTURE_TINT);
    true
}
