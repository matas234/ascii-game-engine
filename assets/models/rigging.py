"""Helpers shared by the model scripts: meshes, armatures, poses and actions."""

import math
from collections.abc import Callable, Iterable, Sequence
from dataclasses import dataclass, field
from itertools import accumulate, pairwise
from pathlib import Path

import bmesh
import bpy
from bpy_extras import anim_utils
from mathutils import Matrix, Quaternion, Vector

FRAMES_PER_SECOND = 30
SHARP_EDGE_ANGLE = math.radians(48)

Color = tuple[float, float, float]
Weights = dict[str, float]
WeightRule = Callable[[Vector, Vector], Weights]
"""Maps a vertex and the centre of its ring to bone weights."""


@dataclass(frozen=True)
class Section:
    """One elliptical ring of a loft; `ridge` pushes out its front vertex."""

    center: Vector
    half_width: float
    half_depth: float
    ridge: float = 0.0


@dataclass(frozen=True)
class Underside:
    """Gives the back `segments` of every ring their own material."""

    material: str
    segments: int


@dataclass(frozen=True)
class LoftStyle:
    material: str
    front: Vector
    segments: int = 8
    squareness: float = 2.0
    underside: Underside | None = None
    start_tip: Vector | None = None
    end_tip: Vector | None = None


@dataclass(frozen=True)
class SheetPoint:
    position: Vector
    uv: tuple[float, float]
    weights: Weights


@dataclass(frozen=True)
class Corner:
    vertex: int
    uv: tuple[float, float]


@dataclass(frozen=True)
class Face:
    corners: tuple[Corner, ...]
    material: str


@dataclass(frozen=True)
class BoneSpec:
    name: str
    head: Vector
    tail: Vector
    parent: str | None


@dataclass(frozen=True)
class Ring:
    vertices: list[int]
    arc: list[float]
    v: float


def rigid(bone: str) -> WeightRule:
    return lambda _vertex, _center: {bone: 1.0}


def smoothstep(value: float) -> float:
    clamped = min(max(value, 0.0), 1.0)
    return clamped * clamped * (3 - 2 * clamped)


def blend_weights(first: Weights, second: Weights, amount: float) -> Weights:
    blended = {bone: weight * (1 - amount) for bone, weight in first.items()}
    for bone, weight in second.items():
        blended[bone] = blended.get(bone, 0.0) + weight * amount
    return {bone: weight for bone, weight in blended.items() if weight > 1e-4}


def chain_weights(
    names: Sequence[str], joints: Sequence[float], distance: float, softness: float
) -> Weights:
    """Weights along a bone chain whose joints sit at the given distances.

    `softness` is the share of each half bone that blends into its neighbour.
    """
    for index in range(1, len(names)):
        before = (joints[index] - joints[index - 1]) / 2 * softness
        after = (joints[index + 1] - joints[index]) / 2 * softness
        if distance < joints[index] - before:
            return {names[index - 1]: 1.0}
        if distance <= joints[index] + after:
            share = (distance - joints[index] + before) / (before + after)
            return blend_weights(
                {names[index - 1]: 1.0}, {names[index]: 1.0}, smoothstep(share)
            )
    return {names[-1]: 1.0}


def distance_along(points: Sequence[Vector], position: Vector) -> float:
    """Arc length of the point on a polyline that is closest to `position`."""
    best_gap, best_distance, travelled = math.inf, 0.0, 0.0
    for start, end in pairwise(points):
        edge = end - start
        share = (position - start).dot(edge) / edge.length_squared
        share = min(max(share, 0.0), 1.0)
        gap = (position - start - edge * share).length
        if gap < best_gap:
            best_gap, best_distance = gap, travelled + edge.length * share
        travelled += edge.length
    return best_distance


def along_chain(
    names: Sequence[str], points: Sequence[Vector], softness: float = 1.0
) -> WeightRule:
    joints = cumulative_lengths(points)
    return lambda _vertex, center: chain_weights(
        names, joints, distance_along(points, center), softness
    )


def cumulative_lengths(points: Sequence[Vector]) -> list[float]:
    steps = ((end - start).length for start, end in pairwise(points))
    return list(accumulate(steps, initial=0.0))


def signed_power(value: float, exponent: float) -> float:
    return math.copysign(abs(value) ** exponent, value)


def ring_points(section: Section, tangent: Vector, style: LoftStyle) -> list[Vector]:
    """Superellipse around the section, starting at the front."""
    front = (style.front - tangent * style.front.dot(tangent)).normalized()
    side = front.cross(tangent)
    exponent = 2 / style.squareness
    points = []
    for index in range(style.segments):
        angle = math.tau * index / style.segments
        depth = signed_power(math.cos(angle), exponent) * section.half_depth
        width = signed_power(math.sin(angle), exponent) * section.half_width
        ridge = section.ridge if index == 0 else 0.0
        points.append(section.center + front * (depth + ridge) + side * width)
    return points


def tangents(points: Sequence[Vector]) -> list[Vector]:
    last = len(points) - 1
    return [
        (points[min(index + 1, last)] - points[max(index - 1, 0)]).normalized()
        for index in range(len(points))
    ]


@dataclass
class MeshBuilder:
    vertices: list[Vector] = field(default_factory=list)
    weights: list[Weights] = field(default_factory=list)
    faces: list[Face] = field(default_factory=list)

    def add_vertex(self, position: Vector, weights: Weights) -> int:
        self.vertices.append(position)
        self.weights.append(weights)
        return len(self.vertices) - 1

    def loft(
        self,
        sections: Sequence[Section],
        style: LoftStyle,
        weigh: WeightRule,
        v_start: float = 0.0,
    ) -> None:
        """Closed tube through the sections, with UVs measured in metres."""
        centers = [section.center for section in sections]
        lengths = cumulative_lengths(centers)
        rings = [
            self._add_ring(section, tangent, style, weigh, v_start + length)
            for section, tangent, length in zip(sections, tangents(centers), lengths)
        ]
        for upper, lower in pairwise(rings):
            self._bridge(upper, lower, style)
        self._cap(rings[0], style.start_tip or centers[0], style, weigh, -1)
        self._cap(rings[-1], style.end_tip or centers[-1], style, weigh, 1)

    def _add_ring(
        self,
        section: Section,
        tangent: Vector,
        style: LoftStyle,
        weigh: WeightRule,
        v: float,
    ) -> Ring:
        points = ring_points(section, tangent, style)
        vertices = [
            self.add_vertex(point, weigh(point, section.center)) for point in points
        ]
        return Ring(vertices, cumulative_lengths([*points, points[0]]), v)

    def _bridge(self, upper: Ring, lower: Ring, style: LoftStyle) -> None:
        count = style.segments
        for index in range(count):
            following = (index + 1) % count
            material = segment_material(index, style)
            near, far = segment_span(upper, index, style)
            low_near, low_far = segment_span(lower, index, style)
            corners = (
                Corner(upper.vertices[index], (near, upper.v)),
                Corner(upper.vertices[following], (far, upper.v)),
                Corner(lower.vertices[following], (low_far, lower.v)),
                Corner(lower.vertices[index], (low_near, lower.v)),
            )
            self.faces.append(Face(corners, material))

    def _cap(
        self,
        ring: Ring,
        tip: Vector,
        style: LoftStyle,
        weigh: WeightRule,
        direction: int,
    ) -> None:
        rim = self.vertices[ring.vertices[0]]
        center = self.add_vertex(tip, weigh(tip, tip))
        tip_v = ring.v + direction * (tip - rim).length
        for index in range(style.segments):
            following = (index + 1) % style.segments
            near, far = segment_span(ring, index, style)
            corners = (
                Corner(ring.vertices[index], (near, ring.v)),
                Corner(ring.vertices[following], (far, ring.v)),
                Corner(center, ((near + far) / 2, tip_v)),
            )
            self.faces.append(Face(corners, segment_material(index, style)))

    def sheet(
        self, grid: Sequence[Sequence[SheetPoint]], thickness: float, material: str
    ) -> None:
        """Closed slab around a grid, so it survives back-face culling."""
        normals = sheet_normals(grid)
        top, bottom = (
            [
                [
                    Corner(
                        self.add_vertex(
                            point.position + normal * offset, point.weights
                        ),
                        point.uv,
                    )
                    for point, normal in zip(row, normal_row)
                ]
                for row, normal_row in zip(grid, normals)
            ]
            for offset in (thickness / 2, -thickness / 2)
        )
        for layer in (top, bottom):
            self._add_quads(layer, material)
        self._add_quads([sheet_border(top), sheet_border(bottom)], material)

    def _add_quads(self, grid: Sequence[Sequence[Corner]], material: str) -> None:
        for upper, lower in pairwise(grid):
            for (a, d), (b, c) in pairwise(zip(upper, lower)):
                self.faces.append(Face((a, b, c, d), material))

    def build(
        self, name: str, colors: dict[str, Color], armature: bpy.types.Object
    ) -> bpy.types.Object:
        mesh = bpy.data.meshes.new(name)
        polygons = [[corner.vertex for corner in face.corners] for face in self.faces]
        mesh.from_pydata(self.vertices, [], polygons)
        self._assign_uvs(mesh)
        self._assign_materials(mesh, colors)
        finish_normals(mesh)
        model = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(model)
        self._assign_weights(model)
        model.parent = armature
        model.modifiers.new("Armature", "ARMATURE").object = armature
        return model

    def _assign_uvs(self, mesh: bpy.types.Mesh) -> None:
        corners = (corner for face in self.faces for corner in face.corners)
        coordinates = [value for corner in corners for value in corner.uv]
        mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", coordinates)

    def _assign_materials(self, mesh: bpy.types.Mesh, colors: dict[str, Color]) -> None:
        used = {face.material for face in self.faces}
        slots = [name for name in colors if name in used]
        for name in slots:
            mesh.materials.append(make_material(name, colors[name]))
        indices = [slots.index(face.material) for face in self.faces]
        mesh.polygons.foreach_set("material_index", indices)

    def _assign_weights(self, model: bpy.types.Object) -> None:
        for vertex, weights in enumerate(self.weights):
            total = sum(weights.values())
            for bone, weight in weights.items():
                group = model.vertex_groups.get(bone)
                group = group or model.vertex_groups.new(name=bone)
                group.add([vertex], weight / total, "REPLACE")


def is_underside(index: int, style: LoftStyle) -> bool:
    if style.underside is None:
        return False
    offset = abs(index + 0.5 - style.segments / 2)
    return offset < style.underside.segments / 2


def segment_material(index: int, style: LoftStyle) -> str:
    if style.underside and is_underside(index, style):
        return style.underside.material
    return style.material


def segment_span(ring: Ring, index: int, style: LoftStyle) -> tuple[float, float]:
    """U range of a segment, measured from the middle of its own material.

    The seam therefore falls where the materials meet, or at the back.
    """
    total = ring.arc[-1]
    shift = 0.0 if index < style.segments / 2 else total
    if is_underside(index, style):
        shift = total / 2
    return ring.arc[index] - shift, ring.arc[index + 1] - shift


def sheet_border(grid: Sequence[Sequence[Corner]]) -> list[Corner]:
    right = [row[-1] for row in grid[1:]]
    bottom = list(reversed(grid[-1][:-1]))
    left = [row[0] for row in reversed(grid[:-1])]
    return [*grid[0], *right, *bottom, *left]


def sheet_normals(grid: Sequence[Sequence[SheetPoint]]) -> list[list[Vector]]:
    by_row = [tangents([point.position for point in row]) for row in grid]
    by_column = [
        tangents([point.position for point in column]) for column in zip(*grid)
    ]
    return [
        [
            across.cross(by_column[column][row]).normalized()
            for column, across in enumerate(across_row)
        ]
        for row, across_row in enumerate(by_row)
    ]


def make_material(name: str, color: Color) -> bpy.types.Material:
    existing = bpy.data.materials.get(name)
    if existing:
        return existing
    material = bpy.data.materials.new(name)
    material.diffuse_color = (*color, 1.0)
    material.use_backface_culling = True
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*color, 1.0)
    shader.inputs["Roughness"].default_value = 0.6
    return material


def finish_normals(mesh: bpy.types.Mesh) -> None:
    """Every shell is closed, so recalculating always points normals outwards."""
    editable = bmesh.new()
    editable.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(editable, faces=editable.faces)
    editable.to_mesh(mesh)
    editable.free()
    mesh.polygons.foreach_set("use_smooth", [True] * len(mesh.polygons))
    mesh.set_sharp_from_angle(angle=SHARP_EDGE_ANGLE)


def reset_scene() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = FRAMES_PER_SECOND


def build_armature(name: str, bones: Iterable[BoneSpec]) -> bpy.types.Object:
    armature = bpy.data.objects.new(name, bpy.data.armatures.new(name))
    bpy.context.scene.collection.objects.link(armature)
    bpy.context.view_layer.objects.active = armature
    bpy.ops.object.mode_set(mode="EDIT")
    for spec in bones:
        bone = armature.data.edit_bones.new(spec.name)
        bone.head, bone.tail = spec.head, spec.tail
        if spec.parent:
            bone.parent = armature.data.edit_bones[spec.parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    for pose_bone in armature.pose.bones:
        pose_bone.rotation_mode = "QUATERNION"
    return armature


def bone_chain(
    names: Sequence[str], points: Sequence[Vector], parent: str | None
) -> list[BoneSpec]:
    parents = [parent, *names[:-1]]
    return [
        BoneSpec(name, head, tail, owner)
        for name, (head, tail), owner in zip(names, pairwise(points), parents)
    ]


def rotation_about(axis: Vector, degrees: float) -> Quaternion:
    return Quaternion(axis, math.radians(degrees))


def limb_frame(direction: Vector, pole: Vector) -> Matrix:
    forward = direction.normalized()
    side = forward.cross(pole).normalized()
    return Matrix((forward, side, forward.cross(side))).transposed()


@dataclass
class Pose:
    """Bone rotations and offsets along the armature's axes, not bone axes."""

    armature: bpy.types.Object
    rotations: dict[str, Quaternion] = field(default_factory=dict)
    offsets: dict[str, Vector] = field(default_factory=dict)

    def turn(self, bone: str, axis: Vector, degrees: float) -> None:
        current = self.rotations.get(bone, Quaternion())
        self.rotations[bone] = rotation_about(axis, degrees) @ current

    def rotate(self, bone: str, x: float = 0, y: float = 0, z: float = 0) -> None:
        for axis, degrees in zip(Matrix.Identity(3), (x, y, z)):
            self.turn(bone, axis, degrees)

    def move(self, bone: str, offset: Vector) -> None:
        self.offsets[bone] = offset

    def motion(self, bone: str | None) -> Matrix:
        """Transform that carries a bone from its rest place to this pose."""
        if bone is None:
            return Matrix.Identity(4)
        rest = self.armature.data.bones[bone]
        pivot = rest.head_local
        offset = self.offsets.get(bone, Vector())
        rotation = self.rotations.get(bone, Quaternion()).to_matrix().to_4x4()
        local = (
            Matrix.Translation(pivot + offset) @ rotation @ Matrix.Translation(-pivot)
        )
        return self.motion(rest.parent.name if rest.parent else None) @ local

    def set_world_rotation(self, bone: str, rotation: Quaternion) -> None:
        parent = self.armature.data.bones[bone].parent
        inherited = self.motion(parent.name if parent else None).to_quaternion()
        self.rotations[bone] = inherited.inverted() @ rotation

    def reach(self, upper: str, lower: str, target: Vector, pole: Vector) -> None:
        """Two-bone IK that puts the end of `lower` on `target`."""
        bones = self.armature.data.bones
        hip, knee = bones[upper].head_local, bones[lower].head_local
        thigh, shin = knee - hip, bones[lower].tail_local - knee
        start = self.motion(bones[upper].parent.name) @ hip
        bent = knee_position(start, target, thigh.length, shin.length, pole)
        for bone, rest, goal in (
            (upper, thigh, bent - start),
            (lower, shin, target - bent),
        ):
            turned = limb_frame(goal, pole) @ limb_frame(rest, pole).transposed()
            self.set_world_rotation(bone, turned.to_quaternion())


def knee_position(
    start: Vector, target: Vector, upper: float, lower: float, pole: Vector
) -> Vector:
    line = target - start
    reach = min(line.length, (upper + lower) * 0.998)
    along = (upper**2 - lower**2 + reach**2) / (2 * reach)
    height = math.sqrt(max(upper**2 - along**2, 0.0))
    direction = line.normalized()
    outward = (pole - direction * pole.dot(direction)).normalized()
    return start + direction * along + outward * height


@dataclass(frozen=True)
class Clip:
    """A loop: `pose_at` takes a phase and must match itself at 0 and 1."""

    name: str
    frames: int
    pose_at: Callable[[float], Pose]


def bake_clip(armature: bpy.types.Object, clip: Clip, moving: Sequence[str]) -> None:
    action = bpy.data.actions.new(clip.name)
    animation = armature.animation_data or armature.animation_data_create()
    animation.action = action
    for frame in range(clip.frames + 1):
        key_pose(armature, clip.pose_at(frame / clip.frames), moving, frame)
    action.use_frame_range, action.use_cyclic = True, True
    action.frame_start, action.frame_end = 0, clip.frames
    make_linear(action, animation.action_slot)
    stash_action(animation, action)


def key_pose(
    armature: bpy.types.Object, pose: Pose, moving: Sequence[str], frame: int
) -> None:
    for bone in armature.pose.bones:
        rest = bone.bone.matrix_local.to_quaternion()
        rotation = pose.rotations.get(bone.name, Quaternion())
        local = rest.inverted() @ rotation @ rest
        if frame > 0:
            local.make_compatible(bone.rotation_quaternion)
        bone.rotation_quaternion = local
        bone.keyframe_insert("rotation_quaternion", frame=frame)
        if bone.name in moving:
            offset = pose.offsets.get(bone.name, Vector())
            bone.location = rest.inverted() @ offset
            bone.keyframe_insert("location", frame=frame)


def make_linear(action: bpy.types.Action, slot: bpy.types.ActionSlot) -> None:
    channels = anim_utils.action_get_channelbag_for_slot(action, slot)
    for curve in channels.fcurves:
        for key in curve.keyframe_points:
            key.interpolation = "LINEAR"


def stash_action(animation: bpy.types.AnimData, action: bpy.types.Action) -> None:
    """The glTF exporter only finds actions that sit on an NLA track."""
    slot = animation.action_slot
    track = animation.nla_tracks.new()
    track.name = action.name
    strip = track.strips.new(action.name, 0, action)
    strip.action_slot = slot
    track.mute = True
    animation.action = None


def save_model(armature: bpy.types.Object, frames: int, path: Path) -> None:
    for bone in armature.pose.bones:
        bone.rotation_quaternion = Quaternion()
        bone.location = Vector()
    scene = bpy.context.scene
    scene.frame_start, scene.frame_end = 0, frames
    scene.frame_set(0)
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(path), compress=True)
