"""Independent STEP witness for the synthetic mounted mixte assembly.

Uses the plan's end points and diameters only to identify the four distinct
straight tube solids; reads their cylinders, validity and overlap from STEP.
Intersections are untrimmed study material, never weld or fit certification.
"""
import hashlib
import json
import math
from pathlib import Path
import sys
import FreeCAD as App
import Part

folder=Path(sys.argv[1]); output=Path(sys.argv[2])
plan=json.loads((folder/'plan.json').read_text()); geom=plan['geometry']
solids=Part.read(str(folder/'frame.step')).Solids
if len(solids)!=81 or not all(s.isValid() and s.Volume>0 for s in solids):
    raise ValueError('Unexpected STEP inventory or invalid solid')


def tube(start,end,diameter,wall):
    length=math.dist(start,end)
    volume=math.pi*wall*(diameter-wall)*length
    center=[(a+b)/2 for a,b in zip(start,end)]
    found=[s for s in solids if abs(s.Volume-volume)<.1 and math.dist(tuple(s.CenterOfMass),center)<.01]
    if len(found)!=1: raise ValueError('Tube STEP identification is missing or ambiguous')
    solid=found[0]; axis=[(b-a)/length for a,b in zip(start,end)]
    cylinders=[f.Surface for f in solid.Faces if isinstance(f.Surface,Part.Cylinder)]
    for radius in (diameter/2,diameter/2-wall):
        if not any(abs(c.Radius-radius)<.001 and abs(abs(sum(x*y for x,y in zip(c.Axis,axis)))-1)<1e-7 for c in cylinders):
            raise ValueError('Tube wall cylinders or their orientation differ')
    return solid


pairs=[]
for side in ('left','drive'):
    rail=next(t for t in geom['extra_tubes'] if t['id']=='longherone-'+side)
    stay=geom['rear_triangle']['stays']['chain_'+side]
    a=tube(rail['start'],rail['end'],rail['diameter_mm'],rail['wall_mm'])
    b=tube(stay['start_mm'],stay['end_mm'],stay['diameter_mm'],stay['wall_mm'])
    distance=a.distToShape(b)[0]; volume=a.common(b).Volume
    if distance>1e-6 or volume<=1e-3: raise ValueError('Declared pair does not overlap in this STEP')
    pairs.append({'side':side,'rail_volume_mm3':a.Volume,'stay_volume_mm3':b.Volume,
                  'distance_mm':distance,'untrimmed_intersection_mm3':volume})
report={'freecad_version':list(App.Version()),'step_sha256':hashlib.sha256((folder/'frame.step').read_bytes()).hexdigest(),
        'solid_count':len(solids),'all_valid':True,'tube_cylinders_verified':True,'pairs':pairs,
        'scope':'Untrimmed nominal solids only; no joints, fit, brakes, wheel clearance or structural verification.'}
output.write_text(json.dumps(report,indent=2)+'\n')
print(output)
