"""Unreal editor commandlet. Dress the existing BASE mesh for a lineup."""
import unreal as ue

folder = '/Game/BasePitcher'
assets = ue.EditorAssetLibrary
edit = ue.MaterialEditingLibrary
atlas = assets.load_asset(folder + '/Larks')
if not atlas:
    raise RuntimeError('Import BASE05 first')
if assets.does_asset_exist(folder + '/M_Lineup'):
    mat = assets.load_asset(folder + '/M_Lineup')
else:
    mat = ue.AssetToolsHelpers.get_asset_tools().create_asset(
        'M_Lineup', folder, ue.Material, ue.MaterialFactoryNew())
edit.delete_all_material_expressions(mat)
mat.set_editor_property('two_sided', True)
mat.set_editor_property('blend_mode', ue.BlendMode.BLEND_MASKED)


def node(kind, x, y, **properties):
    expr = edit.create_material_expression(mat, kind, x, y)
    for name, value in properties.items():
        expr.set_editor_property(name, value)
    return expr


def connect(source, target, pin=''):
    if not edit.connect_material_expressions(source, '', target, pin):
        raise RuntimeError('Could not connect ' + str(source) + ' to ' + str(target) + '.' + pin)


# Work in bind centimetres so the markings deform with the shirt. The
# follower supplies the same import-axis correction as for the joints.
rest = node(ue.MaterialExpressionVertexInterpolator, -700, -500)
connect(node(ue.MaterialExpressionPreSkinnedPosition, -1000, -500), rest)
inputs = {
    'Rest': rest,
    'UV': node(ue.MaterialExpressionTextureCoordinate, -700, -350),
    'Atlas': node(ue.MaterialExpressionTextureSample, -700, -200, texture=atlas),
    'Jersey': node(ue.MaterialExpressionTextureObjectParameter, -700, 100,
                   parameter_name='Jersey', texture=atlas),
    'LeagueKit': node(ue.MaterialExpressionScalarParameter, -700, 250, parameter_name='LeagueKit'),
    'Helmet': node(ue.MaterialExpressionScalarParameter, -700, 350, parameter_name='Helmet'),
}
for index, name in enumerate(('BindX', 'BindY', 'BindZ', 'SkinTone', 'Cloth', 'Trim',
                              'CapColor', 'Accent', 'Sleeve', 'Pants')):
    inputs[name] = node(ue.MaterialExpressionVectorParameter, -700, 500 + 160 * index,
                        parameter_name=name)

# The atlas bands come from art/pitcher/prepare.py. The fitted cap and
# HOLLOW 27 are raised geometry on the same material as the face and shirt.
# Mask just those panels, preserving the shirt underneath at every LOD.
code = """
float3 p = float3(dot(Rest, BindX.rgb), dot(Rest, BindY.rgb), dot(Rest, BindZ.rgb));
float band = floor((1 - UV.y) * 16);
bool trim = band == 5 || band == 8;
bool cap = p.z > 170 && band >= 3;
bool lettering = trim && abs(p.x) < 16.5 &&
    (p.y < 0 ? (p.z > 121 && p.z < 155) : (p.z > 131 && p.z < 144));
bool hide = lettering || (cap && Helmet > 0.5);

// FigureShop's unflipped jersey has the front centred at 1/4 and the
// number at 3/4. +X is the player's left. Reverse the back projection.
float u = p.y > 0 ? 0.25 + p.x / 100 : 0.75 - p.x / 100;
float v = saturate((158 - p.z) / 47);
float3 shirt = Texture2DSample(Jersey, JerseySampler, float2(u, v)).rgb;
float3 color = Atlas.rgb;
if (band == 0) color = SkinTone.rgb;
if (band == 3) color = Cloth.rgb;
// Retain the atlas pinstripes relative to its ivory cloth (sRGB green 228).
if (band == 9 || band == 10) color = (band == 9 ? shirt : Cloth.rgb) * (Atlas.g / 0.776);
if (band == 11 || (band == 8 && p.z > 100)) color = Trim.rgb;
if (LeagueKit > 0.5) {
    // BASE's original L is raised embroidery. Remove it and tint the crown,
    // visor and seams separately. Leave eyes, skin and hair alone.
    if (cap) {
        hide = hide || band == 4;
        color = ((p.y > 17.2 && p.z < 180) || band == 5 || band == 6) ? Accent.rgb : CapColor.rgb;
    } else if (band == 9) color = shirt;
    else if (band == 10) color = Sleeve.rgb;
    else if (band == 3) color = Pants.rgb;
    else if (band == 5) color = Accent.rgb;
    else if (band == 8 || band == 13) color = CapColor.rgb;
    else if (band == 11) color = abs(p.z - 37.5) < 1.4 ? Accent.rgb : CapColor.rgb;
}
return float4(color, hide ? 0 : 1);
"""
pins = []
for name in inputs:
    pin = ue.CustomInput()
    pin.set_editor_property('input_name', name)
    pins.append(pin)
dress = node(ue.MaterialExpressionCustom, -350, 0, inputs=pins, code=code,
             output_type=ue.CustomMaterialOutputType.CMOT_FLOAT4)
for name, expr in inputs.items():
    connect(expr, dress, name)
for rgb, prop in [(True, ue.MaterialProperty.MP_BASE_COLOR), (False, ue.MaterialProperty.MP_OPACITY_MASK)]:
    mask = node(ue.MaterialExpressionComponentMask, -150, 0 if rgb else 200,
                r=rgb, g=rgb, b=rgb, a=not rgb)
    connect(dress, mask)
    if not edit.connect_material_property(mask, '', prop):
        raise RuntimeError('Could not connect ' + str(prop))
edit.set_material_usage(mat, ue.MaterialUsage.MATUSAGE_SKELETAL_MESH)
edit.recompile_material(mat)
if not assets.save_loaded_asset(mat, False):
    raise RuntimeError('Could not save M_Lineup')
