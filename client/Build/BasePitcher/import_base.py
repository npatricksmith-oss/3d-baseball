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
for obj in [mat, mesh]:
    if not assets.save_loaded_asset(obj, False):
        raise RuntimeError('Save failed for ' + obj.get_name())
ue.log('BB_BASE05 imported mesh and uniform')
