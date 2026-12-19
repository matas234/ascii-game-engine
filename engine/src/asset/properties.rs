use glam::Vec3;
use serde_json::{Map, Value};

/// The custom properties of a Blender object, as exported in glTF extras.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Properties(Map<String, Value>);

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum PropertyError {
    #[error("property `{name}` is missing")]
    Missing { name: String },
    #[error("property `{name}` is not {expected}")]
    WrongType {
        name: String,
        expected: &'static str,
    },
    #[error("property `{name}` is `{value}`, which is not a colour like `#a0b1c2`")]
    BadColour { name: String, value: String },
}

impl Properties {
    pub fn from_extras(extras: &gltf::json::Extras) -> Self {
        let value = extras
            .as_ref()
            .and_then(|raw| serde_json::from_str(raw.get()).ok());
        match value {
            Some(Value::Object(map)) => Self(map),
            _ => Self::default(),
        }
    }

    pub fn contains(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub fn number(&self, name: &str) -> Result<f32, PropertyError> {
        let value = self.get(name)?;
        let number = value.as_f64().ok_or_else(|| wrong_type(name, "a number"))?;
        Ok(number as f32)
    }

    pub fn text(&self, name: &str) -> Result<&str, PropertyError> {
        let value = self.get(name)?;
        value.as_str().ok_or_else(|| wrong_type(name, "text"))
    }

    /// Reads three numbers, as Blender keeps a size or a direction.
    pub fn vector(&self, name: &str) -> Result<Vec3, PropertyError> {
        let value = self.get(name)?;
        parse_vector(value).ok_or_else(|| wrong_type(name, "three numbers"))
    }

    /// Reads `#rrggbb` as sRGB and gives linear RGB.
    pub fn colour(&self, name: &str) -> Result<Vec3, PropertyError> {
        let text = self.text(name)?;
        parse_hex_colour(text).ok_or_else(|| PropertyError::BadColour {
            name: name.to_string(),
            value: text.to_string(),
        })
    }

    fn get(&self, name: &str) -> Result<&Value, PropertyError> {
        self.0.get(name).ok_or_else(|| PropertyError::Missing {
            name: name.to_string(),
        })
    }
}

fn wrong_type(name: &str, expected: &'static str) -> PropertyError {
    PropertyError::WrongType {
        name: name.to_string(),
        expected,
    }
}

fn parse_vector(value: &Value) -> Option<Vec3> {
    let [x, y, z] = value.as_array()?.as_slice() else {
        return None;
    };
    Some(Vec3::new(
        x.as_f64()? as f32,
        y.as_f64()? as f32,
        z.as_f64()? as f32,
    ))
}

fn parse_hex_colour(text: &str) -> Option<Vec3> {
    let digits = text.strip_prefix('#').filter(|digits| digits.len() == 6)?;
    let channel = |at: usize| u8::from_str_radix(digits.get(at..at + 2)?, 16).ok();
    let srgb = Vec3::new(channel(0)?.into(), channel(2)?.into(), channel(4)?.into());
    Some((srgb / 255.0).map(srgb_to_linear))
}

fn srgb_to_linear(value: f32) -> f32 {
    if value <= 0.04045 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(json: &str) -> Properties {
        let extras = serde_json::value::RawValue::from_string(json.to_string()).ok();
        Properties::from_extras(&extras)
    }

    #[test]
    fn typed_getters_read_values() {
        let found =
            properties(r##"{"power": 2.5, "kind": "lamp", "tint": "#ffffff"}"##);
        assert_eq!(found.number("power"), Ok(2.5));
        assert_eq!(found.text("kind"), Ok("lamp"));
        assert_eq!(found.colour("tint"), Ok(Vec3::ONE));
    }

    #[test]
    fn a_vector_is_three_numbers() {
        let found = properties(r#"{"size": [1.5, 2, 3], "flat": [1, 2]}"#);
        assert_eq!(found.vector("size"), Ok(Vec3::new(1.5, 2.0, 3.0)));
        assert!(matches!(
            found.vector("flat"),
            Err(PropertyError::WrongType { .. })
        ));
    }

    #[test]
    fn colour_is_converted_to_linear() {
        let found = properties(r##"{"tint": "#808080"}"##);
        let grey = found.colour("tint").unwrap();
        assert!((grey.x - 0.2158).abs() < 1e-3);
    }

    #[test]
    fn errors_say_what_is_wrong() {
        let found = properties(r##"{"power": "high", "tint": "red"}"##);
        let missing = PropertyError::Missing {
            name: "size".into(),
        };
        assert_eq!(found.number("size"), Err(missing));
        assert!(matches!(
            found.number("power"),
            Err(PropertyError::WrongType { .. })
        ));
        assert!(matches!(
            found.colour("tint"),
            Err(PropertyError::BadColour { .. })
        ));
        assert!(matches!(found.text("tint"), Ok("red")));
    }
}
