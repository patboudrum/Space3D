//! Intel Open Image Denoise through its C API, loaded at run time.
//!
//! The library is optional (Apache-2.0, shipped next to the application or installed by the
//! system), so nothing here is linked at build time: the few functions needed are looked up by
//! name when [`Oidn::load`] runs, and a missing library is an ordinary error the caller handles.

use std::ffi::{CStr, c_char, c_int, c_void};

use libloading::Library;

use super::{DenoiseError, DenoiseInput};

type Handle = *mut c_void;

const DEVICE_TYPE_CPU: c_int = 1;
const FORMAT_FLOAT3: c_int = 3;
const ERROR_NONE: c_int = 0;

/// Where to look for the library, first match wins (the environment variable overrides all).
const NAMES: [&str; 4] = [
    "libOpenImageDenoise.so.2",
    "libOpenImageDenoise.so",
    "OpenImageDenoise.dll",
    "libOpenImageDenoise.dylib",
];

/// The loaded library and the entry points used.
pub(crate) struct Oidn {
    new_device: unsafe extern "C" fn(c_int) -> Handle,
    commit_device: unsafe extern "C" fn(Handle),
    release_device: unsafe extern "C" fn(Handle),
    device_error: unsafe extern "C" fn(Handle, *mut *const c_char) -> c_int,
    new_filter: unsafe extern "C" fn(Handle, *const c_char) -> Handle,
    release_filter: unsafe extern "C" fn(Handle),
    set_image: unsafe extern "C" fn(
        Handle,
        *const c_char,
        *mut c_void,
        c_int,
        usize,
        usize,
        usize,
        usize,
        usize,
    ),
    set_bool: unsafe extern "C" fn(Handle, *const c_char, bool),
    commit_filter: unsafe extern "C" fn(Handle),
    execute_filter: unsafe extern "C" fn(Handle),
    /// Keeps the entry points above valid; declared last so it drops last.
    _lib: Library,
}

/// A device released on drop.
struct Device<'a>(Handle, &'a Oidn);

impl Drop for Device<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle came from `new_device` and is released once.
        unsafe { (self.1.release_device)(self.0) }
    }
}

/// A filter released on drop.
struct Filter<'a>(Handle, &'a Oidn);

impl Drop for Filter<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle came from `new_filter` and is released once.
        unsafe { (self.1.release_filter)(self.0) }
    }
}

fn unavailable(e: impl std::fmt::Display) -> DenoiseError {
    DenoiseError::OidnUnavailable(e.to_string())
}

impl Oidn {
    /// Loads the library and looks the functions up.
    pub(crate) fn load() -> Result<Self, DenoiseError> {
        let mut candidates: Vec<String> = std::env::var("SPACE3D_OIDN_LIB").into_iter().collect();
        candidates.extend(NAMES.iter().map(|n| n.to_string()));
        let mut last = String::from("no candidate");
        for name in &candidates {
            // SAFETY: loading a shared library runs its initialisers; OIDN's are benign.
            match unsafe { Library::new(name) } {
                Ok(lib) => return Self::bind(lib),
                Err(e) => last = e.to_string(),
            }
        }
        Err(unavailable(last))
    }

    fn bind(lib: Library) -> Result<Self, DenoiseError> {
        macro_rules! sym {
            ($name:literal) => {
                // SAFETY: the signature is the one declared in `OpenImageDenoise/oidn.h`.
                *unsafe { lib.get($name) }.map_err(unavailable)?
            };
        }
        Ok(Self {
            new_device: sym!(b"oidnNewDevice\0"),
            commit_device: sym!(b"oidnCommitDevice\0"),
            release_device: sym!(b"oidnReleaseDevice\0"),
            device_error: sym!(b"oidnGetDeviceError\0"),
            new_filter: sym!(b"oidnNewFilter\0"),
            release_filter: sym!(b"oidnReleaseFilter\0"),
            set_image: sym!(b"oidnSetSharedFilterImage\0"),
            set_bool: sym!(b"oidnSetFilterBool\0"),
            commit_filter: sym!(b"oidnCommitFilter\0"),
            execute_filter: sym!(b"oidnExecuteFilter\0"),
            _lib: lib,
        })
    }

    /// The pending error of `device`, if any.
    fn check(&self, device: &Device) -> Result<(), DenoiseError> {
        let mut message: *const c_char = std::ptr::null();
        // SAFETY: the device is alive; the message (if any) is valid until the next call.
        let code = unsafe { (self.device_error)(device.0, &mut message) };
        if code == ERROR_NONE {
            return Ok(());
        }
        let text = if message.is_null() {
            format!("error {code}")
        } else {
            // SAFETY: OIDN returns a NUL-terminated string.
            unsafe { CStr::from_ptr(message) }
                .to_string_lossy()
                .into_owned()
        };
        Err(DenoiseError::Oidn(text))
    }

    /// Runs the generic ray-tracing filter (`RT`) with albedo and normal, in HDR mode, on a
    /// CPU device (host memory is shared with it directly).
    pub(crate) fn run(&self, input: &DenoiseInput) -> Result<Vec<[f32; 4]>, DenoiseError> {
        let [w, h] = input.size;
        let rgb = |v: &mut Vec<f32>, p: [f32; 3]| v.extend(p);
        let mut color = Vec::with_capacity(input.color.len() * 3);
        let mut albedo = Vec::with_capacity(color.capacity());
        let mut normal = Vec::with_capacity(color.capacity());
        for ((c, a), n) in input
            .color
            .iter()
            .zip(&input.features.albedo)
            .zip(&input.features.normal)
        {
            rgb(&mut color, [c[0], c[1], c[2]]);
            rgb(&mut albedo, *a);
            rgb(&mut normal, *n);
        }
        let mut output = vec![0.0f32; color.len()];
        // SAFETY: every call below follows the C API's contract: handles are alive, names are
        // NUL-terminated, and the four buffers hold `w * h` float3 pixels and outlive the
        // filter (dropped, with the device, before they are).
        unsafe {
            let device = Device((self.new_device)(DEVICE_TYPE_CPU), self);
            if device.0.is_null() {
                return Err(DenoiseError::Oidn("cannot create a device".into()));
            }
            (self.commit_device)(device.0);
            self.check(&device)?;
            let filter = Filter((self.new_filter)(device.0, c"RT".as_ptr()), self);
            if filter.0.is_null() {
                self.check(&device)?;
                return Err(DenoiseError::Oidn("cannot create the RT filter".into()));
            }
            let set = |name: &CStr, data: &mut Vec<f32>| {
                (self.set_image)(
                    filter.0,
                    name.as_ptr(),
                    data.as_mut_ptr().cast(),
                    FORMAT_FLOAT3,
                    w as usize,
                    h as usize,
                    0,
                    0,
                    0,
                );
            };
            set(c"color", &mut color);
            set(c"albedo", &mut albedo);
            set(c"normal", &mut normal);
            set(c"output", &mut output);
            (self.set_bool)(filter.0, c"hdr".as_ptr(), true);
            (self.commit_filter)(filter.0);
            self.check(&device)?;
            (self.execute_filter)(filter.0);
            self.check(&device)?;
        }
        Ok(output
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2], 1.0])
            .collect())
    }
}
