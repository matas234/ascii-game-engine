use super::registry::Registry;
use crate::asset::Model;
use crate::material::{MaterialIndex, Materials};

slotmap::new_key_type! {
    /// Names a model in a world. Many objects can share one.
    pub struct ModelId;
}

/// A model whose parts know which material draws them.
pub(crate) struct StoredModel {
    pub model: Model,
    /// One for each of the model's parts.
    pub materials: Vec<MaterialIndex>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("no material is called `{name}`; add it with `world.materials.add`")]
pub struct UnknownMaterial {
    pub name: String,
}

pub(crate) type Models = Registry<ModelId, StoredModel>;

impl StoredModel {
    pub fn new(model: &Model, materials: &Materials) -> Result<Self, UnknownMaterial> {
        let find = |name: &str| {
            let name = name.to_owned();
            materials.index_of(&name).ok_or(UnknownMaterial { name })
        };
        let parts = model.parts().iter();
        let indices = parts.map(|part| find(&part.material));
        Ok(Self {
            materials: indices.collect::<Result<_, _>>()?,
            model: model.clone(),
        })
    }
}
