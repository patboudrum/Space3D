//! Data passes: depth, normal, emitted light and object identifier of what the camera sees first.
//!
//! One ray through the centre of every pixel, no jitter, no averaging (a pass is data: a pixel
//! never mixes two objects). The conventions are the viewport's data passes' (ADR-0044), so a
//! compositor can take either: normals in world space without the hull's grooves (smooth where
//! the mesh is shaded smooth), depth along the camera's axis, rings opaque where denser than a
//! half, no sky, fog or halo. Emission is linear and unclipped; the viewport writes it clipped.

use crate::scene::{PtCamera, PtScene};
use crate::tracer::{PathTracer, PtError, Render, RenderOptions};

/// What the camera sees first at every pixel, row by row from the top.
#[derive(Debug, Clone, PartialEq)]
pub struct Passes {
    /// Image size in pixels.
    pub size: [u32; 2],
    /// Distance along the camera's axis (the view's depth, not the ray's length);
    /// [`f32::INFINITY`] where nothing is hit.
    pub depth: Vec<f32>,
    /// Unit normal of the surface in world space, facing the camera (a ring's is its plane's);
    /// zero where nothing is hit.
    pub normal: Vec<[f32; 3]>,
    /// Linear radiance the surface emits (glowing materials and their maps, stars, the city
    /// lights of a planet's night side); zero where nothing is.
    pub emission: Vec<[f32; 3]>,
    /// Identifier ([`crate::PtObject::id`], [`crate::PtPlanet::id`], [`crate::PtStar::id`]) of
    /// the object seen, as the viewport's ID pass has it; zero where nothing is hit.
    pub id: Vec<u32>,
}

impl PathTracer {
    /// Builds the scene and draws its data passes (`options.tile` bounds each GPU job;
    /// `samples`, `bounces` and `seed` do not matter).
    pub fn passes(
        &self,
        scene: &PtScene,
        camera: &PtCamera,
        options: &RenderOptions,
    ) -> Result<Passes, PtError> {
        self.begin(scene, camera, options)?.run_passes()
    }
}

impl Render {
    /// Draws the passes into the accumulation buffer, tile by tile, and reads them back. It
    /// takes the render: the buffer no longer holds an image afterwards.
    fn run_passes(self) -> Result<Passes, PtError> {
        let [w, h] = self.options.size;
        let side = self.options.tile.clamp(1, 4096);
        for ty in 0..self.tiles[1] {
            for tx in 0..self.tiles[0] {
                let (x0, y0) = (tx * side, ty * side);
                let rect = [x0, y0, side.min(w - x0), side.min(h - y0)];
                self.dispatch(&self.pipelines.passes, rect, 0);
            }
        }
        let raw = self.read_raw()?;
        let count = raw.len() / 12;
        let mut out = Passes {
            size: [w, h],
            depth: Vec::with_capacity(count),
            normal: Vec::with_capacity(count),
            emission: Vec::with_capacity(count),
            id: Vec::with_capacity(count),
        };
        for p in raw.as_chunks::<12>().0 {
            // The shader writes 1e30 for "nothing".
            out.depth
                .push(if p[3] < 1e29 { p[3] } else { f32::INFINITY });
            out.normal.push([p[0], p[1], p[2]]);
            out.emission.push([p[4], p[5], p[6]]);
            out.id.push(p[8] as u32);
        }
        Ok(out)
    }
}
