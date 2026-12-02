use eframe::egui::{self, Pos2, Rect, Response, Sense, TextureId, Vec2 as ScreenVec};
use eframe::egui_wgpu::RenderState;
use engine::glam::Vec2;
use engine::wgpu::FilterMode;
use engine::{Camera, Glyph, TextureRenderer};

// Scrolling one point zooms by this factor, as a power.
const ZOOM_PER_SCROLL_POINT: f32 = 0.002;
const MIN_PIXELS_PER_UNIT: f32 = 1.0;
const MAX_PIXELS_PER_UNIT: f32 = 400.0;

/// The engine's render of the art, shown in the editor with pan and zoom.
pub struct Canvas {
    pub camera: Camera,
    render_state: RenderState,
    renderer: TextureRenderer,
    texture_id: TextureId,
}

/// Where the canvas was drawn this frame, to map the pointer into the world.
pub struct CanvasView {
    pub response: Response,
    rect: Rect,
    pixels_per_point: f32,
    camera: Camera,
}

impl Canvas {
    pub fn new(render_state: RenderState) -> Self {
        let renderer =
            TextureRenderer::new(&render_state.device, &render_state.queue, [1, 1]);
        let texture_id = render_state.renderer.write().register_native_texture(
            &render_state.device,
            renderer.encoded_view(),
            FilterMode::Linear,
        );
        Self {
            camera: Camera::default(),
            render_state,
            renderer,
            texture_id,
        }
    }

    /// Width of one character at scale 1, in world units.
    pub fn character_width(&self) -> f32 {
        self.renderer.new_scene().character_width()
    }

    /// Centres the camera on `minimum`..`maximum` and zooms to fit them.
    pub fn frame_bounds(
        &mut self,
        minimum: Vec2,
        maximum: Vec2,
        size_points: ScreenVec,
    ) {
        let size = (maximum - minimum).max(Vec2::ONE);
        let fit = (size_points.x / size.x).min(size_points.y / size.y);
        self.camera.centre = (minimum + maximum) / 2.0;
        self.camera.pixels_per_unit =
            (fit * 0.9).clamp(MIN_PIXELS_PER_UNIT, MAX_PIXELS_PER_UNIT);
    }

    pub fn show(&mut self, ui: &mut egui::Ui, glyphs: &[Glyph]) -> CanvasView {
        let (rect, response) =
            ui.allocate_exact_size(ui.available_size(), Sense::click_and_drag());
        let pixels_per_point = ui.pixels_per_point();
        let mut view = CanvasView {
            response,
            rect,
            pixels_per_point,
            camera: self.camera,
        };
        self.pan_and_zoom(ui, &view);
        view.camera = self.camera;
        self.render(view.size_pixels(), glyphs);
        let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
        ui.painter()
            .image(self.texture_id, rect, uv, egui::Color32::WHITE);
        view
    }

    fn pan_and_zoom(&mut self, ui: &egui::Ui, view: &CanvasView) {
        let response = &view.response;
        let panning = response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle);
        if panning {
            let delta = response.drag_delta() * view.pixels_per_point
                / self.camera.pixels_per_unit;
            self.camera.centre -= Vec2::new(delta.x, -delta.y);
        }
        let Some(pointer) = response.hover_pos() else {
            return;
        };
        let scroll = ui.input(|input| input.smooth_scroll_delta.y);
        if scroll != 0.0 {
            self.zoom_at(
                view.screen_to_world(pointer),
                (scroll * ZOOM_PER_SCROLL_POINT).exp(),
            );
        }
    }

    /// Zooms by `factor`, keeping the world point under the pointer still.
    fn zoom_at(&mut self, anchor: Vec2, factor: f32) {
        let zoomed = (self.camera.pixels_per_unit * factor)
            .clamp(MIN_PIXELS_PER_UNIT, MAX_PIXELS_PER_UNIT);
        let applied = zoomed / self.camera.pixels_per_unit;
        self.camera.centre = anchor - (anchor - self.camera.centre) / applied;
        self.camera.pixels_per_unit = zoomed;
    }

    fn render(&mut self, size: [u32; 2], glyphs: &[Glyph]) {
        let state = &self.render_state;
        if size != self.renderer.size() {
            self.renderer.resize(&state.device, size);
            state
                .renderer
                .write()
                .update_egui_texture_from_wgpu_texture(
                    &state.device,
                    self.renderer.encoded_view(),
                    FilterMode::Linear,
                    self.texture_id,
                );
        }
        let mut scene = self.renderer.new_scene();
        scene.camera = self.camera;
        for &glyph in glyphs {
            scene.push(glyph);
        }
        self.renderer.render(&state.device, &state.queue, &scene);
    }
}

impl CanvasView {
    fn size_pixels(&self) -> [u32; 2] {
        let size = self.rect.size() * self.pixels_per_point;
        [size.x.round() as u32, size.y.round() as u32]
    }

    pub fn screen_to_world(&self, position: Pos2) -> Vec2 {
        let pixel = (position - self.rect.min) * self.pixels_per_point;
        self.camera
            .screen_to_world(Vec2::new(pixel.x, pixel.y), self.size_pixels())
    }

    pub fn world_to_screen(&self, world: Vec2) -> Pos2 {
        let from_centre = (world - self.camera.centre) * self.camera.pixels_per_unit;
        let half_size = self.rect.size() / 2.0;
        let offset =
            ScreenVec::new(from_centre.x, -from_centre.y) / self.pixels_per_point;
        self.rect.min + half_size + offset
    }

    /// World units to screen points.
    pub fn world_length(&self, length: f32) -> f32 {
        length * self.camera.pixels_per_unit / self.pixels_per_point
    }

    pub fn pointer_world(&self) -> Option<Vec2> {
        self.response
            .hover_pos()
            .map(|position| self.screen_to_world(position))
    }
}
