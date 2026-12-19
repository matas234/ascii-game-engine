use super::bloom_pass::BloomPass;
use super::burst_pass::BurstPass;
use super::field_pass::FieldPass;
use super::frame_buffers::FrameBuffers;
use super::frame_scene::{Capacities, FrameScene};
use super::geometry_pass;
use super::glyph_maker::{ANCHOR_CAPACITY, GLYPH_CAPACITY, GlyphMaker, MOST_KINDS};
use super::gpu::Gpu;
use super::gpu_timer::GpuTimer;
use super::halo_pass::HaloPass;
use super::kinds::{KindLayouts, KindStore};
use super::mesh_pool::MeshPool;
use super::moment::Moment;
use super::pipelines::{self, layout};
use super::shader_modules::{ShaderError, ShaderModules};
use super::shadow_pass::ShadowPass;
use super::swarm_pass::SwarmPass;
use super::targets::{EDGE, Targets};
use super::text_pass::TextPass;
use super::texture_pool::TexturePool;
use crate::glyph::{BUNDLED_FONT, FontError, GlyphAtlas};
use crate::model::MeshLibrary;
use crate::picture::UiPicture;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error(transparent)]
    GlyphShader(#[from] ShaderError),
    #[error(transparent)]
    Font(#[from] FontError),
    #[error("there can be at most {MOST_KINDS} types of material")]
    TooManyKinds,
}

/// A frame already uploaded to the graphics card and ready to be drawn.
pub(crate) struct PreparedFrame {
    scene: FrameScene,
    picture: UiPicture,
}

/// Draws moments as text.
pub(crate) struct Renderer {
    pub gpu: Gpu,
    pub glyphs: GlyphMaker,
    pub timer: GpuTimer,
    output_format: wgpu::TextureFormat,
    atlas: GlyphAtlas,
    targets: Targets,
    frame: FrameBuffers,
    meshes: MeshPool,
    textures: TexturePool,
    /// How often the library had changed when its meshes were last uploaded.
    library_changes: Option<u64>,
    kinds: KindStore,
    /// Empties the part of the hidden render that a portrait goes into.
    blank: wgpu::RenderPipeline,
    shadows: ShadowPass,
    fields: FieldPass,
    swarms: SwarmPass,
    bursts: BurstPass,
    halo: HaloPass,
    text: TextPass,
    bloom: BloomPass,
}

impl Renderer {
    pub fn new(
        gpu: Gpu,
        output: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Result<Self, RenderError> {
        let atlas = GlyphAtlas::build(BUNDLED_FONT)?;
        let modules = ShaderModules {
            device: &gpu.device,
            characters: atlas.characters(),
        };
        let targets = Targets::new(&gpu, size);
        let shadows = ShadowPass::new(&gpu);
        let fields = FieldPass::new(&gpu);
        let textures = TexturePool::new(&gpu);
        let frame = FrameBuffers::new(&gpu, fields.layers(), textures.view());
        let frame_layout = &frame.bindings.layout;
        let glyphs = GlyphMaker::new(&gpu, &modules, frame_layout, &targets, &shadows)?;
        let halo = HaloPass::new(&gpu, &modules, frame_layout, &targets)?;
        let text = TextPass::new(&gpu, &modules, frame_layout, &glyphs, &atlas)?;
        let bloom = BloomPass::new(&gpu, &modules, &targets, output)?;
        let geometry = layout(&gpu.device, &[frame_layout]);
        let blank = pipelines::blank(&gpu.device, &geometry, &modules.blank()?);
        let surfaces = &glyphs.surfaces.layout;
        let kinds = KindStore::new(KindLayouts {
            geometry,
            glyphs: layout(
                &gpu.device,
                &[frame_layout, surfaces, &glyphs.making.layout],
            ),
        });
        Ok(Self {
            timer: GpuTimer::new(&gpu),
            output_format: output,
            meshes: MeshPool::new(&gpu),
            textures,
            library_changes: None,
            swarms: SwarmPass::new(),
            bursts: BurstPass::new(),
            gpu,
            glyphs,
            atlas,
            targets,
            frame,
            kinds,
            blank,
            shadows,
            fields,
            halo,
            text,
            bloom,
        })
    }

    fn size(&self) -> [u32; 2] {
        self.targets.size.map(|side| side - 2 * EDGE)
    }

    fn resize(&mut self, size: [u32; 2]) {
        self.targets = Targets::new(&self.gpu, size);
        self.glyphs.resize(&self.gpu, &self.targets, &self.shadows);
        self.halo.resize(&self.gpu, &self.targets);
        self.bloom.resize(&self.gpu, &self.targets);
    }

    pub fn set_output_format(
        &mut self,
        output: wgpu::TextureFormat,
    ) -> Result<(), RenderError> {
        if self.output_format == output {
            return Ok(());
        }
        let modules = ShaderModules {
            device: &self.gpu.device,
            characters: self.atlas.characters(),
        };
        self.bloom.set_output(&self.gpu, &modules, output)?;
        self.output_format = output;
        Ok(())
    }

    /// Uploads a moment, so that it can be drawn once the moment is gone.
    pub fn prepare(&mut self, moment: &Moment) -> Result<PreparedFrame, RenderError> {
        let size = moment.seen.screen.size;
        if size != self.size() {
            self.resize(size);
        }
        let new_textures = self.update_meshes(moment.meshes);
        let capacities = Capacities {
            glyphs: GLYPH_CAPACITY,
            anchors: ANCHOR_CAPACITY,
        };
        let mut scene = FrameScene::new(moment, &self.textures, capacities);
        self.prepare_game_shaders(moment, &mut scene)?;
        self.frame.write(&self.gpu, &scene, new_textures);
        let corner = moment.seen.corner;
        self.text
            .write_panels(&self.gpu, moment.picture, &self.atlas, corner);
        self.bloom.place_screen(&self.gpu, corner);
        Ok(PreparedFrame {
            scene,
            picture: moment.picture.clone(),
        })
    }

    pub fn draw(&mut self, prepared: &PreparedFrame, output: &wgpu::TextureView) {
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        self.encode(&mut encoder, &prepared.scene, &prepared.picture, output);
        self.gpu.queue.submit([encoder.finish()]);
    }

    /// Builds what is new among the materials, fields, swarms and bursts.
    fn prepare_game_shaders(
        &mut self,
        moment: &Moment,
        scene: &mut FrameScene,
    ) -> Result<(), RenderError> {
        let kinds = moment.materials.kinds();
        if kinds.len() > MOST_KINDS as usize {
            return Err(RenderError::TooManyKinds);
        }
        let modules = ShaderModules {
            device: &self.gpu.device,
            characters: self.atlas.characters(),
        };
        let (gpu, glyphs) = (&self.gpu, &self.glyphs);
        let frame = &self.frame.bindings.layout;
        self.kinds.update(&modules, kinds)?;
        self.fields.prepare(
            gpu,
            &modules,
            frame,
            moment.fields,
            &mut scene.settings,
        )?;
        self.swarms
            .prepare(gpu, &modules, frame, glyphs, moment.swarms, scene)?;
        self.bursts
            .prepare(gpu, &modules, frame, glyphs, moment.bursts, scene)?;
        Ok(())
    }

    /// Uploads what came and forgets what went. Gives the textures if they have to be
    /// bound again.
    fn update_meshes(&mut self, library: &MeshLibrary) -> Option<wgpu::TextureView> {
        let changes = Some(library.changes());
        if self.library_changes == changes {
            return None;
        }
        self.library_changes = changes;
        self.meshes.update(&self.gpu, library);
        let is_new = self.textures.update(&self.gpu, library);
        is_new.then(|| self.textures.view())
    }

    fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &FrameScene,
        picture: &UiPicture,
        output: &wgpu::TextureView,
    ) {
        let frame = &self.frame.bindings.group;
        let size = self.targets.size;
        let timer = &mut self.timer;
        timer.begin(encoder);
        self.fields.encode(encoder, frame);
        timer.mark(encoder, "fields");
        let (kinds, meshes, draws) = (&self.kinds, &self.meshes, &scene.draws);
        self.shadows
            .encode(encoder, frame, kinds, meshes, &draws.shadows);
        timer.mark(encoder, "shadows");
        let (targets, blank) = (&self.targets, &self.blank);
        geometry_pass::encode(encoder, frame, targets, kinds, meshes, draws, blank);
        timer.mark(encoder, "geometry");
        self.glyphs.find_anchors(encoder, frame, size);
        timer.mark(encoder, "anchors");
        self.glyphs.shade(encoder, frame, &self.kinds);
        timer.mark(encoder, "shading");
        self.glyphs.find_outlines(encoder, frame, size);
        timer.mark(encoder, "outlines");
        self.swarms.encode(encoder, frame, &self.glyphs);
        self.bursts.encode(encoder, frame, &self.glyphs);
        self.glyphs.finish(encoder, frame);
        timer.mark(encoder, "swarms");
        self.halo.encode(encoder, frame, &self.targets);
        timer.mark(encoder, "halo");
        let (targets, glyphs) = (&self.targets, &self.glyphs);
        self.text
            .encode(encoder, frame, targets, glyphs, &self.halo, picture);
        timer.mark(encoder, "text");
        self.bloom.encode(encoder, output);
        timer.mark(encoder, "bloom");
        timer.finish(encoder);
    }
}
