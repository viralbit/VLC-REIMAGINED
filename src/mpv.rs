//! Dynamic binding to libmpv (the DLL is unpacked from inside the exe by runtime.rs).

use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr;
use std::sync::Arc;

pub type Handle = *mut c_void;

pub struct Mpv {
    handle: Handle,
    lib: Arc<Library>,
    f_set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    f_set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    f_get_property_string: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    f_free: unsafe extern "C" fn(*mut c_void),
    f_command: unsafe extern "C" fn(Handle, *const *const c_char) -> c_int,
    f_terminate_destroy: unsafe extern "C" fn(Handle),
}

/// # Safety
/// `T` must be the exact function pointer type of the exported symbol.
pub unsafe fn load<T: Copy>(lib: &Library, name: &str) -> Result<T, String> {
    let sym: Symbol<T> = lib
        .get(format!("{name}\0").as_bytes())
        .map_err(|e| format!("the video engine is missing {name}: {e}"))?;
    Ok(*sym)
}

impl Mpv {
    pub fn new() -> Result<Self, String> {
        unsafe {
            let path = crate::runtime::libmpv_path()
                .map_err(|e| format!("Could not unpack the video engine: {e}"))?;
            let lib = Arc::new(
                Library::new(&path).map_err(|e| format!("Could not load the video engine: {e}"))?,
            );

            let create: unsafe extern "C" fn() -> Handle = load(&lib, "mpv_create")?;
            let initialize: unsafe extern "C" fn(Handle) -> c_int = load(&lib, "mpv_initialize")?;

            let handle = create();
            if handle.is_null() {
                return Err("mpv_create failed".into());
            }

            let me = Mpv {
                handle,
                f_set_option_string: load(&lib, "mpv_set_option_string")?,
                f_set_property_string: load(&lib, "mpv_set_property_string")?,
                f_get_property_string: load(&lib, "mpv_get_property_string")?,
                f_free: load(&lib, "mpv_free")?,
                f_command: load(&lib, "mpv_command")?,
                f_terminate_destroy: load(&lib, "mpv_terminate_destroy")?,
                lib,
            };

            let mut options: Vec<(&str, String)> = vec![
                // Render into our own OpenGL surface (no separate window).
                ("vo", "libmpv".into()),
                ("hwdec", "auto-safe".into()),
                ("keep-open", "yes".into()),
                ("idle", "yes".into()),
                ("input-default-bindings", "no".into()),
                ("input-vo-keyboard", "no".into()),
                ("input-cursor", "no".into()),
                ("osc", "no".into()),
                ("osd-level", "1".into()),
                ("sub-auto", "fuzzy".into()),
                // Volume can go well past 100% (VLC stops at 125%).
                ("volume-max", "300".into()),
                // Re-normalise after surround -> stereo downmix, a common cause of quiet audio.
                ("audio-normalize-downmix", "yes".into()),
                ("terminal", "no".into()),
            ];
            if let Ok(profile) = std::env::var("USERPROFILE") {
                options.push(("screenshot-directory", format!("{profile}\\Pictures")));
            }
            for (k, v) in options {
                me.opt(k, &v);
            }

            if initialize(me.handle) < 0 {
                return Err("mpv_initialize failed".into());
            }
            Ok(me)
        }
    }

    pub fn handle(&self) -> Handle {
        self.handle
    }

    pub fn lib(&self) -> Arc<Library> {
        self.lib.clone()
    }

    fn opt(&self, name: &str, value: &str) {
        if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
            unsafe {
                (self.f_set_option_string)(self.handle, n.as_ptr(), v.as_ptr());
            }
        }
    }

    pub fn set(&self, name: &str, value: &str) {
        if let (Ok(n), Ok(v)) = (CString::new(name), CString::new(value)) {
            unsafe {
                (self.f_set_property_string)(self.handle, n.as_ptr(), v.as_ptr());
            }
        }
    }

    pub fn get(&self, name: &str) -> Option<String> {
        let n = CString::new(name).ok()?;
        unsafe {
            let p = (self.f_get_property_string)(self.handle, n.as_ptr());
            if p.is_null() {
                return None;
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.f_free)(p as *mut c_void);
            Some(s)
        }
    }

    pub fn get_f64(&self, name: &str) -> Option<f64> {
        self.get(name)?.trim().parse().ok()
    }

    pub fn get_bool(&self, name: &str) -> bool {
        self.get(name).as_deref() == Some("yes")
    }

    pub fn command(&self, args: &[&str]) {
        let cstrings: Vec<CString> = args
            .iter()
            .map(|s| CString::new(*s).unwrap_or_default())
            .collect();
        let mut ptrs: Vec<*const c_char> = cstrings.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(ptr::null());
        unsafe {
            (self.f_command)(self.handle, ptrs.as_ptr());
        }
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        // The render context (video.rs) must already have been shut down.
        unsafe {
            (self.f_terminate_destroy)(self.handle);
        }
    }
}
