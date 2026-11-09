import FreeCAD as App, Part, json, sys, math
from BOPTools import SplitAPI
folder=sys.argv[1]; out=sys.argv[2]
plan=json.load(open(folder+'/plan.json')); sec=plan['geometry']['tubing']['seat_tube']['sections'][3]
c=App.Vector(*sec['origin_mm']); n=App.Vector(*sec['tangent']); n.normalize()
assert sec['section']['kind'] == 'round' and sec['section']['width_mm'] == 32
assert abs(sec['s_mm'] - 153.92174684695084) < 1e-6
solids=Part.read(folder+'/frame.step').Solids
assert len(solids) == 10
shape=solids[4]
assert 53000 < shape.Volume < 54000
assert shape.isValid()
plane=Part.makePlane(2000,2000,c,n); plane.translate(c-plane.CenterOfMass)
result=SplitAPI.slice(shape,[plane],'Split'); rows=[]
for solid in result.Solids:
 faces=[]
 for face in solid.Faces:
  surf=face.Surface
  if isinstance(surf,Part.Plane) and abs((face.CenterOfMass-c).dot(n))<.001:
   edges=[]
   for edge in face.Edges:
    cur=edge.Curve
    if isinstance(cur,Part.Circle):
     edges.append(dict(radius=cur.Radius,center=list(cur.Center),axis=list(cur.Axis),length=edge.Length))
    else:
     pts=[edge.valueAt(edge.FirstParameter+(edge.LastParameter-edge.FirstParameter)*i/128) for i in range(129)]
     radii=[(v-c).Length for v in pts]
     edges.append(dict(curve=type(cur).__name__,length=edge.Length, radial_range=[min(radii),max(radii)], max_plane_error=max(abs((v-c).dot(n)) for v in pts)))
   faces.append(dict(centroid=list(face.CenterOfMass),normal=list(face.normalAt(0,0)),area=face.Area,edges=edges,wire_count=len(face.Wires)))
 rows.append(dict(valid=solid.isValid(),volume=solid.Volume,faces=faces))
open(out,'w').write(json.dumps(dict(center=list(c),normal=list(n),rows=rows),indent=2))
