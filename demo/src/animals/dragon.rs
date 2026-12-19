use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs_physics::{Body, Inside, Region, Zone};

use crate::hero::{Hero, Struck};
use crate::journey::{LevelBuilder, LevelError};
use crate::moves::{Moves, Repertoire};
use crate::strike::{FindHits, Hit, Strike};

const IDLE: &str = "Idle";
const ROAR: &str = "Roar";
const BITE: &str = "Bite";

/// How long it roars before it bites again.
const REST_SECONDS: f32 = 1.6;
/// Where it bites, from its feet. It faces -y.
const REACH: Vec3 = vec3(0.0, -2.9, 1.0);
const REACH_RADIUS: f32 = 0.7;

/// Roars at who comes into its lair and bites who comes too close.
#[derive(Component)]
struct Dragon {
    lair: Entity,
    reach: Entity,
    /// In seconds of game time.
    rested_at: f32,
}

pub fn plugin(app: &mut App) {
    app.add_observer(strike_the_bitten)
        .add_systems(FixedUpdate, choose.after(FindHits));
}

/// Puts it where the level has a marker for it.
pub fn spawn_dragon(
    builder: &mut LevelBuilder,
    level: Entity,
) -> Result<(), LevelError> {
    let place = builder.find(level, "Dragon")?.transform;
    let lair = builder.add_zone(level, "Dragon's lair")?;
    let looks = GlyphModel(builder.models.dragon.clone());
    let clips = Repertoire(&[IDLE, ROAR, BITE]);
    let body = Body::Solid { passable: &[] };
    let dragon = (looks, clips, body, teeth(), place, ChildOf(level));
    let dragon = builder.commands.spawn(dragon).id();
    let reach = Zone::new(Region::Ball {
        radius: REACH_RADIUS,
    });
    let reach = (reach, Transform::from_translation(REACH), ChildOf(dragon));
    let reach = builder.commands.spawn(reach).id();
    builder.commands.entity(dragon).insert(Dragon {
        lair,
        reach,
        rested_at: 0.0,
    });
    Ok(())
}

fn teeth() -> Strike {
    Strike {
        clip: BITE,
        danger: 0.3..0.56,
        joint: "jaw",
        region: Region::Ball { radius: 0.45 },
        reach: 0.6,
    }
}

fn strike_the_bitten(
    hit: On<Hit>,
    dragons: Query<&Transform, With<Dragon>>,
    hero: Single<Entity, With<Hero>>,
    mut commands: Commands,
) {
    let Ok(place) = dragons.get(hit.striker) else {
        return;
    };
    if hit.things.contains(&hero) {
        commands.trigger(Struck {
            entity: *hero,
            from: place.translation,
        });
    }
}

fn choose(
    mut dragons: Query<(Entity, &mut Dragon)>,
    zones: Query<&Inside>,
    hero: Single<Entity, With<Hero>>,
    time: Res<Time>,
    mut moves: Moves,
) {
    let is_in = |zone| zones.get(zone).is_ok_and(|inside| inside.contains(*hero));
    let now = time.elapsed_secs();
    for (entity, mut dragon) in &mut dragons {
        if moves.progress(entity, BITE).is_some() {
            continue;
        }
        if is_in(dragon.reach) && now > dragon.rested_at {
            let bite_seconds = moves.seconds(entity, BITE).unwrap_or_default();
            moves.play_once(entity, BITE);
            dragon.rested_at = now + REST_SECONDS + bite_seconds;
        } else {
            let clip = if is_in(dragon.lair) { ROAR } else { IDLE };
            moves.play(entity, clip, 1.0);
        }
    }
}
