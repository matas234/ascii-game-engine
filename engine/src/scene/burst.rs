use std::collections::VecDeque;

use glam::Vec3;

use super::registry::Registry;
use crate::glyph::CellSize;
use crate::material::{Settings, Shader};

slotmap::new_key_type! {
    /// Names a kind of burst in a world.
    pub struct BurstId;
}

/// Free glyphs that fly off when something happens: splashes, dust, sparks. The WGSL
/// has two functions:
/// - `place(particle: Particle, settings: Settings) -> vec3f` says where one is, and
/// - `glyph(mote: Mote, settings: Settings) -> Glyph` says what it looks like. It
///   runs only for particles that can be seen.
pub trait BurstRule: Settings + Send + 'static {
    const SHADER: Shader;

    /// How long each particle lives.
    fn seconds(&self) -> f32;

    fn size(&self) -> CellSize {
        CellSize::default()
    }
}

/// One puff of particles, all from one point.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub position: Vec3,
    /// What all particles share, in metres a second.
    pub velocity: Vec3,
    /// How much faster than that a particle may fly in any direction of its own.
    pub spread: f32,
    pub count: u32,
}

/// Every kind of burst in a world. The graphics card moves the particles, so a burst
/// costs the CPU the same however many it has.
#[derive(Default)]
pub struct Bursts {
    kinds: Registry<BurstId, StoredBursts>,
    seconds: f32,
    set_off: u32,
}

pub(crate) struct StoredBursts {
    pub shader: Shader,
    pub settings_wgsl: String,
    pub settings: Vec<u32>,
    pub size: CellSize,
    pub seconds: f32,
    /// The oldest first.
    pub live: VecDeque<LiveBurst>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct LiveBurst {
    pub burst: Burst,
    pub started: f32,
    pub seed: u32,
}

/// How many bursts of one kind can fly at once. The oldest make room for new ones.
pub const MOST_LIVE_BURSTS: usize = 256;

impl Bursts {
    pub fn add<R: BurstRule>(&mut self, rule: R) -> BurstId {
        let mut settings = Vec::with_capacity(R::WORDS);
        rule.write(&mut settings);
        self.kinds.insert(StoredBursts {
            shader: R::SHADER,
            settings_wgsl: R::wgsl(),
            settings,
            size: rule.size(),
            seconds: rule.seconds(),
            live: VecDeque::new(),
        })
    }

    pub fn remove(&mut self, id: BurstId) {
        self.kinds.remove(id);
    }

    pub(super) fn start_list(&mut self) {
        self.kinds.start_list();
    }

    pub(super) fn end_list(&mut self) -> Vec<BurstId> {
        self.kinds.end_list()
    }

    /// Lets particles fly from now on. Nothing happens if the kind was removed.
    pub fn set_off(&mut self, id: BurstId, burst: Burst) {
        let Some(kind) = self.kinds.get_mut(id) else {
            return;
        };
        if kind.live.len() == MOST_LIVE_BURSTS {
            kind.live.pop_front();
        }
        self.set_off = self.set_off.wrapping_add(1);
        kind.live.push_back(LiveBurst {
            burst,
            started: self.seconds,
            seed: self.set_off,
        });
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (BurstId, &StoredBursts)> {
        self.kinds.iter()
    }

    /// Moves the clock on and forgets bursts that are over.
    pub(crate) fn begin_tick(&mut self, seconds: f32, tick_seconds: f32) {
        self.seconds = seconds;
        // A frame may still show a moment up to one update ago.
        let shown = seconds - tick_seconds;
        self.kinds.values_mut().for_each(|kind| {
            let lifetime = kind.seconds;
            kind.live.retain(|live| live.started + lifetime > shown);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::World;

    const TICK: f32 = 0.1;
    const PUFF: Burst = Burst {
        position: Vec3::ZERO,
        velocity: Vec3::Z,
        spread: 1.0,
        count: 10,
    };

    #[derive(crate::Settings)]
    struct Puff;

    impl BurstRule for Puff {
        const SHADER: Shader = crate::shader!("tests/shaders/puff.wgsl");

        fn seconds(&self) -> f32 {
            1.0
        }
    }

    fn live(world: &World) -> Vec<u32> {
        let kinds = world.bursts.iter();
        let live = kinds.flat_map(|(_, kind)| &kind.live);
        live.map(|live| live.burst.count).collect()
    }

    #[test]
    fn a_burst_is_forgotten_once_no_frame_can_show_it() {
        let mut world = World::default();
        let puff = world.bursts.add(Puff);
        world.begin_tick(TICK);
        world.bursts.set_off(puff, PUFF);
        (0..10).for_each(|_| world.begin_tick(TICK));
        assert_eq!(live(&world), [10]);
        (0..2).for_each(|_| world.begin_tick(TICK));
        assert!(live(&world).is_empty());
    }

    #[test]
    fn the_oldest_burst_makes_room() {
        let mut world = World::default();
        let puff = world.bursts.add(Puff);
        (0..=MOST_LIVE_BURSTS as u32)
            .map(|count| Burst { count, ..PUFF })
            .for_each(|burst| world.bursts.set_off(puff, burst));
        let live = live(&world);
        assert_eq!(live.len(), MOST_LIVE_BURSTS);
        assert_eq!(live[0], 1);
    }

    #[test]
    fn a_removed_kind_does_nothing() {
        let mut world = World::default();
        let puff = world.bursts.add(Puff);
        world.bursts.remove(puff);
        world.bursts.set_off(puff, PUFF);
        assert!(live(&world).is_empty());
    }
}
