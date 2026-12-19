use glam::{Affine3A, Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Where something is, how it is turned and how big it is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: f32,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: 1.0,
        }
    }
}

impl Transform {
    pub fn matrix(&self) -> Affine3A {
        let scale = Vec3::splat(self.scale);
        Affine3A::from_scale_rotation_translation(scale, self.rotation, self.position)
    }

    pub(crate) fn moved(self, by: Vec3) -> Self {
        Self {
            position: self.position + by,
            ..self
        }
    }

    pub fn lerp(&self, other: &Self, amount: f32) -> Self {
        Self {
            position: self.position.lerp(other.position, amount),
            rotation: self.rotation.slerp(other.rotation, amount),
            scale: self.scale + (other.scale - self.scale) * amount,
        }
    }

    /// Keeps only the uniform part of the scale, the geometric mean of its axes.
    pub fn from_matrix(matrix: Mat4) -> Self {
        let (scale, rotation, position) = matrix.to_scale_rotation_translation();
        Self {
            position,
            rotation,
            scale: uniform_scale(scale),
        }
    }
}

/// The size an axis-wise scale has on average, so a mirror keeps its size.
pub fn uniform_scale(scale: Vec3) -> f32 {
    let volume = (scale.x * scale.y * scale.z).abs();
    if volume > 0.0 { volume.cbrt() } else { 1.0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrix_applies_scale_then_rotation_then_position() {
        let transform = Transform {
            position: Vec3::new(1.0, 0.0, 0.0),
            rotation: Quat::from_rotation_z(std::f32::consts::FRAC_PI_2),
            scale: 2.0,
        };
        let moved = transform.matrix().transform_point3(Vec3::X);
        assert!((moved - Vec3::new(1.0, 2.0, 0.0)).length() < 1e-5);
    }

    #[test]
    fn lerp_halfway_blends_every_field() {
        let end = Transform {
            position: Vec3::new(2.0, 0.0, 0.0),
            rotation: Quat::from_rotation_z(1.0),
            scale: 3.0,
        };
        let middle = Transform::default().lerp(&end, 0.5);
        assert_eq!(middle.position, Vec3::new(1.0, 0.0, 0.0));
        assert_eq!(middle.scale, 2.0);
        assert!(middle.rotation.angle_between(Quat::from_rotation_z(0.5)) < 1e-5);
    }
}
