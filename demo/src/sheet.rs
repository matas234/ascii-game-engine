use bevy::prelude::*;
use glyphs_physics::Walk;
use glyphs_ui::prelude::*;

use crate::hero::{Health, Hero, Torch};
use crate::hud::BLOOD;

const RADIANS_PER_PIXEL: f32 = 0.012;
const IRON: Vec3 = vec3(0.45, 0.6, 0.85);

/// The window with the hero's looks, numbers and gear.
#[derive(Default, Resource)]
pub struct Sheet {
    pub is_open: bool,
    turn: f32,
    chosen: usize,
}

struct Gear {
    name: &'static str,
    slot: &'static str,
    kilograms: f32,
    story: &'static str,
}

const GEAR: [Gear; 4] = [
    Gear {
        name: "Bastard sword",
        slot: "right hand",
        kilograms: 1.6,
        story: "Old iron with a new edge. Sends crates flying.",
    },
    Gear {
        name: "Torch",
        slot: "left hand",
        kilograms: 0.7,
        story: "Burns all night, and is all the light there is in some corners.",
    },
    Gear {
        name: "Plate armour",
        slot: "body",
        kilograms: 21.0,
        story: "Dented by a dragon. It was lucky, and so were you.",
    },
    Gear {
        name: "Red cloak",
        slot: "back",
        kilograms: 1.1,
        story: "Moves with the wind. Does nothing else, but does it well.",
    },
];

/// What the window tells of the hero.
struct Looks {
    hero: Entity,
    health: f32,
    /// In metres a second.
    pace: f32,
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Sheet>().add_systems(Update, show);
}

fn show(
    hero: Single<(Entity, &Health, &Walk), With<Hero>>,
    mut torch: Single<&mut Torch>,
    mut sheet: ResMut<Sheet>,
    mut ui: Ui,
) {
    sheet.is_open ^= ui.input().keys.just_pressed(KeyCode::KeyC);
    if !sheet.is_open {
        return;
    }
    let (hero, health, walk) = *hero;
    let looks = Looks {
        hero,
        health: health.0,
        pace: walk.velocity.length(),
    };
    let window = Panel::window("Character").wide(74).high(26).closable();
    let shown = ui.panel(window, |ui| {
        ui.stack(Stack::row().gap(1).high(Length::FILL), |ui| {
            sheet.show_hero(&looks, ui);
            ui.rule();
            let right = Stack::column().wide(Length::Share(2));
            ui.stack(right, |ui| sheet.show_numbers(&looks, &mut torch, ui));
        });
    });
    sheet.is_open &= !shown.is_closed();
}

impl Sheet {
    /// Dragging the portrait turns it.
    fn show_hero(&mut self, looks: &Looks, ui: &mut Contents) {
        let left = Stack::column().wide(Length::Share(1));
        ui.stack(left, |ui| {
            let portrait = Portrait::of(looks.hero).turned(self.turn).zoomed(1.35);
            let touch = ui.pressable("portrait", |ui, _| {
                ui.portrait(portrait.high(23));
            });
            self.turn += touch.dragged().x * RADIANS_PER_PIXEL;
            let centred = Stack::column().aligned(Align::Middle);
            ui.stack(centred, |ui| ui.text("drag to turn"));
        });
    }

    fn show_numbers(&mut self, looks: &Looks, torch: &mut Torch, ui: &mut Contents) {
        let title = ui.theme().title;
        ui.row(|ui| {
            ui.text(Text::new("Knight of the courtyard").ink(title));
            ui.space();
            ui.text("level 4");
        });
        ui.text("");
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("Health");
            ui.meter(Meter::new(looks.health).coloured(BLOOD));
        });
        let weight: f32 = GEAR.iter().map(|gear| gear.kilograms).sum();
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("Burden");
            ui.meter(Meter::new(weight / 60.0).coloured(IRON));
        });
        ui.text("");
        stat(ui, "Strength", "14".to_owned());
        stat(ui, "Stature", "1.8 m".to_owned());
        stat(ui, "Pace", format!("{:.1} m/s", looks.pace));
        ui.rule();
        self.show_gear(ui);
        ui.rule();
        let gear = &GEAR[self.chosen];
        ui.text(Text::new(gear.name).ink(title));
        ui.text(Text::new(gear.story).wrapped(44));
        ui.space();
        ui.toggle("Torch is lit", &mut torch.is_lit);
    }

    fn show_gear(&mut self, ui: &mut Contents) {
        for (number, gear) in GEAR.iter().enumerate() {
            let mark = if number == self.chosen { '>' } else { ' ' };
            let touch = ui.pressable(number, |ui, touch| {
                ui.row(|ui| {
                    ui.text(format!("{mark} {} ", gear.name));
                    ui.leader('.');
                    ui.text(format!(" {}", gear.slot));
                });
                if touch.is_hovered() {
                    ui.tip(|ui| ui.text(format!("{:.1} kg", gear.kilograms)));
                }
            });
            if touch.is_clicked() {
                self.chosen = number;
            }
        }
    }
}

fn stat(ui: &mut Contents, name: &str, value: String) {
    ui.row(|ui| {
        ui.text(format!("{name} "));
        ui.leader('.');
        ui.text(format!(" {value}"));
    });
}
