use std::path::{Path, PathBuf};
use std::{fs, io};

/// WGSL written for the engine, and the file it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GlyphShader {
    pub path: &'static str,
    pub source: &'static str,
}

/// Bundles a WGSL file, given its path relative to the crate's folder. Debug builds
/// also reload it when the file changes.
#[macro_export]
macro_rules! shader {
    ($path:literal) => {
        $crate::material::GlyphShader {
            path: concat!(env!("CARGO_MANIFEST_DIR"), "/", $path),
            source: include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/", $path)),
        }
    };
}

impl GlyphShader {
    pub fn file_name(&self) -> &'static str {
        Path::new(self.path)
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or(self.path)
    }

    pub(crate) fn file(&self) -> PathBuf {
        PathBuf::from(self.path)
    }

    pub(crate) fn read_again(&self) -> io::Result<String> {
        fs::read_to_string(self.path)
    }
}
