"""Helpers shared by the level scripts: meshes, markers, doors and saving."""

from __future__ import annotations

import math
import random
from collections.abc import Callable
from pathlib import Path

import bpy
from mathutils import Vector

Vec3 = tuple[float, float, float]
Profile = list[tuple[float, float]]
Place = Callable[[float, float, float], Vec3]
Jitter = Callable[[int, int], tuple[float, float]]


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


def create_materials(colours: dict[str, str]) -> None:
    for name, code in colours.items():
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


BRAZIER_LIGHT = {"colour": "#ffb060", "radius": 9.0, "strength": 1.0}


DOOR_WIDTH = 1.4
DOOR_HEIGHT = 2.2
# Shallow, because the camera looks in from the side.
DOOR_DEPTH = 0.35


def door_geo() -> Geo:
    """Planks with iron bands. Faces -y, with its sill at the origin."""
    geo = Geo()
    half = DOOR_WIDTH / 2
    geo.add_box((-half, 0.0, 0.0), (half, 0.1, DOOR_HEIGHT), "wood")
    for z in (0.4, 1.65):
        geo.add_box((-half, -0.04, z), (half, 0.0, z + 0.14), "iron")
    geo.add_box((half - 0.35, -0.1, 1.0), (half - 0.2, 0.0, 1.15), "iron")
    return geo


def add_door(x: float, y: float, z: float) -> None:
    """Fills the back of a niche, `y` being its front. Both markers are for the game."""
    leaf = y + DOOR_DEPTH
    add_object("Door leaf", build_mesh("Door leaf", door_geo()), (x, leaf, z))
    threshold = (x, leaf - 0.15, z + DOOR_HEIGHT / 2)
    add_marker("Door", threshold, {"size": (DOOR_WIDTH, 0.3, DOOR_HEIGHT)})
    add_marker("Doorstep", (x, y - 1.0, 0.0))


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


def save_scene(path: Path) -> None:
    bpy.context.preferences.filepaths.save_version = 0
    bpy.ops.wm.save_as_mainfile(filepath=str(path), compress=False)
    path.with_name(path.name + "1").unlink(missing_ok=True)
