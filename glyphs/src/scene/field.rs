use bevy::prelude::Resource;
use glam::{Vec2, Vec4};
use slotmap::SlotMap;

use crate::material::{Field, GlyphShader, Settings};

slotmap::new_key_type! {
    /// Names a field.
    pub struct FieldKey;
}

/// A rectangle on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub lowest: Vec2,
    pub highest: Vec2,
}

impl Area {
    pub fn around(centre: Vec2, size: Vec2) -> Self {
        Self {
            lowest: centre - size / 2.0,
            highest: centre + size / 2.0,
        }
    }
}

/// How a field changes: WGSL with a function
/// `step(at: vec2i, here: vec4f, settings: Settings) -> vec4f`, run for every cell
/// at a fixed rate. `neighbour(at, offset)` reads the cells around it.
pub trait FieldRule: Settings + Send + Sync + 'static {
    const SHADER: GlyphShader;

    /// How many times it runs in each update.
    fn steps_per_update(&self) -> u32 {
        1
    }
}

/// Names a field to the shaders that read it. It can be a material's setting, and
/// WGSL reads the field with `field(settings.ripples, position.xy)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FieldId {
    pub(crate) key: FieldKey,
    pub(crate) layer: u32,
}

impl Field for FieldId {
    const WGSL_TYPE: &'static str = "u32";
    const WORDS: usize = 1;

    fn wgsl_read(offset: usize) -> String {
        u32::wgsl_read(offset)
    }

    fn write(&self, words: &mut Vec<u32>) {
        words.push(self.layer);
    }
}

/// Something that touches a field, such as a foot in water. `value` is blended in
/// over the disc, fully at its middle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stamp {
    pub position: Vec2,
    pub radius: f32,
    pub value: Vec4,
}

pub(crate) struct StoredField {
    pub layer: u32,
    pub area: Area,
    pub shader: GlyphShader,
    pub settings_wgsl: String,
    pub settings: Vec<u32>,
    pub steps_per_update: u32,
    pub stamps: Vec<Stamp>,
    pub pending_steps: u32,
}

/// 2D simulations on the GPU that materials read and games stir: waves on water,
/// grass that has been stepped on, footprints in snow.
#[derive(Default, Resource)]
pub struct Fields {
    fields: SlotMap<FieldKey, StoredField>,
    were_shown: bool,
}

/// Cells along each side of a field.
pub const FIELD_CELLS: u32 = 256;
/// How many fields a world can have.
pub const MOST_FIELDS: u32 = 16;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("a world can have at most {MOST_FIELDS} fields")]
pub struct TooManyFields;

impl Fields {
    pub fn add<R: FieldRule>(
        &mut self,
        area: Area,
        rule: R,
    ) -> Result<FieldId, TooManyFields> {
        let is_free = |layer: &u32| self.iter().all(|(_, field)| field.layer != *layer);
        let layer = (0..MOST_FIELDS).find(is_free).ok_or(TooManyFields)?;
        let mut settings = Vec::with_capacity(R::WORDS);
        rule.write(&mut settings);
        let key = self.fields.insert(StoredField {
            layer,
            area,
            shader: R::SHADER,
            settings_wgsl: R::wgsl(),
            settings,
            steps_per_update: rule.steps_per_update(),
            stamps: Vec::new(),
            pending_steps: 0,
        });
        Ok(FieldId { key, layer })
    }

    /// Touches a field. Nothing happens if the field was removed.
    pub fn stamp(&mut self, id: FieldId, stamp: Stamp) {
        if let Some(field) = self.fields.get_mut(id.key) {
            field.stamps.push(stamp);
        }
    }

    pub fn remove(&mut self, id: FieldId) {
        self.fields.remove(id.key);
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (FieldKey, &StoredField)> {
        self.fields.iter()
    }

    pub(crate) fn begin_tick(&mut self) {
        self.fields
            .values_mut()
            .for_each(|field| field.pending_steps += field.steps_per_update);
    }

    /// The frame is about to be drawn, so its stamps and steps are spent.
    pub(crate) fn mark_shown(&mut self) {
        self.were_shown = true;
    }

    /// Forgets stamps and steps that a frame has drawn. What systems add before the
    /// first frame stays.
    pub(crate) fn forget_shown(&mut self) {
        if !std::mem::take(&mut self.were_shown) {
            return;
        }
        self.fields.values_mut().for_each(|field| {
            field.stamps.clear();
            field.pending_steps = 0;
        });
    }
}
