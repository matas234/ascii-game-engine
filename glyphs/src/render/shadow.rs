use glam::camera::rh::{proj, view};
use glam::{Mat4, Vec3};

use crate::scene::{Sky, View};

pub(crate) const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;
pub(crate) const SHADOW_MAP_SIDE: u32 = 2048;
// Things this far outside the picture can still throw a shadow into it.
const MARGIN_METRES: f32 = 4.0;

/// The world as the sun sees it, covering what is on screen.
pub(crate) struct ShadowView {
    /// Takes the same local points as the view's.
    pub projection: Mat4,
    pub texel_metres: f32,
}

impl ShadowView {
    pub fn new(view: &View, focus: Vec3, sky: &Sky) -> Self {
        let forward = sky.sun_direction.normalize_or(Vec3::NEG_Z);
        let right = forward.any_orthonormal_vector();
        let up = right.cross(forward);
        let radius = visible_radius(view).ceil();
        let texel_metres = 2.0 * radius / SHADOW_MAP_SIDE as f32;
        // Whole texels, so shadow edges hold still while the camera moves.
        let snapped = |axis: Vec3, step: f32| {
            let (step, along) = (f64::from(step), axis.as_dvec3());
            let metres = (focus.as_dvec3().dot(along) / step).round() * step;
            axis * (metres - view.origin.as_dvec3().dot(along)) as f32
        };
        let centre = snapped(right, texel_metres)
            + snapped(up, texel_metres)
            + snapped(forward, 1.0);
        let eye = centre - forward * 2.0 * radius;
        let lens = proj::directx::orthographic(
            -radius,
            radius,
            -radius,
            radius,
            0.0,
            4.0 * radius,
        );
        Self {
            projection: lens * view::look_to_mat4(eye, forward, up),
            texel_metres,
        }
    }
}

/// The distance on the ground from the middle of the screen to its corners.
fn visible_radius(view: &View) -> f32 {
    let [width, height] = view.size.map(|side| side as f32 / view.pixels_per_metre);
    let tilt = view.axes.forward.z.abs().max(0.2);
    (width / 2.0).hypot(height / 2.0 / tilt) + MARGIN_METRES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::GlyphCamera;

    #[test]
    fn moving_the_camera_moves_the_shadow_map_by_whole_texels() {
        let shadow = |focus: Vec3| {
            let camera = GlyphCamera {
                focus,
                ..GlyphCamera::default()
            };
            let view = camera.view([1280, 720]);
            let shadow = ShadowView::new(&view, focus, &Sky::default());
            shadow.projection.project_point3(view.local(Vec3::ZERO))
        };
        let texel_of_origin =
            |focus| shadow(focus).truncate() * (SHADOW_MAP_SIDE as f32 / 2.0);
        let moved = texel_of_origin(Vec3::new(1.37, 0.21, 0.0))
            - texel_of_origin(Vec3::new(0.5, -0.4, 0.0));
        assert!((moved - moved.round()).length() < 0.02, "{moved}");
    }
}
