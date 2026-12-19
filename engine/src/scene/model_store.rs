use std::sync::Arc;

use glam::Vec3;
use slotmap::SlotMap;

use crate::asset::Model;
use crate::material::{MaterialIndex, Materials};

slotmap::new_key_type! {
    /// Names a model in a world. Many objects can share one.
    pub struct ModelId;
}

/// A model whose parts know which material draws them.
pub(crate) struct StoredModel {
    pub model: Arc<Model>,
    /// One for each of the model's parts.
    pub materials: Vec<MaterialIndex>,
    pub bounds: Bounds,
}

/// A ball around a model at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    pub centre: Vec3,
    pub radius: f32,
    /// Of the box around the model, without any reach of its animations.
    pub size: Vec3,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("no material is called `{name}`; add it with `world.materials.add`")]
pub struct UnknownMaterial {
    pub name: String,
}

pub(crate) type Models = SlotMap<ModelId, StoredModel>;

// An animation can reach past the pose the bounds are measured in.
const ANIMATED_REACH: f32 = 1.5;

impl StoredModel {
    pub fn new(model: Model, materials: &Materials) -> Result<Self, UnknownMaterial> {
        let find = |name: &str| {
            let name = name.to_owned();
            materials.index_of(&name).ok_or(UnknownMaterial { name })
        };
        let indices = model
            .parts()
            .iter()
            .map(|part| find(&part.material))
            .collect::<Result<_, _>>()?;
        Ok(Self {
            bounds: Bounds::around(&model),
            model: Arc::new(model),
            materials: indices,
        })
    }
}

impl Bounds {
    fn around(model: &Model) -> Self {
        let positions = || {
            let vertices = model.parts().iter().flat_map(|part| &part.vertices);
            vertices.map(|vertex| vertex.position)
        };
        let lowest = positions().reduce(Vec3::min).unwrap_or_default();
        let highest = positions().reduce(Vec3::max).unwrap_or_default();
        let reach = if model.rig().is_some() {
            ANIMATED_REACH
        } else {
            1.0
        };
        Self {
            centre: (lowest + highest) / 2.0,
            radius: lowest.distance(highest) / 2.0 * reach,
            size: highest - lowest,
        }
    }
}
