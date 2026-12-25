"""Export the fitted Tripo mesh using Kupang's existing game skeleton.

Run Blender on the fitted .blend with this script; output goes to a separate GLB.
"""
import bpy, json, struct, sys
from pathlib import Path
import numpy as np

root = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
from glb import Glb

original = root / 'assets/people/kupang.glb'
data = original.read_bytes()
size = struct.unpack_from('<I', data, 12)[0]
doc = json.loads(data[20:20+size])
offset = 20 + size
binary_size = struct.unpack_from('<I', data, offset)[0]
glb = Glb()
glb.json = doc
glb.bytes = bytearray(data[offset+8:offset+8+binary_size])
mesh = bpy.data.objects['Kupang Tripo fitted']
rig = next(o for o in bpy.data.objects if o.type == 'ARMATURE')
nodes = doc['nodes']
joints = doc['skins'][0]['joints']
bone_names = [nodes[i]['name'] for i in joints]
lookup = {name: i for i, name in enumerate(bone_names)}
groups = {g.index:lookup.get(g.name.split(':')[-1]) for g in mesh.vertex_groups}
image = next(n.image for m in mesh.data.materials if m and m.use_nodes for n in m.node_tree.nodes if n.type == 'TEX_IMAGE' and n.image)
image.scale(2048, 2048)
image.file_format = 'PNG'
image.filepath_raw = '/tmp/kupang-tripo-texture.png'
image.save()
pic = glb.view(Path(image.filepath_raw).read_bytes())
glb.json['images'][0] = dict(name='skin', mimeType='image/png', bufferView=pic)
me = mesh.data
me.calc_loop_triangles()
vertices = np.array([v.co[:] for v in me.vertices], dtype='f')
vertex_joints = np.zeros((len(vertices), 4), dtype='B')
vertex_weights = np.zeros((len(vertices), 4), dtype='f')
for v in me.vertices:
    weights=sorted(((groups.get(g.group),g.weight) for g in v.groups if groups.get(g.group) is not None and g.weight>0), key=lambda it:-it[1])[:4]
    if not weights: raise RuntimeError(f'unweighted vertex {v.index}')
    total=sum(w for _,w in weights)
    for k,(j,w) in enumerate(weights): vertex_joints[v.index,k]=j; vertex_weights[v.index,k]=w/total
loops=np.array([i for t in me.loop_triangles for i in t.loops], dtype='I')
vid=np.array([me.loops[i].vertex_index for i in loops],dtype='I')
pos=vertices[vid][:,[0,2,1]].copy();pos[:,2]*=-1
normal=np.array([me.loops[i].normal[:] for i in loops],dtype='f')[:,[0,2,1]].copy(); normal[:,2]*=-1
uv=np.array([me.uv_layers.active.data[i].uv[:] for i in loops],dtype='f'); uv[:,1]=1-uv[:,1]
shade=np.ones((len(loops),4),dtype='f')
attrs=dict(POSITION=glb.add(pos,34962),NORMAL=glb.add(normal,34962),TEXCOORD_0=glb.add(uv,34962),COLOR_0=glb.add(shade,34962),JOINTS_0=glb.add(vertex_joints[vid],34962),WEIGHTS_0=glb.add(vertex_weights[vid],34962))
indices=glb.add(np.arange(len(loops),dtype='I'),34963)
skin=next(i for i,m in enumerate(doc['materials']) if m.get('name')=='skin')
glb.json['meshes'][0]['primitives']=[dict(attributes=attrs,indices=indices,material=skin,mode=4)]
out=root/'assets/people/reference/kupang-tripo-game.glb'
glb.write(out)
print('EXPORTED',out,len(vertices),len(loops)//3)
