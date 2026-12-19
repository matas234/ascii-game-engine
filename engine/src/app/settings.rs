use std::num::NonZeroU32;

/// How the window opens and how fast the game updates.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppSettings {
    pub title: String,
    /// Inner size in physical pixels.
    pub size: [u32; 2],
    pub vsync: bool,
    pub updates_per_second: NonZeroU32,
    pub fullscreen: bool,
}

impl AppSettings {
    pub fn titled(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            title: String::from("Engine"),
            size: [1600, 900],
            // The engine aims at 240 fps and more, which vsync would cap.
            vsync: false,
            updates_per_second: NonZeroU32::MIN.saturating_add(59),
            fullscreen: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_1600_by_900_at_60_updates_without_vsync() {
        let settings = AppSettings::default();
        assert_eq!(settings.size, [1600, 900]);
        assert_eq!(settings.updates_per_second.get(), 60);
        assert!(!settings.vsync);
        assert!(!settings.fullscreen);
    }

    #[test]
    fn titled_keeps_the_other_defaults() {
        let settings = AppSettings::titled("Hello");
        assert_eq!(settings.title, "Hello");
        assert_eq!(settings.size, AppSettings::default().size);
    }
}
