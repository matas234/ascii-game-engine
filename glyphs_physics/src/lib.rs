//! Rapier's physics for worlds with z up, and what it lacks: characters that walk and
//! jump, water and zones. See `docs/DESIGN.md`.

mod body;
mod character;
#[cfg(test)]
mod tests;
mod water;
mod zone;

use bevy::prelude::*;
pub use bevy_rapier3d;
use bevy_rapier3d::prelude::*;

pub use body::{Body, BodyError, Bodyless, Shape};
pub use character::{Character, Footing, Walk};
pub use water::{Buoyant, Water};
pub use zone::{Crossing, Inside, Region, Way, Zone, ZoneError};

const GRAVITY: f32 = 9.81;

/// Order the game's systems after these.
#[derive(Clone, Debug, Hash, PartialEq, Eq, SystemSet)]
pub enum PhysicsSystems {
    /// In `FixedUpdate`: things fall and collide. What comes after it sees where they
    /// ended up.
    Step,
    /// In `FixedPostUpdate`: characters walk as the game told them to in `FixedUpdate`.
    Walk,
}

/// Moves everything that has a `Body` or is a `Character`. It needs no graphics card.
pub struct GlyphPhysicsPlugin;

impl Plugin for GlyphPhysicsPlugin {
    fn build(&self, app: &mut App) {
        let rapier = RapierPhysicsPlugin::<NoUserData>::default()
            .with_custom_initialization(first_settings())
            .in_fixed_schedule();
        let steps = (
            PhysicsSet::SyncBackend,
            PhysicsSet::StepSimulation,
            PhysicsSet::Writeback,
        );
        app.insert_resource(one_step_of(&Time::default()))
            .add_plugins(rapier)
            .configure_sets(FixedUpdate, steps.in_set(PhysicsSystems::Step))
            .add_systems(
                FixedUpdate,
                keep_to_the_tick
                    .in_set(PhysicsSystems::Step)
                    .before(PhysicsSet::SyncBackend),
            )
            .add_plugins((
                body::plugin,
                character::plugin,
                water::plugin,
                zone::plugin,
            ));
    }
}

fn first_settings() -> RapierContextInitialization {
    RapierContextInitialization::InitializeDefaultRapierContext {
        integration_parameters: IntegrationParameters::default(),
        rapier_configuration: RapierConfiguration {
            gravity: Vec3::NEG_Z * GRAVITY,
            ..RapierConfiguration::new(1.0)
        },
        broad_phase_optimization_strategy: BroadPhaseOptimizationStrategy::default(),
    }
}

fn keep_to_the_tick(time: Res<Time<Fixed>>, mut mode: ResMut<TimestepMode>) {
    mode.set_if_neq(one_step_of(&time));
}

fn one_step_of(time: &Time<Fixed>) -> TimestepMode {
    TimestepMode::Fixed {
        dt: time.timestep().as_secs_f32(),
        substeps: 1,
    }
}
