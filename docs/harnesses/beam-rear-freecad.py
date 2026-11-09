"""Opt-in FreeCAD witness for examples/beam-rear-support-study.json STEP.

Run with FreeCAD's Python as documented in beam-study.md. Uses plan only for
identifying bodies; all volumes, distances, Booleans and surfaces are read anew
from the STEP, not from SolidCraft measurements.
"""
import hashlib
import json
import math
from pathlib import Path
import sys
import FreeCAD as App
import Part

folder=Path(sys.argv[1]); output=Path(sys.argv[2])
plan=json.loads((folder/'plan.json').read_text()); beam=plan['beam']; rear=beam['rear_support']
solids=Part.read(str(folder/'frame.step')).Solids
if len(solids)!=len(beam['modeled_bodies']) or not all(s.isValid() and s.Volume>0 for s in solids):
    raise RuntimeError('STEP body count or validity differs from the declared study')


def find(volume, center):
    matches=[s for s in solids if abs(s.Volume-volume)/volume < .002 and
             math.dist(tuple(s.CenterOfMass),center) < .05]
    if len(matches)!=1: raise RuntimeError('Body identification is missing or ambiguous')
    return matches[0]


d=rear['dropouts'];x,_,z=d['rear_axle_mm'];t=d['plate_thickness_mm'];hole=d['axle_diameter_mm']
plate_volume=(d['plate_length_mm']*d['plate_height_mm']-math.pi*(hole/2)**2)*t
plates={side:find(plate_volume,[x,d[side+'_reference_y_mm']+sign*t/2,z]) for side,sign in [('left',1),('drive',-1)]}
a=rear['axle'];axle=find(math.pi*(a['diameter_mm']/2)**2*a['length_mm'],[x,0,z])
for name,solid,radius in [('left',plates['left'],hole/2),('drive',plates['drive'],hole/2),('axle',axle,a['diameter_mm']/2)]:
    cylinders=[face.Surface for face in solid.Faces if isinstance(face.Surface,Part.Cylinder)]
    if not any(abs(c.Radius-radius)<.001 and abs(abs(c.Axis.y)-1)<1e-6 and abs(c.Center.x-x)<.001 and abs(c.Center.z-z)<.001 for c in cylinders):
        raise RuntimeError(name+' does not expose the declared coaxial cylindrical surface')

results=[]
for side,plate in plates.items():
    distance=plate.distToShape(axle)[0]; overlap=plate.common(axle).Volume
    if abs(distance-a['diametral_clearance_mm']/2)>.001 or overlap>1e-6:
        raise RuntimeError(side+' axle/plate clearance differs from declared geometry')
    results.append({'pair':'axle/'+side,'distance_mm':distance,'intersection_mm3':overlap})
for connection in rear['connections']:
    member=next(m for m in beam['members'] if m['id']==connection['member'])
    center=[(u+v)/2 for u,v in zip(member['start'],member['end'])]
    tube=find(member['volume_mm3'],center);plate=plates[connection['side']]
    distance=plate.distToShape(tube)[0]; overlap=plate.common(tube).Volume
    if distance>1e-6 or overlap<=1e-3:
        raise RuntimeError(connection['member']+' does not intersect the declared plate in this fixture')
    results.append({'pair':connection['member']+'/'+connection['side'],'distance_mm':distance,'intersection_mm3':overlap})
output.write_text(json.dumps({'step_sha256':hashlib.sha256((folder/'frame.step').read_bytes()).hexdigest(),
    'freecad_version':list(App.Version()),'solid_count':len(solids),'all_valid':True,'hole_radius_mm':hole/2,
    'axle_radius_mm':a['diameter_mm']/2,'pairs':results,
    'scope':'STEP solids only; untrimmed intersections are not welds, fit or structural verification.'},indent=2)+'\n')
print(output)
