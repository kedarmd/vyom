use cef::{self, args::Args, osr_texture_import::shared_texture_handle::SharedTextureHandle, *};
use rune::compose::{Compositor, Frame, GpuHandle};
use rune::{AppSpec, Cx, El, TextEdit, Tx, Waker, col, el, row, text, text_input, tok, wgpu};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct CefFrame {
    id: u64,
    device_key: rune::compose::DeviceKey,
    texture: Arc<wgpu::Texture>,
}

#[derive(Default)]
struct Shared {
    gpu: Mutex<Option<GpuHandle>>,
    frames: Mutex<Vec<Option<CefFrame>>>,
    addresses: Mutex<Vec<String>>,
    waker: Mutex<Option<Waker>>,
    dirty: AtomicBool,
    scheduled_pump_ms: AtomicU64,
    scheduled_pump_calls: AtomicU64,
    content_size: AtomicU64,
    resize_requested: AtomicBool,
    initial_external_frame: AtomicBool,
    first_frame_received: AtomicBool,
    pump_calls: AtomicU64,
    pump_time_us: AtomicU64,
    external_frames: AtomicU64,
    import_time_us: AtomicU64,
    import_max_us: AtomicU64,
    last_external_frame: Mutex<Option<Instant>>,
    pump_thread_id: Mutex<Option<std::thread::ThreadId>>,
    next_frame: AtomicU64,
    last_encoded: AtomicU64,
    last_completed: Arc<AtomicU64>,
    closing: AtomicBool,
    closed: AtomicU64,
    active_tab: AtomicU64,
    address_focused: AtomicBool,
}

thread_local! { static CEF_APP: RefCell<Option<cef::App>> = const { RefCell::new(None) }; }
static SHARED: std::sync::OnceLock<Arc<Shared>> = std::sync::OnceLock::new();

#[derive(Clone)]
struct BrowserPump(Arc<Shared>);

wrap_browser_process_handler! {
    struct BrowserPumpBuilder { pump: BrowserPump }
    impl BrowserProcessHandler {
        fn on_schedule_message_pump_work(&self, delay_ms: i64) {
            if self.pump.0.closing.load(Ordering::Acquire) { return; }
            let delay_ms = delay_ms.max(0) as u64;
            self.pump.0.scheduled_pump_ms.fetch_min(delay_ms, Ordering::AcqRel);
            let count = self.pump.0.scheduled_pump_calls.fetch_add(1, Ordering::Relaxed) + 1;
            if count == 1 || count % 1000 == 0 {
                eprintln!("RUNE_CEF_PUMP_SCHEDULED count={count} delay_ms={delay_ms}");
            }
            if let Some(waker) = self.pump.0.waker.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                waker();
            }
        }
    }
}

wrap_render_process_handler! {
    struct RendererSandboxProbe;
    impl RenderProcessHandler {
        fn on_web_kit_initialized(&self) {
            // Try to record the PID namespace identity for host-side correlation. Chromium's
            // sandbox may deny this read; namespace-local PID 1 alone is ambiguous.
            let pid_namespace = std::fs::read_link("/proc/self/ns/pid")
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|_| "unavailable".to_owned());
            let process_args = std::env::args().collect::<Vec<_>>().join(" ");
            eprintln!("RUNE_CEF_RENDERER_PROCESS_STARTED pid_in_namespace={} pid_namespace={} process_args={:?}",
                std::process::id(), pid_namespace, process_args);
        }
    }
}

#[derive(Clone)]
struct BrowserApp;

wrap_app! {
    struct BrowserAppBuilder { app: BrowserApp }
    impl App {
        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(BrowserPumpBuilder::new(BrowserPump(
                SHARED.get().expect("shared state set before CEF initialization").clone(),
            )))
        }

        fn render_process_handler(&self) -> Option<RenderProcessHandler> {
            Some(RendererSandboxProbe::new())
        }

        fn on_before_command_line_processing(
            &self,
            process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(command_line) = command_line else { return };
            command_line.remove_switch(Some(&"remote-debugging-port".into()));
            command_line.remove_switch(Some(&"remote-debugging-pipe".into()));
            if process_type.is_none() {
                if let Some(port) = std::env::var_os("VYOM_CEF_DEVTOOLS_PORT") {
                    command_line.append_switch_with_value(Some(&"remote-debugging-port".into()), Some(&port.to_string_lossy().as_ref().into()));
                    command_line.append_switch_with_value(Some(&"remote-debugging-address".into()), Some(&"127.0.0.1".into()));
                }
            }
            command_line.append_switch(Some(&"no-startup-window".into()));
            command_line.append_switch(Some(&"enable-logging=stderr".into()));
            if let Some(vmodule) = std::env::var_os("VYOM_CEF_VMODULE") {
                command_line.append_switch_with_value(
                    Some(&"vmodule".into()),
                    Some(&vmodule.to_string_lossy().as_ref().into()),
                );
            }
            if let Some(platform) = std::env::var_os("VYOM_CEF_OZONE_PLATFORM") {
                command_line.append_switch_with_value(
                    Some(&"ozone-platform".into()),
                    Some(&platform.to_string_lossy().as_ref().into()),
                );
            }
        }
    }
}

#[derive(Clone)]
struct PageRenderer {
    shared: Arc<Shared>,
    tab: usize,
}

wrap_render_handler! {
    struct PageRendererBuilder { renderer: PageRenderer }
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut cef::Browser>, rect: Option<&mut Rect>) {
            let packed = self.renderer.shared.content_size.load(Ordering::Acquire);
            if let Some(rect) = rect {
                rect.width = (packed >> 32).max(1) as i32;
                rect.height = (packed as u32).max(1) as i32;
            }
        }

        #[cfg(all(target_os = "linux", feature = "accelerated_osr"))]
        fn on_accelerated_paint(
            &self,
            _browser: Option<&mut cef::Browser>,
            type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            info: Option<&AcceleratedPaintInfo>,
        ) {
            if type_ != PaintElementType::default() { return; }
            let Some(info) = info else { return };
            let Some(gpu) = self.renderer.shared.gpu.lock().unwrap_or_else(|e| e.into_inner()).clone() else {
                eprintln!("RUNE_CEF_GPU_WAITING_FOR_RENDERER_DEVICE");
                return;
            };

            let handle = SharedTextureHandle::new(info);
            if matches!(handle, SharedTextureHandle::Unsupported) {
                eprintln!("RUNE_CEF_GPU_IMPORT_UNSUPPORTED");
                return;
            }
            // CEF reuses accelerated paint buffers as soon as this callback returns. cef-rs
            // imports the external DMA-BUF and synchronously copies it to this device's owned
            // texture, waiting for the copy submission before `import_texture` returns.
            let import_started = Instant::now();
            let imported = gpu.with(|device, queue| unsafe { handle.import_texture(device, queue) });
            let import_us = import_started.elapsed().as_micros().min(u64::MAX as u128) as u64;
            self.renderer.shared.import_time_us.fetch_add(import_us, Ordering::Relaxed);
            self.renderer.shared.import_max_us.fetch_max(import_us, Ordering::Relaxed);
            let Some(Ok(texture)) = imported else {
                eprintln!("RUNE_CEF_GPU_IMPORT_FAILED device_lost={}", gpu.is_lost());
                return;
            };

            let id = self.renderer.shared.next_frame.fetch_add(1, Ordering::Relaxed) + 1;
            // Discard a frame if Rune replaced or lost the device during the callback.
            let current_key = self.renderer.shared.gpu.lock().unwrap_or_else(|e| e.into_inner())
                .as_ref().map(GpuHandle::key);
            if current_key != Some(gpu.key()) || gpu.is_lost() {
                eprintln!("RUNE_CEF_GPU_IMPORT_DISCARDED stale_device_key={:?} current_device_key={current_key:?}", gpu.key());
                return;
            }
            let frame = CefFrame { id, device_key: gpu.key(), texture: Arc::new(texture) };
            let mut frames = self.renderer.shared.frames.lock().unwrap_or_else(|e| e.into_inner());
            if frames.len() <= self.renderer.tab { frames.resize_with(self.renderer.tab + 1, || None); }
            frames[self.renderer.tab] = Some(frame);
            drop(frames);
            self.renderer.shared.first_frame_received.store(true, Ordering::Release);
            self.renderer.shared.dirty.store(true, Ordering::Release);
            if id == 1 || id % 60 == 0 {
                let callback_thread = std::thread::current().id();
                let on_pump_thread = *self.renderer.shared.pump_thread_id.lock().unwrap_or_else(|e| e.into_inner())
                    == Some(callback_thread);
                eprintln!(
                    "RUNE_CEF_GPU_IMPORT_OK frame={id} capture_counter={} modifier={} dimensions={}x{} renderer_device_key={:?} import_us={} import_max_us={} cef_callback_thread={callback_thread:?} on_rune_message_pump_thread={on_pump_thread} copied_to_owned_texture=true gpu_copy_waited_before_callback_return=true cpu_readback=false",
                    info.extra.capture_counter,
                    info.modifier,
                    info.extra.coded_size.width,
                    info.extra.coded_size.height,
                    gpu.key(),
                    import_us,
                    self.renderer.shared.import_max_us.load(Ordering::Relaxed),
                );
            }
            if let Some(waker) = self.renderer.shared.waker.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                waker();
            }
        }

    }
}

#[derive(Clone)]
struct PageLifeSpan {
    shared: Arc<Shared>,
}

wrap_life_span_handler! {
    struct PageLifeSpanBuilder { life_span: PageLifeSpan }
    impl LifeSpanHandler {
        fn on_before_close(&self, _browser: Option<&mut cef::Browser>) {
            self.life_span.shared.closed.fetch_add(1, Ordering::AcqRel);
            eprintln!("RUNE_CEF_ON_BEFORE_CLOSE observed");
        }
    }
}

#[derive(Clone)]
struct PageDisplayHandler {
    shared: Arc<Shared>,
    tab: usize,
}

wrap_display_handler! {
    struct PageDisplayHandlerBuilder { display: PageDisplayHandler }
    impl DisplayHandler {
        fn on_address_change(
            &self,
            _browser: Option<&mut cef::Browser>,
            frame: Option<&mut cef::Frame>,
            url: Option<&CefString>,
        ) {
            if !frame.is_some_and(|frame| frame.is_main() != 0) { return; }
            let Some(url) = url else { return; };
            let address = url.to_string();
            let mut addresses = self.display.shared.addresses.lock().unwrap_or_else(|e| e.into_inner());
            let Some(current) = addresses.get_mut(self.display.tab) else { return; };
            if *current == address { return; }
            *current = address;
            drop(addresses);
            if let Some(waker) = self.display.shared.waker.lock().unwrap_or_else(|e| e.into_inner()).clone() {
                waker();
            }
        }
    }
}

wrap_client! {
    struct PageClientBuilder { renderer: RenderHandler, life_span: LifeSpanHandler, display: DisplayHandler }
    impl Client {
        fn render_handler(&self) -> Option<RenderHandler> { Some(self.renderer.clone()) }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(self.life_span.clone()) }
        fn display_handler(&self) -> Option<DisplayHandler> { Some(self.display.clone()) }
    }
}

struct RuneCefCompositor {
    shared: Arc<Shared>,
    device_key: Option<rune::compose::DeviceKey>,
    bind_layout: Option<wgpu::BindGroupLayout>,
    pipeline: Option<wgpu::RenderPipeline>,
    sampler: Option<wgpu::Sampler>,
    bind_group: Option<(u64, wgpu::BindGroup)>,
    bound_texture: Option<Arc<wgpu::Texture>>,
}

impl RuneCefCompositor {
    fn new(shared: Arc<Shared>) -> Self {
        Self {
            shared,
            device_key: None,
            bind_layout: None,
            pipeline: None,
            sampler: None,
            bind_group: None,
            bound_texture: None,
        }
    }

    fn prepare_device(&mut self, frame: &Frame<'_, State>) {
        let key = frame.device_key();
        if self.device_key == Some(key) {
            return;
        }
        if let Some(old_key) = self.device_key {
            eprintln!("RUNE_RENDERER_DEVICE_REPLACED old={old_key:?} new={key:?}; invalidating previous-device frame");
            for frame in self.shared.frames.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() { *frame = None; }
            self.shared.dirty.store(true, Ordering::Release);
        }
        let layout = frame
            .device
            .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("CEF Rune texture layout"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            multisampled: false,
                            view_dimension: wgpu::TextureViewDimension::D2,
                            sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        },
                        count: None,
                    },
                    wgpu::BindGroupLayoutEntry {
                        binding: 1,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                        count: None,
                    },
                ],
            });
        let shader = frame.device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("CEF Rune fullscreen shader"),
            source: wgpu::ShaderSource::Wgsl(r#"
                struct Out { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> };
                @vertex fn vs(@builtin(vertex_index) i: u32) -> Out {
                    var p = array<vec2<f32>, 3>(vec2(-1.0,-1.0), vec2(3.0,-1.0), vec2(-1.0,3.0));
                    var t = array<vec2<f32>, 3>(vec2(0.0,1.0), vec2(2.0,1.0), vec2(0.0,-1.0));
                    var o: Out; o.position = vec4(p[i],0.0,1.0); o.uv = t[i]; return o;
                }
                @group(0) @binding(0) var page: texture_2d<f32>;
                @group(0) @binding(1) var page_sampler: sampler;
                @fragment fn fs(in: Out) -> @location(0) vec4<f32> { return textureSample(page,page_sampler,in.uv); }
            "#.into()),
        });
        let pipeline_layout =
            frame
                .device
                .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("CEF Rune pipeline layout"),
                    bind_group_layouts: &[Some(&layout)],
                    immediate_size: 0,
                });
        let pipeline = frame
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("CEF Rune GPU compositor"),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &shader,
                    entry_point: Some("vs"),
                    buffers: &[],
                    compilation_options: Default::default(),
                },
                fragment: Some(wgpu::FragmentState {
                    module: &shader,
                    entry_point: Some("fs"),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: frame.format,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                    compilation_options: Default::default(),
                }),
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    strip_index_format: None,
                    front_face: wgpu::FrontFace::Ccw,
                    cull_mode: None,
                    polygon_mode: wgpu::PolygonMode::Fill,
                    unclipped_depth: false,
                    conservative: false,
                },
                depth_stencil: None,
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            });
        let sampler = frame.device.create_sampler(&wgpu::SamplerDescriptor {
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        self.device_key = Some(key);
        self.bind_layout = Some(layout);
        self.pipeline = Some(pipeline);
        self.sampler = Some(sampler);
        self.bind_group = None;
        self.bound_texture = None;
    }
}

impl Compositor<State> for RuneCefCompositor {
    fn features(&self) -> wgpu::Features {
        #[cfg(target_os = "linux")]
        {
            wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF
        }
        #[cfg(not(target_os = "linux"))]
        {
            wgpu::Features::empty()
        }
    }

    fn render(&mut self, frame: &mut Frame<'_, State>) {
        let scale = frame.rt.input_scale().max(0.01);
        let width = (frame.size.0 as f32 / scale - 16.0).round().max(1.0) as u32;
        let height = (frame.size.1 as f32 / scale).round().max(1.0) as u32;
        let page_height = height.saturating_sub(104).max(1);
        let packed = (u64::from(width) << 32) | u64::from(page_height);
        if self.shared.content_size.swap(packed, Ordering::AcqRel) != packed {
            self.shared.resize_requested.store(true, Ordering::Release);
            self.shared.dirty.store(true, Ordering::Release);
            eprintln!("RUNE_CEF_VIEWPORT_RESIZE width={width} height={height} input_scale={scale:.3} physical={}x{}", frame.size.0, frame.size.1);
        }
        if let Some(gpu) = frame.gpu_handle() {
            let mut shared_gpu = self.shared.gpu.lock().unwrap_or_else(|e| e.into_inner());
            if gpu.is_lost() {
                eprintln!("RUNE_RENDERER_DEVICE_LOST key={:?}; invalidating imported frame", gpu.key());
                *shared_gpu = None;
                for frame in self.shared.frames.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() { *frame = None; }
            } else if shared_gpu.as_ref().is_none_or(|old| old.key() != gpu.key()) {
                if shared_gpu.as_ref().is_some_and(|old| old.key() != gpu.key()) {
                    for frame in self.shared.frames.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() { *frame = None; }
                }
                eprintln!(
                    "RUNE_RENDERER_DEVICE_READY key={:?} external_dmabuf_feature={}",
                    gpu.key(),
                    frame
                        .device
                        .features()
                        .contains(wgpu::Features::VULKAN_EXTERNAL_MEMORY_DMA_BUF)
                );
                *shared_gpu = Some(gpu);
            }
        } else {
            let mut shared_gpu = self.shared.gpu.lock().unwrap_or_else(|e| e.into_inner());
            if shared_gpu.as_ref().is_some_and(GpuHandle::is_lost) {
                eprintln!("RUNE_RENDERER_DEVICE_LOST handle_unavailable=true; invalidating imported frame");
                *shared_gpu = None;
                for frame in self.shared.frames.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() { *frame = None; }
            }
        }
        self.prepare_device(frame);
        frame.draw_ui();

        let active_tab = self.shared.active_tab.load(Ordering::Acquire) as usize;
        let Some((id, texture)) = self
            .shared
            .frames
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(active_tab).and_then(Option::as_ref)
            .filter(|f| f.device_key == frame.device_key())
            .map(|f| (f.id, f.texture.clone()))
        else {
            return;
        };
        if self
            .bind_group
            .as_ref()
            .is_none_or(|(old_id, _)| *old_id != id)
        {
            let view = texture.create_view(&Default::default());
            let bind_group = frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("CEF Rune current page"),
                layout: self.bind_layout.as_ref().expect("pipeline prepared"),
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(self.sampler.as_ref().unwrap()),
                    },
                ],
            });
            self.bind_group = Some((id, bind_group));
            self.bound_texture = Some(texture.clone());
        }

        let mut pass = frame
            .encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("CEF page into Rune frame"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: frame.target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        pass.set_pipeline(self.pipeline.as_ref().expect("pipeline prepared"));
        pass.set_bind_group(
            0,
            &self
                .bind_group
                .as_ref()
                .expect("page bind group prepared")
                .1,
            &[],
        );
        let source = texture.size();
        let page_left = 8.0 * frame.rt.input_scale().max(0.01);
        let page_top = 104.0 * frame.rt.input_scale().max(0.01);
        let available_width = (frame.size.0 as f32 - 2.0 * page_left).max(1.0);
        let available_height = (frame.size.1 as f32 - page_top).max(1.0);
        let scale = (available_width / source.width as f32)
            .min(available_height / source.height as f32);
        let width = source.width as f32 * scale;
        let height = source.height as f32 * scale;
        pass.set_viewport(
            page_left + (available_width - width) * 0.5,
            page_top + (available_height - height) * 0.5,
            width,
            height,
            0.0,
            1.0,
        );
        pass.draw(0..3, 0..1);
        drop(pass);
        // Register completion for prior work before Rune submits the commands encoded above.
        let prior = self.shared.last_encoded.load(Ordering::Acquire);
        if prior > self.shared.last_completed.load(Ordering::Acquire) {
            let completed = self.shared.last_completed.clone();
            frame.queue.on_submitted_work_done(move || {
                completed.store(prior, Ordering::Release);
                if prior == 1 || prior % 60 == 0 {
                    eprintln!("RUNE_COMPOSITOR_QUEUE_COMPLETED frame={prior}");
                }
            });
        }
        self.shared.last_encoded.store(id, Ordering::Release);
        if id == 1 || id % 60 == 0 {
            eprintln!(
                "RUNE_COMPOSITOR_FRAME_ENCODED frame={id} target={}x{} path=gpu_texture_sample cpu_copy=false",
                frame.size.0, frame.size.1
            );
        }
    }

    fn release_gpu(&mut self) {
        self.device_key = None;
        self.bind_layout = None;
        self.pipeline = None;
        self.sampler = None;
        self.bind_group = None;
        self.bound_texture = None;
        *self.shared.gpu.lock().unwrap_or_else(|e| e.into_inner()) = None;
        for frame in self.shared.frames.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() { *frame = None; }
    }
}

struct State {
    shared: Arc<Shared>,
    browsers: Vec<Browser>,
    urls: Vec<TextEdit>,
    active_tab: usize,
    loading_state: Vec<bool>,
    app: Option<cef::App>,
}

struct Browser {
    handle: cef::Browser,
}

fn init() -> State {
    State {
        shared: SHARED
            .get()
            .expect("shared Rune/CEF state initialized")
            .clone(),
        browsers: Vec::new(),
        urls: vec![TextEdit::new("https://example.com"), TextEdit::new("https://httpbin.org/forms/post")],
        active_tab: 0,
        loading_state: vec![false, false],
        app: None,
    }
}

fn setup(state: &mut State, waker: Waker) {
    *state.shared.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    state.shared.content_size.store((960_u64 << 32) | 600, Ordering::Release);
    state.shared.initial_external_frame.store(true, Ordering::Release);
    let app = CEF_APP
        .with(|slot| slot.borrow_mut().take())
        .expect("CEF initialized before Rune");
    let window = WindowInfo {
        windowless_rendering_enabled: true as _,
        shared_texture_enabled: true as _,
        external_begin_frame_enabled: true as _,
        ..Default::default()
    };
    for (tab, url) in ["https://example.com", "https://httpbin.org/forms/post"].iter().enumerate() {
        let renderer = PageRendererBuilder::new(PageRenderer { shared: state.shared.clone(), tab });
        let life_span = PageLifeSpanBuilder::new(PageLifeSpan { shared: state.shared.clone() });
        let display = PageDisplayHandlerBuilder::new(PageDisplayHandler { shared: state.shared.clone(), tab });
        let mut client = PageClientBuilder::new(renderer, life_span, display);
        let browser = browser_host_create_browser_sync(
            Some(&window), Some(&mut client), Some(&(*url).into()),
            Some(&BrowserSettings { windowless_frame_rate: 30, ..Default::default() }), None, None,
        ).expect("CEF tab creation failed");
        state.browsers.push(Browser { handle: browser });
    }
    state.app = Some(app);
}

fn poll(state: &mut State, _now: f64, tx: &mut Tx) -> bool {
    let pump_started = Instant::now();
    let current_thread = std::thread::current().id();
    *state.shared.pump_thread_id.lock().unwrap_or_else(|e| e.into_inner()) = Some(current_thread);
    if state.shared.resize_requested.swap(false, Ordering::AcqRel) {
        for browser in &state.browsers { if let Some(host) = browser.handle.host() { host.was_resized(); } }
        state.shared.initial_external_frame.store(true, Ordering::Release);
    }
    if !state.shared.address_focused.load(Ordering::Acquire) {
        let active = state.active_tab;
        let address = state.shared.addresses.lock().unwrap_or_else(|e| e.into_inner()).get(active).cloned();
        if let Some(address) = address {
            if let Some(edit) = state.urls.get_mut(active) {
                if edit.text != address {
                    edit.text = address;
                    state.shared.dirty.store(true, Ordering::Release);
                }
            }
        }
    }
    // A visible page receives external frames after navigation/input and while loading.
    // Continuous animation is opt-in; static pages stop requesting frames after load.
    if let Some(host) = state
        .browsers
        .get(state.active_tab)
        .and_then(|browser| browser.handle.host())
    {
        let now = Instant::now();
        let initial = state.shared.initial_external_frame.swap(false, Ordering::AcqRel);
        let continuous = std::env::var_os("VYOM_CEF_CONTINUOUS_FRAMES").is_some();
        let loading = state.browsers.get(state.active_tab).is_some_and(|b| b.handle.is_loading() != 0);
        if let Some(previous) = state.loading_state.get_mut(state.active_tab) {
            if *previous && !loading { state.shared.initial_external_frame.store(true, Ordering::Release); }
            *previous = loading;
        }
        let loading_frame_due = loading && state.shared.last_external_frame.lock().unwrap_or_else(|e| e.into_inner())
            .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(33));
        if initial || continuous || loading_frame_due {
            host.send_external_begin_frame();
            state.shared.external_frames.fetch_add(1, Ordering::Relaxed);
            *state.shared.last_external_frame.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
        }
    }
    do_message_loop_work();
    let pump_us = pump_started.elapsed().as_micros().min(u64::MAX as u128) as u64;
    state.shared.pump_time_us.fetch_add(pump_us, Ordering::Relaxed);
    let pumps = state.shared.pump_calls.fetch_add(1, Ordering::Relaxed) + 1;
    if pumps % 300 == 0 {
        let loading = state.browsers.iter().map(|b| b.handle.is_loading() != 0).collect::<Vec<_>>();
        eprintln!("RUNE_CEF_PUMP_STATS calls={pumps} avg_pump_us={} loading={loading:?} scheduled_callbacks={} external_begin_frames={} import_total_us={} import_max_us={}",
            state.shared.pump_time_us.load(Ordering::Relaxed) / pumps,
            state.shared.scheduled_pump_calls.load(Ordering::Relaxed),
            state.shared.external_frames.load(Ordering::Relaxed),
            state.shared.import_time_us.load(Ordering::Relaxed),
            state.shared.import_max_us.load(Ordering::Relaxed));
    }
    if !state.shared.closing.load(Ordering::Acquire) {
        let scheduled = state.shared.scheduled_pump_ms.swap(u64::MAX, Ordering::AcqRel);
        let continuous_delay = (std::env::var_os("VYOM_CEF_CONTINUOUS_FRAMES").is_some() ||
            state.browsers.get(state.active_tab).is_some_and(|b| b.handle.is_loading() != 0)).then_some(33);
        let delay = continuous_delay.into_iter()
            .chain((scheduled != u64::MAX).then_some(scheduled))
            .min();
        if let Some(delay) = delay {
            // CEF schedules drive its message pump. A loading page and an explicit
            // animation diagnostic get a bounded 30 fps wake-up for external frames.
            tx.wake_after(Duration::from_millis(delay.max(1)));
        }
    }
    state.shared.dirty.swap(false, Ordering::AcqRel)
}

fn on_close(state: &mut State, _tx: &mut Tx) {
    state.shared.closing.store(true, Ordering::Release);
    for browser in &state.browsers { if let Some(host) = browser.handle.host() { host.close_browser(true as _); } }
    let deadline = Instant::now() + Duration::from_secs(5);
    while state.shared.closed.load(Ordering::Acquire) < state.browsers.len() as u64 && Instant::now() < deadline {
        do_message_loop_work();
        std::thread::sleep(Duration::from_millis(5));
    }
    if state.shared.closed.load(Ordering::Acquire) < state.browsers.len() as u64 {
        eprintln!(
            "RUNE_CEF_SHUTDOWN_TIMEOUT browser_close_timeout_ms=5000; exiting without cef::shutdown"
        );
        std::process::exit(70);
    }
    // Drop the owning browser reference only after CEF acknowledges OnBeforeClose.
    state.browsers.clear();
    eprintln!("RUNE_CEF_BROWSER_REFERENCES_RELEASED after=OnBeforeClose tabs=2");

    if let Some(gpu) = state
        .shared
        .gpu
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
    {
        let last = state.shared.last_encoded.load(Ordering::Acquire);
        let (done_tx, done_rx) = std::sync::mpsc::sync_channel(1);
        let completed = state.shared.last_completed.clone();
        let _ = gpu.with(|device, queue| {
            queue.on_submitted_work_done(move || {
                completed.store(last, Ordering::Release);
                let _ = done_tx.send(());
            });
            let deadline = Instant::now() + Duration::from_secs(2);
            while done_rx.try_recv().is_err() && Instant::now() < deadline {
                let _ = device.poll(wgpu::PollType::Poll);
                std::thread::sleep(Duration::from_millis(2));
            }
        });
        if state.shared.last_completed.load(Ordering::Acquire) >= last {
            eprintln!("RUNE_GPU_DRAIN_COMPLETE frame={last}");
        } else {
            eprintln!("RUNE_GPU_DRAIN_TIMEOUT frame={last} timeout_ms=2000");
        }
    }
    state.app.take();
    let pumps = state.shared.pump_calls.load(Ordering::Relaxed);
    eprintln!("RUNE_CEF_PUMP_FINAL calls={pumps} avg_pump_us={} scheduled_callbacks={} external_begin_frames={} imports={} import_total_us={} import_max_us={} static_page={}",
        if pumps == 0 { 0 } else { state.shared.pump_time_us.load(Ordering::Relaxed) / pumps },
        state.shared.scheduled_pump_calls.load(Ordering::Relaxed),
        state.shared.external_frames.load(Ordering::Relaxed),
        state.shared.next_frame.load(Ordering::Relaxed),
        state.shared.import_time_us.load(Ordering::Relaxed),
        state.shared.import_max_us.load(Ordering::Relaxed),
        std::env::var_os("VYOM_CEF_STATIC_PAGE").is_some());
}

fn navigate(state: &mut State) {
    state.shared.initial_external_frame.store(true, Ordering::Release);
    let value = state.urls[state.active_tab].text.trim().to_owned();
    let url = if value.starts_with("https://") || value.starts_with("http://") || value.starts_with("data:") {
        value
    } else if value.contains('.') && !value.contains(' ') {
        format!("https://{value}")
    } else {
        format!("https://www.google.com/search?q={}", value.replace(' ', "+"))
    };
    state.urls[state.active_tab].text = url.clone();
    if let Some(main) = state.browsers.get(state.active_tab).and_then(|b| b.handle.main_frame()) {
        main.load_url(Some(&url.as_str().into()));
    }
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let tabs = row().w_full().h(36.0).gap(6.0)
        .child(el().key("tab-1").size(96.0, 32.0).child(text("Tab 1")).on_press(|s: &mut State| { s.active_tab = 0; s.shared.active_tab.store(0, Ordering::Release); s.shared.initial_external_frame.store(true, Ordering::Release); }))
        .child(el().key("tab-2").size(96.0, 32.0).child(text("Tab 2")).on_press(|s: &mut State| { s.active_tab = 1; s.shared.active_tab.store(1, Ordering::Release); s.shared.initial_external_frame.store(true, Ordering::Release); }));
    let controls = row().w_full().h(44.0).gap(5.0)
        .child(el().key("back").size(38.0, 38.0).child(text("←")).on_press(|s: &mut State| { if let Some(b) = s.browsers.get(s.active_tab) { b.handle.go_back(); s.shared.initial_external_frame.store(true, Ordering::Release); } }))
        .child(el().key("forward").size(38.0, 38.0).child(text("→")).on_press(|s: &mut State| { if let Some(b) = s.browsers.get(s.active_tab) { b.handle.go_forward(); s.shared.initial_external_frame.store(true, Ordering::Release); } }))
        .child(el().key("reload").size(38.0, 38.0).child(text("↻")).on_press(|s: &mut State| { if let Some(b) = s.browsers.get(s.active_tab) { b.handle.reload(); s.shared.initial_external_frame.store(true, Ordering::Release); } }))
        .child(text_input(&state.urls[state.active_tab], tok::type_::BODY).key("address").label("Address").single_line().grow(1.0).h(38.0)
            .on_edit(|s: &mut State| &mut s.urls[s.active_tab])
            .on_submit(|s: &mut State, _| navigate(s))
            .on_focus_change(|s: &mut State, focused, _| {
                s.shared.address_focused.store(focused, Ordering::Release);
                if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) { host.set_focus((!focused) as _); }
            }));
    col().w_full().h_full().padding(8.0).gap(4.0).child(tabs).child(controls).child(
        el().key("page-area").label("Web page").w_full().grow(1.0).hit().focusable(true)
            .on_focus_change(|s: &mut State, focused, _| { if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) { host.set_focus(focused as _); } })
            .on_pointer_move_local(|s: &mut State, p, _| {
                if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) {
                    host.send_mouse_move_event(Some(&MouseEvent { x: p.x as i32, y: p.y as i32, ..Default::default() }), false as _);
                }
            })
            .on_press_tx(|s: &mut State, tx| {
                if let Some(p) = tx.press_point() {
                    if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) {
                        let mouse = MouseEvent { x: p.x as i32, y: p.y as i32, ..Default::default() };
                        host.set_focus(true as _);
                        host.send_mouse_click_event(Some(&mouse), MouseButtonType::LEFT, false as _, 1);
                        host.send_mouse_click_event(Some(&mouse), MouseButtonType::LEFT, true as _, 1);
                        s.shared.initial_external_frame.store(true, Ordering::Release);
                    }
                }
            })
            .on_wheel(|s: &mut State, e, _| {
                if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) {
                    host.send_mouse_wheel_event(Some(&MouseEvent { x: e.x as i32, y: e.y as i32, ..Default::default() }), e.dx as i32, e.dy as i32);
                    s.shared.initial_external_frame.store(true, Ordering::Release);
                }
                true
            })
            .on_key(|s: &mut State, event, tx| {
                if event.is_command('l') {
                    tx.focus("address", true);
                    return true;
                }
                let base = tx.key_base();
                let code = base.map(|c| c.to_ascii_uppercase() as i32).unwrap_or_else(|| match &event.key {
                    rune::Key::Enter => 13, rune::Key::Backspace => 8, rune::Key::Tab => 9, rune::Key::Escape => 27,
                    rune::Key::Left => 37, rune::Key::Up => 38, rune::Key::Right => 39, rune::Key::Down => 40,
                    rune::Key::Delete => 46, rune::Key::Home => 36, rune::Key::End => 35,
                    rune::Key::PageUp => 33, rune::Key::PageDown => 34,
                    _ => 0,
                });
                let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) else { return false; };
                if code == 0 { return false; }
                let mut modifiers = 0;
                if event.mods.shift { modifiers |= 1 << 1; }
                if event.mods.ctrl { modifiers |= 1 << 2; }
                if event.mods.alt { modifiers |= 1 << 3; }
                if event.mods.logo { modifiers |= 1 << 7; }
                let mut key = cef::KeyEvent { windows_key_code: code, native_key_code: code, modifiers, ..Default::default() };
                key.type_ = KeyEventType::RAWKEYDOWN;
                host.send_key_event(Some(&key));
                if let Some(ch) = base {
                    key.type_ = KeyEventType::CHAR;
                    key.character = ch as u16;
                    key.unmodified_character = ch as u16;
                    host.send_key_event(Some(&key));
                }
                key.type_ = KeyEventType::KEYUP;
                host.send_key_event(Some(&key));
                s.shared.initial_external_frame.store(true, Ordering::Release);
                true
            })
    )
}

fn main() {
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);
    let args = Args::new();
    let mut app = BrowserAppBuilder::new(BrowserApp);
    let code = execute_process(
        Some(args.as_main_args()),
        Some(&mut app),
        std::ptr::null_mut(),
    );
    if code >= 0 {
        std::process::exit(code);
    }
    let cache = std::env::var("VYOM_CEF_PROFILE").expect("run.sh sets VYOM_CEF_PROFILE");
    std::fs::create_dir_all(&cache).expect("create isolated profile");
    let shared = Arc::new(Shared {
        addresses: Mutex::new(vec!["https://example.com".to_owned(), "https://httpbin.org/forms/post".to_owned()]),
        scheduled_pump_ms: AtomicU64::new(u64::MAX),
        ..Default::default()
    });
    assert!(SHARED.set(shared.clone()).is_ok(), "shared state set once");
    let settings = Settings {
        root_cache_path: cache.as_str().into(),
        no_sandbox: false as _,
        windowless_rendering_enabled: true as _,
        external_message_pump: true as _,
        remote_debugging_port: 0,
        ..Default::default()
    };
    assert_eq!(
        initialize(
            Some(args.as_main_args()),
            Some(&settings),
            Some(&mut app),
            std::ptr::null_mut()
        ),
        1
    );
    CEF_APP.with(|slot| *slot.borrow_mut() = Some(app));
    let spec = AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        ..AppSpec::new("Vyom Rune accelerated CEF", (960.0, 600.0), init, view)
    };
    let app = rune::App::new(spec)
        .compositor(RuneCefCompositor::new(shared))
        .on_close(on_close);
    if let Ok(seconds) = std::env::var("VYOM_CEF_AUTOCLOSE_SECS") {
        let seconds = seconds
            .parse::<u64>()
            .expect("VYOM_CEF_AUTOCLOSE_SECS must be an integer");
        let handle = app.handle();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            eprintln!("RUNE_TEST_AUTOCLOSE requested_after_secs={seconds}");
            handle.close();
        });
    }
    app.run();
    shutdown();
}
