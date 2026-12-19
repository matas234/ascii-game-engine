use super::bloom_pass::BloomPass;
use super::burst_pass::BurstPass;
use super::field_pass::FieldPass;
use super::frame_buffers::FrameBuffers;
use super::frame_scene::{Capacities, FrameScene};
use super::geometry_pass;
use super::glyph_grid::GlyphGrid;
use super::glyph_maker::{ANCHOR_CAPACITY, GLYPH_CAPACITY, GlyphMaker, MOST_KINDS};
use super::gpu::Gpu;
use super::gpu_timer::GpuTimer;
use super::halo_pass::HaloPass;
use super::kinds::{KindLayouts, KindStore};
use super::mesh_pool::MeshPool;
use super::page::{Page, PageLayout};
use super::pipelines::{self, layout};
use super::shader_modules::{ShaderError, ShaderModules};
use super::shadow_pass::ShadowPass;
use super::swarm_pass::SwarmPass;
use super::targets::{EDGE, Targets};
use super::text_pass::TextPass;
use super::texture_pool::TexturePool;
use super::ui_layers::PlacedPanels;
use crate::glyph::{BUNDLED_FONT, FontError, GlyphAtlas};
use crate::scene::{Models, View, World};
use crate::ui::UiState;

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error(transparent)]
    Gpu(#[from] super::gpu::GpuError),
    #[error(transparent)]
    Shader(#[from] ShaderError),
    #[error(transparent)]
    Font(#[from] FontError),
    #[error("a world can have at most {MOST_KINDS} types of material")]
    TooManyKinds,
}

/// Draws worlds as text.
pub(crate) struct Renderer {
    pub gpu: Gpu,
    pub glyphs: GlyphMaker,
    pub timer: GpuTimer,
    atlas: GlyphAtlas,
    page: Page,
    targets: Targets,
    grid: GlyphGrid,
    frame: FrameBuffers,
    meshes: MeshPool,
    textures: TexturePool,
    /// How often the world's models had changed when they were last uploaded.
    model_changes: Option<u64>,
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
        let page = Page::new(&gpu, PageLayout::new(size, 1.0));
        let targets = Targets::new(&gpu, size);
        let shadows = ShadowPass::new(&gpu);
        let fields = FieldPass::new(&gpu);
        let textures = TexturePool::new(&gpu);
        let frame = FrameBuffers::new(&gpu, fields.layers(), textures.view());
        let frame_layout = &frame.bindings.layout;
        let glyphs = GlyphMaker::new(&gpu, &modules, frame_layout, &page, &shadows)?;
        let halo = HaloPass::new(&gpu, &modules, frame_layout, &page)?;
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
            meshes: MeshPool::new(&gpu),
            textures,
            model_changes: None,
            swarms: SwarmPass::new(),
            bursts: BurstPass::new(),
            gpu,
            glyphs,
            atlas,
            page,
            targets,
            grid: GlyphGrid::default(),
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

    pub fn size(&self) -> [u32; 2] {
        self.targets.size.map(|side| side - 2 * EDGE)
    }

    pub fn resize(&mut self, size: [u32; 2]) {
        self.targets = Targets::new(&self.gpu, size);
        self.bloom.resize(&self.gpu, &self.targets);
    }

    /// Makes another page if this one does not fit.
    fn lay_out(&mut self, layout: PageLayout) {
        if self.page.layout == layout {
            return;
        }
        self.page = Page::new(&self.gpu, layout);
        self.glyphs.resize(&self.gpu, &self.page, &self.shadows);
        self.halo.resize(&self.gpu, &self.page);
    }

    /// What the screen shows `between` the last two updates, for panels that stand
    /// above a point in the world.
    pub fn screen_view(&self, world: &World, between: f32) -> View {
        let camera = world.camera_between(between);
        self.grid.screen_view(&camera, self.size())
    }

    /// Draws a moment `between` the last two updates, 0 to 1.
    pub fn render(
        &mut self,
        world: &mut World,
        ui: &UiState,
        between: f32,
        output: &wgpu::TextureView,
    ) -> Result<(), RenderError> {
        let scene = self.prepare(world, ui, between)?;
        let mut encoder = self.gpu.device.create_command_encoder(&Default::default());
        self.encode(&mut encoder, &scene, ui, output);
        self.gpu.queue.submit([encoder.finish()]);
        world.fields.finish_frame();
        Ok(())
    }

    fn prepare(
        &mut self,
        world: &World,
        ui: &UiState,
        between: f32,
    ) -> Result<FrameScene, RenderError> {
        let new_textures = self.update_models(world.models());
        let camera = world.camera_between(between);
        let portraits = &ui.picture().portraits;
        let (layout, places) = PageLayout::new(self.size(), camera.magnification())
            .with_shelf(portraits.iter().map(|portrait| portrait.area.size()));
        self.lay_out(layout);
        let modules = ShaderModules {
            device: &self.gpu.device,
            characters: self.atlas.characters(),
        };
        if world.materials.kinds().len() > MOST_KINDS as usize {
            return Err(RenderError::TooManyKinds);
        }
        self.kinds.update(&modules, world.materials.kinds())?;
        let capacities = Capacities {
            glyphs: GLYPH_CAPACITY,
            anchors: ANCHOR_CAPACITY,
        };
        let seen = self.grid.view(&camera, &layout);
        let mut scene =
            FrameScene::new(world, &self.textures, &seen, between, capacities);
        scene.add_portraits(world, &self.textures, portraits, &places, between);
        let frame = &self.frame.bindings.layout;
        let settings = &mut scene.settings;
        self.fields
            .prepare(&self.gpu, &modules, frame, world, settings)?;
        self.swarms.prepare(
            &self.gpu,
            &modules,
            frame,
            &self.glyphs,
            world,
            &mut scene,
        )?;
        self.bursts.prepare(
            &self.gpu,
            &modules,
            frame,
            &self.glyphs,
            world,
            &mut scene,
        )?;
        self.frame.write(&self.gpu, &scene, new_textures);
        self.halo.place(&self.gpu, seen.placement);
        self.text.place(&self.gpu, seen.placement);
        let panels = PlacedPanels {
            corner: seen.corner,
            picture_size: self.targets.size,
            page: &self.page,
            places: &places,
            made: &self.glyphs.placed,
        };
        self.text.write_panels(&self.gpu, ui, &self.atlas, panels);
        self.bloom.place_screen(&self.gpu, seen.corner.as_vec2());
        Ok(scene)
    }

    /// Uploads what came and forgets what went. Gives the textures if they have to be
    /// bound again.
    fn update_models(&mut self, models: &Models) -> Option<wgpu::TextureView> {
        let changes = Some(models.changes());
        if self.model_changes == changes {
            return None;
        }
        self.model_changes = changes;
        self.meshes.update(&self.gpu, models);
        let is_new = self.textures.update(&self.gpu, models);
        is_new.then(|| self.textures.view())
    }

    fn encode(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        scene: &FrameScene,
        ui: &UiState,
        output: &wgpu::TextureView,
    ) {
        let frame = &self.frame.bindings.group;
        let size = self.page.layout.size();
        let timer = &mut self.timer;
        timer.begin(encoder);
        self.fields.encode(encoder, frame);
        timer.mark(encoder, "fields");
        let (kinds, meshes, draws) = (&self.kinds, &self.meshes, &scene.draws);
        self.shadows
            .encode(encoder, frame, kinds, meshes, &draws.shadows);
        timer.mark(encoder, "shadows");
        let (page, blank) = (&self.page, &self.blank);
        geometry_pass::encode(encoder, frame, page, kinds, meshes, draws, blank);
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
        let halo = &self.halo;
        self.text
            .encode(encoder, frame, &self.targets, &self.glyphs, halo, ui);
        timer.mark(encoder, "text");
        self.bloom.encode(encoder, output);
        timer.mark(encoder, "bloom");
        timer.finish(encoder);
    }
}
