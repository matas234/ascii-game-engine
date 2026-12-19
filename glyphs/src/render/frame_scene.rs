mod portraits;

use bevy::asset::AssetId;
use bevy::mesh::Mesh;
use glam::{Affine3A, Mat4, Vec3};

use super::frame_layout::{
    FrameUniform, ItemRecord, JointRecord, LightRecord, MOST_FIELD_AREAS, MOST_MIRRORS,
    MaterialRecord, NO_JOINTS, WindRecord, rows,
};
use super::glyph_grid::GridView;
use super::moment::{Moment, PartShape, PlacedPart, Skin, SkinIndex, ThingPart};
use super::shadow::ShadowView;
use super::texture_pool::TexturePool;
use crate::material::{Layout, MaterialIndex, Materials, Outline};
use crate::model::{MeshLibrary, PartMesh};
use crate::picture::Rect;
use crate::scene::{Fields, GridRole, MirrorPlane, View};

/// One frame, flattened for the graphics card.
pub(crate) struct FrameScene {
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
    /// Each has a part of the picture to itself.
    pub portraits: Vec<PortraitDraws>,
}

/// One portrait in a panel.
pub(crate) struct PortraitDraws {
    /// In pixels of the picture.
    pub area: Rect,
    pub parts: Vec<Draw>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Draw {
    pub item: u32,
    pub mesh: AssetId<Mesh>,
    pub kind: usize,
}

/// How many glyphs and anchors the buffers have room for.
#[derive(Clone, Copy)]
pub(crate) struct Capacities {
    pub glyphs: u32,
    pub anchors: u32,
}

/// A part ready to be drawn, once for itself and once for each mirror. Its place is
/// local to the view.
struct ReadyPart<'a> {
    part: &'a ThingPart,
    mesh: &'a PartMesh,
    texture: u32,
    role: GridRole,
    /// The same for all parts of a thing.
    number: u32,
    matrix: Affine3A,
    origin: Vec3,
    first_joint: u32,
}

/// What every part needs to become ready.
struct Stock<'a> {
    meshes: &'a MeshLibrary,
    textures: &'a TexturePool,
    /// Of each skin.
    first_joints: Vec<u32>,
}

/// Where a thing is drawn and how it is told apart from others.
#[derive(Clone, Copy)]
struct Spot {
    place: Affine3A,
    role: GridRole,
    number: u32,
}

impl FrameScene {
    pub fn new(
        moment: &Moment,
        textures: &TexturePool,
        capacities: Capacities,
    ) -> Self {
        let seen = &moment.seen;
        let shadow = ShadowView::new(&seen.view, seen.camera.focus, moment.sky);
        let mut scene = Self {
            scenery_grid: seen.origin.to_array(),
            uniform: uniform(moment, seen, &shadow, capacities),
            items: Vec::new(),
            materials: Vec::new(),
            settings: Vec::new(),
            lights: Vec::new(),
            joints: Vec::new(),
            draws: Draws::default(),
        };
        scene.add_materials(moment.materials);
        scene.add_field_areas(moment.fields);
        let stock = Stock {
            meshes: moment.meshes,
            textures,
            first_joints: scene.add_skins(&moment.skins),
        };
        scene.add_parts(&moment.parts, &stock, &seen.view);
        scene.add_portraits(&moment.portraits, &stock, seen);
        scene.add_lights(moment);
        scene
    }

    fn add_materials(&mut self, materials: &Materials) {
        for stored in materials.iter() {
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

    fn add_field_areas(&mut self, fields: &Fields) {
        fields.iter().for_each(|(_, field)| {
            let (low, high) = (field.area.lowest, field.area.highest);
            let area = [low.x, low.y, high.x, high.y];
            self.uniform.field_areas[field.layer as usize] = area;
        });
    }

    fn add_parts(&mut self, parts: &[PlacedPart], stock: &Stock, view: &View) {
        let ready = parts
            .iter()
            .filter_map(|placed| stock.ready(&placed.part, Spot::of(placed, view)));
        let ready: Vec<ReadyPart> = ready.collect();
        ready.iter().for_each(|part| self.add_part(part, view));
        let mirrors = self.visible_mirrors(&ready, view);
        for (number, mirror) in (1..).zip(&mirrors) {
            self.add_images(&ready, mirror, number, view);
        }
    }

    /// Gives each skin's first joint.
    fn add_skins(&mut self, skins: &[Skin]) -> Vec<u32> {
        let first_joints = skins.iter().map(|Skin(matrices)| {
            let first = self.joints.len() as u32;
            let records = matrices
                .iter()
                .map(|matrix| JointRecord { rows: rows(matrix) });
            self.joints.extend(records);
            first
        });
        first_joints.collect()
    }

    fn add_part(&mut self, part: &ReadyPart, view: &View) {
        let origin = self.grid_origin(part, &Affine3A::IDENTITY, view);
        let draw = self.add_item(part, &part.matrix, origin, 0);
        self.draws.shadows.push(draw);
        if !part.is_seen(&Affine3A::IDENTITY, view) {
            return;
        }
        match self.is_mirror(part) {
            true => self.draws.mirrors.push(draw),
            false => self.draws.visible.push(draw),
        }
    }

    /// Adds what is seen in the mirror with this number. Numbers start at 1.
    fn add_images(
        &mut self,
        parts: &[ReadyPart],
        mirror: &MirrorPlane,
        number: u32,
        view: &View,
    ) {
        self.uniform.mirror_planes[number as usize - 1] = mirror.equation().to_array();
        let reflection = Affine3A::from_mat4(mirror.reflection());
        let reflected = parts.iter().filter(|part| {
            part.is_before(mirror)
                && part.is_seen(&reflection, view)
                && !self.is_mirror(part)
        });
        let reflected: Vec<_> = reflected.collect();
        for part in reflected {
            let origin = self.grid_origin(part, &reflection, view);
            let matrix = reflection * part.matrix;
            let draw = self.add_item(part, &matrix, origin, number);
            self.draws.mirrored.push(draw);
        }
    }

    fn add_item(
        &mut self,
        ready: &ReadyPart,
        matrix: &Affine3A,
        grid_origin: [i32; 2],
        mirror: u32,
    ) -> Draw {
        let MaterialIndex(material) = ready.part.material;
        let item = self.items.len() as u32;
        self.items.push(ItemRecord {
            rows: rows(matrix),
            grid_origin,
            material: material as u32,
            first_joint: ready.first_joint,
            object: ready.number * (MOST_MIRRORS as u32 + 1) + mirror,
            mirror,
            portrait_metre: 0.0,
            texture: ready.texture,
        });
        Draw {
            item,
            mesh: ready.part.mesh,
            kind: self.materials[material].kind as usize,
        }
    }

    /// Actors carry their own grid along. All scenery shares one.
    fn grid_origin(
        &self,
        ready: &ReadyPart,
        reflection: &Affine3A,
        view: &View,
    ) -> [i32; 2] {
        match ready.role {
            GridRole::Scenery => self.scenery_grid,
            GridRole::Actor => {
                let origin = reflection.transform_point3(ready.origin);
                view.local_to_pixels(origin).round().as_ivec2().to_array()
            }
        }
    }

    fn is_mirror(&self, ready: &ReadyPart) -> bool {
        let MaterialIndex(material) = ready.part.material;
        self.materials[material].is_mirror == 1
    }

    fn visible_mirrors(&self, parts: &[ReadyPart], view: &View) -> Vec<MirrorPlane> {
        parts
            .iter()
            .filter(|part| self.is_mirror(part))
            .filter(|part| part.is_seen(&Affine3A::IDENTITY, view))
            .filter_map(ReadyPart::mirror_plane)
            .filter(|plane| plane.normal.dot(view.axes.forward) < 0.0)
            .take(MOST_MIRRORS)
            .collect()
    }

    fn add_lights(&mut self, moment: &Moment) {
        let lights = moment.lights.iter().map(|placed| LightRecord {
            position: placed.position,
            radius: placed.light.radius,
            colour: placed.light.colour * placed.light.strength,
            casts_shadows: placed.light.casts_shadows.into(),
        });
        self.lights = lights.collect();
        self.uniform.light_count = self.lights.len() as u32;
    }
}

impl Spot {
    fn of(placed: &PlacedPart, view: &View) -> Self {
        let mut thing = placed.thing;
        thing.translation = match placed.role {
            GridRole::Scenery => view.local(thing.translation),
            GridRole::Actor => view.local_snapped(view.local(thing.translation)),
        };
        Self {
            place: thing.compute_affine(),
            role: placed.role,
            number: placed.number,
        }
    }
}

impl<'a> Stock<'a> {
    /// `None` if the mesh is gone.
    fn ready(&self, part: &'a ThingPart, spot: Spot) -> Option<ReadyPart<'a>> {
        let Spot {
            place,
            role,
            number,
        } = spot;
        let mesh = self.meshes.get(part.mesh)?;
        let (matrix, first_joint) = match &part.shape {
            PartShape::Rigid(from_thing) => (place * *from_thing, NO_JOINTS),
            PartShape::Skinned(SkinIndex(skin)) => (place, self.first_joints[*skin]),
        };
        Some(ReadyPart {
            part,
            mesh,
            texture: self.textures.layer_of(mesh.texture.as_ref()),
            role,
            number,
            matrix,
            origin: place.translation.into(),
            first_joint,
        })
    }
}

impl ReadyPart<'_> {
    fn is_seen(&self, reflection: &Affine3A, view: &View) -> bool {
        let centre = reflection.transform_point3(self.centre());
        view.sees_local(centre, self.radius())
    }

    /// Whether any of the part is on the side of a mirror that it shows.
    fn is_before(&self, mirror: &MirrorPlane) -> bool {
        (self.centre() - mirror.point).dot(mirror.normal) > -self.radius()
    }

    fn centre(&self) -> Vec3 {
        self.matrix.transform_point3(self.mesh.bounds.centre)
    }

    fn radius(&self) -> f32 {
        let axes = self.matrix.matrix3;
        let [x, y, z] = [axes.x_axis, axes.y_axis, axes.z_axis].map(|a| a.length());
        self.mesh.bounds.radius * x.max(y).max(z)
    }

    /// The plane a mirror lies in, taken from its first corner.
    fn mirror_plane(&self) -> Option<MirrorPlane> {
        let corner = self.mesh.vertices.first()?;
        let normal = self.matrix.transform_vector3(corner.normal);
        Some(MirrorPlane {
            point: self.matrix.transform_point3(corner.position),
            normal: normal.normalize_or(Vec3::Z),
        })
    }
}

fn uniform(
    moment: &Moment,
    GridView { camera, view, .. }: &GridView,
    shadow: &ShadowView,
    capacities: Capacities,
) -> FrameUniform {
    // How far depth moves over one metre into the screen, at the focus.
    let depth_at = |point: Vec3| view.projection.project_point3(point).z;
    let focus = view.local(camera.focus);
    let depth_per_metre = depth_at(focus + view.axes.forward) - depth_at(focus);
    let sky = moment.sky;
    FrameUniform {
        view_projection: view.projection,
        inverse_view_projection: view.projection.inverse(),
        shadow_projection: shadow.projection,
        right: view.axes.right,
        seconds: moment.seconds,
        up: view.axes.up,
        pixels_per_metre: view.pixels_per_metre,
        forward: view.axes.forward,
        depth_per_metre,
        eye: view.local(view.eye),
        light_count: 0,
        sun_direction: sky.sun_direction.normalize_or(Vec3::NEG_Z),
        glyph_capacity: capacities.glyphs,
        sun_colour: sky.sun_colour,
        anchor_capacity: capacities.anchors,
        ambient: sky.ambient,
        shadow_texel: shadow.texel_metres,
        ground_ambient: sky.ground_ambient,
        orthographic: view.orthographic.into(),
        size: view.size,
        padding: [0; 2],
        origin: view.origin,
        more_padding: 0,
        wind: WindRecord::new(moment.wind, moment.gust_drift),
        mirror_planes: [[0.0; 4]; MOST_MIRRORS],
        field_areas: [[0.0; 4]; MOST_FIELD_AREAS],
    }
}

// The layouts promise this; a mismatch would scramble every shader's input.
const _: () = assert!(size_of::<FrameUniform>() == 3 * size_of::<Mat4>() + 192 + 320);
