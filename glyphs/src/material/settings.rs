use glam::{Vec2, Vec3, Vec4};

use crate::glyph::CellSize;

/// Values a shader reads. Derive it, do not write it by hand:
///
/// ```
/// use bevy::math::Vec3;
/// use glyphs::Settings;
///
/// #[derive(Settings)]
/// struct Scales {
///     rim: Vec3,
///     per_metre: f32,
/// }
/// ```
///
/// The shader then has `struct Settings { rim: vec3f, per_metre: f32 }`.
pub trait Settings {
    /// How many 32-bit words `write` appends.
    const WORDS: usize;

    /// The WGSL `struct Settings`, and `fn load_settings(at: u32) -> Settings`
    /// that reads it from the global `array<u32>` called `settings_words`.
    fn wgsl() -> String;

    fn write(&self, words: &mut Vec<u32>);
}

/// A type that can be a field of a `Settings` struct.
pub trait Field {
    const WGSL_TYPE: &'static str;
    const WORDS: usize;

    /// A WGSL expression that reads the value `offset` words after `at`.
    fn wgsl_read(offset: usize) -> String;

    fn write(&self, words: &mut Vec<u32>);
}

fn read_float(offset: usize) -> String {
    format!("bitcast<f32>(settings_words[at + {offset}u])")
}

fn read_vector(name: &str, size: usize, offset: usize) -> String {
    let parts: Vec<String> = (offset..offset + size).map(read_float).collect();
    format!("{name}({})", parts.join(", "))
}

impl Field for f32 {
    const WGSL_TYPE: &'static str = "f32";
    const WORDS: usize = 1;

    fn wgsl_read(offset: usize) -> String {
        read_float(offset)
    }

    fn write(&self, words: &mut Vec<u32>) {
        words.push(self.to_bits());
    }
}

impl Field for bool {
    const WGSL_TYPE: &'static str = "bool";
    const WORDS: usize = 1;

    fn wgsl_read(offset: usize) -> String {
        format!("settings_words[at + {offset}u] != 0u")
    }

    fn write(&self, words: &mut Vec<u32>) {
        words.push(u32::from(*self));
    }
}

impl Field for u32 {
    const WGSL_TYPE: &'static str = "u32";
    const WORDS: usize = 1;

    fn wgsl_read(offset: usize) -> String {
        format!("settings_words[at + {offset}u]")
    }

    fn write(&self, words: &mut Vec<u32>) {
        words.push(*self);
    }
}

/// WGSL reads a size as its place in `CellSize::ALL`.
impl Field for CellSize {
    const WGSL_TYPE: &'static str = "u32";
    const WORDS: usize = 1;

    fn wgsl_read(offset: usize) -> String {
        u32::wgsl_read(offset)
    }

    fn write(&self, words: &mut Vec<u32>) {
        words.push(self.index() as u32);
    }
}

macro_rules! vector_field {
    ($vector:ty, $wgsl:literal, $size:literal) => {
        impl Field for $vector {
            const WGSL_TYPE: &'static str = $wgsl;
            const WORDS: usize = $size;

            fn wgsl_read(offset: usize) -> String {
                read_vector($wgsl, $size, offset)
            }

            fn write(&self, words: &mut Vec<u32>) {
                words.extend(self.to_array().map(f32::to_bits));
            }
        }
    };
}

vector_field!(Vec2, "vec2f", 2);
vector_field!(Vec3, "vec3f", 3);
vector_field!(Vec4, "vec4f", 4);

/// One field as the derive macro sees it. Not for hand-written code.
#[doc(hidden)]
pub struct FieldInfo {
    pub name: &'static str,
    pub wgsl_type: &'static str,
    pub words: usize,
    pub read: fn(usize) -> String,
}

/// Builds the WGSL for a derived `Settings`. Not for hand-written code.
#[doc(hidden)]
pub fn settings_wgsl(fields: &[FieldInfo]) -> String {
    let members = member_lines(fields);
    let reads = read_lines(fields);
    format!(
        "struct Settings {{\n{members}}}\n\n\
         fn load_settings(at: u32) -> Settings {{\n    return Settings(\n{reads}    );\n}}\n"
    )
}

fn member_lines(fields: &[FieldInfo]) -> String {
    if fields.is_empty() {
        // WGSL does not allow a struct without members.
        return "    unused: u32,\n".to_string();
    }
    let line =
        |field: &FieldInfo| format!("    {}: {},\n", field.name, field.wgsl_type);
    fields.iter().map(line).collect()
}

fn read_lines(fields: &[FieldInfo]) -> String {
    if fields.is_empty() {
        return "        0u,\n".to_string();
    }
    let offsets = fields.iter().scan(0, |offset, field| {
        let start = *offset;
        *offset += field.words;
        Some((field, start))
    });
    offsets
        .map(|(field, start)| format!("        {},\n", (field.read)(start)))
        .collect()
}
