//! Thread drawn as yarn: each stitch a length of it, round, in the
//! thread's own color along its middle and darker to its edges, with
//! its plies, going down into the cloth at each end. A
//! shader of the app's own (`yarn.wgsl`) works out every dot of every
//! stitch, where the window is drawn by the graphics card.
//!
//! The canvas says what stitches there are ([`stitch`]) and where they
//! lie ([`Drawn`]); this keeps them where the shader reads them, put
//! there again only when they've changed.

use broidy_engine::model::Color;
use eframe::egui::{Rect, Shape, Vec2};
use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor, wgpu};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

/// How much room a stitch takes as the shader has it: ten numbers.
const STITCH: usize = 40;
/// And how what's drawn is placed: eight.
const PLACED: usize = 32;

/// A number no stitches have been given before: for telling whether the
/// ones to draw are the ones already kept.
pub fn version() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Adds a stitch to those to draw: from where to where (mm), in which
/// thread, how wide (mm).
pub fn stitch(all: &mut Vec<u8>, from: [f32; 2], to: [f32; 2], thread: Color, wide: f32) {
    // (Each stitch's twist starts where it happens to: side by side,
    // they aren't in step.)
    let seed = (from[0] * 12.9898 + from[1] * 78.233) % std::f32::consts::TAU;
    let color = [thread.r, thread.g, thread.b].map(|part| f32::from(part) / 255.0);
    let numbers = [
        from[0], from[1], to[0], to[1], color[0], color[1], color[2], 1.0, seed, wide,
    ];
    for number in numbers {
        all.extend_from_slice(&number.to_ne_bytes());
    }
}

/// What's kept between one drawing and the next.
struct Kept {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    places: HashMap<u64, Place>,
}

/// The stitches of one thing drawn, where the shader reads them.
struct Place {
    stitches: wgpu::Buffer,
    /// How many stitches there's room for, and how many there are.
    room: usize,
    count: usize,
    version: u64,
    placed: wgpu::Buffer,
    bound: wgpu::BindGroup,
}

/// Makes ready to draw yarn in the window drawn by `state`: once, the
/// first time. (As eframe draws a window where nothing else is asked:
/// one sample to a dot, and no depth.)
pub fn ready(state: &RenderState) {
    if state.renderer.read().callback_resources.contains::<Kept>() {
        return;
    }
    let device = &state.device;
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("yarn"),
        source: wgpu::ShaderSource::Wgsl(include_str!("yarn.wgsl").into()),
    });
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("yarn_placed"),
        entries: &[wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer {
                has_dynamic_offset: false,
                min_binding_size: std::num::NonZeroU64::new(PLACED as u64),
                ty: wgpu::BufferBindingType::Uniform,
            },
            count: None,
        }],
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some("yarn"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    // (Colors come already multiplied by how much of the dot is theirs.)
    let over = wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::One,
        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
        operation: wgpu::BlendOperation::Add,
    };
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("yarn"),
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            entry_point: Some("yarn_vertex"),
            module: &module,
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: STITCH as u64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![
                    0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32x2
                ],
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        },
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            cull_mode: None,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(if state.target_format.is_srgb() {
                "yarn_linear"
            } else {
                "yarn_gamma"
            }),
            targets: &[Some(wgpu::ColorTargetState {
                format: state.target_format,
                blend: Some(wgpu::BlendState {
                    color: over,
                    alpha: over,
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
            compilation_options: wgpu::PipelineCompilationOptions::default(),
        }),
        multiview_mask: None,
        cache: None,
    });
    state.renderer.write().callback_resources.insert(Kept {
        pipeline,
        layout,
        places: HashMap::new(),
    });
}

/// Stitches to draw as yarn.
pub struct Drawn {
    /// Which thing they're of: the stitches of each are kept apart.
    pub of: u64,
    /// The stitches (see [`stitch`]), and a number that's another
    /// whenever they are (see [`version`]).
    pub stitches: Arc<Vec<u8>>,
    pub version: u64,
    /// No more than so many of them, the first, are drawn: all, with
    /// none said.
    pub only: Option<usize>,
    /// Where the hoop's middle is from the corner of what's drawn in,
    /// points, how many points a millimetre is, and how large what's
    /// drawn in is, points.
    pub origin: Vec2,
    pub scale: f32,
    pub size: Vec2,
    /// The way across the cloth to where the light is, a step long, to
    /// the right and down as the screen goes: none, lit straight on.
    pub light: Vec2,
}

impl Drawn {
    /// To draw in `rect`.
    pub fn shape(self, rect: Rect) -> Shape {
        Shape::Callback(egui_wgpu::Callback::new_paint_callback(rect, self))
    }
}

impl CallbackTrait for Drawn {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        screen: &ScreenDescriptor,
        _encoder: &mut wgpu::CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let Some(kept) = resources.get_mut::<Kept>() else {
            return Vec::new();
        };
        let count = self.stitches.len() / STITCH;
        // (Room to spare: a stitch more, each time, isn't a buffer more.)
        if kept.places.get(&self.of).is_none_or(|place| place.room < count) {
            let room = (count * 3 / 2).max(1024);
            let stitches = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("yarn_stitches"),
                size: (room * STITCH) as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let placed = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("yarn_placed"),
                size: PLACED as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            let bound = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("yarn_placed"),
                layout: &kept.layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: placed.as_entire_binding(),
                }],
            });
            let place = Place {
                stitches,
                room,
                count: 0,
                version: 0,
                placed,
                bound,
            };
            kept.places.insert(self.of, place);
        }
        let Some(place) = kept.places.get_mut(&self.of) else {
            return Vec::new();
        };
        if place.version != self.version {
            queue.write_buffer(&place.stitches, 0, &self.stitches[..count * STITCH]);
            place.count = count;
            place.version = self.version;
        }
        let placed = [
            self.origin.x,
            self.origin.y,
            self.scale,
            screen.pixels_per_point,
            self.size.x,
            self.size.y,
            self.light.x,
            self.light.y,
        ];
        let bytes: Vec<u8> = placed.iter().flat_map(|number| number.to_ne_bytes()).collect();
        queue.write_buffer(&place.placed, 0, &bytes);
        Vec::new()
    }

    fn paint(
        &self,
        _info: eframe::egui::PaintCallbackInfo,
        pass: &mut wgpu::RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        let Some(place) = resources.get::<Kept>().and_then(|kept| {
            let place = kept.places.get(&self.of)?;
            pass.set_pipeline(&kept.pipeline);
            Some(place)
        }) else {
            return;
        };
        let count = self.only.map_or(place.count, |only| only.min(place.count));
        if count == 0 {
            return;
        }
        pass.set_bind_group(0, &place.bound, &[]);
        pass.set_vertex_buffer(0, place.stitches.slice(..(count * STITCH) as u64));
        pass.draw(0..4, 0..count as u32);
    }
}
