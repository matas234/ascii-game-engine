use std::path::PathBuf;

use super::{ModelError, RigError, TextureError};

#[derive(Debug, thiserror::Error)]
pub enum AssetError {
    #[error("cannot read `{path}`: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("`{path}` is not a .blend, .glb or .gltf file")]
    UnsupportedFormat { path: PathBuf },
    #[error("cannot read glTF: {0}")]
    Gltf(#[from] gltf::Error),
    #[error("a skin has {count} joints and a vertex can name at most 256")]
    TooManyJoints { count: usize },
    #[error("a vertex uses joint {joint}, which its skin does not have")]
    JointOutOfSkin { joint: u16 },
    #[error("meshes of one model use different skins, which is not supported")]
    MultipleSkins,
    #[error("{0}")]
    Model(#[from] ModelError),
    #[error("{0}")]
    Rig(#[from] RigError),
    #[error("{0}")]
    Texture(#[from] TextureError),
    #[error(
        "Blender was not found. Install it, put it on PATH, or set the BLENDER \
         environment variable to the full path of blender.exe"
    )]
    BlenderNotFound,
    #[error("Blender failed on `{path}`; its last output:\n{output}")]
    BlenderFailed { path: PathBuf, output: String },
}

impl AssetError {
    pub fn io(path: &std::path::Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}
