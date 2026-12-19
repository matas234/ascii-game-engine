//! Models as the renderer wants them, made from Bevy's meshes and glTF files.

mod library;
mod part_mesh;
mod texture;
mod texture_levels;

pub(crate) use library::MeshLibrary;
pub use part_mesh::MeshError;
pub(crate) use part_mesh::{PartMesh, Tint, Vertex};
pub(crate) use texture::TextureKey;
pub use texture::{Texture, TextureError};
pub(crate) use texture_levels::{TEXTURE_LEVELS, TEXTURE_SIDE};
