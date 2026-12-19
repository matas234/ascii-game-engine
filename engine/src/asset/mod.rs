//! Models, skeletons and levels, loaded from Blender or glTF files.

mod axes;
mod blender;
mod bounds;
mod error;
mod gltf_file;
mod gltf_mesh;
mod gltf_model;
mod gltf_rig;
mod gltf_texture;
mod level;
mod model;
mod properties;
mod rig;
mod texture;
mod texture_levels;

#[cfg(test)]
mod blender_tests;
#[cfg(test)]
mod test_glb;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use gltf_file::GltfFile;

pub use error::AssetError;
pub(crate) use level::LevelFile;
pub use level::Marker;
pub(crate) use model::ModelKey;
pub use model::{Model, ModelError, Part, Vertex};
pub use properties::{Properties, PropertyError};
pub use rig::{Clip, ClipId, Joint, JointPose, Key, Rig, RigError, Track};
pub(crate) use texture::TextureKey;
pub use texture::{Texture, TextureError};
pub(crate) use texture_levels::{TEXTURE_LEVELS, TEXTURE_SIDE};

/// The `.glb` or `.gltf` to read for a file, exporting `.blend` files first.
fn load_gltf_path(path: &Path) -> Result<PathBuf, AssetError> {
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    match extension.as_deref() {
        Some("glb" | "gltf") => Ok(path.to_path_buf()),
        Some("blend") => blender::export_glb(path),
        _ => Err(AssetError::UnsupportedFormat {
            path: path.to_path_buf(),
        }),
    }
}
