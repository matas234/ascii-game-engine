use bevy::prelude::*;
use bevy::transform::helper::TransformHelper;
use bevy_rapier3d::prelude::*;
use bevy_rapier3d::rapier::dynamics::RigidBody as RapierBody;
use glyphs::scene::Area;

use crate::body::SPIN_DAMPING;
use crate::{GRAVITY, PhysicsSystems};

/// Water over a rectangle of ground, down to whatever lies below. The entity is at the
/// middle of its surface. Draw that with a mesh of its own.
#[derive(Clone, Component, Copy, Debug, PartialEq)]
#[require(Transform)]
pub struct Water {
    pub size: Vec2,
    /// How far slow waves lift and lower floating things, in metres.
    pub swell: f32,
}

/// Marks a dynamic body that floats if it weighs less than the water it pushes aside.
/// Water sets the body's forces and damping, so push it with `ExternalImpulse` instead
/// of `ExternalForce`.
#[derive(Clone, Component, Copy, Debug, Default, PartialEq)]
pub struct Buoyant {
    submerged: f32,
}

const KILOGRAMS_PER_CUBIC_METRE: f32 = 1000.0;
/// The share of its speed a floating body loses to the water, each second.
const DRAG: f32 = 2.0;
const SPIN_DRAG: f32 = 2.5;
/// Cells along each side of a body.
const CELLS: u8 = 4;

pub(crate) fn plugin(app: &mut App) {
    app.add_systems(
        FixedPreUpdate,
        (measure, wake_for_new_water, float)
            .chain()
            .in_set(PhysicsSystems::Step)
            .after(PhysicsSet::SyncBackend)
            .before(PhysicsSet::StepSimulation),
    );
}

impl Buoyant {
    /// The share of the body that is under water, 0 to 1.
    pub fn submerged(&self) -> f32 {
        self.submerged
    }
}

/// Where water is in the world.
struct Surface {
    area: Area,
    level: f32,
    swell: f32,
}

impl Surface {
    fn new(water: &Water, middle: Vec3) -> Self {
        Self {
            area: Area::around(middle.truncate(), water.size),
            level: middle.z,
            swell: water.swell,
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

/// All water at one moment.
struct Waters {
    surfaces: Vec<Surface>,
    seconds: f32,
}

impl Waters {
    /// The deepest a point is below any surface.
    fn depth(&self, point: Vec3) -> Option<f32> {
        let surfaces = self.surfaces.iter();
        surfaces
            .filter_map(|surface| surface.depth(point, self.seconds))
            .reduce(f32::max)
    }
}

/// A body's inside as a few small cells. Water lifts each one by itself, which also
/// turns the body until it lies well.
#[derive(Component)]
struct Hollow {
    /// The middle of each cell, seen from the body.
    cells: Vec<Vec3>,
    /// How much room one cell takes up, in cubic metres.
    volume: f32,
    /// The sides of a cell.
    cell: Vec3,
}

impl Hollow {
    fn of(collider: &Collider) -> Self {
        let shape = &collider.raw;
        let bounds = shape.compute_local_aabb();
        let lowest = bounds.mins;
        let size = bounds.maxs - lowest;
        let steps =
            || (0..CELLS).map(|step| (f32::from(step) + 0.5) / f32::from(CELLS));
        let shares = steps()
            .flat_map(|x| steps().map(move |y| Vec2::new(x, y)))
            .flat_map(|flat| steps().map(move |z| flat.extend(z)));
        let mut cells: Vec<Vec3> = shares
            .map(|share| lowest + size * share)
            .filter(|&cell| shape.contains_local_point(cell))
            .collect();
        if cells.is_empty() {
            cells.push(lowest + size / 2.0);
        }
        Self {
            volume: shape.mass_properties(1.0).mass() / cells.len() as f32,
            cells,
            cell: size / f32::from(CELLS),
        }
    }

    /// Lifts and slows a body for the next step, and gives the share of it that is
    /// under water. A wet one stays awake, for the waves.
    ///
    /// The lift fits where each cell will be after the step. Fitting it to where the
    /// cells are now would feed every bob a little energy, and light bodies would never
    /// come to rest.
    fn float(&self, body: &mut RapierBody, waters: &Waters, seconds: f32) -> f32 {
        body.reset_forces(false);
        body.reset_torques(false);
        let pose = *body.position();
        // How thick a cell is from top to bottom as it is turned now, so that it gets
        // wet bit by bit.
        let upright = pose.rotation.inverse() * Vec3::Z;
        let thickness = upright.abs().dot(self.cell).max(f32::EPSILON);
        let mut wet_cells = 0.0;
        for &cell in &self.cells {
            let point = pose * cell;
            let soon = point + body.velocity_at_point(point) * seconds;
            let depth = waters.depth(soon);
            let wet =
                depth.map_or(0.0, |depth| (depth / thickness + 0.5).clamp(0.0, 1.0));
            let pushed_aside = KILOGRAMS_PER_CUBIC_METRE * self.volume * wet;
            let lift = Vec3::Z * pushed_aside * GRAVITY;
            body.add_force_at_point(lift, point, wet > 0.0);
            wet_cells += wet;
        }
        let pushed_aside = KILOGRAMS_PER_CUBIC_METRE * self.volume * wet_cells;
        let grip = pushed_aside / body.mass().max(f32::EPSILON);
        body.set_linear_damping(DRAG * grip);
        body.set_angular_damping(SPIN_DAMPING + SPIN_DRAG * grip);
        wet_cells / self.cells.len() as f32
    }
}

type HasNewShape = (With<Buoyant>, Changed<Collider>);

fn measure(mut commands: Commands, bodies: Query<(Entity, &Collider), HasNewShape>) {
    for (entity, collider) in &bodies {
        commands.entity(entity).insert(Hollow::of(collider));
    }
}

type Rapier = (
    &'static mut RapierContextSimulation,
    &'static mut RapierRigidBodySet,
);

/// Bodies at rest do not look for water by themselves.
fn wake_for_new_water(
    new: Query<(), Added<Water>>,
    bodies: Query<&RapierRigidBodyHandle, With<Buoyant>>,
    rapier: Single<Rapier, With<DefaultRapierContext>>,
) {
    if new.is_empty() {
        return;
    }
    let (mut simulation, mut set) = rapier.into_inner();
    bodies.iter().for_each(|handle| {
        simulation.islands.wake_up(&mut set.bodies, handle.0, true);
    });
}

fn float(
    time: Res<Time>,
    water: Query<(Entity, &Water)>,
    places: TransformHelper,
    mut floating: Query<(&RapierRigidBodyHandle, &Hollow, &mut Buoyant)>,
    mut rapier: Single<&mut RapierRigidBodySet, With<DefaultRapierContext>>,
) {
    let surfaces = water.iter().filter_map(|(entity, water)| {
        let place = places.compute_global_transform(entity).ok()?;
        Some(Surface::new(water, place.translation()))
    });
    let waters = Waters {
        surfaces: surfaces.collect(),
        seconds: time.elapsed_secs(),
    };
    for (handle, hollow, mut buoyant) in &mut floating {
        let body = rapier.bodies.get_mut(handle.0);
        if let Some(body) = body.filter(|body| !body.is_sleeping()) {
            buoyant.submerged = hollow.float(body, &waters, time.delta_secs());
        }
    }
}
