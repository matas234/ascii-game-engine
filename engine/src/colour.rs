use glam::Vec4;

/// Parses `#rrggbb` or `#rrggbbaa` (sRGB) into linear RGBA.
pub fn parse_hex(text: &str) -> Option<Vec4> {
    let digits = text.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.is_ascii() {
        return None;
    }
    let channel = |index: usize| u8::from_str_radix(&digits[index..index + 2], 16);
    let alpha = if digits.len() == 8 {
        channel(6).ok()?
    } else {
        u8::MAX
    };
    let [red, green, blue] = [0, 2, 4].map(channel);
    Some(linear_rgba([red.ok()?, green.ok()?, blue.ok()?, alpha]))
}

/// An sRGB pixel with straight alpha, as linear RGBA.
pub(crate) fn linear_rgba([red, green, blue, alpha]: [u8; 4]) -> Vec4 {
    Vec4::new(
        srgb_to_linear(red),
        srgb_to_linear(green),
        srgb_to_linear(blue),
        f32::from(alpha) / 255.0,
    )
}

/// Formats linear RGBA as sRGB hex: `#rrggbb` when opaque, else `#rrggbbaa`.
pub fn to_hex(colour: Vec4) -> String {
    let [red, green, blue] = colour.truncate().to_array().map(linear_to_srgb);
    let alpha = (colour.w.clamp(0.0, 1.0) * 255.0).round() as u8;
    if alpha == u8::MAX {
        return format!("#{red:02x}{green:02x}{blue:02x}");
    }
    format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}")
}

pub fn srgb_to_linear(value: u8) -> f32 {
    let encoded = f32::from(value) / 255.0;
    if encoded <= 0.04045 {
        return encoded / 12.92;
    }
    ((encoded + 0.055) / 1.055).powf(2.4)
}

pub fn linear_to_srgb(value: f32) -> u8 {
    let linear = value.clamp(0.0, 1.0);
    let encoded = if linear <= 0.003_130_8 {
        linear * 12.92
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_opaque_and_translucent_colours() {
        assert_eq!(parse_hex("#ffffff"), Some(Vec4::ONE));
        assert_eq!(
            parse_hex("#00000080").map(|colour| colour.w),
            Some(128.0 / 255.0)
        );
    }

    #[test]
    fn hex_round_trips_every_channel_value() {
        for value in 0..=u8::MAX {
            let text = format!("#{value:02x}{value:02x}{value:02x}{value:02x}");
            let expected = if value == u8::MAX { "#ffffff" } else { &text };
            assert_eq!(to_hex(parse_hex(&text).unwrap()), expected);
        }
    }

    #[test]
    fn rejects_malformed_colours() {
        for text in ["ffffff", "#fff", "#gggggg", "#ffffff0"] {
            assert_eq!(parse_hex(text), None, "{text}");
        }
    }
}
