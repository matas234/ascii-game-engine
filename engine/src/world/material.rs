use std::f32::consts::PI;

use crate::Glyph;
use glam::{Quat, Vec2, Vec3};
use serde::Deserialize;

use crate::world::kinds::colour;
use crate::world::occlusion::ViewAxes;
use crate::world::shading::sun;

// Darkest to brightest, chosen by how much light a point gets.
const SHADES: [char; 9] = ['.', ':', '-', '=', '+', '*', '#', '%', '@'];
// The share of a glyph's colour that light takes away in full shadow. The
// character already shows how dark a point is, so the colour dims less.
const SHADOW_DIMMING: f32 = 0.5;

/// What a material knows about one point of a surface this frame.
#[derive(Clone, Copy, Debug)]
pub struct Sample<'a> {
    /// In the world.
    pub position: Vec3,
    /// In the world, unit length.
    pub normal: Vec3,
    /// Where the point is on the surface, such as texture coordinates. It
    /// moves with the surface, so patterns stay put as it turns.
    pub uv: Vec2,
    /// The surface's own colour there, linear RGB.
    pub colour: Vec3,
    /// Sunlight reaching the point, ambient included: 0 to 1.
    pub light: f32,
    /// Seconds since the scene started.
    pub time: f32,
    pub axes: ViewAxes,
    /// How the object is turned: it takes directions on the model, such as
    /// which way fur is combed, into the world.
    pub turn: Quat,
    /// How wide a character is, in world units. A character is 1 tall.
    pub character_width: f32,
    /// Where the things the game names as actors stand, such as the player.
    pub actors: &'a [Vec3],
}

/// Decides how a surface looks: the glyph for each point, or none.
pub trait Material {
    fn glyph(&self, sample: &Sample) -> Option<Glyph>;

    /// Whether both faces show, as on a thin sheet. The sample's normal then
    /// always faces the camera.
    fn two_sided(&self) -> bool {
        false
    }
}

/// The character's density shows the light, as the converter shades images.
pub struct Shaded;

impl Material for Shaded {
    fn glyph(&self, sample: &Sample) -> Option<Glyph> {
        let index = (sample.light * SHADES.len() as f32) as usize;
        let character = SHADES[index.min(SHADES.len() - 1)];
        Some(lit(character, sample))
    }
}

/// A glyph at the sample in its colour, dimmed by shadow.
pub fn lit(character: char, sample: &Sample) -> Glyph {
    let brightness = 1.0 - SHADOW_DIMMING * (1.0 - sample.light);
    let colour = (sample.colour * brightness).extend(1.0);
    Glyph::new(character, sample.position, colour)
}

/// The line character closest to a direction on screen, y up.
pub fn line_character(direction: Vec2) -> char {
    let angle = direction.y.atan2(direction.x).rem_euclid(PI);
    match ((angle / (PI / 4.0)).round() as u32) % 4 {
        0 => '-',
        1 => '/',
        2 => '|',
        _ => '\\',
    }
}

/// A repeatable number from 0 up to 1 for a point, so each point keeps its
/// own variation from frame to frame.
pub fn hash(point: Vec2) -> f32 {
    let value = (point.dot(Vec2::new(127.1, 311.7))).sin() * 43_758.547;
    value - value.floor()
}

/// Strokes lying along the surface in the combing direction, like fur or
/// hair. Shadowed fur thins to specks.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fur {
    /// The direction the fur is combed on the model, such as tailwards and
    /// down. Each point uses the part of it that lies along the surface.
    pub combed: Vec3,
}

// Below this light, fur shows as specks instead of strokes.
const FUR_SHADOW: f32 = 0.25;
// Combing seen nearly end-on reads as a tuft rather than a line.
const MIN_COMB_ON_SCREEN: f32 = 0.3;
// Each hair turns from the combing by up to this many radians either way, so
// the coat does not draw as rows of one character.
const HAIR_SPREAD: f32 = 0.45;

impl Material for Fur {
    fn glyph(&self, sample: &Sample) -> Option<Glyph> {
        if sample.light < FUR_SHADOW {
            let speck = if hash(sample.uv) < 0.5 { ',' } else { '.' };
            return Some(lit(speck, sample));
        }
        let combed = sample.turn * self.combed;
        let along = combed - sample.normal * combed.dot(sample.normal);
        let on_screen = sample.axes.on_screen(along);
        let turn = (hash(sample.uv) * 2.0 - 1.0) * HAIR_SPREAD;
        let character = if on_screen.length() < MIN_COMB_ON_SCREEN {
            '"'
        } else {
            line_character(Vec2::from_angle(turn).rotate(on_screen))
        };
        Some(lit(character, sample))
    }
}

/// Overlapping scales in offset rows, like a dragon's hide. Each scale's lower
/// rim draws as `(` and `)`, its upper half as a dim dot, and rims facing the
/// sun glint.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scales {
    /// Scales per unit of uv, across and down.
    pub per_uv: Vec2,
    #[serde(deserialize_with = "colour")]
    pub rim_colour: Vec3,
}

// Light above which a rim glints.
const GLINT_LIGHT: f32 = 0.9;
const GLINT: f32 = 0.5;
// The scale's upper part, under the row above, is this much darker.
const COVERED_DIMMING: f32 = 0.45;

impl Material for Scales {
    fn glyph(&self, sample: &Sample) -> Option<Glyph> {
        let cell = sample.uv * self.per_uv;
        let row = cell.y.floor();
        // Every other row is shifted by half a scale, like brickwork.
        let across = cell.x + 0.5 * row.rem_euclid(2.0);
        let inside = Vec2::new(across - across.floor(), cell.y - row);
        if inside.y > 0.5 {
            let mut glyph = lit('.', sample);
            glyph.colour = (glyph.colour.truncate() * COVERED_DIMMING).extend(1.0);
            return Some(glyph);
        }
        let character = if inside.x < 0.5 { '(' } else { ')' };
        let rim = Sample {
            colour: self.rim_colour,
            ..*sample
        };
        let mut glyph = lit(character, &rim);
        if sample.light > GLINT_LIGHT {
            glyph.glow = GLINT;
        }
        Some(glyph)
    }
}

/// Woven cloth in stripes across its uv. Folds show as the character
/// changes with the light: flat dashes where it is dark, dense marks where
/// it is lit.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fabric {
    #[serde(deserialize_with = "colour")]
    pub colour: Vec3,
    #[serde(deserialize_with = "colour")]
    pub stripe_colour: Vec3,
    /// Stripes from one edge of the uv to the other.
    pub stripes: f32,
}

const WEAVE: [char; 6] = ['.', '-', '~', '=', '#', '%'];

impl Material for Fabric {
    fn glyph(&self, sample: &Sample) -> Option<Glyph> {
        let stripe = (sample.uv.y * self.stripes) as u32 % 2 == 1;
        let colour = if stripe {
            self.stripe_colour
        } else {
            self.colour
        };
        let index = (sample.light * WEAVE.len() as f32) as usize;
        let woven = Sample { colour, ..*sample };
        Some(lit(WEAVE[index.min(WEAVE.len() - 1)], &woven))
    }

    fn two_sided(&self) -> bool {
        true
    }
}

/// Open water: flat water draws as dashes, sloping water as waves, and
/// where the surface reflects the sun into the camera it glints.
pub struct Ripples {
    pub colour: Vec3,
    pub foam_colour: Vec3,
    /// The surface's height at rest.
    pub level: f32,
}

// How far the surface tilts, as the sideways part of its normal, where
// dashes turn to waves and waves to double waves.
const RIPPLE_SLOPE: f32 = 0.06;
const WAVE_SLOPE: f32 = 0.2;
// How high above its rest a crest turns to foam.
const FOAM_HEIGHT: f32 = 0.12;
// How closely the sun's reflection must point at the camera to glint.
const GLINT_ALIGNMENT: f32 = 0.995;
const WATER_GLINT: f32 = 0.8;

impl Material for Ripples {
    fn glyph(&self, sample: &Sample) -> Option<Glyph> {
        let reflected = (-sun()).reflect(sample.normal);
        if reflected.dot(sample.axes.towards()) > GLINT_ALIGNMENT {
            let mut glint = lit(
                '*',
                &Sample {
                    colour: Vec3::ONE,
                    ..*sample
                },
            );
            glint.glow = WATER_GLINT;
            return Some(glint);
        }
        if sample.position.z - self.level > FOAM_HEIGHT {
            return Some(lit(
                'o',
                &Sample {
                    colour: self.foam_colour,
                    ..*sample
                },
            ));
        }
        let slope = sample.normal.truncate().length();
        let character = match slope {
            slope if slope > WAVE_SLOPE => '≈',
            slope if slope > RIPPLE_SLOPE => '~',
            _ => '-',
        };
        let water = Sample {
            colour: self.colour,
            ..*sample
        };
        Some(lit(character, &water))
    }
}

/// Grass drawn only where something stirs it: near an actor or under a
/// gust's crest. Turf on the grid stands in for the rest.
pub struct StirredGrass(pub Grass);

// How near an actor, and how strong a gust, stirs a blade.
const STIRRED_NEAR: f32 = 5.0;
const STIRRED_GUST: f32 = 0.93;

impl Material for StirredGrass {
    fn glyph(&self, sample: &Sample) -> Option<Glyph> {
        let ground = sample.position.truncate();
        let near = |actor: &Vec3| actor.truncate().distance(ground) < STIRRED_NEAR;
        let stirred = sample.actors.iter().any(near)
            || self.0.gust(ground, sample.time) > STIRRED_GUST;
        stirred.then(|| self.0.glyph(sample)).flatten()
    }
}

/// Blades of grass that lean with a wind blowing across the field in waves.
/// Short blades show as ticks, tall ones as strokes.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grass {
    #[serde(deserialize_with = "colour")]
    pub colour: Vec3,
    /// The wind's direction on the ground.
    pub wind: Vec2,
}

// How far from what tramples it grass is pushed aside, and how hard.
const TRAMPLE_REACH: f32 = 4.0;
const TRAMPLE_PUSH: f32 = 1.5;

impl Grass {
    /// The wind on the ground at `time`: -1 to 1, its crests travelling with
    /// the wind across the field.
    pub fn gust(&self, ground: Vec2, time: f32) -> f32 {
        let travel = ground.dot(self.wind.normalize_or_zero()) * GUST_WAVES;
        (travel - time * GUST_SPEED + hash(ground)).sin()
    }

    /// Which way a blade leans and how far, from the wind and from the actors
    /// walking through it.
    fn lean(&self, ground: Vec2, sample: &Sample) -> Vec2 {
        let wind = self.wind.normalize_or_zero() * self.gust(ground, sample.time);
        let trampled: Vec2 = sample
            .actors
            .iter()
            .map(|actor| pushed_aside(ground - actor.truncate()))
            .sum();
        wind + trampled
    }
}

/// How far an actor `away` pushes a blade.
fn pushed_aside(away: Vec2) -> Vec2 {
    let closeness = (1.0 - away.length() / TRAMPLE_REACH).max(0.0);
    away.normalize_or_zero() * closeness * TRAMPLE_PUSH
}

const GUST_SPEED: f32 = 1.6;
// Waves per unit of ground along the wind.
const GUST_WAVES: f32 = 0.35;
const SHORT_BLADES: f32 = 0.35;
// A blade leaning further than this, out of 1, draws slanted.
const LEAN_TO_SLANT: f32 = 0.45;

impl Material for Grass {
    fn glyph(&self, sample: &Sample) -> Option<Glyph> {
        let ground = sample.position.truncate();
        let variety = hash(ground);
        let lean = self.lean(ground, sample);
        let shade = 0.65 + 0.35 * hash(ground + Vec2::splat(7.0));
        let blade = Sample {
            colour: self.colour * shade,
            ..*sample
        };
        if variety < SHORT_BLADES {
            let tick = if lean.dot(self.wind) > 0.0 { '\'' } else { ',' };
            return Some(lit(tick, &blade));
        }
        let upright = sample.axes.on_screen(Vec3::Z);
        let leaning = upright + sample.axes.on_screen(lean.extend(0.0));
        let character = match lean.length() > LEAN_TO_SLANT {
            true => line_character(leaning),
            false => '|',
        };
        Some(lit(character, &blade))
    }
}

#[cfg(test)]
mod tests {
    use crate::Camera;

    use super::*;

    fn sample(normal: Vec3, uv: Vec2, light: f32) -> Sample<'static> {
        Sample {
            position: Vec3::ZERO,
            normal,
            uv,
            colour: Vec3::ONE,
            light,
            time: 0.0,
            axes: ViewAxes::of(&Camera::default()),
            turn: Quat::IDENTITY,
            character_width: 0.5,
            actors: &[],
        }
    }

    #[test]
    fn line_characters_follow_the_direction_on_screen() {
        assert_eq!(line_character(Vec2::X), '-');
        assert_eq!(line_character(Vec2::new(1.0, 1.0)), '/');
        assert_eq!(line_character(Vec2::new(0.1, -1.0)), '|');
        assert_eq!(line_character(Vec2::new(-1.0, 1.0)), '\\');
    }

    #[test]
    fn shaded_light_picks_the_density() {
        let bright = Shaded.glyph(&sample(Vec3::Z, Vec2::ZERO, 1.0)).unwrap();
        let dark = Shaded.glyph(&sample(Vec3::Z, Vec2::ZERO, 0.0)).unwrap();
        assert_eq!((bright.character, dark.character), ('@', '.'));
        assert!(dark.colour.x < bright.colour.x);
    }

    #[test]
    fn fur_lies_along_the_combing_seen_on_screen() {
        // Looking straight down at a surface facing up, combed east.
        // A uv whose hash is near one half, so the hair is not turned.
        let uv = (0..1000)
            .map(|step| Vec2::new(step as f32 * 0.01, 0.0))
            .find(|&uv| (hash(uv) - 0.5).abs() < 0.05)
            .unwrap();
        let fur = Fur { combed: Vec3::X };
        let glyph = fur.glyph(&sample(Vec3::Z, uv, 0.9)).unwrap();
        assert_eq!(glyph.character, '-');
        let diagonal = Fur {
            combed: Vec3::new(1.0, 1.0, 0.0),
        };
        let glyph = diagonal.glyph(&sample(Vec3::Z, uv, 0.9)).unwrap();
        assert_eq!(glyph.character, '/');
        let shadowed = fur.glyph(&sample(Vec3::Z, Vec2::ZERO, 0.1)).unwrap();
        assert!(matches!(shadowed.character, ',' | '.'));
    }

    #[test]
    fn scales_alternate_rims_and_offset_their_rows() {
        let scales = Scales {
            per_uv: Vec2::ONE,
            rim_colour: Vec3::ONE,
        };
        let at = |u: f32, v: f32| {
            let glyph = scales.glyph(&sample(Vec3::Z, Vec2::new(u, v), 0.5));
            glyph.unwrap().character
        };
        assert_eq!((at(0.25, 0.25), at(0.75, 0.25)), ('(', ')'));
        assert_eq!(at(0.25, 0.75), '.');
        assert_eq!(at(0.25, 1.25), ')', "the next row is half a scale over");
    }

    #[test]
    fn fabric_stripes_alternate_down_the_sheet() {
        let fabric = Fabric {
            colour: Vec3::X,
            stripe_colour: Vec3::Y,
            stripes: 4.0,
        };
        let at = |v: f32| fabric.glyph(&sample(Vec3::Z, Vec2::new(0.5, v), 1.0));
        assert_eq!(at(0.1).unwrap().colour.x, 1.0);
        assert_eq!(at(0.3).unwrap().colour.y, 1.0);
        assert!(fabric.two_sided());
    }

    #[test]
    fn water_draws_its_slope() {
        let ripples = Ripples {
            colour: Vec3::Z,
            foam_colour: Vec3::ONE,
            level: 0.0,
        };
        let flat = ripples.glyph(&sample(Vec3::Z, Vec2::ZERO, 0.5)).unwrap();
        assert_eq!(flat.character, '-');
        let tilted = Vec3::new(0.0, 0.6, 1.0).normalize();
        let wave = ripples.glyph(&sample(tilted, Vec2::ZERO, 0.5)).unwrap();
        assert_eq!(wave.character, '≈');
        let mut crest = sample(Vec3::Z, Vec2::ZERO, 0.5);
        crest.position.z = 0.5;
        assert_eq!(ripples.glyph(&crest).unwrap().character, 'o');
    }

    #[test]
    fn trampled_grass_leans_away() {
        let grass = Grass {
            colour: Vec3::Y,
            wind: Vec2::ZERO,
        };
        let trampled = Sample {
            actors: &[Vec3::ZERO],
            ..sample(Vec3::Z, Vec2::ZERO, 1.0)
        };
        let lean = grass.lean(Vec2::new(1.0, 0.0), &trampled);
        assert!(lean.x > 1.0 && lean.y.abs() < 1e-6, "{lean}");
        assert_eq!(grass.lean(Vec2::new(9.0, 0.0), &trampled), Vec2::ZERO);
    }

    #[test]
    fn grass_points_keep_their_blade_from_frame_to_frame() {
        let grass = Grass {
            colour: Vec3::Y,
            wind: Vec2::X,
        };
        let mut blade = sample(Vec3::Z, Vec2::ZERO, 0.8);
        blade.position = Vec3::new(3.0, 4.0, 0.0);
        let first = grass.glyph(&blade).unwrap();
        let again = grass.glyph(&blade).unwrap();
        assert_eq!(first, again);
    }
}
