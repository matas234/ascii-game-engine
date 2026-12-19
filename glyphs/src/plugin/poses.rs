use std::collections::HashMap;

use bevy::asset::{AssetId, Assets};
use bevy::ecs::entity::EntityHashMap;
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::prelude::Entity;
use glam::Affine3A;

use super::places::Places;
use crate::render::{Skin, SkinIndex};

type Binds = SkinnedMeshInverseBindposes;

/// Places parts and joints within their things, each only once in a frame. The parts of
/// a character share their joints, and joints share those above them.
pub(super) struct Poses<'a, 'w, 's> {
    places: &'a Places<'w, 's>,
    binds: &'a Assets<Binds>,
    within: EntityHashMap<Affine3A>,
    /// By a skin's first joint, which no other character has.
    known: HashMap<(Entity, AssetId<Binds>), SkinIndex>,
    skins: Vec<Skin>,
}

impl<'a, 'w, 's> Poses<'a, 'w, 's> {
    pub fn new(places: &'a Places<'w, 's>, binds: &'a Assets<Binds>) -> Self {
        Self {
            places,
            binds,
            within: EntityHashMap::default(),
            known: HashMap::new(),
            skins: Vec::new(),
        }
    }

    /// Takes points of an entity to points of its thing.
    pub fn within(&mut self, entity: Entity, thing: Entity) -> Affine3A {
        if entity == thing {
            return Affine3A::IDENTITY;
        }
        if let Some(&known) = self.within.get(&entity) {
            return known;
        }
        let above = match self.places.parent_of(entity) {
            Some(parent) => self.within(parent, thing),
            None => Affine3A::IDENTITY,
        };
        let place = above * self.places.own(entity);
        self.within.insert(entity, place);
        place
    }

    /// `None` until the skin is loaded.
    pub fn skin(&mut self, skin: &SkinnedMesh, thing: Entity) -> Option<SkinIndex> {
        let key = (*skin.joints.first()?, skin.inverse_bindposes.id());
        if let Some(&known) = self.known.get(&key) {
            return Some(known);
        }
        let binds = self.binds.get(&skin.inverse_bindposes)?;
        let joints = skin.joints.iter().zip(binds.iter());
        let matrices = joints.map(|(&joint, bind)| self.within(joint, thing) * *bind);
        let matrices = matrices.map(Affine3A::from_mat4).collect();
        let index = SkinIndex(self.skins.len());
        self.skins.push(Skin(matrices));
        self.known.insert(key, index);
        Some(index)
    }

    pub fn into_skins(self) -> Vec<Skin> {
        self.skins
    }
}
