//! Uses panels as a player would: looks at the characters and clicks on them.

use bevy::ecs::system::SystemState;
use bevy::math::{Vec2, Vec3, uvec2};
use bevy::prelude::{KeyCode, MouseButton, Mut, World};
use glyphs::glyph::CellSize;
use glyphs::picture::UiPicture;
use glyphs::scene::GlyphCamera;

use super::input::{PlayerInput, Taken, TakenKeys};
use super::{
    Align, Anchor, Contents, Frame, Length, Meter, Panel, Sketch, Stack, Text, Ui,
    UiState,
};

/// Exactly 80 by 30 regular cells.
const SCREEN: [u32; 2] = [800, 480];

struct Player {
    world: World,
    camera: GlyphCamera,
    /// How far a frame is between two fixed updates.
    between: f32,
    picture: UiPicture,
}

impl Default for Player {
    fn default() -> Self {
        let mut world = World::new();
        world.init_resource::<UiState>();
        world.init_resource::<PlayerInput>();
        Self {
            world,
            camera: GlyphCamera::default(),
            between: 1.0,
            picture: UiPicture::default(),
        }
    }
}

impl Player {
    /// One frame. Returns the input that panels took.
    fn see(&mut self, show: impl FnOnce(&mut Ui)) -> Taken {
        let input = self.input().clone();
        let taken = self.state().take_input(&input);
        self.state().begin();
        let mut ui = SystemState::<Ui>::new(&mut self.world);
        let mut ui = ui.get_mut(&mut self.world).expect("its resources exist");
        show(&mut ui);
        let view = self.camera.view(SCREEN);
        let mut state = self.world.resource_mut::<UiState>();
        state.finish(&view, self.between, &mut self.picture);
        let mut input = self.input();
        input.keys.clear();
        input.buttons.clear();
        input.scroll = 0.0;
        taken
    }

    fn state(&mut self) -> Mut<'_, UiState> {
        self.world.resource_mut()
    }

    fn input(&mut self) -> Mut<'_, PlayerInput> {
        self.world.resource_mut()
    }

    /// The middle of the first glyph that is this character.
    fn find(&self, character: char) -> Option<Vec2> {
        let mut glyphs = self.picture.glyphs.iter();
        let found = glyphs.find(|glyph| glyph.character == character)?;
        Some(found.position)
    }

    /// What the last painted panel looks like in a terminal.
    fn rows(&self) -> Vec<String> {
        self.world.resource::<UiState>().rows()
    }

    fn point_at(&mut self, character: char) {
        let at = self.find(character);
        assert!(at.is_some(), "{character} is not on the screen");
        self.input().cursor = at;
    }

    fn hold_mouse(&mut self, down: bool) {
        let buttons = &mut self.input().buttons;
        match down {
            true => buttons.press(MouseButton::Left),
            false => buttons.release(MouseButton::Left),
        }
    }

    fn tap(&mut self, key: KeyCode) {
        self.input().keys.press(key);
        self.input().keys.release(key);
    }
}

/// The only panel on the screen, as a terminal would show it.
fn drawn(panel: Panel, fill: impl FnOnce(&mut Contents)) -> Vec<String> {
    let mut player = Player::default();
    player.see(|ui| {
        ui.panel(panel, fill);
    });
    player.rows()
}

#[test]
fn a_window_fits_its_contents_and_rules_join_its_frame() {
    let rows = drawn(Panel::window("Gear").closable(), |ui| {
        ui.text("Sword of old iron");
        ui.rule();
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("left");
            ui.rule();
            ui.stack(Stack::column().wide(Length::FILL), |ui| {
                ui.text("right");
                ui.rule();
                ui.text("low");
            });
        });
    });
    assert_eq!(
        rows,
        [
            "┌─ Gear ────────[x]─┐",
            "│ Sword of old iron │",
            "├──────┬────────────┤",
            "│ left │ right      │",
            "│      ├────────────┤",
            "│      │ low        │",
            "└──────┴────────────┘",
        ]
    );
}

#[test]
fn leaders_fill_a_row_and_shares_split_it() {
    let panel = Panel::window("").framed(Frame::Ascii).wide(20).high(5);
    let rows = drawn(panel, |ui| {
        ui.row(|ui| {
            ui.text("Pace ");
            ui.leader('.');
            ui.text(" 12");
        });
        ui.space();
        ui.row(|ui| {
            ui.stack(Stack::column().wide(Length::FILL), |ui| ui.text("a"));
            ui.stack(Stack::column().wide(Length::FILL), |ui| ui.text("b"));
        });
    });
    assert_eq!(rows[1], "| Pace ........ 12 |");
    assert_eq!(rows[3], "| a       b        |");
}

#[test]
fn text_wraps_to_the_room_it_gets_and_the_panel_grows() {
    let rows = drawn(Panel::window("").wide(14), |ui| {
        ui.text(Text::new("a blade of old iron").wrapped(40));
    });
    let words = ["│ a blade of │", "│ old iron   │"];
    assert_eq!(rows[1..3], words);
    assert_eq!(rows.len(), 4);
}

#[test]
fn widgets_line_up_at_the_chosen_side() {
    let side = |align| {
        drawn(Panel::hud("side").wide(9), |ui| {
            ui.stack(Stack::column().aligned(align), |ui| ui.text("abc"));
        })
    };
    assert_eq!(side(Align::Start), ["abc      "]);
    assert_eq!(side(Align::Middle), ["   abc   "]);
    assert_eq!(side(Align::End), ["      abc"]);
}

#[test]
fn meters_and_sketches_fill_cells() {
    let rows = drawn(Panel::hud("bars"), |ui| {
        ui.meter(Meter::new(0.55).wide(5));
        let mut sketch = Sketch::new(5, 2);
        let ink = ui.theme().text;
        sketch.put(uvec2(4, 1), '#', ink);
        ui.sketch(&sketch);
    });
    assert_eq!(rows, ["##*..", "     ", "    #"]);
}

#[test]
fn a_click_needs_both_press_and_release_on_the_button() {
    let mut player = Player::default();
    let mut clicks = 0;
    let mut see = |player: &mut Player| {
        player.see(|ui| {
            ui.panel(Panel::hud("go"), |ui| {
                clicks += i32::from(ui.button("Go").is_clicked());
            });
        });
        clicks
    };
    see(&mut player);
    player.point_at('G');
    player.hold_mouse(true);
    assert_eq!(see(&mut player), 0);
    player.hold_mouse(false);
    assert_eq!(see(&mut player), 1);
    assert_eq!(see(&mut player), 1, "a click counts once");
    player.hold_mouse(true);
    see(&mut player);
    player.input().cursor = Some(Vec2::new(700.0, 400.0));
    player.hold_mouse(false);
    assert_eq!(see(&mut player), 1, "let go elsewhere");
}

#[test]
fn a_tap_within_a_frame_is_a_click() {
    let mut player = Player::default();
    let mut is_on = false;
    let mut see = |player: &mut Player| {
        player.see(|ui| {
            ui.panel(Panel::hud("options"), |ui| {
                ui.toggle("Music", &mut is_on);
            });
        });
        is_on
    };
    see(&mut player);
    player.point_at('M');
    player.hold_mouse(true);
    player.hold_mouse(false);
    assert!(see(&mut player));
}

fn gear(ui: &mut Ui) {
    ui.panel(Panel::window("Gear").wide(20).high(6), |ui| ui.text("*"));
}

#[test]
fn a_window_keeps_the_mouse_from_the_game() {
    let mut player = Player::default();
    player.see(gear);
    let world = player.see(gear);
    assert!(!world.pointer);
    player.point_at('*');
    player.hold_mouse(true);
    let taken = player.see(gear);
    assert_eq!((taken.pointer, taken.keys), (true, TakenKeys::None));
}

#[test]
fn a_drag_that_starts_in_the_world_stays_there() {
    let mut player = Player::default();
    player.see(gear);
    player.input().cursor = Some(Vec2::ONE);
    player.hold_mouse(true);
    player.see(gear);
    player.point_at('*');
    assert!(!player.see(gear).pointer);
    player.hold_mouse(false);
    assert!(!player.see(gear).pointer, "the game sees the release");
    assert!(player.see(gear).pointer);
}

/// A window that is held by the mouse, and where its content was before.
fn grabbed() -> (Player, Vec2) {
    let mut player = Player::default();
    player.see(gear);
    player.point_at('*');
    player.hold_mouse(true);
    player.see(gear);
    let start = player.input().cursor.unwrap_or_default();
    (player, start)
}

#[test]
fn a_dragged_window_follows_every_pixel_and_then_settles_on_a_cell() {
    let (mut player, start) = grabbed();
    let away = start + Vec2::new(33.0, -15.0);
    player.input().cursor = Some(away);
    player.see(gear);
    assert_eq!(player.find('*'), Some(away));
    player.hold_mouse(false);
    player.see(gear);
    let settled = start + Vec2::new(30.0, -16.0);
    assert_eq!(player.find('*'), Some(settled));
}

#[test]
fn a_dragged_window_is_sent_again_only_when_it_moves() {
    let (mut player, start) = grabbed();
    let revision = player.picture.revision;
    let corner = player.picture.shades[0].area.low;
    let away = start + Vec2::new(7.0, 3.0);
    player.input().cursor = Some(away);
    player.see(gear);
    assert_eq!(player.find('*'), Some(away));
    let moved = player.picture.shades[0].area.low - corner;
    assert_eq!(moved.as_vec2(), away - start);
    assert_eq!(player.picture.revision, revision + 1);
    player.see(gear);
    player.input().cursor = None;
    player.see(gear);
    assert_eq!(player.picture.revision, revision + 1, "nothing moved");
}

#[test]
fn a_dragged_window_stops_at_the_edge() {
    let (mut player, _) = grabbed();
    player.input().cursor = Some(Vec2::splat(-900.0));
    player.see(gear);
    // In the corner, after the frame and its padding.
    assert_eq!(player.find('*'), Some(Vec2::new(25.0, 24.0)));
}

#[test]
fn a_dragged_window_comes_back_where_it_was_left() {
    let mut player = Player::default();
    player.see(gear);
    player.point_at('*');
    player.hold_mouse(true);
    player.see(gear);
    let away = player.input().cursor.map(|at| at + Vec2::X * 50.0);
    player.input().cursor = away;
    player.see(gear);
    player.hold_mouse(false);
    player.see(|_| {});
    player.see(gear);
    assert_eq!(player.find('*'), away);
}

#[test]
fn a_panel_above_a_point_follows_the_camera_and_glides_with_the_point() {
    let mut player = Player::default();
    let name = |ui: &mut Ui, point| {
        ui.panel(Panel::hud("name").above(point), |ui| ui.text("*"));
    };
    let right = player.camera.axes().right;
    let pixels_per_metre = player.camera.view(SCREEN).pixels_per_metre;
    player.see(|ui| name(ui, Vec3::ZERO));
    let start = player.find('*').unwrap_or_default();
    player.camera.focus = right * 10.0 / pixels_per_metre;
    player.see(|ui| name(ui, Vec3::ZERO));
    assert_eq!(player.find('*'), Some(start - Vec2::X * 10.0));
    player.camera.focus = Vec3::ZERO;
    player.state().remember_points();
    // Several frames may show the way between the same two updates.
    for (between, moved) in [(0.0, 0.0), (0.25, 10.0), (0.5, 20.0), (1.0, 40.0)] {
        player.between = between;
        player.see(|ui| name(ui, right * 40.0 / pixels_per_metre));
        assert_eq!(player.find('*'), Some(start + Vec2::X * moved));
    }
}

#[test]
fn a_pressed_window_comes_to_the_top() {
    let mut player = Player::default();
    let both = |ui: &mut Ui| {
        ui.panel(Panel::window("one").wide(30).high(9), |ui| ui.text("1"));
        ui.panel(Panel::window("two").wide(10).high(5), |ui| ui.text("2"));
    };
    let first = |player: &Player| {
        let mut glyphs = player.picture.glyphs.iter();
        glyphs.find(|glyph| "12".contains(glyph.character)).copied()
    };
    player.see(both);
    assert_eq!(first(&player).map(|glyph| glyph.character), Some('1'));
    player.point_at('1');
    player.hold_mouse(true);
    player.see(both);
    assert_eq!(first(&player).map(|glyph| glyph.character), Some('2'));
}

#[test]
fn escape_closes_the_topmost_panel_and_the_game_does_not_see_it() {
    let mut player = Player::default();
    let mut closed = [false; 2];
    let mut see = |player: &mut Player| {
        let taken = player.see(|ui| {
            for (number, title) in ["low", "high"].into_iter().enumerate() {
                let window = Panel::window(title).closable();
                closed[number] |= ui.panel(window, |_| {}).is_closed();
            }
        });
        (closed, taken)
    };
    see(&mut player);
    player.tap(KeyCode::Escape);
    let (closed, taken) = see(&mut player);
    assert_eq!(closed, [false, true]);
    assert_eq!(taken.keys, TakenKeys::Escape);
}

#[test]
fn arrow_keys_and_enter_work_a_menu() {
    let mut player = Player::default();
    let mut chosen = None;
    let mut see = |player: &mut Player| {
        let taken = player.see(|ui| {
            ui.panel(Panel::menu("Paused"), |ui| {
                for (number, label) in ["Resume", "Quit"].into_iter().enumerate() {
                    if ui.button(label).is_clicked() {
                        chosen = Some(number);
                    }
                }
            });
        });
        (chosen, taken)
    };
    see(&mut player);
    for key in [KeyCode::ArrowDown, KeyCode::ArrowDown, KeyCode::Enter] {
        player.tap(key);
        assert_eq!(see(&mut player).1.keys, TakenKeys::All);
    }
    assert_eq!(see(&mut player).0, Some(1));
}

fn list(ui: &mut Ui) {
    let panel = Panel::window("").wide(12).high(5);
    ui.panel(panel, |ui| {
        ui.scroll("letters", Stack::column(), |ui| {
            "abcdefgh".chars().for_each(|letter| {
                ui.text(letter.to_string());
            });
        });
    });
}

#[test]
fn the_wheel_scrolls_as_far_as_there_are_rows() {
    let mut player = Player::default();
    player.see(list);
    let before = player.rows();
    assert_eq!(before[1], "│ a      █ │");
    assert_eq!(before[3], "│ c      ░ │");
    player.point_at('b');
    player.input().scroll = -1.0;
    player.see(list);
    assert_eq!(player.rows()[1], "│ c      ░ │");
    player.input().scroll = -100.0;
    player.see(list);
    assert_eq!(player.rows()[3], "│ h      █ │");
}

#[test]
fn keys_bring_hidden_buttons_into_view() {
    let mut player = Player::default();
    let menu = |ui: &mut Ui| {
        ui.panel(Panel::menu("").wide(14).high(4), |ui| {
            ui.scroll("saves", Stack::column(), |ui| {
                (1..6).for_each(|number| {
                    ui.button(&number.to_string());
                });
            });
        });
    };
    player.see(menu);
    player.tap(KeyCode::ArrowUp);
    player.see(menu);
    assert!(player.find('5').is_some());
    assert!(player.find('1').is_none());
}

#[test]
fn equal_labels_are_still_different_buttons() {
    let mut player = Player::default();
    let mut clicked = [false; 2];
    let mut see = |player: &mut Player| {
        player.see(|ui| {
            ui.panel(Panel::hud("drinks"), |ui| {
                clicked = [ui.button("Drink"), ui.button("Drink")]
                    .map(|touch| touch.is_clicked());
            });
        });
        clicked
    };
    see(&mut player);
    player.point_at('D');
    player.hold_mouse(true);
    player.hold_mouse(false);
    assert_eq!(see(&mut player), [true, false]);
}

#[test]
fn glyphs_are_sent_again_only_when_they_change() {
    let mut player = Player::default();
    let mut see = |text: &str| {
        player.see(|ui| {
            ui.panel(Panel::hud("score"), |ui| ui.text(text));
        });
        player.picture.revision
    };
    let first = see("10");
    assert_eq!(see("10"), first);
    assert_ne!(see("11"), first);
}

#[test]
fn every_letter_size_stays_on_whole_pixels() {
    for letters in CellSize::ALL {
        let mut player = Player::default();
        player.see(|ui| {
            let panel = Panel::hud("size").fixed(Anchor::Middle).letters(letters);
            ui.panel(panel, |ui| ui.text("x"));
        });
        let at = player.find('x').unwrap_or(Vec2::splat(0.5));
        assert_eq!(at, at.round());
    }
}
