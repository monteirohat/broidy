//! A copy of the app drawn with no window: by the graphics card, into
//! a picture kept there, and read back from it.
//!
//! A frame of a video is drawn twice over. First the copy's own window,
//! whole, as the window draws itself (thread as yarn too): into a
//! picture as large as the window. Then the frame: what the camera sees
//! of that picture, and over it the video's own (its band and words),
//! drawn at the frame's size; that one is read back, red, green, blue
//! and alpha of each dot.

use eframe::egui;
use eframe::egui_wgpu::{self, RenderState, ScreenDescriptor, wgpu};
use std::time::Duration;

/// How long the graphics card is waited for.
const PATIENCE: Duration = Duration::from_secs(10);

/// Waits for what the graphics card's library answers later: on a
/// computer it has its answer at once, or soon.
fn wait<F: std::future::Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(answer) = future.as_mut().poll(&mut context) {
            return answer;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A picture on the graphics card, to draw into.
struct Picture {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
    size: [u32; 2],
}

impl Picture {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat, size: [u32; 2]) -> Picture {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a video's picture"),
            size: wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Picture { texture, view, size }
    }
}

/// What a copy of the app is drawn with, out of sight.
pub struct Screen {
    state: RenderState,
    /// The copy's window as last drawn.
    window: Option<Picture>,
    /// What draws the frame over it, and the name it knows the window's
    /// picture by.
    over: egui_wgpu::Renderer,
    seen: Option<egui::TextureId>,
    frame: Option<(Picture, wgpu::Buffer)>,
}

/// One drawing of an `egui::Context`, to be drawn.
pub struct Drawn<'a> {
    pub ctx: &'a egui::Context,
    pub shapes: Vec<egui::epaint::ClippedShape>,
    pub pixels_per_point: f32,
    /// How large it is, in dots.
    pub size: [u32; 2],
}

impl Screen {
    /// Finds a graphics card that draws without a window: none, and
    /// why, where there isn't one.
    pub fn new() -> Result<Screen, String> {
        let setup = egui_wgpu::WgpuSetup::CreateNew(egui_wgpu::WgpuSetupCreateNew::without_display_handle());
        let instance = wait(setup.new_instance());
        let config = egui_wgpu::WgpuConfiguration {
            wgpu_setup: setup,
            ..Default::default()
        };
        let state = wait(RenderState::create(&config, &instance, None, options())).map_err(|why| why.to_string())?;
        let over = egui_wgpu::Renderer::new(&state.device, state.target_format, options());
        Ok(Screen {
            state,
            window: None,
            over,
            seen: None,
            frame: None,
        })
    }

    /// What draws here, for whoever asks why a video is slow: the
    /// graphics card's name, how it's reached, what kind it is and its
    /// driver, and what the library checks of what's asked of it (more
    /// in a build for trying things out than in the app as it's given).
    pub fn drawn_by(&self) -> String {
        let info = self.state.adapter.get_info();
        let checks = wgpu::InstanceFlags::from_build_config().with_env();
        format!(
            "{} ({:?}, {:?}; driver {:?} {:?}; checks {:?})",
            info.name, info.backend, info.device_type, info.driver, info.driver_info, checks
        )
    }

    /// What the copy's window is drawn by: for what draws there with a
    /// shader of its own to be made ready.
    pub fn state(&self) -> &RenderState {
        &self.state
    }

    /// The pictures a drawing of the copy's window brought: kept, for
    /// the frames drawn from here on. (After every drawing, whether or
    /// not a frame is taken of it.)
    pub fn takes(&mut self, textures: &egui::TexturesDelta) {
        let mut renderer = self.state.renderer.write();
        for (id, images) in &textures.set {
            for image in images {
                renderer.update_texture(&self.state.device, &self.state.queue, *id, image);
            }
        }
    }

    /// And those it has done with: let go, once the drawing is drawn.
    pub fn lets_go(&mut self, textures: &egui::TexturesDelta) {
        let mut renderer = self.state.renderer.write();
        for id in &textures.free {
            renderer.free_texture(id);
        }
    }

    /// Draws the copy's window, whole, into the picture the frame is
    /// made from. The name the frame's own drawing knows it by.
    pub fn window(&mut self, drawn: Drawn<'_>) -> egui::TextureId {
        let device = &self.state.device;
        if self.window.as_ref().is_none_or(|picture| picture.size != drawn.size) {
            let picture = Picture::new(device, self.state.target_format, drawn.size);
            match self.seen {
                Some(id) => {
                    (self.over).update_egui_texture_from_wgpu_texture(
                        device,
                        &picture.view,
                        wgpu::FilterMode::Linear,
                        id,
                    );
                }
                None => {
                    self.seen =
                        Some((self.over).register_native_texture(device, &picture.view, wgpu::FilterMode::Linear));
                }
            }
            self.window = Some(picture);
        }
        let picture = self.window.as_ref().expect("made above");
        let mut renderer = self.state.renderer.write();
        draw(&self.state, &mut renderer, &drawn, &picture.view);
        self.seen.expect("named above")
    }

    /// Draws a frame, and reads it back: red, green, blue and alpha of
    /// each dot, row after row. `textures`: the pictures the frame's
    /// own drawing brought, and has done with.
    pub fn frame(&mut self, drawn: Drawn<'_>, textures: &egui::TexturesDelta) -> Result<Vec<u8>, String> {
        let (device, queue) = (&self.state.device, &self.state.queue);
        for (id, images) in &textures.set {
            for image in images {
                self.over.update_texture(device, queue, *id, image);
            }
        }
        let size = drawn.size;
        // (Each row as long as the graphics card copies them: a whole
        // number of 256 bytes.)
        let row = size[0] as usize * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        let padded = row.div_ceil(align) * align;
        if self.frame.as_ref().is_none_or(|(picture, _)| picture.size != size) {
            let picture = Picture::new(device, self.state.target_format, size);
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("a video's frame, read back"),
                size: (padded * size[1] as usize) as u64,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
            self.frame = Some((picture, buffer));
        }
        let (picture, buffer) = self.frame.as_ref().expect("made above");
        draw(&self.state, &mut self.over, &drawn, &picture.view);
        for id in &textures.free {
            self.over.free_texture(id);
        }
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(
            picture.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: size[0],
                height: size[1],
                depth_or_array_layers: 1,
            },
        );
        let sent = queue.submit(std::iter::once(encoder.finish()));
        let (told, mapped) = std::sync::mpsc::channel();
        buffer.slice(..).map_async(wgpu::MapMode::Read, move |so| {
            let _ = told.send(so);
        });
        device
            .poll(wgpu::PollType::Wait {
                submission_index: Some(sent),
                timeout: Some(PATIENCE),
            })
            .map_err(|why| format!("The graphics card didn't answer: {why}"))?;
        match mapped.recv_timeout(PATIENCE) {
            Ok(Ok(())) => {}
            Ok(Err(why)) => return Err(format!("The frame couldn't be read back: {why}")),
            Err(_) => return Err("The frame wasn't read back in time.".into()),
        }
        let mut pixels = Vec::with_capacity(row * size[1] as usize);
        {
            let read = (buffer.slice(..).get_mapped_range())
                .map_err(|why| format!("The frame couldn't be read back: {why}"))?;
            for line in read.chunks_exact(padded) {
                pixels.extend_from_slice(&line[..row]);
            }
        }
        buffer.unmap();
        Ok(pixels)
    }
}

/// How the two are drawn: as a window is, with no noise added to even
/// out its shades (a GIF would take each grain of it for a color).
fn options() -> egui_wgpu::RendererOptions {
    egui_wgpu::RendererOptions {
        dithering: false,
        ..Default::default()
    }
}

/// Draws one drawing into a picture, over nothing.
fn draw(state: &RenderState, renderer: &mut egui_wgpu::Renderer, drawn: &Drawn<'_>, into: &wgpu::TextureView) {
    let (device, queue) = (&state.device, &state.queue);
    let screen = ScreenDescriptor {
        size_in_pixels: drawn.size,
        pixels_per_point: drawn.pixels_per_point,
    };
    let jobs = drawn.ctx.tessellate(drawn.shapes.clone(), drawn.pixels_per_point);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    let others = renderer.update_buffers(device, queue, &mut encoder, &jobs, &screen);
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a video's drawing"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: into,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                    depth_slice: None,
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &jobs, &screen);
    }
    queue.submit(others.into_iter().chain(std::iter::once(encoder.finish())));
}
