"""Read two exported cargo STEP files with FreeCAD; compare a nominal open box.

The plan is used to identify its expected extent, not as a measurement source.
The checks sample both walls, the floor and the cavity, and measure actual
FreeCAD STEP volumes and bounds. No mount or structural claims are made.
"""
import hashlib
import json
import math
from pathlib import Path
import sys
import FreeCAD as App
import Part

results=[]
for folder in map(Path,sys.argv[1:]):
    plan=json.loads((folder/'plan.json').read_text())
    b=plan['bakfiets_bucket']; lo=b['min_mm']; hi=b['max_mm']; t=b['wall_mm']
    solids=Part.read(str(folder/'frame.step')).Solids
    matches=[]
    for solid in solids:
        bb=solid.BoundBox
        bounds=[bb.XMin,bb.YMin,bb.ZMin,bb.XMax,bb.YMax,bb.ZMax]
        if max(abs(a-bb_) for a,bb_ in zip(bounds,lo+hi))<.01 and abs(solid.Volume-b['volume_mm3'])<.1:
            matches.append(solid)
    if len(matches)!=1 or not matches[0].isValid(): raise ValueError('Bucket identification failed')
    box=matches[0]; x,y,z=lo; X,Y,Z=hi; cx=(x+X)/2; cy=(y+Y)/2; cz=(z+Z)/2
    points=[([x+t/2,cy,cz],True),([X-t/2,cy,cz],True),([cx,y+t/2,cz],True),([cx,Y-t/2,cz],True),([cx,cy,z+t/2],True),([cx,cy,cz],False),([cx,cy,Z+1],False)]
    for pos, expected in points:
        if box.isInside(App.Vector(*pos),1e-7,False)!=expected: raise ValueError('Wall, floor or cavity probe failed')
    for axis, coordinates in ((0,(x,x+t,X-t,X)),(1,(y,y+t,Y-t,Y)),(2,(z,z+t))):
        planes=[]
        for face in box.Faces:
            if not isinstance(face.Surface,Part.Plane): continue
            normal=face.normalAt(0,0)
            if abs(abs((normal.x,normal.y,normal.z)[axis])-1)<1e-8:
                planes.append((face.CenterOfMass.x,face.CenterOfMass.y,face.CenterOfMass.z)[axis])
        if any(not any(abs(actual-expected)<.001 for actual in planes) for expected in coordinates):
            raise ValueError('Expected wall or floor plane is absent')
    bb=box.BoundBox
    measured_bounds=[bb.XMin,bb.YMin,bb.ZMin,bb.XMax,bb.YMax,bb.ZMax]
    results.append({'step_sha256':hashlib.sha256((folder/'frame.step').read_bytes()).hexdigest(),
                    'volume_mm3':box.Volume,'bounds_mm':measured_bounds,'solid_count':len(solids),'wall_floor_mm':t,'planes_and_probes_passed':True})
if len(results)!=2: raise ValueError('Supply precisely two STEP build folders')
if abs(results[0]['volume_mm3']-results[1]['volume_mm3'])>.01 or any(abs(a-b)>.001 for a,b in zip(results[0]['bounds_mm'],results[1]['bounds_mm'])):
    raise ValueError('Bucket must stay fixed across poses')
print(json.dumps({'freecad_version':list(App.Version()),'poses':results,'scope':'Nominal separate box; no mounting or strength certification.'},indent=2))
