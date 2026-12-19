//! The wind, the plants that bend in it, and the window that changes it.

use std::ops::RangeInclusive;

use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs::scene::FieldId;
use glyphs_physics::{PhysicsSystems, Walk};
use glyphs_ui::prelude::*;

use crate::hero::Hero;
use crate::journey::{Place, is_in};

const BAR_CELLS: u16 = 24;
const SKY_BLUE: Vec3 = vec3(0.4, 0.62, 0.7);

/// The fields that plants bend to.
#[derive(Clone, Copy, Resource)]
pub struct Bending {
    pub trampling: FieldId,
    pub sway: FieldId,
}

/// The window that changes the wind.
#[derive(Default, Resource)]
pub struct WindWindow {
    pub is_open: bool,
}

pub fn plugin(app: &mut App) {
    app.insert_resource(breeze())
        .init_resource::<WindWindow>()
        .add_systems(
            FixedPostUpdate,
            trample
                .after(PhysicsSystems::Walk)
                .run_if(is_in(Place::Courtyard)),
        )
        .add_systems(Update, show_window);
}

fn breeze() -> Wind {
    Wind {
        direction: 5.6,
        strength: 1.8,
        ..Wind::default()
    }
}

fn trample(
    hero: Single<(&Transform, &Walk), With<Hero>>,
    bending: Res<Bending>,
    mut fields: ResMut<Fields>,
) {
    let (place, walk) = *hero;
    if walk.velocity.length() < 0.2 {
        return;
    }
    let pushed = walk.velocity.normalize() * 0.6;
    let stamp = Stamp {
        position: place.translation.truncate(),
        radius: 0.45,
        value: vec4(pushed.x, pushed.y, 0.0, 0.0),
    };
    fields.stamp(bending.trampling, stamp);
}

fn show_window(mut window: ResMut<WindWindow>, mut wind: ResMut<Wind>, mut ui: Ui) {
    window.is_open ^= ui.input().keys.just_pressed(KeyCode::KeyG);
    if !window.is_open {
        return;
    }
    let panel = Panel::window("Wind")
        .draggable(Anchor::TopRight)
        .shifted(-2, 1)
        .closable();
    let shown = ui.panel(panel, |ui| show_sliders(&mut wind, ui));
    window.is_open &= !shown.is_closed();
}

fn show_sliders(wind: &mut Wind, ui: &mut Contents) {
    let percent = |share: f32| format!("{:.0} %", share * 100.0);
    let mut degrees = wind.direction.to_degrees();
    slider(ui, "Strength", &mut wind.strength, 0.0..=12.0, |speed| {
        format!("{speed:.1} m/s")
    });
    slider(ui, "Direction", &mut degrees, 0.0..=360.0, |angle| {
        format!("{angle:.0} deg")
    });
    slider(ui, "Gusts", &mut wind.gusts, 0.0..=1.0, percent);
    slider(ui, "Volatility", &mut wind.volatility, 0.0..=1.0, percent);
    slider(ui, "Gust size", &mut wind.gust_size, 1.0..=20.0, |size| {
        format!("{size:.1} m")
    });
    wind.direction = degrees.to_radians();
}

/// `Name ######*.... 1.8 m/s`. Dragging it changes the value.
fn slider(
    ui: &mut Contents,
    name: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    describe: impl Fn(f32) -> String,
) {
    let (lowest, highest) = range.into_inner();
    let span = highest - lowest;
    let share = (*value - lowest) / span;
    let touch = ui.pressable(name, |ui, _| {
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text(format!("{name:<10}"));
            ui.meter(Meter::new(share).coloured(SKY_BLUE).wide(BAR_CELLS));
            ui.text(format!("{:>8}", describe(*value)));
        });
    });
    let [cell_pixels, _] = CellSize::Regular.pixels();
    let bar_pixels = f32::from(BAR_CELLS) * cell_pixels as f32;
    let moved = touch.dragged().x / bar_pixels * span;
    *value = (*value + moved).clamp(lowest, highest);
}
