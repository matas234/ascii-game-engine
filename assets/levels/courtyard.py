"""Builds the courtyard test level from nothing and saves courtyard.blend.

Run: blender --background --factory-startup --python-exit-code 1 --python
courtyard.py
"""

from __future__ import annotations

import math
import random
from collections.abc import Callable
from pathlib import Path

import bmesh
import bpy
from mathutils import Vector

Vec3 = tuple[float, float, float]
Profile = list[tuple[float, float]]
Place = Callable[[float, float, float], Vec3]
Jitter = Callable[[int, int], tuple[float, float]]

OUTPUT_PATH = Path(__file__).resolve().with_name("courtyard.blend")

WORLD_HALF = 20.0
CELL = 0.5
CHAPEL_MIN = 6.0
CHAPEL_MAX = 20.0
STEP_MIN = 5.0
FLOOR_TOP = 0.3
STEP_TOP = 0.15
WALL_THICKNESS = 0.6
WALL_HEIGHT = 7.0
WALL_INNER = CHAPEL_MAX - WALL_THICKNESS
WATER_LEVEL = -0.1
POND_CENTER = (-4.0, 1.0)
POND_TURN = math.radians(20.0)
POND_RADII = (5.5, 4.0)
POND_DEPTH = 0.7
CAMERA_FACING = math.radians(-45.0)

MATERIAL_COLOURS = {
    "flagstone": "#7c808c",
    "masonry": "#5b5149",
    "marble": "#e2e2ea",
    "wood": "#6a4022",
    "turf": "#33642a",
    "dirt": "#8a6840",
    "water": "#2a6a9a",
    "mirror": "#bcd8ec",
    "iron": "#26262c",
    "foliage": "#1c5230",
    "stained_glass": "#9a3ab8",
    "drape": "#a01c2a",
}


class Geo:
    """Plain vertex and face lists that become one Blender mesh."""

    def __init__(self) -> None:
        self.verts: list[Vec3] = []
        self.faces: list[tuple[tuple[int, ...], str]] = []

    def add_vert(self, position: Vec3) -> int:
        self.verts.append((position[0], position[1], position[2]))
        return len(self.verts) - 1

    def add_face(self, indices: tuple[int, ...] | list[int], material: str) -> None:
        cleaned = [i for n, i in enumerate(indices) if i != indices[n - 1]]
        if len(cleaned) >= 3:
            self.faces.append((tuple(cleaned), material))

    def add_box(
        self, low: Vec3, high: Vec3, material: str, top: str | None = None
    ) -> None:
        x0, y0, z0 = low
        x1, y1, z1 = high
        corners = [
            (x0, y0, z0), (x1, y0, z0), (x1, y1, z0), (x0, y1, z0),
            (x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1),
        ]  # fmt: skip
        self._add_hexahedron(corners, material, top or material)

    def add_beam(self, start: Vec3, end: Vec3, thickness: float, material: str) -> None:
        axis = (Vector(end) - Vector(start)).normalized()
        reference = Vector((0, 0, 1)) if abs(axis.z) < 0.9 else Vector((1, 0, 0))
        side_u = reference.cross(axis).normalized() * thickness
        side_v = axis.cross(side_u).normalized() * thickness
        offsets = [(-1, -1), (1, -1), (1, 1), (-1, 1)]
        corners = [
            tuple(Vector(point) + side_u * a + side_v * b)
            for point in (start, end)
            for a, b in offsets
        ]
        self._add_hexahedron(corners, material, material)

    def _add_hexahedron(self, corners: list, material: str, top: str) -> None:
        base = [self.add_vert(corner) for corner in corners]
        sides = [(0, 3, 2, 1), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)]
        for side in sides:
            self.add_face([base[i] for i in side], material)
        self.add_face([base[i] for i in (4, 5, 6, 7)], top)

    def add_lathe(
        self,
        profile: Profile,
        segments: int,
        material: str,
        jitter: Jitter | None = None,
        turn: float = 0.0,
    ) -> None:
        rings = [
            self._add_ring(j, r, z, segments, jitter, turn)
            for j, (r, z) in enumerate(profile)
        ]
        for lower, upper in zip(rings, rings[1:]):
            for k in range(segments):
                n = (k + 1) % segments
                self.add_face((lower[k], lower[n], upper[n], upper[k]), material)
        self.add_face(rings[0][::-1], material)
        self.add_face(rings[-1], material)

    def _add_ring(
        self,
        ring_index: int,
        radius: float,
        height: float,
        segments: int,
        jitter: Jitter | None,
        turn: float,
    ) -> list[int]:
        if radius <= 0.0:
            return [self.add_vert((0.0, 0.0, height))] * segments
        ring = []
        for k in range(segments):
            scale, lift = jitter(ring_index, k) if jitter else (1.0, 0.0)
            angle = turn + math.tau * k / segments
            r = radius * scale
            point = (r * math.cos(angle), r * math.sin(angle), height + lift)
            ring.append(self.add_vert(point))
        return ring

    def add_prism(
        self, profile: Profile, depth: float, place: Place, material: str
    ) -> None:
        front = [self.add_vert(place(a, 0.0, z)) for a, z in profile]
        back = [self.add_vert(place(a, depth, z)) for a, z in profile]
        toward_back = Vector(self.verts[back[0]]) - Vector(self.verts[front[0]])
        flip = self._profile_normal(front).dot(toward_back) > 0
        count = len(profile)
        self.add_face(front[::-1] if flip else front, material)
        self.add_face(back if flip else back[::-1], material)
        for i in range(count):
            j = (i + 1) % count
            quad = (front[i], front[j], back[j], back[i])
            self.add_face(quad if flip else quad[::-1], material)

    def _profile_normal(self, indices: list[int]) -> Vector:
        points = [Vector(self.verts[i]) for i in indices]
        normal = Vector((0.0, 0.0, 0.0))
        for current, following in zip(points, points[1:] + points[:1]):
            normal += current.cross(following)
        return normal

    def add_geo(self, other: Geo) -> None:
        base = len(self.verts)
        for position in other.verts:
            self.add_vert(position)
        for indices, material in other.faces:
            self.faces.append((tuple(base + i for i in indices), material))


def srgb_to_linear(value: float) -> float:
    if value <= 0.04045:
        return value / 12.92
    return ((value + 0.055) / 1.055) ** 2.4


def hex_to_linear(code: str) -> tuple[float, float, float, float]:
    channels = [int(code[i : i + 2], 16) / 255 for i in (1, 3, 5)]
    r, g, b = (srgb_to_linear(c) for c in channels)
    return (r, g, b, 1.0)


def create_materials() -> None:
    for name, code in MATERIAL_COLOURS.items():
        material = bpy.data.materials.new(name)
        colour = hex_to_linear(code)
        material.diffuse_color = colour
        node = material.node_tree.nodes.get("Principled BSDF")
        if node is not None:
            node.inputs["Base Color"].default_value = colour


def dominant_axis(normal: Vector) -> int:
    magnitudes = [abs(normal.x), abs(normal.y), abs(normal.z)]
    return magnitudes.index(max(magnitudes))


def assign_box_uv(mesh: bpy.types.Mesh) -> None:
    layer = mesh.uv_layers.new(name="UVMap")
    axes = ((1, 2), (0, 2), (0, 1))
    for polygon in mesh.polygons:
        first, second = axes[dominant_axis(polygon.normal)]
        for loop_index in polygon.loop_indices:
            co = mesh.vertices[mesh.loops[loop_index].vertex_index].co
            layer.data[loop_index].uv = (co[first], co[second])


def assign_cloth_uv(mesh: bpy.types.Mesh, width: float) -> None:
    layer = mesh.uv_layers.new(name="UVMap")
    for polygon in mesh.polygons:
        for loop_index in polygon.loop_indices:
            co = mesh.vertices[mesh.loops[loop_index].vertex_index].co
            layer.data[loop_index].uv = (co.x + width / 2, -co.z)


def build_mesh(name: str, geo: Geo, cloth_width: float | None = None) -> bpy.types.Mesh:
    names = list(dict.fromkeys(material for _, material in geo.faces))
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(geo.verts, [], [indices for indices, _ in geo.faces])
    for material_name in names:
        mesh.materials.append(bpy.data.materials[material_name])
    for polygon, (_, material) in zip(mesh.polygons, geo.faces):
        polygon.material_index = names.index(material)
    mesh.shade_flat()
    if cloth_width is None:
        assign_box_uv(mesh)
    else:
        assign_cloth_uv(mesh, cloth_width)
    return mesh


def add_object(
    name: str,
    mesh: bpy.types.Mesh,
    location: Vec3 = (0.0, 0.0, 0.0),
    turn: float = 0.0,
    scale: float = 1.0,
    tilt: tuple[float, float] = (0.0, 0.0),
) -> bpy.types.Object:
    obj = bpy.data.objects.new(name, mesh)
    obj.location = location
    obj.rotation_euler = (tilt[0], tilt[1], turn)
    obj.scale = (scale, scale, scale)
    bpy.context.scene.collection.objects.link(obj)
    return obj


def add_marker(
    name: str, location: Vec3, properties: dict | None = None
) -> bpy.types.Object:
    marker = bpy.data.objects.new(name, None)
    marker.empty_display_type = "ARROWS"
    marker.empty_display_size = 0.8
    marker.location = location
    for key, value in (properties or {}).items():
        marker[key] = value
    bpy.context.scene.collection.objects.link(marker)
    return marker


def smoothstep(low: float, high: float, value: float) -> float:
    t = min(1.0, max(0.0, (value - low) / (high - low)))
    return t * t * (3.0 - 2.0 * t)


def shore_radius(theta: float) -> float:
    rx, ry = POND_RADII
    ellipse = rx * ry / math.hypot(ry * math.cos(theta), rx * math.sin(theta))
    wobble = (
        1.0
        + 0.12 * math.sin(3 * theta + 1.0)
        + 0.08 * math.sin(5 * theta + 2.0)
        + 0.05 * math.sin(7 * theta)
    )
    return ellipse * wobble


def pond_ratio(x: float, y: float) -> float:
    dx, dy = x - POND_CENTER[0], y - POND_CENTER[1]
    cos_turn, sin_turn = math.cos(-POND_TURN), math.sin(-POND_TURN)
    local_x = dx * cos_turn - dy * sin_turn
    local_y = dx * sin_turn + dy * cos_turn
    return math.hypot(local_x, local_y) / shore_radius(math.atan2(local_y, local_x))


def pond_height(ratio: float) -> float:
    if ratio < 1.0:
        return -POND_DEPTH * smoothstep(0.0, 1.0, (1.0 - ratio) / 0.7)
    if ratio >= 1.35:
        return 0.0
    # A low raised bank rim keeps the shore line readable.
    return 0.07 * math.sin(math.pi * (ratio - 1.0) / 0.35)


def hill_height(x: float, y: float) -> float:
    edge = min(x + WORLD_HALF, WORLD_HALF - x, y + WORLD_HALF, WORLD_HALF - y)
    chapel = math.hypot(max(STEP_MIN - x, 0.0), max(STEP_MIN - y, 0.0))
    weight = (1.0 - smoothstep(1.0, 9.0, edge)) * smoothstep(1.5, 7.0, chapel)
    bumps = (
        0.6
        + 0.55 * math.sin(0.23 * x + 1.1) * math.cos(0.19 * y + 0.5)
        + 0.3 * math.sin(0.11 * x + 0.17 * y + 2.0)
    )
    return weight * bumps


def terrain_height(x: float, y: float) -> float:
    return hill_height(x, y) + pond_height(pond_ratio(x, y))


def add_triangle_quad(
    geo: Geo, corners: list[int], material: str, flip_diagonal: bool
) -> None:
    a, b, c, d = corners
    if flip_diagonal:
        geo.add_face((a, b, d), material)
        geo.add_face((b, c, d), material)
        return
    geo.add_face((a, b, c), material)
    geo.add_face((a, c, d), material)


def build_terrain() -> None:
    geo = Geo()
    steps = int(2 * WORLD_HALF / CELL)
    indices: dict[tuple[int, int], int] = {}

    def vertex(i: int, j: int) -> int:
        if (i, j) not in indices:
            x, y = -WORLD_HALF + i * CELL, -WORLD_HALF + j * CELL
            indices[(i, j)] = geo.add_vert((x, y, terrain_height(x, y)))
        return indices[(i, j)]

    for i in range(steps):
        for j in range(steps):
            x, y = -WORLD_HALF + i * CELL, -WORLD_HALF + j * CELL
            if x >= STEP_MIN and y >= STEP_MIN:
                continue
            corners = [vertex(i, j), vertex(i + 1, j), vertex(i + 1, j + 1)]
            corners.append(vertex(i, j + 1))
            mean_z = sum(geo.verts[c][2] for c in corners) / 4
            under_water = mean_z < WATER_LEVEL - 0.05 and pond_ratio(x, y) < 1.0
            material = "dirt" if under_water else "turf"
            add_triangle_quad(geo, corners, material, (i + j) % 2 == 0)
    add_object("Ground", build_mesh("Ground", geo))


def catmull_rom(points: list[Vec3], samples_per_span: int) -> list[Vector]:
    padded = [points[0]] + points + [points[-1]]
    result = []
    for p0, p1, p2, p3 in zip(padded, padded[1:], padded[2:], padded[3:]):
        v0, v1, v2, v3 = Vector(p0), Vector(p1), Vector(p2), Vector(p3)
        for s in range(samples_per_span):
            t = s / samples_per_span
            result.append(
                0.5
                * (
                    2 * v1
                    + (v2 - v0) * t
                    + (2 * v0 - 5 * v1 + 4 * v2 - v3) * t**2
                    + (3 * v1 - v0 - 3 * v2 + v3) * t**3
                )
            )
    result.append(Vector(points[-1]))
    return result


PATH_WAYPOINTS: list[Vec3] = [
    (-14.0, -20.5, 0.0),
    (-12.0, -15.0, 0.0),
    (-6.0, -12.5, 0.0),
    (0.0, -9.5, 0.0),
    (5.0, -6.0, 0.0),
    (7.5, -1.5, 0.0),
    (8.8, 2.0, 0.0),
    (9.4, 5.0, 0.0),
]


def build_path() -> None:
    geo = Geo()
    centre = catmull_rom(PATH_WAYPOINTS, 8)
    across = (-1.0, -0.5, 0.0, 0.5, 1.0)
    rows: list[list[int]] = []
    for n, point in enumerate(centre):
        ahead = centre[min(n + 1, len(centre) - 1)] - centre[max(n - 1, 0)]
        tangent = Vector((ahead.x, ahead.y, 0.0)).normalized()
        right = Vector((tangent.y, -tangent.x, 0.0))
        half_width = 1.0 + 0.2 * math.sin(n * 0.35)
        row = []
        for offset in across:
            x, y = (point + right * offset * half_width).xy
            row.append(geo.add_vert((x, y, terrain_height(x, y) + 0.06)))
        rows.append(row)
    for lower, upper in zip(rows, rows[1:]):
        for i in range(len(across) - 1):
            quad = [lower[i], lower[i + 1], upper[i + 1], upper[i]]
            add_triangle_quad(geo, quad, "dirt", False)
    add_object("Path", build_mesh("Path", geo))


def pond_point(theta: float, ratio: float) -> Vec3:
    radius = shore_radius(theta) * ratio
    local_x, local_y = radius * math.cos(theta), radius * math.sin(theta)
    c, s = math.cos(POND_TURN), math.sin(POND_TURN)
    x = POND_CENTER[0] + local_x * c - local_y * s
    y = POND_CENTER[1] + local_x * s + local_y * c
    return (x, y, WATER_LEVEL)


def build_pond() -> None:
    geo = Geo()
    segments = 48
    # The outer ring sits under the banks so no gap shows at the shore.
    ratios = (0.45, 0.8, 1.15)
    centre = geo.add_vert((POND_CENTER[0], POND_CENTER[1], WATER_LEVEL))
    rings = [
        [geo.add_vert(pond_point(math.tau * k / segments, r)) for k in range(segments)]
        for r in ratios
    ]
    for k in range(segments):
        n = (k + 1) % segments
        geo.add_face((centre, rings[0][k], rings[0][n]), "water")
        for inner, outer in zip(rings, rings[1:]):
            geo.add_face((inner[k], outer[k], outer[n], inner[n]), "water")
    add_object("Pond", build_mesh("Pond", geo))


def build_chapel_base() -> None:
    floor = Geo()
    floor.add_box(
        (CHAPEL_MIN, CHAPEL_MIN, 0.0),
        (CHAPEL_MAX, CHAPEL_MAX, FLOOR_TOP),
        "masonry",
        top="flagstone",
    )
    add_object("Chapel floor", build_mesh("Chapel floor", floor))
    steps = Geo()
    steps.add_box(
        (STEP_MIN, STEP_MIN, 0.0),
        (CHAPEL_MIN, CHAPEL_MAX, STEP_TOP),
        "masonry",
        top="flagstone",
    )
    steps.add_box(
        (CHAPEL_MIN, STEP_MIN, 0.0),
        (CHAPEL_MAX, CHAPEL_MIN, STEP_TOP),
        "masonry",
        top="flagstone",
    )
    add_object("Chapel steps", build_mesh("Chapel steps", steps))


WINDOW_CENTRES = (10.0, 13.9, 17.8)
WINDOW_HALF_WIDTH = 1.1
WINDOW_SILL = 2.0
WINDOW_SPRING = 5.2
ARCH_STEPS = 8

NORTH_WALL_PROFILE: Profile = [
    (6.0, 0.0), (20.0, 0.0), (20.0, WALL_HEIGHT), (8.9, WALL_HEIGHT),
    (8.6, 6.1), (7.9, 6.5), (7.5, 5.4), (6.9, 5.9), (6.0, 4.4),
]  # fmt: skip

EAST_WALL_PROFILE: Profile = [
    (6.0, 0.0), (WALL_INNER, 0.0), (WALL_INNER, WALL_HEIGHT), (13.0, WALL_HEIGHT),
    (12.2, 6.0), (11.5, 6.6), (10.6, 4.4), (9.8, 5.2), (8.8, 3.0), (7.9, 3.8),
    (7.0, 1.8), (6.0, 2.4),
]  # fmt: skip


def window_profile(centre: float) -> Profile:
    profile = [
        (centre - WINDOW_HALF_WIDTH, WINDOW_SILL),
        (centre + WINDOW_HALF_WIDTH, WINDOW_SILL),
        (centre + WINDOW_HALF_WIDTH, WINDOW_SPRING),
    ]
    for step in range(1, ARCH_STEPS):
        angle = math.pi * step / ARCH_STEPS
        profile.append(
            (
                centre + WINDOW_HALF_WIDTH * math.cos(angle),
                WINDOW_SPRING + WINDOW_HALF_WIDTH * math.sin(angle),
            )
        )
    profile.append((centre - WINDOW_HALF_WIDTH, WINDOW_SPRING))
    return profile


def cut_openings(wall: bpy.types.Object, cutters: list[bpy.types.Object]) -> None:
    for cutter in cutters:
        modifier = wall.modifiers.new("cut", "BOOLEAN")
        modifier.operation = "DIFFERENCE"
        modifier.solver = "EXACT"
        modifier.object = cutter
    evaluated = wall.evaluated_get(bpy.context.evaluated_depsgraph_get())
    cut_mesh = bpy.data.meshes.new_from_object(evaluated)
    wall.modifiers.clear()
    old_mesh = wall.data
    wall.data = cut_mesh
    bpy.data.meshes.remove(old_mesh)
    cut_mesh.name = wall.name
    assign_box_uv(cut_mesh)
    cut_mesh.shade_flat()


def build_north_wall() -> None:
    def place(a: float, d: float, z: float) -> Vec3:
        return (a, WALL_INNER + d, z)

    def place_through(a: float, d: float, z: float) -> Vec3:
        return (a, WALL_INNER - 0.7 + d, z)

    wall = Geo()
    wall.add_prism(NORTH_WALL_PROFILE, WALL_THICKNESS, place, "masonry")
    wall_object = add_object("Wall north", build_mesh("Wall north", wall))
    cutters = []
    for n, centre in enumerate(WINDOW_CENTRES):
        cutter = Geo()
        cutter.add_prism(window_profile(centre), 2.0, place_through, "masonry")
        cutters.append(add_object(f"cutter.{n}", build_mesh(f"cutter.{n}", cutter)))
    cut_openings(wall_object, cutters)
    for cutter in cutters:
        bpy.data.objects.remove(cutter)


def build_window_glass() -> None:
    glass = Geo()
    indices = [glass.add_vert((a, 0.0, z)) for a, z in window_profile(0.0)]
    glass.add_face(indices, "stained_glass")
    mesh = build_mesh("Window glass", glass)
    for n, centre in enumerate(WINDOW_CENTRES, start=1):
        y = WALL_INNER + WALL_THICKNESS / 2
        add_object(f"Window glass.{n:03d}", mesh, (centre, y, 0.0))


def build_east_wall() -> None:
    def place(a: float, d: float, z: float) -> Vec3:
        return (WALL_INNER + d, a, z)

    wall = Geo()
    wall.add_prism(EAST_WALL_PROFILE, WALL_THICKNESS, place, "masonry")
    add_object("Wall east", build_mesh("Wall east", wall))


def pillar_geo(broken: bool) -> Geo:
    rng = random.Random(7)
    profile = [(0.55, 0.0), (0.55, 0.3), (0.38, 0.38)]
    if broken:
        profile.append((0.34, 2.8))
    else:
        profile += [(0.34, 5.0), (0.5, 5.1), (0.5, 5.45)]

    def jitter(ring: int, _: int) -> tuple[float, float]:
        if broken and ring == len(profile) - 1:
            return (1.0, rng.uniform(-0.4, 0.4))
        return (1.0, 0.0)

    geo = Geo()
    geo.add_lathe(profile, 8, "masonry", jitter, math.pi / 8)
    return geo


PILLAR_SPOTS = [
    (18.4, 7.4, True), (18.4, 13.4, False), (8.0, 16.2, False), (11.6, 15.8, True),
]  # fmt: skip


def build_pillars() -> None:
    meshes = {
        True: build_mesh("Pillar broken", pillar_geo(True)),
        False: build_mesh("Pillar", pillar_geo(False)),
    }
    for n, (x, y, broken) in enumerate(PILLAR_SPOTS, start=1):
        add_object(f"Pillar.{n:03d}", meshes[broken], (x, y, FLOOR_TOP), n * 0.4)


def bench_geo() -> Geo:
    geo = Geo()
    geo.add_box((-1.1, -0.25, 0.42), (1.1, 0.25, 0.5), "wood")
    geo.add_box((-1.1, -0.3, 0.5), (1.1, -0.22, 1.0), "wood")
    for x in (-0.95, 0.95):
        geo.add_box((x - 0.07, -0.25, 0.0), (x + 0.07, 0.25, 0.42), "wood")
    return geo


BENCH_SPOTS = [
    (8.4, 9.3, 0.0), (8.4, 11.3, 0.04), (8.4, 13.3, 0.0),
    (11.6, 9.3, -0.03), (11.6, 11.3, 0.0), (11.6, 13.3, 0.12),
]  # fmt: skip


def build_benches() -> None:
    mesh = build_mesh("Bench", bench_geo())
    for n, (x, y, turn) in enumerate(BENCH_SPOTS, start=1):
        add_object(f"Bench.{n:03d}", mesh, (x, y, FLOOR_TOP), turn)


def build_altar() -> None:
    geo = Geo()
    geo.add_box((-1.3, -0.6, 0.0), (1.3, 0.6, 0.25), "marble")
    geo.add_box((-1.1, -0.45, 0.25), (1.1, 0.45, 1.0), "marble")
    geo.add_box((-1.3, -0.6, 1.0), (1.3, 0.6, 1.2), "marble")
    add_object("Altar", build_mesh("Altar", geo), (14.0, 18.0, FLOOR_TOP))


STATUE_SPOT = (16.8, 14.2, FLOOR_TOP)
WING_OUTLINE: Profile = [
    (0.25, 1.5), (0.6, 2.3), (1.1, 2.9), (1.7, 3.3), (1.6, 2.6), (2.0, 2.4),
    (1.6, 1.9), (1.85, 1.4), (1.3, 1.2), (1.2, 0.7), (0.7, 1.0), (0.3, 0.9),
]  # fmt: skip


def build_plinth() -> None:
    geo = Geo()
    geo.add_box((-0.75, -0.75, 0.0), (0.75, 0.75, 0.3), "marble")
    geo.add_box((-0.55, -0.55, 0.3), (0.55, 0.55, 1.1), "marble")
    geo.add_box((-0.7, -0.7, 1.1), (0.7, 0.7, 1.3), "marble")
    add_object("Plinth", build_mesh("Plinth", geo), STATUE_SPOT)


def icosphere_geo(radius: float, material: str, center: Vec3) -> Geo:
    bm = bmesh.new()
    bmesh.ops.create_icosphere(bm, subdivisions=1, radius=radius)
    bm.verts.index_update()
    geo = Geo()
    for vert in bm.verts:
        x, y, z = vert.co
        geo.add_vert((x + center[0], y + center[1], z + center[2]))
    for face in bm.faces:
        geo.add_face([v.index for v in face.verts], material)
    bm.free()
    return geo


def statue_geo() -> Geo:
    geo = Geo()
    robe = [(0.62, 0.0), (0.6, 0.15), (0.45, 1.0), (0.33, 1.7), (0.42, 2.05)]
    robe += [(0.3, 2.2), (0.14, 2.3)]
    geo.add_lathe(robe, 8, "marble")
    geo.add_geo(icosphere_geo(0.26, "marble", (0.0, 0.0, 2.55)))
    for side in (-1.0, 1.0):
        geo.add_prism(
            WING_OUTLINE,
            0.14,
            lambda a, d, z, s=side: (s * a, 0.28 + 0.25 * a + d, z),
            "marble",
        )
    return geo


def build_statue() -> None:
    mesh = build_mesh("Statue", statue_geo())
    base = (STATUE_SPOT[0], STATUE_SPOT[1], FLOOR_TOP + 1.3)
    add_object("Statue", mesh, base, CAMERA_FACING)


def cloth_geo(width: float, height: float, cols: int, rows: int) -> Geo:
    geo = Geo()
    grid = []
    for j in range(rows + 1):
        v = j / rows
        row = []
        for i in range(cols + 1):
            u = i / cols
            x = (u - 0.5) * width * (1.0 - 0.08 * v)
            fold = 0.07 * math.sin(u * math.pi * 5.0) * (1.0 - 0.3 * v)
            hem = 0.12 * abs(math.sin(u * math.pi * 3.0)) if j == rows else 0.0
            row.append(geo.add_vert((x, -0.1 - fold, -v * height + hem)))
        grid.append(row)
    for j in range(rows):
        for i in range(cols):
            quad = (grid[j][i], grid[j + 1][i], grid[j + 1][i + 1], grid[j][i + 1])
            geo.add_face(quad, "drape")
    return geo


def build_drapes() -> None:
    width, height = 1.6, 4.4
    mesh = build_mesh("Drape", cloth_geo(width, height, 10, 24), width)
    add_object("Drape.001", mesh, (7.5, WALL_INNER, 5.0))
    add_object("Drape.002", mesh, (WALL_INNER, 16.5, 5.0), math.radians(-90.0))


def mirror_geo() -> Geo:
    geo = Geo()
    front, back = -0.1, 0.08
    parts = [
        ((-1.1, 0.35), (-0.9, 3.35)),
        ((0.9, 0.35), (1.1, 3.35)),
        ((-0.9, 3.15), (0.9, 3.35)),
        ((-0.9, 0.35), (0.9, 0.55)),
    ]
    for (x0, z0), (x1, z1) in parts:
        geo.add_box((x0, front, z0), (x1, back, z1), "wood")
    geo.add_box((-0.9, 0.0, 0.55), (0.9, back, 3.15), "wood")
    for x in (-0.9, 0.75):
        geo.add_box((x, front, 0.0), (x + 0.15, 0.3, 0.35), "wood")
    glass = [(-0.9, 0.55), (0.9, 0.55), (0.9, 3.15), (-0.9, 3.15)]
    geo.add_face([geo.add_vert((x, -0.06, z)) for x, z in glass], "mirror")
    return geo


def build_mirror() -> None:
    mesh = build_mesh("Mirror", mirror_geo())
    add_object("Mirror", mesh, (19.1, 10.5, FLOOR_TOP), math.radians(-90.0))


def brazier_geo() -> Geo:
    geo = Geo()
    for n in range(3):
        angle = math.tau * n / 3 + 0.5
        foot = (0.5 * math.cos(angle), 0.5 * math.sin(angle), 0.0)
        top = (0.15 * math.cos(angle), 0.15 * math.sin(angle), 0.95)
        geo.add_beam(foot, top, 0.045, "iron")
    bowl = [(0.0, 0.82), (0.2, 0.85), (0.62, 1.15), (0.72, 1.35), (0.58, 1.35)]
    bowl += [(0.5, 1.15), (0.0, 1.0)]
    geo.add_lathe(bowl, 8, "iron")
    return geo


BRAZIER_SPOTS = [(7.4, 3.7), (3.3, 3.0)]
BRAZIER_LIGHT = {"colour": "#ffb060", "radius": 9.0, "strength": 1.0}


def build_braziers() -> None:
    mesh = build_mesh("Brazier", brazier_geo())
    for n, (x, y) in enumerate(BRAZIER_SPOTS, start=1):
        z = terrain_height(x, y)
        add_object(f"Brazier.{n:03d}", mesh, (x, y, z), n * 0.9)
        add_marker(f"Brazier light.{n:03d}", (x, y, z + 2.2), dict(BRAZIER_LIGHT))


def cypress_geo(seed: int) -> Geo:
    rng = random.Random(seed)
    geo = Geo()
    geo.add_lathe([(0.3, 0.0), (0.26, 0.6), (0.2, 1.1)], 6, "wood")
    fractions = [0.0, 0.08, 0.22, 0.38, 0.55, 0.7, 0.85, 0.95, 1.0]
    radii = [0.5, 1.0, 1.4, 1.3, 1.05, 0.75, 0.45, 0.22, 0.0]
    profile = [(r, 0.8 + 6.9 * f) for r, f in zip(radii, fractions)]

    def jitter(_: int, __: int) -> tuple[float, float]:
        return (rng.uniform(0.82, 1.18), rng.uniform(-0.12, 0.12))

    geo.add_lathe(profile, 10, "foliage", jitter, rng.uniform(0.0, 1.0))
    return geo


TREE_SPOTS = [
    (2.5, 18.5, 1.0), (-3.0, 18.0, 1.15), (-11.0, 17.0, 0.9),
    (17.0, -6.0, 1.05), (13.0, -14.0, 0.95),
]  # fmt: skip


def build_trees() -> None:
    meshes = [build_mesh(f"Cypress {n}", cypress_geo(n)) for n in (11, 12)]
    for n, (x, y, size) in enumerate(TREE_SPOTS, start=1):
        spot = (x, y, terrain_height(x, y) - 0.1)
        add_object(f"Cypress.{n:03d}", meshes[n % 2], spot, n * 1.3, size)


def rock_geo(seed: int) -> Geo:
    rng = random.Random(seed)
    geo = icosphere_geo(1.0, "masonry", (0.0, 0.0, 0.0))
    geo.verts = [
        (x * rng.uniform(0.75, 1.25), y * rng.uniform(0.75, 1.25), z * 0.6)
        for x, y, z in geo.verts
    ]
    return geo


ROCK_SPOTS = [
    (-9.6, 2.8, 0.9), (-8.3, -3.6, 0.6), (1.2, 5.6, 0.7), (12.5, -3.0, 1.1),
    (15.0, -9.0, 0.8), (-15.0, 6.0, 1.2), (-2.0, 13.5, 0.6), (-13.0, -8.0, 0.9),
]  # fmt: skip


def build_rocks() -> None:
    meshes = [build_mesh(f"Rock {n}", rock_geo(n)) for n in (1, 2, 3)]
    for n, (x, y, size) in enumerate(ROCK_SPOTS, start=1):
        spot = (x, y, terrain_height(x, y) + 0.1 * size)
        add_object(f"Rock.{n:03d}", meshes[n % 3], spot, n * 2.1, size)


def build_low_wall() -> None:
    rng = random.Random(3)
    profile: Profile = [(7.0, 0.0), (13.5, 0.0)]
    for a in (13.5, 12.5, 11.5, 10.5, 9.5, 8.5, 7.5, 7.0):
        profile.append((a, rng.uniform(0.5, 1.4)))

    def place(a: float, d: float, z: float) -> Vec3:
        return (-3.25 + d, a, z + terrain_height(-3.0, a) - 0.1)

    geo = Geo()
    geo.add_prism(profile, 0.5, place, "masonry")
    add_object("Low wall", build_mesh("Low wall", geo))


def gravestone_geo(cross: bool) -> Geo:
    rounded = [(-0.35, 0.0), (0.35, 0.0), (0.35, 0.85), (0.28, 1.0), (0.12, 1.1)]
    rounded += [(-0.12, 1.1), (-0.28, 1.0), (-0.35, 0.85)]
    cross_outline = [(-0.2, 0.0), (0.2, 0.0), (0.2, 0.7), (0.5, 0.7), (0.5, 1.0)]
    cross_outline += [(0.2, 1.0), (0.2, 1.5), (-0.2, 1.5), (-0.2, 1.0), (-0.5, 1.0)]
    cross_outline += [(-0.5, 0.7), (-0.2, 0.7)]
    geo = Geo()
    outline = cross_outline if cross else rounded
    geo.add_prism(outline, 0.2, lambda a, d, z: (a, d - 0.1, z), "masonry")
    return geo


GRAVE_SPOTS = [
    (-1.0, 8.5, False, -0.5), (1.0, 9.5, True, -0.9), (3.0, 8.0, False, -0.7),
    (0.5, 11.8, False, -0.3), (2.8, 11.2, True, -1.0),
]  # fmt: skip


def build_gravestones() -> None:
    meshes = {
        False: build_mesh("Gravestone", gravestone_geo(False)),
        True: build_mesh("Gravestone cross", gravestone_geo(True)),
    }
    for n, (x, y, cross, turn) in enumerate(GRAVE_SPOTS, start=1):
        spot = (x, y, terrain_height(x, y) - 0.05)
        tilt = (0.05 * (n % 3 - 1), 0.0)
        add_object(f"Gravestone.{n:03d}", meshes[cross], spot, turn, 1.0, tilt)


def build_markers() -> None:
    start_x, start_y = -12.5, -14.0
    add_marker("Player start", (start_x, start_y, terrain_height(start_x, start_y)))
    dragon = (-14.0, 13.0, terrain_height(-14.0, 13.0))
    add_marker("Dragon", dragon)
    add_marker("Dragon's lair", dragon, {"radius": 8.0})
    inside = (CHAPEL_MIN + WALL_INNER) / 2
    width = WALL_INNER - CHAPEL_MIN
    middle = (inside, inside, FLOOR_TOP + WALL_HEIGHT / 2)
    add_marker("Chapel", middle, {"size": (width, width, WALL_HEIGHT)})
    add_marker("Fireflies", (-4.0, 8.0, 1.5), {"radius": 8.0})


def signed_volume(mesh: bpy.types.Mesh) -> float:
    total = 0.0
    for polygon in mesh.polygons:
        points = [mesh.vertices[i].co for i in polygon.vertices]
        for b, c in zip(points[1:], points[2:]):
            total += points[0].dot(b.cross(c)) / 6.0
    return total


def report() -> None:
    meshes = [obj for obj in bpy.data.objects if obj.type == "MESH"]
    triangles = sum(len(p.vertices) - 2 for o in meshes for p in o.data.polygons)
    print(f"TRIANGLES {triangles}")
    for obj in meshes:
        if signed_volume(obj.data) < -1e-6:
            print(f"INSIDE-OUT {obj.name} {signed_volume(obj.data):.3f}")


def save_scene() -> None:
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(OUTPUT_PATH), compress=False)
    OUTPUT_PATH.with_name(OUTPUT_PATH.name + "1").unlink(missing_ok=True)


def main() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    create_materials()
    build_terrain()
    build_path()
    build_pond()
    build_chapel_base()
    build_north_wall()
    build_window_glass()
    build_east_wall()
    build_pillars()
    build_benches()
    build_altar()
    build_plinth()
    build_statue()
    build_drapes()
    build_mirror()
    build_braziers()
    build_trees()
    build_rocks()
    build_low_wall()
    build_gravestones()
    build_markers()
    report()
    save_scene()


main()
