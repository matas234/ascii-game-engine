use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::marker::PhantomData;

use bevy::prelude::Resource;

use super::{GlyphShader, Look, Settings};

/// How a surface is drawn: settings in Rust, and WGSL with a function
/// `glyph(surface: Surface, settings: Settings) -> Glyph`.
///
/// The WGSL may also have
/// - `paint(pixel: Pixel, settings: Settings) -> Pixel`, which runs for each pixel
///   of the hidden render and can change its colour and normal, and
/// - `displace(vertex: Vertex, settings: Settings) -> Vertex`, which moves
///   vertices.
pub trait Material: Settings + Send + Sync + 'static {
    const SHADER: GlyphShader;

    fn look(&self) -> Look {
        Look::default()
    }
}

/// Names a material of type `M`.
pub struct MaterialId<M> {
    index: MaterialIndex,
    material: PhantomData<fn() -> M>,
}

impl<M> Clone for MaterialId<M> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<M> Copy for MaterialId<M> {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct MaterialIndex(pub usize);

/// The shader shared by every material of one Rust type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct KindIndex(pub usize);

#[derive(Clone, Debug)]
pub(crate) struct Kind {
    pub shader: GlyphShader,
    /// The WGSL of the settings struct and how to read it.
    pub settings: String,
}

pub(crate) struct StoredMaterial {
    pub kind: KindIndex,
    material: Box<dyn AnyMaterial>,
}

/// Every material, by the names that models use for them.
#[derive(Default, Resource)]
pub struct Materials {
    materials: Vec<StoredMaterial>,
    by_name: HashMap<String, MaterialIndex>,
    kinds: Vec<Kind>,
    kind_of: HashMap<TypeId, KindIndex>,
}

impl Materials {
    /// Draws everything called `name` in Blender with this material. Adding a name
    /// again replaces it for models added later.
    pub fn add<M: Material>(
        &mut self,
        name: impl Into<String>,
        material: M,
    ) -> MaterialId<M> {
        let index = MaterialIndex(self.materials.len());
        let kind = self.kind::<M>();
        self.materials.push(StoredMaterial {
            kind,
            material: Box::new(material),
        });
        self.by_name.insert(name.into(), index);
        MaterialId {
            index,
            material: PhantomData,
        }
    }

    /// Change a material's settings at any time; the next frame shows them. `None`
    /// if the id comes from another app.
    pub fn get_mut<M: Material>(&mut self, id: MaterialId<M>) -> Option<&mut M> {
        let stored = self.materials.get_mut(id.index.0)?;
        stored.material.as_any_mut().downcast_mut()
    }

    pub(crate) fn index_of(&self, name: &str) -> Option<MaterialIndex> {
        self.by_name.get(name).copied()
    }

    pub(crate) fn kinds(&self) -> &[Kind] {
        &self.kinds
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = &StoredMaterial> {
        self.materials.iter()
    }

    fn kind<M: Material>(&mut self) -> KindIndex {
        let next = KindIndex(self.kinds.len());
        let kind = *self.kind_of.entry(TypeId::of::<M>()).or_insert(next);
        if kind == next {
            self.kinds.push(Kind {
                shader: M::SHADER,
                settings: M::wgsl(),
            });
        }
        kind
    }
}

impl StoredMaterial {
    pub fn look(&self) -> Look {
        self.material.look()
    }

    pub fn write_settings(&self, words: &mut Vec<u32>) {
        self.material.write_settings(words);
    }
}

trait AnyMaterial: Send + Sync {
    fn look(&self) -> Look;
    fn write_settings(&self, words: &mut Vec<u32>);
    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<M: Material> AnyMaterial for M {
    fn look(&self) -> Look {
        Material::look(self)
    }

    fn write_settings(&self, words: &mut Vec<u32>) {
        self.write(words);
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}
