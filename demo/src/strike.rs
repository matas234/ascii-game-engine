use std::ops::Range;

use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;
use glyphs::Joints;
use glyphs_physics::{Crossing, Region, Way, Zone};

use crate::moves::Moves;

/// A clip that hits what one joint meets on the way, such as a swing or a bite.
#[derive(Component)]
pub struct Strike {
    pub clip: &'static str,
    /// The share of the clip that can hit, such as 0.3 to 0.6.
    pub danger: Range<f32>,
    pub joint: &'static str,
    /// The part of the body that strikes.
    pub region: Region,
    /// How far along the joint's bone the middle of the region is, in metres.
    pub reach: f32,
}

/// What strikes. It exists only while it can hit, so nothing is hit that was touched
/// before.
#[derive(Component)]
struct Edge {
    striker: Entity,
}

/// A strike met something new.
#[derive(Clone, Debug, EntityEvent)]
pub struct Hit {
    #[event_target]
    pub striker: Entity,
    pub things: Vec<Entity>,
    /// The middle of what struck.
    pub at: Vec3,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq, SystemSet)]
pub struct FindHits;

pub fn plugin(app: &mut App) {
    app.add_systems(FixedUpdate, (find_hits, sharpen).chain().in_set(FindHits));
}

fn find_hits(
    mut crossings: MessageReader<Crossing>,
    edges: Query<(Entity, &Edge)>,
    places: TransformHelper,
    mut commands: Commands,
) -> Result {
    let crossings: Vec<Crossing> = crossings.read().copied().collect();
    for (edge, &Edge { striker }) in &edges {
        let met = crossings
            .iter()
            .filter(|it| it.zone == edge && it.way == Way::In);
        let things: Vec<Entity> = met.map(|crossing| crossing.thing).collect();
        if things.is_empty() {
            continue;
        }
        let at = places.compute_global_transform(edge)?.translation();
        commands.trigger(Hit {
            striker,
            things,
            at,
        });
    }
    Ok(())
}

fn sharpen(
    strikes: Query<(Entity, &Strike)>,
    edges: Query<(Entity, &Edge)>,
    moves: Moves,
    joints: Joints,
    mut commands: Commands,
) {
    for (striker, strike) in &strikes {
        let mut own = edges.iter().filter(|(_, edge)| edge.striker == striker);
        let edge = own.next().map(|(entity, _)| entity);
        let progress = moves.progress(striker, strike.clip);
        let is_sharp = progress.is_some_and(|share| strike.danger.contains(&share));
        match edge {
            None if is_sharp => match joints.find(striker, strike.joint) {
                Ok(joint) => {
                    commands.spawn((Edge { striker }, strike.zone(), ChildOf(joint)));
                }
                Err(error) => error!("cannot strike: {error}"),
            },
            Some(edge) if !is_sharp => commands.entity(edge).despawn(),
            _ => {}
        }
    }
}

impl Strike {
    fn zone(&self) -> (Zone, Transform) {
        let zone = Zone::new(self.region).noticing_solids();
        // A bone runs along its joint's y axis.
        (zone, Transform::from_translation(Vec3::Y * self.reach))
    }
}
