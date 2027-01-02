//! Video output through the libmpv *render API*: mpv draws into an OpenGL texture that is
//! blitted into the app's own window. Because the video is part of the window (not a
//! separate native window) fullscreen, menus, tooltips, clicks and drag & drop all work.

use crate::mpv::{load, Handle, Mpv};
use eframe::{egui, egui_glow, glow};
use glow::HasContext;
use libloading::Library;
use std::ffi::{c_char, c_int, c_void, CString};
use std::num::NonZeroU32;
use std::ptr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}
#[repr(C)]
struct GlInit {
    get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void,
    get_proc_address_ctx: *mut c_void,
}
#[repr(C)]
struct GlFbo {
    fbo: c_int,
    w: c_int,
    h: c_int,
    internal_format: c_int,
}

const PARAM_API_TYPE: c_int = 1;
const PARAM_OPENGL_INIT: c_int = 2;
const PARAM_OPENGL_FBO: c_int = 3;
const PARAM_FLIP_Y: c_int = 4;

struct Shared {
    ctx: egui::Context,
}

/// Called by mpv (from any thread) when a new video frame is ready.
unsafe extern "C" fn on_update(data: *mut c_void) {
    let s = &*(data as *const Shared);
    s.ctx.request_repaint();
}

#[cfg(windows)]
mod gl_loader {
    use std::ffi::{c_char, c_void};
    #[link(name = "opengl32")]
    extern "system" {
        fn wglGetProcAddress(name: *const c_char) -> *mut c_void;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleA(name: *const c_char) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    pub unsafe extern "C" fn get_proc(_: *mut c_void, name: *const c_char) -> *mut c_void {
        let p = wglGetProcAddress(name);
        let v = p as usize;
        if v > 3 && v != usize::MAX {
            return p;
        }
        let m = GetModuleHandleA(b"opengl32.dll\0".as_ptr() as *const c_char);
        GetProcAddress(m, name)
    }
}
#[cfg(not(windows))]
mod gl_loader {
    use std::ffi::{c_char, c_void};
    pub unsafe extern "C" fn get_proc(_: *mut c_void, _name: *const c_char) -> *mut c_void {
        std::ptr::null_mut()
    }
}

struct FboState {
    tex: glow::NativeTexture,
    fbo: glow::NativeFramebuffer,
    w: i32,
    h: i32,
}

pub struct Video {
    ctx: Mutex<*mut c_void>,
    shared: *mut Shared,
    f_render: unsafe extern "C" fn(*mut c_void, *mut RenderParam) -> c_int,
    f_update: unsafe extern "C" fn(*mut c_void) -> u64,
    f_free: unsafe extern "C" fn(*mut c_void),
    f_set_cb: unsafe extern "C" fn(
        *mut c_void,
        Option<unsafe extern "C" fn(*mut c_void)>,
        *mut c_void,
    ),
    _lib: Arc<Library>,
    fbo: Mutex<Option<FboState>>,
    pub flip: AtomicBool,
    dead: AtomicBool,
}

// Only touched from the UI thread (paint callbacks run there); the raw pointers are just handles.
unsafe impl Send for Video {}
unsafe impl Sync for Video {}

fn nz_fbo(v: i32) -> Option<glow::NativeFramebuffer> {
    NonZeroU32::new(v as u32).map(glow::NativeFramebuffer)
}

impl Video {
    /// Must be called with the OpenGL context current (inside the eframe creation closure).
    pub fn new(mpv: &Mpv, egui_ctx: egui::Context) -> Result<Arc<Video>, String> {
        unsafe {
            let lib = mpv.lib();
            type Create =
                unsafe extern "C" fn(*mut *mut c_void, Handle, *mut RenderParam) -> c_int;
            let create: Create = load(&lib, "mpv_render_context_create")?;
            let f_render = load(&lib, "mpv_render_context_render")?;
            let f_update = load(&lib, "mpv_render_context_update")?;
            let f_free = load(&lib, "mpv_render_context_free")?;
            let f_set_cb = load(&lib, "mpv_render_context_set_update_callback")?;

            let api = CString::new("opengl").unwrap();
            let mut init = GlInit {
                get_proc_address: gl_loader::get_proc,
                get_proc_address_ctx: ptr::null_mut(),
            };
            let mut params = [
                RenderParam {
                    kind: PARAM_API_TYPE,
                    data: api.as_ptr() as *mut c_void,
                },
                RenderParam {
                    kind: PARAM_OPENGL_INIT,
                    data: &mut init as *mut GlInit as *mut c_void,
                },
                RenderParam {
                    kind: 0,
                    data: ptr::null_mut(),
                },
            ];
            let mut rctx: *mut c_void = ptr::null_mut();
            let r = create(&mut rctx, mpv.handle(), params.as_mut_ptr());
            if r < 0 || rctx.is_null() {
                return Err(format!("could not start the video renderer (error {r})"));
            }

            let shared = Box::into_raw(Box::new(Shared { ctx: egui_ctx }));
            let f_set_cb: unsafe extern "C" fn(
                *mut c_void,
                Option<unsafe extern "C" fn(*mut c_void)>,
                *mut c_void,
            ) = f_set_cb;
            f_set_cb(rctx, Some(on_update), shared as *mut c_void);

            Ok(Arc::new(Video {
                ctx: Mutex::new(rctx),
                shared,
                f_render,
                f_update,
                f_free,
                f_set_cb,
                _lib: lib,
                fbo: Mutex::new(None),
                flip: AtomicBool::new(false),
                dead: AtomicBool::new(false),
            }))
        }
    }

    /// Draw one frame into the current egui paint callback area.
    fn paint(&self, info: &egui::PaintCallbackInfo, painter: &egui_glow::Painter) {
        if self.dead.load(Ordering::Relaxed) {
            return;
        }
        let vp = info.viewport_in_pixels();
        let (w, h) = (vp.width_px, vp.height_px);
        if w <= 0 || h <= 0 {
            return;
        }
        let rctx = *self.ctx.lock().unwrap();
        if rctx.is_null() {
            return;
        }
        let gl = painter.gl();
        let mut guard = self.fbo.lock().unwrap();
        unsafe {
            if guard.as_ref().map(|s| (s.w, s.h)) != Some((w, h)) {
                if let Some(old) = guard.take() {
                    gl.delete_framebuffer(old.fbo);
                    gl.delete_texture(old.tex);
                }
                let tex = gl.create_texture().expect("create texture");
                gl.bind_texture(glow::TEXTURE_2D, Some(tex));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w,
                    h,
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    None,
                );
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                let fbo = gl.create_framebuffer().expect("create framebuffer");
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(tex),
                    0,
                );
                gl.bind_texture(glow::TEXTURE_2D, None);
                *guard = Some(FboState { tex, fbo, w, h });
            }
            let s = guard.as_ref().unwrap();

            let prev_draw = gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
            let prev_read = gl.get_parameter_i32(glow::READ_FRAMEBUFFER_BINDING);

            // 1) let mpv render the current frame into our texture
            let mut target = GlFbo {
                fbo: s.fbo.0.get() as c_int,
                w,
                h,
                internal_format: 0,
            };
            let mut flip_y: c_int = 1;
            let mut params = [
                RenderParam {
                    kind: PARAM_OPENGL_FBO,
                    data: &mut target as *mut GlFbo as *mut c_void,
                },
                RenderParam {
                    kind: PARAM_FLIP_Y,
                    data: &mut flip_y as *mut c_int as *mut c_void,
                },
                RenderParam {
                    kind: 0,
                    data: ptr::null_mut(),
                },
            ];
            (self.f_update)(rctx);
            (self.f_render)(rctx, params.as_mut_ptr());

            // 2) copy it into the window at the video rectangle
            let srgb = gl.is_enabled(glow::FRAMEBUFFER_SRGB);
            if srgb {
                gl.disable(glow::FRAMEBUFFER_SRGB);
            }
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(s.fbo));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, nz_fbo(prev_draw));
            let (y0, y1) = if self.flip.load(Ordering::Relaxed) {
                (vp.from_bottom_px + h, vp.from_bottom_px)
            } else {
                (vp.from_bottom_px, vp.from_bottom_px + h)
            };
            gl.blit_framebuffer(
                0,
                0,
                w,
                h,
                vp.left_px,
                y0,
                vp.left_px + w,
                y1,
                glow::COLOR_BUFFER_BIT,
                glow::NEAREST,
            );
            gl.bind_framebuffer(glow::READ_FRAMEBUFFER, nz_fbo(prev_read));
            gl.bind_framebuffer(glow::DRAW_FRAMEBUFFER, nz_fbo(prev_draw));
            if srgb {
                gl.enable(glow::FRAMEBUFFER_SRGB);
            }
        }
    }

    /// Frees the mpv render context. Must run with the GL context current (eframe's on_exit)
    /// and BEFORE the mpv core is destroyed.
    pub fn shutdown(&self, gl: Option<&glow::Context>) {
        if self.dead.swap(true, Ordering::SeqCst) {
            return;
        }
        if let (Some(gl), Some(old)) = (gl, self.fbo.lock().unwrap().take()) {
            unsafe {
                gl.delete_framebuffer(old.fbo);
                gl.delete_texture(old.tex);
            }
        }
        let mut c = self.ctx.lock().unwrap();
        if !c.is_null() {
            unsafe {
                (self.f_set_cb)(*c, None, ptr::null_mut());
                (self.f_free)(*c);
                drop(Box::from_raw(self.shared));
            }
            *c = ptr::null_mut();
        }
    }
}

/// Adds the video as a paint callback covering `rect`.
pub fn paint(painter: &egui::Painter, rect: egui::Rect, video: Arc<Video>) {
    let cb = egui_glow::CallbackFn::new(move |info, p| video.paint(&info, p));
    painter.add(egui::PaintCallback {
        rect,
        callback: Arc::new(cb),
    });
}
