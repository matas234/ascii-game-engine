use wgpu::naga;

use crate::glyph::CharacterSet;
use crate::material::{LiteralError, Shader, replace_literals};

const FRAME: &str = include_str!("shaders/frame.wgsl");
const NOISE: &str = include_str!("shaders/noise.wgsl");
const LIGHT: &str = include_str!("shaders/light.wgsl");
const TALLY: &str = include_str!("shaders/tally.wgsl");
const ANCHORS: &str = include_str!("shaders/anchors.wgsl");
const GLYPHS: &str = include_str!("shaders/glyphs.wgsl");
const EMIT: &str = include_str!("shaders/emit.wgsl");
const HOOKS: &str = include_str!("shaders/hooks.wgsl");
const GEOMETRY: &str = include_str!("shaders/geometry.wgsl");
const SURFACE_GLYPHS: &str = include_str!("shaders/surface_glyphs.wgsl");
const OUTLINES: &str = include_str!("shaders/outlines.wgsl");
const SWARM: &str = include_str!("shaders/swarm.wgsl");
const BURST: &str = include_str!("shaders/burst.wgsl");
const FIELD: &str = include_str!("shaders/field.wgsl");
const PLACEMENT: &str = include_str!("shaders/placement.wgsl");
const TEXT: &str = include_str!("shaders/text.wgsl");
const HALO: &str = include_str!("shaders/halo.wgsl");
const BLANK: &str = include_str!("shaders/blank.wgsl");
const SHADE: &str = include_str!("shaders/shade.wgsl");
const BLOOM: &str = include_str!("shaders/bloom.wgsl");

#[derive(Debug, thiserror::Error)]
pub enum ShaderError {
    #[error("{file}: {error}")]
    Literal { file: String, error: LiteralError },
    #[error("{file} does not compile:\n{message}")]
    Invalid { file: String, message: String },
}

/// Puts engine and game WGSL together into modules the graphics card can run.
pub(crate) struct ShaderModules<'a> {
    pub device: &'a wgpu::Device,
    pub characters: &'a CharacterSet,
}

/// WGSL from a game, with the settings struct that goes with it.
#[derive(Clone, Copy)]
pub(crate) struct GameShader<'a> {
    pub shader: Shader,
    /// The file's contents, which may be newer than the ones compiled in.
    pub source: &'a str,
    pub settings: &'a str,
}

impl ShaderModules<'_> {
    /// Everything for one kind of material: its part of the hidden render, its
    /// shadow and its glyphs.
    pub fn material(
        &self,
        kind: usize,
        game: GameShader,
    ) -> Result<wgpu::ShaderModule, ShaderError> {
        let file = game.shader.file_name();
        let source = self.with_literals(file, game.source)?;
        let hooks = hook_calls(&source);
        let surface_glyphs =
            self.with_literals("surface_glyphs.wgsl", SURFACE_GLYPHS)?;
        let kind = format!("const KIND = {kind}u;");
        let parts = [
            FRAME,
            NOISE,
            LIGHT,
            TALLY,
            GLYPHS,
            EMIT,
            HOOKS,
            game.settings,
            &source,
            &hooks,
            &kind,
            GEOMETRY,
            &surface_glyphs,
        ];
        self.module(file, &parts)
    }

    pub fn swarm(&self, game: GameShader) -> Result<wgpu::ShaderModule, ShaderError> {
        self.free_glyphs(game, SWARM)
    }

    pub fn burst(&self, game: GameShader) -> Result<wgpu::ShaderModule, ShaderError> {
        self.free_glyphs(game, BURST)
    }

    fn free_glyphs(
        &self,
        game: GameShader,
        placing: &str,
    ) -> Result<wgpu::ShaderModule, ShaderError> {
        let file = game.shader.file_name();
        let source = self.with_literals(file, game.source)?;
        let parts = [
            FRAME,
            NOISE,
            LIGHT,
            TALLY,
            GLYPHS,
            EMIT,
            game.settings,
            &source,
            placing,
        ];
        self.module(file, &parts)
    }

    pub fn field(&self, game: GameShader) -> Result<wgpu::ShaderModule, ShaderError> {
        let file = game.shader.file_name();
        let source = self.with_literals(file, game.source)?;
        let parts = [FRAME, NOISE, game.settings, &source, FIELD];
        self.module(file, &parts)
    }

    pub fn anchors(&self) -> Result<wgpu::ShaderModule, ShaderError> {
        self.module("anchors.wgsl", &[FRAME, NOISE, LIGHT, TALLY, ANCHORS])
    }

    pub fn outlines(&self) -> Result<wgpu::ShaderModule, ShaderError> {
        let source = self.with_literals("outlines.wgsl", OUTLINES)?;
        let parts = [FRAME, NOISE, LIGHT, TALLY, GLYPHS, EMIT, &source];
        self.module("outlines.wgsl", &parts)
    }

    pub fn text(&self) -> Result<wgpu::ShaderModule, ShaderError> {
        self.module("text.wgsl", &[FRAME, GLYPHS, PLACEMENT, TEXT])
    }

    pub fn halo(&self) -> Result<wgpu::ShaderModule, ShaderError> {
        self.module("halo.wgsl", &[FRAME, PLACEMENT, HALO])
    }

    pub fn blank(&self) -> Result<wgpu::ShaderModule, ShaderError> {
        self.module("blank.wgsl", &[BLANK])
    }

    pub fn shade(&self) -> Result<wgpu::ShaderModule, ShaderError> {
        self.module("shade.wgsl", &[PLACEMENT, SHADE])
    }

    pub fn bloom(&self) -> Result<wgpu::ShaderModule, ShaderError> {
        self.module("bloom.wgsl", &[BLOOM])
    }

    fn with_literals(&self, file: &str, source: &str) -> Result<String, ShaderError> {
        let index_of = |character| self.characters.index_of(character);
        replace_literals(source, index_of).map_err(|error| ShaderError::Literal {
            file: file.to_owned(),
            error,
        })
    }

    fn module(
        &self,
        file: &str,
        parts: &[&str],
    ) -> Result<wgpu::ShaderModule, ShaderError> {
        let source = parts.join("\n");
        check(&source).map_err(|message| ShaderError::Invalid {
            file: file.to_owned(),
            message,
        })?;
        Ok(self
            .device
            .create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(file),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            }))
    }
}

/// Finds mistakes before wgpu does, because wgpu would stop the program.
fn check(source: &str) -> Result<(), String> {
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    let module = naga::front::wgsl::parse_str(source)
        .map_err(|error| error.emit_to_string(source))?;
    Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .map(|_| ())
        .map_err(|error| error.emit_to_string(source))
}

/// Calls the functions a material has, and does nothing for the ones it lacks.
fn hook_calls(source: &str) -> String {
    let displace = match defines(source, "displace") {
        true => "displace(vertex, load_settings(settings))",
        false => "vertex",
    };
    let paint = match defines(source, "paint") {
        true => "paint(pixel, load_settings(settings))",
        false => "pixel",
    };
    format!(
        "fn displaced(vertex: Vertex, settings: u32) -> Vertex {{ return {displace}; }}
fn painted(pixel: Pixel, settings: u32) -> Pixel {{ return {paint}; }}"
    )
}

fn defines(source: &str, function: &str) -> bool {
    source.lines().any(|line| {
        line.trim_start()
            .strip_prefix("fn ")
            .and_then(|rest| rest.trim_start().strip_prefix(function))
            .is_some_and(|rest| rest.trim_start().starts_with('('))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hooks_are_found_only_where_they_are_defined() {
        assert!(defines("fn paint(pixel: Pixel) -> Pixel {", "paint"));
        assert!(!defines("// fn paint(", "paint"));
        assert!(!defines("fn painted(", "paint"));
    }
}
