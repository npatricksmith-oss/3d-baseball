"""UE editor commandlet. Import only the bind, never a baked pitch."""
import unreal as ue
from pathlib import Path

source = Path(ue.Paths.convert_relative_path_to_full(ue.Paths.project_dir())) / 'Build/BasePitcher'
dest = '/Game/BasePitcher'
tools = ue.AssetToolsHelpers.get_asset_tools()
assets = ue.EditorAssetLibrary
assets.make_directory(dest)

def ingest(file, options=None):
    task = ue.AssetImportTask()
    task.filename = str(source / file)
    task.destination_path = dest
    task.automated = True
    task.replace_existing = True
    task.save = True
    if options:
        task.options = options
    tools.import_asset_tasks([task])
    obj = assets.load_asset(dest + '/' + Path(file).stem)
    if not obj or not task.imported_object_paths:
        raise RuntimeError('Import failed for ' + file)
    return obj


def build_lods(mesh):
    # Screen size is the projected bounds diameter, including the component's bounds scale.
    # Reduce from the original each time. Leave LOD0 and the entire skeleton intact.
    levels = [(1.0, 1.0), (0.25, 0.95), (0.08, 0.70), (0.02, 0.26)]
    groups = []
    for fraction, size in levels:
        group = ue.SkeletalMeshLODGroupSettings()
        group.set_editor_property('screen_size', ue.PerPlatformFloat(default=size))
        group.set_editor_property('lod_hysteresis', 0.025)
        reduction = group.get_editor_property('reduction_settings')
        reduction.set_editor_property('num_of_triangles_percentage', fraction)
        reduction.set_editor_property('num_of_vert_percentage', 1.0)
        reduction.set_editor_property('max_deviation_percentage', 0.0)
        group.set_editor_property('reduction_settings', reduction)
        groups.append(group)

    editor = ue.SkeletalMeshEditorSubsystem
    settings = ue.SkeletalMeshLODSettings()
    settings.set_editor_property('lod_groups', groups)
    # New slots inherit the preceding LOD's settings. Apply our exact ratios once all exist.
    if editor.get_lod_count(mesh) != len(levels):
        if not editor.regenerate_lod(mesh, len(levels)):
            raise RuntimeError('Could not allocate BASE 05 LODs')
    mesh.lod_settings = settings
    if not editor.regenerate_lod(mesh, len(levels), True, False):
        raise RuntimeError('Could not reduce BASE 05')
    # The settings were copied into the mesh. Do not save a reference to a transient asset.
    mesh.lod_settings = None
    subsystem = ue.get_editor_subsystem(editor)
    counts = [subsystem.get_num_verts(mesh, i) for i in range(editor.get_lod_count(mesh))]
    ue.log(f'BB_BASE05 LOD vertices: {counts}')
    if len(counts) != len(levels) or not all(a > b > 0 for a, b in zip(counts, counts[1:])):
        raise RuntimeError(f'Invalid BASE 05 LODs: {counts}')


ui = ue.FbxImportUI()
ui.automated_import_should_detect_type = False
ui.mesh_type_to_import = ue.FBXImportType.FBXIT_SKELETAL_MESH
ui.import_as_skeletal = True
ui.import_mesh = True
ui.import_animations = False
ui.import_materials = False
ui.import_textures = False
ui.create_physics_asset = False
data = ui.skeletal_mesh_import_data
data.set_editor_property('convert_scene', True)
data.set_editor_property('convert_scene_unit', True)
data.set_editor_property('normal_import_method', ue.FBXNormalImportMethod.FBXNIM_IMPORT_NORMALS)
mesh = ingest('BASE05.fbx', ui)
if not isinstance(mesh, ue.SkeletalMesh):
    raise RuntimeError('Expected a skeletal mesh')
# No physics asset. The bind only spans -13..25 cm along the stride (local Y),
# but the seed 7 delivery spans -75..119. Extend just that axis before scaling.
mesh.set_editor_property('negative_bounds_extension', ue.Vector(0, 60, 0))
mesh.set_editor_property('positive_bounds_extension', ue.Vector(0, 90, 0))
atlas = ingest('Larks.png')
key = dest + '/M_Larks'
if assets.does_asset_exist(key):
    mat = assets.load_asset(key)
else:
    mat = tools.create_asset('M_Larks', dest, ue.Material, ue.MaterialFactoryNew())
edit = ue.MaterialEditingLibrary
edit.delete_all_material_expressions(mat)
node = edit.create_material_expression(mat, ue.MaterialExpressionTextureSample, -400, 0)
node.set_editor_property('texture', atlas)
edit.connect_material_property(node, 'RGB', ue.MaterialProperty.MP_BASE_COLOR)
mat.set_editor_property('two_sided', True)
edit.set_material_usage(mat, ue.MaterialUsage.MATUSAGE_SKELETAL_MESH)
edit.recompile_material(mat)
slots = mesh.get_editor_property('materials')
slots[0].set_editor_property('material_interface', mat)
mesh.set_editor_property('materials', slots)
build_lods(mesh)
for obj in [mesh, mat]:
    if not assets.save_loaded_asset(obj, False):
        raise RuntimeError('Save failed for ' + obj.get_name())
ue.log('BB_BASE05 imported mesh and uniform')
