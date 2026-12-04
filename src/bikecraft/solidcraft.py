"""Deterministic CAD compiler. Each build runs its own headless SolidCraft MCP."""
import asyncio
import csv
import io
import json
import hashlib
import math
import os
import shutil
import subprocess
import tempfile
from collections import Counter
from pathlib import Path
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
from .diagnostics import PublicInputError
from .models import FrameSpec
from .specifications import SpecDocument, from_geometry
from .geometry import add, scale, sub, unit, cross, norm, radial_axis
from . import native_runtime
from . import cad_updates, tubing_cad, rear_triangle_cad, cables_cad, miters_cad
from .drivetrain_catalog import export_evidence


class BuildValidationError(RuntimeError):
    """CAD output failed an independent geometric or artifact check."""


class StepBodyMismatch(BuildValidationError):
    """A well-formed reopened body did not match its native geometry."""


MASS_CSV_COLUMNS = ('row_type','id','label','category','variant','quantity','status',
                    'unit_mass_g','known_mass_g','mass_min_g','mass_max_g',
                    'center_x_mm','center_y_mm','center_z_mm','record_json')


def _safe_csv_cell(value):
    """Preserve values while preventing spreadsheet formula execution in text."""
    if value is None: return ''
    if isinstance(value, (dict,list)):
        value=json.dumps(value,ensure_ascii=False,sort_keys=True,separators=(',',':'),allow_nan=False)
    if isinstance(value,str):
        stripped=value.lstrip()
        leading=value[:len(value)-len(stripped)]
        if any(character in '\t\r\n' for character in leading) or stripped.startswith(('=','+','-','@','−')):
            return "'"+value
    return value


def mass_bom_csv(properties, catalog_evidence=()):
    """Export the returned inventory and loads, retaining records and unknowns."""
    stream=io.StringIO(newline=''); writer=csv.writer(stream,quoting=csv.QUOTE_ALL,lineterminator='\n')
    cable_columns = ('preset_id', 'preset_revision', 'nominal_length_mm', 'route_status', 'routing') if any(
        'preset_id' in row for row in properties['inventory']) else ()
    catalog_columns = ('catalog_field', 'catalog_value', 'catalog_notice', 'catalog_citations_json') if catalog_evidence else ()
    writer.writerow((*MASS_CSV_COLUMNS, *cable_columns, *catalog_columns))
    for key,row_type in (('inventory','inventory'),('orphan_components','orphan'),('loads','load')):
        for row in properties[key]:
            interval=row.get('mass_interval_g') or [None,None]
            center=row.get('center_mm') or [None,None,None]
            record=row.get('record')
            cells=[row_type,*(row.get(k) for k in ('id','label','category','variant','quantity','status',
                    'unit_mass_g','known_mass_g')), *interval, *center,record]
            cells.extend(row.get(k) for k in cable_columns)
            cells.extend(None for _ in catalog_columns)
            writer.writerow([_safe_csv_cell(cell) for cell in cells])
    for evidence in catalog_evidence:
        summary = {'row_type':'catalog', 'id':evidence['component_id'], 'label':evidence['component_name'],
                   'status':'reference_only' if evidence['note_only'] else 'active',
                   'catalog_field':evidence['field'], 'catalog_value':evidence['citations'][0]['printed'],
                   'catalog_notice':evidence['label'], 'catalog_citations_json':evidence['citations']}
        writer.writerow([_safe_csv_cell(summary.get(column)) for column in (*MASS_CSV_COLUMNS, *cable_columns, *catalog_columns)])
    return stream.getvalue()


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


def revolve_profile(name, origin, axis, radial, poly, *, angle="360 deg"):
    return [command('sketch.create', plane={'origin': origin, 'x_dir': axis, 'y_dir': radial}, name=name+'_wall_profile'),
            command('sketch.line', points=poly, closed=True, infer=False),
            command('sketch.constraint.fix', entities=['l'+str(i+1) for i in range(len(poly))], fixed=True),
            command('sketch.finish'),
            command('solid.revolve', sketch=name+'_wall_profile', axis='x', angle=angle, operation='new', body_name=name, name=name+'_revolve')]


def stepped_bore_profile(primitive):
    axial = 0.
    poly = []
    for length, radius in primitive['steps_mm']:
        poly.extend([[axial,radius],[axial+length,radius]])
        axial += length
    depth = primitive['bore_length_mm']
    if depth < axial:
        poly.extend([[axial,0.],[depth,0.]])
    radius = primitive['bore_radius_mm']
    return poly + [[depth,radius],[0.,radius]]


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
    profile = name + '_wall_profile'
    radius_outer = od / 2
    return [
        command('sketch.create', plane={'origin':start,'x_dir':x_axis,'y_dir':y_axis}, name=path),
        command('sketch.line', points=local, ids=['leg1','leg2'], infer=False),
        command('sketch.fillet', a='leg1', b='leg2', radius=f'{radius} mm'),
        command('sketch.constraint.fix', entities=['leg1','a1','leg2'], fixed=True),
        command('sketch.finish'),
        # Set the circular seam in the bend plane. SolidCraft 0.44.1 can
        # reject its own STEP torus when solid.pipe chooses the seam.
        command('sketch.create', plane={'origin':start, 'x_dir':y_axis, 'y_dir':cross(x_axis, y_axis)}, name=profile),
        command('sketch.circle.center', center=[0,0], radius=radius_outer, connect=False),
        command('sketch.circle.center', center=[0,0], radius=radius_outer-wall, connect=False),
        command('sketch.constraint.fix', entities=['c1','c2'], fixed=True),
        command('sketch.finish'),
        command('solid.sweep', sketch=profile, profiles=[{'point':[radius_outer-wall/2,0]}],
                path_sketch=path, path=['leg1','a1','leg2'],
                operation='new', body_name=name, name=name+'_sweep'),
    ]


def backend_identity():
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable:
        return {'version':None, 'sha256':None}
    path = Path(executable).expanduser().resolve()
    try:
        version = subprocess.check_output([str(path), '--version'], text=True, stderr=subprocess.DEVNULL, timeout=5).strip()
        return {'version':version, 'sha256':_sha256(path)}
    except (OSError, subprocess.SubprocessError):
        return {'version':None, 'sha256':None}


def _binary_identity():
    try:
        return _sha256(native_runtime.binary_path())
    except OSError as exc:
        raise native_runtime.NativeCoreUnavailable('Il binario del motore nativo non è leggibile.') from exc


def _native_resolve(operation, document, **options):
    before = _binary_identity()
    response = native_runtime.execute({'contract_version': 1, 'operation': operation,
                                       'payload': {'document': document, **options}})
    if not response['ok']:
        raise native_runtime.NativeCoreError(response)
    if _binary_identity() != before:
        raise native_runtime.NativeCoreUnavailable('Il binario del motore è cambiato durante il calcolo.')
    return response, before


def compile_frame(spec: FrameSpec, *, document: SpecDocument | None = None, miter_joints=None):
    if spec.topology and spec.topology.omit_seat_tube:
        raise PublicInputError('Seat-tube-less topology is supported only by frame.connectivity and project.connectivity')
    document = document or from_geometry(spec, origin_format='legacy_v0.1')
    if document.geometry != spec:
        raise PublicInputError('Document geometry does not match the requested build')
    if document.geometry != spec: raise PublicInputError('Document geometry does not match the requested build')
    if document.special_frame is not None:
        raise PublicInputError('Use the applied special frame family study CAD exporter')
    raw = document.model_dump(mode='json')
    response, binary_sha256 = _native_resolve('frame.solve', raw, space='ground')
    plan = _compile_frame(spec, response['result'], response, binary_sha256, look=raw.get('appearance'))
    miters_cad.apply_to_plan(plan, raw, miters_cad.selection(miter_joints), command)
    return plan


def extra_tube_name(tube):
    return 'extra_tube_' + tube['id'].replace('-', '_')


def frame_color_commands(bodies, geometry, look):
    if not look:
        return []
    commands = []
    if look.get('base'):
        commands.append(command('appearance.assign',bodies=bodies,color=look['base']))
    groups = {
        role:[tubing_cad.body_name(role) if role in geometry.get('tubing',{}) else standard]
        for role,standard in [('top_tube','top_tube'),('down_tube','down_tube'),('seat_tube','Bent_seat_tube_PROXY')]
    }
    groups.update(head_tube=['Head_tube_PROXY'],bb_shell=['BB_shell_PROXY'],
                  seat_stays=['Left_seatstay_PROXY','Drive_seatstay_PROXY','rear_seat_left','rear_seat_drive'],
                  chain_stays=['Left_chainstay_PROXY','Drive_chainstay_PROXY','rear_chain_left','rear_chain_drive'])
    for role,color in look.get('colors',{}).items():
        selected = [body for body in groups.get(role,[]) if body in bodies]
        if selected:
            commands.append(command('appearance.assign',bodies=selected,color=color))
    return commands


def _compile_frame(spec, geometry, response, binary_sha256, *, include_bb=True, look=None, include_rear=True):
    spec.require_cad()
    p=geometry['points']
    proxies = geometry['study_proxies']
    custom_tubes = geometry.get('tubing') or {}
    cmds=[]
    # Master centreline sketch stays as a readable reference in the native document.
    cmds.append(command('sketch.create',plane={'origin':[0,0,0],'x_dir':[1,0,0],'y_dir':[0,0,1]},name='Frame_centerlines_reference'))
    paths=[('head',[p['head_bottom'],p['head_top']]), ('seat',geometry['seat_path'])]
    if 'down_tube' in geometry['tubes']:
        paths.insert(1, ('down',[p['bb'],p['down_head_joint']]))
    if include_rear:
        paths.extend([('chainstay',[p['bb'],p['rear_axle']]),('seatstay',[proxies['seatstays']['Drive'][key] for key in ('start','end')])])
    if 'top_tube' in geometry['tubes']:
        paths.insert(1, ('top', [geometry['tubes']['top_tube']['start'], p['top_head_joint']]))
    paths.extend((extra_tube_name(tube), [tube['start'], tube['end']]) for tube in geometry.get('extra_tubes', []))
    for name,points in paths:
        custom = custom_tubes.get({'top': 'top_tube', 'down': 'down_tube', 'seat': 'seat_tube'}.get(name))
        if custom:
            points = custom['path']['points']
        # Transverse members collapse to a point in the side reference sketch.
        # Omit only those zero-length projections; their 3D solids are built below.
        projected = [[v[0], v[2]] for v in points]
        projected = [p for i, p in enumerate(projected) if i == 0 or p != projected[i-1]]
        if len(projected) < 2:
            continue
        ids=[name+str(i) for i in range(len(projected)-1)]
        cmds.append(command('sketch.line',points=projected,ids=ids,construction=True,infer=False,connect=False))
        cmds.append(command('sketch.constraint.fix',entities=ids,fixed=True))
    cmds.append(command('sketch.finish'))
    for name,tube in geometry['tubes'].items():
        if name in custom_tubes: continue
        cmds += round_tube(name, tube['start'],tube['end'],tube['stock']['od'],tube['profile'])
    for tube in geometry.get('extra_tubes', []):
        wall = tube['wall_mm']
        cmds += round_tube(extra_tube_name(tube), tube['start'], tube['end'], tube['diameter_mm'],
                           [(0, wall), (tube['length_mm'], wall)])
    head_start, head_end = p['head_bottom'], p['head_top']
    head_axis = unit(sub(head_end, head_start))
    lower, upper = spec.head_diameters
    cmds += revolve_profile('Head_tube_PROXY', head_start, head_axis, radial_axis(head_axis), [
        [0, lower/2], [spec.head_length, upper/2],
        [spec.head_length, spec.head_id/2], [0, spec.head_id/2],
    ])
    # The shell bore represents an envelope. Threading is a separate operation.
    bb_wall = (spec.bb_od - spec.bb_bore)/2 if spec.bb_bore is not None else proxies['bb_default_wall']
    if include_bb:
        cmds += round_tube('BB_shell_PROXY',[0,-spec.bb_width/2,0],[0,spec.bb_width/2,0],spec.bb_od,[(0,bb_wall),(spec.bb_width,bb_wall)])
    seat_radius = geometry['seat_curve'].get('radius') or proxies['seat_straight_radius_parameter']
    # Keep the legacy parameter names present even while a custom seat tube
    # owns the geometry, so restoring the standard tube is a valid CAD revision.
    cmds += [command('parameters.add',name='Seat_bend_radius',expression=f'{seat_radius} mm',comment='Study radius; measure the original frame'),
             command('parameters.add',name='Seat_OD',expression=f'{spec.seat_od} mm'),
             command('parameters.add',name='Seat_wall',expression=f'{spec.seat_wall} mm')]
    if 'seat_tube' not in custom_tubes:
        cmds += [
                 command('sketch.create',plane={'origin':[0,0,0],'x_dir':[1,0,0],'y_dir':[0,0,1]},name='Seat_path_PROXY'),
                 command('sketch.line',points=[[v[0],v[2]] for v in geometry['seat_path']],ids=['lower','upper'],infer=False)]
        # A zero offset produces a straight centreline and needs no arc.
        path=['lower','upper']
        if geometry['seat_curve']['radius'] is not None:
            cmds.append(command('sketch.fillet',a='lower',b='upper',radius='Seat_bend_radius'))
            path=['lower','a1','upper']
        cmds += [command('sketch.constraint.fix',entities=path,fixed=True),command('sketch.finish'),
                 command('solid.pipe',path_sketch='Seat_path_PROXY',path=path,diameter='Seat_OD',wall='Seat_wall',operation='new',body_name='Bent_seat_tube_PROXY',name='Seat_tube_sweep')]
    for role, tube in custom_tubes.items():
        taper = tubing_cad.round_taper_profile(tube)
        if taper is None:
            cmds += tubing_cad.loft_commands(role, tube)
        else:
            start, end = tube['path']['points']
            axis = unit(sub(end, start))
            cmds += revolve_profile(tubing_cad.body_name(role), start, axis, radial_axis(axis), taper)
    for name in ('seat_sleeve', 'seat_sleeve_lower'):
        if name not in geometry:
            continue
        sleeve = geometry[name]
        profile = sleeve['bore_profile_mm']
        poly = [[s, r + sleeve['wall_mm']] for s, r in profile] + list(reversed(profile))
        cmds += revolve_profile(name, sleeve['start_mm'], sleeve['axis'],
                                radial_axis(sleeve['axis']), poly)
    if include_rear:
        if geometry.get('rear_triangle'):
            cmds += rear_triangle_cad.compile_rear(geometry['rear_triangle'])
        else:
            for side,y in [('Left',spec.rear_old/2),('Drive',-spec.rear_old/2)]:
                stay = geometry['chainstay_paths'][side]
                start, *middle, end = stay['points']
                if spec.chainstay_layout == 'tubular':
                    cmds += bent_tube(side+'_chainstay_PROXY', stay, proxies['chainstay']['od'], proxies['chainstay']['wall'])
                elif side == 'Drive':
                    # Deliberately separate and labelled: this is NOT the catalogued BFS yoke.
                    yoke_end=middle[0]
                    delta=sub(yoke_end,start)
                    cmds.append(command('solid.cylinder',diameter=proxies['legacy_yoke']['diameter'],height=norm(delta),base=start,axis=unit(delta),operation='new',body_name='Drive_yoke_ENVELOPE_ONLY',name='Yoke_clearance_proxy'))
                    start=yoke_end
                if spec.chainstay_layout == 'legacy_yoke':
                    length=norm(sub(end,start))
                    cmds+=round_tube(side+'_chainstay_PROXY',start,end,proxies['chainstay']['od'],[(0,proxies['chainstay']['wall']),(length,proxies['chainstay']['wall'])])
                seatstay = proxies['seatstays'][side]
                upper, end = seatstay['start'], seatstay['end']
                length=norm(sub(end,upper))
                cmds+=round_tube(side+'_seatstay_PROXY',upper,end,seatstay['od'],[(0,seatstay['wall']),(length,seatstay['wall'])])
    bodies=[c['params']['body_name'] for c in cmds if c['command'].startswith('solid.') and 'body_name' in c['params']]
    cmds += [command('browser.visibility',folder='sketches',visible=False),
             command('material.assign',bodies=bodies,material='Steel'),
             command('appearance.assign',bodies=bodies,color='#b9c98e')]
    standard_tubes = [name for name in ('top_tube', 'down_tube') if name in geometry['tubes']]
    if standard_tubes:
        cmds.append(command('appearance.assign',bodies=standard_tubes,color='#8cb65a'))
    cmds += frame_color_commands(bodies, geometry, look)
    rear = geometry.get('rear_triangle') or {}
    flanges = [stay['dropout_flange'] for stay in rear.get('stays', {}).values() if stay.get('dropout_flange')]
    has_study_hoods = rear.get('dropouts', {}).get('hood_envelopes') or any('wall_mm' not in flange for flange in flanges)
    return {'schema_version':1,'spec':spec.model_dump(),'geometry':geometry,'engine_metadata': {**{key: response[key] for key in ('contract_version','engine','generator_versions','host_adapter')}, 'binary_sha256':binary_sha256},'commands':cmds,
            'limitations':['Unmitered intersecting tubes; no welds, threads, structural qualification or manufacturing drawings.',
                           'Legacy top/down tube assignments use catalogued stock. Custom sections use user-declared stock and piecewise lofts; unmodeled remaining parts are proxies.',
                           'Frame geometry is parametric in BikeCraft JSON; CAD revisions edit the native study model. Native fixed profiles are not a fully associative CAD frame.',
                           ('Explicit rear triangle uses exact circular line/arc pipes and generic slotted plates; seats are modeled only when declared. No UDH, brake interface or structural qualification.'
                            if geometry.get('rear_triangle') else
                            'Tubular rear triangle uses circular swept study sections; dropout solids, accessories and clearance checks remain to be designed.'
                            if spec.chainstay_layout == 'tubular' else
                            'Yoke is a cylindrical envelope only; catalog yokes/dropouts are not automatically fitted.'),
                           *(['Dropout hood cylinders without a declared radial wall are template surfaces only.']
                             if has_study_hoods else []),
                           *(['Declared dropout flanges are separate cylindrical sectors. Plate union, edge radii and flange clearance are outside this CAD study.']
                             if any('wall_mm' in flange for flange in flanges) else []),
                           *(['Each external seat sleeve is a separate hollow body. Slits, clamps, welds and the assembly fit are outside this study.']
                             if 'seat_sleeve' in geometry or 'seat_sleeve_lower' in geometry else []),
                           'Cockpit, wheels, fork and existing cage assembly are not generated by this first compiler.']}



def _tandem_rail_commands(name, start, end, diameter, wall):
    """Extrude the annulus directly for long, thin tandem rail spans.

    Revolving these spans produces a coarse volume estimate in SolidCraft's
    kernel. Circular extrusion keeps the same axes and section and passes the
    existing volume tolerance without relaxing validation.
    """
    axis = unit(sub(end, start))
    radial = unit(cross(axis, [0, 1, 0] if abs(axis[1]) < .9 else [0, 0, 1]))
    section = name + '_section'
    radius = diameter / 2
    return [
        command('sketch.create', name=section,
                plane={'origin': start, 'x_dir': radial, 'y_dir': cross(axis, radial)}),
        command('sketch.circle.center', center=[0, 0], radius=radius),
        command('sketch.circle.center', center=[0, 0], radius=radius-wall),
        command('sketch.constraint.fix', entities=['c1', 'c2'], fixed=True),
        command('sketch.finish'),
        command('solid.extrude', sketch=section, profiles=[{'point': [radius-wall/2, 0]}],
                distance=norm(sub(end, start)), direction='positive', operation='new',
                body_name=name, name=name+'_extrude'),
    ]


def compile_tandem(document, configuration=None):
    """Compile a nominal, planar tandem frame from the native tandem datums.

    The stoker tubes and BB are assumed circular sections; they are not a
    design for manufacture. Unsupported source frame shapes are rejected.
    """
    import copy
    from .assembly import load_project
    source = load_project(document)
    if not isinstance(source, SpecDocument):
        raise PublicInputError('Tandem CAD study requires a frame document, not an assembly')
    spec = source.geometry
    raw = source.model_dump(mode='json')
    if raw.get('special_frame'):
        raw=native_runtime.run('document.normalize',{'document':raw})['document']
    applied=raw.pop('special_frame',None)
    if applied and configuration is None:
        configuration=applied['configuration']

    tandem_response, digest = _native_resolve('project.tandem', raw, **({} if configuration is None else {'configuration': configuration}))
    tandem = tandem_response['result']
    if 'frame_connectivity' not in tandem:
        raise ValueError('Tandem CAD requires a native core with frame connectivity support')
    graph = tandem['frame_connectivity']
    if graph is None:
        raise PublicInputError('Tandem CAD study requires a spatially connected straight front without custom tubes, sleeves or rear triangle')
    frame_response, frame_digest = _native_resolve('frame.solve', raw)
    if digest != frame_digest:
        raise ValueError('Native engine changed between tandem and frame resolution')
    geometry = copy.deepcopy(frame_response['result'])
    # Mixte front rails and every generated continuation use the same axes as
    # the core's spatial report; never compile the obsolete single-bike rails.
    if 'resolved_extra_tubes' in tandem:
        geometry['extra_tubes'] = copy.deepcopy(tandem['resolved_extra_tubes'])
    plan = _compile_frame(spec, geometry, frame_response, digest, include_rear=False, look=raw.get('appearance'))
    paths = {member['id']:member['points'] for member in tandem['members']}
    anchors, graph_members = graph['anchors_mm'], graph['members']
    sections = {'boom': (38., 1.), 'stoker-seat': (28.6, .8),
                'stoker-top': (31.8, .9), 'seat-stay': (16., .8), 'chain-stay': (19., .9)}
    for role, (diameter, wall) in sections.items():
        name = 'tandem_' + role.replace('-', '_')
        start, end = (anchors[key] for key in graph_members[name][:2])
        if [start, end] != paths[role]:
            raise ValueError(f'Tandem {role} does not match its resolved frame datums')
        length = norm(sub(end, start))
        if length <= 0 or not math.isfinite(length):
            raise ValueError(f'Invalid tandem {role} length')
        profile = [(0,wall),(length,wall)]
        plan['commands'] += round_tube(name,start,end,diameter,profile)
        geometry['tubes'][name] = {'start':start,'end':end,'stock':{'od':diameter},
            'profile':profile,'volume_mm3':math.pi * (diameter*wall-wall*wall) * length}
    for tube in tandem.get('generated_tubes', []):
        name, role = tube['body_name'], tube['id']
        start, end = tube['start'], tube['end']
        if [start, end] != paths[role] or [anchors[key] for key in graph_members[name][:2]] != [start, end]:
            raise ValueError(f'Tandem {role} does not match its resolved frame datums')
        diameter, wall = tube['diameter_mm'], tube['wall_mm']
        length = norm(sub(end, start))
        if length < 1 or not math.isfinite(length):
            raise ValueError(f'Invalid tandem {role} length')
        profile = [(0, wall), (length, wall)]
        plan['commands'] += _tandem_rail_commands(name, start, end, diameter, wall)
        geometry['tubes'][name] = {'start':start, 'end':end, 'stock':{'od':diameter},
            'profile':profile, 'volume_mm3':math.pi * wall * (diameter-wall) * length}
    bb = anchors[graph_members['tandem_stoker_bb'][0]]
    start = [bb[0],bb[1]-spec.bb_width/2,bb[2]]
    end = [bb[0],bb[1]+spec.bb_width/2,bb[2]]
    wall = (spec.bb_od-spec.bb_bore)/2 if spec.bb_bore is not None else geometry['study_proxies']['bb_default_wall']
    name = 'tandem_stoker_bb'
    plan['commands'] += round_tube(name,start,end,spec.bb_od,[(0,wall),(spec.bb_width,wall)])
    geometry['tubes'][name] = {'start':start,'end':end,'stock':{'od':spec.bb_od},
        'profile':[(0,wall),(spec.bb_width,wall)],
        'volume_mm3':math.pi*(spec.bb_od*wall-wall*wall)*spec.bb_width}
    plan['tandem'] = tandem
    plan['tandem_frame_connectivity'] = graph
    plan['limitations'] = [
        'Nominal tandem study: stoker tubes and second BB dimensions are assumed circular sections; both stays are single centre-plane members.',
        'Separate unmitered intersecting bodies; no welds, joints, dropouts, fork, wheels, chain or construction/structural qualification.',
        'Native CAD is a fixed study; edit BikeCraft inputs and rebuild to change the geometry.'
    ]
    return plan


async def build_tandem(document, configuration=None, *, root=None):
    from .assembly import load_project
    source = load_project(document)
    plan = compile_tandem(source.model_dump(mode='json'), configuration)
    return await build_plan(source.geometry, plan, source, root=root)


def compile_bakfiets(document, configuration=None, handlebar_deg=0, bucket_wall_mm=None):
    """Build a nominal two-axis long-john from the resolved linkage pose.

    Cargo tubes, arms and fork are assumed circular hollow envelopes. This is
    not a joint, fork or load-bearing construction design.
    """
    import copy
    from .assembly import load_project
    source = load_project(document)
    if not isinstance(source, SpecDocument):
        raise PublicInputError('Cargo CAD study requires a frame document, not an assembly')
    raw = source.model_dump(mode='json')
    if raw.get('special_frame'):
        raw=native_runtime.run('document.normalize',{'document':raw})['document']
    applied=raw.pop('special_frame',None)
    if applied and configuration is None:
        configuration=applied['configuration']

    options = {'handlebar_deg':handlebar_deg}
    if configuration is not None:
        options['configuration'] = configuration
    response, digest = _native_resolve('project.bakfiets', raw, **options)
    study = response['result']
    if study['state'] != 'solved' or study['pose'] is None:
        raise PublicInputError('Cargo steering pose is unreachable or singular')
    graph = study.get('frame_connectivity')
    if graph is None:
        raise ValueError('Cargo CAD requires a native core with frame connectivity support')
    frame_response, frame_digest = _native_resolve('frame.solve', raw)
    if digest != frame_digest:
        raise ValueError('Native engine changed between cargo and frame resolution')
    spec = source.geometry
    geometry = copy.deepcopy(frame_response['result'])
    plan = _compile_frame(spec, geometry, frame_response, digest, look=raw.get('appearance'))
    neutral, pose = study['neutral'], study['pose']
    plan['bakfiets_frame_connectivity'] = graph
    anchors, members = graph['anchors_mm'], graph['members']
    middle, front = anchors['middle_bottom'], anchors['front_bottom']
    sections = {}
    for role, (diameter, wall) in {
        'front_head': (44., 2.),
        'upper_boom': (38., 1.2),
        'lower_boom': (44., 1.5),
    }.items():
        start, end = members[f'bakfiets_{role}']
        sections[role] = (anchors[start], anchors[end], diameter, wall)
    sections.update({
        # Cylinders join solved pivot centers; physical joints are not modeled.
        'input_arm': (middle, study['input_pin_mm'], 14., 1.5),
        'output_arm': (front, pose['fork_pin_mm'], 14., 1.5),
        'tie_rod': (study['input_pin_mm'], pose['fork_pin_mm'], 12., 1.),
        'fork_proxy': (neutral['fork_crown_mm'], pose['front_axle_mm'], 28.6, 1.2),
    })
    for role, (start, end, diameter, wall) in sections.items():
        length = norm(sub(end, start))
        if not math.isfinite(length) or length <= 1e-6:
            raise ValueError(f'Invalid cargo {role} length')
        name = 'bakfiets_' + role
        profile = [(0,wall),(length,wall)]
        plan['commands'] += round_tube(name,start,end,diameter,profile)
        geometry['tubes'][name] = {'start':start,'end':end,'stock':{'od':diameter},
            'profile':profile,'volume_mm3':math.pi*(diameter*wall-wall*wall)*length}
    if bucket_wall_mm is not None:
        if type(bucket_wall_mm) not in (int, float) or not math.isfinite(bucket_wall_mm) or not 0.5 <= bucket_wall_mm <= 30:
            raise PublicInputError('Cargo bucket wall must be a finite thickness between 0.5 and 30 mm')
        lower, upper = neutral['bucket_min_mm'], neutral['bucket_max_mm']
        length, width, height = [b-a for a,b in zip(lower,upper)]
        wall = float(bucket_wall_mm)
        if 2*wall >= min(length,width) or wall >= height:
            raise PublicInputError('Cargo bucket wall leaves no interior')
        center = [(a+b)/2 for a,b in zip(lower,upper)]
        primitive = {'center_mm':center,'x_axis':[1,0,0],'y_axis':[0,1,0],'z_axis':[0,0,1],
                     'dimensions_mm':[length,width,height]}
        plan['commands'] += compile_oriented_box('bakfiets_bucket', primitive)
        x,y,z = lower
        sketch='bakfiets_bucket_inside'
        plan['commands'] += [
            command('sketch.create', name=sketch, plane={'origin':[0,0,upper[2]],'x_dir':[1,0,0],'y_dir':[0,1,0]}),
            command('sketch.line', points=[[x+wall,y+wall],[upper[0]-wall,y+wall],[upper[0]-wall,upper[1]-wall],[x+wall,upper[1]-wall]], closed=True, infer=False),
            command('sketch.constraint.fix', entities=['l1','l2','l3','l4'], fixed=True),
            command('sketch.finish'),
            command('solid.extrude', sketch=sketch, profiles=[0], distance=height-wall,
                    direction='negative', operation='cut', targets=['bakfiets_bucket'], name='bakfiets_bucket_cavity')]
        plan['bakfiets_bucket'] = {'min_mm':lower,'max_mm':upper,'wall_mm':wall,
            'volume_mm3':length*width*height-(length-2*wall)*(width-2*wall)*(height-wall)}
    plan['bakfiets'] = study
    plan['limitations'] = [item for item in plan['limitations']
                           if not item.startswith('Cockpit, wheels, fork and existing cage')]
    plan['limitations'] += [
        'Nominal long-john study: front head, connecting tubes, linkage arms, tie rod and central fork proxy are assumed hollow circular sections at the chosen solved pose.',
        'The input and output pivot axes are distinct. No bearings, pins, rod ends, stops, wheels, structural joints or manufacturing qualification are modeled.' + (' The open bucket is a nominal separate solid with no mounts.' if bucket_wall_mm is not None else ' No bucket is modeled.'),
        'Unmitered bodies overlap without welds; fork proxy is a single central tube, not a complete fork. Steering motion, loaded clearances and fabrication are not certified.'
    ]
    return plan


async def build_bakfiets(document, configuration=None, handlebar_deg=0, *, root=None, bucket_wall_mm=None):
    from .assembly import load_project
    source = load_project(document)
    plan = compile_bakfiets(source.model_dump(mode='json'), configuration, handlebar_deg, bucket_wall_mm)
    return await build_plan(source.geometry, plan, source, root=root)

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


async def build_frame(spec: FrameSpec, *, root: Path | None = None, document: SpecDocument | None = None, source_bundle: Path | None = None, miter_joints=None):
    document=document or from_geometry(spec,origin_format='legacy_v0.1')
    if document.geometry != spec: raise PublicInputError('Document geometry does not match the requested build')
    return await build_plan(spec, compile_frame(spec, document=document, miter_joints=miter_joints), document, root=root, source_bundle=source_bundle)


def compile_oriented_box(name, primitive):
    x, y, z = (primitive[key] for key in ('x_axis', 'y_axis', 'z_axis'))
    if norm(sub(cross(x, y), z)) > 1e-7:
        raise ValueError('Invalid mechanical box axes')
    length, width, height = primitive['dimensions_mm']
    sketch = name + '_profile'
    return [
        command('sketch.create', plane={'origin':primitive['center_mm'],'x_dir':x,'y_dir':y}, name=sketch),
        command('sketch.line', points=[[-length/2,-width/2],[length/2,-width/2],[length/2,width/2],[-length/2,width/2]], closed=True, infer=False),
        command('sketch.constraint.fix', entities=['l1','l2','l3','l4'], fixed=True),
        command('sketch.finish'),
        command('solid.extrude', sketch=sketch, distance=height, direction='symmetric',
                operation='new', body_name=name, name=name),
    ]


async def build_power_unit(document, configuration=None, *, root=None):
    from .assembly import load_project
    source = load_project(document)
    raw = source.model_dump(mode='json')
    options = {} if configuration is None else {'configuration':configuration}
    response, binary_sha256 = _native_resolve('project.power_unit', raw, **options)
    report = response['result']
    spec = FrameSpec.model_validate(report['effective_geometry'])
    frame = raw.get('frame', raw)
    plan = _compile_frame(spec, report['frame_geometry'], response, binary_sha256, include_bb=False, look=frame.get('appearance'))
    graph = report.get('frame_connectivity')
    if graph is None:
        raise ValueError('Power-unit CAD requires a native core with frame connectivity support')
    plan['power_unit'] = {key:value for key,value in report.items() if key not in ('frame_geometry','effective_geometry')}
    for primitive in report['primitives']:
        name = graph['members'][primitive['id']]
        plan['commands'] += compile_oriented_box(name, primitive)
        plan['commands'].append(command('appearance.assign', bodies=[name],
            color='#8e684c' if primitive['id']=='housing' else '#516976'))
    plan['limitations'].append(
        'Drive and battery solids are declared rectangular envelopes. Mounting points are a study comparison without holes or a manufactured bracket.')
    return await build_plan(spec, plan, source, root=root)


def _wheel_body_name(wheel, role):
    return f"{wheel['id'].replace('.', '_')}_{role}"


def compile_assembly(document, *, miter_joints=None):
    raw = document.model_dump(mode='json')
    response, binary_sha256 = _native_resolve('assembly.solve', raw, space='ground')
    assembly = response['result']
    spec = FrameSpec.model_validate(native_runtime.preview(raw, 'side')['effective_geometry'])
    look = raw['frame'].get('appearance') or {}
    plan = _compile_frame(spec, assembly['geometry'], response, binary_sha256, look=look)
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
            name = _wheel_body_name(wheel, role)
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
            color = look.get('colors', {}).get('fork', '#718b7b') if primitive['id'].startswith('fork_') else '#718b7b'
            plan['commands'].append(command('appearance.assign', bodies=[name], color=color))
    if assembly.get('seating'):
        plan['limitations'].append('Saddle shell is a loft through the resolved generic profile sections; end caps are flat. Bounds are checked against those sections within 0.5 mm; this does not verify the entire loft surface. Saddle, rails and seatpost are generic study proxies, not vendor geometry or fit or strength certification.')
        for primitive in assembly['seating']['primitives']:
            name = 'seating_' + primitive['id']
            if primitive['kind'] == 'cylinder':
                start, end = primitive['start_mm'], primitive['end_mm']
                delta = sub(end, start)
                plan['commands'].append(command('solid.cylinder', diameter=primitive['diameter_mm'],
                    height=norm(delta), base=start, axis=unit(delta), operation='new', body_name=name, name=name))
            elif primitive['kind'] == 'saddle_shell':
                reference = primitive['origin_mm']; along = primitive['x_axis']
                lateral = primitive['y_axis']; vertical = primitive['z_axis']
                sections = []
                for index, section in enumerate(primitive['sections']):
                    center_z = (section['top_mm']+section['bottom_mm'])/2
                    origin = [c + section['x_mm']*a + center_z*v for c,a,v in zip(reference,along,vertical)]
                    sketch = f'{name}_section_{index}'
                    plan['commands'].append(command('sketch.create', plane={'origin':origin,'x_dir':lateral,'y_dir':vertical}, name=sketch))
                    width, thickness = section['half_width_mm'], (section['top_mm']-section['bottom_mm'])/2
                    major = [width,0] if width >= thickness else [0,thickness]
                    plan['commands'].append(command('sketch.ellipse', center=[0,0],
                        major=major, minor_radius=min(width,thickness)))
                    plan['commands'].append(command('sketch.constraint.fix', entities=['e1'], fixed=True))
                    sections.append({'sketch':sketch})
                    plan['commands'].append(command('sketch.finish'))
                plan['commands'].append(command('solid.loft', sections=sections, operation='new', body_name=name, name=name+'_loft'))
            else:
                raise ValueError('Unsupported seating primitive')
            plan['commands'].append(command('appearance.assign', bodies=[name], color='#333b37' if primitive['kind'] == 'saddle_shell' else '#718b7b'))
    if assembly.get('drivetrain'):
        plan['limitations'].append('Chainrings and cogs are hollow pitch-radius study annuli, not tooth or clearance envelopes; tooth shape, mounting holes, splines, freehub and bearings are not modeled. Crank and pedal bodies are generic boxes, not vendor parts.')
    if (assembly.get('drivetrain') or {}).get('chainring_bolt_sweeps'):
        plan['limitations'].append('Declared chainring bolt heads are separate cylinders at the selected crank phase. Threads, mounting surfaces and fastener fit are outside the model.')
    if (assembly.get('drivetrain') or {}).get('pedal_fit', {}).get('feet'):
        plan['limitations'].append('Shoes and cleats are parametric study envelopes. The sole profile and height are generic; shoe-to-pedal retention and steering interference are not evaluated.')
    if (assembly.get('drivetrain') or {}).get('rear_derailleur'):
        plan['limitations'].append('The rear derailleur uses generic pulley and cage solids. The derailleur body, hanger interface and chain route are not CAD solids.')
    if (assembly.get('drivetrain') or {}).get('front_derailleur'):
        plan['limitations'].append('The front derailleur uses cage and seat-tube mounting study solids. Fasteners, clamp splits, actuator and the interface to the cage are not modeled.')
    brake_sides = (assembly.get('brakes') or {}).get('sides', {}).values()
    if any(side.get('kind') != 'rim' for side in brake_sides):
        plan['limitations'].append('Disc brake track, caliper, mount and adapter are study envelopes. Mount spacing is nominal. Brake fit, threads and load capacity are not evaluated.')
    if any(side.get('kind') == 'rim' for side in brake_sides):
        plan['limitations'].append('Rim brake pads, arms and mounts are study envelopes. The rim band is a geometric proxy. Crown and bridge holes, cable routing and actual fit are not evaluated.')
    if assembly.get('accessories'):
        plan['limitations'].append('Accessory bosses, cages and bottles are study solids. Boss bores are nominal, with no threads or cutouts in the host tube. Cage hardware, installation access and load rating are not evaluated.')
    if assembly.get('fenders'):
        plan['limitations'].append('Fender shells and optional stays use generic geometry. Clearance compares shell and tire only. Eyelets are nominal; mounting hardware, frame fit and dynamic clearance are not evaluated.')
    if assembly.get('pump'):
        plan['limitations'].append('The frame pump uses generic cylinders at the installed compression. The clearance report covers the selected tube envelope only. End supports and attachment hardware are not modeled.')
    if assembly.get('rack'):
        plan['limitations'].append('The rear rack is a generic platform with four solid rod envelopes. Eyelets, fasteners, cargo rating and interference beyond tire and fender shell are not evaluated.')
    if assembly.get('cables'):
        cable_commands, cuts = cables_cad.compile_cuts(assembly['cables'], plan['geometry'], command)
        plan['commands'] += cable_commands
        plan['cable_port_cuts'] = cuts
        housing_commands, housing = cables_cad.housing_plan(assembly['cables'], command)
        plan['commands'] += housing_commands
        plan['cable_housing'] = housing
        plan['limitations'].append('Cable guides use generic sleeves and pads. Feasible nominal housings use separate circular solids at the saved pose, subject to CAD segment limits. They do not verify interference, motion or installation. Ports cut one wall on standard straight top and down tubes only; other ports are drawing markers.')
    if assembly.get('cargo'):
        plan['limitations'].append('Cargo uses rigid study envelopes. Fabric, straps, loaded shape, and structural capacity are not modeled.')
    for family in ('drivetrain', 'brakes', 'accessories', 'fenders', 'pump', 'rack', 'cables', 'cargo'):
        for primitive in (assembly.get(family) or {}).get('primitives', []):
            name=family+'_'+primitive['id']
            if primitive['kind'] == 'fender_shell':
                start = math.radians(primitive['start_deg'])
                radial = [math.cos(start), 0, math.sin(start)]
                plan['commands'] += revolve_profile(name, primitive['center_mm'], [0, -1, 0],
                    radial, [[-y, r] for y, r in primitive['profile_mm']],
                    angle=f"{primitive['sweep_deg']} deg")
            elif primitive['kind'] == 'annulus':
                axis=primitive['axis']; center=primitive['center_mm']
                radial = radial_axis(axis)
                half=primitive['thickness_mm']/2
                inner,outer=primitive['inner_radius_mm'],primitive['outer_radius_mm']
                plan['commands'] += revolve_profile(name,center,axis,radial,
                    [[-half,inner],[-half,outer],[half,outer],[half,inner]])
            elif primitive['kind'] == 'stepped_bore':
                axis = primitive['axis']
                plan['commands'] += revolve_profile(name, primitive['origin_mm'], axis, radial_axis(axis),
                                                    stepped_bore_profile(primitive))
            elif primitive['kind'] == 'cylinder':
                start,end=primitive['start_mm'],primitive['end_mm']; delta=sub(end,start)
                plan['commands'].append(command('solid.cylinder',diameter=primitive['diameter_mm'],
                    height=norm(delta),base=start,axis=unit(delta),operation='new',body_name=name,name=name))
            elif primitive['kind'] == 'extruded_outline':
                outline = primitive['outline_mm']
                sketch = name + '_profile'
                plan['commands'] += [
                    command('sketch.create', plane={'origin':primitive['origin_mm'],
                        'x_dir':primitive['x_axis'],'y_dir':primitive['y_axis']}, name=sketch),
                    command('sketch.line', points=outline, closed=True, infer=False),
                    command('sketch.constraint.fix', entities=[f'l{i+1}' for i in range(len(outline))], fixed=True),
                    command('sketch.finish'),
                    command('solid.extrude', sketch=sketch, distance=primitive['height_mm'],
                            direction='positive', operation='new', body_name=name, name=name),
                ]
            elif primitive['kind'] == 'oriented_box':
                plan['commands'] += compile_oriented_box(name, primitive)
            else: raise ValueError('Unsupported mechanical primitive')
            color = {'brakes': '#805d46', 'accessories': '#ac8657', 'fenders': '#916b4d', 'pump': '#a88961', 'rack': '#8e7350', 'cables': '#79517b', 'cargo': '#b28055'}.get(family, '#63766a')
            plan['commands'].append(command('appearance.assign',bodies=[name],color=color))
    if any(part['id'] == 'rear_rim_stud' for part in (assembly.get('brakes') or {}).get('primitives', [])):
        plan['limitations'].append('Rear brake hardware uses nominal smooth solids. Stud and nut can overlap where the real threads interleave.')
    miters_cad.apply_to_plan(plan, raw, miters_cad.selection(miter_joints), command)
    plan['commands'].append(command('browser.visibility', folder='sketches', visible=False))
    return plan


async def build_assembly(document, *, root=None, source_bundle: Path | None = None, miter_joints=None, export_language='en'):
    plan = compile_assembly(document, miter_joints=miter_joints)
    return await build_plan(FrameSpec.model_validate(plan['spec']), plan, document, root=root,
                            source_bundle=source_bundle, export_language=export_language)


def validate_custom_tubes(geometry, measurements, *, excluded=()):
    """Reject solid bores, incorrect thickness lofts and misplaced custom tubes."""
    by_name = {body['name']: body for body in measurements['bodies']}
    checks = []
    for role, tube in (geometry.get('tubing') or {}).items():
        if role in excluded: continue
        name = tubing_cad.body_name(role)
        body = by_name.get(name)
        if body is None or not body.get('closed'):
            raise BuildValidationError(f'{name}: missing or open custom tube')
        if body.get('kernel', {}).get('shells') != 1:
            raise BuildValidationError(f'{name}: custom tube must have exactly one connected shell')
        expected, actual = tube['volume_mm3'], body['volume_mm3']
        relative_error = abs(actual-expected)/expected
        if not math.isfinite(actual) or relative_error > .001:
            raise BuildValidationError(f'{name}: custom tube volume differs by {relative_error:g}')
        expected_bbox = tubing_cad.section_envelope(tube)
        error = max(abs(a-b) for edge in ('min', 'max')
                    for a,b in zip(body['bbox'][edge], expected_bbox[edge]))
        if not math.isfinite(error) or error > .25:
            raise BuildValidationError(f'{name}: custom tube section envelope differs by {error:g} mm')
        checks.append({'body': name, 'expected_volume_mm3': expected, 'cad_volume_mm3': actual,
                       'relative_error': relative_error, 'tolerance': .001,
                       'expected_bbox_mm': expected_bbox, 'max_error_mm': error,
                       'bbox_tolerance_mm': .25, 'closed': True, 'passed': True,
                       'method': tube['volume_method']})
    return checks


async def verify_bridge_drilling(call, body, hole, check):
    topology = await call('body_topology', {'body':body, 'faces':'cylinders'})
    if not rear_triangle_cad.bridge_hole_matches(hole, topology):
        raise BuildValidationError(f'{body}: brake hole must pass through both walls')
    check['brake_hole_topology_passed'] = True
    if hole.get('nut_recess'):
        topology.update(await call('body_topology', {'body':body, 'faces':'all'}))
        if not rear_triangle_cad.bridge_nut_recess_matches(hole, topology):
            raise BuildValidationError(f'{body}: brake nut recess diameter, floor or depth does not match')
        check['brake_nut_recess_topology_passed'] = True


def validate_rear_triangle(geometry, measurements, *, miter_cuts=None, miter_bounds=None):
    """Check material volumes and analytical bounds of the rear components."""
    rear = geometry.get('rear_triangle')
    if rear is None:
        return []
    bodies = {body['name']: body for body in measurements['bodies']}
    checks = []
    miter_cuts = miter_cuts or {}
    miter_bounds = miter_bounds or {}
    for name, expected in rear_triangle_cad.expected_bodies(rear).items():
        body = bodies.get(name)
        if body is None or not body.get('closed') or body.get('kernel', {}).get('shells') != 1:
            raise BuildValidationError(f'{name}: rear component must be one closed connected shell')
        volume = body['volume_mm3']
        cuts = miter_cuts.get(name, [])
        expected_volume = expected['volume_mm3'] - sum(cut['removed_volume_mm3'] for cut in cuts)
        if expected_volume <= 0 or (cuts and volume >= expected['volume_mm3']):
            raise BuildValidationError(f'{name}: rear miter must remove material and leave a body')
        relative = abs(volume-expected_volume)/expected_volume
        bound = miter_bounds.get(name)
        error = miters_cad.stock_bound_error(body['bbox'], bound) if bound else max(
            abs(a-b) for edge in ('min', 'max') for a,b in zip(body['bbox'][edge], expected['bbox'][edge]))
        hole = expected.get('brake_hole')
        if hole and not cuts:
            end_bbox = expected['intact_end_bbox']
            actual = body['bbox']
            stock = expected['bbox']
            error = max(0., *(max(lo-value, value-hi) for value,lo,hi in zip(actual['min'],stock['min'],end_bbox['min'])),
                            *(max(lo-value, value-hi) for value,lo,hi in zip(actual['max'],end_bbox['max'],stock['max'])))
        if not math.isfinite(relative) or relative > .001 or not math.isfinite(error) or error > .1:
            raise BuildValidationError(f'{name}: rear volume or analytical bounds validation failed ({relative=}, {error=})')
        checks.append({'body': name, 'expected_volume_mm3': expected_volume,
                       'cad_volume_mm3': volume, 'relative_error': relative, 'volume_tolerance': .001,
                       'expected_bbox_mm': expected['bbox'], 'max_error_mm': error,
                       'bbox_tolerance_mm': .1, 'closed': True, 'passed': True,
                       **({'brake_hole':hole, 'removed_volume_mm3':expected['removed_volume_mm3'],
                           'bounds_method':'uncut_envelope_and_intact_end_sections'} if hole else {}),
                       **({'miter_cuts':cuts,'bounds_method':'uncut_envelope_and_anchored_extrema'} if cuts else {})})
    return checks


def validate_dropout_openings(rear, topologies):
    """Verify bore/slot endpoint axes and recess depth in the actual B-rep."""
    d = rear['dropouts']
    carrier = d['carrier_origin_mm']
    checks = []
    for side, sign in (('left', 1), ('drive', -1)):
        name = 'rear_dropout_' + side
        reference = d[side + '_reference_y_mm']
        depth = d['hub_seat_recess_depth_mm'][side]
        seat = d['hub_seat_diameter_mm']
        recess = depth if seat is not None and seat > d['axle_diameter_mm'] else 0
        regions = [('axle', d['axle_diameter_mm']/2, recess, d['plate_thickness_mm'])]
        if recess:
            regions.append(('hub_seat', seat/2, 0, recess))
        cylinders = topologies[side]['cylinders']
        for feature, radius, begin, end in regions:
            ys = sorted((reference+sign*begin, reference+sign*end))
            for position in sorted(set((d['slider_min_mm'], d['slider_max_mm']))):
                along = d.get('plate_x_axis', [1, 0, 0])
                x, z = carrier[0]-position*along[0], carrier[2]-position*along[2]
                matches = []
                for cylinder in cylinders:
                    axis, origin = cylinder['axis'], cylinder['origin']
                    if max(abs(axis[0]), abs(axis[2]), abs(abs(axis[1])-1)) > 1e-6:
                        continue
                    actual_ys = sorted(origin[1]+axis[1]*t for t in cylinder['extent'])
                    error = max(abs(cylinder['radius']-radius), abs(origin[0]-x), abs(origin[2]-z),
                                *(abs(a-b) for a,b in zip(actual_ys, ys)))
                    if math.isfinite(error) and error <= .01:
                        matches.append(error)
                if not matches:
                    raise BuildValidationError(f'{name}: {feature} opening axis, radius or depth differs from declared interface')
                checks.append({'body': name, 'feature': feature, 'axis_xz_mm': [x,z],
                               'radius_mm': radius, 'y_extent_mm': ys, 'tolerance_mm': .01,
                               'max_error_mm': min(matches), 'passed': True})
    return checks


def validate_seat_sleeve(name, sleeve, measurements):
    body = next((b for b in measurements['bodies'] if b['name'] == name), None)
    if body is None or not body.get('closed') or body.get('kernel', {}).get('shells') != 1:
        raise BuildValidationError('Seat sleeve must be one closed connected shell')
    origin, axis = sleeve['start_mm'], sleeve['axis']
    limits = [[[], []] for _ in axis]
    for station, radius in sleeve['bore_profile_mm']:
        for i, direction in enumerate(axis):
            center = origin[i] + station * direction
            extent = math.sqrt(max(0, 1-direction**2)) * (radius + sleeve['wall_mm'])
            limits[i][0].append(center - extent)
            limits[i][1].append(center + extent)
    expected = {'min': [min(lo) for lo, _ in limits], 'max': [max(hi) for _, hi in limits]}
    error = max(abs(a-b) for edge in ('min','max') for a,b in zip(body['bbox'][edge], expected[edge]))
    volume = sleeve['volume_mm3']
    relative = abs(body['volume_mm3'] - volume) / volume
    if not math.isfinite(relative) or relative > .001 or not math.isfinite(error) or error > .1:
        raise BuildValidationError('Seat sleeve volume or analytical bounds validation failed')
    return {'body':name, 'expected_volume_mm3':volume, 'cad_volume_mm3':body['volume_mm3'],
            'relative_error':relative, 'tolerance':.001, 'expected_bbox_mm':expected,
            'max_error_mm':error, 'bbox_tolerance_mm':.1, 'closed':True, 'passed':True}


def validate_frame_bounds(spec, geometry, measurements, *, miter_bounds=None, include_bb=True):
    """Check straight tube envelopes against native-core frame datums, in mm."""
    points = geometry['points']
    bodies = {body['name']:body for body in measurements['bodies']}
    miter_bounds = miter_bounds or {}
    envelopes = [(name, tube['start'], tube['end'], (tube['stock']['od'],)*2)
                 for name, tube in geometry['tubes'].items() if name not in (geometry.get('tubing') or {}) or name in miter_bounds]
    envelopes.append(('Head_tube_PROXY', points['head_bottom'], points['head_top'], spec.head_diameters))
    if include_bb:
        envelopes.append(('BB_shell_PROXY', [0,-spec.bb_width/2,0], [0,spec.bb_width/2,0], (spec.bb_od,)*2))
    checks=[]
    for name,start,end,(lower,upper) in envelopes:
        axis=unit(sub(end,start))
        factors=[.5 * math.sqrt(max(0,1-component**2)) for component in axis]
        expected={'min':[min(a - lower*r, b - upper*r) for a,b,r in zip(start,end,factors)],
                  'max':[max(a + lower*r, b + upper*r) for a,b,r in zip(start,end,factors)]}
        actual=bodies[name]['bbox']
        if name in miter_bounds:
            bound = miter_bounds[name]
            expected = {edge:bound[edge] for edge in ('min', 'max')}
            error=miters_cad.stock_bound_error(actual, bound)
        else:
            error=max(abs(a-b) for edge in ('min','max') for a,b in zip(actual[edge],expected[edge]))
        if not math.isfinite(error) or error > .1:
            raise BuildValidationError(f'{name}: frame datum envelope differs by {error:g} mm')
        checks.append({'body':name, 'expected_bbox_mm':expected, 'max_error_mm':error, 'passed':True,
                       **({'method':'uncut_envelope_and_anchored_extrema'} if name in miter_bounds else {})})
    return checks


def validate_wheel_bounds(assembly, measurements):
    by_name = {body['name']: body for body in measurements['bodies']}
    checks = []
    for wheel in assembly['wheels'].values():
        x, y, z = wheel['center_mm']
        for role, profile in wheel['profiles'].items():
            name = _wheel_body_name(wheel, role)
            radius = max(radial for _, radial in profile)
            positions = [axial for axial, _ in profile]
            expected = {'min': [x-radius, y+min(positions), z-radius], 'max': [x+radius, y+max(positions), z+radius]}
            actual = by_name[name]['bbox']
            error = max(abs(value-target) for edge in ('min', 'max')
                        for value, target in zip(actual[edge], expected[edge]))
            if not math.isfinite(error) or error > .1:
                raise BuildValidationError(f'{name}: wheel dimensions differ by {error:g} mm')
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
            raise BuildValidationError(f'{name}: front-end dimensions differ by {error:g} mm')
        checks.append({'body': name, 'expected_bbox_mm': expected, 'max_error_mm': error, 'passed': True})
    return checks


def validate_seating_bounds(assembly, measurements):
    """Compare seating envelope bodies with the core's resolved primitives."""
    bodies = {body['name']: body for body in measurements['bodies']}
    checks = []
    for primitive in (assembly.get('seating') or {}).get('primitives', []):
        if primitive['kind'] == 'cylinder':
            start, end = primitive['start_mm'], primitive['end_mm']
            axis = unit(sub(end, start)); radius = primitive['diameter_mm']/2
            extent = [radius*math.sqrt(max(0, 1-component**2)) for component in axis]
            expected = {'min':[min(a,b)-r for a,b,r in zip(start,end,extent)],
                        'max':[max(a,b)+r for a,b,r in zip(start,end,extent)]}
        elif primitive['kind'] == 'saddle_shell':
            reference, along, lateral, vertical = (primitive[k] for k in ('origin_mm','x_axis','y_axis','z_axis'))
            bounds = []
            for section in primitive['sections']:
                center_z = (section['top_mm']+section['bottom_mm'])/2
                center = [c+section['x_mm']*a+center_z*v for c,a,v in zip(reference,along,vertical)]
                radius_z = (section['top_mm']-section['bottom_mm'])/2
                extent = [math.hypot(section['half_width_mm']*l, radius_z*v) for l,v in zip(lateral,vertical)]
                bounds.append((center,extent))
            expected = {'min':[min(c[i]-r[i] for c,r in bounds) for i in range(3)],
                        'max':[max(c[i]+r[i] for c,r in bounds) for i in range(3)]}
        else:
            raise ValueError('Unsupported seating primitive')
        tolerance = .5 if primitive['kind'] == 'saddle_shell' else .1
        name='seating_'+primitive['id']
        actual=bodies[name]['bbox']
        error=max(abs(value-target) for edge in ('min','max') for value,target in zip(actual[edge],expected[edge]))
        if not math.isfinite(error) or error > tolerance:
            raise BuildValidationError(f'{name}: seating dimensions differ by {error:g} mm (tolerance {tolerance:g} mm)')
        checks.append({'body':name,'expected_bbox_mm':expected,'max_error_mm':error,'tolerance_mm':tolerance,'passed':True})
    return checks


def validate_drivetrain_bounds(assembly, measurements):
    return _validate_mechanical_bounds(assembly, measurements, 'drivetrain')


def _validate_mechanical_bounds(assembly, measurements, family):
    """Check each study primitive's world envelope and analytical solid volume."""
    bodies={body['name']:body for body in measurements['bodies']}; checks=[]
    for primitive in (assembly.get(family) or {}).get('primitives',[]):
        kind=primitive['kind']
        if kind == 'fender_shell':
            from .fenders import shell_bounds
            lower, upper, expected_volume = shell_bounds(primitive)
        elif kind == 'arc_pipe':
            lower, upper, expected_volume = cables_cad.arc_housing_bounds(primitive)
        elif kind == 'annulus':
            center=primitive['center_mm']; r=primitive['outer_radius_mm']; inner=primitive['inner_radius_mm']; t=primitive['thickness_mm']
            ext=[r*math.sqrt(max(0,1-a*a)) + t/2*abs(a) for a in primitive['axis']]
            lower=[v-e for v,e in zip(center,ext)]; upper=[v+e for v,e in zip(center,ext)]
            expected_volume=math.pi*(r*r-inner*inner)*t
        elif kind == 'stepped_bore':
            origin, axis = primitive['origin_mm'], primitive['axis']
            radial = [math.sqrt(max(0,1-a*a)) for a in axis]
            rings = [(add(origin,scale(axis,s)),scale(radial,r)) for s,r in stepped_bore_profile(primitive)]
            lower = [min(c[i]-r[i] for c,r in rings) for i in range(3)]
            upper = [max(c[i]+r[i] for c,r in rings) for i in range(3)]
            solid = sum(length*radius**2 for length,radius in primitive['steps_mm'])
            expected_volume = math.pi * (solid-primitive['bore_length_mm']*primitive['bore_radius_mm']**2)
        elif kind == 'cylinder':
            start,end=primitive['start_mm'],primitive['end_mm']; delta=sub(end,start); axis=unit(delta); radius=primitive['diameter_mm']/2
            ext=[radius*math.sqrt(max(0,1-a*a)) for a in axis]
            lower=[min(a,b)-e for a,b,e in zip(start,end,ext)]; upper=[max(a,b)+e for a,b,e in zip(start,end,ext)]
            expected_volume=math.pi*radius*radius*norm(delta)
        elif kind == 'extruded_outline':
            origin = primitive['origin_mm']
            axes = [primitive[key] for key in ('x_axis', 'y_axis', 'z_axis')]
            outline, height = primitive['outline_mm'], primitive['height_mm']
            points = [[origin[i] + u*axes[0][i] + v*axes[1][i] + z*axes[2][i] for i in range(3)]
                      for u, v in outline for z in (0, height)]
            lower, upper = [min(column) for column in zip(*points)], [max(column) for column in zip(*points)]
            area = abs(sum(a[0]*b[1] - b[0]*a[1] for a, b in zip(outline, outline[1:] + outline[:1]))) / 2
            expected_volume = area * height
        elif kind == 'oriented_box':
            center=primitive['center_mm']; axes=[primitive[key] for key in ('x_axis','y_axis','z_axis')]; dimensions=primitive['dimensions_mm']
            ext=[sum(abs(axis[i])*length/2 for axis,length in zip(axes,dimensions)) for i in range(3)]
            lower=[v-e for v,e in zip(center,ext)]; upper=[v+e for v,e in zip(center,ext)]
            expected_volume=math.prod(dimensions)
        else: raise ValueError('Unsupported mechanical primitive')
        name=family+'_'+primitive['id']; body=bodies[name]; expected={'min':lower,'max':upper}
        error=max(abs(a-b) for edge in ('min','max') for a,b in zip(body['bbox'][edge],expected[edge]))
        relative=abs(body['volume_mm3']-expected_volume)/expected_volume
        if not math.isfinite(error) or error>.1 or not math.isfinite(relative) or relative>.001 or not body['closed']:
            raise BuildValidationError(f'{name}: geometry differs (bounds {error:g} mm, volume {relative:g})')
        checks.append({'body':name,'expected_bbox_mm':expected,'max_error_mm':error,'expected_volume_mm3':expected_volume,
                       'relative_volume_error':relative,'closed':True,'passed':True})
    return checks


def _bbox_error(a, b):
    return max(abs(x - y) for edge in ('min', 'max') for x, y in zip(a[edge], b[edge]))


async def _certify_step_straight_stays(call, geometry, original, reopened, miter_cuts):
    """Check the exact annulus only when the STEP kernel's volume disagrees."""
    rear = geometry.get('rear_triangle')
    if rear:
        candidates = {
            'rear_' + role:{'start':stay['start_mm'], 'end':stay['end_mm'],
                            'od':stay['diameter_mm'], 'wall':stay['wall_mm']}
            for role,stay in rear['stays'].items()
            if len(stay['segments']) == 1 and stay['segments'][0]['kind'] == 'line'
            and 'rear_' + role not in miter_cuts and not stay.get('dropout_flange')
        }
    else:
        candidates = {side + '_seatstay_PROXY':stay
                      for side,stay in geometry.get('study_proxies', {}).get('seatstays', {}).items()}
    candidates.update({name:{'start':tube['start'], 'end':tube['end'],
                             'od':tube['stock']['od'], 'wall':tube['profile'][0][1]}
                       for name,tube in geometry['tubes'].items() if name.startswith(('tandem_', 'bakfiets_'))})
    proofs = {}
    native = {body['name']: body for body in original['bodies']}
    step_names = Counter(body['name'] for body in reopened['bodies'])
    for name, stay in candidates.items():
        source = native.get(name)
        if not source or source.get('kernel', {}).get('shells') != 1:
            continue
        native_volume = source['volume_mm3']
        radius, wall = stay['od'] / 2, stay['wall']
        expected = math.pi * wall * (2 * radius - wall) * math.dist(stay['start'], stay['end'])
        if abs(native_volume - expected) > .001 * expected:
            continue
        for candidate in reopened['bodies']:
            if (step_names[candidate['name']] != 1 or candidate.get('kernel', {}).get('shells') != 1
                    or _bbox_error(source['bbox'], candidate['bbox']) > .1
                    or abs(candidate['volume_mm3'] - native_volume) <= .001 * native_volume):
                continue
            topology = await call('body_topology', {'body': candidate['name'], 'faces': 'all'})
            proof = rear_triangle_cad.straight_seatstay_volume(stay, topology)
            if proof and abs(proof['volume_mm3'] - expected) <= .001 * expected:
                proofs[name, candidate['name']] = proof
    return proofs


def validate_step_roundtrip(original, reopened, *, single_shell_bodies=(), miter_bounds=None, volume_proofs=None):
    """Match reopened bodies geometrically; STEP import may rename bodies."""
    def valid_body(body):
        if (not isinstance(body, dict) or body.get('closed') is not True or
                not isinstance(body.get('name'), str) or not body['name']):
            return False
        volume = body.get('volume_mm3')
        if isinstance(volume, bool) or not isinstance(volume, (int, float)) or not math.isfinite(volume) or volume <= 0:
            return False
        bbox = body.get('bbox')
        if not isinstance(bbox, dict):
            return False
        lower, upper = bbox.get('min'), bbox.get('max')
        if not (isinstance(lower, list) and isinstance(upper, list) and len(lower) == len(upper) == 3):
            return False
        return all(not isinstance(value, bool) and isinstance(value, (int, float)) and math.isfinite(value)
                   for value in lower + upper) and all(a < b for a, b in zip(lower, upper))

    source = original.get('bodies')
    imported = reopened.get('bodies')
    if not isinstance(source, list) or not isinstance(imported, list) or not source or len(source) != len(imported):
        raise BuildValidationError('STEP body count differs from native model')
    if not all(valid_body(body) for body in source + imported):
        raise BuildValidationError('STEP or native body has invalid bounds, volume or closure')
    remaining = list(imported)
    checks = []
    miter_bounds = miter_bounds or {}
    volume_proofs = volume_proofs or {}
    for body in source:
        bounds = miter_bounds.get(body['name'])
        if bounds and miters_cad.stock_bound_error(body['bbox'], bounds) > .1:
            raise BuildValidationError(f"{body['name']}: native bounds violate the uncut stock envelope")
        def errors(candidate):
            bbox_error = _bbox_error(body['bbox'], candidate['bbox'])
            proof = volume_proofs.get((body['name'], candidate['name']))
            volume = proof['volume_mm3'] if proof else candidate['volume_mm3']
            volume_error = abs(volume - body['volume_mm3']) / body['volume_mm3']
            return bbox_error, volume_error
        candidates = [(errors(candidate), index, candidate) for index, candidate in enumerate(remaining)
                      if candidate.get('closed') is True]
        matches = [(err, index, candidate) for err, index, candidate in candidates
                   if all(math.isfinite(value) for value in err) and err[1] <= .001
                   and (miters_cad.stock_bound_error(candidate['bbox'], bounds) <= .1 if bounds else err[0] <= .1)
                   and (body['name'] not in single_shell_bodies or candidate.get('kernel', {}).get('shells') == 1)]
        if not matches:
            raise StepBodyMismatch(f"{body['name']}: no closed STEP body matches its bounds, volume and required shell count")
        err, index, candidate = min(matches, key=lambda match: (match[0][0], match[0][1]))
        remaining.pop(index)
        checks.append({'body':body['name'], 'step_body':candidate['name'], 'max_bbox_error_mm':err[0],
                       'relative_volume_error':err[1], 'closed':True, 'passed':True})
        if proof := volume_proofs.get((body['name'], candidate['name'])):
            checks[-1]['volume_basis'] = 'exact_cylinders_caps_and_rims'
            checks[-1]['volume_proof'] = proof
            checks[-1]['step_measured_volume_mm3'] = candidate['volume_mm3']
            checks[-1]['native_measured_volume_mm3'] = body['volume_mm3']
        if bounds:
            checks[-1]['bounds_method'] = 'uncut_envelope_and_anchored_extrema'
            checks[-1]['max_stock_bound_error_mm'] = miters_cad.stock_bound_error(candidate['bbox'], bounds)
        if proof or body['name'] in single_shell_bodies:
            checks[-1]['shells'] = candidate['kernel']['shells']
    return {'units':'mm', 'body_checks':checks, 'bbox_tolerance_mm':.1,
            'relative_volume_tolerance':.001, 'datum_validation':
            'World-coordinate body bounds checked against the generated model; abstract frame datums are not STEP entities.'}


def _sha256(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def _revision():
    try:
        root = Path(__file__).resolve().parents[2]
        head = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=root, text=True, stderr=subprocess.DEVNULL, timeout=5).strip()
        dirty = bool(subprocess.check_output(['git', 'status', '--porcelain'], cwd=root, text=True, stderr=subprocess.DEVNULL, timeout=5).strip())
        return {'head':head, 'dirty':dirty}
    except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired):
        return {'head':None, 'dirty':None}


async def build_plan(spec, plan, document, *, root=None, source_bundle: Path | None = None, interfaces_override=None,
                     export_language='en'):
    source = (cad_updates.verify_source(source_bundle, plan['engine_metadata'], backend_identity())
              if source_bundle is not None else None)
    root=(root or output_root()).resolve()
    root.mkdir(parents=True,exist_ok=True)
    folder=Path(tempfile.mkdtemp(prefix='frame-',dir=root))
    def write(name,value):
        (folder/name).write_text(json.dumps(value,indent=2,allow_nan=False)+'\n')
    assembly = plan.get('assembly', {})
    evidence = export_evidence((assembly.get('drivetrain') or {}).get('catalog', {}), export_language)
    if evidence:
        plan['catalog_evidence'] = evidence
    write('plan.json',plan)
    write('spec.json',spec.model_dump())
    write('document.json',document.model_dump(mode='json'))
    space = 'ground' if 'horizontal forward' in plan['geometry'].get('coordinates', '') else 'frame'
    interfaces = interfaces_override if interfaces_override is not None else native_runtime.run('frame.interfaces', {'space': space, 'document': from_geometry(spec, origin_format='legacy_v0.1').model_dump(mode='json')})
    write('interfaces.json',interfaces)
    if _binary_identity() != plan['engine_metadata']['binary_sha256']:
        raise native_runtime.NativeCoreUnavailable('Il binario del motore è cambiato durante la preparazione CAD.')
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
                    update_summary = None
                    if source is None:
                        await call('new_design',{'name':spec.name})
                        result=await call('batch',{'commands':plan['commands'],'verbose':False,'rollback':True})
                    else:
                        private_source = folder/'source-copy.solidcraft'
                        shutil.copyfile(source['path']/'frame.solidcraft', private_source)
                        if _sha256(private_source) != source['manifest']['artifacts']['frame.solidcraft']['sha256']:
                            raise cad_updates.CadUpdateError('Source native file changed during copying')
                        await call('open',{'path':str(private_source)})
                        update_summary, updated_map = await cad_updates.apply_revision(call,source,plan,folder/'plan.json')
                        result = {'update_summary': update_summary}
                    write('build-log.json',result)
                    design=await call('inspect_design',{'sketches':False,'measure':True})
                    write('inspection.json',design)
                    errors=[f for f in design.get('timeline',[]) if f.get('error')]
                    if errors: raise RuntimeError(f'Failed CAD features: {errors}')
                    measurements=await call('measure',{})
                    write('measurements.json',measurements)
                    if not measurements.get('bodies') or not all(b.get('closed') for b in measurements['bodies']):
                        raise BuildValidationError('One or more frame bodies are not closed')
                    checks=[]
                    if 'beam' in plan:
                        by_name = {body['name']: body for body in measurements['bodies']}
                        lower, upper = spec.head_diameters
                        head_volume = math.pi * spec.head_length * ((lower*lower + lower*upper + upper*upper)/12 - spec.head_id**2/4)
                        bore = spec.bb_bore if spec.bb_bore is not None else spec.bb_od-4
                        bb_volume = math.pi * spec.bb_width * (spec.bb_od**2-bore**2)/4
                        for name, expected in [('Head_tube_PROXY', head_volume), ('BB_shell_PROXY', bb_volume)]:
                            body = by_name.get(name)
                            if not body or not body.get('closed') or expected <= 0:
                                raise BuildValidationError(f'{name}: missing or open beam shell')
                            actual = body['volume_mm3']
                            relative_error = abs(actual-expected)/expected
                            if not math.isfinite(relative_error) or relative_error > .001:
                                raise BuildValidationError(f'{name}: beam shell volume differs by {relative_error:g}')
                            checks.append({'body':name,'expected_volume_mm3':expected,'cad_volume_mm3':actual,
                                           'relative_error':relative_error,'tolerance':.001,'closed':True,'passed':True})
                        if rear := plan['beam'].get('rear_support'):
                            axle=rear['axle']; body=by_name.get('beam_rear_axle')
                            if not body or not body.get('closed') or body.get('kernel',{}).get('shells') != 1:
                                raise BuildValidationError('beam_rear_axle: missing or open axle')
                            radius=axle['diameter_mm']/2; start,end=axle['start_mm'],axle['end_mm']
                            expected=math.pi*radius*radius*axle['length_mm'];actual=body['volume_mm3']
                            relative_error=abs(actual-expected)/expected
                            bounds={'min':[start[0]-radius,start[1],start[2]-radius],
                                    'max':[start[0]+radius,end[1],start[2]+radius]}
                            error=max(abs(a-b) for edge in ('min','max') for a,b in zip(body['bbox'][edge],bounds[edge]))
                            if not math.isfinite(relative_error) or relative_error > .001 or not math.isfinite(error) or error > .01:
                                raise BuildValidationError('beam_rear_axle: volume or bounds differ from declared axle')
                            checks.append({'body':'beam_rear_axle','expected_volume_mm3':expected,'cad_volume_mm3':actual,
                                           'relative_error':relative_error,'tolerance':.001,'max_bbox_error_mm':error,'closed':True,'passed':True})
                    miter_cuts = plan.get('miter_cuts', {})
                    miter_bounds = {name:miters_cad.stock_bounds(
                        plan['geometry']['tubes'][name], cuts, plan['geometry'].get('tubing', {}).get(name),
                    ) for name,cuts in miter_cuts.items() if name in plan['geometry']['tubes']}
                    rear = plan['geometry'].get('rear_triangle') or {}
                    rear_stays = {**rear.get('stays', {}), **rear.get('bridges', {})}
                    miter_bounds.update({
                        'rear_'+role:rear_triangle_cad.miter_bounds(stay, miter_cuts['rear_'+role])
                        for role,stay in rear_stays.items() if 'rear_'+role in miter_cuts
                    })
                    members = [*plan['geometry']['tubes'].items(),
                               *((extra_tube_name(tube), tube) for tube in plan['geometry'].get('extra_tubes', []))]
                    for name,tube in members:
                        if name in (plan['geometry'].get('tubing') or {}) and name not in miter_cuts: continue
                        measured=await call('measure',{'body':name})
                        write(name+'-measure.json',measured)
                        actual=measured['total']['volume_mm3']
                        cuts = plan.get('cable_port_cuts', {}).get(name, [])
                        miters = miter_cuts.get(name, [])
                        removed = sum(cut['removed_volume_mm3'] for cut in cuts + miters)
                        expected = tube['volume_mm3'] - removed
                        if expected <= 0:
                            raise BuildValidationError(f'{name}: cuts consume the entire tube')
                        relative_error = abs(actual - expected) / expected
                        closed = all(b.get('closed') is True for b in measured['bodies'])
                        if cuts or miters:
                            topology = await miters_cad.topology_for_cuts(call, name, miters, include_cylinders=bool(cuts))
                        if miters and (not miters_cad.has_cut_faces(miters, topology) or
                                       len(measured['bodies']) != 1 or measured['bodies'][0].get('kernel', {}).get('shells') != 1):
                            raise BuildValidationError(f'{name}: miter surface topology or shell count failed')
                        if cuts:
                            failed_port = cables_cad.validate_topology(tube, cuts, topology)
                            if failed_port or len(measured['bodies']) != 1 or measured['bodies'][0].get('kernel', {}).get('shells') != 1:
                                raise BuildValidationError(f'{name}: one-wall cable port topology failed for {failed_port or "host"}')
                        if (not math.isfinite(actual) or relative_error > .001 or not closed
                                or (miters and actual >= tube['volume_mm3'])):
                            raise BuildValidationError(f'{name}: CAD volume/closure validation failed ({relative_error=})')
                        checks.append({'body':name,'expected_volume_mm3':expected,'cad_volume_mm3':actual,
                                       'relative_error':relative_error,'tolerance':.001,'closed':closed,'passed':True})
                        if cuts:
                            checks[-1]['cable_ports'] = cuts
                            checks[-1]['cable_port_topology_passed'] = True
                        if miters:
                            checks[-1]['miter_cuts'] = miters
                            checks[-1]['miter_topology_passed'] = True
                    tapered_head = spec.head_diameters[0] != spec.head_diameters[1]
                    if miter_cuts or tapered_head:
                        volumes = {body['name']:body['volume_mm3'] for body in measurements['bodies']}
                        expected_shells = (miters_cad.mating_shells(spec, plan['geometry'], plan['miter_joints'])
                                           if miter_cuts else {'Head_tube_PROXY':miters_cad.head_volume(spec, plan['geometry'])})
                        for name, expected in expected_shells.items():
                            actual = volumes[name]
                            relative_error = abs(actual - expected) / expected
                            if not math.isfinite(relative_error) or relative_error > .001:
                                raise BuildValidationError(f'{name}: mating body volume changed')
                            checks.append({'body':name,'expected_volume_mm3':expected,'cad_volume_mm3':actual,
                                'relative_error':relative_error,'tolerance':.001,'closed':True,'passed':True})
                    checks.extend(validate_custom_tubes(plan['geometry'], measurements, excluded=miter_cuts))
                    round_end_tubes = {tubing_cad.body_name(role):tube
                        for role,tube in (plan['geometry'].get('tubing') or {}).items()
                        if role not in miter_cuts and role not in plan.get('cable_port_cuts', {})
                        and tubing_cad.round_taper_profile(tube) is not None}
                    for check in checks:
                        if check['body'] in round_end_tubes:
                            check['round_end_sections'] = await tubing_cad.verify_round_end_sections(
                                call, check['body'], round_end_tubes[check['body']])
                    sleeves = set(('seat_sleeve', 'seat_sleeve_lower')).intersection(plan['geometry'])
                    for name in sorted(sleeves):
                        checks.append(validate_seat_sleeve(name, plan['geometry'][name], measurements))
                    rear_checks = validate_rear_triangle(plan['geometry'], measurements,
                                                        miter_cuts=miter_cuts, miter_bounds=miter_bounds)
                    bridge_holes = {}
                    for check in rear_checks:
                        if hole := check.get('brake_hole'):
                            body = check['body']
                            await verify_bridge_drilling(call, body, hole, check)
                            bridge_holes[body] = hole
                        if cuts := check.get('miter_cuts'):
                            topology = await miters_cad.topology_for_cuts(call, check['body'], cuts)
                            if not miters_cad.has_cut_faces(cuts, topology):
                                raise BuildValidationError(f"{check['body']}: rear miter surface topology failed")
                            check['miter_topology_passed'] = True
                    if rear_checks:
                        topologies = {side: await call('body_topology', {'body':'rear_dropout_'+side, 'faces':'cylinders'})
                                      for side in ('left', 'drive')}
                        rear_checks.extend(validate_dropout_openings(plan['geometry']['rear_triangle'], topologies))
                    frame_checks = validate_frame_bounds(spec, plan['geometry'], measurements, miter_bounds=miter_bounds,
                                                        include_bb='power_unit' not in plan)
                    bucket_check = None
                    if bucket := plan.get('bakfiets_bucket'):
                        body = next((b for b in measurements['bodies'] if b['name'] == 'bakfiets_bucket'), None)
                        if not body or not body['closed']:
                            raise BuildValidationError('Cargo bucket is missing or not closed')
                        err = max(abs(a-b) for edge, expected in (('min',bucket['min_mm']),('max',bucket['max_mm'])) for a,b in zip(body['bbox'][edge],expected))
                        rel = abs(body['volume_mm3']-bucket['volume_mm3'])/bucket['volume_mm3']
                        if not math.isfinite(err) or err > .1 or not math.isfinite(rel) or rel > .001:
                            raise BuildValidationError('Cargo bucket bounds or volume differ')
                        bucket_check = {'body':'bakfiets_bucket','max_error_mm':err,'relative_volume_error':rel,'passed':True}
                    power_unit_checks = _validate_mechanical_bounds(plan, measurements, 'power_unit')
                    wheel_checks = validate_wheel_bounds(plan['assembly'], measurements) if 'assembly' in plan else []
                    front_end_checks = validate_front_end_bounds(plan['assembly'], measurements) if 'assembly' in plan else []
                    seating_checks = validate_seating_bounds(plan['assembly'], measurements) if 'assembly' in plan else []
                    drivetrain_checks = validate_drivetrain_bounds(plan['assembly'], measurements) if 'assembly' in plan else []
                    brake_checks = _validate_mechanical_bounds(plan['assembly'], measurements, 'brakes') if 'assembly' in plan else []
                    accessory_checks = _validate_mechanical_bounds(plan['assembly'], measurements, 'accessories') if 'assembly' in plan else []
                    fender_checks = _validate_mechanical_bounds(plan['assembly'], measurements, 'fenders') if 'assembly' in plan else []
                    pump_checks = _validate_mechanical_bounds(plan['assembly'], measurements, 'pump') if 'assembly' in plan else []
                    rack_checks = _validate_mechanical_bounds(plan['assembly'], measurements, 'rack') if 'assembly' in plan else []
                    cable_checks = _validate_mechanical_bounds(plan['assembly'], measurements, 'cables') if 'assembly' in plan else []
                    housing_checks = _validate_mechanical_bounds(plan, measurements, 'cable_housing')
                    cargo_checks = _validate_mechanical_bounds(plan['assembly'], measurements, 'cargo') if 'assembly' in plan else []
                    before_map = await cad_updates.collect_map(call,plan,folder/'plan.json')
                    if source is not None and before_map != updated_map:
                        raise BuildValidationError('Native semantic identity changed during validation')
                    await call('save',{'path':str(folder/'frame.solidcraft')})
                    await call('open', {'path':str(folder/'frame.solidcraft')})
                    native_reopened = await call('measure', {})
                    write('native-measurements.json', native_reopened)
                    single_shell_bodies = {tubing_cad.body_name(role) for role in plan['geometry'].get('tubing', {})}
                    single_shell_bodies.update(miter_cuts)
                    single_shell_bodies.update(sleeves)
                    if bucket_check: single_shell_bodies.add('bakfiets_bucket')
                    if tapered_head:
                        single_shell_bodies.add('Head_tube_PROXY')
                    if miter_cuts:
                        single_shell_bodies.update(('Head_tube_PROXY','BB_shell_PROXY'))
                    if plan['geometry'].get('rear_triangle'):
                        single_shell_bodies.update(rear_triangle_cad.expected_bodies(plan['geometry']['rear_triangle']))
                    async def verify_roundtrip(reopened, *, volume_proofs=None):
                        roundtrip = validate_step_roundtrip(measurements, reopened,
                            single_shell_bodies=single_shell_bodies, miter_bounds=miter_bounds,
                            volume_proofs=volume_proofs)
                        for check in roundtrip['body_checks']:
                            if check['body'] in round_end_tubes:
                                check['round_end_sections'] = await tubing_cad.verify_round_end_sections(
                                    call, check['step_body'], round_end_tubes[check['body']])
                            miters = miter_cuts.get(check['body'])
                            if miters:
                                topology = await miters_cad.topology_for_cuts(call, check['step_body'], miters)
                                if not miters_cad.has_cut_faces(miters, topology):
                                    raise BuildValidationError(f"{check['body']}: reopened miter topology does not match")
                                check['miter_topology_passed'] = True
                            if hole := bridge_holes.get(check['body']):
                                await verify_bridge_drilling(call, check['step_body'], hole, check)
                        return roundtrip
                    native_check = await verify_roundtrip(native_reopened)
                    after_map = await cad_updates.collect_map(call,plan,folder/'plan.json')
                    if before_map != after_map: raise BuildValidationError('Native semantic identity changed after reopening')
                    write('semantic-map.json',after_map)
                    await call('export',{'path':str(folder/'frame.step')})
                    step_path = folder/'frame.step'
                    if 'SI_UNIT(.MILLI.,.METRE.)' not in step_path.read_text(errors='replace').upper():
                        raise BuildValidationError('STEP length units are not explicitly millimetres')
                    await call('open', {'path':str(step_path)})
                    reopened = await call('measure', {})
                    write('step-measurements.json', reopened)
                    try:
                        step_check = await verify_roundtrip(reopened)
                    except StepBodyMismatch:
                        proofs = await _certify_step_straight_stays(call, plan['geometry'], measurements, reopened, miter_cuts)
                        if not proofs:
                            raise
                        step_check = await verify_roundtrip(reopened, volume_proofs=proofs)
                    validation = {'tube_checks':checks,'frame_datum_checks':frame_checks,'step_roundtrip':step_check,'native_roundtrip':native_check,'limitations':plan['limitations']}
                    if bucket_check: validation['bakfiets_bucket_check'] = bucket_check
                    if miter_cuts:
                        validation['miter_joints'] = plan['miter_joints']
                    if rear_checks:
                        validation['rear_triangle_checks'] = rear_checks
                    if wheel_checks:
                        validation['wheel_checks'] = wheel_checks
                    if front_end_checks:
                        validation['front_end_checks'] = front_end_checks
                    if seating_checks:
                        validation['seating_checks'] = seating_checks
                    if drivetrain_checks:
                        validation['drivetrain_checks'] = drivetrain_checks
                    if brake_checks:
                        validation['brake_checks'] = brake_checks
                    if accessory_checks:
                        validation['accessory_checks'] = accessory_checks
                    if fender_checks:
                        validation['fender_checks'] = fender_checks
                    if pump_checks:
                        validation['pump_checks'] = pump_checks
                    if rack_checks:
                        validation['rack_checks'] = rack_checks
                    if cable_checks:
                        validation['cable_checks'] = cable_checks
                    if plan.get('cable_housing', {}).get('routes'):
                        validation['cable_housing'] = {'routes': plan['cable_housing']['routes'],
                                                       'body_checks': housing_checks}
                    if power_unit_checks:
                        validation['power_unit_checks'] = power_unit_checks
                    if cargo_checks:
                        validation['cargo_checks'] = cargo_checks
                    write('validation.json',validation)
        for name in ['frame.solidcraft','frame.step']:
            if not (folder/name).is_file() or not (folder/name).stat().st_size:
                raise BuildValidationError(f'Missing/empty artifact {name}')
        artifact_names=['frame.solidcraft','frame.step','validation.json','interfaces.json','plan.json','semantic-map.json']
        if update_summary is not None:
            write('update-report.json', update_summary)
            artifact_names.append('update-report.json')
            (folder/'source-copy.solidcraft').unlink()
        mass = plan.get('assembly',{}).get('mass_properties')
        if mass is not None:
            write('mass-report.json',{'schema_version':1,'document_sha256':_sha256(folder/'document.json'),
                                      'engine_metadata':plan['engine_metadata'],'mass_properties':mass,
                                      **({'catalog_evidence': evidence} if evidence else {})})
            (folder/'BOM.csv').write_text(mass_bom_csv(mass, evidence),encoding='utf-8',newline='')
            artifact_names += ['mass-report.json','BOM.csv']
        manifest = {'schema_version':1, 'cad_identity_version':1, 'document_sha256':_sha256(folder/'document.json'),
                    'revision':_revision(), 'solidcraft_backend':backend_identity(), **plan['engine_metadata'],
                    'artifacts':{name:{'sha256':_sha256(folder/name), 'bytes':(folder/name).stat().st_size}
                                 for name in artifact_names},
                    'scope':'Study proxies and envelopes; not manufacturing-qualified.'}
        if plan.get('miter_joints'):
            manifest['miter_joints'] = plan['miter_joints']
        write('manifest.json',manifest)
        report={'status':'complete','directory':str(folder),'native':str(folder/'frame.solidcraft'),'step':str(folder/'frame.step'),
                'body_count':len(design.get('bodies',[])),'limitations':plan['limitations'],'warnings':plan['geometry']['warnings']}
        if plan.get('miter_joints'):
            report['miter_joints'] = plan['miter_joints']
        if update_summary is not None:
            report['update_summary'] = update_summary
            report['update_report'] = str(folder/'update-report.json')
        if mass is not None:
            report.update(mass_report=str(folder/'mass-report.json'), bom=str(folder/'BOM.csv'))
        write('status.json',report)
        return report
    except BaseException:
        write('status.json',{'status':'failed','error':'CAD generation failed. Check the local diagnostic log and retry.',
                             'directory':str(folder)})
        raise
