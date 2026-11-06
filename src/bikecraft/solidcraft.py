"""Deterministic CAD compiler. Each build runs its own headless SolidCraft MCP."""
import asyncio
import json
import math
import os
import shutil
import tempfile
from pathlib import Path
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from .models import FrameSpec
from .specifications import SpecDocument, from_geometry
from .interfaces import frame_interfaces
from .geometry import solve, sub, unit, cross, norm
from .assembly import effective_frame, resolve_assembly


def command(command_id, **params):
    return {'command': command_id, 'params': params}


def round_tube(name, start, end, od, profile):
    """Revolve actual annular wall profile, not a solid outer envelope."""
    axis = unit(sub(end, start))
    radial = unit(cross(axis, [0, 1, 0] if abs(axis[1]) < .9 else [0, 0, 1]))
    radius = od / 2
    length = norm(sub(end, start))
    poly = [[0, radius], [length, radius]] + [[x, radius-t] for x,t in reversed(profile)]
    return revolve_profile(name, start, axis, radial, poly)


def revolve_profile(name, origin, axis, radial, poly):
    return [command('sketch.create', plane={'origin': origin, 'x_dir': axis, 'y_dir': radial}, name=name+'_wall_profile'),
            command('sketch.line', points=poly, closed=True, infer=False),
            command('sketch.constraint.fix', entities=['l'+str(i+1) for i in range(len(poly))], fixed=True),
            command('sketch.finish'),
            command('solid.revolve', sketch=name+'_wall_profile', axis='x', angle='360 deg', operation='new', body_name=name, name=name+'_revolve')]


def bent_tube(name, curve, od, wall):
    start, corner, end = curve['points']
    radius = curve['radius']
    if radius is None:
        return round_tube(name, start, end, od, [(0, wall), (norm(sub(end, start)), wall)])
    x_axis = unit(sub(corner, start))
    y_axis = unit(cross(unit(cross(x_axis, sub(end, corner))), x_axis))
    local = [[sum(a*b for a,b in zip(sub(point, start), axis)) for axis in (x_axis, y_axis)]
             for point in curve['points']]
    path = name + '_path'
    return [
        command('sketch.create', plane={'origin':start,'x_dir':x_axis,'y_dir':y_axis}, name=path),
        command('sketch.line', points=local, ids=['leg1','leg2'], infer=False),
        command('sketch.fillet', a='leg1', b='leg2', radius=f'{radius} mm'),
        command('sketch.constraint.fix', entities=['leg1','a1','leg2'], fixed=True),
        command('sketch.finish'),
        command('solid.pipe', path_sketch=path, path=['leg1','a1','leg2'], diameter=od, wall=wall,
                operation='new', body_name=name, name=name+'_sweep'),
    ]


def compile_frame(spec: FrameSpec):
    geometry = solve(spec)
    p=geometry['points']
    cmds=[]
    # Master centreline sketch stays as a readable reference in the native document.
    cmds.append(command('sketch.create',plane={'origin':[0,0,0],'x_dir':[1,0,0],'y_dir':[0,0,1]},name='Frame_centerlines_reference'))
    paths=[('head',[p['head_bottom'],p['head_top']]),('top',[p['seat_top'],p['top_head_joint']]),
           ('down',[p['bb'],p['down_head_joint']]),('seat',geometry['seat_path']),
           ('chainstay',[p['bb'],p['rear_axle']]),('seatstay',[p['seat_top'],p['rear_axle']])]
    for name,points in paths:
        ids=[name+str(i) for i in range(len(points)-1)]
        cmds.append(command('sketch.line',points=[[v[0],v[2]] for v in points],ids=ids,construction=True,infer=False,connect=False))
        cmds.append(command('sketch.constraint.fix',entities=ids,fixed=True))
    cmds.append(command('sketch.finish'))
    for name,tube in geometry['tubes'].items():
        cmds += round_tube(name, tube['start'],tube['end'],tube['stock']['od'],tube['profile'])
    cmds += round_tube('Head_tube_PROXY',p['head_bottom'],p['head_top'],spec.head_od,[(0,(spec.head_od-spec.head_id)/2),(spec.head_length,(spec.head_od-spec.head_id)/2)])
    # The shell bore represents an envelope. Threading is a separate operation.
    bb_wall = (spec.bb_od - spec.bb_bore)/2 if spec.bb_bore is not None else 2
    cmds += round_tube('BB_shell_PROXY',[0,-spec.bb_width/2,0],[0,spec.bb_width/2,0],spec.bb_od,[(0,bb_wall),(spec.bb_width,bb_wall)])
    seat_radius = geometry['seat_curve']['radius'] or 80
    cmds += [command('parameters.add',name='Seat_bend_radius',expression=f'{seat_radius} mm',comment='Study radius; measure the original frame'),
             command('parameters.add',name='Seat_OD',expression=f'{spec.seat_od} mm'),
             command('parameters.add',name='Seat_wall',expression=f'{spec.seat_wall} mm'),
             command('sketch.create',plane={'origin':[0,0,0],'x_dir':[1,0,0],'y_dir':[0,0,1]},name='Seat_path_PROXY'),
             command('sketch.line',points=[[v[0],v[2]] for v in geometry['seat_path']],ids=['lower','upper'],infer=False)]
    # A zero offset produces a straight centreline and needs no arc.
    path=['lower','upper']
    if geometry['seat_curve']['radius'] is not None:
        cmds.append(command('sketch.fillet',a='lower',b='upper',radius='Seat_bend_radius'))
        path=['lower','a1','upper']
    cmds += [command('sketch.constraint.fix',entities=path,fixed=True),command('sketch.finish'),
             command('solid.pipe',path_sketch='Seat_path_PROXY',path=path,diameter='Seat_OD',wall='Seat_wall',operation='new',body_name='Bent_seat_tube_PROXY',name='Seat_tube_sweep')]
    for side,y in [('Left',spec.rear_old/2),('Drive',-spec.rear_old/2)]:
        stay = geometry['chainstay_paths'][side]
        start, *middle, end = stay['points']
        if spec.chainstay_layout == 'tubular':
            cmds += bent_tube(side+'_chainstay_PROXY', stay, 19, .9)
        elif side == 'Drive':
            # Deliberately separate and labelled: this is NOT the catalogued BFS yoke.
            yoke_end=middle[0]
            delta=sub(yoke_end,start)
            cmds.append(command('solid.cylinder',diameter=18,height=norm(delta),base=start,axis=unit(delta),operation='new',body_name='Drive_yoke_ENVELOPE_ONLY',name='Yoke_clearance_proxy'))
            start=yoke_end
        if spec.chainstay_layout == 'legacy_yoke':
            length=norm(sub(end,start))
            cmds+=round_tube(side+'_chainstay_PROXY',start,end,19,[(0,.9),(length,.9)])
        upper=[p['seat_top'][0]+5,(spec.seat_od/2)*(1 if y>0 else -1),p['seat_top'][2]-20]
        length=norm(sub(end,upper))
        cmds+=round_tube(side+'_seatstay_PROXY',upper,end,16,[(0,.8),(length,.8)])
    bodies=[c['params']['body_name'] for c in cmds if c['command'].startswith('solid.') and 'body_name' in c['params']]
    cmds += [command('browser.visibility',folder='sketches',visible=False),
             command('material.assign',bodies=bodies,material='Steel'),
             command('appearance.assign',bodies=bodies,color='#b9c98e'),
             command('appearance.assign',bodies=['top_tube','down_tube'],color='#8cb65a')]
    return {'schema_version':1,'spec':spec.model_dump(),'geometry':geometry,'commands':cmds,
            'limitations':['Unmitered intersecting tubes; no welds, threads, structural qualification or manufacturing drawings.',
                           'Only top and down tubes use catalogued butting. Remaining frame bodies are explicitly named proxies.',
                           'Frame geometry is parametric in BikeCraft JSON: regenerate after changing reach/stack. Native fixed profiles are not a fully associative CAD frame.',
                           ('Tubular rear triangle uses circular swept study sections; dropout solids, accessories and clearance checks remain to be designed.'
                            if spec.chainstay_layout == 'tubular' else
                            'Yoke is a cylindrical envelope only; catalog yokes/dropouts are not automatically fitted.'),
                           'Cockpit, wheels, fork and existing cage assembly are not generated by this first compiler.']}


def decode_result(result):
    texts=[c.text for c in result.content if getattr(c,'type',None)=='text']
    if result.isError:
        raise RuntimeError('\n'.join(texts))
    if result.structuredContent is not None:
        return result.structuredContent
    text='\n'.join(texts)
    try: return json.loads(text)
    except json.JSONDecodeError: return {'message':text}


def output_root():
    return Path(os.environ.get('BIKECRAFT_OUTPUT_DIR','build/bikecraft')).expanduser().resolve()


async def build_frame(spec: FrameSpec, *, root: Path | None = None, document: SpecDocument | None = None):
    document=document or from_geometry(spec,origin_format='legacy_v0.1')
    if document.geometry != spec: raise ValueError('Document geometry does not match the requested build')
    return await build_plan(spec, compile_frame(spec), document, root=root)


def compile_assembly(document):
    spec = effective_frame(document)
    plan = compile_frame(spec)
    assembly = resolve_assembly(document, geometry=plan['geometry'])
    plan['assembly'] = assembly
    plan['limitations'][-1:] = [
        'Wheels use simplified, axisymmetric tire, rim and hub solids. Spokes, bearings and drive/brake interfaces are omitted.',
        ('Front hub OLD matches the fork; axle and brake interfaces remain unverified.'
         if assembly.get('front_end') else 'Front hub fit is not evaluated. Wheels are placed on axle references in frame coordinates.'),
        ('Fork, headset, stem and handlebar use simplified solid cylindrical envelopes; no bores, fasteners, joints or compatibility certification.'
         if assembly.get('front_end') else 'Cockpit, fork and existing cage assembly are not generated by this compiler.'),
    ]
    for wheel in assembly['wheels'].values():
        for role, profile in wheel['profiles'].items():
            name = f"{wheel['id'].replace('.', '_')}_{role}"
            plan['commands'] += revolve_profile(name, wheel['center_mm'], wheel['axis'], [1, 0, 0], profile)
            color = '#343a36' if role == 'tire' else '#82948b'
            plan['commands'].append(command('appearance.assign', bodies=[name], color=color))
    if assembly.get('front_end'):
        for primitive in assembly['front_end']['primitives']:
            if primitive['kind'] != 'cylinder': raise ValueError('Unsupported front-end primitive')
            start, end = primitive['start_mm'], primitive['end_mm']
            delta = sub(end, start)
            name = 'front_end_' + primitive['id']
            plan['commands'].append(command('solid.cylinder', diameter=primitive['diameter_mm'],
                height=norm(delta), base=start, axis=unit(delta), operation='new', body_name=name, name=name))
            plan['commands'].append(command('appearance.assign', bodies=[name], color='#718b7b'))
    plan['commands'].append(command('browser.visibility', folder='sketches', visible=False))
    return plan


async def build_assembly(document, *, root=None):
    plan = compile_assembly(document)
    return await build_plan(effective_frame(document), plan, document, root=root)


def validate_wheel_bounds(assembly, measurements):
    by_name = {body['name']: body for body in measurements['bodies']}
    checks = []
    for wheel in assembly['wheels'].values():
        x, y, z = wheel['center_mm']
        for role, profile in wheel['profiles'].items():
            name = f"{wheel['id'].replace('.', '_')}_{role}"
            radius = max(radial for _, radial in profile)
            positions = [axial for axial, _ in profile]
            expected = {'min': [x-radius, y+min(positions), z-radius], 'max': [x+radius, y+max(positions), z+radius]}
            actual = by_name[name]['bbox']
            error = max(abs(value-target) for edge in ('min', 'max')
                        for value, target in zip(actual[edge], expected[edge]))
            if not math.isfinite(error) or error > .1:
                raise RuntimeError(f'{name}: wheel dimensions differ by {error:g} mm')
            checks.append({'body': name, 'expected_bbox_mm': expected, 'max_error_mm': error, 'passed': True})
    return checks


def validate_front_end_bounds(assembly, measurements):
    by_name = {body['name']: body for body in measurements['bodies']}
    checks = []
    for primitive in (assembly.get('front_end') or {}).get('primitives', []):
        start, end = primitive['start_mm'], primitive['end_mm']
        axis = unit(sub(end, start))
        radius = primitive['diameter_mm'] / 2
        extents = [radius * math.sqrt(max(0, 1 - component**2)) for component in axis]
        expected = {'min': [min(a, b) - r for a, b, r in zip(start, end, extents)],
                    'max': [max(a, b) + r for a, b, r in zip(start, end, extents)]}
        name = 'front_end_' + primitive['id']
        actual = by_name[name]['bbox']
        error = max(abs(value-target) for edge in ('min', 'max')
                    for value, target in zip(actual[edge], expected[edge]))
        if not math.isfinite(error) or error > .1:
            raise RuntimeError(f'{name}: front-end dimensions differ by {error:g} mm')
        checks.append({'body': name, 'expected_bbox_mm': expected, 'max_error_mm': error, 'passed': True})
    return checks


async def build_plan(spec, plan, document, *, root=None):
    root=(root or output_root()).resolve()
    root.mkdir(parents=True,exist_ok=True)
    folder=Path(tempfile.mkdtemp(prefix='frame-',dir=root))
    def write(name,value):
        (folder/name).write_text(json.dumps(value,indent=2,allow_nan=False)+'\n')
    write('plan.json',plan)
    write('spec.json',spec.model_dump())
    write('document.json',document.model_dump())
    write('interfaces.json',frame_interfaces(spec))
    executable=os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        write('status.json',{'status':'failed','reason':'solidcraft-cli not found'})
        raise RuntimeError(f'solidcraft-cli not found; plan preserved in {folder}')
    try:
        async with asyncio.timeout(300):
            async with stdio_client(StdioServerParameters(command=executable,args=['mcp','--headless','--allow-path',str(folder)])) as (r,w):
                async with ClientSession(r,w) as session:
                    await session.initialize()
                    async def call(name,args):
                        return decode_result(await session.call_tool(name,args))
                    await call('new_design',{'name':spec.name})
                    result=await call('batch',{'commands':plan['commands'],'verbose':False,'rollback':True})
                    write('build-log.json',result)
                    design=await call('inspect_design',{'sketches':False,'measure':True})
                    write('inspection.json',design)
                    errors=[f for f in design.get('timeline',[]) if f.get('error')]
                    if errors: raise RuntimeError(f'Failed CAD features: {errors}')
                    measurements=await call('measure',{})
                    write('measurements.json',measurements)
                    if not measurements.get('bodies') or not all(b.get('closed') for b in measurements['bodies']):
                        raise RuntimeError('One or more frame bodies are not closed')
                    checks=[]
                    for name,tube in plan['geometry']['tubes'].items():
                        measured=await call('measure',{'body':name})
                        write(name+'-measure.json',measured)
                        actual=measured['total']['volume_mm3']
                        expected=tube['volume_mm3']
                        relative_error=abs(actual-expected)/expected
                        closed=all(b.get('closed') is True for b in measured['bodies'])
                        if not math.isfinite(actual) or relative_error > .001 or not closed:
                            raise RuntimeError(f'{name}: CAD volume/closure validation failed ({relative_error=})')
                        checks.append({'body':name,'expected_volume_mm3':expected,'cad_volume_mm3':actual,
                                       'relative_error':relative_error,'tolerance':.001,'closed':closed,'passed':True})
                    wheel_checks = validate_wheel_bounds(plan['assembly'], measurements) if 'assembly' in plan else []
                    front_end_checks = validate_front_end_bounds(plan['assembly'], measurements) if 'assembly' in plan else []
                    await call('save',{'path':str(folder/'frame.solidcraft')})
                    await call('export',{'path':str(folder/'frame.step')})
                    validation = {'tube_checks':checks,'limitations':plan['limitations']}
                    if wheel_checks:
                        validation['wheel_checks'] = wheel_checks
                    if front_end_checks:
                        validation['front_end_checks'] = front_end_checks
                    write('validation.json',validation)
        for name in ['frame.solidcraft','frame.step']:
            if not (folder/name).is_file() or not (folder/name).stat().st_size:
                raise RuntimeError(f'Missing/empty artifact {name}')
        report={'status':'complete','directory':str(folder),'native':str(folder/'frame.solidcraft'),'step':str(folder/'frame.step'),
                'body_count':len(design.get('bodies',[])),'limitations':plan['limitations'],'warnings':plan['geometry']['warnings']}
        write('status.json',report)
        return report
    except BaseException as exc:
        write('status.json',{'status':'failed','error':str(exc),'directory':str(folder)})
        raise
