use glam::Vec3;

use super::Model;
use super::blender::find_blender;
use crate::scene::Level;

const MAKE_SCENE: &str = r#"
import bpy
bpy.ops.wm.read_factory_settings(use_empty=True)
bpy.ops.mesh.primitive_cube_add(size=2, location=(1, 2, 3))
bpy.ops.object.empty_add(location=(4, 5, 6))
empty = bpy.context.active_object
empty.name = "spawn"
empty["power"] = 3.0
bpy.ops.wm.save_as_mainfile(filepath=sys.argv[-1])
"#;

fn make_blend(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join("engine_asset_tests").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("tiny.blend");
    let script = format!("import sys\n{MAKE_SCENE}");
    let status = std::process::Command::new(find_blender().unwrap())
        .args([
            "--background",
            "--factory-startup",
            "--python-exit-code",
            "1",
        ])
        .args(["--python-expr", &script, "--"])
        .arg(&path)
        .status()
        .unwrap();
    assert!(status.success());
    path
}

#[test]
#[ignore = "needs Blender"]
fn blend_model_keeps_blender_coordinates() {
    let model = Model::load(make_blend("blend_model")).unwrap();
    let points = model.parts().iter().flat_map(|part| &part.vertices);
    let low = points.clone().fold(Vec3::MAX, |low, v| low.min(v.position));
    let high = points.fold(Vec3::MIN, |high, v| high.max(v.position));
    assert!((low - Vec3::new(0.0, 1.0, 2.0)).length() < 1e-4, "{low}");
    assert!((high - Vec3::new(2.0, 3.0, 4.0)).length() < 1e-4, "{high}");
}

#[test]
#[ignore = "needs Blender"]
fn blend_level_has_marker_with_properties() {
    let level = Level::load(make_blend("blend_level")).unwrap();
    let marker = level.marker("spawn").unwrap();
    assert!((marker.transform.position - Vec3::new(4.0, 5.0, 6.0)).length() < 1e-4);
    assert_eq!(marker.properties.number("power"), Ok(3.0));
    assert!(level.piece("Cube").is_some());
}
