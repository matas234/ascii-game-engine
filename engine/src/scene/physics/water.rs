use glam::{Vec2, Vec3};
use rapier3d::prelude::{Collider, RigidBody, Vector};

use super::convert::{from_rapier, to_rapier};
use super::{GRAVITY, SPIN_DAMPING};
use crate::scene::Area;
use crate::scene::registry::Registry;

slotmap::new_key_type! {
    /// Names a stretch of water in a world.
    pub struct WaterId;
}

/// Water over a rectangle of ground, down to whatever lies below. Moving bodies that
/// weigh less than the water they push aside float in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Water {
    pub area: Area,
    /// The height of its surface.
    pub level: f32,
    /// How far slow waves lift and lower floating things, in metres.
    pub swell: f32,
}

const KILOGRAMS_PER_CUBIC_METRE: f32 = 1000.0;
/// The share of its speed a floating body loses to the water, each second.
const DRAG: f32 = 2.0;
const SPIN_DRAG: f32 = 2.5;
/// Cells along each side of a body.
const CELLS: u8 = 4;

impl Water {
    pub(crate) fn moved(self, by: Vec3) -> Self {
        Self {
            area: self.area.moved(by.truncate()),
            level: self.level + by.z,
            ..self
        }
    }

    /// How far a point is below the surface, if it is over the water's ground.
    fn depth(&self, point: Vec3, seconds: f32) -> Option<f32> {
        let ground = point.truncate();
        let is_over = ground.cmpge(self.area.lowest).all()
            && ground.cmple(self.area.highest).all();
        is_over.then(|| self.level + self.swell * wave(ground, seconds) - point.z)
    }
}

/// Two slow waves that cross, from -1 to 1.
fn wave(ground: Vec2, seconds: f32) -> f32 {
    let along = (ground.x * 1.3 + seconds * 1.7).sin();
    let across = (ground.y * 1.1 - seconds * 1.3).sin();
    (along + across) / 2.0
}

#[derive(Default)]
pub(super) struct Waters {
    waters: Registry<WaterId, Water>,
    seconds: f32,
}

impl Waters {
    pub fn add(&mut self, water: Water) -> WaterId {
        self.waters.insert(water)
    }

    pub fn remove(&mut self, id: WaterId) {
        self.waters.remove(id);
    }

    pub fn contains(&self, id: WaterId) -> bool {
        self.waters.contains_key(id)
    }

    pub fn start_list(&mut self) {
        self.waters.start_list();
    }

    pub fn end_list(&mut self) -> Vec<WaterId> {
        self.waters.end_list()
    }

    pub fn advance(&mut self, seconds: f32) {
        self.seconds += seconds;
    }

    /// The deepest a point is below any surface.
    fn depth(&self, point: Vec3) -> Option<f32> {
        let depths = self.waters.values();
        depths
            .filter_map(|water| water.depth(point, self.seconds))
            .reduce(f32::max)
    }
}

/// A body's inside as a few small cells. Water lifts each one by itself, which also
/// turns the body until it lies well.
#[derive(Clone)]
pub(super) struct Hollow {
    /// The middle of each cell, seen from the body.
    cells: Vec<Vec3>,
    /// How much room one cell takes up, in cubic metres.
    volume: f32,
    /// The sides of a cell.
    cell: Vec3,
    /// The share of the body that is under water.
    pub submerged: f32,
}

impl Hollow {
    pub fn of(collider: &Collider) -> Self {
        let bounds = collider.shape().compute_local_aabb();
        let lowest = from_rapier(bounds.mins);
        let size = from_rapier(bounds.maxs) - lowest;
        let steps =
            || (0..CELLS).map(|step| (f32::from(step) + 0.5) / f32::from(CELLS));
        let shares = steps()
            .flat_map(|x| steps().map(move |y| Vec2::new(x, y)))
            .flat_map(|flat| steps().map(move |z| flat.extend(z)));
        let mut cells: Vec<Vec3> = shares
            .map(|share| lowest + size * share)
            .filter(|&cell| collider.shape().contains_local_point(to_rapier(cell)))
            .collect();
        if cells.is_empty() {
            cells.push(lowest + size / 2.0);
        }
        Self {
            volume: collider.volume() / cells.len() as f32,
            cells,
            cell: size / f32::from(CELLS),
            submerged: 0.0,
        }
    }

    /// Lifts and slows a body for the next step. A wet one stays awake, for the waves.
    ///
    /// The lift fits where each cell will be after the step. Fitting it to where the
    /// cells are now would feed every bob a little energy, and light bodies would never
    /// come to rest.
    pub fn float(&mut self, body: &mut RigidBody, waters: &Waters, seconds: f32) {
        if body.is_sleeping() {
            return;
        }
        body.reset_forces(false);
        body.reset_torques(false);
        let pose = *body.position();
        // How thick a cell is from top to bottom as it is turned now, so that it gets
        // wet bit by bit.
        let upright = from_rapier(pose.rotation.inverse() * Vector::Z);
        let thickness = upright.abs().dot(self.cell).max(f32::EPSILON);
        let mut wet_cells = 0.0;
        for &cell in &self.cells {
            let point = pose * to_rapier(cell);
            let soon = point + body.velocity_at_point(point) * seconds;
            let depth = waters.depth(from_rapier(soon));
            let wet =
                depth.map_or(0.0, |depth| (depth / thickness + 0.5).clamp(0.0, 1.0));
            let pushed_aside = KILOGRAMS_PER_CUBIC_METRE * self.volume * wet;
            body.add_force_at_point(
                Vector::Z * pushed_aside * GRAVITY,
                point,
                wet > 0.0,
            );
            wet_cells += wet;
        }
        self.submerged = wet_cells / self.cells.len() as f32;
        let pushed_aside = KILOGRAMS_PER_CUBIC_METRE * self.volume * wet_cells;
        let grip = pushed_aside / body.mass().max(f32::EPSILON);
        body.set_linear_damping(DRAG * grip);
        body.set_angular_damping(SPIN_DAMPING + SPIN_DRAG * grip);
    }
}
