use crate::asset::{ClipId, JointPose, Rig};

const FADE_SECONDS: f32 = 0.18;

/// What an object's skeleton is doing: one clip, or a fade between two.
#[derive(Clone, Debug)]
pub(crate) struct Animation {
    pub speed: f32,
    current: Playing,
    fading: Option<Fade>,
    tick_seconds: f32,
}

#[derive(Clone, Copy, Debug)]
struct Playing {
    clip: ClipId,
    seconds: f32,
}

#[derive(Clone, Copy, Debug)]
struct Fade {
    from: Playing,
    elapsed: f32,
}

impl Animation {
    pub fn new(clip: ClipId) -> Self {
        Self {
            speed: 1.0,
            current: Playing { clip, seconds: 0.0 },
            fading: None,
            tick_seconds: 0.0,
        }
    }

    pub fn fade_to(&mut self, clip: ClipId) {
        if self.current.clip == clip {
            return;
        }
        self.fading = Some(Fade {
            from: self.current,
            elapsed: 0.0,
        });
        self.current = Playing { clip, seconds: 0.0 };
    }

    pub fn advance(&mut self, seconds: f32) {
        self.tick_seconds = seconds;
        self.current.seconds += seconds * self.speed;
        self.fading = self.fading.and_then(|fade| fade.advanced(seconds));
    }

    /// The pose `amount` of the way from the last update to this one.
    pub fn pose(&self, rig: &Rig, amount: f32) -> Vec<JointPose> {
        let behind = self.tick_seconds * (amount - 1.0);
        let pose = self.current.pose(rig, behind * self.speed);
        match self.fading {
            None => pose,
            Some(fade) => {
                let progress = ((fade.elapsed + behind) / FADE_SECONDS).clamp(0.0, 1.0);
                rig.blend(&fade.from.pose(rig, behind), &pose, progress)
            }
        }
    }
}

impl Playing {
    fn pose(&self, rig: &Rig, offset: f32) -> Vec<JointPose> {
        rig.pose(self.clip, (self.seconds + offset).max(0.0))
    }
}

impl Fade {
    fn advanced(mut self, seconds: f32) -> Option<Self> {
        self.elapsed += seconds;
        self.from.seconds += seconds;
        (self.elapsed < FADE_SECONDS).then_some(self)
    }
}
