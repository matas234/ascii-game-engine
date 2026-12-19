"""Builds crate.blend and barrel.blend, centred on their origins."""

import math
from pathlib import Path

import bpy

Vec3 = tuple[float, float, float]
Face = tuple[tuple[int, ...], str]

COLOURS = {"wood": (0.45, 0.23, 0.09, 1.0), "iron": (0.14, 0.14, 0.17, 1.0)}
CRATE_SIDE = 0.8
BOARD = 0.09
INSET = 0.04
BARREL_SIDES = 12
# Height from the middle, radius, and the material from here to the next ring.
BARREL_RINGS = (
    (-0.48, 0.29, "wood"),
    (-0.32, 0.345, "iron"),
    (-0.25, 0.36, "wood"),
    (0.25, 0.36, "iron"),
    (0.32, 0.345, "wood"),
    (0.48, 0.29, "wood"),
)


def add_crate_side(verts: list[Vec3], faces: list[Face], axis: int, sign: int) -> None:
    """A frame of boards around a panel that sits a little deeper."""
    half = CRATE_SIDE / 2
    first = len(verts)
    for reach, depth in ((half, half), (half - BOARD, half), (half - BOARD, half - INSET)):
        for u, v in ((-1, -1), (1, -1), (1, 1), (-1, 1)):
            corner = [0.0, 0.0, 0.0]
            corner[axis] = sign * depth
            corner[(axis + 1) % 3] = sign * u * reach
            corner[(axis + 2) % 3] = v * reach
            verts.append((corner[0], corner[1], corner[2]))
    for ring in (0, 4):
        for side in range(4):
            a, b = first + ring + side, first + ring + (side + 1) % 4
            faces.append(((a, b, b + 4, a + 4), "wood"))
    faces.append((tuple(range(first + 8, first + 12)), "wood"))


def crate_geometry() -> tuple[list[Vec3], list[Face]]:
    verts: list[Vec3] = []
    faces: list[Face] = []
    for axis in range(3):
        for sign in (-1, 1):
            add_crate_side(verts, faces, axis, sign)
    return verts, faces


def barrel_geometry() -> tuple[list[Vec3], list[Face]]:
    angles = [side * math.tau / BARREL_SIDES for side in range(BARREL_SIDES)]
    verts = [
        (radius * math.cos(angle), radius * math.sin(angle), height)
        for height, radius, _ in BARREL_RINGS
        for angle in angles
    ]
    faces: list[Face] = []
    for ring, (_, _, material) in enumerate(BARREL_RINGS[:-1]):
        start = ring * BARREL_SIDES
        for side in range(BARREL_SIDES):
            a, b = start + side, start + (side + 1) % BARREL_SIDES
            faces.append(((a, b, b + BARREL_SIDES, a + BARREL_SIDES), material))
    top = (len(BARREL_RINGS) - 1) * BARREL_SIDES
    faces.append((tuple(reversed(range(BARREL_SIDES))), "wood"))
    faces.append((tuple(range(top, top + BARREL_SIDES)), "wood"))
    return verts, faces


def assign_uv(mesh: bpy.types.Mesh) -> None:
    """Flat projection along each face's main direction, in metres."""
    layer = mesh.uv_layers.new(name="UVMap")
    axes = ((1, 2), (0, 2), (0, 1))
    for polygon in mesh.polygons:
        sizes = [abs(part) for part in polygon.normal]
        u, v = axes[sizes.index(max(sizes))]
        for loop in polygon.loop_indices:
            corner = mesh.vertices[mesh.loops[loop].vertex_index].co
            layer.data[loop].uv = (corner[u], corner[v])


def add_material(mesh: bpy.types.Mesh, name: str) -> None:
    material = bpy.data.materials.new(name)
    shader = material.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = COLOURS[name]
    mesh.materials.append(material)


def save(name: str, geometry: tuple[list[Vec3], list[Face]]) -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    verts, faces = geometry
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(verts, [], [corners for corners, _ in faces])
    materials = list(dict.fromkeys(material for _, material in faces))
    for material in materials:
        add_material(mesh, material)
    for polygon, (_, material) in zip(mesh.polygons, faces):
        polygon.material_index = materials.index(material)
    assign_uv(mesh)
    model = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(model)
    bpy.context.preferences.filepaths.save_version = 0
    path = Path(__file__).with_name(f"{name}.blend")
    bpy.ops.wm.save_as_mainfile(filepath=str(path), compress=True)


save("crate", crate_geometry())
save("barrel", barrel_geometry())
