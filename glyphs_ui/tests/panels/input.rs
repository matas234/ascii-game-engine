//! Keys and clicks on their way from a window to the panels and the game.

use bevy::input::ButtonState;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::MouseButtonInput;
use bevy::window::{PrimaryWindow, WindowResolution};

use super::*;

/// What a game sees that reads Bevy's input in each frame.
#[derive(Debug, Default, PartialEq, Resource)]
struct Seen {
    walks: bool,
    starts_to_walk: bool,
    escapes: bool,
    clicks: bool,
    cursor: Option<Vec2>,
}

fn look(
    keys: Res<ButtonInput<KeyCode>>,
    letters: Res<ButtonInput<Key>>,
    buttons: Res<ButtonInput<MouseButton>>,
    cursor: Res<GameCursor>,
    mut seen: ResMut<Seen>,
) {
    assert_eq!(
        keys.just_pressed(KeyCode::Escape),
        letters.just_pressed(Key::Escape)
    );
    *seen = Seen {
        walks: keys.pressed(KeyCode::KeyW),
        starts_to_walk: keys.just_pressed(KeyCode::KeyW),
        escapes: keys.just_pressed(KeyCode::Escape),
        clicks: buttons.just_pressed(MouseButton::Left),
        cursor: cursor.0,
    };
}

struct Player {
    stage: Offscreen,
    window: Entity,
}

impl Player {
    /// Plays with a window that exists only as data.
    fn with(panel: Panel) -> Result<Self, OffscreenError> {
        let mut stage = stage(panel)?;
        stage
            .app
            .init_resource::<Seen>()
            .add_systems(FixedUpdate, look)
            .add_systems(Update, look);
        let window = Window {
            resolution: WindowResolution::new(SIZE[0], SIZE[1]),
            ..default()
        };
        let window = stage.app.world_mut().spawn((window, PrimaryWindow)).id();
        Ok(Self { stage, window })
    }

    fn key(&mut self, key_code: KeyCode, state: ButtonState, repeat: bool) {
        let logical_key = match key_code {
            KeyCode::Escape => Key::Escape,
            _ => Key::Character("w".into()),
        };
        let window = self.window;
        self.stage.app.world_mut().write_message(KeyboardInput {
            key_code,
            logical_key,
            state,
            text: None,
            repeat,
            window,
        });
    }

    fn click_at(&mut self, cursor: Vec2) {
        let mut window = self.stage.app.world_mut().entity_mut(self.window);
        if let Some(mut window) = window.get_mut::<Window>() {
            window.set_physical_cursor_position(Some(cursor.as_dvec2()));
        }
        let window = self.window;
        self.stage.app.world_mut().write_message(MouseButtonInput {
            button: MouseButton::Left,
            state: ButtonState::Pressed,
            window,
        });
    }

    fn see(&mut self) -> Result<&Seen, OffscreenError> {
        self.stage.update()?;
        Ok(self.stage.app.world().resource::<Seen>())
    }

    fn show(&mut self, panel: Panel) {
        self.stage.app.world_mut().resource_mut::<Shown>().panel = panel;
    }
}

#[test]
fn a_menu_takes_the_keys_and_gives_back_those_still_held() -> TestResult {
    let mut player = Player::with(Panel::hud("nothing"))?;
    player.key(KeyCode::KeyW, ButtonState::Pressed, false);
    let seen = player.see()?;
    assert!(seen.walks && seen.starts_to_walk, "in the same frame");
    player.show(Panel::menu("Paused"));
    player.see()?;
    assert!(!player.see()?.walks);
    player.show(Panel::hud("nothing"));
    player.see()?;
    let seen = player.see()?;
    assert!(seen.walks && !seen.starts_to_walk);
    Ok(())
}

#[test]
fn escape_closes_a_window_and_never_reaches_the_game() -> TestResult {
    let mut player = Player::with(Panel::window("Gear").closable())?;
    player.key(KeyCode::Escape, ButtonState::Pressed, false);
    assert!(!player.see()?.escapes);
    player.show(Panel::hud("nothing"));
    player.see()?;
    player.key(KeyCode::Escape, ButtonState::Pressed, true);
    assert!(!player.see()?.escapes, "held for long, it repeats");
    player.key(KeyCode::Escape, ButtonState::Released, false);
    player.see()?;
    player.key(KeyCode::Escape, ButtonState::Pressed, false);
    assert!(player.see()?.escapes, "pressed anew");
    Ok(())
}

#[test]
fn the_game_gets_only_clicks_beside_a_window() -> TestResult {
    let gear = || Panel::window("Gear").wide(10).high(6);
    let mut player = Player::with(gear())?;
    player.click_at(vec2(240.0, 160.0));
    let seen = player.see()?;
    assert!(!seen.clicks);
    assert_eq!(seen.cursor, None);
    let mut player = Player::with(gear())?;
    player.click_at(vec2(20.0, 30.0));
    let seen = player.see()?;
    assert!(seen.clicks);
    assert_eq!(seen.cursor, Some(vec2(20.0, 30.0)));
    Ok(())
}
