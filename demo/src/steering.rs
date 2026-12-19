//! Turns keys and the mouse into what the player wants, and moves the camera.

use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use glyphs::prelude::*;
use glyphs_physics::PhysicsSystems;
use glyphs_ui::UiSystems;

use crate::hero::{Appear, Hero};

/// Pixels to a metre. Glyphs keep their size, so zoomed out any further the hero would
/// have too few of them to read as a figure.
const FARTHEST_ZOOM: f32 = 48.0;
const CLOSEST_ZOOM: f32 = 160.0;
const PIXELS_PER_LINE: f32 = 40.0;

/// What the player wants. Presses and scrolling stay until a fixed update has seen
/// them, so that none is missed or seen twice.
#[derive(Debug, Default, Resource)]
pub struct Steering {
    wish: Wish,
    /// From -1 to 1.
    turn: f32,
    /// In lines.
    scrolled: f32,
    is_held: bool,
}

/// What the player wants the hero to do.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish {
    /// Along the ground, at most 1 long.
    pub direction: Vec2,
    pub runs: bool,
    pub jumps: bool,
    pub swings: bool,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Steering>()
        .add_observer(show_hero_at_once)
        .add_systems(Startup, |mut commands: Commands| {
            commands.spawn(GlyphCamera::default());
        })
        .add_systems(PreUpdate, read_input.after(UiSystems::TakeInput))
        .add_systems(FixedUpdate, turn_and_zoom)
        .add_systems(FixedPostUpdate, follow.after(PhysicsSystems::Walk))
        .add_systems(FixedLast, forget_presses);
}

impl Steering {
    pub fn wish(&self) -> Wish {
        match self.is_held {
            true => Wish::default(),
            false => self.wish,
        }
    }

    /// Keeps the hero where they are until the player lets go of the keys.
    pub fn hold(&mut self) {
        self.is_held = true;
    }
}

fn read_input(
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    wheel: Res<AccumulatedMouseScroll>,
    camera: Single<&GlyphCamera>,
    mut steering: ResMut<Steering>,
) {
    use KeyCode::{KeyA, KeyD, KeyE, KeyF, KeyQ, KeyS, KeyW, ShiftLeft, Space};
    let axis = |less, more| {
        let held = |key| f32::from(u8::from(keys.pressed(key)));
        held(more) - held(less)
    };
    let wanted = vec2(axis(KeyA, KeyD), axis(KeyS, KeyW)).clamp_length_max(1.0);
    let axes = camera.axes();
    let up = axes.forward.truncate().normalize_or_zero();
    let wish = &mut steering.wish;
    wish.direction = axes.right.truncate() * wanted.x + up * wanted.y;
    wish.runs = keys.pressed(ShiftLeft);
    wish.jumps |= keys.just_pressed(Space);
    wish.swings |= keys.just_pressed(KeyF) || buttons.just_pressed(MouseButton::Left);
    steering.turn = axis(KeyQ, KeyE);
    steering.scrolled += match wheel.unit {
        MouseScrollUnit::Line => wheel.delta.y,
        MouseScrollUnit::Pixel => wheel.delta.y / PIXELS_PER_LINE,
    };
    steering.is_held &= wanted != Vec2::ZERO;
}

fn forget_presses(mut steering: ResMut<Steering>) {
    steering.wish.jumps = false;
    steering.wish.swings = false;
    steering.scrolled = 0.0;
}

fn turn_and_zoom(
    mut camera: Single<&mut GlyphCamera>,
    steering: Res<Steering>,
    time: Res<Time>,
) {
    const TURN_SPEED: f32 = 1.2;
    camera.yaw += steering.turn * TURN_SPEED * time.delta_secs();
    if let GlyphProjection::Orthographic { pixels_per_metre } = &mut camera.projection {
        let zoomed = *pixels_per_metre * 1.1_f32.powf(steering.scrolled);
        *pixels_per_metre = zoomed.clamp(FARTHEST_ZOOM, CLOSEST_ZOOM);
    }
}

fn follow(hero: Single<&Transform, With<Hero>>, mut camera: Single<&mut GlyphCamera>) {
    let goal = hero.translation + Vec3::Z;
    camera.focus = camera.focus.lerp(goal, 0.12);
}

fn show_hero_at_once(
    appeared: On<Appear>,
    camera: Single<(&mut GlyphCamera, &mut PreviousCamera)>,
) {
    let (mut camera, mut previous) = camera.into_inner();
    camera.focus = appeared.at;
    previous.0 = None;
}
