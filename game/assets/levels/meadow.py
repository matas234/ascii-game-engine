"""Builds meadow.glb, the walk demo's level, in Blender.

Run: blender --background --factory-startup --python meadow.py
Lengths are metres; the engine draws 8 characters to a metre.
"""

import math
import os

import bpy

HERE = os.path.dirname(os.path.abspath(__file__))
FIELD = 10.5
FIELD_CELLS = 168
PATH_RADIUS = 1.375
PATH_WIDTH = 0.375
POND_AT = (0.0, -1.375)
POND_RADIUS = 0.9375
POND_LEVEL = 0.175
EGG_AT = (-2.0, 0.625)
EGG_RADIUS = 0.4375
# A low hill the path climbs over, on the east side.
HILL_AT = (1.375, 0.0)
HILL_RADIUS = 0.9
HILL_HEIGHT = 0.2
HUT_AT = (-0.625, 0.5)
HUT_SIZE = (0.625, 0.5, 0.4375)
ROOF_RISE = 0.3125
OVERHANG = 0.05


def clear_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)


def material(name, colour, **properties):
    made = bpy.data.materials.new(name)
    if made.node_tree is None:
        made.use_nodes = True
    shader = next(
        node for node in made.node_tree.nodes if node.type == "BSDF_PRINCIPLED"
    )
    shader.inputs["Base Color"].default_value = (*colour, 1.0)
    for key, value in properties.items():
        made[key] = value
    return made


def mesh_object(name, vertices, faces, materials, face_materials=None):
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(vertices, [], faces)
    for slot in materials:
        mesh.materials.append(slot)
    if face_materials:
        for polygon, index in zip(mesh.polygons, face_materials):
            polygon.material_index = index
    mesh.update()
    made = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(made)
    return made


def hill(x, y):
    distance = math.hypot(x - HILL_AT[0], y - HILL_AT[1]) / HILL_RADIUS
    rise = HILL_HEIGHT * (math.cos(math.pi * distance) + 1) / 2 if distance < 1 else 0
    return (x, y, rise)


def ground(turf, dirt):
    step = FIELD / FIELD_CELLS
    corner = -FIELD / 2
    row = FIELD_CELLS + 1
    vertices = [
        hill(corner + x * step, corner + y * step)
        for y in range(row)
        for x in range(row)
    ]
    faces, kinds = [], []
    for y in range(FIELD_CELLS):
        for x in range(FIELD_CELLS):
            first = y * row + x
            faces.append((first, first + 1, first + row + 1, first + row))
            centre = math.hypot(corner + (x + 0.5) * step, corner + (y + 0.5) * step)
            kinds.append(1 if abs(centre - PATH_RADIUS) < PATH_WIDTH / 2 else 0)
    mesh_object("Ground", vertices, faces, [turf, dirt], kinds)


def pond(water):
    sides = 48
    vertices = [(0.0, 0.0, 0.0)] + [
        (
            POND_RADIUS * math.cos(math.tau * side / sides),
            POND_RADIUS * math.sin(math.tau * side / sides),
            0.0,
        )
        for side in range(sides)
    ]
    faces = [(0, 1 + side, 1 + (side + 1) % sides) for side in range(sides)]
    made = mesh_object("Pond", vertices, faces, [water])
    made.location = (*POND_AT, POND_LEVEL)


def egg(scales):
    bpy.ops.mesh.primitive_uv_sphere_add(
        segments=48, ring_count=24, radius=EGG_RADIUS, location=(*EGG_AT, EGG_RADIUS)
    )
    made = bpy.context.active_object
    made.name = "Egg"
    made.scale = (1.0, 1.0, 1.25)
    made.data.materials.append(scales)
    bpy.ops.object.shade_smooth()


def hut(stone, tiles):
    (x, y), (width, depth, height) = HUT_AT, HUT_SIZE
    left, right, front, back = x - width / 2, x + width / 2, y - depth / 2, y + depth / 2
    floor = [(left, front, 0), (right, front, 0), (right, back, 0), (left, back, 0)]
    eaves = [(px, py, height) for px, py, _ in floor]
    ridge = [(x, front, height + ROOF_RISE), (x, back, height + ROOF_RISE)]
    walls = floor + eaves + ridge
    wall_faces = [
        (0, 1, 5, 4),
        (1, 2, 6, 5),
        (2, 3, 7, 6),
        (3, 0, 4, 7),
        (4, 5, 8),
        (6, 7, 9),
    ]
    mesh_object("Hut walls", walls, wall_faces, [stone])
    out = OVERHANG
    roof = [
        (left - out, front - out, height),
        (x, front - out, height + ROOF_RISE),
        (x, back + out, height + ROOF_RISE),
        (left - out, back + out, height),
        (right + out, front - out, height),
        (right + out, back + out, height),
    ]
    mesh_object("Hut roof", roof, [(0, 1, 2, 3), (1, 4, 5, 2)], [tiles])


def empty(name, location, **properties):
    made = bpy.data.objects.new(name, None)
    made.location = location
    for key, value in properties.items():
        made[key] = value
    bpy.context.scene.collection.objects.link(made)


def build():
    clear_scene()
    bpy.context.scene["characters_per_metre"] = 8.0
    turf = material("turf", (0.1, 0.38, 0.08))
    dirt = material("dirt", (0.42, 0.28, 0.14))
    water = material("water", (0.15, 0.4, 0.85), raindrops_per_second=2.5)
    dragon = material(
        "dragon_egg",
        (0.1, 0.35, 0.4),
        kind="scales",
        per_uv=[28.0, 14.0],
        rim_colour="#4dd9bf",
    )
    stone = material(
        "stone",
        (0.1, 0.09, 0.08),
        kind="courses",
        brick=[0.1, 0.09, 0.08],
        joint=[0.7, 0.65, 0.55],
        cells_wide=3.0,
    )
    tiles = material(
        "roof_tiles",
        (0.12, 0.04, 0.02),
        kind="courses",
        brick=[0.12, 0.04, 0.02],
        joint=[0.85, 0.3, 0.15],
        cells_wide=2.0,
    )
    ground(turf, dirt)
    pond(water)
    egg(dragon)
    hut(stone, tiles)
    empty("Fox path", (0.0, 0.0, 0.0), radius=PATH_RADIUS)
    empty("Flag", (0.0, 0.0, 0.0), spawn="flag")
    bpy.ops.export_scene.gltf(
        filepath=os.path.join(HERE, "meadow.glb"),
        export_format="GLB",
        export_extras=True,
        export_yup=True,
        export_cameras=False,
        export_lights=False,
    )


build()
