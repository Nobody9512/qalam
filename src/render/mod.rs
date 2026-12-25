//! Hamma panel uchun umumiy renderer: to'rtburchaklar va belgilar, bitta pipeline.

mod atlas;
mod boxdraw;

use std::collections::HashMap;
use std::sync::Arc;

use winit::window::Window;

use crate::font::{CellMetrics, Font, Glyph, Pixels};
use atlas::Atlas;

/// RGBA, premultiplied emas.
pub type Color = [u8; 4];

pub const fn rgb(hex: u32) -> Color {
    [(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 255]
}

const MASK_ATLAS: u32 = 1024;
const COLOR_ATLAS: u32 = 512;

const KIND_SOLID: u32 = 0;
const KIND_MASK: u32 = 1;
const KIND_COLOR: u32 = 2;
const KIND_ROUND: u32 = 3;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Instance {
    pos: [i16; 2],
    size: [u16; 2],
    uv: [u16; 2],
    color: Color,
    kind: u32,
}

#[derive(Clone, Copy)]
struct Slot {
    left: i32,
    top: i32,
    size: [u16; 2],
    uv: [u16; 2],
    kind: u32,
}

/// Bitta kadr tarkibi. Har qatlamda chizish tartibi: `back`, `glyphs`, `front`.
pub struct Scene {
    font: Font,
    queue: wgpu::Queue,
    mask: Atlas,
    color: Atlas,
    slots: HashMap<(char, u8), Option<Slot>>,
    atlas_full: bool,
    back: Vec<Instance>,
    glyphs: Vec<Instance>,
    front: Vec<Instance>,
    /// Tugagan qatlamlar.
    done: Vec<Instance>,
}

impl Scene {
    pub fn cell(&self) -> CellMetrics {
        self.font.cell
    }

    /// Belgilar ostidagi to'rtburchak (fon).
    pub fn back(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color) {
        self.back.push(solid(x, y, w, h, color));
    }

    /// Keyingi chizilganlar shu paytgacha chizilgan hamma narsaning ustida turadi.
    pub fn next_layer(&mut self) {
        self.done.append(&mut self.back);
        self.done.append(&mut self.glyphs);
        self.done.append(&mut self.front);
    }

    /// Burchaklari yumaloq to'rtburchak, belgilar ostida.
    pub fn round(&mut self, x: i32, y: i32, w: u32, h: u32, radius: u16, color: Color) {
        self.back.push(Instance { uv: [radius, 0], kind: KIND_ROUND, ..solid(x, y, w, h, color) });
    }

    /// Belgilar ustidagi to'rtburchak (chiziqlar, kursor).
    pub fn front(&mut self, x: i32, y: i32, w: u32, h: u32, color: Color) {
        self.front.push(solid(x, y, w, h, color));
    }

    /// `x`, `y` — katakning yuqori chap burchagi.
    pub fn glyph(&mut self, x: i32, y: i32, ch: char, bold: bool, italic: bool, color: Color) {
        if ch == ' ' || ch == '\0' {
            return;
        }
        let key = (ch, bold as u8 | (italic as u8) << 1);
        let slot = match self.slots.get(&key) {
            Some(slot) => *slot,
            None => {
                let slot = self.rasterize(ch, bold, italic);
                self.slots.insert(key, slot);
                slot
            }
        };
        if let Some(s) = slot {
            self.glyphs.push(Instance {
                pos: [(x + s.left) as i16, (y + self.font.cell.baseline - s.top) as i16],
                size: s.size,
                uv: s.uv,
                color,
                kind: s.kind,
            });
        }
    }

    fn rasterize(&mut self, ch: char, bold: bool, italic: bool) -> Option<Slot> {
        let cell = self.font.cell;
        let g = match boxdraw::draw(ch, &cell) {
            Some(px) => Glyph {
                left: 0,
                top: cell.baseline,
                width: cell.width,
                height: cell.height,
                pixels: Pixels::Mask(px),
            },
            None => self.font.glyph(ch, bold, italic)?,
        };
        let (atlas, px, kind) = match &g.pixels {
            Pixels::Mask(px) => (&mut self.mask, px, KIND_MASK),
            Pixels::Color(px) => (&mut self.color, px, KIND_COLOR),
        };
        let uv = atlas.insert(&self.queue, g.width, g.height, px);
        self.atlas_full |= uv.is_none();
        Some(Slot {
            left: g.left,
            top: g.top,
            size: [g.width as u16, g.height as u16],
            uv: uv?,
            kind,
        })
    }

    fn begin(&mut self) {
        self.done.clear();
        self.back.clear();
        self.glyphs.clear();
        self.front.clear();
        self.atlas_full = false;
    }

    fn forget_glyphs(&mut self) {
        self.slots.clear();
        self.mask.clear();
        self.color.clear();
    }
}

fn solid(x: i32, y: i32, w: u32, h: u32, color: Color) -> Instance {
    Instance {
        pos: [x as i16, y as i16],
        size: [w as u16, h as u16],
        uv: [0, 0],
        color,
        kind: KIND_SOLID,
    }
}

pub struct Renderer {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    bind_group: wgpu::BindGroup,
    screen: wgpu::Buffer,
    instances: wgpu::Buffer,
    pub scene: Scene,
}

pub enum Frame {
    Presented,
    /// Oyna ko'rinmayapti yoki surface hozir band.
    Skipped,
    /// Surface qayta sozlandi, yana chizish kerak.
    Retry,
}

impl Renderer {
    pub fn new(window: Arc<Window>, font: Font) -> Result<Renderer, Box<dyn std::error::Error>> {
        let size = window.inner_size();
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        desc.backends = wgpu::Backends::VULKAN | wgpu::Backends::METAL;
        let instance = wgpu::Instance::new(desc);
        let surface = instance.create_surface(window)?;
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            compatible_surface: Some(&surface),
            ..Default::default()
        }))?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                memory_hints: wgpu::MemoryHints::MemoryUsage,
                ..Default::default()
            }))?;

        let caps = surface.get_capabilities(&adapter);
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("GPU bu oynaga chiza olmaydi")?;
        // sRGB'siz format: ranglar terminallardagi kabi aralashadi.
        config.format = caps
            .formats
            .iter()
            .copied()
            .find(|f| f.remove_srgb_suffix() == *f)
            .unwrap_or(config.format);
        config.desired_maximum_frame_latency = 1;
        config.present_mode = [wgpu::PresentMode::Mailbox, wgpu::PresentMode::Fifo]
            .into_iter()
            .find(|m| caps.present_modes.contains(m))
            .unwrap_or(config.present_mode);
        if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied) {
            config.alpha_mode = wgpu::CompositeAlphaMode::PreMultiplied;
        }
        surface.configure(&device, &config);

        let mask = Atlas::new(&device, MASK_ATLAS, wgpu::TextureFormat::R8Unorm);
        let color = Atlas::new(&device, COLOR_ATLAS, wgpu::TextureFormat::Rgba8Unorm);
        let screen = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("screen"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipeline = pipeline(&device, config.format);
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: screen.as_entire_binding() },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(
                        &mask.texture.create_view(&Default::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        &color.texture.create_view(&Default::default()),
                    ),
                },
            ],
        });
        let instances = instance_buffer(&device, 256 * 1024);

        let renderer = Renderer {
            surface,
            device,
            config,
            pipeline,
            bind_group,
            screen,
            instances,
            scene: Scene {
                font,
                queue,
                mask,
                color,
                slots: HashMap::new(),
                atlas_full: false,
                back: Vec::new(),
                glyphs: Vec::new(),
                front: Vec::new(),
                done: Vec::new(),
            },
        };
        renderer.write_screen_size();
        Ok(renderer)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.config.width, self.config.height)
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 || (width, height) == self.size() {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.write_screen_size();
    }

    pub fn set_font(&mut self, font: Font) {
        self.scene.font = font;
        self.scene.forget_glyphs();
    }

    /// `build` kadrni to'ldiradi. Atlas to'lib qolsa, u tozalanib yana bir marta chaqiriladi.
    pub fn draw(&mut self, clear: Color, opacity: f32, build: impl Fn(&mut Scene)) -> Frame {
        use wgpu::CurrentSurfaceTexture as Current;
        let target = match self.surface.get_current_texture() {
            Current::Success(t) => t,
            Current::Suboptimal(t) => {
                drop(t);
                self.surface.configure(&self.device, &self.config);
                return Frame::Retry;
            }
            Current::Outdated | Current::Lost => {
                self.surface.configure(&self.device, &self.config);
                return Frame::Retry;
            }
            Current::Timeout | Current::Occluded | Current::Validation => return Frame::Skipped,
        };

        self.scene.begin();
        build(&mut self.scene);
        if self.scene.atlas_full {
            self.scene.forget_glyphs();
            self.scene.begin();
            build(&mut self.scene);
        }
        let count = self.upload();

        let alpha = opacity as f64;
        let channel = |i: usize| clear[i] as f64 / 255.0 * alpha;
        let view = target.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: channel(0),
                            g: channel(1),
                            b: channel(2),
                            a: alpha,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.bind_group, &[]);
            pass.set_vertex_buffer(0, self.instances.slice(..));
            pass.draw(0..4, 0..count);
        }
        self.scene.queue.submit([encoder.finish()]);
        self.scene.queue.present(target);
        Frame::Presented
    }

    fn upload(&mut self) -> u32 {
        self.scene.next_layer();
        let data: &[u8] = bytemuck::cast_slice(&self.scene.done);
        let size = data.len() as u64;
        if size > self.instances.size() {
            self.instances = instance_buffer(&self.device, size.next_power_of_two());
        }
        if !data.is_empty() {
            self.scene.queue.write_buffer(&self.instances, 0, data);
        }
        self.scene.done.len() as u32
    }

    fn write_screen_size(&self) {
        let size = [1.0 / self.config.width as f32, 1.0 / self.config.height as f32, 0.0, 0.0f32];
        self.scene.queue.write_buffer(&self.screen, 0, bytemuck::bytes_of(&size));
    }
}

fn instance_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("instances"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn pipeline(device: &wgpu::Device, format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
    let shader = device.create_shader_module(wgpu::include_wgsl!("shader.wgsl"));
    let attributes = wgpu::vertex_attr_array![
        0 => Sint16x2, 1 => Uint16x2, 2 => Uint16x2, 3 => Unorm8x4, 4 => Uint32
    ];
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: size_of::<Instance>() as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &attributes,
            })],
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..Default::default()
        },
        depth_stencil: None,
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}
