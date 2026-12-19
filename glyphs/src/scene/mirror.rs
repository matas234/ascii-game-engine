use glam::{Mat4, Vec3, Vec4};

/// A flat surface that reflects the world, as the plane through `point`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MirrorPlane {
    pub point: Vec3,
    /// Unit length, pointing to the side that can be seen in the mirror.
    pub normal: Vec3,
}

impl MirrorPlane {
    /// Takes a point to its mirror image: p - 2 (n . (p - q)) n.
    pub fn reflection(&self) -> Mat4 {
        let normal = self.normal;
        let column = |axis: Vec3| (axis - 2.0 * normal.dot(axis) * normal).extend(0.0);
        let offset = 2.0 * normal.dot(self.point) * normal;
        Mat4::from_cols(
            column(Vec3::X),
            column(Vec3::Y),
            column(Vec3::Z),
            offset.extend(1.0),
        )
    }

    /// The plane as (normal, -distance), so dot(plane, (p, 1)) is p's height.
    pub fn equation(&self) -> Vec4 {
        self.normal.extend(-self.normal.dot(self.point))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflecting_twice_changes_nothing() {
        let mirror = MirrorPlane {
            point: Vec3::new(1.0, 2.0, 3.0),
            normal: Vec3::new(1.0, -1.0, 0.5).normalize(),
        };
        let point = Vec3::new(-4.0, 0.3, 2.0);
        let image = mirror.reflection().transform_point3(point);
        let back = mirror.reflection().transform_point3(image);
        assert!((back - point).length() < 1e-5);
        let height = |p: Vec3| mirror.equation().dot(p.extend(1.0));
        assert!((height(point) + height(image)).abs() < 1e-5);
    }
}
