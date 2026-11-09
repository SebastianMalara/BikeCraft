"""Portable, physically explicit nominal beam frame study.

The reference assembly supplies abstract datums and independent seating only.
Only the named head shell, BB shell and explicit extra tubes become CAD bodies.
"""
from typing import Literal
from pydantic import field_validator

from .assembly import AssemblyDocument, load_project
from .models import StrictModel
from .solidcraft import (_native_resolve, build_plan, command, extra_tube_name,
                         revolve_profile, round_tube)
from .geometry import norm, radial_axis, sub, unit


class BeamStudyDocument(StrictModel):
    study_document_version: Literal[1]
    kind: Literal['beam']
    cad_profile: Literal['explicit-tube-graph-v1']
    reference_assembly: AssemblyDocument

    @field_validator('study_document_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise ValueError('Unsupported beam study document version')
        return value


def _validate_reference(assembly):
    if not isinstance(assembly, AssemblyDocument):
        raise ValueError('Beam study requires a reference assembly')
    if assembly.seating is None or assembly.seating.independent_fit_datum is None:
        raise ValueError('Beam study requires an independent saddle reference')
    if any(getattr(assembly, key) is not None for key in ('front_end','drivetrain','rider','brakes','mass_properties','cargo','cables','rack','pump','fenders')) or assembly.accessories or assembly.component_presets:
        raise ValueError('Beam study does not support mounted components other than the independent saddle reference')
    spec=assembly.frame.geometry; topology=spec.topology
    if (not topology or not topology.omit_top_tube or not topology.omit_down_tube
            or len(topology.extra_tubes) < 2):
        raise ValueError('Beam study requires omitted standard top/down tubes and at least two declared extra tubes')
    if spec.rear_triangle or spec.seat_sleeve or spec.seat_sleeve_lower or spec.tube_overrides:
        raise ValueError('Beam study does not support rear triangle, sleeves or custom standard tubes')
    if not assembly.frame.appearance.empty():
        raise ValueError('Beam study does not support frame appearance or decals')
    members={tube.id for tube in topology.extra_tubes}
    allowed={'head_tube','bb_shell','rear_axle'} | members | {'joint:'+joint.id for joint in topology.joints}
    graph={key:set() for key in members | {'head_tube','bb_shell'}}
    shared={}
    for tube in topology.extra_tubes:
        for endpoint in (tube.start,tube.end):
            host=endpoint.tube
            if host not in allowed:
                raise ValueError(f'Beam study does not support host {host}')
            if host == 'rear_axle':
                continue  # An abstract datum never connects members.
            if host.startswith('joint:'):
                shared.setdefault(host,[]).append(tube.id)
            else:
                graph[tube.id].add(host);graph[host].add(tube.id)
    for attached in shared.values():
        for a in attached:
            graph[a].update(b for b in attached if b != a)
    seen=set(); pending=['head_tube']
    while pending:
        node=pending.pop()
        if node not in seen:
            seen.add(node);pending.extend(graph[node]-seen)
    if 'bb_shell' not in seen:
        raise ValueError('Beam study requires a declared nominal path between head tube and BB shell')
    return spec


def create_beam_document(assembly):
    source=load_project(assembly);_validate_reference(source)
    study=BeamStudyDocument(study_document_version=1,kind='beam',cad_profile='explicit-tube-graph-v1',reference_assembly=source)
    compile_beam(study)
    return study


def load_beam_document(payload):
    study=BeamStudyDocument.model_validate(payload)
    return study, compile_beam(study)['beam']


def compile_beam(payload):
    study=payload if isinstance(payload,BeamStudyDocument) else BeamStudyDocument.model_validate(payload)
    assembly=study.reference_assembly;spec=_validate_reference(assembly)
    response,digest=_native_resolve('assembly.solve',assembly.model_dump(mode='json',exclude_none=True))
    result=response['result'];frame=result['geometry'];points=frame['points'];extras=frame.get('extra_tubes',[])
    if len(extras) != len(spec.topology.extra_tubes):
        raise ValueError('Beam study could not resolve every declared tube')
    head_start,head_end=points['head_bottom'],points['head_top']
    head_axis=unit(sub(head_end,head_start));lower,upper=spec.head_diameters
    commands=revolve_profile('Head_tube_PROXY',head_start,head_axis,radial_axis(head_axis),[
        [0,lower/2],[spec.head_length,upper/2],[spec.head_length,spec.head_id/2],[0,spec.head_id/2]])
    wall=(spec.bb_od-spec.bb_bore)/2 if spec.bb_bore is not None else 2.
    commands+=round_tube('BB_shell_PROXY',[0,-spec.bb_width/2,0],[0,spec.bb_width/2,0],spec.bb_od,[(0,wall),(spec.bb_width,wall)])
    for tube in extras:
        commands+=round_tube(extra_tube_name(tube),tube['start'],tube['end'],tube['diameter_mm'],[(0,tube['wall_mm']),(tube['length_mm'],tube['wall_mm'])])
    bodies=[c['params']['body_name'] for c in commands if c['command'].startswith('solid.') and 'body_name' in c['params']]
    commands += [command('browser.visibility',folder='sketches',visible=False),
                 command('material.assign',bodies=bodies,material='Steel'),
                 command('appearance.assign',bodies=bodies,color='#b9c98e')]
    limits=['Only the declared head shell, BB shell and extra tubes are modeled; no standard seat tube, top/down tube, standard rear stays, seatpost or wheel bodies.',
            'Rear axle and rider reference are abstract datums. No dropout, axle hardware, fit, collision, weld, miter or construction qualification is modeled.',
            'Separate hollow tubes may overlap; nominal graph links do not certify physical contact or strength.']
    beam={'coordinates':frame['coordinates'],'head_bottom_mm':head_start,'head_top_mm':head_end,
          'bb_mm':points['bb'],'rear_axle_datum_mm':points['rear_axle'],
          'seat_fit':result['seating']['datums'],'members':extras,'modeled_bodies':bodies,'limitations':limits}
    geometry={'coordinates':frame['coordinates'],'points':{'bb':points['bb'],'head_bottom':head_start,'head_top':head_end},
              'tubes':{},'extra_tubes':extras,'warnings':limits}
    meta={**{key:response[key] for key in ('contract_version','engine','generator_versions','host_adapter')},'binary_sha256':digest}
    return {'schema_version':1,'spec':spec.model_dump(),'geometry':geometry,'engine_metadata':meta,'commands':commands,'limitations':limits,'beam':beam}


async def build_beam(payload, *, root=None):
    study=payload if isinstance(payload,BeamStudyDocument) else BeamStudyDocument.model_validate(payload)
    plan=compile_beam(study)
    interfaces={'schema_version':1,'kind':'beam-study-datums','scope':'Abstract reference datums only; no physical attachment or fit is asserted.',
                'bb_mm':plan['beam']['bb_mm'],'head_bottom_mm':plan['beam']['head_bottom_mm'],'head_top_mm':plan['beam']['head_top_mm'],
                'rear_axle_datum_mm':plan['beam']['rear_axle_datum_mm'],'seat_fit':plan['beam']['seat_fit']}
    return await build_plan(study.reference_assembly.frame.geometry,plan,study,root=root,interfaces_override=interfaces)
