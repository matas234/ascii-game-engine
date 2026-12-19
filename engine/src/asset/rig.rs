use glam::{Affine3A, Mat4, Quat, Vec3};

/// A skeleton and the animations made for it.
#[derive(Clone, Debug)]
pub struct Rig {
    joints: Vec<Joint>,
    clips: Vec<Clip>,
}

#[derive(Clone, Debug)]
pub struct Joint {
    pub name: String,
    /// An earlier joint in the list.
    pub parent: Option<usize>,
    /// Takes a model-space point into the joint's space at rest.
    pub inverse_bind: Mat4,
    pub rest: JointPose,
}

/// A joint's place relative to its parent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct JointPose {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

/// An animation.
#[derive(Clone, Debug)]
pub struct Clip {
    pub name: String,
    pub seconds: f32,
    pub tracks: Vec<Track>,
}

/// One joint's movement over a clip. An empty channel keeps the rest pose.
/// Keys are sorted by time.
#[derive(Clone, Debug, Default)]
pub struct Track {
    pub joint: usize,
    pub translations: Vec<Key<Vec3>>,
    pub rotations: Vec<Key<Quat>>,
    pub scales: Vec<Key<Vec3>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Key<T> {
    pub seconds: f32,
    pub value: T,
}

/// Names one clip of the rig it came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClipId(usize);

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum RigError {
    #[error("joint `{joint}` comes before its parent")]
    ParentAfterChild { joint: String },
    #[error("clip `{clip}` moves a joint the rig does not have")]
    UnknownJoint { clip: String },
}

impl JointPose {
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    pub fn matrix(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(
            self.scale,
            self.rotation,
            self.translation,
        )
    }

    pub fn lerp(&self, other: &Self, amount: f32) -> Self {
        Self {
            translation: self.translation.lerp(other.translation, amount),
            rotation: self.rotation.slerp(other.rotation, amount),
            scale: self.scale.lerp(other.scale, amount),
        }
    }
}

impl Rig {
    pub fn new(joints: Vec<Joint>, clips: Vec<Clip>) -> Result<Self, RigError> {
        check_parents(&joints)?;
        check_tracks(&clips, joints.len())?;
        Ok(Self { joints, clips })
    }

    pub fn joints(&self) -> &[Joint] {
        &self.joints
    }

    pub fn joint(&self, name: &str) -> Option<usize> {
        self.joints.iter().position(|joint| joint.name == name)
    }

    pub fn clip(&self, name: &str) -> Option<ClipId> {
        self.clips
            .iter()
            .position(|clip| clip.name == name)
            .map(ClipId)
    }

    pub fn clip_names(&self) -> impl Iterator<Item = &str> {
        self.clips.iter().map(|clip| clip.name.as_str())
    }

    pub fn seconds(&self, clip: ClipId) -> f32 {
        self.clips.get(clip.0).map_or(0.0, |clip| clip.seconds)
    }

    pub fn rest_pose(&self) -> Vec<JointPose> {
        self.joints.iter().map(|joint| joint.rest).collect()
    }

    /// The clip at `seconds`, wrapping around its length.
    pub fn pose(&self, clip: ClipId, seconds: f32) -> Vec<JointPose> {
        self.held_pose(clip, looped_time(seconds, self.seconds(clip)))
    }

    /// The clip at `seconds`, keeping the last pose after its end.
    pub fn held_pose(&self, clip: ClipId, seconds: f32) -> Vec<JointPose> {
        let mut pose = self.rest_pose();
        let Some(clip) = self.clips.get(clip.0) else {
            return pose;
        };
        for track in &clip.tracks {
            apply_track(track, seconds, &mut pose[track.joint]);
        }
        pose
    }

    pub fn blend(
        &self,
        from: &[JointPose],
        to: &[JointPose],
        amount: f32,
    ) -> Vec<JointPose> {
        from.iter()
            .zip(to)
            .map(|(from, to)| from.lerp(to, amount))
            .collect()
    }

    /// Each joint's own transform in model space, for attaching things to it.
    pub fn model_transforms(&self, pose: &[JointPose]) -> Vec<Affine3A> {
        let mut transforms: Vec<Affine3A> = Vec::with_capacity(pose.len());
        for (joint, local) in self.joints.iter().zip(pose) {
            let parent = joint.parent.map_or(Affine3A::IDENTITY, |at| transforms[at]);
            transforms.push(parent * local.matrix());
        }
        transforms
    }

    /// What to move each vertex by: model space to model space, with the
    /// inverse bind applied.
    pub fn matrices(&self, pose: &[JointPose]) -> Vec<Affine3A> {
        let inverse_binds = self.joints.iter().map(|joint| joint.inverse_bind);
        self.model_transforms(pose)
            .into_iter()
            .zip(inverse_binds)
            .map(|(model, inverse_bind)| model * Affine3A::from_mat4(inverse_bind))
            .collect()
    }
}

fn check_parents(joints: &[Joint]) -> Result<(), RigError> {
    let misplaced = joints
        .iter()
        .enumerate()
        .find(|(index, joint)| joint.parent.is_some_and(|parent| parent >= *index));
    match misplaced {
        Some((_, joint)) => Err(RigError::ParentAfterChild {
            joint: joint.name.clone(),
        }),
        None => Ok(()),
    }
}

fn check_tracks(clips: &[Clip], joint_count: usize) -> Result<(), RigError> {
    let unknown = clips
        .iter()
        .find(|clip| clip.tracks.iter().any(|track| track.joint >= joint_count));
    match unknown {
        Some(clip) => Err(RigError::UnknownJoint {
            clip: clip.name.clone(),
        }),
        None => Ok(()),
    }
}

fn looped_time(seconds: f32, length: f32) -> f32 {
    if length > 0.0 {
        seconds.rem_euclid(length)
    } else {
        0.0
    }
}

fn apply_track(track: &Track, time: f32, pose: &mut JointPose) {
    if let Some(value) = sample(&track.translations, time, Vec3::lerp) {
        pose.translation = value;
    }
    if let Some(value) = sample(&track.rotations, time, Quat::slerp) {
        pose.rotation = value;
    }
    if let Some(value) = sample(&track.scales, time, Vec3::lerp) {
        pose.scale = value;
    }
}

/// Holds the first and last value outside the keys.
fn sample<T: Copy>(keys: &[Key<T>], time: f32, mix: fn(T, T, f32) -> T) -> Option<T> {
    let after = keys.partition_point(|key| key.seconds <= time);
    let Some(next) = keys.get(after) else {
        return keys.last().map(|key| key.value);
    };
    let Some(previous) = after.checked_sub(1).map(|at| keys[at]) else {
        return Some(next.value);
    };
    let span = next.seconds - previous.seconds;
    Some(mix(
        previous.value,
        next.value,
        (time - previous.seconds) / span,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joint(name: &str, parent: Option<usize>, offset: Vec3) -> Joint {
        let rest = JointPose {
            translation: offset,
            ..JointPose::IDENTITY
        };
        let model = Mat4::from_translation(offset);
        Joint {
            name: name.into(),
            parent,
            inverse_bind: model.inverse(),
            rest,
        }
    }

    fn arm() -> Rig {
        let slide = Track {
            joint: 1,
            translations: vec![
                Key {
                    seconds: 0.0,
                    value: Vec3::new(1.0, 0.0, 0.0),
                },
                Key {
                    seconds: 2.0,
                    value: Vec3::new(3.0, 0.0, 0.0),
                },
            ],
            ..Track::default()
        };
        let clip = Clip {
            name: "slide".into(),
            seconds: 2.0,
            tracks: vec![slide],
        };
        let joints = vec![
            joint("shoulder", None, Vec3::ZERO),
            joint("hand", Some(0), Vec3::X),
        ];
        Rig::new(joints, vec![clip]).unwrap()
    }

    #[test]
    fn parent_after_child_is_rejected() {
        let joints = vec![joint("hand", Some(1), Vec3::X), joint("a", None, Vec3::X)];
        let error = Rig::new(joints, vec![]).unwrap_err();
        assert_eq!(
            error,
            RigError::ParentAfterChild {
                joint: "hand".into()
            }
        );
    }

    #[test]
    fn track_of_missing_joint_is_rejected() {
        let track = Track {
            joint: 5,
            ..Track::default()
        };
        let clip = Clip {
            name: "bad".into(),
            seconds: 1.0,
            tracks: vec![track],
        };
        let error = Rig::new(vec![], vec![clip]).unwrap_err();
        assert_eq!(error, RigError::UnknownJoint { clip: "bad".into() });
    }

    #[test]
    fn pose_interpolates_and_loops_or_holds() {
        let rig = arm();
        let clip = rig.clip("slide").unwrap();
        assert_eq!(rig.seconds(clip), 2.0);
        assert_eq!(rig.pose(clip, 1.0)[1].translation.x, 2.0);
        assert_eq!(rig.pose(clip, 3.0)[1].translation.x, 2.0);
        assert_eq!(rig.held_pose(clip, 3.0)[1].translation.x, 3.0);
        assert_eq!(rig.pose(clip, 0.0)[0], rig.joints()[0].rest);
    }

    #[test]
    fn blend_halfway_between_poses() {
        let rig = arm();
        let clip = rig.clip("slide").unwrap();
        let blended = rig.blend(&rig.rest_pose(), &rig.pose(clip, 0.0), 0.5);
        assert_eq!(blended[1].translation.x, 1.0);
    }

    #[test]
    fn rest_pose_skinning_is_identity() {
        let rig = arm();
        for matrix in rig.matrices(&rig.rest_pose()) {
            assert!(Mat4::from(matrix).abs_diff_eq(Mat4::IDENTITY, 1e-6));
        }
    }

    #[test]
    fn moved_joint_moves_its_skin_and_model_transform() {
        let rig = arm();
        let pose = rig.pose(rig.clip("slide").unwrap(), 2.0 - 1e-4);
        let moved = rig.matrices(&pose)[1].transform_point3(Vec3::X);
        assert!((moved - Vec3::new(3.0, 0.0, 0.0)).length() < 1e-3);
        let hand = rig.model_transforms(&pose)[1].translation;
        assert!((Vec3::from(hand) - Vec3::new(3.0, 0.0, 0.0)).length() < 1e-3);
    }

    #[test]
    fn joints_are_found_by_name() {
        assert_eq!(arm().joint("hand"), Some(1));
        assert_eq!(arm().joint("foot"), None);
    }
}
