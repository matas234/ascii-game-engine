//! Builds small glTF files for tests.

use std::path::PathBuf;

/// A triangle at glTF positions (1,2,3), (2,2,3), (1,3,3), as one buffer.
pub fn triangle_buffer() -> Vec<u8> {
    let corners = [[1.0f32, 2.0, 3.0], [2.0, 2.0, 3.0], [1.0, 3.0, 3.0]];
    corners
        .iter()
        .flatten()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

pub fn triangle_json(nodes: &str, roots: &str) -> String {
    format!(
        r#"{{
        "asset": {{"version": "2.0"}},
        "scene": 0,
        "scenes": [{{"nodes": {roots}}}],
        "nodes": {nodes},
        "meshes": [{{"primitives": [{{
            "attributes": {{"POSITION": 0}}, "material": 0}}]}}],
        "materials": [{{"name": "Stone.001",
            "pbrMetallicRoughness": {{"baseColorFactor": [0.5, 1, 1, 1]}}}}],
        "accessors": [{{"bufferView": 0, "componentType": 5126, "count": 3,
            "type": "VEC3", "min": [1, 2, 3], "max": [2, 3, 3]}}],
        "bufferViews": [{{"buffer": 0, "byteLength": 36}}],
        "buffers": [{{"byteLength": 36}}]
    }}"#
    )
}

/// Writes a `.glb` into a folder of its own and gives its path.
pub fn write_glb(name: &str, json: &str, binary: &[u8]) -> PathBuf {
    let folder = std::env::temp_dir().join("engine_asset_tests").join(name);
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(format!("{name}.glb"));
    std::fs::write(&path, glb_bytes(json, binary)).unwrap();
    path
}

fn glb_bytes(json: &str, binary: &[u8]) -> Vec<u8> {
    let json = padded(json.as_bytes(), b' ');
    let binary = padded(binary, 0);
    let total = 12 + 8 + json.len() + 8 + binary.len();
    let mut bytes = b"glTF".to_vec();
    bytes.extend(2u32.to_le_bytes());
    bytes.extend((total as u32).to_le_bytes());
    bytes.extend((json.len() as u32).to_le_bytes());
    bytes.extend(b"JSON");
    bytes.extend(json);
    bytes.extend((binary.len() as u32).to_le_bytes());
    bytes.extend(b"BIN\0");
    bytes.extend(binary);
    bytes
}

fn padded(bytes: &[u8], fill: u8) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    bytes.resize(bytes.len().next_multiple_of(4), fill);
    bytes
}
