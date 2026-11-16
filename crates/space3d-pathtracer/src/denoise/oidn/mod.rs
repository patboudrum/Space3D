//! Intel Open Image Denoise through its C API, loaded at run time.
//!
//! The library is optional (Apache-2.0, shipped next to the application or installed by the
//! system), so nothing here is linked at build time: the few functions needed are looked up by
//! name when [`Oidn::load`] runs, and a missing library is an ordinary error the caller handles.
//!
//! Images travel through OIDN buffers, which every device type understands (host memory on the
//! CPU, device memory on a GPU), so the CPU and the GPU share one code path.

use std::ffi::{CStr, c_char, c_int, c_void};

use libloading::Library;

use super::{DenoiseError, DenoiseInput, DeviceInfo, DevicePolicy};

type Handle = *mut c_void;

/// `OIDN_DEVICE_TYPE_CPU`; every other type (SYCL, CUDA, HIP, Metal) is a GPU.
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
    set_filter_image: unsafe extern "C" fn(
        Handle,
        *const c_char,
        Handle,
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
    new_buffer: unsafe extern "C" fn(Handle, usize) -> Handle,
    release_buffer: unsafe extern "C" fn(Handle),
    write_buffer: unsafe extern "C" fn(Handle, usize, usize, *const c_void),
    read_buffer: unsafe extern "C" fn(Handle, usize, usize, *mut c_void),
    // Physical devices appeared in OIDN 2.2: an older library only offers the CPU.
    physical_count: Option<unsafe extern "C" fn() -> c_int>,
    physical_int: Option<unsafe extern "C" fn(c_int, *const c_char) -> c_int>,
    physical_string: Option<unsafe extern "C" fn(c_int, *const c_char) -> *const c_char>,
    new_device_by_id: Option<unsafe extern "C" fn(c_int) -> Handle>,
    /// Keeps the entry points above valid; declared last so it drops last.
    _lib: Library,
}

/// Which device to open.
#[derive(Debug, Clone, Copy)]
enum Target {
    Cpu,
    /// A physical device, by its OIDN index.
    Physical(c_int),
}

/// A device released on drop.
struct Device<'a>(Handle, &'a Oidn);

impl Drop for Device<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle came from a `new_device*` call and is released once.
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

/// A buffer of the device, released on drop (before the device: declare it after).
struct Buffer<'a>(Handle, &'a Oidn);

impl Drop for Buffer<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle came from `new_buffer` and is released once.
        unsafe { (self.1.release_buffer)(self.0) }
    }
}

fn unavailable(e: impl std::fmt::Display) -> DenoiseError {
    DenoiseError::OidnUnavailable(e.to_string())
}

/// `w * h` float3 pixels from RGBA or RGB rows.
fn interleave<const N: usize>(pixels: &[[f32; N]]) -> Vec<f32> {
    pixels.iter().flat_map(|p| [p[0], p[1], p[2]]).collect()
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
        macro_rules! optional {
            ($name:literal) => {
                // SAFETY: as above; the entry point is simply absent from older libraries.
                unsafe { lib.get($name) }.ok().map(|s| *s)
            };
        }
        Ok(Self {
            new_device: sym!(b"oidnNewDevice\0"),
            commit_device: sym!(b"oidnCommitDevice\0"),
            release_device: sym!(b"oidnReleaseDevice\0"),
            device_error: sym!(b"oidnGetDeviceError\0"),
            new_filter: sym!(b"oidnNewFilter\0"),
            release_filter: sym!(b"oidnReleaseFilter\0"),
            set_filter_image: sym!(b"oidnSetFilterImage\0"),
            set_bool: sym!(b"oidnSetFilterBool\0"),
            commit_filter: sym!(b"oidnCommitFilter\0"),
            execute_filter: sym!(b"oidnExecuteFilter\0"),
            new_buffer: sym!(b"oidnNewBuffer\0"),
            release_buffer: sym!(b"oidnReleaseBuffer\0"),
            write_buffer: sym!(b"oidnWriteBuffer\0"),
            read_buffer: sym!(b"oidnReadBuffer\0"),
            physical_count: optional!(b"oidnGetNumPhysicalDevices\0"),
            physical_int: optional!(b"oidnGetPhysicalDeviceInt\0"),
            physical_string: optional!(b"oidnGetPhysicalDeviceString\0"),
            new_device_by_id: optional!(b"oidnNewDeviceByID\0"),
            _lib: lib,
        })
    }

    /// The pending error of `device` (null: the library's global error), if any.
    fn error_of(&self, device: Handle) -> Result<(), DenoiseError> {
        let mut message: *const c_char = std::ptr::null();
        // SAFETY: the device is alive or null; the message (if any) is valid until the next call.
        let code = unsafe { (self.device_error)(device, &mut message) };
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

    /// The devices OIDN knows (the CPU, then the GPUs it can drive), as `(target, info)`.
    fn physical_devices(&self) -> Vec<(Target, DeviceInfo)> {
        let (Some(count), Some(int), Some(string)) =
            (self.physical_count, self.physical_int, self.physical_string)
        else {
            return Vec::new();
        };
        // SAFETY: the three functions follow `oidn.h`; names are NUL-terminated and the string
        // OIDN returns is copied before the next call.
        let n = unsafe { count() };
        (0..n.max(0))
            .map(|id| {
                let kind = unsafe { int(id, c"type".as_ptr()) };
                let name = unsafe { string(id, c"name".as_ptr()) };
                let name = if name.is_null() {
                    format!("device {id}")
                } else {
                    // OIDN pads some names (the processor's) with blanks.
                    unsafe { CStr::from_ptr(name) }
                        .to_string_lossy()
                        .trim()
                        .to_owned()
                };
                let gpu = kind != DEVICE_TYPE_CPU;
                (Target::Physical(id), DeviceInfo { name, gpu })
            })
            .collect()
    }

    /// The devices OIDN can use on this machine.
    pub(crate) fn devices(&self) -> Vec<DeviceInfo> {
        self.physical_devices().into_iter().map(|d| d.1).collect()
    }

    /// The devices to try for `policy`, best first.
    fn plan(
        &self,
        policy: DevicePolicy,
    ) -> Result<Vec<(Target, Option<DeviceInfo>)>, DenoiseError> {
        let gpus = || {
            self.physical_devices()
                .into_iter()
                .filter(|(_, info)| info.gpu)
                .map(|(t, info)| (t, Some(info)))
        };
        let cpu_info = self
            .physical_devices()
            .into_iter()
            .find(|(_, info)| !info.gpu)
            .map(|(_, info)| info);
        let cpu = (Target::Cpu, cpu_info);
        match policy {
            DevicePolicy::Cpu => Ok(vec![cpu]),
            DevicePolicy::Gpu => {
                let plan: Vec<_> = gpus().collect();
                if plan.is_empty() {
                    Err(unavailable("this OIDN library offers no GPU device"))
                } else {
                    Ok(plan)
                }
            }
            DevicePolicy::Auto => Ok(gpus().chain([cpu]).collect()),
        }
    }

    /// Opens and commits `target`.
    fn open(&self, target: Target) -> Result<Device<'_>, DenoiseError> {
        // SAFETY: both constructors return a new device (or null, then the global error says why).
        let handle = unsafe {
            match (target, self.new_device_by_id) {
                (Target::Physical(id), Some(by_id)) => by_id(id),
                (Target::Physical(_), None) => return Err(unavailable("no physical devices")),
                (Target::Cpu, _) => (self.new_device)(DEVICE_TYPE_CPU),
            }
        };
        if handle.is_null() {
            self.error_of(std::ptr::null_mut())?;
            return Err(DenoiseError::Oidn("cannot create a device".into()));
        }
        let device = Device(handle, self);
        // SAFETY: the device is alive; errors are read right after.
        unsafe { (self.commit_device)(device.0) };
        self.error_of(device.0)?;
        Ok(device)
    }

    /// A buffer of `bytes` bytes on `device`, filled with `data` when given.
    fn buffer<'a>(
        &'a self,
        device: &Device,
        bytes: usize,
        data: Option<&[f32]>,
    ) -> Result<Buffer<'a>, DenoiseError> {
        // SAFETY: the device is alive; a null result is an error read from the device.
        let handle = unsafe { (self.new_buffer)(device.0, bytes) };
        if handle.is_null() {
            self.error_of(device.0)?;
            return Err(DenoiseError::Oidn("cannot allocate a buffer".into()));
        }
        let buffer = Buffer(handle, self);
        if let Some(data) = data {
            debug_assert_eq!(data.len() * 4, bytes);
            // SAFETY: the buffer holds `bytes` bytes, as many as `data`.
            unsafe { (self.write_buffer)(buffer.0, 0, bytes, data.as_ptr().cast()) };
        }
        Ok(buffer)
    }

    /// Denoises `input` on the first device of `policy`'s plan that works; says which one did.
    ///
    /// A device that fails (a GPU runtime missing, out of memory) is logged and the next one is
    /// tried, so `Auto` ends on the CPU; the error returned is the last one.
    pub(crate) fn run(
        &self,
        input: &DenoiseInput,
        policy: DevicePolicy,
    ) -> Result<(Vec<[f32; 4]>, DeviceInfo), DenoiseError> {
        self.run_plan(input, self.plan(policy)?)
    }

    /// [`Self::run`] on an explicit list of devices.
    fn run_plan(
        &self,
        input: &DenoiseInput,
        plan: Vec<(Target, Option<DeviceInfo>)>,
    ) -> Result<(Vec<[f32; 4]>, DeviceInfo), DenoiseError> {
        let mut last = unavailable("no device to try");
        for (target, info) in plan {
            match self.run_on(input, target) {
                Ok(pixels) => {
                    let info = info.unwrap_or_else(|| DeviceInfo {
                        name: "CPU".into(),
                        gpu: false,
                    });
                    return Ok((pixels, info));
                }
                Err(e) => {
                    tracing::warn!("OIDN on {target:?}: {e}");
                    last = e;
                }
            }
        }
        Err(last)
    }

    /// Runs the generic ray-tracing filter (`RT`) with albedo and normal, in HDR mode.
    fn run_on(&self, input: &DenoiseInput, target: Target) -> Result<Vec<[f32; 4]>, DenoiseError> {
        let [w, h] = input.size;
        let color = interleave(input.color);
        let albedo = interleave(&input.features.albedo);
        let normal = interleave(&input.features.normal);
        let bytes = color.len() * size_of::<f32>();
        let mut output = vec![0.0f32; color.len()];
        let device = self.open(target)?;
        let buffers = [
            self.buffer(&device, bytes, Some(&color))?,
            self.buffer(&device, bytes, Some(&albedo))?,
            self.buffer(&device, bytes, Some(&normal))?,
            self.buffer(&device, bytes, None)?,
        ];
        // SAFETY: every call below follows the C API's contract: handles are alive, names are
        // NUL-terminated, the four buffers hold `w * h` float3 pixels and outlive the filter
        // (declared after the device, dropped before it), and `output` has room for `bytes`.
        unsafe {
            let filter = Filter((self.new_filter)(device.0, c"RT".as_ptr()), self);
            if filter.0.is_null() {
                self.error_of(device.0)?;
                return Err(DenoiseError::Oidn("cannot create the RT filter".into()));
            }
            let names = [c"color", c"albedo", c"normal", c"output"];
            for (name, buffer) in names.iter().zip(&buffers) {
                let (w, h) = (w as usize, h as usize);
                (self.set_filter_image)(
                    filter.0,
                    name.as_ptr(),
                    buffer.0,
                    FORMAT_FLOAT3,
                    w,
                    h,
                    0,
                    0,
                    0,
                );
            }
            (self.set_bool)(filter.0, c"hdr".as_ptr(), true);
            (self.commit_filter)(filter.0);
            self.error_of(device.0)?;
            (self.execute_filter)(filter.0);
            self.error_of(device.0)?;
            (self.read_buffer)(buffers[3].0, 0, bytes, output.as_mut_ptr().cast());
            self.error_of(device.0)?;
        }
        Ok(output
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2], 1.0])
            .collect())
    }
}

#[cfg(test)]
mod tests;
