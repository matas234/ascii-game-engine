use std::collections::HashMap;
use std::fmt;

use glam::{Vec2, Vec3};
use serde::Deserialize;
use serde::de::{DeserializeOwned, Deserializer, Error as _};
use serde_json::Value;

use crate::colour::parse_hex;
use crate::world::behaviour::{Behaviour, Pool};
use crate::world::level::Part;
use crate::world::material::{
    Fabric, Fur, Grass, Material, Scales, Shaded, StirredGrass,
};
use crate::world::paint::{Courses, Dirt, Paint, Turf};

/// How a level's faces are drawn: on the grid, as free glyphs on scattered
/// points, or both, as turf on the grid with blades that stand up out of it.
#[derive(Default)]
pub struct Look {
    pub grid: Option<Box<dyn Paint>>,
    pub free: Option<Free>,
    /// Draws the part itself, in place of its faces, and moves it each step.
    pub behaviour: Option<Box<dyn Behaviour>>,
}

/// Free glyphs: a material drawn on points scattered `spacing` apart.
pub struct Free {
    pub material: Box<dyn Material>,
    pub spacing: f32,
}

type Build = Box<dyn Fn(&Part) -> Result<Look, String>>;

/// The kinds of material a level can name, each built from a part's custom
/// properties. A game adds its own beside the built-in ones.
pub struct Kinds {
    builds: HashMap<String, Build>,
}

/// A part whose material could not be built.
#[derive(Debug)]
pub struct KindError {
    pub object: String,
    pub material: String,
    pub message: String,
}

impl fmt::Display for KindError {
    fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
        let Self {
            object,
            material,
            message,
        } = self;
        write!(formatter, "material {material:?} on {object:?}: {message}")
    }
}

impl std::error::Error for KindError {}

// Free points this far apart by default, in world units.
const SPACING: f32 = 0.45;
const GRASS_SPACING: f32 = 0.9;
// Blades a little brighter than the turf they stand out of.
const BLADE_BRIGHTNESS: f32 = 1.1;
const WIND: Vec2 = Vec2::new(1.0, 0.4);

// Properties every kind takes: which kind, and how far apart free points are.
const SHARED: [&str; 2] = ["kind", "spacing"];

impl Kinds {
    pub fn empty() -> Self {
        Self {
            builds: HashMap::new(),
        }
    }

    /// `shaded`, `fur`, `scales`, `fabric` and `grass` as free glyphs;
    /// `dirt` and `courses` on the grid; `turf` on the grid with blades; and
    /// `water`, a pool that ripples.
    pub fn with_builtins() -> Self {
        let mut kinds = Self::empty();
        kinds.add_free::<Fur>("fur", SPACING);
        kinds.add_free::<Scales>("scales", SPACING);
        kinds.add_free::<Fabric>("fabric", SPACING);
        kinds.add_free::<Grass>("grass", GRASS_SPACING);
        kinds.add_grid::<Dirt>("dirt");
        kinds.add_grid::<Courses>("courses");
        kinds.add("shaded", |part| {
            settings::<Empty>(part)?;
            Ok(free(Shaded, SPACING))
        });
        kinds.add("turf", turf);
        kinds.add("water", water);
        kinds
    }

    /// A kind built by `build` from the part, which can mix grid and free.
    pub fn add(
        &mut self,
        kind: &str,
        build: impl Fn(&Part) -> Result<Look, String> + 'static,
    ) {
        self.builds.insert(kind.to_owned(), Box::new(build));
    }

    /// A kind of free glyphs whose settings are the material's fields.
    pub fn add_free<M>(&mut self, kind: &str, spacing: f32)
    where
        M: Material + DeserializeOwned + 'static,
    {
        self.add(kind, move |part| Ok(free(settings::<M>(part)?, spacing)));
    }

    /// A kind on the grid whose settings are the paint's fields.
    pub fn add_grid<P>(&mut self, kind: &str)
    where
        P: Paint + DeserializeOwned + 'static,
    {
        self.add(kind, |part| {
            Ok(Look {
                grid: Some(Box::new(settings::<P>(part)?)),
                ..Look::default()
            })
        });
    }

    /// The look the part's material asks for. Its kind is its `kind`
    /// property, or else its name.
    pub fn look(&self, part: &Part) -> Result<Look, KindError> {
        let error = |message: String| KindError {
            object: part.object.clone(),
            material: part.material.clone(),
            message,
        };
        let kind = kind_of(part);
        let Some(build) = self.builds.get(kind) else {
            return Err(error(self.unknown(kind)));
        };
        let mut look = build(part).map_err(error)?;
        if let Some(spacing) = part.properties.get("spacing") {
            let spacing = spacing.as_f64().ok_or_else(|| {
                error(format!("spacing should be a number, not {spacing}"))
            })?;
            if let Some(free) = &mut look.free {
                free.spacing = spacing as f32;
            }
        }
        Ok(look)
    }

    fn unknown(&self, kind: &str) -> String {
        let mut known: Vec<&str> = self.builds.keys().map(String::as_str).collect();
        known.sort_unstable();
        format!("no kind {kind:?}; the kinds are {}", known.join(", "))
    }
}

fn kind_of(part: &Part) -> &str {
    let kind = part.properties.get("kind").and_then(Value::as_str);
    kind.unwrap_or(&part.material)
}

fn free(material: impl Material + 'static, spacing: f32) -> Look {
    Look {
        free: Some(Free {
            material: Box::new(material),
            spacing,
        }),
        ..Look::default()
    }
}

fn water(part: &Part) -> Result<Look, String> {
    let pool = Pool::new(&part.triangles, part.colour, settings(part)?)
        .ok_or("water needs a flat patch of faces")?;
    Ok(Look {
        behaviour: Some(Box::new(pool)),
        ..Look::default()
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

/// Turf's settings: the wind its blades lean in.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TurfSettings {
    #[serde(default = "default_wind")]
    wind: Vec2,
}

fn default_wind() -> Vec2 {
    WIND
}

fn turf(part: &Part) -> Result<Look, String> {
    let TurfSettings { wind } = settings(part)?;
    let grass = Grass {
        colour: part.colour * BLADE_BRIGHTNESS,
        wind,
    };
    Ok(Look {
        grid: Some(Box::new(Turf {})),
        free: Some(Free {
            material: Box::new(StirredGrass(grass)),
            spacing: GRASS_SPACING,
        }),
        behaviour: None,
    })
}

/// The part's custom properties, but `kind` and `spacing`, read as `T`. A
/// property `T` does not have is an error, so a misspelt one is caught.
pub fn settings<T: DeserializeOwned>(part: &Part) -> Result<T, String> {
    let own = part
        .properties
        .iter()
        .filter(|(key, _)| !SHARED.contains(&key.as_str()))
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect();
    serde_json::from_value(Value::Object(own)).map_err(|error| error.to_string())
}

/// Reads a colour as `#rrggbb` (sRGB, as Blender's colour picker shows it)
/// or as three linear numbers.
pub fn colour<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec3, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Written {
        Hex(String),
        Linear([f32; 3]),
    }
    match Written::deserialize(deserializer)? {
        Written::Linear(linear) => Ok(Vec3::from(linear)),
        Written::Hex(text) => parse_hex(&text)
            .map(|colour| colour.truncate())
            .ok_or_else(|| D::Error::custom(format!("{text:?} is not #rrggbb"))),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn part(material: &str, properties: Value) -> Part {
        let Value::Object(properties) = properties else {
            panic!("properties are an object");
        };
        Part {
            object: "Thing".to_owned(),
            material: material.to_owned(),
            properties,
            colour: Vec3::ONE,
            triangles: Vec::new(),
        }
    }

    #[test]
    fn a_kind_property_picks_the_kind_and_its_settings() {
        let kinds = Kinds::with_builtins();
        let egg = part(
            "dragon_egg",
            json!({"kind": "scales", "per_uv": [28, 14], "rim_colour": "#ffffff",
                   "spacing": 0.6}),
        );
        let look = kinds.look(&egg).unwrap();
        assert!(look.grid.is_none());
        assert_eq!(look.free.unwrap().spacing, 0.6);
    }

    #[test]
    fn without_a_kind_the_name_is_the_kind() {
        let kinds = Kinds::with_builtins();
        let turf = kinds.look(&part("turf", json!({}))).unwrap();
        assert!(turf.grid.is_some() && turf.free.is_some());
        let dirt = kinds.look(&part("dirt.001", json!({})));
        assert!(dirt.is_err(), "the level loader drops .001, not the kinds");
    }

    #[test]
    fn unknown_kinds_and_misspelt_properties_say_where_they_are() {
        let kinds = Kinds::with_builtins();
        let unknown = kinds.look(&part("lava", json!({}))).err().unwrap();
        assert!(
            unknown.to_string().contains("\"lava\" on \"Thing\""),
            "{unknown}"
        );
        let misspelt =
            part("scales", json!({"per_uv": [1, 1], "rim_color": [1, 1, 1]}));
        let error = kinds.look(&misspelt).err().unwrap().to_string();
        assert!(error.contains("rim_color"), "{error}");
    }

    #[test]
    fn games_add_their_own_kinds() {
        let mut kinds = Kinds::empty();
        kinds.add_grid::<Dirt>("beach");
        assert!(
            kinds
                .look(&part("beach", json!({})))
                .unwrap()
                .grid
                .is_some()
        );
    }

    #[test]
    fn every_material_in_the_meadow_has_a_kind() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../game/assets/levels/meadow.glb"
        );
        let level =
            crate::world::level::Level::load(std::path::Path::new(path)).unwrap();
        let kinds = Kinds::with_builtins();
        for part in &level.parts {
            kinds.look(part).unwrap();
        }
        let pond = level.parts_named("water").next().unwrap();
        assert!(kinds.look(pond).unwrap().behaviour.is_some());
    }

    #[test]
    fn colours_are_hex_or_linear() {
        #[derive(Deserialize)]
        struct Painted {
            #[serde(deserialize_with = "colour")]
            colour: Vec3,
        }
        let read = |value| serde_json::from_value::<Painted>(value).unwrap().colour;
        assert_eq!(read(json!({"colour": "#ffffff"})), Vec3::ONE);
        assert_eq!(
            read(json!({"colour": [0.5, 0.25, 0.0]})),
            Vec3::new(0.5, 0.25, 0.0)
        );
        let bad = serde_json::from_value::<Painted>(json!({"colour": "white"}));
        assert!(bad.is_err());
    }
}
