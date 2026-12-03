use cef::{self, args::Args, *};
use rune::native_surface::{ByteFrame, ColorInfo, Format};
use rune::{AppSpec, Cx, El, NativeSurface, SurfaceFit, Tx, Waker, el};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use std::{thread, time::Duration};

static PAINT_LOGGED: AtomicBool = AtomicBool::new(false);
thread_local! { static CEF_APP: RefCell<Option<App>> = const { RefCell::new(None) }; }
thread_local! { static WAKE_STOP: RefCell<Option<mpsc::Sender<()>>> = const { RefCell::new(None) }; }
thread_local! { static WAKE_JOIN: RefCell<Option<JoinHandle<()>>> = const { RefCell::new(None) }; }
thread_local! { static CEF_SURFACE: RefCell<Option<NativeSurface>> = const { RefCell::new(None) }; }

#[derive(Clone)]
struct BrowserApp;
wrap_app! {
    struct BrowserAppBuilder { app: BrowserApp }
    impl App {
        fn on_before_command_line_processing(&self, _process_type: Option<&CefString>, command_line: Option<&mut CommandLine>) {
            if let Some(command_line) = command_line {
                command_line.append_switch(Some(&"no-startup-window".into()));
                command_line.append_switch(Some(&"enable-logging=stderr".into()));
            }
        }
    }
}

#[derive(Clone)]
struct PageRenderer {
    surface: NativeSurface,
}
wrap_render_handler! {
    struct PageRendererBuilder { renderer: PageRenderer }
    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(rect) = rect { rect.width = 1280; rect.height = 720; }
        }
        fn on_paint(&self, _browser: Option<&mut Browser>, type_: PaintElementType, _dirty: Option<&[Rect]>, buffer: *const u8, width: i32, height: i32) {
            if !PAINT_LOGGED.swap(true, Ordering::Relaxed) {
                eprintln!("RUNE_CEF_CPU_PAINT type={type_:?} size={width}x{height} format=BGRA; copying CEF-owned bytes before callback return");
            }
            if buffer.is_null() || width <= 0 || height <= 0 || type_ != PaintElementType::default() { return; }
            let len = width as usize * height as usize * 4;
            let bytes = unsafe { std::slice::from_raw_parts(buffer, len) }.to_vec();
            let frame = ByteFrame { width: width as u32, height: height as u32, format: Format::Bgra, color: ColorInfo::default(), planes: [bytes, Vec::new()] };
            if let Err(error) = self.renderer.surface.push_bytes(frame, 1) { eprintln!("Rune surface frame rejected: {error}"); }
        }
    }
}
#[derive(Clone)]
struct PageLifeSpan {
    closed: Arc<AtomicBool>,
}
wrap_life_span_handler! {
    struct PageLifeSpanBuilder { life_span: PageLifeSpan }
    impl LifeSpanHandler {
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            self.life_span.closed.store(true, Ordering::Release);
            eprintln!("CEF_ON_BEFORE_CLOSE observed");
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

struct State {
    surface: NativeSurface,
    _app: Option<App>,
    _browser: Option<Browser>,
    browser_closed: Arc<AtomicBool>,
}
fn init() -> State {
    State {
        surface: NativeSurface::new(),
        _app: None,
        _browser: None,
        browser_closed: Arc::new(AtomicBool::new(false)),
    }
}
fn setup(state: &mut State, waker: Waker) {
    state.surface.set_waker(waker.clone());
    CEF_SURFACE.with(|slot| *slot.borrow_mut() = Some(state.surface.clone()));
    // CEF initialization and subprocess dispatch happen in main() before Rune starts.
    let app = CEF_APP
        .with(|slot| slot.borrow_mut().take())
        .expect("CEF initialized before Rune");
    let window = WindowInfo {
        windowless_rendering_enabled: true as _,
        external_begin_frame_enabled: true as _,
        ..Default::default()
    };
    let renderer = PageRendererBuilder::new(PageRenderer {
        surface: state.surface.clone(),
    });
    let life_span = PageLifeSpanBuilder::new(PageLifeSpan {
        closed: state.browser_closed.clone(),
    });
    let mut client = PageClientBuilder::new(renderer, life_span);
    state._browser = browser_host_create_browser_sync(Some(&window), Some(&mut client), Some(&"data:text/html,<html><body style='background:%2316202c;color:white;font:32px sans-serif'><h1>Vyom Rune + CEF</h1><p>CEF CPU paint copied into Rune NativeSurface</p></body></html>".into()), Some(&BrowserSettings { windowless_frame_rate: 30, ..Default::default() }), None, None);
    assert!(state._browser.is_some(), "CEF browser creation failed");
    state._app = Some(app);
    let (stop_tx, stop_rx) = mpsc::channel();
    WAKE_STOP.with(|slot| *slot.borrow_mut() = Some(stop_tx));
    let join = thread::spawn(move || {
        while stop_rx.recv_timeout(Duration::from_millis(16)).is_err() {
            waker();
        }
    });
    WAKE_JOIN.with(|slot| *slot.borrow_mut() = Some(join));
}
fn poll(state: &mut State, _now: f64, _tx: &mut Tx) -> bool {
    if let Some(host) = state._browser.as_mut().and_then(|browser| browser.host()) {
        host.send_external_begin_frame();
    }
    do_message_loop_work();
    false
}
fn on_close(state: &mut State, _tx: &mut Tx) {
    WAKE_STOP.with(|slot| {
        if let Some(stop) = slot.borrow_mut().take() {
            let _ = stop.send(());
        }
    });
    WAKE_JOIN.with(|slot| {
        if let Some(join) = slot.borrow_mut().take() {
            let _ = join.join();
        }
    });
    CEF_SURFACE.with(|slot| {
        if let Some(surface) = slot.borrow_mut().take() {
            surface.set_waker(Arc::new(|| {}));
        }
    });
    if let Some(host) = state._browser.as_mut().and_then(|browser| browser.host()) {
        host.close_browser(true as _);
    }
    while !state.browser_closed.load(Ordering::Acquire) {
        do_message_loop_work();
        thread::sleep(Duration::from_millis(10));
    }
    eprintln!("CEF browser close acknowledged before CEF shutdown");
}
fn view(state: &State, _: &mut Cx<State>) -> El {
    el().key("cef-page")
        .native_surface(&state.surface, SurfaceFit::Fit)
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
    std::fs::create_dir_all(&cache).expect("create profile");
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
    rune::App::new(AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        ..AppSpec::new("Vyom CEF experiment", (960.0, 600.0), init, view)
    })
    .on_close(on_close)
    .run();
    shutdown();
}
