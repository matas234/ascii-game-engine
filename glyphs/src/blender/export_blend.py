import sys

import bpy

output = sys.argv[sys.argv.index("--") + 1]

bpy.ops.export_scene.gltf(
    filepath=output,
    export_format="GLB",
    export_yup=False,
    export_animation_mode="ACTIONS",
    export_extras=True,
    export_skins=True,
    export_all_influences=True,
    export_apply=True,
    export_vertex_color="ACTIVE",
)
