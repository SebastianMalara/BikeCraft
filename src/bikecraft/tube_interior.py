"""Optional interior section witness on temporary copies of a CAD bundle.

A destructive kernel split is performed only in an isolated headless session.
The original bundle is never opened for modification or saved. The result is
one section witness, not a minimum-wall certificate for the complete tube.
"""
import asyncio
import json
import math
import os
from pathlib import Path
import shutil
import tempfile

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from . import cad_updates, tubing_cad
from .diagnostics import PublicInputError
from .geometry import add, norm, scale, sub
from .solidcraft import backend_identity, decode_result


class InteriorSectionError(ValueError):
    """The bundle or the requested CAD section is unsupported or invalid."""


class InteriorSectionInputError(InteriorSectionError, PublicInputError):
    """A section selection that the caller can correct."""


def _section_spec(plan, role, fraction):
    if role not in ('top_tube', 'down_tube', 'seat_tube'):
        raise InteriorSectionInputError('Choose top_tube, down_tube or seat_tube')
    if isinstance(fraction, bool) or not isinstance(fraction, (int, float)) or not math.isfinite(fraction) or not .05 <= fraction <= .95:
        raise InteriorSectionInputError('Section fraction must be between 0.05 and 0.95')
    tube = (plan['geometry'].get('tubing') or {}).get(role)
    if (not tube or tubing_cad.round_taper_profile(tube) is None
            or role in plan.get('miter_cuts', {}) or role in plan.get('cable_port_cuts', {})):
        raise InteriorSectionInputError('Requires an uncut straight tapered round custom tube')
    length = tube['path']['length_mm']
    station = length * fraction
    left,right = next((a,b) for a,b in zip(tube['stations'],tube['stations'][1:])
                      if a['s_mm'] <= station <= b['s_mm'])
    t = (station-left['s_mm'])/(right['s_mm']-left['s_mm'])
    def value(key): return left['section'][key] + t * (right['section'][key]-left['section'][key])
    section = {'kind':'round','width_mm':value('width_mm'),'wall_mm':value('wall_mm')}
    start,end = tube['path']['points']
    axis = scale(sub(end,start), 1/length)
    center = add(start,scale(axis,station))
    def piece(first,last,first_section,last_section):
        piece_length = norm(sub(last,first))
        return {'path':{'points':[first,last],'segments':[{'kind':'line'}],'length_mm':piece_length},
                'stations':[{'s_mm':0,'section':first_section}, {'s_mm':piece_length,'section':last_section}]}
    return {'station_mm':station, 'fraction':fraction, 'center_mm':center, 'axis':axis,
            'left':piece(start,center,tube['stations'][0]['section'],section),
            'right':piece(center,end,section,tube['stations'][-1]['section'])}


async def _check_file(call, path, body, section):
    await call('open', {'path':str(path)})
    result = await call('execute', {'command':'solid.split_body', 'params':{
        'body':body,'plane':{'origin':section['center_mm'],'normal':section['axis']}}})
    created = result.get('created_bodies') or []
    if result.get('warning') or result.get('removed_bodies') or result.get('changed_bodies') != [body] or len(created) != 1:
        raise InteriorSectionError('The CAD split did not produce exactly two unambiguous bodies')
    parts = [body,created[0]]
    assigned = {}
    for name in parts:
        topology = await call('body_topology', {'body':name,'faces':'all'})
        faces = topology.get('faces',[])
        for label in ('left','right'):
            expected = section[label]['path']['points'][0 if label == 'left' else 1]
            if any(face.get('exact') is True and face.get('plane_normal') is not None
                   and norm(sub(face['centroid'],expected)) < .001 for face in faces):
                if label in assigned:
                    raise InteriorSectionError('Ambiguous split body positions')
                assigned[label] = name
    if set(assigned) != {'left','right'} or assigned['left'] == assigned['right']:
        raise InteriorSectionError('Split bodies do not preserve the expected tube ends')
    reports = {}
    for label,name in assigned.items():
        measured = await call('measure', {'body':name})
        if len(measured['bodies']) != 1 or measured['bodies'][0].get('closed') is not True or measured['bodies'][0].get('kernel',{}).get('shells') != 1:
            raise InteriorSectionError('Split created an open or disconnected tube')
        reports[label] = await tubing_cad.verify_round_end_sections(call,name,section[label])
    # The shared section appears with opposing normals on the two halves.
    return {'left':reports['left'][1], 'right':reports['right'][0], 'passed':True}


def _verified_body_mapping(validation_path, role):
    try:
        validation = json.loads(validation_path.read_text())
        body = tubing_cad.body_name(role)
        mapped = {}
        for stage in ('native_roundtrip','step_roundtrip'):
            rows = [row for row in validation[stage]['body_checks']
                    if row.get('body') == body and row.get('passed') is True and row.get('closed') is True]
            if len(rows) != 1 or not isinstance(rows[0].get('step_body'), str):
                raise InteriorSectionError(f'No unambiguous verified {stage} body')
            mapped[stage] = rows[0]['step_body']
        return body, mapped
    except (OSError, KeyError, TypeError, json.JSONDecodeError) as exc:
        raise InteriorSectionError('Invalid CAD validation report') from exc


def _preflight(bundle, role, fractions):
    folder = Path(bundle).resolve()
    try:
        manifest = json.loads((folder/'manifest.json').read_text())
        source = cad_updates.verify_source(folder, manifest, backend_identity())
        sections = [_section_spec(source['plan'], role, fraction) for fraction in fractions]
    except InteriorSectionError:
        raise
    except (OSError, KeyError, TypeError, ValueError) as exc:
        raise InteriorSectionError(f'Invalid or incompatible CAD bundle: {exc}') from exc
    executable = os.environ.get('BIKECRAFT_SOLIDCRAFT_CLI') or shutil.which('solidcraft-cli')
    if not executable or not shutil.which(executable):
        raise InteriorSectionError('solidcraft-cli is unavailable')
    if not {'frame.solidcraft','frame.step','validation.json'} <= source['manifest']['artifacts'].keys():
        raise InteriorSectionError('CAD bundle has no verified validation report')
    _verified_body_mapping(folder/'validation.json', role)
    return folder, source, sections, executable


async def verify_tube_interior(bundle: Path, role: str, fraction: float = .5) -> dict:
    """Verify one normal section on native and STEP copies of a verified bundle."""
    folder, source, sections, executable = _preflight(bundle, role, [fraction])
    section = sections[0]
    with tempfile.TemporaryDirectory(prefix='bikecraft-section-') as tmp:
        copies = Path(tmp)
        for name in ('frame.solidcraft','frame.step','validation.json'):
            shutil.copyfile(folder/name,copies/name)
            if cad_updates._sha(copies/name) != source['manifest']['artifacts'][name]['sha256']:
                raise InteriorSectionError('CAD artifact changed while copying')
        body, mapped = _verified_body_mapping(copies/'validation.json', role)
        try:
            async with asyncio.timeout(120):
                async with stdio_client(StdioServerParameters(command=executable,args=['mcp','--headless','--allow-path',str(copies)])) as (r,w):
                    async with ClientSession(r,w) as session:
                        await session.initialize()
                        async def call(name,args):
                            return decode_result(await session.call_tool(name,args))
                        native = await _check_file(call,copies/'frame.solidcraft',mapped['native_roundtrip'],section)
                        step = await _check_file(call,copies/'frame.step',mapped['step_roundtrip'],section)
        except TimeoutError as exc:
            raise InteriorSectionError('CAD section verification timed out') from exc
        except ExceptionGroup as exc:
            # Station reports include the exception message. The backend can include paths or inputs.
            raise InteriorSectionError('CAD section verification failed') from exc
    return {'body':body,'fraction':fraction,'station_mm':section['station_mm'],
            'center_mm':section['center_mm'],'native':native,'step':step,
            'source_manifest_sha256':source['manifest_sha256'], 'radial_wall_tolerance_mm':.002,
            'scope':'Single split section only; not a minimum-wall proof over the tube or a structural qualification.'}


async def verify_tube_interior_stations(bundle: Path, role: str, fractions: list[float]) -> dict:
    """Collect independent local section witnesses, never a global minimum."""
    if not isinstance(fractions, list) or not 1 <= len(fractions) <= 8:
        raise InteriorSectionInputError('Choose between 1 and 8 section fractions')
    folder, source, _, _ = _preflight(bundle, role, fractions)
    if len(set(fractions)) != len(fractions):
        raise InteriorSectionInputError('Section fractions must be distinct')
    rows = []
    for fraction in fractions:
        try:
            witness = await verify_tube_interior(folder, role, fraction)
            if witness['source_manifest_sha256'] != source['manifest_sha256']:
                raise InteriorSectionError('CAD source manifest changed during checks')
            rows.append({'fraction': fraction, 'status': 'verified', 'witness': witness})
        except InteriorSectionError as exc:
            # Re-check global inputs before classifying a local kernel failure.
            _, current, _, _ = _preflight(folder, role, fractions)
            if current['manifest_sha256'] != source['manifest_sha256']:
                raise InteriorSectionError('CAD source manifest changed during checks') from exc
            rows.append({'fraction': fraction, 'status': 'unverified', 'reason': str(exc)})
    return {'body': tubing_cad.body_name(role), 'source_manifest_sha256': source['manifest_sha256'],
            'stations': rows,
            'scope': 'Independent sampled sections only; unverified stations are not measurements. No global minimum-wall proof or structural qualification.'}
