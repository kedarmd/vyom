use cef::{
    self, BrowserProcessHandler, ImplBrowserProcessHandler, WrapBrowserProcessHandler, rc::Rc, *,
};
use cef::{ImplRequestContextHandler, RequestContextHandler, WrapRequestContextHandler};
use std::{cell::RefCell, sync::Arc};

#[derive(Clone)]
pub struct OsrApp {}

impl OsrApp {
    pub fn new() -> Self {
        Self {}
    }
}

wrap_app! {
    pub(crate) struct AppBuilder {
        app: OsrApp,
    }

    impl App {
        fn on_before_command_line_processing(
            &self,
            _process_type: Option<&cef::CefStringUtf16>,
            command_line: Option<&mut cef::CommandLine>,
        ) {
            let Some(command_line) = command_line else {
                return;
            };

            command_line.remove_switch(Some(&"remote-debugging-port".into()));
            command_line.remove_switch(Some(&"remote-debugging-pipe".into()));

            command_line.append_switch(Some(&"no-startup-window".into()));
            command_line.append_switch(Some(&"noerrdialogs".into()));
            command_line.append_switch(Some(&"hide-crash-restore-bubble".into()));
            command_line.append_switch(Some(&"use-mock-keychain".into()));
            command_line.append_switch(Some(&"enable-logging=stderr".into()));
            if let Some(gl_backend) = std::env::var_os("VYOM_CEF_GL_BACKEND") {
                let gl_backend = gl_backend.to_string_lossy();
                command_line.append_switch_with_value(
                    Some(&"use-gl".into()),
                    Some(&gl_backend.as_ref().into()),
                );
            }
            if let Some(angle_backend) = std::env::var_os("VYOM_CEF_ANGLE_BACKEND") {
                let angle_backend = angle_backend.to_string_lossy();
                command_line.append_switch_with_value(
                    Some(&"use-angle".into()),
                    Some(&angle_backend.as_ref().into()),
                );
            }
            if let Some(ozone_platform) = std::env::var_os("VYOM_CEF_OZONE_PLATFORM") {
                let ozone_platform = ozone_platform.to_string_lossy();
                command_line.append_switch_with_value(
                    Some(&"ozone-platform".into()),
                    Some(&ozone_platform.as_ref().into()),
                );
            }
            // Enable narrowly-scoped Chromium logging only for an explicit M0
            // allocator diagnostic run.
            if std::env::var_os("VYOM_CEF_DIAGNOSTICS").is_some() {
                command_line.append_switch_with_value(Some(&"v".into()), Some(&"1".into()));
                command_line.append_switch_with_value(
                    Some(&"vmodule".into()),
                    Some(&"gpu_init=2,gpu_process_host=2,gpu_data_manager_impl_private=2,shared_image_factory=2,gpu_memory_buffer_factory_native_pixmap=2,gl_surface_egl=2,egl_util=2,gmb_video_frame_pool_context_provider_impl=2,mappable_shared_image_video_frame_pool=2,renderable_mappable_shared_image_video_frame_pool=2,frame_sink_video_capturer_impl=2".into()),
                );
            }
        }

        fn browser_process_handler(&self) -> Option<cef::BrowserProcessHandler> {
            Some(BrowserProcessHandlerBuilder::build(
                OsrBrowserProcessHandler::new(),
            ))
        }
    }
}

impl AppBuilder {
    pub(crate) fn build(app: OsrApp) -> cef::App {
        Self::new(app)
    }
}

#[derive(Clone)]
pub struct OsrBrowserProcessHandler {
    is_cef_ready: RefCell<bool>,
}

impl OsrBrowserProcessHandler {
    pub fn new() -> Self {
        Self {
            is_cef_ready: RefCell::new(false),
        }
    }
}

wrap_browser_process_handler! {
    pub(crate) struct BrowserProcessHandlerBuilder {
        handler: OsrBrowserProcessHandler,
    }

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            *self.handler.is_cef_ready.borrow_mut() = true;
        }

        fn on_before_child_process_launch(&self, command_line: Option<&mut CommandLine>) {
            let Some(command_line) = command_line else {
                return;
            };

            command_line.remove_switch(Some(&"remote-debugging-port".into()));
            command_line.remove_switch(Some(&"remote-debugging-pipe".into()));

            command_line.append_switch(Some(&"disable-session-crashed-bubble".into()));
            command_line.append_switch(Some(&"enable-logging=stderr".into()));
        }
    }
}

impl BrowserProcessHandlerBuilder {
    pub(crate) fn build(handler: OsrBrowserProcessHandler) -> BrowserProcessHandler {
        Self::new(handler)
    }
}

#[derive(Clone)]
pub struct OsrRenderHandler {
    device_scale_factor: f32,
    size: std::rc::Rc<RefCell<winit::dpi::LogicalSize<f32>>>,
    _device: wgpu::Device,
    _queue: wgpu::Queue,
    redraw: Arc<dyn Fn() + Send + Sync>,
}

impl OsrRenderHandler {
    pub fn new(
        _device: wgpu::Device,
        _queue: wgpu::Queue,
        device_scale_factor: f32,
        size: winit::dpi::LogicalSize<f32>,
        redraw: Arc<dyn Fn() + Send + Sync>,
    ) -> (Self, std::rc::Rc<RefCell<winit::dpi::LogicalSize<f32>>>) {
        let size = std::rc::Rc::new(RefCell::new(size));
        (
            Self {
                size: size.clone(),
                device_scale_factor,
                _device,
                _queue,
                redraw,
            },
            size,
        )
    }
}

wrap_render_handler! {
    pub struct RenderHandlerBuilder {
        handler: OsrRenderHandler,
    }

    impl RenderHandler {
        fn view_rect(&self, _browser: Option<&mut Browser>, rect: Option<&mut Rect>) {
            if let Some(rect) = rect {
                let size = self.handler.size.borrow();
                // size must be non-zero
                if size.width > 0.0 && size.height > 0.0 {
                    rect.width = size.width as _;
                    rect.height = size.height as _;
                }
            }
        }

        fn screen_info(
            &self,
            _browser: Option<&mut Browser>,
            screen_info: Option<&mut ScreenInfo>,
        ) -> ::std::os::raw::c_int {
            if let Some(screen_info) = screen_info {
                screen_info.device_scale_factor = self.handler.device_scale_factor;
                return true as _;
            }
            false as _
        }

        fn screen_point(
            &self,
            _browser: Option<&mut Browser>,
            _view_x: ::std::os::raw::c_int,
            _view_y: ::std::os::raw::c_int,
            _screen_x: Option<&mut ::std::os::raw::c_int>,
            _screen_y: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            false as _
        }

        #[cfg(all(
            any(target_os = "macos", target_os = "windows", target_os = "linux"),
            feature = "accelerated_osr"
        ))]
        fn on_accelerated_paint(
            &self,
            _browser: Option<&mut Browser>,
            type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            info: Option<&AcceleratedPaintInfo>,
        ) {
            let Some(info) = info else { return };

            #[cfg(target_os = "linux")]
            eprintln!("CEF_ACCELERATED_PAINT type={type_:?} format={:?} planes={} modifier={} coded={}x{} visible={:?} counter={} plane_layouts={:?}",
                info.format, info.plane_count, info.modifier, info.extra.coded_size.width,
                info.extra.coded_size.height, info.extra.visible_rect, info.extra.capture_counter,
                info.planes.iter().take(info.plane_count.max(0) as usize).map(|p| {
                    let fd_link = std::fs::read_link(format!("/proc/self/fd/{}", p.fd))
                        .map(|path| path.display().to_string());
                    let fd_info = std::fs::read_to_string(format!("/proc/self/fdinfo/{}", p.fd))
                        .ok()
                        .map(|contents| contents.lines().collect::<Vec<_>>().join(";"));
                    (p.fd, p.stride, p.offset, fd_link, fd_info)
                }).collect::<Vec<_>>());

            let src_texture = {
                use cef::osr_texture_import::shared_texture_handle::SharedTextureHandle;

                if type_ != PaintElementType::default() {
                    return;
                }

                let shared_handle = SharedTextureHandle::new(info);
                if let SharedTextureHandle::Unsupported = shared_handle {
                    eprintln!("Platform does not support accelerated painting");
                    return;
                }

                // SAFETY: CEF keeps this frame valid for the callback. The pinned
                // cef-rs importer copies it into an application-owned texture and waits
                // for that GPU copy before returning; it does not retain CEF's DMA-BUF.
                // This assumes CEF and wgpu use the same GPU/driver.
                match unsafe {
                    shared_handle.import_texture(&self.handler._device, &self.handler._queue)
                } {
                    Ok(texture) => {
                        #[cfg(target_os = "linux")]
                        eprintln!("CEF_DMA_BUF_IMPORT_OK copied_to_owned_texture=true gpu_copy_completed_before_callback_return=true");
                        texture
                    }
                    Err(e) => {
                        eprintln!("Failed to import shared texture: {:?}", e);
                        return;
                    }
                }
            };

            let sampler = self
                .handler
                ._device
                .create_sampler(&wgpu::SamplerDescriptor {
                    address_mode_u: wgpu::AddressMode::ClampToEdge,
                    address_mode_v: wgpu::AddressMode::ClampToEdge,
                    address_mode_w: wgpu::AddressMode::ClampToEdge,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    ..Default::default()
                });

            let texture_bind_group_layout =
                self.handler
                    ._device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("Cef Texture Bind Group Layout"),
                        entries: &[
                            wgpu::BindGroupLayoutEntry {
                                binding: 0,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Texture {
                                    multisampled: false,
                                    view_dimension: wgpu::TextureViewDimension::D2,
                                    sample_type: wgpu::TextureSampleType::Float {
                                        filterable: true,
                                    },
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

            let bind_group = self
                .handler
                ._device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("Cef Texture Bind Group"),
                    layout: &texture_bind_group_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&src_texture.create_view(
                                &wgpu::TextureViewDescriptor {
                                    label: Some("Cef Texture View"),
                                    ..Default::default()
                                },
                            )),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                    ],
                });

            TEXTURE.with_borrow_mut(|texture| {
                texture.replace(bind_group);
            });
            (self.handler.redraw)();
        }

        #[cfg(any(target_os = "macos", target_os = "windows", target_os = "linux"))]
        fn on_paint(
            &self,
            _browser: Option<&mut Browser>,
            _type_: PaintElementType,
            _dirty_rects: Option<&[Rect]>,
            buffer: *const u8,
            width: ::std::os::raw::c_int,
            height: ::std::os::raw::c_int,
        ) {
            use wgpu::{Extent3d, TextureDescriptor, TextureDimension, TextureUsages};

            if buffer.is_null() || width <= 0 || height <= 0 {
                return;
            }

            eprintln!("CEF_CPU_PAINT type={_type_:?} size={width}x{height}");

            let buffer_size = (width * height * 4) as usize; // BGRA format
            let buffer_slice = unsafe { std::slice::from_raw_parts(buffer, buffer_size) };

            // Create texture from CEF paint buffer
            let texture_desc = TextureDescriptor {
                label: Some("CEF Paint Texture"),
                size: Extent3d {
                    width: width as u32,
                    height: height as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: wgpu::TextureFormat::Bgra8Unorm,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                view_formats: &[],
            };

            let texture = self.handler._device.create_texture(&texture_desc);

            // Upload the CEF buffer data to the texture
            self.handler._queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                buffer_slice,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(4 * width as u32),
                    rows_per_image: Some(height as u32),
                },
                texture_desc.size,
            );

            // Create sampler
            let sampler = self
                .handler
                ._device
                .create_sampler(&wgpu::SamplerDescriptor {
                    address_mode_u: wgpu::AddressMode::ClampToEdge,
                    address_mode_v: wgpu::AddressMode::ClampToEdge,
                    address_mode_w: wgpu::AddressMode::ClampToEdge,
                    mag_filter: wgpu::FilterMode::Linear,
                    min_filter: wgpu::FilterMode::Linear,
                    mipmap_filter: wgpu::MipmapFilterMode::Linear,
                    ..Default::default()
                });

            // Create bind group layout (matching the existing one)
            let texture_bind_group_layout =
                self.handler
                    ._device
                    .create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                        label: Some("CEF Texture Bind Group Layout Linux"),
                        entries: &[
                            wgpu::BindGroupLayoutEntry {
                                binding: 0,
                                visibility: wgpu::ShaderStages::FRAGMENT,
                                ty: wgpu::BindingType::Texture {
                                    multisampled: false,
                                    view_dimension: wgpu::TextureViewDimension::D2,
                                    sample_type: wgpu::TextureSampleType::Float {
                                        filterable: true,
                                    },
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

            // Create bind group
            let bind_group = self
                .handler
                ._device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("CEF Texture Bind Group Linux"),
                    layout: &texture_bind_group_layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: wgpu::BindingResource::TextureView(&texture.create_view(
                                &wgpu::TextureViewDescriptor {
                                    label: Some("CEF Texture View Linux"),
                                    ..Default::default()
                                },
                            )),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::Sampler(&sampler),
                        },
                    ],
                });

            // Update the global texture
            TEXTURE.with_borrow_mut(|texture| {
                texture.replace(bind_group);
            });
            (self.handler.redraw)();
        }
    }
}

impl RenderHandlerBuilder {
    pub fn build(handler: OsrRenderHandler) -> RenderHandler {
        Self::new(handler)
    }
}

thread_local! {
    pub static TEXTURE: RefCell<Option<wgpu::BindGroup>> = const { RefCell::new(None) };
}

#[derive(Clone)]
pub(crate) struct BrowserLifeSpan {
    pub closed: Arc<std::sync::atomic::AtomicBool>,
}

wrap_life_span_handler! {
    pub(crate) struct LifeSpanHandlerBuilder { life_span: BrowserLifeSpan }
    impl LifeSpanHandler {
        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            self.life_span.closed.store(true, std::sync::atomic::Ordering::Release);
            eprintln!("CEF_ON_BEFORE_CLOSE observed");
        }
    }
}

wrap_client! {
    pub(crate) struct ClientBuilder {
        render_handler: RenderHandler,
        life_span_handler: LifeSpanHandler,
    }

    impl Client {
        fn render_handler(&self) -> Option<cef::RenderHandler> {
            Some(self.render_handler.clone())
        }
        fn life_span_handler(&self) -> Option<cef::LifeSpanHandler> {
            Some(self.life_span_handler.clone())
        }
    }
}

impl ClientBuilder {
    pub(crate) fn build(
        render_handler: OsrRenderHandler,
        closed: Arc<std::sync::atomic::AtomicBool>,
    ) -> Client {
        Self::new(
            RenderHandlerBuilder::build(render_handler),
            LifeSpanHandlerBuilder::new(BrowserLifeSpan { closed }),
        )
    }
}

#[derive(Clone)]
pub struct OsrRequestContextHandler {}

wrap_request_context_handler! {
    pub(crate) struct RequestContextHandlerBuilder {
        handler: OsrRequestContextHandler,
    }

    impl RequestContextHandler {}
}

impl RequestContextHandlerBuilder {
    pub(crate) fn build(handler: OsrRequestContextHandler) -> RequestContextHandler {
        Self::new(handler)
    }
}
