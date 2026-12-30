// SPDX-License-Identifier: MPL-2.0
//! Resolve functions against the context Minecraft made current on this thread.
use super::{Context, Res};
use libloading::Library;
use std::ffi::{c_void, CStr};

#[cfg(target_os = "windows")]
type WglGetProcAddress = unsafe extern "system" fn(*const i8) -> *const c_void;

pub struct Driver {
    lib: Library,
    #[cfg(target_os = "windows")]
    wgl: WglGetProcAddress,
}

impl Driver {
    pub unsafe fn current() -> Res<(Context, Self)> {
        #[cfg(target_os = "windows")]
        let driver = {
            let lib: Library = libloading::os::windows::Library::load_with_flags(
                "opengl32.dll",
                libloading::os::windows::LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
            .map_err(|e| e.to_string())?
            .into();
            let wgl = *lib
                .get::<WglGetProcAddress>(b"wglGetProcAddress")
                .map_err(|e| e.to_string())?;
            Self { lib, wgl }
        };
        #[cfg(not(target_os = "windows"))]
        let driver = Self {
            lib: Library::new("libGL.so.1").map_err(|e| e.to_string())?,
        };
        let gl = Context::from_loader_function_cstr(|name| driver.lookup(name));
        Ok((gl, driver))
    }

    unsafe fn lookup(&self, name: &CStr) -> *const c_void {
        #[cfg(target_os = "windows")]
        {
            let ptr = (self.wgl)(name.as_ptr());
            // OpenGL 1.1 symbols are exported by opengl32 itself. Some ICDs
            // return a sentinel instead of NULL for unsupported entry points.
            if !matches!(ptr as isize, -1..=3) {
                return ptr;
            }
        }
        self.lib
            .get::<*const c_void>(name.to_bytes_with_nul())
            .map(|p| *p)
            .unwrap_or(std::ptr::null())
    }

    pub unsafe fn required(&self, name: &CStr) -> Res<*const c_void> {
        let ptr = self.lookup(name);
        if ptr.is_null() {
            return Err(format!("Missing OpenGL function {name:?}"));
        }
        Ok(ptr)
    }
}
