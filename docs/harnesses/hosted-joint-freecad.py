"""Independent STEP witness of one member-hosted joint in each fixture.

Identify cylindrical tubes by analytical volume and midpoint, then measure
STEP body validity, cylindrical surfaces and overlap with FreeCAD. Overlap of
untrimmed solids is not a manufactured joint or a structural test.
"""
import hashlib
import json
import math
from pathlib import Path
import sys
import FreeCAD as App
import Part

folder=Path(sys.argv[1]);output=Path(sys.argv[2]);plan=json.loads((folder/'plan.json').read_text())
g=plan['geometry'];topology=plan['spec']['topology'];joint=next(j for j in topology['joints'] if 'host' in j)
hostname=joint['host']['tube'];fraction=joint['host']['fraction']
childspec=next(t for t in topology['extra_tubes'] if t['start']['tube']=='joint:'+joint['id'] or t['end']['tube']=='joint:'+joint['id'])
child=next(t for t in g['extra_tubes'] if t['id']==childspec['id'])
if hostname.startswith('rear_'):
    host=g['rear_triangle']['stays'][hostname[5:]]
    start,end=host['start_mm'],host['end_mm']
else:
    host=next(t for t in g['extra_tubes'] if t['id']==hostname)
    start,end=host['start'],host['end']
solids=Part.read(str(folder/'frame.step')).Solids
if not all(s.isValid() and s.Volume>0 for s in solids): raise ValueError('Invalid STEP solid')

def find(start,end,diameter,wall):
    length=math.dist(start,end);volume=math.pi*wall*(diameter-wall)*length
    center=[(a+b)/2 for a,b in zip(start,end)]
    matches=[s for s in solids if abs(s.Volume-volume)<.1 and math.dist(tuple(s.CenterOfMass),center)<.01]
    if len(matches)!=1: raise ValueError('Host/member body identification failed')
    solid=matches[0];axis=[(b-a)/length for a,b in zip(start,end)]
    cylinders=[f.Surface for f in solid.Faces if isinstance(f.Surface,Part.Cylinder)]
    for radius in (diameter/2,diameter/2-wall):
        if not any(abs(c.Radius-radius)<.001 and abs(abs(sum(x*y for x,y in zip(c.Axis,axis)))-1)<1e-7 for c in cylinders):
            raise ValueError('Missing tube wall cylinder')
    return solid

h=find(start,end,host['diameter_mm'],host['wall_mm']);c=find(child['start'],child['end'],child['diameter_mm'],child['wall_mm'])
expected=[a+fraction*(b-a) for a,b in zip(start,end)]
endpoint=child['start'] if childspec['start']['tube']=='joint:'+joint['id'] else child['end']
if math.dist(expected,endpoint)>1e-7: raise ValueError('Hosted joint position differs')
distance=h.distToShape(c)[0]; overlap=h.common(c).Volume
if distance>1e-6 or overlap<=1e-3: raise ValueError('Fixture untrimmed bodies do not intersect')
result={'step_sha256':hashlib.sha256((folder/'frame.step').read_bytes()).hexdigest(),
 'freecad_version':list(App.Version()),'valid_solids':len(solids),'host':hostname,'member':child['id'],
 'position_mm':expected,'host_volume_mm3':h.Volume,'member_volume_mm3':c.Volume,
 'distance_mm':distance,'untrimmed_intersection_mm3':overlap,
 'scope':'Untrimmed solids only; not a completed joint, compatibility, clearance or structural verification.'}
output.write_text(json.dumps(result,indent=2)+'\n');print(output)
