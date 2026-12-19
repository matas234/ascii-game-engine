"""Builds the dungeon under the courtyard from nothing and saves dungeon.blend.

Run: blender --background --factory-startup --python-exit-code 1 --python dungeon.py
"""

from __future__ import annotations

import math
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.append(str(Path(__file__).parent))

import bpy

from building import (
    BRAZIER_LIGHT,
    DOOR_DEPTH,
    DOOR_HEIGHT,
    DOOR_WIDTH,
    Geo,
    Vec3,
    add_door,
    add_marker,
    add_object,
    brazier_geo,
    build_mesh,
    create_materials,
    pillar_geo,
    report,
    save_scene,
)

OUTPUT_PATH = Path(__file__).resolve().with_name("dungeon.blend")

# The inside of the hall, whose floor is at zero.
WEST, EAST = -7.0, 7.0
SOUTH, NORTH = -5.0, 5.0
WALL_THICKNESS = 0.5
WALL_HEIGHT = 5.7
# Low where the camera looks in, but too high to step over.
PARAPET_HEIGHT = 0.8
DOOR_X = -4.0
# A wall with a gap parts the vault in the east from the hall.
VAULT_X = 2.5
VAULT_GAP = (-3.4, -0.6)

MATERIAL_COLOURS = {
    "flagstone": "#6c6a70",
    "masonry": "#4a4650",
    "marble": "#c8c4cc",
    "wood": "#6a4022",
    "iron": "#26262c",
}

PILLAR_SPOTS = [(-1.0, 2.6, False), (-1.0, -2.6, True), (-5.2, -2.6, False)]
BRAZIER_SPOTS = [(-6.0, 3.9), (3.6, 3.9)]
CRATE_SPOTS: list[Vec3] = [
    (5.9, -3.9, 0.4), (5.0, -3.9, 0.4), (5.45, -3.9, 1.2), (-2.6, -4.0, 0.4),
]  # fmt: skip
BARREL_SPOTS: list[Vec3] = [
    (-6.2, 0.4, 0.48), (-6.1, -0.5, 0.48), (1.6, 3.9, 0.48), (0.7, 4.1, 0.48),
]  # fmt: skip


def build_floor() -> None:
    geo = Geo()
    edge = WALL_THICKNESS
    low = (WEST - edge, SOUTH - edge, -0.5)
    high = (EAST + edge, NORTH + DOOR_DEPTH + edge, 0.0)
    geo.add_box(low, high, "masonry", top="flagstone")
    add_object("Floor", build_mesh("Floor", geo))


def build_outer_walls() -> None:
    edge = WALL_THICKNESS
    east = Geo()
    east.add_box((EAST, SOUTH, 0.0), (EAST + edge, NORTH, WALL_HEIGHT), "masonry")
    add_object("Wall east", build_mesh("Wall east", east))
    parapet = Geo()
    parapet.add_box((WEST - edge, SOUTH, 0.0), (WEST, NORTH, PARAPET_HEIGHT), "masonry")
    parapet.add_box(
        (WEST - edge, SOUTH - edge, 0.0),
        (EAST + edge, SOUTH, PARAPET_HEIGHT),
        "masonry",
    )
    add_object("Parapet", build_mesh("Parapet", parapet))


def build_north_wall() -> None:
    """Three pieces that leave a niche for the door."""
    back = NORTH + DOOR_DEPTH + WALL_THICKNESS
    left, right = DOOR_X - DOOR_WIDTH / 2, DOOR_X + DOOR_WIDTH / 2
    geo = Geo()
    geo.add_box(
        (WEST - WALL_THICKNESS, NORTH, 0.0), (left, back, WALL_HEIGHT), "masonry"
    )
    geo.add_box(
        (right, NORTH, 0.0), (EAST + WALL_THICKNESS, back, WALL_HEIGHT), "masonry"
    )
    geo.add_box((left, NORTH, DOOR_HEIGHT), (right, back, WALL_HEIGHT), "masonry")
    add_object("Wall north", build_mesh("Wall north", geo))
    add_door(DOOR_X, NORTH, 0.0)


def build_vault_wall() -> None:
    """Its southern half is low, so the camera sees into the vault."""
    south, north = VAULT_GAP
    geo = Geo()
    far = VAULT_X + WALL_THICKNESS
    geo.add_box((VAULT_X, SOUTH, 0.0), (far, south, PARAPET_HEIGHT), "masonry")
    geo.add_box((VAULT_X, north, 0.0), (far, NORTH, 1.4), "masonry")
    add_object("Vault wall", build_mesh("Vault wall", geo))


def build_tomb() -> None:
    geo = Geo()
    geo.add_box((-0.8, -1.4, 0.0), (0.8, 1.4, 0.2), "marble")
    geo.add_box((-0.6, -1.2, 0.2), (0.6, 1.2, 0.8), "marble")
    geo.add_box((-0.75, -1.35, 0.8), (0.75, 1.35, 1.0), "marble")
    add_object("Tomb", build_mesh("Tomb", geo), (5.2, 1.2, 0.0))


def build_pillars() -> None:
    meshes = {
        True: build_mesh("Pillar broken", pillar_geo(True)),
        False: build_mesh("Pillar", pillar_geo(False)),
    }
    for n, (x, y, broken) in enumerate(PILLAR_SPOTS, start=1):
        add_object(f"Pillar.{n:03d}", meshes[broken], (x, y, 0.0), n * 0.4)


def build_braziers() -> None:
    mesh = build_mesh("Brazier", brazier_geo())
    for n, (x, y) in enumerate(BRAZIER_SPOTS, start=1):
        add_object(f"Brazier.{n:03d}", mesh, (x, y, 0.0), math.tau * n / 5)
        add_marker(f"Brazier light.{n:03d}", (x, y, 2.2), dict(BRAZIER_LIGHT))


def mark_props() -> None:
    """The game puts its own crates and barrels here."""
    for name, spots in (("Crate", CRATE_SPOTS), ("Barrel", BARREL_SPOTS)):
        for n, spot in enumerate(spots, start=1):
            add_marker(f"{name}.{n:03d}", spot)


def main() -> None:
    bpy.ops.wm.read_factory_settings(use_empty=True)
    create_materials(MATERIAL_COLOURS)
    build_floor()
    build_outer_walls()
    build_north_wall()
    build_vault_wall()
    build_tomb()
    build_pillars()
    build_braziers()
    mark_props()
    report()
    save_scene(OUTPUT_PATH)


main()
