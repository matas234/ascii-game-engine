//! Loads `.blend` files as if they were glTF files. Needs Blender.

mod export;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use bevy::asset::io::Reader;
use bevy::asset::io::file::FileAssetReader;
use bevy::asset::{AssetLoader, AssetPlugin, LoadContext};
use bevy::gltf::{Gltf, GltfError, GltfLoader, GltfLoaderSettings, GltfPlugin};
use bevy::image::CompressedImageFormats;
use bevy::prelude::*;

/// Adds the loader. Comes after `AssetPlugin`, which knows the asset folder.
pub(crate) struct BlenderPlugin;

#[derive(TypePath)]
struct BlendLoader {
    assets: PathBuf,
    gltf: GltfLoader,
}

#[derive(Debug, thiserror::Error)]
pub enum BlendError {
    #[error("cannot read or write `{path}`: {source}")]
    Io {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error(
        "Blender was not found. Install it, put it on PATH, or set the BLENDER \
         environment variable to the full path of blender.exe"
    )]
    BlenderNotFound,
    #[error("Blender failed on `{path}`; its last output:\n{output}")]
    ExportFailed { path: PathBuf, output: String },
    #[error("cannot read what Blender exported: {0}")]
    Gltf(#[from] GltfError),
}

impl BlendError {
    fn io(path: &Path, source: std::io::Error) -> Self {
        Self::Io {
            path: path.to_path_buf(),
            source,
        }
    }
}

impl Plugin for BlenderPlugin {
    fn build(&self, app: &mut App) {
        let plugins = app.get_added_plugins::<AssetPlugin>();
        let folder = plugins.first().map(|plugin| plugin.file_path.clone());
        let folder = folder.unwrap_or_default();
        app.register_asset_loader(BlendLoader {
            assets: FileAssetReader::get_base_path().join(folder),
            gltf: gltf_loader(),
        });
    }
}

impl AssetLoader for BlendLoader {
    type Asset = Gltf;
    type Settings = GltfLoaderSettings;
    type Error = BlendError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        settings: &GltfLoaderSettings,
        context: &mut LoadContext<'_>,
    ) -> Result<Gltf, BlendError> {
        let blend = self.assets.join(context.path().path());
        let mut contents = Vec::new();
        let read = reader.read_to_end(&mut contents).await;
        read.map_err(|error| BlendError::io(&blend, error))?;
        let exported = export::export_glb(&blend, &contents)?;
        let gltf = std::fs::read(&exported);
        let gltf = gltf.map_err(|error| BlendError::io(&exported, error))?;
        Ok(GltfLoader::load_gltf(&self.gltf, &gltf, context, settings).await?)
    }

    fn extensions(&self) -> &[&str] {
        &["blend"]
    }
}

/// Reads what our own export script writes, so it needs none of the extras.
fn gltf_loader() -> GltfLoader {
    GltfLoader {
        supported_compressed_formats: CompressedImageFormats::NONE,
        custom_vertex_attributes: default(),
        default_sampler: Arc::default(),
        default_convert_coordinates: default(),
        extensions: Arc::default(),
        default_skinned_mesh_bounds_policy: default(),
        default_mesh_compression: GltfPlugin::default().mesh_compression,
    }
}
