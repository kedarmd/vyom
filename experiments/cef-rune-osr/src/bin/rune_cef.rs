use cef::{self, args::Args, osr_texture_import::shared_texture_handle::SharedTextureHandle, *};
use rune::compose::{Compositor, Frame, GpuHandle};
use rune::{AppSpec, Cx, Cursor, Drag, El, Phase, TextEdit, Tx, Waker, col, el, row, text, text_input, tok, wgpu};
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
struct FrameTiming {
    first: Option<Instant>,
    last: Option<Instant>,
    count: u64,
    interval_sum_us: u64,
    interval_max_us: u64,
    intervals_us: Vec<u64>,
}

#[derive(Default)]
struct Shared {
    gpu: Mutex<Option<GpuHandle>>,
    frames: Mutex<Vec<Option<CefFrame>>>,
    popup_frames: Mutex<Vec<Option<CefFrame>>>,
    addresses: Mutex<Vec<String>>,
    selected_text: Mutex<Vec<String>>,
    popup_state: Mutex<Vec<(bool, Rect)>>,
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
    web_focused: AtomicBool,
    focus_context: AtomicU64,
    pointer_down: AtomicBool,
    wheel_events: AtomicU64,
    cursor_type: AtomicU64,
    frame_timing: Mutex<Vec<FrameTiming>>,
    wheel_event_at: Mutex<Vec<Option<Instant>>>,
}

thread_local! { static CEF_APP: RefCell<Option<cef::App>> = const { RefCell::new(None) }; }
static SHARED: std::sync::OnceLock<Arc<Shared>> = std::sync::OnceLock::new();

// Content-region geometry shared by Rune's page hit target, the CEF view rect,
// and the GPU compositor. The vertical origin follows the two 8 px window insets,
// 36 px tab row, 44 px toolbar and their 4 px gaps: 8 + 36 + 4 + 44 + 4 = 96.
const CONTENT_LEFT: f32 = 8.0;
const CONTENT_RIGHT: f32 = 8.0;
const CONTENT_TOP: f32 = 96.0;
const CONTENT_BOTTOM: f32 = 8.0;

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
            eprintln!("RUNE_CEF_RENDERER_PROCESS_STARTED pid_in_namespace={} pid_namespace={}",
                std::process::id(), pid_namespace);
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
            if process_type.is_none() && std::env::var_os("VYOM_CEF_SOFTWARE_VIDEO_DECODE").is_some() {
                // Diagnostic only: distinguish CEF video presentation/codec support
                // from the GPU video decoder on this X11-Ozone OSR path.
                command_line.append_switch(Some(&"disable-accelerated-video-decode".into()));
                eprintln!("RUNE_CEF_MEDIA_DIAGNOSTIC software_video_decode=true");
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

        fn on_popup_show(&self, _browser: Option<&mut cef::Browser>, show: std::os::raw::c_int) {
            let mut states = self.renderer.shared.popup_state.lock().unwrap_or_else(|e| e.into_inner());
            if states.len() <= self.renderer.tab { states.resize_with(self.renderer.tab + 1, || (false, Rect::default())); }
            states[self.renderer.tab].0 = show != 0;
            eprintln!("RUNE_CEF_POPUP_SHOW tab={} visible={}", self.renderer.tab, show != 0);
            self.renderer.shared.dirty.store(true, Ordering::Release);
            if let Some(waker) = self.renderer.shared.waker.lock().unwrap_or_else(|e| e.into_inner()).clone() { waker(); }
        }

        fn on_popup_size(&self, _browser: Option<&mut cef::Browser>, rect: Option<&Rect>) {
            let Some(rect) = rect else { return; };
            let mut states = self.renderer.shared.popup_state.lock().unwrap_or_else(|e| e.into_inner());
            if states.len() <= self.renderer.tab { states.resize_with(self.renderer.tab + 1, || (false, Rect::default())); }
            states[self.renderer.tab].1 = rect.clone();
            eprintln!("RUNE_CEF_POPUP_SIZE tab={} x={} y={} width={} height={}", self.renderer.tab, rect.x, rect.y, rect.width, rect.height);
            self.renderer.shared.dirty.store(true, Ordering::Release);
        }

        fn on_text_selection_changed(
            &self,
            _browser: Option<&mut cef::Browser>,
            selected_text: Option<&CefString>,
            _selected_range: Option<&Range>,
        ) {
            let text = selected_text.map(|text| text.to_string()).unwrap_or_default();
            let mut selections = self.renderer.shared.selected_text.lock().unwrap_or_else(|e| e.into_inner());
            if selections.len() <= self.renderer.tab { selections.resize(self.renderer.tab + 1, String::new()); }
            selections[self.renderer.tab] = text.clone();
        }

        #[cfg(all(target_os = "linux", feature = "accelerated_osr"))]
        fn on_accelerated_paint(
            &self,
            _browser: Option<&mut cef::Browser>,
            type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            info: Option<&AcceleratedPaintInfo>,
        ) {
            let is_popup = type_ == PaintElementType::POPUP;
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

            let (delivery_count, interval_mean_us, interval_max_us) = {
                let mut timings = self.renderer.shared.frame_timing.lock().unwrap_or_else(|e| e.into_inner());
                if timings.len() <= self.renderer.tab { timings.resize_with(self.renderer.tab + 1, FrameTiming::default); }
                let timing = &mut timings[self.renderer.tab];
                let delivered = Instant::now();
                timing.first.get_or_insert(delivered);
                if let Some(previous) = timing.last {
                    let interval = delivered.duration_since(previous).as_micros().min(u64::MAX as u128) as u64;
                    timing.interval_sum_us += interval;
                    timing.interval_max_us = timing.interval_max_us.max(interval);
                    timing.intervals_us.push(interval);
                }
                timing.last = Some(delivered);
                timing.count += 1;
                if timing.count == 1 || timing.count % 60 == 0 {
                    let n = timing.count.saturating_sub(1).min(60).max(1);
                    let values = (timing.count, timing.interval_sum_us / n, timing.interval_max_us);
                    timing.interval_sum_us = 0;
                    timing.interval_max_us = 0;
                    values
                } else { (timing.count, 0, 0) }
            };
            let id = self.renderer.shared.next_frame.fetch_add(1, Ordering::Relaxed) + 1;
            // Discard a frame if Rune replaced or lost the device during the callback.
            let current_key = self.renderer.shared.gpu.lock().unwrap_or_else(|e| e.into_inner())
                .as_ref().map(GpuHandle::key);
            if current_key != Some(gpu.key()) || gpu.is_lost() {
                eprintln!("RUNE_CEF_GPU_IMPORT_DISCARDED stale_device_key={:?} current_device_key={current_key:?}", gpu.key());
                return;
            }
            let wheel_latency_us = {
                let mut events = self.renderer.shared.wheel_event_at.lock().unwrap_or_else(|e| e.into_inner());
                if events.len() <= self.renderer.tab { events.resize(self.renderer.tab + 1, None); }
                events[self.renderer.tab].take().map(|at| Instant::now().duration_since(at).as_micros().min(u64::MAX as u128) as u64)
            };
            if let Some(latency) = wheel_latency_us {
                eprintln!("RUNE_CEF_WHEEL_TO_FRAME tab={} elapsed_us={latency} stage=osr_callback_not_display_presentation", self.renderer.tab);
            }
            let frame = CefFrame { id, device_key: gpu.key(), texture: Arc::new(texture) };
            let frames_mutex = if is_popup { &self.renderer.shared.popup_frames } else { &self.renderer.shared.frames };
            let mut frames = frames_mutex.lock().unwrap_or_else(|e| e.into_inner());
            if frames.len() <= self.renderer.tab { frames.resize_with(self.renderer.tab + 1, || None); }
            frames[self.renderer.tab] = Some(frame);
            drop(frames);
            self.renderer.shared.first_frame_received.store(true, Ordering::Release);
            self.renderer.shared.dirty.store(true, Ordering::Release);
            if delivery_count == 1 || delivery_count % 60 == 0 {
                let callback_thread = std::thread::current().id();
                let on_pump_thread = *self.renderer.shared.pump_thread_id.lock().unwrap_or_else(|e| e.into_inner())
                    == Some(callback_thread);
                eprintln!(
                    "RUNE_CEF_GPU_IMPORT_OK frame={id} capture_counter={} modifier={} dimensions={}x{} renderer_device_key={:?} import_us={} import_max_us={} delivery_interval_mean_us={} delivery_interval_max_us={} tab={} cef_callback_thread={callback_thread:?} on_rune_message_pump_thread={on_pump_thread} copied_to_owned_texture=true gpu_copy_waited_before_callback_return=true cpu_readback=false",
                    info.extra.capture_counter,
                    info.modifier,
                    info.extra.coded_size.width,
                    info.extra.coded_size.height,
                    gpu.key(),
                    import_us,
                    self.renderer.shared.import_max_us.load(Ordering::Relaxed),
                    interval_mean_us,
                    interval_max_us,
                    self.renderer.tab,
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
        fn on_title_change(&self, _browser: Option<&mut cef::Browser>, _title: Option<&CefString>) {}
        fn on_cursor_change(
            &self,
            _browser: Option<&mut cef::Browser>,
            _cursor: std::os::raw::c_ulong,
            type_: CursorType,
            _custom_cursor_info: Option<&CursorInfo>,
        ) -> std::os::raw::c_int {
            let old_cursor = self.display.shared.cursor_type.swap(u64::from(type_.get_raw()), Ordering::AcqRel);
            if old_cursor != u64::from(type_.get_raw()) {
                self.display.shared.dirty.store(true, Ordering::Release);
                if let Some(waker) = self.display.shared.waker.lock().unwrap_or_else(|e| e.into_inner()).clone() { waker(); }
            }
            1
        }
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
    popup_bind_group: Option<(u64, wgpu::BindGroup)>,
    bound_popup_texture: Option<Arc<wgpu::Texture>>,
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
            popup_bind_group: None,
            bound_popup_texture: None,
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
        self.popup_bind_group = None;
        self.bound_popup_texture = None;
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
        let width = (frame.size.0 as f32 / scale - CONTENT_LEFT - CONTENT_RIGHT).round().max(1.0) as u32;
        let height = (frame.size.1 as f32 / scale - CONTENT_TOP - CONTENT_BOTTOM).round().max(1.0) as u32;
        let page_height = height;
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

        let current_device_key = frame.device_key();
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
        let page_left = CONTENT_LEFT * frame.rt.input_scale().max(0.01);
        let page_top = CONTENT_TOP * frame.rt.input_scale().max(0.01);
        let available_width = (frame.size.0 as f32 - (CONTENT_LEFT + CONTENT_RIGHT) * frame.rt.input_scale().max(0.01)).max(1.0);
        let available_height = (frame.size.1 as f32 - (CONTENT_TOP + CONTENT_BOTTOM) * frame.rt.input_scale().max(0.01)).max(1.0);
        // Scale the most recently imported frame to the current content rectangle while
        // CEF catches up to a resize. This avoids stale-size letterboxing and keeps the
        // displayed page aligned with Rune's page-local input coordinates.
        let scale_x = available_width / source.width as f32;
        let scale_y = available_height / source.height as f32;
        pass.set_viewport(page_left, page_top, available_width, available_height, 0.0, 1.0);
        pass.set_scissor_rect(
            page_left.max(0.0) as u32,
            page_top.max(0.0) as u32,
            available_width.min(frame.size.0 as f32 - page_left).max(1.0) as u32,
            available_height.min(frame.size.1 as f32 - page_top).max(1.0) as u32,
        );
        pass.draw(0..3, 0..1);
        let popup = self.shared.popup_state.lock().unwrap_or_else(|e| e.into_inner())
            .get(active_tab).filter(|(visible, _)| *visible).map(|(_, rect)| rect.clone());
        let popup_frame = self.shared.popup_frames.lock().unwrap_or_else(|e| e.into_inner())
            .get(active_tab).and_then(Option::as_ref).filter(|f| f.device_key == current_device_key)
            .map(|f| (f.id, f.texture.clone()));
        if let (Some(rect), Some((popup_id, popup_texture))) = (popup, popup_frame) {
            if self.popup_bind_group.as_ref().is_none_or(|(old_id, _)| *old_id != popup_id) {
                let view = popup_texture.create_view(&Default::default());
                let bind_group = frame.device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("CEF Rune popup"),
                    layout: self.bind_layout.as_ref().expect("pipeline prepared"),
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(self.sampler.as_ref().unwrap()) },
                    ],
                });
                self.popup_bind_group = Some((popup_id, bind_group));
                self.bound_popup_texture = Some(popup_texture.clone());
            }
            pass.set_viewport(
                page_left + rect.x as f32 * scale_x,
                page_top + rect.y as f32 * scale_y,
                rect.width.max(1) as f32 * scale_x,
                rect.height.max(1) as f32 * scale_y,
                0.0, 1.0,
            );
            pass.set_bind_group(0, &self.popup_bind_group.as_ref().unwrap().1, &[]);
            pass.draw(0..3, 0..1);
        }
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
        self.popup_bind_group = None;
        self.bound_popup_texture = None;
        *self.shared.gpu.lock().unwrap_or_else(|e| e.into_inner()) = None;
        for frame in self.shared.frames.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() { *frame = None; }
        for frame in self.shared.popup_frames.lock().unwrap_or_else(|e| e.into_inner()).iter_mut() { *frame = None; }
    }
}

struct State {
    shared: Arc<Shared>,
    browsers: Vec<Browser>,
    urls: Vec<TextEdit>,
    active_tab: usize,
    loading_state: Vec<bool>,
    external_begin_frames: bool,
    extension_action_url: Option<String>,
    app: Option<cef::App>,
}

struct Browser {
    handle: cef::Browser,
}

fn init() -> State {
    let frame_mode = std::env::var("VYOM_CEF_FRAME_MODE").unwrap_or_else(|_| "cef".to_owned());
    assert!(frame_mode == "external" || frame_mode == "cef", "VYOM_CEF_FRAME_MODE must be external or cef");
    let extension_action_url = std::env::var("VYOM_CEF_EXTENSION_ACTION_URL")
        .ok()
        .filter(|url| valid_extension_action_url(url));
    State {
        shared: SHARED
            .get()
            .expect("shared Rune/CEF state initialized")
            .clone(),
        browsers: Vec::new(),
        urls: vec![TextEdit::new("https://example.com"), TextEdit::new("https://httpbin.org/forms/post")],
        active_tab: 0,
        loading_state: vec![false, false],
        external_begin_frames: frame_mode == "external",
        extension_action_url,
        app: None,
    }
}

fn valid_extension_action_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("chrome-extension://") else { return false; };
    let Some((extension_id, path)) = rest.split_once('/') else { return false; };
    extension_id.len() == 32
        && extension_id.bytes().all(|byte| (b'a'..=b'p').contains(&byte))
        && !path.is_empty()
        && !url.chars().any(char::is_control)
}

fn open_extension_action(state: &mut State) {
    let Some(url) = state.extension_action_url.clone() else { return; };
    let active_tab = state.active_tab;
    if let Some(frame) = state.browsers.get(active_tab).and_then(|browser| browser.handle.main_frame()) {
        frame.load_url(Some(&url.as_str().into()));
        state.urls[active_tab].text = url.clone();
        state.shared.addresses.lock().unwrap_or_else(|error| error.into_inner())[active_tab] = url;
        state.shared.dirty.store(true, Ordering::Release);
        state.shared.initial_external_frame.store(true, Ordering::Release);
    }
}

fn setup(state: &mut State, waker: Waker) {
    *state.shared.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    let initial_width = 960_u64 - (CONTENT_LEFT + CONTENT_RIGHT) as u64;
    let initial_height = 600_u64 - (CONTENT_TOP + CONTENT_BOTTOM) as u64;
    state.shared.content_size.store((initial_width << 32) | initial_height, Ordering::Release);
    state.shared.initial_external_frame.store(true, Ordering::Release);
    let app = CEF_APP
        .with(|slot| slot.borrow_mut().take())
        .expect("CEF initialized before Rune");
    let window = WindowInfo {
        windowless_rendering_enabled: true as _,
        shared_texture_enabled: true as _,
        external_begin_frame_enabled: state.external_begin_frames as _,
        ..Default::default()
    };
    let frame_rate = std::env::var("VYOM_CEF_FRAME_RATE").ok().and_then(|v| v.parse::<u32>().ok()).unwrap_or(30);
    assert!((1..=60).contains(&frame_rate), "VYOM_CEF_FRAME_RATE must be from 1 through 60");
    eprintln!("RUNE_CEF_FRAME_MODE mode={} external_begin_frame_enabled={} windowless_frame_rate={frame_rate}", if state.external_begin_frames { "external" } else { "cef-managed" }, state.external_begin_frames);
    let first_url = std::env::var("VYOM_CEF_START_URL").unwrap_or_else(|_| "https://example.com".to_owned());
    for (tab, url) in [first_url.as_str(), "https://httpbin.org/forms/post"].iter().enumerate() {
        let renderer = PageRendererBuilder::new(PageRenderer { shared: state.shared.clone(), tab });
        let life_span = PageLifeSpanBuilder::new(PageLifeSpan { shared: state.shared.clone() });
        let display = PageDisplayHandlerBuilder::new(PageDisplayHandler { shared: state.shared.clone(), tab });
        let mut client = PageClientBuilder::new(renderer, life_span, display);
        let browser = browser_host_create_browser_sync(
            Some(&window), Some(&mut client), Some(&(*url).into()),
            Some(&BrowserSettings { windowless_frame_rate: frame_rate as _, ..Default::default() }), None, None,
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
    // The opt-in external path requests bounded 30 fps begin frames. The default
    // CEF-managed mode leaves begin-frame generation to CEF under the same rate cap.
    if state.external_begin_frames {
        if let Some(host) = state
            .browsers
            .get(state.active_tab)
            .and_then(|browser| browser.handle.host())
        {
            let now = Instant::now();
            let initial = state.shared.initial_external_frame.swap(false, Ordering::AcqRel);
            let loading = state.browsers.get(state.active_tab).is_some_and(|b| b.handle.is_loading() != 0);
            if let Some(previous) = state.loading_state.get_mut(state.active_tab) {
                if *previous && !loading { state.shared.initial_external_frame.store(true, Ordering::Release); }
                *previous = loading;
            }
            let frame_due = state.shared.last_external_frame.lock().unwrap_or_else(|e| e.into_inner())
                .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(33));
            if initial || frame_due {
                host.send_external_begin_frame();
                state.shared.external_frames.fetch_add(1, Ordering::Relaxed);
                *state.shared.last_external_frame.lock().unwrap_or_else(|e| e.into_inner()) = Some(now);
            }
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
        let continuous_delay = Some(33);
        let delay = continuous_delay.into_iter()
            .chain((scheduled != u64::MAX).then_some(scheduled))
            .min();
        if let Some(delay) = delay {
            // CEF schedules drive its message pump; the active page also receives
            // bounded 30 fps begin frames to service ongoing animation and media.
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
    {
        let timings = state.shared.frame_timing.lock().unwrap_or_else(|e| e.into_inner());
        for (tab, timing) in timings.iter().enumerate() {
            let elapsed = timing.first.zip(timing.last).map(|(first, last)| last.duration_since(first).as_secs_f64()).unwrap_or(0.0);
            let mut intervals = timing.intervals_us.clone();
            intervals.sort_unstable();
            let percentile = |p: f64| intervals.get(((intervals.len().saturating_sub(1) as f64 * p).ceil() as usize).min(intervals.len().saturating_sub(1))).copied().unwrap_or(0);
            let mean = if intervals.is_empty() { 0 } else { intervals.iter().sum::<u64>() / intervals.len() as u64 };
            let fps = if elapsed > 0.0 { timing.count.saturating_sub(1) as f64 / elapsed } else { 0.0 };
            eprintln!("RUNE_CEF_FRAME_DELIVERY_FINAL tab={tab} callbacks={} observed_fps={fps:.2} interval_mean_us={mean} interval_p50_us={} interval_p95_us={} interval_max_us={}", timing.count, percentile(0.50), percentile(0.95), intervals.last().copied().unwrap_or(0));
        }
    }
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

const CEF_DOM_KEY_UNICODE_FLAG: u32 = 1 << 22;

#[link(name = "cef")]
unsafe extern "C" {
    fn cef_windows_key_code_from_dom_code_and_key(dom_code: u32, dom_key: u32) -> i32;
}

fn cef_text_key_code(ch: char) -> i32 {
    // Rune gives the logical character but not the physical DomCode. CEF 158's
    // portable key helper derives a non-conflicting Windows-equivalent key code
    // from that logical DomKey (unlike casting the Unicode scalar directly).
    unsafe { cef_windows_key_code_from_dom_code_and_key(0, CEF_DOM_KEY_UNICODE_FLAG | ch as u32) }
}

fn cef_dom_key(key: &rune::Key) -> Option<u32> {
    let named = match key {
        rune::Key::Enter => Some(cef::DomKey::ENTER),
        rune::Key::Backspace => Some(cef::DomKey::BACKSPACE),
        rune::Key::Tab => Some(cef::DomKey::TAB),
        rune::Key::Escape => Some(cef::DomKey::ESCAPE),
        rune::Key::Left => Some(cef::DomKey::ARROW_LEFT),
        rune::Key::Up => Some(cef::DomKey::ARROW_UP),
        rune::Key::Right => Some(cef::DomKey::ARROW_RIGHT),
        rune::Key::Down => Some(cef::DomKey::ARROW_DOWN),
        rune::Key::Delete => Some(cef::DomKey::DEL),
        rune::Key::Home => Some(cef::DomKey::HOME),
        rune::Key::End => Some(cef::DomKey::END),
        rune::Key::PageUp => Some(cef::DomKey::PAGE_UP),
        rune::Key::PageDown => Some(cef::DomKey::PAGE_DOWN),
        rune::Key::Insert => Some(cef::DomKey::INSERT),
        rune::Key::PrintScreen => Some(cef::DomKey::PRINT_SCREEN),
        rune::Key::ScrollLock => Some(cef::DomKey::SCROLL_LOCK),
        rune::Key::Pause => Some(cef::DomKey::PAUSE),
        rune::Key::ContextMenu => Some(cef::DomKey::CONTEXT_MENU),
        rune::Key::Modifier { modifier: rune::Modifier::ShiftLeft | rune::Modifier::ShiftRight, .. } => Some(cef::DomKey::SHIFT),
        rune::Key::Modifier { modifier: rune::Modifier::ControlLeft | rune::Modifier::ControlRight, .. } => Some(cef::DomKey::CONTROL),
        rune::Key::Modifier { modifier: rune::Modifier::AltLeft | rune::Modifier::AltRight, .. } => Some(cef::DomKey::ALT),
        rune::Key::Modifier { modifier: rune::Modifier::SuperLeft | rune::Modifier::SuperRight, .. } => Some(cef::DomKey::SUPER),
        rune::Key::Command(ch) => return Some(CEF_DOM_KEY_UNICODE_FLAG | *ch as u32),
        rune::Key::Function(n) => {
            let function_keys = [
                cef::DomKey::F1, cef::DomKey::F2, cef::DomKey::F3, cef::DomKey::F4,
                cef::DomKey::F5, cef::DomKey::F6, cef::DomKey::F7, cef::DomKey::F8,
                cef::DomKey::F9, cef::DomKey::F10, cef::DomKey::F11, cef::DomKey::F12,
                cef::DomKey::F13, cef::DomKey::F14, cef::DomKey::F15, cef::DomKey::F16,
                cef::DomKey::F17, cef::DomKey::F18, cef::DomKey::F19, cef::DomKey::F20,
                cef::DomKey::F21, cef::DomKey::F22, cef::DomKey::F23, cef::DomKey::F24,
            ];
            return function_keys.get(n.saturating_sub(1) as usize).map(|key| key.get_raw());
        }
        rune::Key::Text(text) => return text.chars().next().map(|ch| CEF_DOM_KEY_UNICODE_FLAG | ch as u32),
        _ => None,
    };
    named.map(|key| key.get_raw())
}

fn cef_key_code(key: &rune::Key) -> i32 {
    cef_dom_key(key).map(|dom_key| unsafe { cef_windows_key_code_from_dom_code_and_key(0, dom_key) }).unwrap_or(0)
}

fn cef_keyboard_modifiers(mods: rune::Mods) -> u32 {
    let mut modifiers = 0;
    if mods.shift { modifiers |= 1 << 1; }
    if mods.ctrl { modifiers |= 1 << 2; }
    if mods.alt { modifiers |= 1 << 3; }
    if mods.logo { modifiers |= 1 << 7; }
    modifiers
}

fn send_browser_text_key(host: &BrowserHost, text: &str, mods: rune::Mods) {
    let modifiers = cef_keyboard_modifiers(mods);
    for ch in text.chars() {
        let dom_key = CEF_DOM_KEY_UNICODE_FLAG | ch as u32;
        let key_code = cef_text_key_code(ch);
        let mut encoded = [0u16; 2];
        let units = ch.encode_utf16(&mut encoded).to_vec();
        let mut raw = cef::KeyboardInputEvent {
            type_: KeyEventType::RAWKEYDOWN,
            modifiers,
            dom_key,
            windows_key_code: key_code,
            ..Default::default()
        };
        for (index, unit) in units.iter().copied().take(3).enumerate() {
            raw.text[index] = unit;
            raw.unmodified_text[index] = unit;
        }
        host.send_keyboard_event(Some(&raw));

        for unit in units {
            let mut character = cef::KeyboardInputEvent {
                type_: KeyEventType::CHAR,
                modifiers,
                dom_key,
                windows_key_code: key_code,
                ..Default::default()
            };
            character.text[0] = unit;
            character.unmodified_text[0] = unit;
            host.send_keyboard_event(Some(&character));
        }

        raw.type_ = KeyEventType::KEYUP;
        raw.text = [0; 4];
        raw.unmodified_text = [0; 4];
        host.send_keyboard_event(Some(&raw));
    }
}

fn send_browser_key(host: &BrowserHost, event: &rune::KeyEvent) {
    if let rune::Key::Text(text) = &event.key {
        send_browser_text_key(host, text, event.mods);
        return;
    }
    let Some(dom_key) = cef_dom_key(&event.key) else { return; };
    let key_code = cef_key_code(&event.key);
    let modifiers = cef_keyboard_modifiers(event.mods);
    let mut key = cef::KeyboardInputEvent {
        modifiers,
        dom_key,
        windows_key_code: key_code,
        ..Default::default()
    };
    if matches!(event.key, rune::Key::Modifier { pressed: false, .. }) {
        key.type_ = KeyEventType::KEYUP;
        host.send_keyboard_event(Some(&key));
    } else {
        key.type_ = KeyEventType::RAWKEYDOWN;
        host.send_keyboard_event(Some(&key));
        if !matches!(event.key, rune::Key::Modifier { .. }) {
            key.type_ = KeyEventType::KEYUP;
            host.send_keyboard_event(Some(&key));
        }
    }
}

fn send_browser_text(host: &BrowserHost, text: &str) {
    for ch in text.chars() {
        let dom_key = CEF_DOM_KEY_UNICODE_FLAG | ch as u32;
        let key_code = cef_text_key_code(ch);
        let mut encoded = [0u16; 2];
        for unit in ch.encode_utf16(&mut encoded).iter().copied() {
            let mut event = cef::KeyboardInputEvent {
                type_: KeyEventType::CHAR,
                dom_key,
                windows_key_code: key_code,
                ..Default::default()
            };
            event.text[0] = unit;
            event.unmodified_text[0] = unit;
            host.send_keyboard_event(Some(&event));
        }
    }
}

fn cef_wheel_input(event: rune::WheelEvent) -> cef::WheelInputEvent {
    use rune::GesturePhase;

    let phase = match event.phase {
        GesturePhase::Began => cef::WheelEventPhase::BEGAN,
        GesturePhase::Moved if event.precise => cef::WheelEventPhase::CHANGED,
        GesturePhase::Moved => cef::WheelEventPhase::NONE,
        GesturePhase::Ended => cef::WheelEventPhase::ENDED,
    };
    let momentum_phase = if event.momentum {
        match event.phase {
            GesturePhase::Ended => cef::WheelEventPhase::ENDED,
            _ => cef::WheelEventPhase::CHANGED,
        }
    } else {
        cef::WheelEventPhase::NONE
    };

    cef::WheelInputEvent {
        modifiers: cef_keyboard_modifiers(event.mods),
        x: event.x,
        y: event.y,
        // Rune exposes the wheel position in the page-area element, not the
        // desktop origin. Supply its coordinates in the parent window space;
        // exact Wayland desktop coordinates are unavailable to this handler.
        screen_x: CONTENT_LEFT + event.x,
        screen_y: CONTENT_TOP + event.y,
        // Rune deltas describe content motion (positive right/down); CEF uses
        // positive values for page scrolling left/up, which has the same sign.
        delta_x: event.dx,
        delta_y: event.dy,
        // Rune expresses Linux wheel lines as 120 points per notch. Keep the
        // fractional tick as well as the point delta for high-resolution input.
        wheel_ticks_x: event.dx / 120.0,
        wheel_ticks_y: event.dy / 120.0,
        delta_units: if event.precise {
            cef::GestureScrollUnits::PRECISE_PIXEL
        } else {
            cef::GestureScrollUnits::PIXEL
        },
        phase,
        momentum_phase,
        ..Default::default()
    }
}

fn cursor_from_cef(raw: u32) -> Cursor {
    let is = |kind: CursorType| kind.get_raw() == raw;
    if is(CursorType::HAND) { Cursor::Pointer }
    else if is(CursorType::IBEAM) || is(CursorType::VERTICALTEXT) { Cursor::Text }
    else if is(CursorType::CROSS) { Cursor::Crosshair }
    else if is(CursorType::WAIT) { Cursor::Wait }
    else if is(CursorType::PROGRESS) { Cursor::Progress }
    else if is(CursorType::HELP) { Cursor::Help }
    else if is(CursorType::NOTALLOWED) || is(CursorType::NODROP) || is(CursorType::DND_NONE) { Cursor::NotAllowed }
    else if is(CursorType::MOVE) || is(CursorType::DND_MOVE) { Cursor::Move }
    else if is(CursorType::MIDDLEPANNING) || is(CursorType::MIDDLE_PANNING_VERTICAL) || is(CursorType::MIDDLE_PANNING_HORIZONTAL) { Cursor::AllScroll }
    else if is(CursorType::NONE) { Cursor::Hidden }
    else if is(CursorType::GRAB) { Cursor::Grab }
    else if is(CursorType::GRABBING) { Cursor::Grabbing }
    else if is(CursorType::ALIAS) || is(CursorType::DND_LINK) { Cursor::Alias }
    else if is(CursorType::COPY) || is(CursorType::DND_COPY) { Cursor::Copy }
    else if is(CursorType::CELL) { Cursor::Cell }
    else if is(CursorType::ZOOMIN) { Cursor::ZoomIn }
    else if is(CursorType::ZOOMOUT) { Cursor::ZoomOut }
    else if is(CursorType::COLUMNRESIZE) { Cursor::ResizeColumn }
    else if is(CursorType::ROWRESIZE) { Cursor::ResizeRow }
    else if is(CursorType::NORTHSOUTHRESIZE) { Cursor::ResizeNs }
    else if is(CursorType::EASTWESTRESIZE) { Cursor::ResizeEw }
    else if is(CursorType::NORTHWESTSOUTHEASTRESIZE) { Cursor::ResizeNwse }
    else if is(CursorType::NORTHEASTSOUTHWESTRESIZE) { Cursor::ResizeNesw }
    else if is(CursorType::NORTHRESIZE) { Cursor::ResizeN }
    else if is(CursorType::EASTRESIZE) { Cursor::ResizeE }
    else if is(CursorType::SOUTHRESIZE) { Cursor::ResizeS }
    else if is(CursorType::WESTRESIZE) { Cursor::ResizeW }
    else { Cursor::Default }
}

fn clipboard_context_matches(source_tab: usize, active_tab: usize, source_epoch: u64, current_epoch: u64, web_focused: bool, address_focused: bool) -> bool {
    source_tab == active_tab && source_epoch == current_epoch && web_focused && !address_focused
}

fn capture_browser_key(state: &mut State, event: &rune::KeyEvent, tx: &mut Tx) -> bool {
    if tx.text_focused() || state.shared.address_focused.load(Ordering::Acquire) { return false; }
    if event.is_command('l') {
        state.shared.web_focused.store(false, Ordering::Release);
        tx.focus("address", true);
        return true;
    }
    if !state.shared.web_focused.load(Ordering::Acquire) { return false; }
    let Some(host) = state.browsers.get(state.active_tab).and_then(|browser| browser.handle.host()) else { return false; };
    let code = cef_key_code(&event.key);
    if code == 0 && !matches!(&event.key, rune::Key::Text(_)) { return false; }
    if event.is_command('v') {
        // CEF's X11-Ozone clipboard does not reliably bridge to the native
        // Wayland clipboard in this host. Read via Rune's Wayland clipboard
        // backend, then commit into the focused CEF input after the async read.
        let source_tab = state.active_tab;
        let source_context = state.shared.focus_context.load(Ordering::Acquire);
        tx.read_clipboard(move |state: &mut State, content, _tx| {
            let same_context = clipboard_context_matches(
                source_tab,
                state.active_tab,
                source_context,
                state.shared.focus_context.load(Ordering::Acquire),
                state.shared.web_focused.load(Ordering::Acquire),
                state.shared.address_focused.load(Ordering::Acquire),
            );
            if same_context {
                if let Some(host) = state.browsers.get(source_tab).and_then(|browser| browser.handle.host()) {
                    let text = content.text().to_owned();
                    if !text.is_empty() {
                        send_browser_text(&host, &text);
                        state.shared.initial_external_frame.store(true, Ordering::Release);
                    }
                }
            }
        });
        return true;
    }
    if event.is_command('c') {
        let selected = state.shared.selected_text.lock().unwrap_or_else(|e| e.into_inner())
            .get(state.active_tab).cloned().unwrap_or_default();
        if !selected.is_empty() {
            tx.copy(selected);
        }
    }
    send_browser_key(&host, event);
    state.shared.initial_external_frame.store(true, Ordering::Release);
    true
}

fn utf16_index_at_byte(text: &str, byte: usize) -> u32 {
    text.get(..byte.min(text.len())).unwrap_or(text).encode_utf16().count().min(u32::MAX as usize) as u32
}

fn capture_browser_ime(state: &mut State, ime: &rune::Ime, tx: &mut Tx) -> bool {
    if tx.text_focused() || state.shared.address_focused.load(Ordering::Acquire)
        || !state.shared.web_focused.load(Ordering::Acquire) { return false; }
    let Some(host) = state.browsers.get(state.active_tab).and_then(|browser| browser.handle.host()) else { return false; };
    match ime {
        rune::Ime::Preedit(text, cursor, _) => {
            let selection = cursor.map(|(start, end)| Range {
                from: utf16_index_at_byte(text, start), to: utf16_index_at_byte(text, end),
            });
            host.ime_set_composition(Some(&text.as_str().into()), None, None, selection.as_ref());
            true
        }
        rune::Ime::Commit(text) => {
            host.ime_commit_text(Some(&text.as_str().into()), None, 0);
            state.shared.initial_external_frame.store(true, Ordering::Release);
            true
        }
        rune::Ime::Enabled => true,
        rune::Ime::Disabled => { host.ime_finish_composing_text(true as _); true }
        rune::Ime::Select(_) => false,
    }
}

fn navigate(state: &mut State) {
    state.shared.initial_external_frame.store(true, Ordering::Release);
    let value = state.urls[state.active_tab].text.trim().to_owned();
    let url = if value.starts_with("https://") || value.starts_with("http://") || value.starts_with("data:") {
        value
    } else if value.contains('.') && !value.contains(' ') {
        format!("https://{value}")
    } else {
        format!("https://www.google.com/search?q={}", encode_query_component(&value))
    };
    state.urls[state.active_tab].text = url.clone();
    if let Some(main) = state.browsers.get(state.active_tab).and_then(|b| b.handle.main_frame()) {
        main.load_url(Some(&url.as_str().into()));
    }
}

fn encode_query_component(value: &str) -> String {
    let mut encoded = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            encoded.push(byte as char);
        } else {
            use std::fmt::Write;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded
}

fn view(state: &State, _: &mut Cx<State>) -> El {
    let tabs = row().w_full().h(36.0).gap(6.0)
        .child(el().key("tab-1").size(96.0, 32.0).child(text("Tab 1")).on_press(|s: &mut State| { s.active_tab = 0; s.shared.active_tab.store(0, Ordering::Release); s.shared.focus_context.fetch_add(1, Ordering::AcqRel); s.shared.initial_external_frame.store(true, Ordering::Release); }))
        .child(el().key("tab-2").size(96.0, 32.0).child(text("Tab 2")).on_press(|s: &mut State| { s.active_tab = 1; s.shared.active_tab.store(1, Ordering::Release); s.shared.focus_context.fetch_add(1, Ordering::AcqRel); s.shared.initial_external_frame.store(true, Ordering::Release); }));
    let controls = row().w_full().h(44.0).gap(5.0)
        .child(el().key("back").size(38.0, 38.0).child(text("←")).on_press(|s: &mut State| { if let Some(b) = s.browsers.get(s.active_tab) { b.handle.go_back(); s.shared.initial_external_frame.store(true, Ordering::Release); } }))
        .child(el().key("forward").size(38.0, 38.0).child(text("→")).on_press(|s: &mut State| { if let Some(b) = s.browsers.get(s.active_tab) { b.handle.go_forward(); s.shared.initial_external_frame.store(true, Ordering::Release); } }))
        .child(el().key("reload").size(38.0, 38.0).child(text("↻")).on_press(|s: &mut State| { if let Some(b) = s.browsers.get(s.active_tab) { b.handle.reload(); s.shared.initial_external_frame.store(true, Ordering::Release); } }))
        .child(if state.extension_action_url.is_some() {
            el().key("extension-action").label("Open configured extension page").size(104.0, 38.0).child(text("Extension")).on_press(|s: &mut State| open_extension_action(s))
        } else {
            el().key("extension-action-hidden").size(0.0, 0.0)
        })
        .child(text_input(&state.urls[state.active_tab], tok::type_::BODY).key("address").label("Address").single_line().grow(1.0).h(38.0)
            .on_edit(|s: &mut State| &mut s.urls[s.active_tab])
            .on_submit(|s: &mut State, _| navigate(s))
            .on_focus_change(|s: &mut State, focused, _| {
                s.shared.address_focused.store(focused, Ordering::Release);
                s.shared.focus_context.fetch_add(1, Ordering::AcqRel);
                if focused { s.shared.web_focused.store(false, Ordering::Release); }
                if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) { host.set_focus((!focused) as _); }
            }));
    col().w_full().h_full().padding(8.0).gap(4.0).child(tabs).child(controls).child(
        el().key("page-area").label("Web page").w_full().grow(1.0).hit().focusable(true)
            .cursor(cursor_from_cef(state.shared.cursor_type.load(Ordering::Acquire) as u32))
            .on_focus_change(|s: &mut State, focused, _| {
                s.shared.web_focused.store(focused, Ordering::Release);
                s.shared.focus_context.fetch_add(1, Ordering::AcqRel);
                if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) { host.set_focus(focused as _); }
            })
            .on_pointer_move_local(|s: &mut State, p, _| {
                if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) {
                    let buttons = if s.shared.pointer_down.load(Ordering::Acquire) { 1 << 4 } else { 0 };
                    host.send_mouse_move_event(Some(&MouseEvent { x: p.x as i32, y: p.y as i32, modifiers: buttons }), false as _);
                }
            })
            // Rune's captured drag handler reports Down immediately, then Move
            // events and the real Up on release. Use that sequence for ordinary
            // clicks too; a synthetic down/up pair in on_press closes CEF menus
            // before users can interact with popup surfaces.
            .on_drag(|s: &mut State, drag: &mut Drag, tx| {
                let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) else { return; };
                let mouse = MouseEvent {
                    x: drag.x.round() as i32,
                    y: drag.y.round() as i32,
                    modifiers: if matches!(drag.phase, Phase::Move | Phase::Down) { 1 << 4 } else { 0 },
                };
                match drag.phase {
                    Phase::Down => {
                        tx.focus("page-area", true);
                        s.shared.web_focused.store(true, Ordering::Release);
                        s.shared.focus_context.fetch_add(1, Ordering::AcqRel);
                        host.set_focus(true as _);
                        s.shared.pointer_down.store(true, Ordering::Release);
                        host.send_mouse_click_event(Some(&mouse), MouseButtonType::LEFT, false as _, drag.clicks.min(i32::MAX as u32) as i32);
                        eprintln!("RUNE_CEF_POINTER_CLICK_DOWN tab={} x={} y={} clicks={}", s.active_tab, mouse.x, mouse.y, drag.clicks);
                    }
                    Phase::Move => host.send_mouse_move_event(Some(&mouse), false as _),
                    Phase::Up => {
                        host.send_mouse_click_event(Some(&mouse), MouseButtonType::LEFT, true as _, drag.clicks.min(i32::MAX as u32) as i32);
                        s.shared.pointer_down.store(false, Ordering::Release);
                        eprintln!("RUNE_CEF_POINTER_CLICK_UP tab={} x={} y={} clicks={}", s.active_tab, mouse.x, mouse.y, drag.clicks);
                    }
                }
                s.shared.initial_external_frame.store(true, Ordering::Release);
            })
            .on_wheel(|s: &mut State, e, _| {
                let count = s.shared.wheel_events.fetch_add(1, Ordering::Relaxed) + 1;
                if let Some(host) = s.browsers.get(s.active_tab).and_then(|b| b.handle.host()) {
                    {
                        let mut events = s.shared.wheel_event_at.lock().unwrap_or_else(|e| e.into_inner());
                        if events.len() <= s.active_tab { events.resize(s.active_tab + 1, None); }
                        events[s.active_tab] = Some(Instant::now());
                    }
                    if count <= 20 {
                        eprintln!("RUNE_CEF_WHEEL_INPUT count={count} tab={} x={:.2} y={:.2} dx={:.3} dy={:.3} precise={} notch={} phase={:?} momentum={}", s.active_tab, e.x, e.y, e.dx, e.dy, e.precise, e.notch, e.phase, e.momentum);
                    }
                    if e.notch {
                        // Keep ordinary notched wheels on the established CEF
                        // path. It needs no desktop position and retains the
                        // already verified mouse-wheel behavior.
                        host.send_mouse_wheel_event(
                            Some(&MouseEvent { x: e.x as i32, y: e.y as i32, ..Default::default() }),
                            e.dx.round() as i32,
                            e.dy.round() as i32,
                        );
                    } else {
                        // Precise touchpads and free-spinning wheels keep their
                        // fractional deltas and gesture phases in CEF 158's API.
                        let wheel = cef_wheel_input(e);
                        if count <= 20 {
                            eprintln!("RUNE_CEF_WHEEL_EVENT count={count} tab={} delta=({:.3},{:.3}) ticks=({:.3},{:.3}) units={} phase={} momentum_phase={}", s.active_tab, wheel.delta_x, wheel.delta_y, wheel.wheel_ticks_x, wheel.wheel_ticks_y, wheel.delta_units.get_raw(), wheel.phase.get_raw(), wheel.momentum_phase.get_raw());
                        }
                        host.send_wheel_event(Some(&wheel));
                    }
                    s.shared.initial_external_frame.store(true, Ordering::Release);
                }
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
        .on_key_capture(capture_browser_key)
        .on_ime(capture_browser_ime)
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

#[cfg(test)]
mod tests {
    use super::{cef_text_key_code, cef_wheel_input, clipboard_context_matches, cursor_from_cef, encode_query_component, valid_extension_action_url};

    #[test]
    fn query_component_encodes_reserved_and_unicode_bytes() {
        assert_eq!(encode_query_component("red fox + blue"), "red%20fox%20%2B%20blue");
        assert_eq!(encode_query_component("café"), "caf%C3%A9");
        assert_eq!(encode_query_component("a/b?c=d"), "a%2Fb%3Fc%3Dd");
    }

    #[test]
    fn extension_action_url_accepts_only_chrome_extension_urls() {
        assert!(valid_extension_action_url("chrome-extension://hojifojjnbinebmnplghicbiipbipkbn/popup.html"));
        assert!(!valid_extension_action_url("https://example.com/popup.html"));
        assert!(!valid_extension_action_url("chrome-extension://short/popup.html"));
        assert!(!valid_extension_action_url("chrome-extension://hojifojjnbinebmnplghicbiipbipkbn/\npopup.html"));
    }

    #[test]
    fn asynchronous_clipboard_result_requires_unchanged_tab_and_web_focus() {
        assert!(clipboard_context_matches(1, 1, 7, 7, true, false));
        assert!(!clipboard_context_matches(1, 0, 7, 7, true, false));
        assert!(!clipboard_context_matches(1, 1, 7, 8, true, false));
        assert!(!clipboard_context_matches(1, 1, 7, 7, false, false));
        assert!(!clipboard_context_matches(1, 1, 7, 7, true, true));
    }

    #[test]
    fn cef_cursor_types_map_to_supported_rune_cursors() {
        assert_eq!(cursor_from_cef(cef::CursorType::HAND.get_raw()), rune::Cursor::Pointer);
        assert_eq!(cursor_from_cef(cef::CursorType::IBEAM.get_raw()), rune::Cursor::Text);
        assert_eq!(cursor_from_cef(cef::CursorType::NORTHSOUTHRESIZE.get_raw()), rune::Cursor::ResizeNs);
        assert_eq!(cursor_from_cef(cef::CursorType::NONE.get_raw()), rune::Cursor::Hidden);
    }

    #[test]
    fn printable_punctuation_uses_cefs_portable_key_mapping() {
        assert_eq!(cef_text_key_code('#'), 51);
        assert_eq!(cef_text_key_code('$'), 52);
        assert_eq!(cef_text_key_code('A'), 65);
        assert_eq!(cef_text_key_code('9'), 57);
        assert_eq!(cef_text_key_code(' '), 32);
        assert_eq!(cef_text_key_code('é'), 0);
    }

    #[test]
    fn precise_wheel_keeps_fractional_deltas_and_phases() {
        let wheel = cef_wheel_input(
            rune::WheelEvent::new(0.25, -0.5)
                .at(12.5, 44.25)
                .precise(true)
                .phase(rune::GesturePhase::Began),
        );
        assert_eq!((wheel.x, wheel.y), (12.5, 44.25));
        assert_eq!((wheel.screen_x, wheel.screen_y), (20.5, 140.25));
        assert_eq!((wheel.delta_x, wheel.delta_y), (0.25, -0.5));
        assert!((wheel.wheel_ticks_x - 0.25 / 120.0).abs() < 0.000001);
        assert!((wheel.wheel_ticks_y + 0.5 / 120.0).abs() < 0.000001);
        assert_eq!(wheel.delta_units.get_raw(), cef::GestureScrollUnits::PRECISE_PIXEL.get_raw());
        assert_eq!(wheel.phase.get_raw(), cef::WheelEventPhase::BEGAN.get_raw());

        let momentum = cef_wheel_input(
            rune::WheelEvent::new(0.0, 0.25)
                .precise(true)
                .phase(rune::GesturePhase::Moved)
                .momentum(true),
        );
        assert_eq!(momentum.delta_y, 0.25);
        assert_eq!(momentum.phase.get_raw(), cef::WheelEventPhase::CHANGED.get_raw());
        assert_eq!(momentum.momentum_phase.get_raw(), cef::WheelEventPhase::CHANGED.get_raw());
    }

    #[test]
    fn notched_wheel_maps_rune_content_direction_to_cef_scroll_direction() {
        let wheel = cef_wheel_input(rune::WheelEvent::new(0.0, -120.0));
        assert_eq!(wheel.delta_y, -120.0);
        assert_eq!(wheel.wheel_ticks_y, -1.0);
        assert_eq!(wheel.delta_units.get_raw(), cef::GestureScrollUnits::PIXEL.get_raw());
        assert_eq!(wheel.phase.get_raw(), cef::WheelEventPhase::NONE.get_raw());
    }
}
