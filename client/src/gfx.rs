//! Rendu wgpu (backend Vulkan) : ombres, maillages instanciés, particules et interface.

use crate::meshes::{self, MeshData, Vertex};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use shared::consts::*;
use std::sync::Arc;
use wgpu::util::DeviceExt;
use winit::window::Window;

pub const MESH_ARENA: usize = 0;
pub const MESH_CAR: usize = 1;
pub const MESH_BALL: usize = 2;
pub const MESH_SPHERE: usize = 3;
pub const MESH_DISC: usize = 4;

pub const KIND_LIT: f32 = 0.0;
pub const KIND_ARENA: f32 = 1.0;
pub const KIND_GLOW: f32 = 2.0;

const SAMPLES: u32 = 4;
const SHADOW_SIZE: u32 = 4096;
const MAX_INSTANCES: usize = 256;
const MAX_PARTICLES: usize = 8192;
const MAX_HUD: usize = 8192;
const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    light_vp: [[f32; 4]; 4],
    cam_pos: [f32; 4],
    light_dir: [f32; 4],
    cam_right: [f32; 4],
    cam_up: [f32; 4],
    misc: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct MeshInst {
    model: [[f32; 4]; 4],
    color: [f32; 4],
    params: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ParticleInst {
    pub pos_size: [f32; 4],
    pub color: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct HudInst {
    pub rect: [f32; 4],
    pub color: [f32; 4],
    pub params: [f32; 4],
}

pub struct Draw {
    pub mesh: usize,
    pub model: Mat4,
    pub color: [f32; 4],
    pub params: [f32; 4],
    pub shadow: bool,
}

pub struct Frame {
    pub view_proj: Mat4,
    pub cam_pos: Vec3,
    pub cam_right: Vec3,
    pub cam_up: Vec3,
    pub time: f32,
    pub draws: Vec<Draw>,
    pub particles: Vec<ParticleInst>,
    pub hud: Vec<HudInst>,
}

struct GpuMesh {
    vbuf: wgpu::Buffer,
    ibuf: wgpu::Buffer,
    count: u32,
}

pub struct Gfx {
    pub window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    msaa: wgpu::TextureView,
    depth: wgpu::TextureView,
    shadow_view: wgpu::TextureView,
    globals_buf: wgpu::Buffer,
    globals_bg: wgpu::BindGroup,
    shadow_bg: wgpu::BindGroup,
    mesh_pipe: wgpu::RenderPipeline,
    shadow_pipe: wgpu::RenderPipeline,
    particle_pipe: wgpu::RenderPipeline,
    hud_pipe: wgpu::RenderPipeline,
    meshes: Vec<GpuMesh>,
    inst_buf: wgpu::Buffer,
    particle_buf: wgpu::Buffer,
    hud_buf: wgpu::Buffer,
    light_vp: Mat4,
    light_dir: Vec3,
    pub backend: String,
}

fn targets(device: &wgpu::Device, config: &wgpu::SurfaceConfiguration) -> (wgpu::TextureView, wgpu::TextureView) {
    let make = |format, label| {
        device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: config.width, height: config.height, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: SAMPLES,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            })
            .create_view(&Default::default())
    };
    (make(config.format, "msaa"), make(DEPTH_FORMAT, "depth"))
}

impl Gfx {
    pub async fn new(window: Arc<Window>) -> Gfx {
        // Vulkan en priorité (MoltenVK sur macOS). Repli sur le backend natif si Vulkan est absent.
        let mut found = None;
        for backends in [wgpu::Backends::VULKAN, wgpu::Backends::all()] {
            let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor { backends, ..Default::default() });
            let Ok(surface) = instance.create_surface(window.clone()) else { continue };
            let adapter = instance
                .request_adapter(&wgpu::RequestAdapterOptions {
                    power_preference: wgpu::PowerPreference::HighPerformance,
                    compatible_surface: Some(&surface),
                    force_fallback_adapter: false,
                })
                .await;
            if let Some(adapter) = adapter {
                found = Some((surface, adapter));
                break;
            }
            eprintln!("Aucun adaptateur Vulkan trouvé : repli sur le backend graphique natif.");
        }
        let (surface, adapter) = found.expect("aucune carte graphique compatible");
        let info = adapter.get_info();
        let backend = format!("{:?} - {}", info.backend, info.name);

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor { label: Some("device"), ..Default::default() }, None)
            .await
            .expect("création du périphérique graphique");

        let size = window.inner_size();
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| f.is_srgb()).unwrap_or(caps.formats[0]);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        let (msaa, depth) = targets(&device, &config);

        let shadow_view = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("shadow"),
                size: wgpu::Extent3d { width: SHADOW_SIZE, height: SHADOW_SIZE, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            })
            .create_view(&Default::default());
        let shadow_smp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("shadow"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            compare: Some(wgpu::CompareFunction::LessEqual),
            ..Default::default()
        });

        let globals_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("globals"),
            size: std::mem::size_of::<Globals>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let globals_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("globals"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let shadow_bgl = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("shadow"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
            ],
        });
        let globals_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("globals"),
            layout: &globals_bgl,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: globals_buf.as_entire_binding() }],
        });
        let shadow_bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("shadow"),
            layout: &shadow_bgl,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&shadow_view) },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&shadow_smp) },
            ],
        });

        let src = include_str!("shaders.wgsl")
            .replace("ARENA_HX", &format!("{ARENA_HX:.1}"))
            .replace("ARENA_HY", &format!("{ARENA_HY:.1}"));
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("shaders"),
            source: wgpu::ShaderSource::Wgsl(src.into()),
        });

        let mesh_attrs = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x4];
        let inst_attrs = wgpu::vertex_attr_array![3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4];
        let mesh_buffers = [
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &mesh_attrs,
            },
            wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<MeshInst>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &inst_attrs,
            },
        ];
        let particle_attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        let particle_buffers = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<ParticleInst>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &particle_attrs,
        }];
        let hud_attrs = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let hud_buffers = [wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<HudInst>() as u64,
            step_mode: wgpu::VertexStepMode::Instance,
            attributes: &hud_attrs,
        }];

        let main_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("main"),
            bind_group_layouts: &[&globals_bgl, &shadow_bgl],
            push_constant_ranges: &[],
        });
        let globals_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("globals"),
            bind_group_layouts: &[&globals_bgl],
            push_constant_ranges: &[],
        });

        let primitive = wgpu::PrimitiveState { cull_mode: None, ..Default::default() };
        let multisample = wgpu::MultisampleState { count: SAMPLES, ..Default::default() };
        let depth_state = |write: bool, compare| {
            Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: write,
                depth_compare: compare,
                stencil: Default::default(),
                bias: Default::default(),
            })
        };
        let color_pipe = |label: &str,
                          layout: &wgpu::PipelineLayout,
                          vs: &str,
                          fs: &str,
                          buffers: &[wgpu::VertexBufferLayout],
                          blend: wgpu::BlendState,
                          depth: Option<wgpu::DepthStencilState>| {
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some(vs),
                    buffers,
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some(fs),
                    targets: &[Some(wgpu::ColorTargetState {
                        format,
                        blend: Some(blend),
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive,
                depth_stencil: depth,
                multisample,
                multiview: None,
                cache: None,
            })
        };
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::One,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let mesh_pipe = color_pipe(
            "mesh",
            &main_layout,
            "vs_mesh",
            "fs_mesh",
            &mesh_buffers,
            wgpu::BlendState::REPLACE,
            depth_state(true, wgpu::CompareFunction::Less),
        );
        let particle_pipe = color_pipe(
            "particles",
            &globals_layout,
            "vs_particle",
            "fs_particle",
            &particle_buffers,
            additive,
            depth_state(false, wgpu::CompareFunction::Less),
        );
        let hud_pipe = color_pipe(
            "hud",
            &globals_layout,
            "vs_hud",
            "fs_hud",
            &hud_buffers,
            wgpu::BlendState::ALPHA_BLENDING,
            depth_state(false, wgpu::CompareFunction::Always),
        );
        let shadow_pipe = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("shadow"),
            layout: Some(&globals_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_shadow"),
                buffers: &mesh_buffers,
                compilation_options: Default::default(),
            },
            fragment: None,
            primitive,
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 2, slope_scale: 2.0, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });

        let upload = |m: MeshData| GpuMesh {
            vbuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("vertices"),
                contents: bytemuck::cast_slice(&m.verts),
                usage: wgpu::BufferUsages::VERTEX,
            }),
            ibuf: device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some("indices"),
                contents: bytemuck::cast_slice(&m.idx),
                usage: wgpu::BufferUsages::INDEX,
            }),
            count: m.idx.len() as u32,
        };
        let meshes = vec![
            upload(meshes::arena()),
            upload(meshes::car()),
            upload(meshes::sphere(true)),
            upload(meshes::sphere(false)),
            upload(meshes::disc()),
        ];

        let dyn_buf = |label, size: usize| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let inst_buf = dyn_buf("instances", MAX_INSTANCES * std::mem::size_of::<MeshInst>());
        let particle_buf = dyn_buf("particles", MAX_PARTICLES * std::mem::size_of::<ParticleInst>());
        let hud_buf = dyn_buf("hud", MAX_HUD * std::mem::size_of::<HudInst>());

        // Lumière presque verticale : l'ombre du ballon indique où il va retomber.
        let light_dir = Vec3::new(0.22, 0.12, 1.0).normalize();
        let light_view = Mat4::look_at_rh(light_dir * 6000.0, Vec3::ZERO, Vec3::Y);
        let light_vp = Mat4::orthographic_rh(-5700.0, 5700.0, -5700.0, 5700.0, 100.0, 9000.0) * light_view;

        Gfx {
            window,
            surface,
            device,
            queue,
            config,
            msaa,
            depth,
            shadow_view,
            globals_buf,
            globals_bg,
            shadow_bg,
            mesh_pipe,
            shadow_pipe,
            particle_pipe,
            hud_pipe,
            meshes,
            inst_buf,
            particle_buf,
            hud_buf,
            light_vp,
            light_dir,
            backend,
        }
    }

    pub fn size(&self) -> (f32, f32) {
        (self.config.width as f32, self.config.height as f32)
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if w == 0 || h == 0 {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
        (self.msaa, self.depth) = targets(&self.device, &self.config);
    }

    /// Dessine une image. Si `shot` est fourni, l'image est écrite dans ce fichier PNG au lieu de l'écran.
    pub fn render(&mut self, frame: &Frame, shot: Option<&str>) {
        let (w, h) = (self.config.width, self.config.height);
        let mut surface_tex = None;
        let mut shot_tex = None;
        let target = if shot.is_some() {
            let t = self.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("capture"),
                size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: self.config.format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
            });
            let v = t.create_view(&Default::default());
            shot_tex = Some(t);
            v
        } else {
            match self.surface.get_current_texture() {
                Ok(t) => {
                    let v = t.texture.create_view(&Default::default());
                    surface_tex = Some(t);
                    v
                }
                Err(wgpu::SurfaceError::Timeout) => return,
                Err(_) => {
                    self.surface.configure(&self.device, &self.config);
                    return;
                }
            }
        };

        let globals = Globals {
            view_proj: frame.view_proj.to_cols_array_2d(),
            light_vp: self.light_vp.to_cols_array_2d(),
            cam_pos: frame.cam_pos.extend(1.0).to_array(),
            light_dir: self.light_dir.extend(0.0).to_array(),
            cam_right: frame.cam_right.extend(0.0).to_array(),
            cam_up: frame.cam_up.extend(0.0).to_array(),
            misc: [frame.time, 0.0, w as f32, h as f32],
        };
        self.queue.write_buffer(&self.globals_buf, 0, bytemuck::bytes_of(&globals));

        // Regroupe les instances par maillage, celles qui projettent une ombre en premier.
        let mut order: Vec<&Draw> = frame.draws.iter().take(MAX_INSTANCES).collect();
        order.sort_by_key(|d| (d.mesh, !d.shadow));
        let insts: Vec<MeshInst> = order
            .iter()
            .map(|d| MeshInst { model: d.model.to_cols_array_2d(), color: d.color, params: d.params })
            .collect();
        // (maillage, début, nombre avec ombre, nombre total)
        let mut groups: Vec<(usize, u32, u32, u32)> = Vec::new();
        for (i, d) in order.iter().enumerate() {
            match groups.last_mut() {
                Some(g) if g.0 == d.mesh => {
                    g.3 += 1;
                    g.2 += d.shadow as u32;
                }
                _ => groups.push((d.mesh, i as u32, d.shadow as u32, 1)),
            }
        }
        self.queue.write_buffer(&self.inst_buf, 0, bytemuck::cast_slice(&insts));
        let np = frame.particles.len().min(MAX_PARTICLES);
        self.queue.write_buffer(&self.particle_buf, 0, bytemuck::cast_slice(&frame.particles[..np]));
        let nh = frame.hud.len().min(MAX_HUD);
        self.queue.write_buffer(&self.hud_buf, 0, bytemuck::cast_slice(&frame.hud[..nh]));

        let mut enc = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("shadow"),
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_pipeline(&self.shadow_pipe);
            pass.set_bind_group(0, &self.globals_bg, &[]);
            pass.set_vertex_buffer(1, self.inst_buf.slice(..));
            for &(mesh, start, casting, _) in &groups {
                if casting > 0 {
                    let m = &self.meshes[mesh];
                    pass.set_vertex_buffer(0, m.vbuf.slice(..));
                    pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                    pass.draw_indexed(0..m.count, 0, start..start + casting);
                }
            }
        }
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.msaa,
                    resolve_target: Some(&target),
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.01, g: 0.012, b: 0.02, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            pass.set_bind_group(0, &self.globals_bg, &[]);
            pass.set_pipeline(&self.mesh_pipe);
            pass.set_bind_group(1, &self.shadow_bg, &[]);
            pass.set_vertex_buffer(1, self.inst_buf.slice(..));
            for &(mesh, start, _, total) in &groups {
                let m = &self.meshes[mesh];
                pass.set_vertex_buffer(0, m.vbuf.slice(..));
                pass.set_index_buffer(m.ibuf.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..m.count, 0, start..start + total);
            }
            if np > 0 {
                pass.set_pipeline(&self.particle_pipe);
                pass.set_vertex_buffer(0, self.particle_buf.slice(..));
                pass.draw(0..6, 0..np as u32);
            }
            if nh > 0 {
                pass.set_pipeline(&self.hud_pipe);
                pass.set_vertex_buffer(0, self.hud_buf.slice(..));
                pass.draw(0..6, 0..nh as u32);
            }
        }

        if let (Some(path), Some(tex)) = (shot, shot_tex.as_ref()) {
            let padded = (w * 4).div_ceil(256) * 256;
            let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("capture"),
                size: (padded * h) as u64,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &buf,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) },
                },
                wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
            );
            self.queue.submit([enc.finish()]);
            buf.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            self.device.poll(wgpu::Maintain::Wait);
            let data = buf.slice(..).get_mapped_range();
            let bgra = matches!(self.config.format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
            let mut rgba = Vec::with_capacity((w * h * 4) as usize);
            for row in 0..h {
                let start = (row * padded) as usize;
                for px in data[start..start + (w * 4) as usize].chunks_exact(4) {
                    if bgra {
                        rgba.extend_from_slice(&[px[2], px[1], px[0], 255]);
                    } else {
                        rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
                    }
                }
            }
            let file = std::fs::File::create(path).expect("création du fichier de capture");
            let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), w, h);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header().and_then(|mut wr| wr.write_image_data(&rgba)).expect("écriture PNG");
            println!("Capture enregistrée : {path}");
        } else {
            self.queue.submit([enc.finish()]);
            if let Some(t) = surface_tex {
                t.present();
            }
        }
    }
}
