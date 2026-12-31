//! Minimal dynamic binding to libmpv (libmpv-2.dll). No import library needed:
//! the DLL is loaded at runtime from next to the .exe.

use libloading::{Library, Symbol};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::ptr;

type Handle = *mut c_void;

pub struct Mpv {
    handle: Handle,
    f_set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    f_set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    f_get_property_string: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    f_free: unsafe extern "C" fn(*mut c_void),
    f_command: unsafe extern "C" fn(Handle, *const *const c_char) -> c_int,
    f_terminate_destroy: unsafe extern "C" fn(Handle),
    // Must stay alive as long as the function pointers above are used.
    // Declared last so it is dropped after Mpv::drop has run.
    _lib: Library,
}

unsafe fn load<T: Copy>(lib: &Library, name: &str) -> Result<T, String> {
    let sym: Symbol<T> = lib
        .get(format!("{name}\0").as_bytes())
        .map_err(|e| format!("libmpv is missing function {name}: {e}"))?;
    Ok(*sym)
}

impl Mpv {
    /// `wid` = native window handle to render into (embedded mode),
    /// or None to let mpv open its own window.
    pub fn new(wid: Option<isize>) -> Result<Self, String> {
        unsafe {
<<<<<<< HEAD
            let lib = ["libmpv-2.dll", "mpv-2.dll", "mpv-1.dll", "libmpv.dll"]
                .iter()
                .find_map(|n| Library::new(n).ok())
                .ok_or_else(|| {
                    "Could not load libmpv-2.dll. Keep it in the same folder as BitPlay.exe."
                        .to_string()
                })?;
=======
            let path = crate::runtime::libmpv_path()
                .map_err(|e| format!("Could not unpack the video engine: {e}"))?;
            let lib = Library::new(&path)
                .map_err(|e| format!("Could not load the video engine: {e}"))?;
>>>>>>> f897aa0 (Initial commit)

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
                _lib: lib,
            };

            if let Some(w) = wid {
                me.opt("wid", &w.to_string());
            }

            let mut options: Vec<(&str, String)> = vec![
                ("hwdec", "auto-safe".into()),
                ("keep-open", "yes".into()),
                ("idle", "yes".into()),
                ("input-default-bindings", "no".into()),
                ("input-vo-keyboard", "no".into()),
                ("input-cursor", "no".into()),
                ("osc", "no".into()),
                ("osd-level", "1".into()),
                ("sub-auto", "fuzzy".into()),
                ("volume-max", "130".into()),
                ("terminal", "no".into()),
            ];
            if let Ok(profile) = std::env::var("USERPROFILE") {
                options.push(("screenshot-directory", format!("{profile}\\Pictures")));
            }
            if wid.is_none() {
                // Detached window gets its own mouse/keyboard handling.
                options.retain(|(k, _)| !k.starts_with("input-"));
                options.push(("input-default-bindings", "yes".into()));
                options.push(("input-vo-keyboard", "yes".into()));
                options.push(("force-window", "yes".into()));
                options.push(("title", "BitPlay video".into()));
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
        unsafe {
            (self.f_terminate_destroy)(self.handle);
        }
    }
}
