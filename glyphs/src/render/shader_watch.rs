use std::time::{Duration, Instant, SystemTime};

use crate::material::GlyphShader;

const CHECK_EVERY: Duration = Duration::from_millis(300);

/// Notices edits to WGSL files while the game runs. Debug builds only: a released
/// game uses what was compiled into it.
#[derive(Default)]
pub(crate) struct ShaderWatch {
    files: Vec<WatchedFile>,
    last_check: Option<Instant>,
}

struct WatchedFile {
    kind: usize,
    shader: GlyphShader,
    modified: Option<SystemTime>,
}

impl ShaderWatch {
    pub fn add(&mut self, kind: usize, shader: GlyphShader) {
        if cfg!(debug_assertions) {
            self.files.push(WatchedFile {
                kind,
                shader,
                modified: modified(shader),
            });
        }
    }

    /// The kinds whose files changed since the last call, with their new text.
    pub fn changed(&mut self) -> Vec<(usize, String)> {
        let is_soon = |last: Instant| last.elapsed() < CHECK_EVERY;
        if self.files.is_empty() || self.last_check.is_some_and(is_soon) {
            return Vec::new();
        }
        self.last_check = Some(Instant::now());
        self.files
            .iter_mut()
            .filter_map(|file| Some((file.kind, file.newer_source()?)))
            .collect()
    }
}

impl WatchedFile {
    fn newer_source(&mut self) -> Option<String> {
        let now = modified(self.shader);
        if now == self.modified {
            return None;
        }
        self.modified = now;
        self.shader.read_again().ok()
    }
}

fn modified(shader: GlyphShader) -> Option<SystemTime> {
    shader
        .file()
        .metadata()
        .and_then(|file| file.modified())
        .ok()
}
