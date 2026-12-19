use glam::{Mat4, Vec3};

use super::test_glb::{triangle_buffer, triangle_json, write_glb};
use super::{AssetError, Level, Model, Part};
use crate::scene::Transform;

const NODES: &str = r##"[
    {"name": "Rock", "mesh": 0, "translation": [1, 2, 3]},
    {"name": "Rock.big", "mesh": 0, "scale": [2, 2, 2]},
    {"name": "Rock.flat", "mesh": 0, "scale": [1, 3, 1]},
    {"name": "spawn.1", "translation": [4, 5, 6],
     "extras": {"power": 2, "tint": "#ff0000"}}
]"##;

fn level_file(name: &str) -> std::path::PathBuf {
    write_glb(
        name,
        &triangle_json(NODES, "[0, 1, 2, 3]"),
        &triangle_buffer(),
    )
}

fn positions(part: &Part) -> Vec<Vec3> {
    part.vertices.iter().map(|vertex| vertex.position).collect()
}

#[test]
fn model_comes_in_with_blender_coordinates() {
    let json = triangle_json(r#"[{"mesh": 0}]"#, "[0]");
    let path = write_glb("axes", &json, &triangle_buffer());
    let model = Model::load(path).unwrap();
    let part = &model.parts()[0];
    assert_eq!(part.material, "Stone");
    assert_eq!(part.vertices[0].position, Vec3::new(1.0, -3.0, 2.0));
    assert_eq!(part.vertices[1].position, Vec3::new(2.0, -3.0, 2.0));
}

#[test]
fn merged_model_has_one_part_per_material_and_baked_nodes() {
    let model = Model::load(level_file("merged")).unwrap();
    assert_eq!(model.parts().len(), 1);
    let part = &model.parts()[0];
    assert_eq!(part.vertices.len(), 9);
    assert_eq!(part.indices.len(), 9);
    assert_eq!(part.vertices[3].position, Vec3::new(2.0, -6.0, 4.0));
}

#[test]
fn colour_is_base_colour_and_normals_are_computed() {
    let model = Model::load(level_file("colour")).unwrap();
    let vertex = model.parts()[0].vertices[0];
    assert_eq!(vertex.colour, Vec3::new(0.5, 1.0, 1.0));
    assert!((vertex.normal.length() - 1.0).abs() < 1e-5);
}

#[test]
fn level_shares_models_and_bakes_uneven_scale() {
    let level = Level::load(level_file("level")).unwrap();
    assert_eq!(level.objects.len(), 3);
    assert_eq!(level.models.len(), 2);
    assert_eq!(level.objects[0].model, level.objects[1].model);
    assert_ne!(level.objects[0].model, level.objects[2].model);
    let position = level.objects[0].transform.position;
    assert_eq!(position, Vec3::new(1.0, -3.0, 2.0));
    assert!((level.objects[1].transform.scale - 2.0).abs() < 1e-5);
}

#[test]
fn level_markers_carry_typed_properties() {
    let level = Level::load(level_file("markers")).unwrap();
    let marker = level.marker("spawn.1").unwrap();
    assert_eq!(marker.transform.position, Vec3::new(4.0, -6.0, 5.0));
    assert_eq!(marker.properties.number("power"), Ok(2.0));
    assert_eq!(marker.properties.colour("tint"), Ok(Vec3::X));
    assert_eq!(level.markers_named("spawn").count(), 1);
    assert!(level.marker("nothing").is_none());
}

#[test]
fn unknown_extension_is_a_typed_error() {
    let error = Model::load("model.obj").unwrap_err();
    assert!(matches!(error, AssetError::UnsupportedFormat { .. }));
}

fn fox() -> Model {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/models/fox.glb");
    Model::load(path).unwrap()
}

#[test]
fn fox_has_its_clips_and_faces_minus_y() {
    let model = fox();
    let rig = model.rig().unwrap();
    let names: Vec<&str> = rig.clip_names().collect();
    assert_eq!(names, ["Survey", "Walk", "Run"]);
    assert!(rig.seconds(rig.clip("Run").unwrap()) > 0.0);
    let points: Vec<Vec3> = model.parts().iter().flat_map(positions).collect();
    let nose = points.iter().min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    let tail = points.iter().max_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    assert!(nose.z > tail.z - 20.0, "head is not higher than the tail");
    assert!(
        points.iter().all(|point| point.z > -1.0),
        "feet are below ground"
    );
}

#[test]
fn skinning_at_the_bind_pose_returns_the_vertices() {
    let model = fox();
    let rig = model.rig().unwrap();
    let skin = rig.matrices(&rig.rest_pose());
    for vertex in model.parts().iter().flat_map(|part| &part.vertices) {
        let moved = skin_vertex(vertex.position, vertex.joints, vertex.weights, &skin);
        assert!(
            (moved - vertex.position).length() < 0.05,
            "{moved} {vertex:?}"
        );
    }
}

fn skin_vertex(
    position: Vec3,
    joints: [u8; 4],
    weights: [u8; 4],
    skin: &[glam::Affine3A],
) -> Vec3 {
    let total = weights.iter().map(|&w| f32::from(w)).sum::<f32>();
    let blended = joints.iter().zip(weights).map(|(&joint, weight)| {
        let matrix = Mat4::from(skin[usize::from(joint)]);
        matrix * (position * f32::from(weight)).extend(f32::from(weight))
    });
    blended.sum::<glam::Vec4>().truncate() / total
}

#[test]
fn fox_animation_moves_joints() {
    let model = fox();
    let rig = model.rig().unwrap();
    let run = rig.clip("Run").unwrap();
    let start = rig.pose(run, 0.0);
    let later = rig.pose(run, rig.seconds(run) * 0.3);
    assert!(start.iter().zip(&later).any(|(a, b)| a != b));
    let blended = rig.blend(&start, &later, 0.5);
    assert_eq!(blended.len(), start.len());
    assert!(rig.joint("b_Head_05").is_some());
}

#[test]
fn transform_default_is_identity() {
    assert_eq!(Transform::default().matrix(), glam::Affine3A::IDENTITY);
}

#[test]
fn uneven_scale_is_baked_on_blender_axes() {
    let level = Level::load(level_file("uneven")).unwrap();
    let object = &level.objects[2];
    let placed = level.models[object.model].parts()[0].vertices[0].position;
    let full = placed * object.transform.scale;
    assert!((full - Vec3::new(1.0, -3.0, 6.0)).length() < 1e-3, "{full}");
}

#[test]
fn fox_is_painted_by_its_texture() {
    let model = fox();
    let texture = model.parts()[0].texture.as_ref().unwrap();
    let texels = texture.texels();
    let mean = |channel: usize| {
        let total: u64 = texels.iter().map(|texel| u64::from(texel[channel])).sum();
        total / texels.len() as u64
    };
    assert!(mean(0) > mean(2) + 20, "a fox is more red than blue");
}

#[test]
fn copies_of_a_material_keep_their_own_textures() {
    let paint = |colour: [u8; 3]| {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(1, 1, image::Rgb(colour))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        png.into_inner()
    };
    let [red, blue] = [paint([255, 0, 0]), paint([0, 0, 255])];
    let json = format!(
        r#"{{
        "asset": {{"version": "2.0"}},
        "nodes": [{{"mesh": 0}}],
        "meshes": [{{"primitives": [
            {{"attributes": {{"POSITION": 0}}, "material": 0}},
            {{"attributes": {{"POSITION": 0}}, "material": 1}},
            {{"attributes": {{"POSITION": 0}}, "material": 0}}]}}],
        "materials": [
            {{"name": "Sign",
             "pbrMetallicRoughness": {{"baseColorTexture": {{"index": 0}}}}}},
            {{"name": "Sign.001",
             "pbrMetallicRoughness": {{"baseColorTexture": {{"index": 1}}}}}}],
        "textures": [{{"source": 0}}, {{"source": 1}}],
        "images": [{{"bufferView": 1, "mimeType": "image/png"}},
            {{"bufferView": 2, "mimeType": "image/png"}}],
        "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3,
            "type": "VEC3", "min": [1, 2, 3], "max": [2, 3, 3]}}],
        "bufferViews": [{{"buffer": 0, "byteLength": 36}},
            {{"buffer": 0, "byteOffset": 36, "byteLength": {}}},
            {{"buffer": 0, "byteOffset": {}, "byteLength": {}}}],
        "buffers": [{{"byteLength": {}}}]
    }}"#,
        red.len(),
        36 + red.len(),
        blue.len(),
        36 + red.len() + blue.len(),
    );
    let binary = [triangle_buffer(), red, blue].concat();
    let model = Model::load(write_glb("signs", &json, &binary)).unwrap();
    let colours = model.parts().iter().map(|part| {
        let texture = part.texture.as_ref().unwrap();
        (part.vertices.len(), texture.texels()[0])
    });
    let colours: Vec<_> = colours.collect();
    assert_eq!(colours, [(6, [255, 0, 0]), (3, [0, 0, 255])]);
}
