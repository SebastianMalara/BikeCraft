"""Portable, physically explicit nominal beam frame study.

The reference assembly supplies abstract datums and independent seating only.
CAD contains the head shell, BB shell, explicit extra tubes and optional
declared generic rear plates and axle.
"""
from typing import Literal
from pydantic import Field, field_validator, model_validator
import math

from .diagnostics import PublicInputError
from .assembly import AssemblyDocument, load_project
from .models import StrictModel
from .solidcraft import (_native_resolve, build_plan, command, extra_tube_name,
                         revolve_profile, round_tube)
from .geometry import norm, radial_axis, sub, unit
from .rear_triangle import Dropouts, resolve_dropouts
from .rear_triangle_cad import dropout_commands


class BeamDropouts(StrictModel):
    left_reference_y_mm: float = Field(gt=0,lt=200,strict=True)
    drive_reference_y_mm: float = Field(gt=-200,lt=0,strict=True)
    plate_length_mm: float = Field(gt=5,lt=200,strict=True)
    plate_height_mm: float = Field(gt=5,lt=200,strict=True)
    plate_thickness_mm: float = Field(gt=0,lt=40,strict=True)
    hole_diameter_mm: float = Field(gt=1,lt=40,strict=True)


class BeamRearConnection(StrictModel):
    member: str = Field(pattern=r'^[a-z][a-z0-9-]{0,23}$')
    endpoint: Literal['start','end']
    side: Literal['left','drive']


class BeamRearSupport(StrictModel):
    dropouts: BeamDropouts
    axle_diameter_mm: float = Field(gt=1,lt=40,strict=True)
    axle_length_mm: float = Field(gt=0,le=500,strict=True)
    connections: list[BeamRearConnection] = Field(min_length=2,max_length=16)


class BeamStudyDocument(StrictModel):
    study_document_version: Literal[1]
    kind: Literal['beam']
    cad_profile: Literal['explicit-tube-graph-v1','explicit-tube-graph-rear-v1']
    reference_assembly: AssemblyDocument
    rear_support: BeamRearSupport | None = Field(default=None,exclude_if=lambda value: value is None)

    @field_validator('study_document_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1:
            raise PublicInputError('Unsupported beam study document version')
        return value

    @model_validator(mode='after')
    def profile_matches_support(self):
        if (self.cad_profile == 'explicit-tube-graph-rear-v1') != (self.rear_support is not None):
            raise PublicInputError('Beam CAD profile must match the declared rear support')
        return self


def _validate_reference(assembly):
    if not isinstance(assembly, AssemblyDocument):
        raise PublicInputError('Beam study requires a reference assembly')
    if assembly.seating is None or assembly.seating.independent_fit_datum is None:
        raise PublicInputError('Beam study requires an independent saddle reference')
    if any(getattr(assembly, key) is not None for key in ('front_end','drivetrain','rider','brakes','mass_properties','cargo','cables','rack','pump','fenders')) or assembly.accessories or assembly.component_presets:
        raise PublicInputError('Beam study does not support mounted components other than the independent saddle reference')
    spec=assembly.frame.geometry; topology=spec.topology
    if (not topology or not topology.omit_top_tube or not topology.omit_down_tube
            or len(topology.extra_tubes) < 2):
        raise PublicInputError('Beam study requires omitted standard top/down tubes and at least two declared extra tubes')
    if spec.rear_triangle or spec.seat_sleeve or spec.seat_sleeve_lower or spec.tube_overrides:
        raise PublicInputError('Beam study does not support rear triangle, sleeves or custom standard tubes')
    if not assembly.frame.appearance.empty():
        raise PublicInputError('Beam study does not support frame appearance or decals')
    members={tube.id for tube in topology.extra_tubes}
    allowed={'head_tube','bb_shell','rear_axle'} | members | {'joint:'+joint.id for joint in topology.joints}
    for tube in topology.extra_tubes:
        for endpoint in (tube.start,tube.end):
            if endpoint.tube not in allowed:
                raise PublicInputError('Beam study does not support the selected host tube.')
    for joint in topology.joints:
        if joint.host and joint.host.tube not in (members | {'head_tube','bb_shell'}):
            raise PublicInputError('Beam study does not support the selected joint host.')
    return spec


def _beam_connectivity(spec, rear):
    """Validate one nominal head-to-BB path, including verified plate declarations.

    Shared joint IDs are nominal connections. The rear axle datum and axle
    clearance do not connect the two plates, even if their bodies exist.
    """
    topology=spec.topology
    graph={name:set() for name in ('head_tube','bb_shell')}
    links=set()
    def connect(a,b,basis):
        graph.setdefault(a,set()).add(b); graph.setdefault(b,set()).add(a)
        left,right=sorted((a,b)); links.add((left,right,basis))
    for tube in topology.extra_tubes:
        member='tube:'+tube.id
        graph.setdefault(member,set())
        for endpoint in (tube.start,tube.end):
            host=endpoint.tube
            if host == 'rear_axle':
                continue
            connect(member, host if host in ('head_tube','bb_shell') or host.startswith('joint:') else 'tube:'+host,
                    'shared_nominal_joint' if host.startswith('joint:') else 'declared_member_host')
    for joint in topology.joints:
        if joint.host:
            host=joint.host.tube
            connect('joint:'+joint.id, host if host in ('head_tube','bb_shell') else 'tube:'+host,
                    'declared_hosted_joint')
    if rear:
        for connection in rear['connections']:
            connect('tube:'+connection['member'], 'dropout:'+connection['side'],
                    'validated_declared_'+connection['endpoint']+'_on_plate')
    todo=[('head_tube',['head_tube'])]; visited=set()
    while todo:
        node,path=todo.pop(0)
        if node == 'bb_shell':
            return {'head_to_bb_path':path,
                    'connections':[{'a':a,'b':b,'basis':basis} for a,b,basis in sorted(links)],
                    'scope':'Declared nominal links only; no physical joint, contact or strength is certified. The axle does not connect the plates.'}
        if node in visited: continue
        visited.add(node)
        todo.extend((other,path+[other]) for other in sorted(graph[node]) if other not in visited)
    raise PublicInputError('Beam study requires a declared nominal path between head tube and BB shell')

def create_beam_document(assembly, rear_support=None):
    source=load_project(assembly);_validate_reference(source)
    study=BeamStudyDocument(study_document_version=1,kind='beam',cad_profile='explicit-tube-graph-rear-v1' if rear_support is not None else 'explicit-tube-graph-v1',reference_assembly=source,rear_support=rear_support)
    compile_beam(study)
    return study


def load_beam_document(payload):
    study=BeamStudyDocument.model_validate(payload)
    return study, compile_beam(study)['beam']


def _rear_support_geometry(support, spec, rear_axle, extras):
    d=support.dropouts
    if abs(d.left_reference_y_mm-spec.rear_old/2)>1e-7 or abs(d.drive_reference_y_mm+spec.rear_old/2)>1e-7:
        raise PublicInputError('Beam dropout inner faces must match the declared rear OLD')
    if d.hole_diameter_mm-support.axle_diameter_mm < .2-1e-9:
        raise PublicInputError('Beam axle requires at least 0.2 mm diametral clearance in the holes')
    if support.axle_length_mm < spec.rear_old+2*d.plate_thickness_mm:
        raise PublicInputError('Beam axle must span both dropout plates')
    dropout_spec=Dropouts(mode='fixed',left_reference_y_mm=d.left_reference_y_mm,
        drive_reference_y_mm=d.drive_reference_y_mm,plate_length_mm=d.plate_length_mm,
        plate_height_mm=d.plate_height_mm,plate_thickness_mm=d.plate_thickness_mm,
        axle_diameter_mm=d.hole_diameter_mm)
    plates=resolve_dropouts(dropout_spec,rear_axle,spec.rear_old)
    members={tube['id']:tube for tube in extras}; seen=set(); sides=set(); connections=[]
    for connection in support.connections:
        key=(connection.member,connection.endpoint)
        if key in seen or connection.member not in members:
            raise PublicInputError('Beam rear connections must reference distinct existing tube endpoints')
        seen.add(key); sides.add(connection.side)
        tube=members[connection.member]; point=tube[connection.endpoint]; radius=tube['diameter_mm']/2
        face=d.left_reference_y_mm if connection.side=='left' else d.drive_reference_y_mm
        x=point[0]-rear_axle[0]; z=point[2]-rear_axle[2]
        if (abs(point[1]-face)>1e-6 or abs(x)+radius >= d.plate_length_mm/2 or
                abs(z)+radius >= d.plate_height_mm/2 or math.hypot(x,z)-radius <= d.hole_diameter_mm/2):
            raise PublicInputError('Beam rear connection center and tube radius must lie on plate material outside the axle hole')
        connections.append({**connection.model_dump(mode='json'),'point_mm':point,'tube_radius_mm':radius})
    if sides != {'left','drive'}:
        raise PublicInputError('Beam rear support requires a declared tube endpoint on each plate')
    axle={'start_mm':[rear_axle[0],-support.axle_length_mm/2,rear_axle[2]],
          'end_mm':[rear_axle[0],support.axle_length_mm/2,rear_axle[2]],
          'diameter_mm':support.axle_diameter_mm,'length_mm':support.axle_length_mm,
          'diametral_clearance_mm':d.hole_diameter_mm-support.axle_diameter_mm}
    return {'dropouts':plates,'axle':axle,'connections':connections}


def compile_beam(payload):
    study=payload if isinstance(payload,BeamStudyDocument) else BeamStudyDocument.model_validate(payload)
    assembly=study.reference_assembly;spec=_validate_reference(assembly)
    response,digest=_native_resolve('assembly.solve',assembly.model_dump(mode='json',exclude_none=True))
    result=response['result'];frame=result['geometry'];points=frame['points'];extras=frame.get('extra_tubes',[])
    if len(extras) != len(spec.topology.extra_tubes):
        raise PublicInputError('Beam study could not resolve every declared tube')
    head_start,head_end=points['head_bottom'],points['head_top']
    head_axis=unit(sub(head_end,head_start));lower,upper=spec.head_diameters
    rear = _rear_support_geometry(study.rear_support,spec,points['rear_axle'],extras) if study.rear_support else None
    connectivity = _beam_connectivity(spec,rear)
    commands=revolve_profile('Head_tube_PROXY',head_start,head_axis,radial_axis(head_axis),[
        [0,lower/2],[spec.head_length,upper/2],[spec.head_length,spec.head_id/2],[0,spec.head_id/2]])
    wall=(spec.bb_od-spec.bb_bore)/2 if spec.bb_bore is not None else 2.
    commands+=round_tube('BB_shell_PROXY',[0,-spec.bb_width/2,0],[0,spec.bb_width/2,0],spec.bb_od,[(0,wall),(spec.bb_width,wall)])
    for tube in extras:
        commands+=round_tube(extra_tube_name(tube),tube['start'],tube['end'],tube['diameter_mm'],[(0,tube['wall_mm']),(tube['length_mm'],tube['wall_mm'])])
    if rear:
        for side in ('left','drive'):
            commands += dropout_commands(side,rear['dropouts'])
        axle=rear['axle']
        commands.append(command('solid.cylinder',base=axle['start_mm'],axis=[0,1,0],diameter=axle['diameter_mm'],
                                height=axle['length_mm'],operation='new',body_name='beam_rear_axle',name='beam_rear_axle'))
    bodies=[c['params']['body_name'] for c in commands if c['command'].startswith('solid.') and 'body_name' in c['params']]
    commands += [command('browser.visibility',folder='sketches',visible=False),
                 command('material.assign',bodies=bodies,material='Steel'),
                 command('appearance.assign',bodies=bodies,color='#b9c98e')]
    limits=['Only the declared head shell, BB shell, extra tubes and optional rear support are modeled; no standard seat tube, top/down tube, standard rear stays, seatpost or wheel bodies.',
            ('Declared generic dropout plates and a simple axle are study solids, not a hub, wheel or certified mounting.' if rear else 'Rear axle and rider reference are abstract datums. No dropout or axle hardware is modeled.'),
            'No fit, collision, weld, miter or construction qualification is modeled.',
            'Separate hollow tubes may overlap; nominal graph links do not certify physical contact or strength.']
    beam={'coordinates':frame['coordinates'],'head_bottom_mm':head_start,'head_top_mm':head_end,
          'bb_mm':points['bb'],'rear_axle_datum_mm':points['rear_axle'],
          'seat_fit':result['seating']['datums'],'members':extras,'modeled_bodies':bodies,'limitations':limits,
          'connectivity':connectivity}
    if rear: beam['rear_support']=rear
    geometry={'coordinates':frame['coordinates'],'points':{'bb':points['bb'],'head_bottom':head_start,'head_top':head_end},
              'tubes':{},'extra_tubes':extras,'warnings':limits}
    if rear: geometry['rear_triangle']={'dropouts':rear['dropouts'],'stays':{}}
    meta={**{key:response[key] for key in ('contract_version','engine','generator_versions','host_adapter')},'binary_sha256':digest}
    return {'schema_version':1,'spec':spec.model_dump(),'geometry':geometry,'engine_metadata':meta,'commands':commands,'limitations':limits,'beam':beam}


async def build_beam(payload, *, root=None):
    study=payload if isinstance(payload,BeamStudyDocument) else BeamStudyDocument.model_validate(payload)
    plan=compile_beam(study)
    interfaces={'schema_version':1,'kind':'beam-study-datums','scope':'Abstract reference datums only; no physical attachment or fit is asserted.',
                'bb_mm':plan['beam']['bb_mm'],'head_bottom_mm':plan['beam']['head_bottom_mm'],'head_top_mm':plan['beam']['head_top_mm'],
                'rear_axle_datum_mm':plan['beam']['rear_axle_datum_mm'],'seat_fit':plan['beam']['seat_fit']}
    if plan['beam'].get('rear_support'):
        interfaces['scope']='Declared study plates and axle; nominal endpoint checks do not certify physical attachment or fit.'
        interfaces['rear_support']=plan['beam']['rear_support']
    return await build_plan(study.reference_assembly.frame.geometry,plan,study,root=root,interfaces_override=interfaces)
