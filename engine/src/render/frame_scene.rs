use glam::{Affine3A, Mat4, Vec3};

use super::frame_layout::{
    FrameUniform, ItemRecord, JointRecord, LightRecord, MOST_FIELD_AREAS, MOST_MIRRORS,
    MaterialRecord, NO_JOINTS, rows,
};
use super::shadow::ShadowView;
use crate::asset::{JointPose, Model, Rig};
use crate::material::{Layout, MaterialIndex, Outline};
use crate::scene::{
    Light, LightPlace, MirrorPlane, ModelId, Object, ObjectId, Role, StoredModel, View,
    World,
};

/// One frame of a world, flattened for the graphics card.
pub(crate) struct FrameScene {
    pub view: View,
    pub uniform: FrameUniform,
    pub items: Vec<ItemRecord>,
    pub materials: Vec<MaterialRecord>,
    pub settings: Vec<u32>,
    pub lights: Vec<LightRecord>,
    pub joints: Vec<JointRecord>,
    pub draws: Draws,
}

/// What to draw, sorted by when it has to be drawn.
#[derive(Default)]
pub(crate) struct Draws {
    pub visible: Vec<Draw>,
    /// Also has things off the screen, whose shadows may reach it.
    pub shadows: Vec<Draw>,
    pub mirrors: Vec<Draw>,
    /// The world's images in those mirrors.
    pub mirrored: Vec<Draw>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Draw {
    pub item: u32,
    pub model: ModelId,
    pub part: usize,
    pub kind: usize,
}

/// How many glyphs and anchors the buffers have room for.
#[derive(Clone, Copy)]
pub(crate) struct Capacities {
    pub glyphs: u32,
    pub anchors: u32,
}

/// An object ready to be drawn, once for itself and once for each mirror.
struct Placed<'a> {
    stored: &'a StoredModel,
    model: ModelId,
    matrix: Affine3A,
    origin: Vec3,
    role: Role,
    number: u32,
    first_joint: u32,
}

impl FrameScene {
    pub fn new(
        world: &World,
        view: &View,
        between: f32,
        capacities: Capacities,
    ) -> Self {
        let shadow = ShadowView::new(view, world.camera.focus, &world.sky);
        let mut scene = Self {
            view: *view,
            uniform: uniform(world, view, &shadow, between, capacities),
            items: Vec::new(),
            materials: Vec::new(),
            settings: Vec::new(),
            lights: Vec::new(),
            joints: Vec::new(),
            draws: Draws::default(),
        };
        scene.add_materials(world, view);
        scene.add_field_areas(world);
        scene.add_objects(world, view, between);
        scene.add_lights(world, between);
        scene
    }

    fn add_materials(&mut self, world: &World, view: &View) {
        for stored in world.materials.iter() {
            let look = stored.look();
            let size = world.camera.glyph_size(look.size, view);
            self.materials.push(MaterialRecord {
                cell: size.pixels(),
                kind: stored.kind.0 as u32,
                settings: self.settings.len() as u32,
                layout: match look.layout {
                    Layout::Grid => 0,
                    Layout::Surface => 1,
                    Layout::Bare => 2,
                },
                outline: match look.outline {
                    Outline::None => 0,
                    Outline::Silhouette => 1,
                    Outline::Creases => 2,
                },
                size: size.index() as u32,
                is_mirror: look.mirror.into(),
            });
            stored.write_settings(&mut self.settings);
        }
    }

    fn add_field_areas(&mut self, world: &World) {
        world.fields.iter().for_each(|(_, field)| {
            let (low, high) = (field.area.lowest, field.area.highest);
            let area = [low.x, low.y, high.x, high.y];
            self.uniform.field_areas[field.layer as usize] = area;
        });
    }

    fn add_objects(&mut self, world: &World, view: &View, between: f32) {
        let visible = world.objects().values().filter(|object| object.visible);
        let placed: Vec<Placed> = (0..)
            .zip(visible)
            .filter_map(|(number, object)| {
                let stored = world.models().get(object.model)?;
                Some(self.place(object, stored, number, view, between))
            })
            .collect();
        placed
            .iter()
            .for_each(|object| self.add_object(object, view));
        let mirrors = self.visible_mirrors(&placed, view);
        for (number, mirror) in (0..).zip(&mirrors) {
            self.uniform.mirror_planes[number] = mirror.equation().to_array();
            let reflection = Affine3A::from_mat4(mirror.reflection());
            placed
                .iter()
                .filter(|object| object.is_before(mirror))
                .for_each(|object| {
                    self.add_image(object, &reflection, number as u32 + 1, view);
                });
        }
    }

    fn place<'a>(
        &mut self,
        object: &Object,
        stored: &'a StoredModel,
        number: u32,
        view: &View,
        between: f32,
    ) -> Placed<'a> {
        let mut transform = object.between(between);
        if object.role == Role::Actor {
            transform.position = view.snapped(transform.position);
        }
        let first_joint = match stored.model.rig() {
            Some(rig) => self.add_joints(rig, &pose(object, rig, between)),
            None => NO_JOINTS,
        };
        Placed {
            stored,
            model: object.model,
            matrix: transform.matrix(),
            origin: transform.position,
            role: object.role,
            number,
            first_joint,
        }
    }

    fn add_joints(&mut self, rig: &Rig, pose: &[JointPose]) -> u32 {
        let first = self.joints.len() as u32;
        let records = rig.matrices(pose).into_iter().map(|matrix| JointRecord {
            rows: rows(&matrix),
        });
        self.joints.extend(records);
        first
    }

    fn add_object(&mut self, object: &Placed, view: &View) {
        let is_seen = object.is_seen(&Affine3A::IDENTITY, view);
        for part in 0..object.stored.materials.len() {
            let origin = object.grid_origin(&Affine3A::IDENTITY, view);
            let draw = self.add_item(object, part, &object.matrix, origin, 0);
            self.draws.shadows.push(draw);
            if !is_seen {
                continue;
            }
            match self.is_mirror(object, part) {
                true => self.draws.mirrors.push(draw),
                false => self.draws.visible.push(draw),
            }
        }
    }

    fn add_image(
        &mut self,
        object: &Placed,
        reflection: &Affine3A,
        mirror: u32,
        view: &View,
    ) {
        if !object.is_seen(reflection, view) {
            return;
        }
        let matrix = *reflection * object.matrix;
        let origin = object.grid_origin(reflection, view);
        for part in 0..object.stored.materials.len() {
            if !self.is_mirror(object, part) {
                let draw = self.add_item(object, part, &matrix, origin, mirror);
                self.draws.mirrored.push(draw);
            }
        }
    }

    fn add_item(
        &mut self,
        object: &Placed,
        part: usize,
        matrix: &Affine3A,
        grid_origin: [i32; 2],
        mirror: u32,
    ) -> Draw {
        let MaterialIndex(material) = object.stored.materials[part];
        let item = self.items.len() as u32;
        self.items.push(ItemRecord {
            rows: rows(matrix),
            grid_origin,
            material: material as u32,
            first_joint: object.first_joint,
            object: object.number * (MOST_MIRRORS as u32 + 1) + mirror,
            mirror,
            seed: 0.0,
            padding: 0,
        });
        Draw {
            item,
            model: object.model,
            part,
            kind: self.materials[material].kind as usize,
        }
    }

    fn is_mirror(&self, object: &Placed, part: usize) -> bool {
        let MaterialIndex(material) = object.stored.materials[part];
        self.materials[material].is_mirror == 1
    }

    fn visible_mirrors(&self, placed: &[Placed], view: &View) -> Vec<MirrorPlane> {
        placed
            .iter()
            .filter(|object| object.is_seen(&Affine3A::IDENTITY, view))
            .flat_map(|object| {
                let parts = 0..object.stored.materials.len();
                parts
                    .filter(|&part| self.is_mirror(object, part))
                    .filter_map(|part| object.mirror_plane(part))
            })
            .filter(|plane| plane.normal.dot(view.axes.forward) < 0.0)
            .take(MOST_MIRRORS)
            .collect()
    }

    fn add_lights(&mut self, world: &World, between: f32) {
        let lights = world.lights().filter_map(|light| {
            let position = light_position(world, light, between)?;
            Some(LightRecord {
                position,
                radius: light.radius,
                colour: light.colour * light.strength,
                casts_shadows: light.casts_shadows.into(),
            })
        });
        self.lights = lights.collect();
        self.uniform.light_count = self.lights.len() as u32;
    }
}

impl Placed<'_> {
    fn is_seen(&self, reflection: &Affine3A, view: &View) -> bool {
        let bounds = self.stored.bounds;
        let matrix = *reflection * self.matrix;
        let scale = self.matrix.x_axis.length();
        view.sees(
            matrix.transform_point3(bounds.centre),
            bounds.radius * scale,
        )
    }

    /// Whether any of the object is on the side of a mirror that it shows.
    fn is_before(&self, mirror: &MirrorPlane) -> bool {
        let bounds = self.stored.bounds;
        let centre = self.matrix.transform_point3(bounds.centre);
        let radius = bounds.radius * self.matrix.x_axis.length();
        (centre - mirror.point).dot(mirror.normal) > -radius
    }

    fn grid_origin(&self, reflection: &Affine3A, view: &View) -> [i32; 2] {
        let origin = match self.role {
            Role::Scenery => Vec3::ZERO,
            Role::Actor => self.origin,
        };
        let pixels = view.to_pixels(reflection.transform_point3(origin));
        pixels.round().as_ivec2().to_array()
    }

    /// The plane a mirror part lies in, taken from its first corner.
    fn mirror_plane(&self, part: usize) -> Option<MirrorPlane> {
        let corner = self.stored.model.parts()[part].vertices.first()?;
        let normal = self.matrix.transform_vector3(corner.normal);
        Some(MirrorPlane {
            point: self.matrix.transform_point3(corner.position),
            normal: normal.normalize_or(Vec3::Z),
        })
    }
}

fn pose(object: &Object, rig: &Rig, between: f32) -> Vec<JointPose> {
    match &object.animation {
        Some(animation) => animation.pose(rig, between),
        None => rig.rest_pose(),
    }
}

fn light_position(world: &World, light: &Light, between: f32) -> Option<Vec3> {
    match &light.place {
        LightPlace::At(position) => Some(*position),
        LightPlace::Joint { object, joint } => {
            joint_position(world, *object, joint, between)
        }
    }
}

fn joint_position(
    world: &World,
    object: ObjectId,
    joint: &str,
    between: f32,
) -> Option<Vec3> {
    let object = world.object(object)?;
    let model: &Model = world.model(object.model)?;
    let rig = model.rig()?;
    let in_model = rig.model_transforms(&pose(object, rig, between));
    let joint = in_model.get(rig.joint(joint)?)?;
    let matrix = object.between(between).matrix() * *joint;
    Some(matrix.translation.into())
}

fn uniform(
    world: &World,
    view: &View,
    shadow: &ShadowView,
    between: f32,
    capacities: Capacities,
) -> FrameUniform {
    // How far depth moves over one metre into the screen, at the focus.
    let depth_at = |point: Vec3| view.projection.project_point3(point).z;
    let focus = world.camera.focus;
    let depth_per_metre = depth_at(focus + view.axes.forward) - depth_at(focus);
    FrameUniform {
        view_projection: view.projection,
        inverse_view_projection: view.projection.inverse(),
        shadow_projection: shadow.projection,
        right: view.axes.right,
        seconds: world.seconds_between(between),
        up: view.axes.up,
        pixels_per_metre: view.pixels_per_metre,
        forward: view.axes.forward,
        depth_per_metre,
        eye: view.eye,
        light_count: 0,
        sun_direction: world.sky.sun_direction.normalize_or(Vec3::NEG_Z),
        glyph_capacity: capacities.glyphs,
        sun_colour: world.sky.sun_colour,
        anchor_capacity: capacities.anchors,
        ambient: world.sky.ambient,
        shadow_texel: shadow.texel_metres,
        ground_ambient: world.sky.ground_ambient,
        orthographic: view.orthographic.into(),
        size: view.size,
        wind: world.wind.to_array(),
        mirror_planes: [[0.0; 4]; MOST_MIRRORS],
        field_areas: [[0.0; 4]; MOST_FIELD_AREAS],
    }
}

// The layouts promise this; a mismatch would scramble every shader's input.
const _: () = assert!(size_of::<FrameUniform>() == 3 * size_of::<Mat4>() + 144 + 320);
