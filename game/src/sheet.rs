use engine::prelude::*;

use crate::hero::Hero;

const RADIANS_PER_PIXEL: f32 = 0.012;
const IRON: Vec3 = vec3(0.45, 0.6, 0.85);

/// The window with the hero's looks, numbers and gear.
#[derive(Default)]
pub struct Sheet {
    is_open: bool,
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

impl Sheet {
    pub fn open(&mut self) {
        self.is_open = true;
    }

    pub fn show(&mut self, hero: &mut Hero, ui: &mut Ui) {
        self.is_open ^= ui.input().key_pressed(KeyCode::KeyC);
        if !self.is_open {
            return;
        }
        let window = Panel::window("Character").wide(74).high(26).closable();
        let shown = ui.panel(window, |ui| {
            ui.stack(Stack::row().gap(1).high(Length::FILL), |ui| {
                self.show_hero(hero, ui);
                ui.rule();
                let right = Stack::column().wide(Length::Share(2));
                ui.stack(right, |ui| self.show_numbers(hero, ui));
            });
        });
        self.is_open &= !shown.is_closed();
    }

    /// Dragging the portrait turns it.
    fn show_hero(&mut self, hero: &Hero, ui: &mut Contents) {
        let looks = Stack::column().wide(Length::Share(1));
        ui.stack(looks, |ui| {
            let portrait = Portrait::of(hero.object()).turned(self.turn).zoomed(1.35);
            let touch = ui.pressable("portrait", |ui, _| {
                ui.portrait(portrait.high(23));
            });
            self.turn += touch.dragged().x * RADIANS_PER_PIXEL;
            let centred = Stack::column().aligned(Align::Middle);
            ui.stack(centred, |ui| ui.text("drag to turn"));
        });
    }

    fn show_numbers(&mut self, hero: &mut Hero, ui: &mut Contents) {
        let title = ui.theme().title;
        ui.row(|ui| {
            ui.text(Text::new("Knight of the courtyard").ink(title));
            ui.space();
            ui.text("level 4");
        });
        ui.text("");
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("Health");
            ui.meter(Meter::new(hero.health()).coloured(vec3(0.8, 0.1, 0.07)));
        });
        let weight: f32 = GEAR.iter().map(|gear| gear.kilograms).sum();
        ui.stack(Stack::row().gap(1), |ui| {
            ui.text("Burden");
            ui.meter(Meter::new(weight / 60.0).coloured(IRON));
        });
        ui.text("");
        stat(ui, "Strength", "14".to_owned());
        stat(ui, "Stature", "1.8 m".to_owned());
        stat(ui, "Pace", format!("{:.1} m/s", hero.velocity().length()));
        ui.rule();
        self.show_gear(ui);
        ui.rule();
        let gear = &GEAR[self.chosen];
        ui.text(Text::new(gear.name).ink(title));
        ui.text(Text::new(gear.story).wrapped(44));
        ui.space();
        ui.toggle("Torch is lit", &mut hero.torch_is_lit);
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
