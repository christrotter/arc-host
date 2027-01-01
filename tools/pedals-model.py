#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["cadquery-ocp", "numpy", "trimesh", "scipy", "networkx", "fast-simplification"]
# ///
"""pedals-model.py PEDALS.step: makes devices/arcpedals_mk2.glb, a light model of what can be seen of the right foot's, with the
pedals named as in devices/arcpedals_mk2.json. The left foot's is its mirror image. About 10 seconds."""
import pathlib,re,sys
import numpy as np,trimesh,fast_simplification
sys.dont_write_bytecode=True
import cad
from scipy import ndimage

DEVICES=pathlib.Path(__file__).resolve().parents[1]/'devices'
L,M=cad.read(sys.argv[1],lambda path:not re.search('electronics|wiring-capture|switchbody|led-tray|led-mount','/'.join(path)))
S=trimesh.Scene(); total=0
def put(name,mesh):
    global total
    total+=len(mesh.faces); S.add_geometry(mesh,node_name=name,geom_name=name)
def whole(part):
    v,f=M[part['n']]; mesh=trimesh.Trimesh(np.stack([v[:,0],v[:,2],-v[:,1]],1),f,process=False)   # x right, y up, z towards the user
    mesh.merge_vertices(digits_vertex=3); mesh.update_faces(mesh.nondegenerate_faces()); return mesh
def light(mesh,keep):
    if keep==1 or len(mesh.faces)<400: return mesh
    v,f=fast_simplification.simplify(np.asarray(mesh.vertices,np.float32),np.asarray(mesh.faces,np.int32),1-keep,agg=3)
    return trimesh.Trimesh(v,f,process=False)
def parts(like): return [part for part in L if re.search(like,part['path'])]
def add(name,like,keep=.5):
    meshes=[light(whole(part),keep) for part in parts(like)]
    assert meshes,name
    put(name,trimesh.util.concatenate(meshes))

def slot(mesh,to):
    """the hole in a pedal that its led shines through, as a plate just inside it: where one can see right through it from the
    foot's side. `to` is about where the foot is"""
    normals,areas=mesh.face_normals,mesh.area_faces
    way=normals[np.argmax([areas[normals@n>.999].sum() if n@to>.5 else 0 for n in normals])]
    face=normals@way>.999; way=(normals[face]*areas[face][:,None]).sum(0); way/=np.linalg.norm(way)
    level=np.average((mesh.triangles_center@way)[face],weights=areas[face])
    a=np.cross(way,[0,0,1]); a/=np.linalg.norm(a); b=np.cross(way,a); STEP=.25
    flat=np.stack([mesh.vertices@a,mesh.vertices@b],1); low=flat.min(0)-1; flat=(flat-low)/STEP
    isOpen=np.ones(np.ceil(flat.max(0)).astype(int)+5,bool)
    for p,q,r in flat[mesh.faces]:
        x0,y0=np.floor(np.min([p,q,r],0)).astype(int); x1,y1=np.ceil(np.max([p,q,r],0)).astype(int)+1
        x,y=np.mgrid[x0:x1,y0:y1]; side=lambda u,v:(v[0]-u[0])*(y-u[1])-(v[1]-u[1])*(x-u[0])
        d=np.stack([side(p,q),side(q,r),side(r,p)]); isOpen[x0:x1,y0:y1]&=~((d>=0).all(0)|(d<=0).all(0))
    holes,count=ndimage.label(isOpen); outside=holes[0,0]
    biggest=max((n for n in range(1,count+1) if n!=outside),key=lambda n:(holes==n).sum())
    at=np.argwhere(holes==biggest); middle=at.mean(0); long,short=np.linalg.svd(at-middle,full_matrices=False)[2]
    (l0,l1),(s0,s1)=[(((at-middle)@axis).min(),((at-middle)@axis).max()) for axis in(long,short)]
    print('slot',round((l1-l0)*STEP,1),round((s1-s0)*STEP,1))
    corners=[]
    for x,y in((l0,s0),(l1,s0),(l1,s1),(l0,s1)):
        u,v=(middle+long*x+short*y)*STEP+low; corners.append(a*u+b*v+way*(level-1.2))
    if np.cross(corners[1]-corners[0],corners[2]-corners[0])@way<0: corners.reverse()
    return trimesh.Trimesh(corners,[[0,1,2],[0,2,3]],process=False)

side=sorted(parts('side-button'),key=lambda part:part['lo'][0])
UP=[0,1,0]
for name,part,to in(('TOE',parts('toe-pedal')[0],UP),('BALL',parts('ball-pedal')[0],UP),('LEFT',side[0],[1,0,0]),('RIGHT',side[1],[-1,0,0])):
    mesh=whole(part); put(f'PEDAL_R_{name}',light(mesh,.5)); put(f'slot_{name}',slot(mesh,to))
# the hoods over the lights between the pedals, from the left front one round
for i,part in enumerate(sorted(parts('led-tunnel/hood'),key=lambda part:(part['lo'][0]>0,part['lo'][1]))): put(f'hood_{i+1}',light(whole(part),.5))
add('body_tunnels','led-tunnel/SOLID',.3)
add('body_floor',r'base/SOLID|foot-floor|heel-plate|heel-buffer|side-switch-housing/SOLID|end-plate')
add('body_arms','outer-angle-shell'); add('body_sleeves','sleeve-body')
add('body_rails',r'/angle-shell[^/]*/SOLID|end-cap|big-shell(?!.*raised)'); add('body_heel','heel-backer|heel-frame'); add('letters','raised-letters',1)
S.export(DEVICES/'arcpedals_mk2.glb'); print(total,'triangles in arcpedals_mk2.glb')
