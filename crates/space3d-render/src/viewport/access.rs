//! Small reads and switches of the renderer: statistics, meshes, target size, grid, level of detail.

use super::*;

impl ViewportRenderer {
    /// What the last [`Self::render_instanced`] cost and drew, and the GPU memory held.
    pub fn frame_stats(&self) -> &FrameStats {
        &self.stats
    }

    /// `true` if a mesh was uploaded under `key`.
    pub fn has_mesh(&self, key: MeshKey) -> bool {
        self.meshes.contains_key(&key)
    }

    /// Uploads `mesh` under `key` (replacing any previous one). Empty meshes are ignored.
    pub fn upload_mesh(&mut self, key: MeshKey, mesh: &FlatMesh) {
        if mesh.indices.is_empty() {
            self.meshes.remove(&key);
            return;
        }
        self.meshes.insert(key, GpuMesh::upload(&self.device, mesh));
    }

    /// Frees the GPU buffers of every uploaded mesh for which `keep` returns `false`.
    /// The planet sphere is always kept.
    pub fn retain_meshes(&mut self, keep: impl Fn(MeshKey) -> bool) {
        self.meshes
            .retain(|&key, _| key == PLANET_MESH || keep(key));
    }

    /// Current target size in pixels, if any.
    pub fn size(&self) -> Option<[u32; 2]> {
        self.target.as_ref().map(|t| t.size)
    }

    /// (Re)creates the render target at `size` pixels (clamped to >= 1). Returns `true` if a new
    /// texture was allocated, in which case [`Self::display_view`] changed and must be re-bound.
    pub fn resize(&mut self, size: [u32; 2]) -> bool {
        let max = self.device.limits().max_texture_dimension_2d;
        let size = size.map(|s| s.clamp(1, max));
        if self.size() == Some(size) {
            return false;
        }
        self.target = Some(Target::new(&self.device, &self.pipelines, size));
        self.post_fx.reset();
        true
    }

    /// Turns on (the default) or off the coarser meshes of plain objects that look small. Off,
    /// every object is drawn whole: to compare, or when the triangle count does not matter.
    pub fn set_lod(&mut self, enabled: bool) {
        self.lod = enabled;
    }

    /// Shows or hides the editing grid in the live view (an export never draws it).
    pub fn set_grid(&mut self, visible: bool) {
        self.grid = visible;
    }

    /// View of the rendered image (gamma-encoded bytes) for sampling by the UI.
    pub fn display_view(&self) -> Option<&TextureView> {
        self.target.as_ref().map(|t| &t.display_view)
    }

    /// The colour texture (`COPY_SRC`), e.g. for read-back in tests and image export.
    pub fn color_texture(&self) -> Option<&Texture> {
        self.target.as_ref().map(|t| &t.color)
    }
}
