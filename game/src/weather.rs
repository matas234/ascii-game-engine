use std::ops::RangeInclusive;

use engine::prelude::*;

const BAR_CELLS: u16 = 24;
const SKY_BLUE: Vec3 = vec3(0.4, 0.62, 0.7);

/// The window that changes the wind.
#[derive(Default)]
pub struct Weather {
    is_open: bool,
}

impl Weather {
    pub fn open(&mut self) {
        self.is_open = true;
    }

    pub fn show(&mut self, wind: &mut Wind, ui: &mut Ui) {
        self.is_open ^= ui.input().key_pressed(KeyCode::KeyG);
        if !self.is_open {
            return;
        }
        let window = Panel::window("Wind")
            .draggable(Anchor::TopRight)
            .shifted(-2, 1)
            .closable();
        let shown = ui.panel(window, |ui| show_sliders(wind, ui));
        self.is_open &= !shown.is_closed();
    }
}

fn show_sliders(wind: &mut Wind, ui: &mut Contents) {
    let percent = |share: f32| format!("{:.0} %", share * 100.0);
    let mut degrees = wind.direction.to_degrees();
    slider(ui, "Strength", &mut wind.strength, 0.0..=12.0, |speed| {
        format!("{speed:.1} m/s")
    });
    slider(ui, "Direction", &mut degrees, 0.0..=360.0, |angle| {
        format!("{angle:.0} deg")
    });
    slider(ui, "Gusts", &mut wind.gusts, 0.0..=1.0, percent);
    slider(ui, "Volatility", &mut wind.volatility, 0.0..=1.0, percent);
    slider(ui, "Gust size", &mut wind.gust_size, 1.0..=20.0, |size| {
        format!("{size:.1} m")
    });
    wind.direction = degrees.to_radians();
}

/// `Name ######*.... 1.8 m/s`. Dragging it changes the value.
fn slider(
    ui: &mut Contents,
    name: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    describe: impl Fn(f32) -> String,
) {
    let (lowest, highest) = range.into_inner();
    let span = highest - lowest;
    let share = (*value - lowest) / span;
    let touch = ui.pressable(name, |ui, _| {
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text(format!("{name:<10}"));
            ui.meter(Meter::new(share).coloured(SKY_BLUE).wide(BAR_CELLS));
            ui.text(format!("{:>8}", describe(*value)));
        });
    });
    let [cell_pixels, _] = CellSize::Regular.pixels();
    let bar_pixels = f32::from(BAR_CELLS) * cell_pixels as f32;
    let moved = touch.dragged().x / bar_pixels * span;
    *value = (*value + moved).clamp(lowest, highest);
}
