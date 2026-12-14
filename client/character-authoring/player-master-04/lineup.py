import bpy, sys
from pathlib import Path
out = Path(sys.argv[sys.argv.index('--')+1]).resolve()
out.mkdir(exist_ok=True,parents=True)
root = bpy.data.objects['PLAYER    |    Body controls']
scene = bpy.context.scene
keys = ("Height cm","Muscularity","Adiposity","Leg balance cm","Upper arm length cm","Forearm length cm","Trunk fullness")
presets = [
    ('tall-lanky',(197,.24,.05,4,2.6,2.5,-.65)),
    ('short-lanky',(177,.20,.08,3.5,.2,1,-.65)),
    ('tall-heavy',(197,.68,.95,-2,1.4,.4,1)),
    ('short-heavy',(177,.52,.95,-2,-1,-1.5,1)),
    ('mid-muscular',(188,.95,.27,0,2,-1,0)),
    ('master',(188,.52,.32,0,0,0,0)),
]
scene.render.resolution_x = 300
scene.render.resolution_y = 440
scene.render.resolution_percentage = 100
scene.cycles.samples = 24
scene.cycles.use_denoising = False
for name, settings in presets:
    for k,v in zip(keys,settings): root[k]=float(v)
    root.update_tag()
    bpy.context.view_layer.update()
    for view in ("Front", "Profile"):
        scene.camera = bpy.data.objects[view]
        scene.render.filepath = str(out / (name+"-"+view.lower()+".png"))
        bpy.ops.render.render(write_still=True)
