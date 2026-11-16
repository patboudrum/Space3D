//! The `RT` filters: the main one, and the two that clean its guides first.

use std::ffi::CStr;

use super::{Buffer, DenoiseError, DenoiseInput, Device, Filter, Handle, Oidn, Target};
use super::{FORMAT_FLOAT3, interleave};

impl Oidn {
    /// A new `RT` filter on `device`.
    fn rt_filter<'a>(&'a self, device: &Device) -> Result<Filter<'a>, DenoiseError> {
        // SAFETY: the device is alive; a null result is an error read from the device.
        let handle = unsafe { (self.new_filter)(device.0, c"RT".as_ptr()) };
        if handle.is_null() {
            self.error_of(device.0)?;
            return Err(DenoiseError::Oidn("cannot create the RT filter".into()));
        }
        Ok(Filter(handle, self))
    }

    /// Binds `buffer` (`w * h` float3 pixels) to the filter's image `name`.
    fn bind_image(&self, filter: Handle, name: &CStr, buffer: &Buffer, [w, h]: [u32; 2]) {
        // SAFETY: the filter and the buffer are alive and the buffer holds `w * h` float3 pixels.
        unsafe {
            (self.set_filter_image)(
                filter,
                name.as_ptr(),
                buffer.0,
                FORMAT_FLOAT3,
                w as usize,
                h as usize,
                0,
                0,
                0,
            );
        }
    }

    /// Commits and runs `filter`, reporting the device's error after each step.
    fn commit_and_run(&self, device: &Device, filter: &Filter) -> Result<(), DenoiseError> {
        // SAFETY: the filter is alive and its images are bound.
        unsafe { (self.commit_filter)(filter.0) };
        self.error_of(device.0)?;
        // SAFETY: as above, committed just now.
        unsafe { (self.execute_filter)(filter.0) };
        self.error_of(device.0)
    }

    /// Cleans a noisy guide in place: an `RT` filter given only that guide (`name` is `albedo`,
    /// then `normal`), as OIDN recommends before a run with `cleanAux`.
    fn prefilter_guide(
        &self,
        device: &Device,
        name: &CStr,
        guide: &Buffer,
        size: [u32; 2],
    ) -> Result<(), DenoiseError> {
        let filter = self.rt_filter(device)?;
        self.bind_image(filter.0, name, guide, size);
        self.bind_image(filter.0, c"output", guide, size);
        self.commit_and_run(device, &filter)
    }

    /// Runs the generic ray-tracing filter (`RT`) with albedo and normal, in HDR mode.
    ///
    /// With `prefilter`, the two guides are cleaned first and the main filter is told so
    /// (`cleanAux`), which keeps their noise (edges, fog, depth of field) out of the result.
    pub(super) fn run_on(
        &self,
        input: &DenoiseInput,
        target: Target,
        prefilter: bool,
    ) -> Result<Vec<[f32; 4]>, DenoiseError> {
        let color = interleave(input.color);
        let bytes = color.len() * size_of::<f32>();
        let mut output = vec![0.0f32; color.len()];
        let device = self.open(target)?;
        // Dropped before the device (declared after it); the filters below before the buffers.
        let color_buf = self.buffer(&device, bytes, Some(&color))?;
        let albedo = self.buffer(&device, bytes, Some(&interleave(&input.features.albedo)))?;
        let normal = self.buffer(&device, bytes, Some(&interleave(&input.features.normal)))?;
        let out = self.buffer(&device, bytes, None)?;
        if prefilter {
            self.prefilter_guide(&device, c"albedo", &albedo, input.size)?;
            self.prefilter_guide(&device, c"normal", &normal, input.size)?;
        }
        let filter = self.rt_filter(&device)?;
        for (name, buffer) in [
            (c"color", &color_buf),
            (c"albedo", &albedo),
            (c"normal", &normal),
            (c"output", &out),
        ] {
            self.bind_image(filter.0, name, buffer, input.size);
        }
        // SAFETY: the filter is alive; the names are NUL-terminated.
        unsafe {
            (self.set_bool)(filter.0, c"hdr".as_ptr(), true);
            (self.set_bool)(filter.0, c"cleanAux".as_ptr(), prefilter);
        }
        self.commit_and_run(&device, &filter)?;
        // SAFETY: `out` holds `bytes` bytes and so does `output`.
        unsafe { (self.read_buffer)(out.0, 0, bytes, output.as_mut_ptr().cast()) };
        self.error_of(device.0)?;
        Ok(output
            .as_chunks::<3>()
            .0
            .iter()
            .map(|p| [p[0], p[1], p[2], 1.0])
            .collect())
    }
}
