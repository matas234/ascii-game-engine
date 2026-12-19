mod portraits;

use glam::{Affine3A, Mat4, Vec2, Vec3};
use slotmap::Key;

use super::frame_layout::{
    FrameUniform, ItemRecord, JointRecord, LightRecord, MOST_FIELD_AREAS, MOST_MIRRORS,
    MaterialRecord, NO_JOINTS, WindRecord, rows,
};
use super::glyph_grid::GridView;
use super::shadow::ShadowView;
use super::texture_pool::TexturePool;
use crate::asset::{JointPose, ModelKey, Rig};
use crate::material::{Layout, MaterialIndex, Outline};
use crate::scene::{
    Camera, Light, LightPlace, MirrorPlane, Object, ObjectId, Role, StoredModel, View,
    World,
};
use crate::ui::Rect;

/// One frame of a world, flattened for the graphics card.
pub(crate) struct FrameScene {
    pub camera: Camera,
    pub view: View,
    magnification: f32,
    /// Where the character grid of scenery starts, in pixels.
    scenery_grid: [i32; 2],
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
    /// Each has a part of the page to itself.
    pub portraits: Vec<PortraitDraws>,
}

/// One portrait in a panel.
pub(crate) struct PortraitDraws {
    /// In pixels of the page.
    pub area: Rect,
    pub parts: Vec<Draw>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Draw {
    pub item: u32,
    pub model: ModelKey,
    pub part: usize,
    pub kind: usize,
}

/// How many glyphs and anchors the buffers have room for.
#[derive(Clone, Copy)]
pub(crate) struct Capacities {
    pub glyphs: u32,
    pub anchors: u32,
}

/// An object ready to be drawn, once for itself and once for each mirror. Its place is
/// local to the view.
struct Placed<'a> {
    stored: &'a StoredModel,
    textures: &'a TexturePool,
    matrix: Affine3A,
    origin: Vec3,
    /// From there to where the object really is, less than a pixel away.
    snapped_off: Vec3,
    role: Role,
    number: u32,
    first_joint: u32,
}

impl FrameScene {
    pub fn new(
        world: &World,
        textures: &TexturePool,
        seen: &GridView,
        between: f32,
        capacities: Capacities,
    ) -> Self {
        let view = &seen.view;
        let shadow = ShadowView::new(&seen.world_view, seen.camera.focus, &world.sky);
        let mut scene = Self {
            camera: seen.camera,
            view: *view,
            magnification: seen.placement.magnification,
            scenery_grid: seen.origin.to_array(),
            uniform: uniform(world, seen, &shadow, between, capacities),
            items: Vec::new(),
            materials: Vec::new(),
            settings: Vec::new(),
            lights: Vec::new(),
            joints: Vec::new(),
            draws: Draws::default(),
        };
        scene.add_materials(world);
        scene.add_field_areas(world);
        scene.add_objects(world, textures, view, between);
        scene.add_lights(world, between);
        scene
    }

    fn add_materials(&mut self, world: &World) {
        for stored in world.materials.iter() {
            let look = stored.look();
            self.materials.push(MaterialRecord {
                cell: look.size.pixels(),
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
                size: look.size.index() as u32,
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

    fn add_objects(
        &mut self,
        world: &World,
        textures: &TexturePool,
        view: &View,
        between: f32,
    ) {
        let visible = world.objects().iter().filter(|(_, object)| object.visible);
        let placed: Vec<Placed> = visible
            .filter_map(|(id, object)| {
                let stored = world.models().get(object.model)?;
                let number = number_of(id);
                Some(self.place((object, stored, number), textures, view, between))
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
        (object, stored, number): (&Object, &'a StoredModel, u32),
        textures: &'a TexturePool,
        view: &View,
        between: f32,
    ) -> Placed<'a> {
        let mut transform = object.between(between);
        let position = view.local(transform.position);
        transform.position = match object.role {
            Role::Actor => view.local_snapped(position),
            Role::Scenery => position,
        };
        let first_joint = match stored.model.rig() {
            Some(rig) => self.add_joints(rig, &object.pose(rig, between)),
            None => NO_JOINTS,
        };
        Placed {
            stored,
            textures,
            matrix: transform.matrix(),
            origin: transform.position,
            snapped_off: position - transform.position,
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
            let origin = self.grid_origin(object, &Affine3A::IDENTITY, view);
            let draw = self.add_item(object, part, &object.matrix, origin, 0);
            self.nudge_last(object.snapped_off, view);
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
        let origin = self.grid_origin(object, reflection, view);
        for part in 0..object.stored.materials.len() {
            if !self.is_mirror(object, part) {
                let draw = self.add_item(object, part, &matrix, origin, mirror);
                let off = reflection.transform_vector3(object.snapped_off);
                self.nudge_last(off, view);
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
        let texture = object.stored.model.parts()[part].texture.as_ref();
        self.items.push(ItemRecord {
            rows: rows(matrix),
            grid_origin,
            material: material as u32,
            first_joint: object.first_joint,
            object: object.number * (MOST_MIRRORS as u32 + 1) + mirror,
            mirror,
            portrait_metre: 0.0,
            texture: object.textures.layer_of(texture),
            nudge: Vec2::ZERO,
            padding: [0; 2],
        });
        Draw {
            item,
            model: object.stored.model.key(),
            part,
            kind: self.materials[material].kind as usize,
        }
    }

    /// The page is too coarse for things that move on a magnified screen, so glyphs go
    /// on to the nearest whole pixel of the screen.
    fn nudge_last(&mut self, off: Vec3, view: &View) {
        let Some(item) = self.items.last_mut() else {
            return;
        };
        let metres = Vec2::new(off.dot(view.axes.right), -off.dot(view.axes.up));
        let on_screen = metres * view.pixels_per_metre * self.magnification;
        item.nudge = on_screen.round() / self.magnification;
    }

    /// Actors carry their own grid along. All scenery shares one.
    fn grid_origin(
        &self,
        object: &Placed,
        reflection: &Affine3A,
        view: &View,
    ) -> [i32; 2] {
        match object.role {
            Role::Scenery => self.scenery_grid,
            Role::Actor => {
                let origin = reflection.transform_point3(object.origin);
                view.local_to_pixels(origin).round().as_ivec2().to_array()
            }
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
        let bounds = self.stored.model.bounds();
        let matrix = *reflection * self.matrix;
        let scale = self.matrix.x_axis.length();
        view.sees_local(
            matrix.transform_point3(bounds.centre),
            bounds.radius * scale,
        )
    }

    /// Whether any of the object is on the side of a mirror that it shows.
    fn is_before(&self, mirror: &MirrorPlane) -> bool {
        let bounds = self.stored.model.bounds();
        let centre = self.matrix.transform_point3(bounds.centre);
        let radius = bounds.radius * self.matrix.x_axis.length();
        (centre - mirror.point).dot(mirror.normal) > -radius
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

/// Stays with an object as others come and go, because shaders pick characters by it.
fn number_of(object: ObjectId) -> u32 {
    // The low half is the object's place in the slot map.
    object.data().as_ffi() as u32
}

fn light_position(world: &World, light: &Light, between: f32) -> Option<Vec3> {
    match light.place {
        LightPlace::At(position) => Some(position),
        LightPlace::Joint(joint) => {
            let matrix = world.skeletons().matrix(joint, between)?;
            Some(matrix.translation.into())
        }
    }
}

fn uniform(
    world: &World,
    GridView { camera, view, .. }: &GridView,
    shadow: &ShadowView,
    between: f32,
    capacities: Capacities,
) -> FrameUniform {
    // How far depth moves over one metre into the screen, at the focus.
    let depth_at = |point: Vec3| view.projection.project_point3(point).z;
    let focus = view.local(camera.focus);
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
        eye: view.local(view.eye),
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
        padding: [0; 2],
        origin: view.origin,
        more_padding: 0,
        wind: WindRecord::new(&world.wind, world.gust_drift_between(between)),
        mirror_planes: [[0.0; 4]; MOST_MIRRORS],
        field_areas: [[0.0; 4]; MOST_FIELD_AREAS],
    }
}

// The layouts promise this; a mismatch would scramble every shader's input.
const _: () = assert!(size_of::<FrameUniform>() == 3 * size_of::<Mat4>() + 192 + 320);
