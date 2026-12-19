"""Builds dragon.blend: a horned, winged dragon with Idle, Roar and Bite."""

import math
import sys
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.append(str(Path(__file__).parent))

import bpy
from mathutils import Quaternion, Vector

from rigging import (
    BoneSpec,
    Clip,
    LoftStyle,
    MeshBuilder,
    Pose,
    Section,
    SheetPoint,
    Underside,
    Weights,
    along_chain,
    bake_clip,
    blend_weights,
    bone_chain,
    build_armature,
    chain_weights,
    cumulative_lengths,
    reset_scene,
    rigid,
    save_model,
    smoothstep,
    tangents,
)

COLORS = {
    "scales": (0.09, 0.25, 0.16),
    "belly": (0.62, 0.46, 0.24),
    "membrane": (0.42, 0.09, 0.06),
    "horn": (0.74, 0.67, 0.52),
    "eye": (1.00, 0.68, 0.05),
}

UP = Vector((0, 0, 1))
FORWARD = Vector((0, -1, 0))
BACK = Vector((0, 1, 0))

BODY_SEGMENTS = 14
BELLY = Underside("belly", 4)
RINGS_PER_ROW = 2

# Nose to tail: y, z, half width, half height.
BODY_ROWS = (
    (-3.231, 2.541, 0.122, 0.073),
    (-3.109, 2.589, 0.189, 0.122),
    (-2.816, 2.699, 0.220, 0.146),
    (-2.548, 2.821, 0.268, 0.195),
    (-2.279, 2.931, 0.366, 0.262),
    (-2.035, 2.955, 0.329, 0.281),
    (-1.840, 2.870, 0.220, 0.226),
    (-1.700, 2.680, 0.185, 0.210),
    (-1.570, 2.420, 0.200, 0.230),
    (-1.400, 2.120, 0.245, 0.280),
    (-1.160, 1.870, 0.342, 0.389),
    (-0.820, 1.710, 0.471, 0.504),
    (-0.420, 1.630, 0.567, 0.598),
    (0.050, 1.620, 0.500, 0.500),
    (0.500, 1.640, 0.410, 0.410),
    (0.920, 1.630, 0.420, 0.420),
    (1.320, 1.540, 0.320, 0.330),
    (1.660, 1.370, 0.240, 0.245),
    (2.000, 1.160, 0.185, 0.190),
    (2.340, 0.950, 0.145, 0.150),
    (2.680, 0.770, 0.110, 0.115),
    (3.020, 0.650, 0.080, 0.085),
    (3.343, 0.590, 0.055, 0.055),
    (3.556, 0.580, 0.035, 0.030),
)
NAPE_ROW = 6
TAIL_BONES = 7

NECK = [f"neck_{index + 1}" for index in range(4)]
TAIL = [f"tail_{index + 1}" for index in range(TAIL_BONES)]
NECK_JOINTS = [
    Vector((0, y, z))
    for y, z in (
        (-0.92, 1.75),
        (-1.32, 2.02),
        (-1.55, 2.38),
        (-1.70, 2.68),
        (-1.84, 2.87),
    )
]
NOSE = Vector((0, -3.231, 2.541))
WAIST = Vector((0, 0.50, 1.64))
MIDRIFF = Vector((0, -0.15, 1.62))
TAIL_ROOT = Vector((0, 1.15, 1.58))
JAW_HINGE = Vector((0, -2.108, 2.736))
RIB_CENTER_Y = -0.45
WINGS = ("a", "b", "c")


@dataclass(frozen=True)
class Side:
    """The dragon faces -Y, so its left is +X."""

    suffix: str
    sign: int

    def name(self, bone: str) -> str:
        return f"{bone}.{self.suffix}"

    def place(self, x: float, y: float, z: float) -> Vector:
        return Vector((x * self.sign, y, z))

    def axis(self, x: float, y: float, z: float) -> Vector:
        """Mirrors a rotation axis, which flips the other two components."""
        return Vector((x, y * self.sign, z * self.sign))


LEFT = Side("L", 1)
RIGHT = Side("R", -1)
SIDES = (LEFT, RIGHT)


@dataclass(frozen=True)
class Leg:
    """Rows run hip to ankle: x, y, z, half width, half depth."""

    bones: tuple[str, ...]
    joints: tuple[tuple[float, float, float], ...]
    rows: tuple[tuple[float, ...], ...]
    parent: str
    knee_direction: Vector


FRONT_LEG = Leg(
    bones=("arm", "forearm", "hand"),
    joints=((0.45, -0.60, 1.50), (0.62, -0.33, 0.92), (0.64, -0.60, 0.20)),
    rows=(
        (0.250, -0.620, 1.740, 0.152, 0.234),
        (0.450, -0.570, 1.520, 0.222, 0.328),
        (0.570, -0.450, 1.200, 0.187, 0.234),
        (0.620, -0.340, 0.940, 0.146, 0.164),
        (0.630, -0.420, 0.680, 0.129, 0.140),
        (0.640, -0.530, 0.400, 0.105, 0.111),
        (0.640, -0.600, 0.200, 0.117, 0.117),
        (0.640, -0.630, 0.090, 0.105, 0.105),
    ),
    parent="chest",
    knee_direction=BACK,
)
HIND_LEG = Leg(
    bones=("thigh", "shin", "hock", "foot"),
    joints=(
        (0.42, 0.85, 1.55),
        (0.62, 0.55, 0.95),
        (0.65, 1.02, 0.50),
        (0.66, 0.88, 0.16),
    ),
    rows=(
        (0.260, 0.900, 1.840, 0.146, 0.269),
        (0.420, 0.840, 1.550, 0.246, 0.403),
        (0.550, 0.680, 1.200, 0.213, 0.302),
        (0.620, 0.570, 0.960, 0.157, 0.190),
        (0.640, 0.780, 0.730, 0.123, 0.146),
        (0.650, 1.000, 0.510, 0.095, 0.112),
        (0.655, 0.950, 0.320, 0.090, 0.095),
        (0.660, 0.880, 0.160, 0.112, 0.112),
        (0.660, 0.850, 0.080, 0.101, 0.090),
    ),
    parent="hips",
    knee_direction=FORWARD,
)
LEGS = (FRONT_LEG, HIND_LEG)

SHOULDER = (0.34, -0.42, 1.98)
ELBOW = (0.95, 0.10, 2.55)
WRIST = (1.35, -0.60, 3.25)
FLANK = (0.34, 1.05, 1.86)
# Knuckle and tip of each wing finger.
FINGERS = {
    "a": ((2.00, 0.10, 3.80), (2.65, 1.30, 3.40)),
    "b": ((1.90, 0.45, 3.25), (2.25, 1.90, 2.35)),
    "c": ((1.65, 0.50, 2.65), (1.65, 1.90, 1.60)),
}


@dataclass(frozen=True)
class Spike:
    radius: float
    bone: str
    points: tuple[tuple[float, float, float], ...]


MAIN_HORN = Spike(
    0.135,
    "head",
    (
        (0.195, -2.084, 3.102),
        (0.305, -1.791, 3.321),
        (0.439, -1.401, 3.443),
        (0.512, -1.010, 3.565),
        (0.525, -0.718, 3.785),
    ),
)
CHEEK_HORN = Spike(
    0.085,
    "head",
    ((0.268, -2.133, 2.858), (0.488, -1.864, 2.833), (0.634, -1.523, 2.955)),
)
BROW_HORN = Spike(
    0.06,
    "head",
    ((0.232, -2.450, 3.053), (0.305, -2.255, 3.236), (0.329, -2.035, 3.321)),
)
TEETH = (
    Spike(0.036, "head", ((0.146, -3.084, 2.541), (0.152, -3.097, 2.333))),
    Spike(0.032, "head", ((0.183, -2.792, 2.614), (0.195, -2.792, 2.443))),
    Spike(0.036, "jaw", ((0.116, -3.011, 2.443), (0.122, -3.036, 2.638))),
    Spike(0.032, "jaw", ((0.171, -2.670, 2.528), (0.183, -2.682, 2.699))),
)
HEAD_SPIKES = (MAIN_HORN, CHEEK_HORN, BROW_HORN, *TEETH)


def blend_rows(
    points: Sequence[Sequence[float]], steps: int
) -> list[tuple[float, ...]]:
    """Catmull-Rom through table rows, so few rows give a smooth body."""
    last = len(points) - 1
    blended = []
    for index in range(last):
        window = [points[min(max(index + step, 0), last)] for step in (-1, 0, 1, 2)]
        blended += [
            tuple(catmull_rom(values, step / steps) for values in zip(*window))
            for step in range(steps)
        ]
    return [*blended, tuple(points[-1])]


def catmull_rom(values: Sequence[float], t: float) -> float:
    before, start, end, after = values
    return 0.5 * (
        2 * start
        + (end - before) * t
        + (2 * before - 5 * start + 4 * end - after) * t**2
        + (3 * start - before - 3 * end + after) * t**3
    )


def body_sections() -> list[Section]:
    return [
        Section(Vector((0, y, z)), width, height)
        for y, z, width, height in blend_rows(BODY_ROWS, RINGS_PER_ROW)
    ]


def tail_joints() -> list[Vector]:
    """Evenly spaced joints along the drawn centre line of the tail."""
    line = [section.center for section in body_sections()]
    line = [TAIL_ROOT, *(point for point in line if point.y > TAIL_ROOT.y + 0.05)]
    lengths = cumulative_lengths(line)
    return [
        point_at(line, lengths, lengths[-1] * index / TAIL_BONES)
        for index in range(TAIL_BONES + 1)
    ]


def point_at(
    line: Sequence[Vector], lengths: Sequence[float], distance: float
) -> Vector:
    for index in range(1, len(line)):
        if distance <= lengths[index]:
            span = lengths[index] - lengths[index - 1]
            share = (distance - lengths[index - 1]) / span
            return line[index - 1].lerp(line[index], share)
    return line[-1]


def body_weights(vertex: Vector, center: Vector) -> Weights:
    names = ["head", *reversed(NECK), "chest", "spine", "hips", *TAIL]
    joints = [NOSE, *reversed(NECK_JOINTS), MIDRIFF, WAIST, *tail_joints()]
    weights = along_chain(names, joints)(vertex, center)
    return blend_weights(weights, rib_weights(vertex), rib_share(vertex))


def rib_weights(vertex: Vector) -> Weights:
    return {"ribs.L" if vertex.x > 0 else "ribs.R": 1.0}


def rib_share(vertex: Vector) -> float:
    """Strongest on the flanks of the chest, nothing along spine and belly."""
    along = 1 - smoothstep(abs(vertex.y - RIB_CENTER_Y) / 0.75)
    return 0.9 * along * smoothstep(abs(vertex.x) / 0.45)


def trunk_bones() -> list[BoneSpec]:
    hips = Vector((0, 0.90, 1.63))
    ribs = [
        BoneSpec(
            side.name("ribs"),
            side.place(0.25, RIB_CENTER_Y, 1.6),
            side.place(0.50, RIB_CENTER_Y, 1.6),
            "chest",
        )
        for side in SIDES
    ]
    return [
        BoneSpec("root", Vector(), Vector((0, 0, 0.4)), None),
        *bone_chain(
            ["hips", "spine", "chest"], [hips, WAIST, MIDRIFF, NECK_JOINTS[0]], "root"
        ),
        *bone_chain([*NECK, "head"], [*NECK_JOINTS, NOSE], "chest"),
        BoneSpec("jaw", JAW_HINGE, Vector((0, -3.060, 2.419)), "head"),
        *bone_chain(TAIL, tail_joints(), "hips"),
        *ribs,
    ]


def leg_joints(leg: Leg, side: Side) -> list[Vector]:
    ankle = side.place(*leg.joints[-1])
    toes = ankle + FORWARD * 0.4
    toes.z = 0.05
    return [*(side.place(*joint) for joint in leg.joints), toes]


def leg_bones(leg: Leg, side: Side) -> list[BoneSpec]:
    names = [side.name(bone) for bone in leg.bones]
    return bone_chain(names, leg_joints(leg, side), leg.parent)


def finger_names(finger: str, side: Side) -> list[str]:
    return [side.name(f"finger_{finger}_{index}") for index in (1, 2)]


def finger_joints(finger: str, side: Side) -> list[Vector]:
    return [side.place(*WRIST), *(side.place(*joint) for joint in FINGERS[finger])]


def wing_bones(side: Side) -> list[BoneSpec]:
    arm = [side.name("wing_arm"), side.name("wing_forearm")]
    joints = [side.place(*joint) for joint in (SHOULDER, ELBOW, WRIST)]
    fingers = [
        bone
        for finger in WINGS
        for bone in bone_chain(
            finger_names(finger, side), finger_joints(finger, side), arm[-1]
        )
    ]
    return [*bone_chain(arm, joints, "chest"), *fingers]


def add_spike(
    builder: MeshBuilder, points: Sequence[Vector], radius: float, bone: str
) -> None:
    """A curved cone; all horns, claws and teeth are spikes."""
    count = len(points) - 1
    sections = [
        Section(point, radius * (1 - index / count), radius * (1 - index / count))
        for index, point in enumerate(points[:-1])
    ]
    sections = sections if count > 1 else [sections[0], thin_end(points, radius)]
    style = LoftStyle("horn", Vector((0.3, -0.4, 0.8)), 5, end_tip=points[-1])
    builder.loft(sections, style, rigid(bone))


def thin_end(points: Sequence[Vector], radius: float) -> Section:
    return Section(points[0].lerp(points[-1], 0.5), radius * 0.6, radius * 0.6)


def add_body(builder: MeshBuilder) -> None:
    style = LoftStyle("scales", UP, BODY_SEGMENTS, 2.2, BELLY)
    builder.loft(body_sections(), style, body_weights)


def add_jaw(builder: MeshBuilder) -> None:
    rows = (
        (-2.035, 2.736, 0.207, 0.073),
        (-2.279, 2.650, 0.268, 0.098),
        (-2.548, 2.541, 0.226, 0.085),
        (-2.816, 2.474, 0.183, 0.067),
        (-3.060, 2.419, 0.140, 0.055),
        (-3.158, 2.419, 0.073, 0.030),
    )
    sections = [Section(Vector((0, y, z)), w, h) for y, z, w, h in reversed(rows)]
    style = LoftStyle("scales", -UP, 10, 2.4, Underside("belly", 5))
    builder.loft(sections, style, rigid("jaw"))


def add_head_details(builder: MeshBuilder, side: Side) -> None:
    for spike in HEAD_SPIKES:
        points = [side.place(*point) for point in spike.points]
        add_spike(builder, points, spike.radius, spike.bone)
    eye = [
        Section(side.place(x, -2.474, 2.943), size, size * 0.7)
        for x, size in ((0.207, 0.081), (0.287, 0.114), (0.336, 0.067))
    ]
    builder.loft(eye, LoftStyle("eye", UP, 6), rigid("head"))


def add_leg(builder: MeshBuilder, leg: Leg, side: Side) -> None:
    names = [side.name(bone) for bone in leg.bones]
    joints = leg_joints(leg, side)
    sections = [
        Section(side.place(x, y, z), width, depth)
        for x, y, z, width, depth in blend_rows(leg.rows, 2)
    ]
    weigh = along_chain(names, joints, 0.5)
    builder.loft(sections, LoftStyle("scales", FORWARD, 9), weigh)
    add_paw(builder, joints[-2], names[-1])


def add_paw(builder: MeshBuilder, ankle: Vector, bone: str) -> None:
    rows = (
        (0.12, 0.07, 0.06),
        (0.04, 0.13, 0.095),
        (-0.16, 0.17, 0.08),
        (-0.26, 0.15, 0.06),
    )
    palm = [
        Section(Vector((ankle.x, ankle.y + y, height)), width, height)
        for y, width, height in rows
    ]
    builder.loft(palm, LoftStyle("scales", UP, 8), rigid(bone))
    for degrees in (-26, 0, 26):
        angle = math.radians(degrees)
        direction = Vector((math.sin(angle), -math.cos(angle), 0))
        root = Vector((ankle.x, ankle.y - 0.10, 0)) + direction * 0.10
        toe = [
            Section(root + direction * reach + UP * size, size, size)
            for reach, size in ((0, 0.07), (0.14, 0.072), (0.24, 0.05))
        ]
        builder.loft(toe, LoftStyle("scales", UP, 6), rigid(bone))
        claw = [(0.21, 0.065), (0.31, 0.06), (0.41, 0.008)]
        points = [root + direction * reach + UP * height for reach, height in claw]
        add_spike(builder, points, 0.042, bone)


def add_back_spines(builder: MeshBuilder) -> None:
    sections = body_sections()
    directions = tangents([section.center for section in sections])
    first, last = NAPE_ROW * RINGS_PER_ROW, len(sections) - 4
    for index in range(first, last, 2):
        share = (index - first) / (last - first)
        size = 0.15 + 0.17 * math.sin(math.pi * share**0.8)
        add_back_spine(builder, sections[index], directions[index], size)


def add_back_spine(
    builder: MeshBuilder, section: Section, tangent: Vector, size: float
) -> None:
    normal = (UP - tangent * UP.dot(tangent)).normalized()
    base = section.center + normal * (section.half_depth - 0.04)
    middle = base + normal * size * 0.6 + tangent * size * 0.3
    tip = base + normal * size * 1.3 + tangent * size * 0.95
    blade = [
        Section(base, 0.045, size * 0.55),
        Section(middle, 0.028, size * 0.33),
    ]
    style = LoftStyle("horn", tangent, 4, end_tip=tip)
    builder.loft(blade, style, lambda _vertex, _center: spine_weights(section))


def spine_weights(section: Section) -> Weights:
    return body_weights(section.center, section.center)


def add_tail_spade(builder: MeshBuilder) -> None:
    rows = (
        (3.479, 0.03, 0.03),
        (3.598, 0.22, 0.035),
        (3.683, 0.20, 0.035),
        (3.836, 0.09, 0.025),
    )
    spade = [Section(Vector((0, y, 0.58)), width, depth) for y, width, depth in rows]
    style = LoftStyle("horn", UP, 6, end_tip=Vector((0, 4.046, 0.59)))
    builder.loft(spade, style, rigid(TAIL[-1]))


@dataclass(frozen=True)
class MembraneEdge:
    """A wing bone line, as a point and weights for every share of its length."""

    point: Callable[[float], Vector]
    weights: Callable[[float], Weights]


def finger_edge(finger: str, side: Side) -> MembraneEdge:
    joints = finger_joints(finger, side)
    lengths = cumulative_lengths(joints)
    names = finger_names(finger, side)
    return MembraneEdge(
        lambda t: point_at(joints, lengths, lengths[-1] * t),
        lambda t: chain_weights(names, lengths, lengths[-1] * t, 0.4),
    )


def arm_edge(side: Side) -> MembraneEdge:
    """Wrist to elbow, then across to where the wing meets the flank."""
    line = [side.place(*joint) for joint in (WRIST, ELBOW, FLANK)]
    forearm, arm = side.name("wing_forearm"), side.name("wing_arm")

    def weights(t: float) -> Weights:
        if t < 0.5:
            return blend_weights({forearm: 1.0}, {arm: 1.0}, smoothstep(5 * t - 1.5))
        return blend_weights({arm: 1.0}, {"spine": 1.0}, smoothstep(2 * t - 1))

    return MembraneEdge(lambda t: point_at(line, [0, 0.5, 1], t), weights)


def flank_edges(side: Side) -> tuple[MembraneEdge, MembraneEdge]:
    elbow, shoulder, flank = (side.place(*p) for p in (ELBOW, SHOULDER, FLANK))
    arm = side.name("wing_arm")
    to_flank = MembraneEdge(
        lambda t: elbow.lerp(flank, t),
        lambda t: blend_weights({arm: 1.0}, {"spine": 1.0}, smoothstep(t)),
    )
    to_shoulder = MembraneEdge(lambda t: elbow.lerp(shoulder, t), lambda _t: {arm: 1.0})
    return to_flank, to_shoulder


def add_membrane(
    builder: MeshBuilder, first: MembraneEdge, second: MembraneEdge, scallop: float
) -> None:
    columns, rows = 5, 6
    grid = [
        [
            membrane_point(first, second, column / columns, row / rows, scallop)
            for column in range(columns + 1)
        ]
        for row in range(rows + 1)
    ]
    builder.sheet(grid, 0.022, "membrane")


def membrane_point(
    first: MembraneEdge, second: MembraneEdge, across: float, row: float, scallop: float
) -> SheetPoint:
    """The free edge curves in between the fingers and the skin sags."""
    bulge = math.sin(math.pi * across)
    along = 0.05 + 0.95 * row * (1 - scallop * bulge)
    start, end = first.point(along), second.point(along)
    position = start.lerp(end, across) - UP * 0.10 * bulge * along
    uv = (across * (end - start).length, along * 2)
    weights = blend_weights(first.weights(along), second.weights(along), across)
    return SheetPoint(position, uv, weights)


def add_wing(builder: MeshBuilder, side: Side) -> None:
    names = [side.name("wing_arm"), side.name("wing_forearm")]
    joints = [side.place(*joint) for joint in (SHOULDER, ELBOW, WRIST)]
    line = [
        joints[0],
        joints[0].lerp(joints[1], 0.5),
        joints[1],
        joints[1].lerp(joints[2], 0.5),
        joints[2],
    ]
    sizes = (0.15, 0.115, 0.10, 0.08, 0.085)
    arm = [Section(point, size, size) for point, size in zip(line, sizes)]
    style = LoftStyle("scales", FORWARD, 8)
    builder.loft(arm, style, along_chain(names, joints, 0.4))
    for finger in WINGS:
        add_finger(builder, finger, side)
    thumb = [(1.30, -0.64, 3.28), (1.28, -0.84, 3.42), (1.26, -0.98, 3.38)]
    add_spike(builder, [side.place(*point) for point in thumb], 0.06, names[-1])
    edges = [*(finger_edge(finger, side) for finger in WINGS), arm_edge(side)]
    for first, second in zip(edges, edges[1:]):
        add_membrane(builder, first, second, 0.24)
    add_membrane(builder, *flank_edges(side), 0.0)


def add_finger(builder: MeshBuilder, finger: str, side: Side) -> None:
    wrist, knuckle, tip = finger_joints(finger, side)
    line = [wrist, wrist.lerp(knuckle, 0.5), knuckle, knuckle.lerp(tip, 0.5), tip]
    sizes = (0.065, 0.05, 0.052, 0.036, 0.018)
    sections = [Section(point, size, size) for point, size in zip(line, sizes)]
    names = finger_names(finger, side)
    end = tip + (tip - knuckle).normalized() * 0.10
    style = LoftStyle("scales", UP, 6, end_tip=end)
    builder.loft(sections, style, along_chain(names, [wrist, knuckle, tip], 0.4))


def build_dragon() -> MeshBuilder:
    builder = MeshBuilder()
    add_body(builder)
    add_jaw(builder)
    add_back_spines(builder)
    add_tail_spade(builder)
    for side in SIDES:
        add_head_details(builder, side)
        add_wing(builder, side)
        for leg in LEGS:
            add_leg(builder, leg, side)
    return builder


def wave(phase: float, cycles: int = 1, delay: float = 0.0) -> float:
    return math.sin(math.tau * (cycles * phase - delay))


def window(phase: float, rise: tuple[float, float], fall: tuple[float, float]) -> float:
    """Eases from 0 to 1 over `rise` and back to 0 over `fall`."""
    raised = smoothstep((phase - rise[0]) / (rise[1] - rise[0]))
    lowered = smoothstep((phase - fall[0]) / (fall[1] - fall[0]))
    return raised - lowered


def breathe(pose: Pose, amount: float) -> None:
    for side in SIDES:
        pose.move(side.name("ribs"), side.place(0.05, 0, 0.012) * amount)


def spread_wings(pose: Pose, spread: float, lift: float, open_out: float = 0) -> None:
    """Degrees: fan the fingers apart, raise the arm, swing the tips outwards."""
    for side in SIDES:
        wrist, *_ = finger_joints("a", side)
        fan = (side.place(*FINGERS["a"][1]) - wrist).cross(
            side.place(*FINGERS["c"][1]) - wrist
        ) * -side.sign
        pose.turn(side.name("wing_arm"), side.axis(0, 1, 0), -lift)
        pose.turn(side.name("wing_forearm"), side.axis(0, 0, 1), -open_out)
        pose.turn(side.name("wing_forearm"), side.axis(0, 1, 0), lift * 0.4)
        for finger, share in zip(WINGS, (1.0, 0.65, 0.3)):
            first, second = finger_names(finger, side)
            pose.turn(first, fan.normalized() * side.sign, spread * share)
            pose.turn(second, fan.normalized() * side.sign, spread * share * 0.4)


def plant_feet(pose: Pose) -> None:
    """Keeps every paw where it stands while the body moves above it."""
    for side in SIDES:
        for leg in LEGS:
            names = [side.name(bone) for bone in leg.bones]
            ankle = side.place(*leg.joints[2])
            pole = leg.knee_direction + side.place(0.1, 0, 0)
            pose.reach(names[0], names[1], ankle, pole)
            for name in names[2:]:
                pose.set_world_rotation(name, Quaternion())


def sway_tail(pose: Pose, phase: float, curl: float, amplitude: float) -> None:
    for index, bone in enumerate(TAIL):
        delay = 0.09 * index
        strength = amplitude * (0.5 + 0.12 * index)
        pose.rotate(
            bone,
            x=0.8 * wave(phase, 1, delay + 0.2),
            z=curl + strength * wave(phase, 1, delay),
        )


def idle_pose(armature: bpy.types.Object, phase: float) -> Pose:
    pose = Pose(armature)
    breath = wave(phase, 2)
    pose.move("hips", Vector((0.02 * wave(phase), 0, -0.03 + 0.012 * breath)))
    pose.rotate("chest", x=-0.8 * breath)
    breathe(pose, breath)
    for index, bone in enumerate(NECK):
        delay = 0.10 * index
        pose.rotate(
            bone,
            x=1.6 * wave(phase, 1, delay + 0.2),
            z=-2 + 3.2 * wave(phase, 1, delay),
        )
    pose.rotate("head", x=3 + 2 * wave(phase, 1, 0.5), z=-3 + 4 * wave(phase, 1, 0.45))
    pose.rotate("jaw", x=2.5 + 1.5 * breath)
    sway_tail(pose, phase, 7, 6)
    settle = wave(phase, 1, 0.3)
    spread_wings(pose, -8 + 4 * settle, -5 + 3 * breath)
    plant_feet(pose)
    return pose


def roar_pose(armature: bpy.types.Object, phase: float) -> Pose:
    """Starts and ends on the first frame of Idle, so the two clips chain."""
    pose = idle_pose(armature, 0.0)
    rear = window(phase, (0.0, 0.34), (0.68, 1.0))
    shout = window(phase, (0.20, 0.36), (0.66, 0.86))
    tremble = shout * wave(phase, 14)
    pose.move("hips", pose.offsets["hips"] + Vector((0, 0.10, -0.06)) * rear)
    pose.rotate("chest", x=-7 * rear)
    breathe(pose, 1.6 * window(phase, (0.0, 0.28), (0.34, 0.75)))
    for bone, lift in zip(NECK, (-16, -14, -9, -2)):
        pose.rotate(bone, x=lift * rear + 0.3 * tremble)
    pose.rotate("head", x=20 * rear - 12 * shout, z=0.8 * tremble)
    pose.rotate("jaw", x=34 * shout + 1.5 * tremble)
    for index, bone in enumerate(TAIL):
        pose.rotate(bone, x=2.5 * rear, z=5 * wave(phase, 1, 0.05 * index) * rear)
    spread_wings(pose, 34 * rear + 1.5 * tremble, 10 * rear, 30 * rear)
    plant_feet(pose)
    return pose


def bite_pose(armature: bpy.types.Object, phase: float) -> Pose:
    """Rears, stretches its neck out with open jaws and snaps. Starts as in Idle."""
    pose = idle_pose(armature, 0.0)
    rear = window(phase, (0.0, 0.26), (0.28, 0.42))
    lunge = window(phase, (0.28, 0.44), (0.62, 1.0))
    gape = window(phase, (0.10, 0.28), (0.46, 0.54))
    pose.move("hips", pose.offsets["hips"] + Vector((0, -0.35, -0.16)) * lunge)
    pose.rotate("chest", x=-5 * rear + 6 * lunge)
    for bone, lift, drop in zip(NECK, (-12, -10, -6, -2), (10, 26, 20, 8)):
        pose.rotate(bone, x=lift * rear + drop * lunge)
    pose.rotate("head", x=14 * rear - 60 * lunge)
    pose.rotate("jaw", x=36 * gape)
    for index, bone in enumerate(TAIL):
        pose.rotate(bone, x=3 * lunge, z=6 * wave(phase, 1, 0.05 * index) * lunge)
    spread_wings(pose, 18 * lunge, 6 * lunge, 12 * lunge)
    plant_feet(pose)
    return pose


def main() -> None:
    reset_scene()
    bones = [*trunk_bones(), *(bone for side in SIDES for bone in wing_bones(side))]
    legs = [bone for side in SIDES for leg in LEGS for bone in leg_bones(leg, side)]
    armature = build_armature("Dragon", [*bones, *legs])
    build_dragon().build("DragonBody", COLORS, armature)
    clips = [
        Clip("Idle", 120, lambda phase: idle_pose(armature, phase)),
        Clip("Roar", 75, lambda phase: roar_pose(armature, phase)),
        Clip("Bite", 36, lambda phase: bite_pose(armature, phase)),
    ]
    for clip in clips:
        bake_clip(armature, clip, ["hips", "ribs.L", "ribs.R"])
    save_model(armature, clips[0].frames, Path(__file__).with_suffix(".blend"))


main()
