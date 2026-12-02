use engine::glam::{Mat4, Quat, Vec3};

/// The bones of a glTF skin and every node above them, which a pose moves.
pub struct Skeleton {
    nodes: Vec<Node>,
    /// Node indices, parents before their children.
    order: Vec<usize>,
    joints: Vec<usize>,
    inverse_binds: Vec<Mat4>,
}

struct Node {
    parent: Option<usize>,
    rest: Transform,
}

#[derive(Clone, Copy, Debug)]
struct Transform {
    translation: Vec3,
    rotation: Quat,
    scale: Vec3,
}

impl Transform {
    fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(
            self.scale,
            self.rotation,
            self.translation,
        )
    }
}

/// A named clip that moves nodes over time, such as a walk cycle.
pub struct Animation {
    pub name: String,
    /// Seconds.
    pub duration: f32,
    channels: Vec<Channel>,
}

struct Channel {
    node: usize,
    /// Seconds, rising.
    times: Vec<f32>,
    values: Keys,
}

enum Keys {
    Translations(Vec<Vec3>),
    Rotations(Vec<Quat>),
    Scales(Vec<Vec3>),
}

impl Skeleton {
    pub fn read(
        document: &gltf::Document,
        skin: &gltf::Skin,
        buffers: &[gltf::buffer::Data],
    ) -> Self {
        let mut nodes: Vec<Node> = document.nodes().map(rest_node).collect();
        for node in document.nodes() {
            for child in node.children() {
                nodes[child.index()].parent = Some(node.index());
            }
        }
        let joints: Vec<usize> = skin.joints().map(|joint| joint.index()).collect();
        let reader = skin.reader(|buffer| Some(&buffers[buffer.index()]));
        let inverse_binds = match reader.read_inverse_bind_matrices() {
            Some(matrices) => matrices
                .map(|matrix| Mat4::from_cols_array_2d(&matrix))
                .collect(),
            None => vec![Mat4::IDENTITY; joints.len()],
        };
        Self {
            order: parents_first(&nodes),
            nodes,
            joints,
            inverse_binds,
        }
    }

    /// For each joint, the matrix that moves a vertex from where the mesh
    /// was bound to where the animation puts it at `time`, or to the rest
    /// pose without an animation.
    pub fn joint_matrices(
        &self,
        animation: Option<&Animation>,
        time: f32,
    ) -> Vec<Mat4> {
        let mut locals: Vec<Transform> =
            self.nodes.iter().map(|node| node.rest).collect();
        if let Some(animation) = animation {
            animation.pose(&mut locals, time);
        }
        let mut globals = vec![Mat4::IDENTITY; self.nodes.len()];
        for &index in &self.order {
            let parent = self.nodes[index]
                .parent
                .map_or(Mat4::IDENTITY, |parent| globals[parent]);
            globals[index] = parent * locals[index].matrix();
        }
        self.joints
            .iter()
            .zip(&self.inverse_binds)
            .map(|(&joint, inverse_bind)| globals[joint] * *inverse_bind)
            .collect()
    }
}

fn rest_node(node: gltf::Node) -> Node {
    let (translation, rotation, scale) = node.transform().decomposed();
    Node {
        parent: None,
        rest: Transform {
            translation: Vec3::from(translation),
            rotation: Quat::from_array(rotation),
            scale: Vec3::from(scale),
        },
    }
}

fn parents_first(nodes: &[Node]) -> Vec<usize> {
    let depth = |mut index: usize| {
        let mut depth = 0;
        while let Some(parent) = nodes[index].parent {
            index = parent;
            depth += 1;
        }
        depth
    };
    let mut order: Vec<usize> = (0..nodes.len()).collect();
    order.sort_by_key(|&index| depth(index));
    order
}

impl Animation {
    pub fn read_all(
        document: &gltf::Document,
        buffers: &[gltf::buffer::Data],
    ) -> Vec<Self> {
        document
            .animations()
            .map(|animation| Self::read(&animation, buffers))
            .collect()
    }

    fn read(animation: &gltf::Animation, buffers: &[gltf::buffer::Data]) -> Self {
        let channels: Vec<Channel> = animation
            .channels()
            .filter_map(|channel| read_channel(&channel, buffers))
            .collect();
        let duration = channels
            .iter()
            .filter_map(|channel| channel.times.last().copied())
            .fold(0.0, f32::max);
        Self {
            name: animation.name().unwrap_or_default().to_owned(),
            duration,
            channels,
        }
    }

    fn pose(&self, locals: &mut [Transform], time: f32) {
        for channel in &self.channels {
            let (from, to, blend) = keys_around(&channel.times, time);
            let local = &mut locals[channel.node];
            match &channel.values {
                Keys::Translations(keys) => {
                    local.translation = keys[from].lerp(keys[to], blend);
                }
                Keys::Rotations(keys) => {
                    local.rotation = keys[from].slerp(keys[to], blend);
                }
                Keys::Scales(keys) => local.scale = keys[from].lerp(keys[to], blend),
            }
        }
    }
}

fn read_channel(
    channel: &gltf::animation::Channel,
    buffers: &[gltf::buffer::Data],
) -> Option<Channel> {
    use gltf::animation::util::ReadOutputs;
    let reader = channel.reader(|buffer| Some(&buffers[buffer.index()]));
    let times: Vec<f32> = reader.read_inputs()?.collect();
    let values = match reader.read_outputs()? {
        ReadOutputs::Translations(keys) => {
            Keys::Translations(keys.map(Vec3::from).collect())
        }
        ReadOutputs::Rotations(keys) => {
            Keys::Rotations(keys.into_f32().map(Quat::from_array).collect())
        }
        ReadOutputs::Scales(keys) => Keys::Scales(keys.map(Vec3::from).collect()),
        ReadOutputs::MorphTargetWeights(_) => return None,
    };
    let values = match channel.sampler().interpolation() {
        // A cubic spline stores an in-tangent, a value and an out-tangent per
        // key. Only the values are kept and the curve is drawn as straight
        // lines between them.
        gltf::animation::Interpolation::CubicSpline => values.every_third_from(1),
        _ => values,
    };
    Some(Channel {
        node: channel.target().node().index(),
        times,
        values,
    })
}

impl Keys {
    fn every_third_from(self, first: usize) -> Self {
        fn pick<T: Copy>(keys: Vec<T>, first: usize) -> Vec<T> {
            keys.into_iter().skip(first).step_by(3).collect()
        }
        match self {
            Keys::Translations(keys) => Keys::Translations(pick(keys, first)),
            Keys::Rotations(keys) => Keys::Rotations(pick(keys, first)),
            Keys::Scales(keys) => Keys::Scales(pick(keys, first)),
        }
    }
}

/// The keys on either side of `time` and how far it is from the first to the
/// second, 0 to 1. Before the first key or after the last, both are that key.
fn keys_around(times: &[f32], time: f32) -> (usize, usize, f32) {
    let after = times.partition_point(|&key| key <= time);
    if after == 0 {
        return (0, 0, 0.0);
    }
    if after == times.len() {
        return (after - 1, after - 1, 0.0);
    }
    let (start, end) = (times[after - 1], times[after]);
    (after - 1, after, (time - start) / (end - start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_around_a_time_blend_between_neighbours() {
        let times = [0.0, 1.0, 3.0];
        assert_eq!(keys_around(&times, -1.0), (0, 0, 0.0));
        assert_eq!(keys_around(&times, 0.5), (0, 1, 0.5));
        assert_eq!(keys_around(&times, 2.0), (1, 2, 0.5));
        assert_eq!(keys_around(&times, 9.0), (2, 2, 0.0));
    }

    #[test]
    fn children_come_after_their_parents() {
        let node = |parent| Node {
            parent,
            rest: Transform {
                translation: Vec3::ZERO,
                rotation: Quat::IDENTITY,
                scale: Vec3::ONE,
            },
        };
        let nodes = [node(Some(2)), node(None), node(Some(1))];
        assert_eq!(parents_first(&nodes), vec![1, 2, 0]);
    }
}
