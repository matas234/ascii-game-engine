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
    Some(Vec4::new(
        srgb_to_linear(channel(0).ok()?),
        srgb_to_linear(channel(2).ok()?),
        srgb_to_linear(channel(4).ok()?),
        f32::from(alpha) / 255.0,
    ))
}

fn srgb_to_linear(value: u8) -> f32 {
    let encoded = f32::from(value) / 255.0;
    if encoded <= 0.04045 {
        return encoded / 12.92;
    }
    ((encoded + 0.055) / 1.055).powf(2.4)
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
    fn rejects_malformed_colours() {
        for text in ["ffffff", "#fff", "#gggggg", "#ffffff0"] {
            assert_eq!(parse_hex(text), None, "{text}");
        }
    }
}
