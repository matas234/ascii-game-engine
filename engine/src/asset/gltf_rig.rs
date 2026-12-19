use std::collections::{BTreeMap, HashMap};

use glam::Mat4;
use gltf::animation::Interpolation;
use gltf::animation::util::ReadOutputs;

use super::{AssetError, Clip, GltfFile, Joint, JointPose, Key, Rig, Track, axes};

/// A rig and how to get from a skin's joint numbers to the rig's.
pub struct SkinRig {
    pub rig: Rig,
    pub joints: Vec<u8>,
}

/// The rig keeps parents before children, which glTF does not promise, so
/// joints may move. Clips of the file that do not move this skin are dropped.
pub fn skin_rig(file: &GltfFile, skin: gltf::Skin) -> Result<SkinRig, AssetError> {
    let nodes: Vec<usize> = skin.joints().map(|joint| joint.index()).collect();
    if nodes.len() > 256 {
        return Err(AssetError::TooManyJoints { count: nodes.len() });
    }
    let order = parents_first(file, &nodes);
    let new_index: HashMap<usize, usize> = order
        .iter()
        .enumerate()
        .map(|(new, &old)| (nodes[old], new))
        .collect();
    let joints = build_joints(file, &skin, &nodes, &order, &new_index);
    let clips = build_clips(file, &new_index);
    let mut remap = vec![0u8; nodes.len()];
    order
        .iter()
        .enumerate()
        .for_each(|(new, &old)| remap[old] = new as u8);
    Ok(SkinRig {
        rig: Rig::new(joints, clips)?,
        joints: remap,
    })
}

/// Positions in `nodes`, shallowest first. The sort keeps the file's order
/// among equals.
fn parents_first(file: &GltfFile, nodes: &[usize]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&at| joint_depth(file, nodes, nodes[at]));
    order
}

fn joint_depth(file: &GltfFile, joint_nodes: &[usize], node: usize) -> usize {
    let ancestors = std::iter::successors(file.parent(node), |&at| file.parent(at));
    ancestors.filter(|at| joint_nodes.contains(at)).count()
}

fn build_joints(
    file: &GltfFile,
    skin: &gltf::Skin,
    nodes: &[usize],
    order: &[usize],
    new_index: &HashMap<usize, usize>,
) -> Vec<Joint> {
    let inverse_binds = read_inverse_binds(file, skin);
    order
        .iter()
        .map(|&old| {
            let node = nodes[old];
            let parent = nearest_joint_parent(file, node, new_index);
            Joint {
                name: node_name(skin, old),
                parent,
                inverse_bind: inverse_binds.get(old).copied().unwrap_or(Mat4::IDENTITY),
                rest: rest_pose(file, node, parent.is_some()),
            }
        })
        .collect()
}

fn node_name(skin: &gltf::Skin, position: usize) -> String {
    let node = skin.joints().nth(position);
    let name = node.as_ref().and_then(|node| node.name());
    name.map_or_else(|| format!("joint{position}"), str::to_string)
}

fn nearest_joint_parent(
    file: &GltfFile,
    node: usize,
    new_index: &HashMap<usize, usize>,
) -> Option<usize> {
    let mut ancestors = std::iter::successors(file.parent(node), |&at| file.parent(at));
    ancestors.find_map(|at| new_index.get(&at).copied())
}

/// A root joint also carries the transform of the plain nodes above it, which
/// the skin's inverse binds expect.
fn rest_pose(file: &GltfFile, node: usize, has_joint_parent: bool) -> JointPose {
    let matrix = if has_joint_parent {
        file.local(node)
    } else {
        file.world(node)
    };
    let (scale, rotation, translation) = matrix.to_scale_rotation_translation();
    JointPose {
        translation,
        rotation,
        scale,
    }
}

fn read_inverse_binds(file: &GltfFile, skin: &gltf::Skin) -> Vec<Mat4> {
    let reader = skin.reader(|buffer| file.buffer(buffer));
    let binds = reader.read_inverse_bind_matrices();
    let convert = |m: [[f32; 4]; 4]| axes::matrix(Mat4::from_cols_array_2d(&m));
    binds
        .map(|binds| binds.map(convert).collect())
        .unwrap_or_default()
}

fn build_clips(file: &GltfFile, new_index: &HashMap<usize, usize>) -> Vec<Clip> {
    let clips = file
        .document
        .animations()
        .enumerate()
        .map(|(at, animation)| {
            let tracks = build_tracks(file, &animation, new_index);
            let seconds = tracks.iter().map(track_seconds).fold(0.0, f32::max);
            let name = animation
                .name()
                .map_or_else(|| format!("clip{at}"), str::to_string);
            Clip {
                name,
                seconds,
                tracks,
            }
        });
    clips.filter(|clip| !clip.tracks.is_empty()).collect()
}

fn build_tracks(
    file: &GltfFile,
    animation: &gltf::Animation,
    new_index: &HashMap<usize, usize>,
) -> Vec<Track> {
    let mut tracks: BTreeMap<usize, Track> = BTreeMap::new();
    for channel in animation.channels() {
        let Some(&joint) = new_index.get(&channel.target().node().index()) else {
            continue;
        };
        let track = tracks.entry(joint).or_insert_with(|| Track {
            joint,
            ..Track::default()
        });
        read_channel(file, &channel, track);
    }
    tracks.into_values().collect()
}

fn read_channel(
    file: &GltfFile,
    channel: &gltf::animation::Channel,
    track: &mut Track,
) {
    let reader = channel.reader(|buffer| file.buffer(buffer));
    let (Some(times), Some(outputs)) = (reader.read_inputs(), reader.read_outputs())
    else {
        return;
    };
    let times: Vec<f32> = times.collect();
    let spline = channel.sampler().interpolation() == Interpolation::CubicSpline;
    store_outputs(track, &times, outputs, spline);
}

fn store_outputs(track: &mut Track, times: &[f32], outputs: ReadOutputs, spline: bool) {
    match outputs {
        ReadOutputs::Translations(values) => {
            track.translations = keys(times, values.map(axes::point), spline)
        }
        ReadOutputs::Rotations(values) => {
            track.rotations = keys(times, values.into_f32().map(axes::rotation), spline)
        }
        ReadOutputs::Scales(values) => {
            track.scales = keys(times, values.map(axes::scale), spline)
        }
        ReadOutputs::MorphTargetWeights(_) => {}
    }
}

/// Cubic spline outputs hold an in tangent, a value and an out tangent per
/// key. Only the value is kept, and step keys are read as linear.
fn keys<T>(
    times: &[f32],
    values: impl Iterator<Item = T>,
    spline: bool,
) -> Vec<Key<T>> {
    let stride = if spline { 3 } else { 1 };
    let values = values.skip(usize::from(spline)).step_by(stride);
    times
        .iter()
        .zip(values)
        .map(|(&seconds, value)| Key { seconds, value })
        .collect()
}

fn track_seconds(track: &Track) -> f32 {
    let translations = track.translations.last().map(|key| key.seconds);
    let rotations = track.rotations.last().map(|key| key.seconds);
    let scales = track.scales.last().map(|key| key.seconds);
    [translations, rotations, scales]
        .into_iter()
        .flatten()
        .fold(0.0, f32::max)
}
