#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.12,<3.13"
# dependencies = ["cadquery-ocp", "numpy", "trimesh", "scipy", "networkx", "fast-simplification"]
# ///
"""model.py KEYBOARD.step: makes devices/arcboard_mk22.glb, a light model of what can be seen of the right half, with the parts named
as in devices/arcboard_mk22.json. Electronics, screws, gears and the CAD's own helpers are left out. About half a minute."""
import json,pathlib,re,sys
import numpy as np,trimesh,fast_simplification
from OCP.STEPCAFControl import STEPCAFControl_Reader
from OCP.XCAFApp import XCAFApp_Application
from OCP.TDocStd import TDocStd_Document
from OCP.TCollection import TCollection_ExtendedString
from OCP.XCAFDoc import XCAFDoc_DocumentTool,XCAFDoc_ShapeTool
from OCP.TDF import TDF_Label
from OCP.OCP.collections import Sequence_TDF_Label as TDF_LabelSequence
from OCP.TDataStd import TDataStd_Name
from OCP.TopLoc import TopLoc_Location
from OCP.BRepMesh import BRepMesh_IncrementalMesh
from OCP.TopExp import TopExp_Explorer
from OCP.TopAbs import TopAbs_FACE,TopAbs_REVERSED
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool

DEVICES=pathlib.Path(__file__).resolve().parents[1]/'devices'
dev=json.load(open(DEVICES/'arcboard_mk22.json'))
ST=XCAFDoc_ShapeTool
def name(l):
    n=TDataStd_Name()
    return n.Get().ToExtString() if l.FindAttribute(TDataStd_Name.GetID_s(),n) else '?'
def walk(l,loc=None,path=()):
    """yield (path, definition label, location) for every node"""
    loc=loc or TopLoc_Location()
    ref=l
    if ST.IsReference_s(l):
        ref=TDF_Label(); ST.GetReferredShape_s(l,ref)
        loc=loc.Multiplied(ST.GetLocation_s(l))
    nm=name(ref); p=path+(nm,)
    kids=TDF_LabelSequence(); ST.GetComponents_s(ref,kids)
    yield p,ref,loc,kids.Length()
    for i in range(1,kids.Length()+1): yield from walk(kids.Value(i),loc,p)

# what is never seen, by the name of the part or of anything it is in
BAD=re.compile(r'cutter|jig|tracing|joint-helper|aligning|pcb|PCB|SMD|SOT|SOIC|SOP|Metric|LQFP|bearing|inner-race|outer-race|shield|Helical|Healical|ring-gear-v2/ring-gear|idler|hex|screw|dowel|support|ttc|pieces|clip|trim-ring|holddown|retainer|LED|led-pcb|led-tray|led-blocker|FPC|CONN|CRYSTAL|_L\d|SOD|F1206|spring|wire-guide|5mm|stem-extender|receiver|drive-gear|Lens|lofts|ring_reference',re.I)
# what's inside an encoder and behind the wing's led panel, for a closer look at them
INSIDE=re.compile(r'mk22-wing-insert/led-tray$|Healical Gear \(75R|mk22-top-encoder/pcb/top-encoder-pcb-v2/(SW-TH|top-encoder-pcb_PCB|LED-|FFC)|rotating-assy/outer-bearing')

def tri(sh):
    BRepMesh_IncrementalMesh(sh,0.08,False,0.35,True)
    V=[];F=[];n=0; e=TopExp_Explorer(sh,TopAbs_FACE)
    while e.More():
        f=TopoDS.Face_s(e.Current()) if hasattr(TopoDS,'Face_s') else TopoDS.Face(e.Current())
        l=TopLoc_Location(); T=BRep_Tool.Triangulation_s(f,l)
        if T:
            tr=l.Transformation(); rev=f.Orientation()==TopAbs_REVERSED
            for i in range(1,T.NbNodes()+1):
                p=T.Node(i).Transformed(tr); V.append((p.X(),p.Y(),p.Z()))
            for i in range(1,T.NbTriangles()+1):
                q=T.Triangle(i); a,b,c=q.Value(1),q.Value(2),q.Value(3)
                F.append((n+a-1,n+c-1,n+b-1) if rev else (n+a-1,n+b-1,n+c-1))
            n+=T.NbNodes()
        e.Next()
    return np.array(V,np.float32).reshape(-1,3),np.array(F,np.int32).reshape(-1,3)

app=XCAFApp_Application.GetApplication_s()
d=TDocStd_Document(TCollection_ExtendedString("BinXCAF")); app.InitDocument(d)
r=STEPCAFControl_Reader(); r.SetNameMode(True)
r.ReadFile(sys.argv[1]); r.Transfer(d)
s=TDF_LabelSequence(); XCAFDoc_DocumentTool.ShapeTool_s(d.Main()).GetFreeShapes(s)
L=[];M=[]
for i in range(1,s.Length()+1):
  for p,ref,loc,k in walk(s.Value(i)):
    if k or (any(BAD.search(x) for x in p[1:]) and not INSIDE.search('/'.join(p))): continue
    v,f=tri(ST.GetShape_s(ref).Moved(loc))
    if not len(f): continue
    L.append(dict(n=len(L),path='/'.join(p),lo=v.min(0).tolist(),hi=v.max(0).tolist())); M.append((v,f))

def conv(v): return np.stack([v[:,1],v[:,2],v[:,0]],1)   # x right, y up, z towards the user
mid=lambda o:((o['lo'][1]+o['hi'][1])/2,(o['lo'][0]+o['hi'][0])/2)
S=trimesh.Scene(); rows=[]
def add(name,ns,keep=1.0,filt=None):
    ms=[]
    for n in ns:
        v,f=M[n]; m=trimesh.Trimesh(conv(v),f,process=False); m.merge_vertices(digits_vertex=3); m.update_faces(m.nondegenerate_faces()); 
        if keep<1 and len(m.faces)>400:
            a,b=fast_simplification.simplify(np.asarray(m.vertices,np.float32),np.asarray(m.faces,np.int32),1-keep,agg=3); m=trimesh.Trimesh(a,b,process=False)
        ms.append(m)
    m=trimesh.util.concatenate(ms) if len(ms)>1 else ms[0]
    S.add_geometry(m,node_name=name,geom_name=name); rows.append((name,len(m.faces)))
caps=[o for o in L if 'xda-1u/' in o['path']]; th=[o for o in L if 'xda-1.5u' in o['path']]
caps.sort(key=lambda o:mid(o)[0])
for c in range(6):
    for r,o in enumerate(sorted(caps[c*4:c*4+4],key=lambda o:mid(o)[1])): add(f'R_R{r+1}_C{c+1}',[o['n']],.6)
# pixels of the board's file -> mm, from the keys
P=[];Q=[]
for p in dev['parts']:
    n=p['names'][1]
    if p['kind']=='key':
        g=S.geometry[n].bounds; P.append([*p['at'],1]); Q.append([(g[0][0]+g[1][0])/2,(g[0][2]+g[1][2])/2])
A,res,_,_=np.linalg.lstsq(np.array(P,float),np.array(Q),rcond=None); print('fit',A.round(3).tolist(),'rms',np.sqrt(np.mean((np.array(P)@A-Q)**2)))
left=list(th)
for p in dev['parts']:
    if p['kind']!='thumb': continue
    at=np.array([*p['at'],1])@A; o=min(left,key=lambda o:np.hypot(*(np.array(mid(o))-at))); left.remove(o)
    print(p['names'][1],at.round(),mid(o)); add(p['names'][1],[o['n']],.6)
by=lambda s,i=-1:[o['n'] for o in L if s in o['path']][i]
add('R_PADDLE_1',[by('left-paddle/left')]);add('R_PADDLE_2',[by('middle-paddle/')]);add('R_PADDLE_3',[by('right-paddle/')])
w=sorted([o for o in L if 'tpu-cover' in o['path']],key=lambda o:mid(o)[1]); add('R_TOP_UPPER',[w[0]['n']]);add('R_TOP_LOWER',[w[1]['n']])
add('R_RING',[by('grip-v2/SOLID')],.35); add('ball',[by('/trackball')])
add('dpad_base',[by('dpad-assy-v2/base-assy/base')]);add('dpad_cap',[by('base-assy/cap')]);add('dpad_pad',[by('pad/COMPOUND')]);
# the dpad's lights are one part there, and the right one is missing: it's the left one turned round the pad's middle
v,f=M[by('pad/diffusers')]; m=trimesh.Trimesh(conv(v),f,process=False); m.merge_vertices(digits_vertex=3)
lights=list(m.split(only_watertight=False)); at=lambda one:one.bounds.mean(0)
left=min(lights,key=lambda one:at(one)[0]); up,down=sorted([one for one in lights if one is not left],key=lambda one:at(one)[2])
middle=(at(up)+at(down))/2; way=np.cross(at(up)-middle,at(left)-middle)
right=left.copy(); right.apply_transform(trimesh.transformations.rotation_matrix(np.pi,way,middle))
for way_,one in dict(UP=up,RIGHT=right,DOWN=down,LEFT=left).items(): S.add_geometry(one,node_name='R_DPAD_'+way_,geom_name='R_DPAD_'+way_)
# what's in an encoder: seen only when that's open
add('in_RING_gear',[by('Healical Gear (75R')],.5)
E_=[[o['n'] for o in L if 'mk22-top-encoder/' in o['path'] and s in o['path']] for s in ('wheel/SOLID','/axle','outer-bearing','top-encoder-pcb_PCB','SW-TH_EC10','LED-SMD')]
for part,name in zip(('hub','axle','bearing','pcb','encoder','leds'),E_):
    for which,side in (('TOP_UPPER',w[0]),('TOP_LOWER',w[1])):
        mine=[n for n in name if np.hypot(*(np.array(mid(L[n]))-mid(side)))<np.hypot(*(np.array(mid(L[n]))-mid(w[1] if side is w[0] else w[0])))]
        add(f'in_{which}_{part}',mine,.4)

# the wing's led panel: the diffuser shines through the insert's slots, and a plate right in front of it through the logo
add('body_ledtray',[by('wing-insert/led-tray')]);add('R_PANEL_SURROUND',[by('wing-insert/diffuser')])
g=S.geometry['R_PANEL_SURROUND']; big=np.argmax(g.area_faces*(g.face_normals[:,0]>.5)); out=g.face_normals[big]
up=np.array([0,1,0])-out*out[1]; up/=np.linalg.norm(up); across=np.cross(up,out)
face=g.triangles[big].mean(0)@out+.2; V=g.vertices; u=(V@up); r_=(V@across); um,rm=(u.min()+u.max())/2,(r_.min()+r_.max())/2
plate=[across*(rm+a*32)+up*(um+b*8.5)+out*face for a,b in((-1,-1),(1,-1),(1,1),(-1,1))]
S.add_geometry(trimesh.Trimesh(plate,[[0,1,2],[0,2,3]],process=False),node_name='R_PANEL_LOGO',geom_name='R_PANEL_LOGO')

bodies=dict(shell='mk22-top-shell-v3/SOLID',bottom='mk22-bottom-shell-v3/SOLID',fascia='fascia-surface/COMPOUND',palm='with-palmrest/palm-rest',tray='palmrest-structure/tray',rest='palmrest-structure/SOLID',insert='wing-insert/SOLID',back='backplate-v2/SOLID',keywell='mk22-keywell/base',thumb='main-shell/COMPOUND',top2='top2/SOLID',hat='drive-hat/SOLID',dshell='dpad-shell/SOLID',ringbody='ring-gear-v2/body',lcd='240X280-LCD',arm='lcd-arm',capper='capper-capper',caps='keywell-capper/SOLID',fins='diffuser-base',finhold='indicator-holder',ffc='ffc-top2')
for k,s in bodies.items(): add('body_'+k,[by(s)],.3)
S.export(DEVICES/'arcboard_mk22.glb'); print(sum(r[1] for r in rows),'triangles in arcboard_mk22.glb')
