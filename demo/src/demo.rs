use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs::scene::TooManyFields;
use glyphs_physics::GlyphPhysicsPlugin;
use glyphs_ui::prelude::*;

use crate::bursts::Effects;
use crate::fields::{Sway, Trampling};
use crate::journey::{JourneyPlugin, Place};
use crate::models::Models;
use crate::pond::Pond;
use crate::weather::{self, Bending};
use crate::{
    animals, hero, hud, materials, moves, pond, props, sheet, steering, strike,
};

pub const ASSETS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets");
pub const UPDATES_PER_SECOND: f64 = 60.0;

const SPRINGY: Sway = Sway {
    give: 0.2,
    stiffness: 60.0,
    damping: 3.5,
};

/// Adds a knight in a moonlit courtyard with a dungeon under it. Comes after
/// `GlyphPlugin`.
pub fn add_demo(app: &mut App, start: Place) -> Result<(), TooManyFields> {
    let everywhere = Area::around(Vec2::ZERO, Vec2::splat(40.0));
    let mut fields = app.world_mut().resource_mut::<Fields>();
    let ripples = fields.add(Pond::area(), Pond::waves())?;
    let bending = Bending {
        trampling: fields.add(everywhere, Trampling { memory: 0.99 })?,
        sway: fields.add(everywhere, SPRINGY)?,
    };
    materials::add_all(app, ripples);
    let pond = Pond::new(ripples, &mut app.world_mut().resource_mut::<Bursts>());
    app.insert_resource(Time::<Fixed>::from_hz(UPDATES_PER_SECOND))
        .insert_resource(pond)
        .insert_resource(bending)
        .init_resource::<Effects>()
        .init_resource::<Models>()
        .add_plugins((GlyphUiPlugin, GlyphPhysicsPlugin, JourneyPlugin { start }))
        .add_plugins((steering::plugin, moves::plugin, strike::plugin))
        .add_plugins((hero::plugin, animals::plugin, props::plugin, pond::plugin))
        .add_plugins((weather::plugin, hud::plugin, sheet::plugin));
    Ok(())
}
