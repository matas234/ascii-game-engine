//! Plays the clips of animated things by their names in Blender.

use std::collections::HashMap;
use std::time::Duration;

use bevy::app::AnimationSystems;
use bevy::ecs::system::SystemParam;
use bevy::gltf::Gltf;
use bevy::prelude::*;
use glyphs::prelude::*;

const FADE: Duration = Duration::from_millis(180);

/// The clips that a thing needs from its `GlyphModel`. The first one plays at once.
#[derive(Component)]
pub struct Repertoire(pub &'static [&'static str]);

/// The clips of a thing whose model is loaded.
#[derive(Component)]
struct Learned {
    player: Entity,
    clips: HashMap<&'static str, Clip>,
}

#[derive(Clone, Copy)]
struct Clip {
    node: AnimationNodeIndex,
    seconds: f32,
}

#[derive(Debug, thiserror::Error)]
#[error("{file} has no animation called {clip}")]
struct MissingClip {
    file: String,
    clip: &'static str,
}

type Player<'a> = (Mut<'a, AnimationPlayer>, Mut<'a, AnimationTransitions>);

/// Plays clips. Things whose model has not loaded yet do nothing.
#[derive(SystemParam)]
pub struct Moves<'w, 's> {
    things: Query<'w, 's, &'static Learned>,
    players: Query<
        'w,
        's,
        (
            &'static mut AnimationPlayer,
            &'static mut AnimationTransitions,
        ),
    >,
}

pub fn plugin(app: &mut App) {
    app.add_systems(PostUpdate, learn.before(AnimationSystems));
}

impl Moves<'_, '_> {
    /// Fades over to a clip and loops it. Goes on if it is already playing.
    pub fn play(&mut self, thing: Entity, name: &str, speed: f32) {
        let Some((clip, player)) = self.found(thing, name) else {
            return;
        };
        let (mut player, mut transitions) = player;
        if transitions.get_main_animation() != Some(clip.node) {
            transitions.play(&mut player, clip.node, FADE).repeat();
        }
        if let Some(playing) = player.animation_mut(clip.node) {
            playing.set_speed(speed);
        }
    }

    /// Fades over to a clip and plays it from its start to its end.
    pub fn play_once(&mut self, thing: Entity, name: &str) {
        if let Some((clip, (mut player, mut transitions))) = self.found(thing, name) {
            transitions.play(&mut player, clip.node, FADE).replay();
        }
    }

    /// How much of a clip that plays once is over, from 0 up to 1. `None` before it
    /// begins and once it has ended.
    pub fn progress(&self, thing: Entity, name: &str) -> Option<f32> {
        let learned = self.things.get(thing).ok()?;
        let clip = learned.clips.get(name)?;
        let (player, transitions) = self.players.get(learned.player).ok()?;
        let is_current = transitions.get_main_animation() == Some(clip.node);
        let playing = player.animation(clip.node).filter(|_| is_current)?;
        let is_on = !playing.is_finished();
        is_on.then(|| playing.seek_time() / clip.seconds)
    }

    /// How long a clip takes.
    pub fn seconds(&self, thing: Entity, name: &str) -> Option<f32> {
        let learned = self.things.get(thing).ok()?;
        Some(learned.clips.get(name)?.seconds)
    }

    fn found(&mut self, thing: Entity, name: &str) -> Option<(Clip, Player<'_>)> {
        let learned = self.things.get(thing).ok()?;
        let clip = *learned.clips.get(name)?;
        Some((clip, self.players.get_mut(learned.player).ok()?))
    }
}

/// Where the clips of a file come from.
#[derive(SystemParam)]
struct ClipSources<'w> {
    files: Res<'w, Assets<Gltf>>,
    clips: Res<'w, Assets<AnimationClip>>,
    graphs: ResMut<'w, Assets<AnimationGraph>>,
}

fn learn(
    new: Query<Entity, Added<AnimationPlayer>>,
    parents: Query<&ChildOf>,
    things: Query<(&Repertoire, &GlyphModel)>,
    mut sources: ClipSources,
    mut commands: Commands,
) {
    for player in &new {
        let mut above = parents.iter_ancestors(player);
        let found = above.find_map(|at| Some((at, things.get(at).ok()?)));
        let Some((thing, (repertoire, model))) = found else {
            continue;
        };
        match sources.learn(repertoire, model) {
            Ok((graph, clips)) => {
                let transitions = AnimationTransitions::new();
                commands.entity(player).insert((graph, transitions));
                commands.entity(thing).insert(Learned { player, clips });
                if let Some(&first) = repertoire.0.first() {
                    commands.run_system_cached_with(begin, (thing, first));
                }
            }
            Err(error) => error!("{error}"),
        }
    }
}

fn begin(In((thing, clip)): In<(Entity, &'static str)>, mut moves: Moves) {
    moves.play(thing, clip, 1.0);
}

impl ClipSources<'_> {
    fn learn(
        &mut self,
        Repertoire(names): &Repertoire,
        GlyphModel(file): &GlyphModel,
    ) -> Result<(AnimationGraphHandle, HashMap<&'static str, Clip>), MissingClip> {
        let found = names.iter().map(|&name| {
            let handle = self.files.get(file)?.named_animations.get(name)?.clone();
            let seconds = self.clips.get(&handle)?.duration();
            Some((name, handle, seconds))
        });
        let found = names.iter().zip(found).map(|(&clip, found)| {
            let file = || file.path().map(ToString::to_string);
            found.ok_or_else(|| MissingClip {
                file: file().unwrap_or_default(),
                clip,
            })
        });
        let mut graph = AnimationGraph::new();
        let root = graph.root;
        let clips = found.map(|found| {
            let (name, handle, seconds) = found?;
            let node = graph.add_clip(handle, 1.0, root);
            Ok((name, Clip { node, seconds }))
        });
        let clips = clips.collect::<Result<_, _>>()?;
        Ok((AnimationGraphHandle(self.graphs.add(graph)), clips))
    }
}
