use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

/// Finds the joints of animated things by their bones' names in Blender. Whatever is a
/// child of a joint moves with it, such as a light, a sword or a zone. The joint's y
/// axis runs along its bone.
#[derive(SystemParam)]
pub struct Joints<'w, 's> {
    things: Query<'w, 's, (), With<Transform>>,
    names: Query<'w, 's, &'static Name>,
    children: Query<'w, 's, &'static Children>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum JointError {
    #[error("the thing is not in the world")]
    UnknownThing,
    #[error("the thing has no joint called `{name}`, or is not loaded yet")]
    UnknownJoint { name: String },
}

impl Joints<'_, '_> {
    pub fn find(&self, thing: Entity, name: &str) -> Result<Entity, JointError> {
        if !self.things.contains(thing) {
            return Err(JointError::UnknownThing);
        }
        let is_called = |&joint: &Entity| {
            let own = self.names.get(joint);
            own.is_ok_and(|own| own.as_str() == name)
        };
        let mut below = self.children.iter_descendants(thing);
        let found = below.find(is_called);
        found.ok_or_else(|| JointError::UnknownJoint {
            name: name.to_owned(),
        })
    }
}
