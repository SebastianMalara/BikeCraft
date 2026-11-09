import FreeCAD as App, Part, json, sys, math
from BOPTools import SplitAPI
if len(sys.argv) == 4 and sys.argv[3] == '--oval':
    folder,out=sys.argv[1:3]; plan=json.load(open(folder+'/plan.json')); tube=plan['geometry']['tubing']['top_tube']; s=tube['sections'][0]
    a,b=tube['path']['points']; c=App.Vector(*[(x+y)/2 for x,y in zip(a,b)]); n=App.Vector(*s['tangent']); u=App.Vector(*s['axis_u']); v=App.Vector(*s['axis_v'])
    assert s['section']['kind'] == 'oval' and s['section']['width_mm'] == 36
    assert s['section']['height_mm'] == 26 and s['section']['wall_mm'] == .8
    solids=Part.read(folder+'/frame.step').Solids
    assert len(solids) == 10
    shape=solids[4]
    assert shape.isValid() and 40000 < shape.Volume < 42000
    plane=Part.makePlane(2000,2000,c,n); plane.translate(c-plane.CenterOfMass)
    result=SplitAPI.slice(shape,[plane],'Split'); rows=[]
    for solid in result.Solids:
     faces=[]
     for face in solid.Faces:
      if isinstance(face.Surface,Part.Plane) and abs((face.CenterOfMass-c).dot(n))<.01:
       edges=[]
       for wire in face.Wires:
        entries=[]
        for edge in wire.Edges:
         pts=[edge.valueAt(edge.FirstParameter+(edge.LastParameter-edge.FirstParameter)*i/128) for i in range(129)]
         xy=[((p-c).dot(u),(p-c).dot(v)) for p in pts]
         entries.append({'curve':type(edge.Curve).__name__,'length':edge.Length,'x_range':[min(x for x,y in xy),max(x for x,y in xy)],'y_range':[min(y for x,y in xy),max(y for x,y in xy)],'samples_xy':xy})
        edges.append(entries)
       faces.append({'centroid':list(face.CenterOfMass),'normal':list(face.normalAt(0,0)),'area':face.Area,'wires':edges})
     rows.append({'valid':solid.isValid(),'volume':solid.Volume,'faces':faces})
    point=(18/math.sqrt(2),13/math.sqrt(2))
    sampled=min(math.dist(point,(17.2*math.cos(math.pi*i/400000),
                                    12.2*math.sin(math.pi*i/400000)))
                for i in range(200001))
    open(out,'w').write(json.dumps({'center':list(c),'normal':list(n),'rows':rows,
        'nominal_45deg_sampled_distance_mm':sampled},indent=2))
    sys.exit(0)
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
