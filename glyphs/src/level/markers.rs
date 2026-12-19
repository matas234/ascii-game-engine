use bevy::ecs::system::SystemParam;
use bevy::gltf::GltfExtras;
use bevy::prelude::*;

use crate::plugin::Places;
use crate::scene::GridRole;

/// Finds the markers of levels, which are empties in Blender.
#[derive(SystemParam)]
pub struct Markers<'w, 's> {
    children: Query<'w, 's, &'static Children>,
    empties: Query<'w, 's, Empty, IsEmpty>,
    places: Places<'w, 's>,
}

type Empty = (&'static Name, Option<&'static GltfExtras>);
type IsEmpty = (Without<GridRole>, Without<Mesh3d>);

/// A place in a level that Blender gave a name.
#[derive(Clone, Debug)]
pub struct Marker {
    /// What is inserted here, or spawned as its child, goes with the level.
    pub entity: Entity,
    pub name: String,
    /// Where it is in the level.
    pub transform: Transform,
    /// Its custom properties in Blender, as a JSON object.
    pub extras: GltfExtras,
}

impl Markers<'_, '_> {
    pub fn find(&self, level: Entity, name: &str) -> Option<Marker> {
        self.of(level).find(|marker| marker.name == name)
    }

    /// Every marker whose name starts with `prefix`, in the order of their names.
    pub fn starting_with(&self, level: Entity, prefix: &str) -> Vec<Marker> {
        let markers = self.of(level);
        let mut found: Vec<_> = markers
            .filter(|marker| marker.name.starts_with(prefix))
            .collect();
        found.sort_by(|one, other| one.name.cmp(&other.name));
        found
    }

    fn of(&self, level: Entity) -> impl Iterator<Item = Marker> {
        let below = self.children.iter_descendants(level);
        below.filter_map(move |entity| {
            let (name, extras) = self.empties.get(entity).ok()?;
            let nothing = || GltfExtras {
                value: "{}".to_owned(),
            };
            Some(Marker {
                entity,
                name: name.to_string(),
                transform: Transform::from_matrix(
                    self.places.within(entity, level).into(),
                ),
                extras: extras.cloned().unwrap_or_else(nothing),
            })
        })
    }
}
