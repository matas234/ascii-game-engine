//! Models, skeletons and levels, loaded from Blender or glTF files.

mod axes;
mod blender;
mod error;
mod gltf_file;
mod gltf_mesh;
mod gltf_model;
mod gltf_rig;
mod level;
mod model;
mod properties;
mod rig;

#[cfg(test)]
mod blender_tests;
#[cfg(test)]
mod test_glb;
#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};

use gltf_file::GltfFile;

pub use error::AssetError;
pub use level::{Level, LevelObject, Marker};
pub use model::{Model, ModelError, Part, Vertex};
pub use properties::{Properties, PropertyError};
pub use rig::{Clip, ClipId, Joint, JointPose, Key, Rig, RigError, Track};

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
