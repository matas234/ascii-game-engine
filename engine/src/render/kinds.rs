use std::collections::HashMap;

use super::pipelines::{self, Glass};
use super::shader_modules::{GameShader, ShaderError, ShaderModules};
use super::shader_watch::ShaderWatch;
use crate::material::Kind;

/// The pipelines of one kind of material.
pub(crate) struct KindPipelines {
    pub geometry: wgpu::RenderPipeline,
    pub glass: wgpu::RenderPipeline,
    pub clear_glass: wgpu::RenderPipeline,
    pub mirrored: wgpu::RenderPipeline,
    pub shadow: wgpu::RenderPipeline,
    pub glyphs: wgpu::ComputePipeline,
}

/// The bind group layouts that a material's shaders are given.
pub(crate) struct KindLayouts {
    pub geometry: wgpu::PipelineLayout,
    pub glyphs: wgpu::PipelineLayout,
}

impl KindPipelines {
    fn new(
        modules: &ShaderModules,
        layouts: &KindLayouts,
        number: usize,
        shader: GameShader,
    ) -> Result<Self, ShaderError> {
        let module = modules.material(number, shader)?;
        let device = modules.device;
        let geometry = |fragment, glass| {
            pipelines::geometry(device, &layouts.geometry, &module, fragment, glass)
        };
        Ok(Self {
            geometry: geometry("fragment_main", Glass::Ignore),
            glass: geometry("fragment_main", Glass::Mark),
            clear_glass: pipelines::clear_glass(device, &layouts.geometry, &module),
            mirrored: geometry("mirrored_fragment_main", Glass::Inside),
            shadow: pipelines::shadow(device, &layouts.geometry, &module),
            glyphs: pipelines::compute(
                device,
                &layouts.glyphs,
                &module,
                "shade_anchors",
            ),
        })
    }
}

/// Pipelines for every kind of material seen so far.
pub(crate) struct KindStore {
    layouts: KindLayouts,
    kinds: Vec<KindPipelines>,
    /// Kinds whose file changed while the game runs.
    newer: HashMap<usize, String>,
    watch: ShaderWatch,
}

impl KindStore {
    pub fn new(layouts: KindLayouts) -> Self {
        Self {
            layouts,
            kinds: Vec::new(),
            newer: HashMap::new(),
            watch: ShaderWatch::default(),
        }
    }

    pub fn get(&self, kind: usize) -> &KindPipelines {
        &self.kinds[kind]
    }

    pub fn iter(&self) -> impl Iterator<Item = (usize, &KindPipelines)> {
        self.kinds.iter().enumerate()
    }

    /// Builds pipelines for new kinds, and again for kinds whose file changed. A
    /// changed file with a mistake keeps the old pipelines and logs the mistake.
    pub fn update(
        &mut self,
        modules: &ShaderModules,
        kinds: &[Kind],
    ) -> Result<(), ShaderError> {
        for (number, kind) in kinds.iter().enumerate().skip(self.kinds.len()) {
            let shader = GameShader {
                shader: kind.shader,
                source: kind.shader.source,
                settings: &kind.settings,
            };
            let built = KindPipelines::new(modules, &self.layouts, number, shader)?;
            self.kinds.push(built);
            self.watch.add(number, kind.shader);
        }
        self.newer.extend(self.watch.changed());
        for (number, source) in self.newer.drain() {
            let kind = &kinds[number];
            let shader = GameShader {
                shader: kind.shader,
                source: &source,
                settings: &kind.settings,
            };
            match KindPipelines::new(modules, &self.layouts, number, shader) {
                Ok(rebuilt) => self.kinds[number] = rebuilt,
                Err(error) => log::error!("{error}"),
            }
        }
        Ok(())
    }
}
