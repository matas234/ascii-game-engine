//! glTF is y-up and Blender is z-up. A Blender point (x, y, z) is the glTF
//! point (x, z, -y), so these go the other way and give Blender coordinates.

use glam::{Mat4, Quat, Vec3, Vec4};

pub fn point(glb: [f32; 3]) -> Vec3 {
    Vec3::new(glb[0], -glb[2], glb[1])
}

/// Scale lives on the object's own axes, which swap y and z with no sign.
pub fn scale(glb: [f32; 3]) -> Vec3 {
    Vec3::new(glb[0], glb[2], glb[1])
}

/// The axis part of a quaternion turns like a point and the angle stays.
pub fn rotation(glb: [f32; 4]) -> Quat {
    let axis = point([glb[0], glb[1], glb[2]]);
    Quat::from_xyzw(axis.x, axis.y, axis.z, glb[3]).normalize()
}

/// Re-expresses a transform of glTF space as the same transform in Blender space.
pub fn matrix(glb: Mat4) -> Mat4 {
    let to_blender = to_blender();
    to_blender * glb * to_blender.transpose()
}

fn to_blender() -> Mat4 {
    Mat4::from_cols(Vec4::X, Vec4::Z, -Vec4::Y, Vec4::W)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_matches_blender_export() {
        assert_eq!(point([1.0, 2.0, 3.0]), Vec3::new(1.0, -3.0, 2.0));
    }

    #[test]
    fn matrix_agrees_with_point_rotation_and_scale() {
        let glb = Mat4::from_scale_rotation_translation(
            Vec3::new(1.0, 2.0, 3.0),
            Quat::from_xyzw(0.1, 0.2, 0.3, 0.9).normalize(),
            Vec3::new(4.0, 5.0, 6.0),
        );
        let (s, r, t) = glb.to_scale_rotation_translation();
        let expected = Mat4::from_scale_rotation_translation(
            scale(s.into()),
            rotation(r.into()),
            point(t.into()),
        );
        assert!(matrix(glb).abs_diff_eq(expected, 1e-5));
    }
}
