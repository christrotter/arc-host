"""Reads a CAD file (STEP) for model.py and pedals-model.py: its parts by name, each as triangles."""
import numpy as np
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

def read(path,isSeen=lambda path:True):
    """Each seen part that has a shape: [its number, its path and its box], and [its points and triangles], in mm as the CAD has them"""
    app=XCAFApp_Application.GetApplication_s()
    d=TDocStd_Document(TCollection_ExtendedString("BinXCAF")); app.InitDocument(d)
    r=STEPCAFControl_Reader(); r.SetNameMode(True)
    r.ReadFile(path); r.Transfer(d)
    s=TDF_LabelSequence(); XCAFDoc_DocumentTool.ShapeTool_s(d.Main()).GetFreeShapes(s)
    L=[];M=[]
    for i in range(1,s.Length()+1):
      for p,ref,loc,k in walk(s.Value(i)):
        if k or not isSeen(p): continue
        v,f=tri(ST.GetShape_s(ref).Moved(loc))
        if not len(f): continue
        L.append(dict(n=len(L),path='/'.join(p),lo=v.min(0).tolist(),hi=v.max(0).tolist())); M.append((v,f))
    return L,M
