use std::sync::Arc;

use glam::{Vec3, Vec4};

use crate::camera::Camera;
use crate::glyph::Glyph;

/// A triangle that hides the glyphs behind it and is never drawn.
pub type Occluder = [Vec3; 3];

/// What to draw this frame. The engine clears the glyphs and the moving
/// occluders before each draw, and keeps the still occluders.
pub struct Scene {
    pub camera: Camera,
    glyphs: Vec<Glyph>,
    still_occluders: Arc<[Occluder]>,
    occluders: Vec<Occluder>,
    character_width: f32,
    screen_size: [u32; 2],
}

impl Scene {
    pub(crate) fn new(character_width: f32, screen_size: [u32; 2]) -> Self {
        Self {
            camera: Camera::default(),
            glyphs: Vec::new(),
            still_occluders: Arc::from([]),
            occluders: Vec::new(),
            character_width,
            screen_size,
        }
    }

    pub fn push(&mut self, glyph: Glyph) {
        self.glyphs.push(glyph);
    }

    /// Triangles that stay put, such as a level's ground and walls. The
    /// renderer uploads them again only when given a different `Arc`.
    pub fn set_still_occluders(&mut self, triangles: Arc<[Occluder]>) {
        self.still_occluders = triangles;
    }

    /// Triangles that hide glyphs this frame only, such as a walking model.
    pub fn push_occluders(&mut self, triangles: impl IntoIterator<Item = Occluder>) {
        self.occluders.extend(triangles);
    }

    /// Lays text out left to right. `start` is the centre of the first character.
    pub fn push_text(&mut self, text: &str, start: Vec3, scale: f32, colour: Vec4) {
        let step = Vec3::X * self.character_width * scale;
        for (column, character) in text.chars().enumerate() {
            let position = start + step * column as f32;
            let mut glyph = Glyph::new(character, position, colour);
            glyph.scale = scale;
            self.push_visible(glyph);
        }
    }

    /// Width of one character at scale 1, in world units.
    pub fn character_width(&self) -> f32 {
        self.character_width
    }

    /// The size of what the frame is drawn into, in pixels.
    pub fn screen_size(&self) -> [u32; 2] {
        self.screen_size
    }

    pub(crate) fn resize(&mut self, screen_size: [u32; 2]) {
        self.screen_size = screen_size;
    }

    pub(crate) fn glyphs(&self) -> &[Glyph] {
        &self.glyphs
    }

    pub(crate) fn still_occluders(&self) -> &Arc<[Occluder]> {
        &self.still_occluders
    }

    pub(crate) fn occluders(&self) -> &[Occluder] {
        &self.occluders
    }

    pub(crate) fn clear(&mut self) {
        self.glyphs.clear();
        self.occluders.clear();
    }

    fn push_visible(&mut self, glyph: Glyph) {
        if !glyph.character.is_whitespace() {
            self.glyphs.push(glyph);
        }
    }
}
