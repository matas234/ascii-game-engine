use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs_physics::{Body, Zone, ZoneError};
use serde::Deserialize;

use super::Door;
use crate::models::Models;
use crate::swarms::Embers;
use crate::weather::Bending;

/// The marker where those stand who come through the door.
pub const DOORSTEP: &str = "Doorstep";

/// Adds things to a level that has just spawned.
#[derive(SystemParam)]
pub struct LevelBuilder<'w, 's> {
    pub commands: Commands<'w, 's>,
    pub markers: Markers<'w, 's>,
    pub faces: Faces<'w, 's>,
    pub models: Res<'w, Models>,
    pub bending: Res<'w, Bending>,
    swarms: ResMut<'w, Swarms>,
    objects: Query<'w, 's, Entity, With<GridRole>>,
    children: Query<'w, 's, &'static Children>,
}

#[derive(Debug, thiserror::Error)]
pub enum LevelError {
    #[error("the level has no marker called {0}")]
    MissingMarker(&'static str),
    #[error("marker {marker} is no zone")]
    Zone { marker: String, source: ZoneError },
    #[error("marker {marker} is no brazier")]
    Brazier {
        marker: String,
        source: BrazierError,
    },
}

#[derive(Debug, thiserror::Error)]
pub enum BrazierError {
    #[error("its properties cannot be read")]
    Unreadable(#[from] serde_json::Error),
    #[error("its colour is not like #a0b1c2")]
    Colour(#[from] HexColorError),
}

/// The properties of a brazier's marker.
#[derive(Deserialize)]
struct Brazier {
    colour: String,
    radius: f32,
    strength: f32,
}

impl LevelBuilder<'_, '_> {
    pub fn find(
        &self,
        level: Entity,
        name: &'static str,
    ) -> Result<Marker, LevelError> {
        let marker = self.markers.find(level, name);
        marker.ok_or(LevelError::MissingMarker(name))
    }

    /// Makes a marker the zone that its properties describe.
    pub fn add_zone(
        &mut self,
        level: Entity,
        name: &'static str,
    ) -> Result<Entity, LevelError> {
        let marker = self.find(level, name)?;
        let zone = Zone::from_extras(&marker.extras);
        let zone = zone.map_err(|source| LevelError::Zone {
            marker: marker.name,
            source,
        })?;
        self.commands.entity(marker.entity).insert(zone);
        Ok(marker.entity)
    }

    pub fn add_door(&mut self, level: Entity) -> Result<(), LevelError> {
        let door = self.add_zone(level, "Door")?;
        self.commands.entity(door).insert(Door);
        Ok(())
    }

    /// Makes every object from Blender solid. Faces with a `passable` material stop
    /// nothing.
    pub fn make_solid_except(
        &mut self,
        level: Entity,
        passable: &'static [&'static str],
    ) {
        let below = self.children.iter_descendants(level);
        for object in below.filter(|&entity| self.objects.contains(entity)) {
            let solid = Body::Solid { passable };
            self.commands.entity(object).insert(solid);
        }
    }

    pub fn add_swarm(&mut self, level: Entity, roots: Vec<Root>, rule: impl SwarmRule) {
        let swarm = GlyphSwarm(self.swarms.add(roots, rule));
        self.commands.spawn((swarm, ChildOf(level)));
    }

    pub fn light_braziers(&mut self, level: Entity) -> Result<(), LevelError> {
        for marker in self.markers.starting_with(level, "Brazier light") {
            let light =
                brazier_light(&marker).map_err(|source| LevelError::Brazier {
                    marker: marker.name,
                    source,
                })?;
            self.commands.entity(marker.entity).insert(light);
            let fire = marker.transform.translation - Vec3::Z * 0.5;
            let spread = vec3(0.3, 0.3, 0.1);
            let roots = Root::in_box(fire - spread, fire + spread, 60, 5);
            self.add_swarm(level, roots, Embers { height: 1.6 });
        }
        Ok(())
    }
}

fn brazier_light(marker: &Marker) -> Result<GlyphLight, BrazierError> {
    let brazier: Brazier = serde_json::from_str(&marker.extras.value)?;
    let colour = Srgba::hex(&brazier.colour)?;
    Ok(GlyphLight {
        colour: LinearRgba::from(colour).to_vec3(),
        strength: brazier.strength * 10.0,
        radius: brazier.radius,
        casts_shadows: true,
    })
}
