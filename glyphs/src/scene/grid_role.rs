use bevy::prelude::{Component, Transform, Visibility};

/// Marks a thing that is drawn, and says which character grid it is drawn on. Its
/// children belong to it and share the grid.
#[derive(Clone, Component, Copy, Debug, PartialEq, Eq)]
#[require(Transform, Visibility, PreviousTransform)]
pub enum GridRole {
    /// Stays put, such as a floor or a tree. All scenery shares one grid, so
    /// neighbouring pieces line up.
    Scenery,
    /// Moves, and carries its own grid along.
    Actor,
}

/// Where a thing was before the last fixed update. Frames glide from there. Set it to
/// `None` to move a thing at once.
#[derive(Clone, Component, Copy, Debug, Default, PartialEq)]
pub struct PreviousTransform(pub Option<Transform>);

impl PreviousTransform {
    /// The transform `amount` of the way from the last update to this one.
    pub(crate) fn gliding_to(&self, goal: &Transform, amount: f32) -> Transform {
        let Some(previous) = self.0.filter(|_| amount < 1.0) else {
            return *goal;
        };
        Transform {
            translation: previous.translation.lerp(goal.translation, amount),
            rotation: previous.rotation.slerp(goal.rotation, amount),
            scale: previous.scale.lerp(goal.scale, amount),
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    #[test]
    fn a_thing_glides_unless_it_has_no_past() {
        let goal = Transform::from_translation(Vec3::X * 2.0);
        let gliding = PreviousTransform(Some(Transform::IDENTITY));
        assert_eq!(gliding.gliding_to(&goal, 0.5).translation, Vec3::X);
        assert_eq!(PreviousTransform(None).gliding_to(&goal, 0.5), goal);
    }
}
