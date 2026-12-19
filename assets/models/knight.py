"""Builds knight.blend: an armoured torch bearer with Idle, Walk, Run, Jump and Swing."""

import math
import sys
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
    Weights,
    along_chain,
    bake_clip,
    blend_weights,
    bone_chain,
    build_armature,
    chain_weights,
    reset_scene,
    rigid,
    rotation_about,
    save_model,
    smoothstep,
)

COLORS = {
    "steel": (0.50, 0.54, 0.62),
    "cloth": (0.10, 0.13, 0.20),
    "leather": (0.20, 0.10, 0.05),
    "cape": (0.45, 0.02, 0.03),
    "sword": (0.78, 0.82, 0.90),
    "torch": (0.28, 0.15, 0.07),
    "flame": (1.00, 0.45, 0.08),
}

FRONT = Vector((0, -1, 0))
UP = Vector((0, 0, 1))
SIDEWAYS = Vector((1, 0, 0))

HAND_R = Vector((-0.45, -0.19, 0.965))
SWORD_DIRECTION = Vector((-0.34, -0.66, -0.62)).normalized()
HAND_L = Vector((0.62, -0.195, 1.49))
TORCH_DIRECTION = Vector((0.06, -0.12, 1.0)).normalized()
FLAME_BASE = HAND_L + TORCH_DIRECTION * 0.34

CAPE_ROWS = 14
CAPE_COLUMNS = 14
CAPE_BONES = 4
CAPE_CHAINS = {"cape_r": 0.17, "cape_m": 0.5, "cape_l": 0.83}

ANKLE_HEIGHT = 0.10
HEEL = Vector((0, 0.09, -ANKLE_HEIGHT))
TOE = Vector((0, -0.238, -ANKLE_HEIGHT))


@dataclass(frozen=True)
class Side:
    """The knight faces -Y, so its left is +X."""

    suffix: str
    sign: int

    def name(self, bone: str) -> str:
        return f"{bone}.{self.suffix}"

    def place(self, x: float, y: float, z: float) -> Vector:
        return Vector((x * self.sign, y, z))


LEFT = Side("L", 1)
RIGHT = Side("R", -1)
SIDES = (LEFT, RIGHT)


def arm_joints(side: Side) -> list[Vector]:
    shoulder = side.place(0.23, 0, 1.46)
    if side is LEFT:
        return [shoulder, Vector((0.46, -0.02, 1.26)), Vector((0.60, -0.16, 1.44))]
    return [shoulder, Vector((-0.40, 0.06, 1.20)), Vector((-0.44, -0.14, 1.00))]


def leg_joints(side: Side) -> list[Vector]:
    return [
        side.place(0.105, 0, 0.94),
        side.place(0.115, -0.02, 0.52),
        side.place(0.12, 0.015, ANKLE_HEIGHT),
    ]


def body_bones() -> list[BoneSpec]:
    spine = [Vector((0, 0, z)) for z in (0.95, 1.08, 1.25, 1.48, 1.58, 1.85)]
    names = ["hips", "spine", "chest", "neck", "head"]
    root = BoneSpec("root", Vector(), Vector((0, 0, 0.2)), None)
    return [root, *bone_chain(names, spine, "root")]


def limb_bones(side: Side) -> list[BoneSpec]:
    arm, leg = arm_joints(side), leg_joints(side)
    clavicle = BoneSpec(
        side.name("shoulder"), side.place(0.05, 0, 1.45), arm[0], "chest"
    )
    grip = HAND_L if side is LEFT else HAND_R
    arm_names = [side.name(name) for name in ("upper_arm", "forearm", "hand")]
    leg_names = [side.name(name) for name in ("thigh", "shin", "foot")]
    toes = side.place(0.13, -0.19, 0.04)
    return [
        clavicle,
        *bone_chain(arm_names, [*arm, grip], clavicle.name),
        *bone_chain(leg_names, [*leg, toes], "hips"),
    ]


def prop_bones() -> list[BoneSpec]:
    return [
        BoneSpec("sword", HAND_R, HAND_R + SWORD_DIRECTION * 0.5, "hand.R"),
        BoneSpec("torch", HAND_L, FLAME_BASE, "hand.L"),
        BoneSpec("torch_tip", FLAME_BASE, FLAME_BASE + UP * 0.2, "torch"),
    ]


def cape_names(chain: str) -> list[str]:
    return [f"{chain}_{index + 1}" for index in range(CAPE_BONES)]


def cape_bones() -> list[BoneSpec]:
    return [
        bone
        for chain, u in CAPE_CHAINS.items()
        for bone in bone_chain(
            cape_names(chain),
            [cape_surface(u, index / CAPE_BONES) for index in range(CAPE_BONES + 1)],
            "chest",
        )
    ]


def cape_surface(u: float, v: float) -> Vector:
    across = 2 * u - 1
    half_width = 0.19 + 0.27 * smoothstep(v * 1.25)
    back = 0.135 + 0.09 * smoothstep(v * 5) + 0.15 * v
    wrap = 0.10 * across**2
    folds = 0.028 * smoothstep(v * 2) * math.cos(across * 3 * math.pi)
    return Vector((across * half_width, back - wrap + folds, 1.52 - 1.16 * v))


def cape_weights(u: float, v: float) -> Weights:
    joints = [index / CAPE_BONES for index in range(CAPE_BONES + 1)]
    chains = list(CAPE_CHAINS)
    anchors = list(CAPE_CHAINS.values())
    column = 0 if u < anchors[1] else 1
    share = (u - anchors[column]) / (anchors[column + 1] - anchors[column])
    near, far = (
        chain_weights(cape_names(chain), joints, v, 1.0)
        for chain in chains[column : column + 2]
    )
    return blend_weights(near, far, min(max(share, 0.0), 1.0))


def cape_point(row: int, column: int) -> SheetPoint:
    u, v = column / CAPE_COLUMNS, row / CAPE_ROWS
    return SheetPoint(cape_surface(u, v), (u, v), cape_weights(u, v))


def build_cape() -> MeshBuilder:
    builder = MeshBuilder()
    grid = [
        [cape_point(row, column) for column in range(CAPE_COLUMNS + 1)]
        for row in range(CAPE_ROWS + 1)
    ]
    builder.sheet(grid, 0.02, "cape")
    return builder


def upright(rows: list[tuple[float, ...]]) -> list[Section]:
    """Sections from (height, half width, half depth, ridge, y) rows."""
    return [
        Section(Vector((0, y, z)), width, depth, ridge)
        for z, width, depth, ridge, y in rows
    ]


def add_torso(builder: MeshBuilder) -> None:
    plate = [
        (1.02, 0.155, 0.115, 0.0, 0.0),
        (1.10, 0.165, 0.125, 0.01, 0.0),
        (1.22, 0.205, 0.155, 0.035, -0.01),
        (1.34, 0.235, 0.165, 0.045, -0.01),
        (1.44, 0.215, 0.145, 0.02, 0.0),
        (1.50, 0.125, 0.11, 0.0, 0.0),
    ]
    spine = along_chain(["spine", "chest"], [UP * 1.08, UP * 1.25, UP * 1.48], 0.8)
    armour = LoftStyle("steel", FRONT, 14, 2.4)
    builder.loft(upright(plate), armour, spine)
    collar = [
        (1.46, 0.165, 0.145, 0.0, 0.01),
        (1.52, 0.15, 0.14, 0.0, 0.01),
        (1.575, 0.115, 0.12, 0.0, 0.01),
    ]
    builder.loft(upright(collar), LoftStyle("cloth", FRONT, 12), rigid("chest"))
    belt = [(0.97, 0.185, 0.145, 0.0, 0.0), (1.045, 0.18, 0.14, 0.0, 0.0)]
    builder.loft(upright(belt), LoftStyle("leather", FRONT, 14, 2.4), rigid("hips"))


def skirt_weights(position: Vector, _center: Vector) -> Weights:
    """The hem follows the legs, so a raised knee lifts it."""
    share = 0.95 * smoothstep((1.0 - position.z) / 0.30)
    left = smoothstep((position.x + 0.12) / 0.24)
    legs = blend_weights({"thigh.R": 1.0}, {"thigh.L": 1.0}, left)
    return blend_weights({"hips": 1.0}, legs, share)


def tasset_point(side: Side, row: int, column: int) -> SheetPoint:
    drop, across = row / 4, column / 4
    angle = math.radians(50 + 80 * across)
    flare = 0.235 + 0.10 * drop
    height = 1.0 - 0.27 * drop + 0.05 * drop * (2 * across - 1) ** 2
    position = side.place(
        math.sin(angle) * flare, -math.cos(angle) * (flare - 0.025), height
    )
    weights = skirt_weights(position, position)
    return SheetPoint(position, (across * 0.35, drop * 0.27), weights)


def add_skirt(builder: MeshBuilder) -> None:
    hem = [
        (1.0, 0.175, 0.135, 0.0, 0.0),
        (0.92, 0.195, 0.165, 0.0, 0.0),
        (0.84, 0.215, 0.192, 0.0, 0.0),
        (0.76, 0.235, 0.215, 0.0, 0.0),
        (0.68, 0.25, 0.23, 0.0, 0.0),
    ]
    builder.loft(upright(hem), LoftStyle("cloth", FRONT, 14), skirt_weights)
    for side in SIDES:
        grid = [
            [tasset_point(side, row, column) for column in range(5)] for row in range(5)
        ]
        builder.sheet(grid, 0.022, "steel")


def add_helmet(builder: MeshBuilder) -> None:
    helm = [
        (1.555, 0.105, 0.125, 0.02, -0.01),
        (1.62, 0.135, 0.15, 0.045, -0.015),
        (1.71, 0.14, 0.155, 0.055, -0.01),
        (1.78, 0.13, 0.15, 0.03, 0.0),
        (1.84, 0.095, 0.115, 0.01, 0.005),
        (1.875, 0.045, 0.06, 0.0, 0.01),
    ]
    head = rigid("head")
    builder.loft(upright(helm), LoftStyle("steel", FRONT, 14, 2.2), head)
    visor = [[visor_point(row, column) for column in range(7)] for row in range(2)]
    builder.sheet(visor, 0.02, "leather")
    builder.sheet([crest_row(angle) for angle in range(-50, 111, 20)], 0.035, "steel")


def visor_point(row: int, column: int) -> SheetPoint:
    """A dark eye slit, bent around the helmet's front ridge."""
    angle = math.radians(-66 + 22 * column)
    point = Vector((math.sin(angle) * 0.147, -0.012 - math.cos(angle) * 0.163, 0))
    if column == 3:
        point.y -= 0.052
    point.z = 1.735 - 0.038 * row
    return SheetPoint(point, (column * 0.05, row * 0.038), {"head": 1.0})


def crest_row(degrees: float) -> list[SheetPoint]:
    """One rib of the fin; 0 degrees is the crown and positive is the back."""
    angle = math.radians(degrees)
    share = (degrees + 50) / 160
    rise = 0.02 + 0.075 * math.sin(math.pi * min(share * 1.15 + 0.1, 1.0))
    outward = Vector((0, math.sin(angle), math.cos(angle)))
    skull = Vector((0, 0.005, 1.715))
    base = skull + outward * 0.135
    tip = skull + outward * (0.165 + rise)
    return [
        SheetPoint(point, (share * 0.4, height), {"head": 1.0})
        for point, height in ((base, 0.0), (tip, 0.1))
    ]


def tube(points: list[Vector], radii: list[float]) -> list[Section]:
    return [Section(point, size, size) for point, size in zip(points, radii)]


def between(start: Vector, end: Vector, shares: list[float]) -> list[Vector]:
    return [start.lerp(end, share) for share in shares]


def add_pauldron(builder: MeshBuilder, side: Side) -> None:
    """Two stacked lames that overhang the arm."""
    weigh = rigid(side.name("shoulder"))
    style = LoftStyle("steel", UP, 10, 2.2)
    top = between(
        side.place(0.13, 0, 1.55), side.place(0.36, -0.01, 1.40), [0, 0.2, 0.55, 1]
    )
    sizes = [(0.05, 0.05), (0.12, 0.10), (0.17, 0.13), (0.185, 0.12)]
    cap = [Section(point, *size) for point, size in zip(top, sizes)]
    builder.loft(cap, style, weigh)
    lower = between(
        side.place(0.27, 0, 1.44), side.place(0.41, -0.01, 1.33), [0, 0.5, 1]
    )
    lames = [(0.12, 0.09), (0.15, 0.10), (0.145, 0.085)]
    lame = [Section(point, *size) for point, size in zip(lower, lames)]
    builder.loft(lame, style, rigid(side.name("upper_arm")))


def add_arm(builder: MeshBuilder, side: Side) -> None:
    shoulder, elbow, wrist = arm_joints(side)
    upper, lower = side.name("upper_arm"), side.name("forearm")
    sleeve = [*between(shoulder, elbow, [0, 0.4, 0.8, 1]), elbow.lerp(wrist, 0.3)]
    weigh = along_chain([upper, lower], [shoulder, elbow, wrist], 0.35)
    cloth = LoftStyle("cloth", FRONT, 8)
    builder.loft(tube(sleeve, [0.07, 0.075, 0.065, 0.06, 0.06]), cloth, weigh)
    steel = LoftStyle("steel", FRONT, 8)
    vambrace = between(elbow, wrist, [0.12, 0.4, 0.8, 0.98])
    builder.loft(tube(vambrace, [0.08, 0.075, 0.06, 0.075]), steel, rigid(lower))
    add_joint_cop(builder, elbow, (elbow - shoulder).lerp(wrist - elbow, 0.5), lower)
    hand = HAND_L if side is LEFT else HAND_R
    fist = between(wrist, hand + (hand - wrist).normalized() * 0.055, [0, 0.35, 0.8, 1])
    leather = LoftStyle("leather", FRONT, 8, 3.0)
    builder.loft(
        tube(fist, [0.045, 0.062, 0.062, 0.04]), leather, rigid(side.name("hand"))
    )


def add_joint_cop(
    builder: MeshBuilder, center: Vector, direction: Vector, bone: str
) -> None:
    axis = direction.normalized() * 0.075
    points = between(center - axis, center + axis, [0, 0.25, 0.5, 0.75, 1])
    sizes = [0.045, 0.08, 0.092, 0.08, 0.045]
    builder.loft(tube(points, sizes), LoftStyle("steel", FRONT, 8), rigid(bone))


def add_leg(builder: MeshBuilder, side: Side) -> None:
    hip, knee, ankle = leg_joints(side)
    thigh, shin = side.name("thigh"), side.name("shin")
    weigh = along_chain([thigh, shin], [hip, knee, ankle], 0.3)
    cloth = LoftStyle("cloth", FRONT, 8)
    trouser = [*between(hip, knee, [0.1, 0.5, 0.85, 1]), knee.lerp(ankle, 0.3)]
    builder.loft(tube(trouser, [0.10, 0.095, 0.075, 0.07, 0.068]), cloth, weigh)
    steel = LoftStyle("steel", FRONT, 10)
    cuisse = between(hip, knee, [0.45, 0.65, 0.9])
    builder.loft(tube(cuisse, [0.098, 0.1, 0.085]), steel, rigid(thigh))
    shin_points = between(knee, ankle, [0.12, 0.35, 0.6, 0.74])
    greave = [
        Section(point, size, size, 0.015)
        for point, size in zip(shin_points, [0.08, 0.088, 0.072, 0.075])
    ]
    builder.loft(greave, steel, rigid(shin))
    poleyn = knee + Vector((0, -0.012, 0))
    add_joint_cop(builder, poleyn, ankle - hip, shin)
    add_boot(builder, side, knee, ankle)


def add_boot(builder: MeshBuilder, side: Side, knee: Vector, ankle: Vector) -> None:
    leather = LoftStyle("leather", FRONT, 8)
    names = [side.name("shin"), side.name("foot")]
    toes = side.place(0.13, -0.19, 0.04)
    cuff = [*between(knee, ankle, [0.66, 0.70, 0.88, 1]), ankle - UP * 0.05]
    builder.loft(
        tube(cuff, [0.085, 0.102, 0.078, 0.07, 0.07]),
        leather,
        along_chain(names, [knee, ankle, toes], 0.3),
    )
    rows = [
        (0.115, 0.045, 0.045, 0.05),
        (0.09, 0.062, 0.065, 0.067),
        (0.0, 0.066, 0.07, 0.072),
        (-0.11, 0.075, 0.052, 0.054),
        (-0.19, 0.065, 0.038, 0.04),
        (-0.235, 0.035, 0.026, 0.028),
    ]
    foot = [
        Section(side.place(0.12 - 0.06 * min(y, 0), y, z), width, depth)
        for y, width, depth, z in rows
    ]
    sole = LoftStyle("leather", UP, 8, 2.8)
    builder.loft(foot, sole, rigid(side.name("foot")))


def add_sword(builder: MeshBuilder) -> None:
    weigh = rigid("sword")
    flat = SWORD_DIRECTION.cross(UP).normalized()

    def along(distance: float) -> Vector:
        return HAND_R + SWORD_DIRECTION * distance

    blade = [
        Section(along(0.10), 0.016, 0.056),
        Section(along(0.55), 0.014, 0.05),
        Section(along(0.88), 0.011, 0.038),
    ]
    style = LoftStyle("sword", flat, 4, end_tip=along(1.03))
    builder.loft(blade, style, weigh)
    guard = [along(0.085) + flat * offset for offset in (-0.15, -0.05, 0.05, 0.15)]
    builder.loft(
        tube(guard, [0.024, 0.02, 0.02, 0.024]),
        LoftStyle("sword", SWORD_DIRECTION, 6),
        weigh,
    )
    grip = LoftStyle("leather", flat, 6)
    builder.loft(tube([along(-0.11), along(0.09)], [0.02, 0.02]), grip, weigh)
    pommel = [along(distance) for distance in (-0.165, -0.14, -0.105)]
    builder.loft(tube(pommel, [0.018, 0.036, 0.02]), LoftStyle("sword", flat, 6), weigh)


def add_torch(builder: MeshBuilder) -> None:
    def along(distance: float) -> Vector:
        return HAND_L + TORCH_DIRECTION * distance

    wood = LoftStyle("torch", FRONT, 6)
    shaft = [along(distance) for distance in (-0.26, 0.0, 0.22)]
    builder.loft(tube(shaft, [0.018, 0.024, 0.028]), wood, rigid("torch"))
    basket = [along(distance) for distance in (0.20, 0.26, 0.35)]
    bowl = LoftStyle("torch", FRONT, 8)
    builder.loft(tube(basket, [0.03, 0.055, 0.075]), bowl, rigid("torch"))
    swirl = [(0.0, 0.05), (0.06, 0.085), (0.14, 0.078), (0.23, 0.045), (0.30, 0.02)]
    flame = [
        Section(
            FLAME_BASE + UP * height + SIDEWAYS * 0.02 * math.sin(height * 18),
            size,
            size,
        )
        for height, size in swirl
    ]
    style = LoftStyle("flame", FRONT, 8, end_tip=FLAME_BASE + UP * 0.38)
    builder.loft(flame, style, rigid("torch_tip"))


def build_body() -> MeshBuilder:
    builder = MeshBuilder()
    add_torso(builder)
    add_skirt(builder)
    add_helmet(builder)
    for side in SIDES:
        add_pauldron(builder, side)
        add_arm(builder, side)
        add_leg(builder, side)
    add_sword(builder)
    add_torch(builder)
    return builder


def wave(phase: float, cycles: int = 1, delay: float = 0.0) -> float:
    return math.sin(math.tau * (cycles * phase - delay))


@dataclass(frozen=True)
class Step:
    """Where a foot is: path is forwards-negative, pitch lifts the heel."""

    path: float
    clearance: float
    pitch: float


@dataclass(frozen=True)
class Gait:
    """How one foot moves; `stance` is the share of the cycle on the ground."""

    half_stride: float
    stance: float
    lift: float
    landing_pitch: float
    push_off_pitch: float
    kick_pitch: float

    def step(self, phase: float) -> Step:
        phase %= 1.0
        if phase < self.stance:
            return self._planted(phase / self.stance)
        return self._swinging((phase - self.stance) / (1 - self.stance))

    def _planted(self, share: float) -> Step:
        landing = self.landing_pitch * (1 - smoothstep(share / 0.2))
        push_off = self.push_off_pitch * smoothstep((share - 0.6) / 0.4)
        return Step(self.half_stride * (2 * share - 1), 0.0, landing + push_off)

    def _swinging(self, share: float) -> Step:
        path = self.half_stride * math.cos(math.pi * share)
        clearance = self.lift * math.sin(math.pi * share) ** 1.5
        base = self.push_off_pitch + smoothstep(share) * (
            self.landing_pitch - self.push_off_pitch
        )
        kick = self.kick_pitch * math.sin(math.pi * min(share * 1.3, 1.0))
        return Step(path, clearance, base + kick)


WALK = Gait(0.28, 0.6, 0.07, -16, 34, 14)
RUN = Gait(0.36, 0.38, 0.26, -8, 42, 42)


def plant_foot(pose: Pose, side: Side, step: Step, turn_out: float = 0.0) -> None:
    """Pivots on the toe or the heel, whichever the pitch leaves on the ground."""
    pivot = TOE if step.pitch > 0 else HEEL
    rotation = rotation_about(UP, turn_out * side.sign) @ rotation_about(
        SIDEWAYS, step.pitch
    )
    ankle = leg_joints(side)[-1]
    ground = ankle + pivot + Vector((0, step.path, step.clearance))
    knees = FRONT + SIDEWAYS * side.sign * (0.08 + turn_out / 60)
    thigh, shin, foot = (side.name(name) for name in ("thigh", "shin", "foot"))
    pose.reach(thigh, shin, ground - rotation @ pivot, knees)
    pose.set_world_rotation(foot, rotation)


@dataclass(frozen=True)
class CapeMotion:
    trail: tuple[float, ...]
    flutter: float
    sway: float
    cycles: int


def sway_cape(pose: Pose, phase: float, motion: CapeMotion) -> None:
    """Waves travel down the chains, later at the hem than at the shoulders."""
    for column, chain in enumerate(CAPE_CHAINS):
        for index, bone in enumerate(cape_names(chain)):
            delay = 0.16 * index + 0.09 * column
            strength = 0.4 + 0.3 * index
            flutter = motion.flutter * strength
            swing = motion.sway * strength
            pose.rotate(
                bone,
                x=motion.trail[index] + flutter * wave(phase, motion.cycles, delay),
                y=swing * wave(phase, 1, 0.16 * index),
            )


def steady_sword(pose: Pose, sway: float) -> None:
    """The wrist cancels the arm swing, which keeps the blade low."""
    pose.set_world_rotation("hand.R", rotation_about(SIDEWAYS, sway))


def steady_flame(pose: Pose, phase: float, lean: float, cycles: int) -> None:
    """Fire burns upwards whatever the arm does, and leans with the wind."""
    flicker = Quaternion(SIDEWAYS, math.radians(-lean + 5 * wave(phase, cycles)))
    sway = rotation_about(FRONT, 5 * wave(phase, cycles, 0.3))
    pose.set_world_rotation("torch_tip", sway @ flicker)


def idle_pose(armature: bpy.types.Object, phase: float) -> Pose:
    pose = Pose(armature)
    breath = wave(phase)
    pose.move("hips", Vector((0.012 * wave(phase, 1, 0.1), 0, -0.018 + 0.006 * breath)))
    pose.rotate("hips", z=-8)
    pose.rotate("spine", x=1 + 0.8 * breath)
    pose.rotate("chest", x=1 - 1.8 * breath, z=3)
    pose.rotate("head", x=3 + 1.2 * wave(phase, 1, 0.15), z=5 + 3 * wave(phase))
    for side in SIDES:
        pose.rotate(side.name("shoulder"), y=-1.6 * breath * side.sign)
    pose.rotate("upper_arm.L", x=-2 * wave(phase, 1, 0.1), y=-2 * breath)
    pose.rotate("forearm.L", x=-2 * wave(phase, 1, 0.2))
    pose.rotate("upper_arm.R", x=2.0 * wave(phase, 1, 0.12))
    pose.rotate("forearm.R", x=1.8 * wave(phase, 1, 0.2))
    plant_foot(pose, LEFT, Step(-0.09, 0, 0), 10)
    plant_foot(pose, RIGHT, Step(0.07, 0, 0), 16)
    sway_cape(pose, phase, CapeMotion((2, 1, 1, 1), 2.4, 1.6, 1))
    steady_sword(pose, 1.5 * wave(phase, 1, 0.25))
    steady_flame(pose, phase, 0, 3)
    return pose


def walk_pose(armature: bpy.types.Object, phase: float) -> Pose:
    """The right heel lands at phase 0 and the left one at 0.5."""
    pose = Pose(armature)
    stride = math.cos(math.tau * phase)
    shift = wave(phase, 1, 0.02)
    bob = -0.02 - 0.014 * math.cos(2 * math.tau * phase)
    pose.move("hips", Vector((-0.028 * shift, 0, bob)))
    pose.rotate("hips", x=2, y=-3 * shift, z=8 * stride)
    pose.rotate("spine", x=2, y=2 * shift, z=-7 * stride)
    pose.rotate("chest", x=1 + 1.2 * wave(phase, 2), y=2 * shift, z=-8 * stride)
    pose.rotate("head", x=-2, y=-1 * shift, z=6 * stride)
    pose.rotate("upper_arm.R", x=16 * stride)
    pose.rotate("forearm.R", x=-5 + 7 * math.cos(math.tau * (phase - 0.08)))
    pose.rotate("upper_arm.L", x=-6 * stride)
    pose.rotate("forearm.L", x=-3 * math.cos(math.tau * (phase - 0.1)))
    plant_foot(pose, RIGHT, WALK.step(phase))
    plant_foot(pose, LEFT, WALK.step(phase + 0.5))
    sway_cape(pose, phase, CapeMotion((12, 5, 4, 3), 4.0, 3.0, 2))
    steady_sword(pose, 5 * stride)
    steady_flame(pose, phase, 14, 3)
    return pose


def run_pose(armature: bpy.types.Object, phase: float) -> Pose:
    pose = Pose(armature)
    stride = math.cos(math.tau * (phase - 0.04))
    shift = wave(phase, 1, 0.02)
    bob = -0.05 - 0.04 * math.cos(2 * math.tau * (phase - 0.16))
    pose.move("hips", Vector((-0.02 * shift, 0, bob)))
    pose.rotate("hips", x=8, y=-3 * shift, z=12 * stride)
    pose.rotate("spine", x=7, y=2 * shift, z=-11 * stride)
    pose.rotate("chest", x=5, y=2 * shift, z=-12 * stride)
    pose.rotate("head", x=-14, z=10 * stride)
    pose.rotate("upper_arm.R", x=10 + 30 * stride)
    pose.rotate("forearm.R", x=-22 + 14 * stride)
    pose.rotate("upper_arm.L", x=4 - 12 * stride)
    pose.rotate("forearm.L", x=-6 * math.cos(math.tau * (phase - 0.1)))
    plant_foot(pose, RIGHT, RUN.step(phase))
    plant_foot(pose, LEFT, RUN.step(phase + 0.5))
    sway_cape(pose, phase, CapeMotion((20, 10, 7, 4), 7.0, 4.0, 2))
    steady_sword(pose, 4 + 10 * stride)
    steady_flame(pose, phase, 32, 2)
    return pose


def jump_pose(armature: bpy.types.Object, phase: float) -> Pose:
    """Hangs in the air for as long as it takes, one knee up."""
    pose = Pose(armature)
    pose.rotate("hips", x=10)
    pose.rotate("spine", x=5)
    pose.rotate("chest", x=2 + wave(phase))
    pose.rotate("head", x=-8)
    pose.rotate("upper_arm.R", x=-22, y=14)
    pose.rotate("forearm.R", x=-12)
    pose.rotate("upper_arm.L", x=-8)
    plant_foot(pose, RIGHT, Step(-0.14, 0.34, 20))
    plant_foot(pose, LEFT, Step(0.22, 0.12, 48))
    sway_cape(pose, phase, CapeMotion((26, 12, 8, 5), 8.0, 4.0, 2))
    steady_sword(pose, -14)
    steady_flame(pose, phase, 20, 2)
    return pose


@dataclass(frozen=True)
class SwingKey:
    """Where the right hand is and where the blade points at one moment."""

    phase: float
    hand: Vector
    blade: Vector
    twist: float


# Starts and ends as in Idle. The blade cuts from high on the right to low on the left.
SWING = (
    SwingKey(0.00, HAND_R, SWORD_DIRECTION, 0),
    SwingKey(0.28, Vector((-0.50, 0.02, 1.62)), Vector((-0.50, 0.45, 0.75)), -26),
    SwingKey(0.40, Vector((-0.34, -0.42, 1.42)), Vector((-0.55, -0.75, 0.25)), -6),
    SwingKey(0.48, Vector((-0.06, -0.52, 1.24)), Vector((0.10, -1.00, -0.10)), 14),
    SwingKey(0.58, Vector((0.16, -0.40, 1.12)), Vector((0.85, -0.45, -0.35)), 30),
    SwingKey(0.70, Vector((0.14, -0.38, 1.10)), Vector((0.88, -0.35, -0.40)), 28),
    SwingKey(1.00, HAND_R, SWORD_DIRECTION, 0),
)


def swing_at(phase: float) -> SwingKey:
    """Eases between the two keys around a phase."""
    after = next(index for index, key in enumerate(SWING) if key.phase >= phase)
    if after == 0:
        return SWING[0]
    start, end = SWING[after - 1], SWING[after]
    share = (phase - start.phase) / (end.phase - start.phase)
    return SwingKey(
        phase,
        start.hand.lerp(end.hand, share),
        start.blade.normalized().slerp(end.blade.normalized(), share),
        start.twist + (end.twist - start.twist) * share,
    )


def swing_pose(armature: bpy.types.Object, phase: float) -> Pose:
    pose = idle_pose(armature, 0.0)
    key = swing_at(phase)
    lunge = smoothstep(phase / 0.4) * smoothstep((1 - phase) / 0.35)
    pose.move("hips", pose.offsets["hips"] + Vector((0, -0.10, -0.05)) * lunge)
    pose.rotate("hips", x=4 * lunge, z=key.twist * 0.25)
    pose.rotate("spine", x=5 * lunge, z=key.twist * 0.35)
    pose.rotate("chest", x=4 * lunge, z=key.twist * 0.6)
    pose.rotate("head", z=-key.twist * 0.8)
    elbow = Vector((-1.0, 0.35, -0.6))
    pose.reach("upper_arm.R", "forearm.R", key.hand, elbow)
    turn = SWORD_DIRECTION.rotation_difference(key.blade)
    pose.set_world_rotation("hand.R", turn)
    plant_foot(pose, LEFT, Step(-0.09 - 0.24 * lunge, 0, 0), 10)
    plant_foot(pose, RIGHT, Step(0.07 + 0.08 * lunge, 0, 22 * lunge), 16)
    steady_flame(pose, 0.0, 10 * lunge, 3)
    return pose


def main() -> None:
    reset_scene()
    bones = [*body_bones(), *limb_bones(LEFT), *limb_bones(RIGHT)]
    armature = build_armature("Knight", [*bones, *prop_bones(), *cape_bones()])
    build_body().build("KnightBody", COLORS, armature)
    build_cape().build("KnightCape", COLORS, armature)
    clips = [
        Clip("Idle", 60, lambda phase: idle_pose(armature, phase)),
        Clip("Walk", 30, lambda phase: walk_pose(armature, phase)),
        Clip("Run", 20, lambda phase: run_pose(armature, phase)),
        Clip("Jump", 20, lambda phase: jump_pose(armature, phase)),
        Clip("Swing", 22, lambda phase: swing_pose(armature, phase)),
    ]
    for clip in clips:
        bake_clip(armature, clip, ["hips"])
    save_model(armature, clips[0].frames, Path(__file__).with_suffix(".blend"))


main()
