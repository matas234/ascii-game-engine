use glam::Vec4;

/// An sRGB pixel with straight alpha, as linear RGBA.
pub fn linear_rgba([red, green, blue, alpha]: [u8; 4]) -> Vec4 {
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
    fn hex_round_trips_every_channel_value() {
        for value in 0..=u8::MAX {
            let colour = linear_rgba([value; 4]);
            let expected = match value {
                u8::MAX => "#ffffff".to_owned(),
                _ => format!("#{value:02x}{value:02x}{value:02x}{value:02x}"),
            };
            assert_eq!(to_hex(colour), expected);
        }
    }

    #[test]
    fn hex_leaves_out_alpha_only_when_opaque() {
        assert_eq!(to_hex(Vec4::ONE), "#ffffff");
        assert_eq!(to_hex(Vec4::new(0.0, 0.0, 0.0, 0.5)), "#00000080");
    }
}
