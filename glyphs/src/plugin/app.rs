use bevy::prelude::App;

use crate::material::{Material, Materials};

/// What glyphs add to an `App`.
pub trait GlyphApp {
    /// Models use the material by this name, which is its name in Blender.
    fn add_glyph_material<M: Material>(&mut self, name: &str, material: M)
    -> &mut Self;
}

impl GlyphApp for App {
    fn add_glyph_material<M: Material>(
        &mut self,
        name: &str,
        material: M,
    ) -> &mut Self {
        let mut materials = self.world_mut().get_resource_or_init::<Materials>();
        materials.add(name, material);
        self
    }
}
