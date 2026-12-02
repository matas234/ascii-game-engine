use engine::Glyph;
use engine::glam::{Vec2, Vec3, Vec4};

use engine::world::cloth::Cloth;
use engine::world::material::Fabric;
use engine::world::model::Model;
use engine::world::scatter::{SurfacePoint, posed_points, scatter};
use engine::world::shading::{Placement, View, placed_triangles, point_glyphs};

const SPACING: f32 = 0.45;
// The cape, in the fox's own axes at its size: it faces along -y and its
// back is about this high and wide at the shoulders.
const CAPE_COLUMNS: usize = 6;
const CAPE_ROWS: usize = 9;
const CAPE_WIDTH: f32 = 4.0;
const CAPE_LENGTH: f32 = 8.0;
const SHOULDERS_Y: f32 = -3.0;
// How far a pinned edge sits off the fox's back.
const PIN_LIFT: f32 = 0.3;
// Back points face up at least this much.
const MIN_BACK_FACING: f32 = 0.5;
const POLE_HEIGHT: f32 = 16.0;
const POLE_COLOUR: Vec4 = Vec4::new(0.55, 0.5, 0.45, 1.0);
const FLAG_COLUMNS: usize = 11;
const FLAG_ROWS: usize = 7;
const FLAG_SIZE: Vec2 = Vec2::new(9.0, 5.5);
// World units a second squared, along the wind's direction.
const WIND_STRENGTH: f32 = 140.0;
const GUST_SPEED: f32 = 0.9;

/// A sheet of cloth and the points drawn on it.
struct Sheet {
    cloth: Cloth,
    points: Vec<SurfacePoint>,
    fabric: Fabric,
}

impl Sheet {
    fn new(cloth: Cloth, fabric: Fabric) -> Self {
        let points = scatter(&Model::from_triangles(cloth.triangles()), SPACING);
        Self {
            cloth,
            points,
            fabric,
        }
    }

    fn glyphs(&self, view: &View) -> Vec<Glyph> {
        let points = posed_points(&self.points, &self.cloth.triangles());
        let still = Placement::turned(0.0, Vec3::ZERO);
        point_glyphs(&points, still, view, &self.fabric).collect()
    }
}

/// A cape pinned across the fox's shoulders and a flag on a pole, both cloth
/// blowing in the wind.
pub struct Clothes {
    cape: Sheet,
    /// The fox's surface points the cape's top edge is pinned to.
    pins: Vec<usize>,
    flag: Sheet,
    pole: Vec3,
}

impl Clothes {
    /// `fox` is the fox's points as scattered, `worn` the same points posed
    /// and placed in the world. The flag's pole stands at `pole`.
    pub fn new(
        fox: &[SurfacePoint],
        worn: &[SurfacePoint],
        wind: Vec2,
        pole: Vec3,
    ) -> Self {
        let pins = shoulder_points(fox);
        let [first, last] =
            [pins[0], pins[CAPE_COLUMNS - 1]].map(|pin| pin_at(&worn[pin]));
        let tailwards = (last - first).cross(Vec3::Z).normalize_or(Vec3::Y);
        let cape = Cloth::new(
            CAPE_COLUMNS,
            CAPE_ROWS,
            first,
            last - first,
            tailwards * CAPE_LENGTH,
        );
        let red = Fabric {
            colour: Vec3::new(0.75, 0.08, 0.06),
            stripe_colour: Vec3::new(0.9, 0.65, 0.15),
            stripes: 7.0,
        };
        Self {
            cape: Sheet::new(cape, red),
            pins,
            flag: Sheet::new(flag(wind, pole), flag_fabric()),
            pole,
        }
    }

    /// Moves the cloth on by `seconds`, the cape following the fox's `worn`
    /// points and pushed off them.
    pub fn step(&mut self, seconds: f32, worn: &[SurfacePoint], wind: Vec2, time: f32) {
        let gust = 0.75 + 0.25 * (time * GUST_SPEED).sin();
        let blowing = wind.normalize_or_zero().extend(0.0) * WIND_STRENGTH * gust;
        for (column, &pin) in self.pins.iter().enumerate() {
            let index = self.cape.cloth.index(column, 0);
            self.cape.cloth.pin(index, pin_at(&worn[pin]));
        }
        self.cape.cloth.step(seconds, blowing, worn);
        self.flag.cloth.step(seconds, blowing, &[]);
    }

    /// The cloth's triangles, which hide what is behind them.
    pub fn triangles(&self) -> Vec<[Vec3; 3]> {
        let still = Placement::turned(0.0, Vec3::ZERO);
        let mut triangles = placed_triangles(&self.cape.cloth.triangles(), still);
        triangles.extend(placed_triangles(&self.flag.cloth.triangles(), still));
        triangles
    }

    pub fn glyphs(&self, view: &View) -> Vec<Glyph> {
        let mut glyphs = self.cape.glyphs(view);
        glyphs.extend(self.flag.glyphs(view));
        glyphs.extend(pole_glyphs(self.pole));
        glyphs
    }
}

fn pin_at(point: &SurfacePoint) -> Vec3 {
    point.position + point.normal * PIN_LIFT
}

/// The points on the fox's back nearest a line across its shoulders, from
/// its left to its right.
fn shoulder_points(fox: &[SurfacePoint]) -> Vec<usize> {
    let back: Vec<usize> = (0..fox.len())
        .filter(|&index| fox[index].normal.z >= MIN_BACK_FACING)
        .collect();
    (0..CAPE_COLUMNS)
        .map(|column| {
            let across = column as f32 / (CAPE_COLUMNS - 1) as f32 - 0.5;
            let target = Vec2::new(across * CAPE_WIDTH, SHOULDERS_Y);
            let distance =
                |index: &usize| fox[*index].position.truncate().distance(target);
            *back
                .iter()
                .min_by(|first, second| distance(first).total_cmp(&distance(second)))
                .expect("the fox has a back")
        })
        .collect()
}

/// A flag on the pole, pinned along its left edge, hanging out with the
/// wind.
fn flag(wind: Vec2, pole: Vec3) -> Cloth {
    let top = pole + Vec3::new(0.0, 0.0, POLE_HEIGHT);
    let out = wind.normalize_or(Vec2::X).extend(0.0) * FLAG_SIZE.x;
    let mut cloth =
        Cloth::new(FLAG_COLUMNS, FLAG_ROWS, top, out, -Vec3::Z * FLAG_SIZE.y);
    for row in 0..FLAG_ROWS {
        let along = row as f32 / (FLAG_ROWS - 1) as f32;
        cloth.pin(cloth.index(0, row), top - Vec3::Z * FLAG_SIZE.y * along);
    }
    cloth
}

fn flag_fabric() -> Fabric {
    Fabric {
        colour: Vec3::new(0.1, 0.25, 0.8),
        stripe_colour: Vec3::new(0.9, 0.9, 0.85),
        stripes: 5.0,
    }
}

fn pole_glyphs(pole: Vec3) -> impl Iterator<Item = Glyph> {
    let marks = POLE_HEIGHT as u32;
    (0..=marks).map(move |mark| {
        let character = if mark == marks { 'o' } else { '|' };
        let at = pole + Vec3::new(0.0, 0.0, mark as f32);
        Glyph::new(character, at, POLE_COLOUR)
    })
}
