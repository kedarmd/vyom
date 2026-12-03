use cef::{self, args::Args, osr_texture_import::shared_texture_handle::SharedTextureHandle, *};
use rune::compose::{Compositor, Frame, GpuHandle};
use rune::{AppSpec, Cx, El, Tx, Waker, el, wgpu};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct CefFrame {
    id: u64,
    texture: Arc<wgpu::Texture>,
}

#[derive(Default)]
struct Shared {
    gpu: Mutex<Option<GpuHandle>>,
    frame: Mutex<Option<CefFrame>>,
    waker: Mutex<Option<Waker>>,
    dirty: AtomicBool,
    scheduled_pump_ms: AtomicU64,
    scheduled_pump_calls: AtomicU64,
    next_frame: AtomicU64,
    last_encoded: AtomicU64,
    last_completed: Arc<AtomicU64>,
    closing: AtomicBool,
    closed: AtomicBool,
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
            // Linux sandboxes intentionally restrict status queries from inside the process;
            // the host-side evidence collector reads NSpid/NoNewPrivs/Seccomp from /proc.
            eprintln!("RUNE_CEF_RENDERER_PROCESS_STARTED pid_in_namespace={}", std::process::id());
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
            _process_type: Option<&CefString>,
            command_line: Option<&mut CommandLine>,
        ) {
            let Some(command_line) = command_line else { return };
            command_line.append_switch(Some(&"no-startup-window".into()));
            command_line.append_switch(Some(&"enable-logging=stderr".into()));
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
}

wrap_render_handler! {
    struct PageRendererBuilder { renderer: PageRenderer }
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut cef::Browser>, rect: Option<&mut Rect>) {
            if let Some(rect) = rect { rect.width = 640; rect.height = 360; }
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
            let imported = gpu.with(|device, queue| unsafe { handle.import_texture(device, queue) });
            let Some(Ok(texture)) = imported else {
                eprintln!("RUNE_CEF_GPU_IMPORT_FAILED device_lost={}", gpu.is_lost());
                return;
            };

            let id = self.renderer.shared.next_frame.fetch_add(1, Ordering::Relaxed) + 1;
            let frame = CefFrame { id, texture: Arc::new(texture) };
            *self.renderer.shared.frame.lock().unwrap_or_else(|e| e.into_inner()) = Some(frame);
            self.renderer.shared.dirty.store(true, Ordering::Release);
            if id == 1 || id % 60 == 0 {
                eprintln!(
                    "RUNE_CEF_GPU_IMPORT_OK frame={id} capture_counter={} modifier={} dimensions={}x{} renderer_device_key={:?} copied_to_owned_texture=true gpu_copy_waited_before_callback_return=true cpu_readback=false",
                    info.extra.capture_counter,
                    info.modifier,
                    info.extra.coded_size.width,
                    info.extra.coded_size.height,
                    gpu.key(),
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
            self.life_span.shared.closed.store(true, Ordering::Release);
            eprintln!("RUNE_CEF_ON_BEFORE_CLOSE observed");
        }
    }
}

wrap_client! {
    struct PageClientBuilder { renderer: RenderHandler, life_span: LifeSpanHandler }
    impl Client {
        fn render_handler(&self) -> Option<RenderHandler> { Some(self.renderer.clone()) }
        fn life_span_handler(&self) -> Option<LifeSpanHandler> { Some(self.life_span.clone()) }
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
        if let Some(gpu) = frame.gpu_handle() {
            let mut shared_gpu = self.shared.gpu.lock().unwrap_or_else(|e| e.into_inner());
            if shared_gpu.as_ref().is_none_or(|old| old.key() != gpu.key()) {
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
        }
        self.prepare_device(frame);
        frame.draw_ui();

        let Some((id, texture)) = self
            .shared
            .frame
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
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
        let scale = (frame.size.0 as f32 / source.width as f32)
            .min(frame.size.1 as f32 / source.height as f32);
        let width = source.width as f32 * scale;
        let height = source.height as f32 * scale;
        pass.set_viewport(
            (frame.size.0 as f32 - width) * 0.5,
            (frame.size.1 as f32 - height) * 0.5,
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
        self.shared.last_encoded.store(id, Ordering::Release);
    }

    fn release_gpu(&mut self) {
        self.device_key = None;
        self.bind_layout = None;
        self.pipeline = None;
        self.sampler = None;
        self.bind_group = None;
        self.bound_texture = None;
        *self.shared.gpu.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

struct State {
    shared: Arc<Shared>,
    browser: Option<Browser>,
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
        browser: None,
        app: None,
    }
}

fn setup(state: &mut State, waker: Waker) {
    *state.shared.waker.lock().unwrap_or_else(|e| e.into_inner()) = Some(waker);
    let app = CEF_APP
        .with(|slot| slot.borrow_mut().take())
        .expect("CEF initialized before Rune");
    let window = WindowInfo {
        windowless_rendering_enabled: true as _,
        shared_texture_enabled: true as _,
        external_begin_frame_enabled: true as _,
        ..Default::default()
    };
    let renderer = PageRendererBuilder::new(PageRenderer {
        shared: state.shared.clone(),
    });
    let life_span = PageLifeSpanBuilder::new(PageLifeSpan {
        shared: state.shared.clone(),
    });
    let mut client = PageClientBuilder::new(renderer, life_span);
    let html = "data:text/html,<html><body style='background:%2316202c;color:white;font:32px sans-serif'><h1>Vyom Rune accelerated CEF</h1><p id='frame'>Actual CEF GPU frame 0</p><script>let n=0;setInterval(()=>document.getElementById('frame').textContent='Actual CEF GPU frame '+(++n),100)</script></body></html>";
    let browser = browser_host_create_browser_sync(
        Some(&window),
        Some(&mut client),
        Some(&html.into()),
        Some(&BrowserSettings {
            windowless_frame_rate: 30,
            ..Default::default()
        }),
        None,
        None,
    );
    state.browser = browser.map(|handle| Browser { handle });
    assert!(state.browser.is_some(), "CEF browser creation failed");
    state.app = Some(app);
}

fn poll(state: &mut State, _now: f64, tx: &mut Tx) -> bool {
    // CEF requests wake this pump early; the 33ms cap is its documented maximum regular
    // interval when no schedule callback arrives. A pump alone never redraws Rune.
    if let Some(host) = state
        .browser
        .as_mut()
        .and_then(|browser| browser.handle.host())
    {
        host.send_external_begin_frame();
    }
    do_message_loop_work();
    if !state.shared.closing.load(Ordering::Acquire) {
        let delay = state
            .shared
            .scheduled_pump_ms
            .swap(u64::MAX, Ordering::AcqRel)
            .min(33)
            .max(1);
        tx.wake_after(Duration::from_millis(delay));
    }
    state.shared.dirty.swap(false, Ordering::AcqRel)
}

fn on_close(state: &mut State, _tx: &mut Tx) {
    state.shared.closing.store(true, Ordering::Release);
    if let Some(host) = state
        .browser
        .as_mut()
        .and_then(|browser| browser.handle.host())
    {
        host.close_browser(true as _);
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while !state.shared.closed.load(Ordering::Acquire) && Instant::now() < deadline {
        do_message_loop_work();
        std::thread::sleep(Duration::from_millis(5));
    }
    if !state.shared.closed.load(Ordering::Acquire) {
        eprintln!(
            "RUNE_CEF_SHUTDOWN_TIMEOUT browser_close_timeout_ms=5000; exiting without cef::shutdown"
        );
        std::process::exit(70);
    }
    // Drop the owning browser reference only after CEF acknowledges OnBeforeClose.
    state.browser.take();
    eprintln!("RUNE_CEF_BROWSER_REFERENCE_RELEASED after=OnBeforeClose");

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
}

fn view(_state: &State, _cx: &mut Cx<State>) -> El {
    el().key("cef-gpu-page")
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
        scheduled_pump_ms: AtomicU64::new(u64::MAX),
        ..Default::default()
    });
    assert!(SHARED.set(shared.clone()).is_ok(), "shared state set once");
    let settings = Settings {
        root_cache_path: cache.as_str().into(),
        no_sandbox: false as _,
        windowless_rendering_enabled: true as _,
        external_message_pump: true as _,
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
