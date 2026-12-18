use glam::{Vec2, Vec3, Vec4};

/// Values a shader reads. Derive it, do not write it by hand:
///
/// ```
/// use engine::{Settings, glam::Vec3};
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
