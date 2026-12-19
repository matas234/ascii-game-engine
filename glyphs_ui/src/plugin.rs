use bevy::input::InputSystems;
use bevy::prelude::*;
use glyphs::picture::UiPicture;
use glyphs::{GlyphSystems, ShownView};

use super::input::{GameCursor, PlayerInput, Taken, give_back, take_input};
use super::state::UiState;

/// Shows the panels that systems add to `Ui`. Add it after `GlyphPlugin`.
pub struct GlyphUiPlugin;

#[derive(Clone, Debug, Hash, PartialEq, Eq, SystemSet)]
pub enum UiSystems {
    /// Takes input that is meant for panels, in `PreUpdate`. What reads Bevy's input
    /// in `PreUpdate` has to run after it.
    TakeInput,
    /// Places and paints the panels, in `Last`.
    Show,
}

impl Plugin for GlyphUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<UiState>()
            .init_resource::<PlayerInput>()
            .init_resource::<GameCursor>()
            .init_resource::<Taken>()
            .add_systems(
                PreUpdate,
                (
                    give_back.before(InputSystems),
                    take_input.after(InputSystems).in_set(UiSystems::TakeInput),
                ),
            )
            .add_systems(FixedFirst, remember_points)
            .add_systems(
                Last,
                show.after(GlyphSystems::FindView).in_set(UiSystems::Show),
            );
    }
}

fn remember_points(mut state: ResMut<UiState>) {
    state.remember_points();
}

fn show(
    view: Res<ShownView>,
    mut state: ResMut<UiState>,
    mut picture: ResMut<UiPicture>,
) {
    if let Some(screen) = view.screen() {
        state.finish(screen, view.between(), &mut picture);
    }
}
