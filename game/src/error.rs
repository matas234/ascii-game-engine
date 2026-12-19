use engine::asset::{AssetError, PropertyError};
use engine::scene::{BodyError, JointError, TooManyFields, UnknownMaterial};

use crate::hero::HeroError;

#[derive(Debug, thiserror::Error)]
pub enum DemoError {
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error(transparent)]
    Material(#[from] UnknownMaterial),
    #[error(transparent)]
    Fields(#[from] TooManyFields),
    #[error(transparent)]
    Hero(#[from] HeroError),
    #[error(transparent)]
    Body(#[from] BodyError),
    #[error(transparent)]
    Joint(#[from] JointError),
    #[error("the dragon has no animation called {0}")]
    DragonClip(&'static str),
    #[error("the fox has no animation called {0}")]
    FoxClip(&'static str),
    #[error("the level has no marker called {0}")]
    MissingMarker(&'static str),
    #[error("the level has no zone called {0}")]
    MissingZone(&'static str),
    #[error("the level is gone already")]
    Gone,
    #[error("marker {marker} is wrong")]
    Marker {
        marker: String,
        source: PropertyError,
    },
}
