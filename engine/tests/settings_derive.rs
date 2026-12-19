use engine::Settings;
use engine::glam::{Vec2, Vec3, Vec4};
use engine::material::Settings as _;

#[derive(Settings)]
struct Everything {
    strength: f32,
    count: u32,
    enabled: bool,
    offset: Vec2,
    tint: Vec3,
    colour: Vec4,
}

#[derive(Settings)]
struct Empty {}

#[derive(Settings)]
struct Unit;

const EVERYTHING_WGSL: &str = "\
struct Settings {
    strength: f32,
    count: u32,
    enabled: bool,
    offset: vec2f,
    tint: vec3f,
    colour: vec4f,
}

fn load_settings(at: u32) -> Settings {
    return Settings(
        bitcast<f32>(settings_words[at + 0u]),
        settings_words[at + 1u],
        settings_words[at + 2u] != 0u,
        vec2f(bitcast<f32>(settings_words[at + 3u]), bitcast<f32>(settings_words[at + 4u])),
        vec3f(bitcast<f32>(settings_words[at + 5u]), bitcast<f32>(settings_words[at + 6u]), bitcast<f32>(settings_words[at + 7u])),
        vec4f(bitcast<f32>(settings_words[at + 8u]), bitcast<f32>(settings_words[at + 9u]), bitcast<f32>(settings_words[at + 10u]), bitcast<f32>(settings_words[at + 11u])),
    );
}
";

fn validate(wgsl: &str) {
    let source = format!(
        "@group(0) @binding(0) var<storage> settings_words: array<u32>;\n{wgsl}"
    );
    let module = naga::front::wgsl::parse_str(&source).expect("WGSL parses");
    let flags = naga::valid::ValidationFlags::all();
    let capabilities = naga::valid::Capabilities::all();
    naga::valid::Validator::new(flags, capabilities)
        .validate(&module)
        .expect("WGSL validates");
}

#[test]
fn every_field_type_has_exact_wgsl() {
    assert_eq!(Everything::wgsl(), EVERYTHING_WGSL);
    assert_eq!(Everything::WORDS, 12);
}

#[test]
fn generated_wgsl_validates() {
    validate(&Everything::wgsl());
    validate(&Empty::wgsl());
    validate(&Unit::wgsl());
}

#[test]
fn empty_structs_get_a_dummy_member() {
    assert!(Empty::wgsl().contains("unused: u32"));
    assert_eq!(Empty::WORDS, 0);
    assert_eq!(Unit::WORDS, 0);
}

#[test]
fn write_follows_field_order() {
    let settings = Everything {
        strength: 1.5,
        count: 7,
        enabled: true,
        offset: Vec2::new(2.0, 3.0),
        tint: Vec3::new(4.0, 5.0, 6.0),
        colour: Vec4::new(7.0, 8.0, 9.0, 10.0),
    };
    let mut words = Vec::new();
    settings.write(&mut words);
    let floats = [1.5, 0.0, 0.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0];
    assert_eq!(words.len(), Everything::WORDS);
    assert_eq!(words[1], 7);
    assert_eq!(words[2], 1);
    assert_eq!(f32::from_bits(words[0]), floats[0]);
    assert_eq!(f32::from_bits(words[11]), floats[11]);
}
