"""Nominal connectivity is a graph witness, never physical fit evidence."""
import copy
import json
import os
from pathlib import Path
import subprocess
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.models import FrameSpec
from bikecraft.solidcraft import compile_frame, decode_result

ROAD = Path('tests/fixtures/core_contract/v1/road.json')


def fixture():
    return json.loads(ROAD.read_text())


def isolated():
    document = fixture()
    document['geometry']['topology'] = {'omit_top_tube':True,'omit_down_tube':True,'extra_tubes':[]}
    return document


def add_member(doc, end='seat_tube'):
    doc['geometry']['topology']['extra_tubes'].append({'id':'link',
        'start':{'tube':'head_tube','fraction':.5},'end':{'tube':end,'fraction':.8},
        'diameter_mm':20,'wall_mm':1})
    return doc


def graph(doc):
    return native_runtime.run('frame.connectivity', {'document':doc})


def test_nominal_graph_distinguishes_isolation_reconnection_and_abstract_axle():
    standard = graph(fixture())
    assert standard['status'] == 'nominal_connected'
    assert len(standard['components']) == 1
    assert all(x['basis'] == 'simplified_rear_stay_proxy' for x in standard['members']
               if x['id'] in ('chain_left','chain_drive','seat_left','seat_drive'))
    doc = isolated()
    saved = copy.deepcopy(doc)
    separated = graph(doc)
    assert doc == saved
    assert separated['status'] == 'nominal_disconnected'
    assert ['head_tube'] in separated['components']
    assert not {'top_tube','down_tube'} & {m['id'] for m in separated['members']}
    assert 'rear_axle' in separated['abstract_datums']
    through_axle = graph(add_member(copy.deepcopy(doc), 'rear_axle'))
    assert through_axle['status'] == 'nominal_disconnected'
    assert ['extra_tube_link','head_tube'] in through_axle['components']
    assert any(x['member'] == 'extra_tube_link' and x['host'] == 'rear_axle'
               and x['host_kind'] == 'abstract_datum' for x in through_axle['anchors'])
    assert all('rear_axle' not in (link['a'],link['b']) for link in through_axle['connections'])
    joined = graph(add_member(copy.deepcopy(doc)))
    assert joined['status'] == 'nominal_connected' and len(joined['components']) == 1
    assert any(x['basis'] == 'declared_attachment' and x['a'] == 'extra_tube_link'
               and x['b'] == 'head_tube' for x in joined['connections'])
    assert 'No physical contact' in joined['scope']


def test_members_match_actual_frame_plan_and_legacy_yoke_is_not_material():
    doc = fixture()
    spec = FrameSpec.model_validate(doc['geometry'])
    plan = compile_frame(spec)
    body_names = {c['params']['body_name'] for c in plan['commands'] if 'body_name' in c['params']}
    report = graph(doc)
    assert {m['cad_body'] for m in report['members']} <= body_names
    legacy = copy.deepcopy(doc)
    legacy['geometry']['chainstay_layout'] = 'legacy_yoke'
    result = graph(legacy)
    assert result['non_material_proxies'] == [{'id':'Drive_yoke_ENVELOPE_ONLY',
                                               'basis':'clearance_envelope_not_a_frame_member'}]
    assert all('Drive_yoke_ENVELOPE_ONLY' not in c for c in result['components'])
    assert ['chain_drive'] in result['components']


def test_chained_hosts_order_and_distinct_dropout_bodies():
    doc = add_member(isolated())
    doc['geometry']['topology']['extra_tubes'].insert(0, {'id':'branch',
        'start':{'tube':'link','fraction':.4},'end':{'tube':'bb_shell','fraction':.5},
        'diameter_mm':16,'wall_mm':.8})
    first = graph(doc)
    doc['geometry']['topology']['extra_tubes'].reverse()
    assert graph(doc) == first
    rear = json.loads(Path('tests/fixtures/core_contract/v1/rear_miters.json').read_text())
    explicit = graph(rear)
    members = {m['id']:m for m in explicit['members']}
    assert {'rear_dropout_left','rear_dropout_drive','rear_seat_left','rear_seat_drive'} <= members.keys()
    assert members['rear_seat_left']['basis'] == 'declared_rear_geometry'
    plan = compile_frame(FrameSpec.model_validate(rear['geometry']))
    body_names = {c['params']['body_name'] for c in plan['commands'] if 'body_name' in c['params']}
    assert {member['cad_body'] for member in explicit['members']} <= body_names
    moved = copy.deepcopy(rear)
    moved['geometry']['rear_triangle']['stays']['chain_left']['start_offset_mm'] = [70,0,0]
    offset_graph = graph(moved)
    start, = [a for a in offset_graph['anchors'] if a['member'] == 'rear_chain_left' and a['endpoint'] == 'start']
    assert start['host_kind'] == 'abstract_datum' and start['offset_mm'] == [70,0,0]
    assert not any({edge['a'],edge['b']} == {'rear_chain_left','bb_shell'}
                   for edge in offset_graph['connections'])
    assert not any({edge['a'],edge['b']} == {'rear_chain_left','rear_dropout_left'}
                   for edge in offset_graph['connections'])
    for link in explicit['connections']:
        assert {link['a'],link['b']} != {'rear_dropout_left','rear_dropout_drive'}


@pytest.mark.asyncio
async def test_connectivity_cli_mcp_and_assembly_match(tmp_path):
    doc = add_member(isolated())
    source = tmp_path/'project.json'
    source.write_text(json.dumps(doc))
    env = {**os.environ,'PYTHONPATH':str(Path('src').resolve())}
    result = json.loads(subprocess.check_output([sys.executable,'-m','bikecraft.cli','connectivity',str(source)],
                                                 env=env,text=True))
    assert result == graph(doc)
    params = StdioServerParameters(command=sys.executable,args=['-m','bikecraft.server'],env=env)
    async with stdio_client(params) as (reader,writer), ClientSession(reader,writer) as session:
        await session.initialize()
        response = await session.call_tool('frame_connectivity', {'document':doc})
        assert not response.isError and decode_result(response) == result
    assembly = native_runtime.run('assembly.front_end', {'document':doc})['document']
    assert graph(assembly) == result
    request={'contract_version':1,'operation':'frame.connectivity','payload':{'document':doc}}
    assert reference_engine.execute(request)['errors'][0]['code'] == 'native_operation'


def test_declared_bridges_link_only_their_explicit_hosts():
    document = json.loads(Path('tests/fixtures/core_contract/v1/bridge_miters.json').read_text())
    result = graph(document)
    links = {(edge['a'],edge['b'],edge['basis']) for edge in result['connections']}
    for family in ('chain','seat'):
        for side in ('left','drive'):
            a,b = sorted((f'rear_{family}_bridge', f'rear_{family}_{side}'))
            assert (a,b,'declared_bridge_mount') in links
    assert not any(edge['a'] == 'rear_dropout_drive' and edge['b'] == 'rear_dropout_left'
                   for edge in result['connections'])


@pytest.mark.asyncio
async def test_project_connectivity_cli_mcp_preserve_each_source_graph(tmp_path):
    cases = [('frame', 'frame.connectivity', {'document': add_member(isolated())})]
    for kind, basename in (
        ('bakfiets', 'bakfiets-study-document.json'),
        ('tandem', 'tandem-study-document.json'),
        ('power_unit', 'power-unit-study-document.json'),
    ):
        portable = json.loads((Path('examples') / basename).read_text())
        options = {key: portable[key] for key in ('document', 'configuration', 'handlebar_deg')
                   if key in portable}
        cases.append((kind, f'project.{kind}', options))
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for kind, operation, options in cases:
            original = native_runtime.run(operation, options)
            source_graph = original if kind == 'frame' else original['frame_connectivity']
            assert source_graph
            expected = native_runtime.run('project.connectivity', {'kind': kind, **options})
            assert expected['graph'] == source_graph
            assert set(expected) == ({'kind', 'state', 'graph', 'nominal_graph'}
                                     if kind in ('frame', 'bakfiets', 'tandem', 'power_unit')
                                     else {'kind', 'state', 'graph'})
            spec_file = tmp_path / 'project.json'
            spec_file.write_text(json.dumps(options['document']))
            args = ['project-connectivity', str(spec_file), '--kind', kind]
            if 'configuration' in options:
                config_file = tmp_path / 'configuration.json'
                config_file.write_text(json.dumps(options['configuration']))
                args.extend(['--configuration', str(config_file)])
            if 'handlebar_deg' in options:
                args.extend(['--angle-deg', str(options['handlebar_deg'])])
            result = json.loads(subprocess.check_output(
                [sys.executable, '-m', 'bikecraft.cli', *args], env=env, text=True))
            assert result == expected
            response = await session.call_tool('project_connectivity', {'kind': kind, **options})
            assert not response.isError and decode_result(response) == expected


def test_project_connectivity_unavailable_and_rejects_misrouted_options():
    step = json.loads(Path('examples/step-through-study.json').read_text())
    # The supported step-through front frame has a tandem graph.
    supported = native_runtime.run('project.connectivity', {'kind': 'tandem', 'document': step})
    assert supported['state'] == 'available' and supported['graph']
    # A rear-axle host would point at the original bicycle axle, not the
    # relocated tandem axle, so that front frame stays out of scope.
    step['topology']['extra_tubes'][0]['end']['tube'] = 'rear_axle'
    result = native_runtime.run('project.connectivity', {'kind': 'tandem', 'document': step})
    assert result == {'kind': 'tandem', 'state': 'unavailable', 'graph': None,
                      'nominal_graph': None}
    for options, path in (
        ({'kind': 'unknown'}, '/payload/kind'),
        ({'kind': 'frame', 'configuration': {}}, '/payload/configuration'),
        ({'kind': 'tandem', 'handlebar_deg': 0}, '/payload/handlebar_deg'),
        ({'kind': 'bakfiets', 'handlebar_deg': 71}, '/payload/handlebar_deg'),
    ):
        request = {'contract_version': 1, 'operation': 'project.connectivity',
                   'payload': {'document': fixture(), **options}}
        result = native_runtime.execute(request)
        assert not result['ok'] and result['errors'][0]['path'] == path


@pytest.mark.asyncio
async def test_project_connectivity_reads_saved_studies_through_cli_and_mcp(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)

    def cli(path, *options):
        return subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'project-connectivity',
                               str(path), *options], env=env, text=True, capture_output=True)

    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for name, kind in (('bakfiets', 'bakfiets'), ('tandem', 'tandem'), ('power-unit', 'power_unit')):
            path = Path('examples') / f'{name}-study-document.json'
            study = json.loads(path.read_text())
            payload = {key: study[key] for key in ('document', 'configuration', 'handlebar_deg') if key in study}
            source = native_runtime.run('project.connectivity', {'kind': kind, **payload})
            assert source['state'] == 'available'
            output = cli(path)
            assert output.returncode == 0 and json.loads(output.stdout) == source
            response = await session.call_tool('project_connectivity', {'document': study})
            assert not response.isError and decode_result(response) == source

        assert json.loads(cli(path, '--kind', 'power_unit').stdout) == source
        config = tmp_path / 'configuration.json'
        config.write_text('{}')
        for options, message in (
            (('--kind', 'tandem'), 'does not match'),
            (('--configuration', str(config)), 'remove overrides'),
            (('--angle-deg', '0'), 'remove overrides'),
        ):
            output = cli(path, *options)
            assert output.returncode == 2 and message in output.stderr and not output.stdout
        for arguments, message in (
            ({'kind': 'tandem'}, 'does not match'),
            ({'configuration': {}}, 'remove overrides'),
            ({'handlebar_deg': 0}, 'remove overrides'),
        ):
            response = await session.call_tool('project_connectivity', {'document': study, **arguments})
            assert response.isError and message in response.content[0].text

        # The portable parser must reject a field that a raw solve would default.
        invalid = copy.deepcopy(study)
        del invalid['configuration']['rotation_deg']
        invalid_path = tmp_path / 'incomplete.json'
        invalid_path.write_text(json.dumps(invalid))
        output = cli(invalid_path)
        assert output.returncode == 2 and 'every resolved field' in output.stderr
        response = await session.call_tool('project_connectivity', {'document': invalid})
        assert response.isError and 'every resolved field' in response.content[0].text


@pytest.mark.asyncio
async def test_project_connectivity_reads_saved_beam_reports(tmp_path):
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)

    def cli(command, path, *options):
        return subprocess.run([sys.executable, '-m', 'bikecraft.cli', command, str(path), *options],
                              env=env, text=True, capture_output=True)

    paths = sorted(Path('examples').glob('*beam*study.json'))
    assert {path.name for path in paths} == {
        'explicit-beam-study.json', 'beam-hosted-joint-study.json',
        'beam-rear-support-study.json', 'beam-plate-path-study.json',
        'beam-seatless-export-study.json',
    }
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for path in paths:
            study = json.loads(path.read_text())
            old = cli('beam-document-solve', path)
            assert old.returncode == 0, old.stderr
            beam = json.loads(old.stdout)
            assert ('rear_support' in beam) == (path.name not in ('explicit-beam-study.json','beam-seatless-export-study.json'))
            assert beam['connectivity']['head_to_bb_path'][0] == 'head_tube'
            assert beam['connectivity']['head_to_bb_path'][-1] == 'bb_shell'
            from bikecraft.nominal_graph import beam_nominal_graph
            expected = {'kind': 'beam', 'state': 'available', 'graph': beam['connectivity'],
                        'nominal_graph': beam_nominal_graph(beam)}
            output = cli('project-connectivity', path)
            assert output.returncode == 0 and json.loads(output.stdout) == expected
            reply = await session.call_tool('project_connectivity', {'document': study, 'kind': 'beam'})
            assert not reply.isError and decode_result(reply) == expected

        path = Path('examples/beam-plate-path-study.json')
        study = json.loads(path.read_text())
        configuration = tmp_path / 'options.json'
        configuration.write_text('{}')
        for options, arguments, message in (
            (('--kind', 'tandem'), {'kind': 'tandem'}, 'does not match'),
            (('--configuration', str(configuration)), {'configuration': {}}, 'remove overrides'),
            (('--angle-deg', '0'), {'handlebar_deg': 0}, 'remove overrides'),
        ):
            output = cli('project-connectivity', path, *options)
            assert output.returncode == 2 and message in output.stderr and not output.stdout
            reply = await session.call_tool('project_connectivity', {'document': study, **arguments})
            assert reply.isError and message in reply.content[0].text

        output = cli('project-connectivity', ROAD, '--kind', 'beam')
        assert output.returncode == 2 and 'requires a saved beam study' in output.stderr
        reply = await session.call_tool('project_connectivity', {'document': fixture(), 'kind': 'beam'})
        assert reply.isError and 'requires a saved beam study' in reply.content[0].text
    result = native_runtime.execute({
        'contract_version': 1, 'operation': 'project.connectivity',
        'payload': {'document': study, 'kind': 'beam'},
    })
    assert not result['ok'] and result['errors'][0]['path'] == '/payload/kind'


SPECIAL_STUDIES = (
    ('tandem-rigid', 'examples/tandem-study-document.json', 'tandem', 'front_frame'),
    ('tandem-step-through', 'examples/tandem-step-through-study-document.json', 'tandem', 'front_frame'),
    ('bakfiets-long-john', 'examples/bakfiets-study-document.json', 'bakfiets', 'base_frame'),
    ('bakfiets-bucket', 'examples/bakfiets-bucket-study-document.json', 'bakfiets', 'base_frame'),
    ('power-unit', 'examples/power-unit-study-document.json', 'power_unit', None),
    ('beam-plate-path', 'examples/beam-plate-path-study.json', 'beam', None),
)


@pytest.mark.asyncio
@pytest.mark.parametrize('label,path,kind,additive', SPECIAL_STUDIES, ids=[row[0] for row in SPECIAL_STUDIES])
async def test_saved_special_studies_preserve_direct_graph_and_additive_fields(
        label, path, kind, additive, tmp_path):
    """Every supported special fixture keeps its own graph through CLI and MCP.

    The expected value comes from the portable loader of that study, not from
    the wrapper under test. The additive tandem/cargo fields are checked for
    the shared CAD bodies they declare. This is nominal connectivity evidence,
    not physical-joint or structural validation.
    """
    from bikecraft.bakfiets_document import load_bakfiets_document
    from bikecraft.beam_study import load_beam_document
    from bikecraft.power_unit_document import load_power_unit_document
    from bikecraft.tandem_document import load_tandem_document

    loaders = {
        'bakfiets': load_bakfiets_document,
        'beam': load_beam_document,
        'power_unit': load_power_unit_document,
        'tandem': load_tandem_document,
    }
    source = Path(path)
    before = source.read_text()
    study = json.loads(before)
    _, solved = loaders[kind](study)
    field = 'connectivity' if kind == 'beam' else 'frame_connectivity'
    graph = solved[field]
    assert graph
    expected = {'kind': kind, 'state': 'available', 'graph': graph}
    if kind in ('tandem', 'bakfiets', 'power_unit'):
        payload = {key: study[key] for key in ('document', 'configuration', 'handlebar_deg')
                   if key in study}
        expected['nominal_graph'] = native_runtime.run(
            'project.connectivity', {'kind': kind, **payload})['nominal_graph']
    elif kind == 'beam':
        from bikecraft.nominal_graph import beam_nominal_graph
        expected['nominal_graph'] = beam_nominal_graph(solved)
    if additive:
        assert graph[additive]['members']
        shared = graph[f'{additive}_shared_cad_bodies']
        assert shared
        assert set(shared) <= {member['cad_body'] for member in graph[additive]['members']}

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    saved = tmp_path / 'special-study.json'
    saved.write_text(json.dumps(study))

    def cli(*options):
        return subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'project-connectivity',
                               str(saved), *options], env=env, text=True, capture_output=True)

    output = cli()
    assert output.returncode == 0 and json.loads(output.stdout) == expected
    explicit = cli('--kind', kind)
    assert explicit.returncode == 0 and json.loads(explicit.stdout) == expected
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for arguments in ({'document': study}, {'document': study, 'kind': kind}):
            reply = await session.call_tool('project_connectivity', arguments)
            assert not reply.isError and decode_result(reply) == expected
    assert source.read_text() == before


def _common_case_inputs():
    step = json.loads(Path('examples/step-through-study.json').read_text())
    tandem = json.loads(Path('examples/tandem-two-station-study.json').read_text())
    cargo = json.loads(Path('examples/bakfiets-long-john-study.json').read_text())
    return (
        ('tandem-step-through', 'tandem',
         {'document': step, 'configuration': tandem},
         {'BB_shell_PROXY', 'Bent_seat_tube_PROXY'}, 'captain_bb'),
        ('bakfiets-step-through', 'bakfiets',
         {'document': step, 'configuration': cargo, 'handlebar_deg': 32},
         {'Head_tube_PROXY'}, 'middle_top'),
    )


def _assert_common_graph(common, kind, shared, anchor):
    assert common['schema_version'] == 1 and common['topology'] == kind
    ids = [member['id'] for member in common['members']]
    assert ids == sorted(ids) and len(ids) == len(set(ids))
    assert common['status'] == 'nominal_connected' and len(common['components']) == 1
    assert 'extra_tube_traverso-basso' in ids
    assert 'top_tube' not in ids
    assert 'bucket' not in json.dumps(common) and 'tie_rod' not in json.dumps(common)
    assert 'rear_axle' in common['abstract_datums']
    assert any(anchor_row['host'] == 'rear_axle' for anchor_row in common['anchors'])
    assert not any('rear_axle' in (row['a'], row['b']) for row in common['connections'])
    assert all(row['a'] in ids and row['b'] in ids for row in common['connections'])
    for row in common['anchors']:
        assert row['member'] in ids
        if row.get('host_kind') == 'abstract_datum':
            assert row['host'] in common['abstract_datums']
        elif row.get('host_kind') == 'modeled_member':
            assert row['host'] in ids
        if 'joint_host' in row:
            assert row['joint_host']['tube'] in ids
    for group in common['anchor_groups']:
        assert set(group['members']) <= set(ids)
    assert any(group['anchor'] == anchor and len(group['members']) >= 2
               for group in common['anchor_groups'])
    for body in shared:
        matching = [member for member in common['members'] if member['cad_body'] == body]
        assert len(matching) == 1 and matching[0]['id'] == body
        assert {source['graph'] for source in matching[0]['sources']} == (
            {'tandem_front', 'tandem_stations'} if kind == 'tandem'
            else {'bakfiets_base', 'bakfiets_fixed'})


@pytest.mark.parametrize('path', [ROAD, Path('examples/open-branched-frame-study.json')],
                         ids=['road', 'open-branched'])
def test_common_nominal_graph_reuses_frame_report_without_renaming(path):
    document = json.loads(path.read_text())
    result = native_runtime.run('project.connectivity', {'kind': 'frame', 'document': document})
    common = result['nominal_graph']
    graph = result['graph']
    assert common['topology'] == 'frame'
    assert common['status'] == graph['status'] and common['components'] == graph['components']
    assert common['connections'] == graph['connections']
    assert [member['id'] for member in common['members']] == [member['id'] for member in graph['members']]
    assert all(member['sources'][0]['graph'] == 'frame' for member in common['members'])
    assert common['shared_cad_bodies'] == []
    member_ids = {member['id'] for member in common['members']}
    for row in common['anchors']:
        assert row['member'] in member_ids
        if row.get('host_kind') == 'abstract_datum':
            assert row['host'] in common['abstract_datums']
        elif row.get('host_kind') == 'modeled_member':
            assert row['host'] in member_ids
    if path.name == 'open-branched-frame-study.json':
        anchor = next(row for row in common['anchors']
                      if row['member'] == 'extra_tube_montante-ramo' and row['endpoint'] == 'end')
        assert anchor['host'] == 'extra_tube_trave-principale'


@pytest.mark.parametrize('label,kind,options,shared,anchor', _common_case_inputs(),
                         ids=[row[0] for row in _common_case_inputs()])
def test_common_nominal_graph_for_step_through_and_cargo(label, kind, options, shared, anchor):
    result = native_runtime.run('project.connectivity', {'kind': kind, **options})
    assert result['state'] == 'available' and result['graph']
    _assert_common_graph(result['nominal_graph'], kind, shared, anchor)


@pytest.mark.asyncio
async def test_common_nominal_graph_saved_studies_cli_and_mcp(tmp_path):
    cases = (
        ('examples/tandem-step-through-study-document.json', 'tandem'),
        ('examples/bakfiets-bucket-study-document.json', 'bakfiets'),
    )
    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for path, kind in cases:
            study = json.loads(Path(path).read_text())
            saved = tmp_path / 'study.json'
            saved.write_text(json.dumps(study))
            payload = {key: study[key] for key in ('document', 'configuration', 'handlebar_deg')
                       if key in study}
            expected = native_runtime.run('project.connectivity', {'kind': kind, **payload})
            output = subprocess.run([sys.executable, '-m', 'bikecraft.cli', 'project-connectivity',
                                     str(saved)], env=env, text=True, capture_output=True)
            assert output.returncode == 0
            cli = json.loads(output.stdout)
            reply = await session.call_tool('project_connectivity', {'document': study})
            assert not reply.isError
            mcp = decode_result(reply)
            assert cli == mcp == expected
            assert cli['graph'] == expected['graph']
            common = cli['nominal_graph']
            assert common['topology'] == kind and common['shared_cad_bodies']
            assert common['status'] == 'nominal_connected'
            assert 'bucket' not in json.dumps(common) and 'top_tube' not in json.dumps(common)


@pytest.mark.asyncio
async def test_common_nominal_graph_beam_and_power_unit_saved_studies(tmp_path):
    from bikecraft.beam_study import load_beam_document
    from bikecraft.nominal_graph import beam_nominal_graph
    from bikecraft.power_unit_document import load_power_unit_document

    env = {**os.environ, 'PYTHONPATH': str(Path('src').resolve())}
    params = StdioServerParameters(command=sys.executable, args=['-m', 'bikecraft.server'], env=env)

    beam_study = json.loads(Path('examples/beam-plate-path-study.json').read_text())
    _, beam_solved = load_beam_document(beam_study)
    beam_graph = beam_solved['connectivity']
    beam_common = beam_nominal_graph(beam_solved)
    assert beam_common['topology'] == 'beam' and beam_common['status'] == 'nominal_connected'
    beam_members = {member['id']: member for member in beam_common['members']}
    assert beam_members['joint:beam-knee']['kind'] == 'nominal_joint'
    assert beam_members['joint:beam-knee']['cad_body'] is None
    assert beam_members['dropout:drive']['kind'] == 'virtual_plate'
    assert beam_members['dropout:drive']['cad_body'] == 'rear_dropout_drive'
    assert beam_common['connections'] == beam_graph['connections']
    assert beam_common['paths'] == [{'name': 'head_to_bb',
                                     'members': beam_graph['head_to_bb_path']}]
    assert 'rear_axle' in beam_common['abstract_datums']
    assert 'beam_rear_axle' not in beam_members
    assert not any('rear_axle' in (edge['a'], edge['b']) for edge in beam_common['connections'])
    beam_expected = {'kind': 'beam', 'state': 'available', 'graph': beam_graph,
                     'nominal_graph': beam_common}

    power_study = json.loads(Path('examples/power-unit-study-document.json').read_text())
    _, power_solved = load_power_unit_document(power_study)
    power_graph = power_solved['frame_connectivity']
    power_expected = native_runtime.run('project.connectivity', {
        'kind': 'power_unit', 'document': power_study['document'],
        'configuration': power_study['configuration']})
    assert power_expected['graph'] == power_graph
    power_common = power_expected['nominal_graph']
    assert power_common['topology'] == 'power_unit'
    assert power_common['status'] == 'nominal_placement_only'
    assert power_common['connections'] == []
    assert {member['id'] for member in power_common['members']} == {'housing', 'battery'}
    assert 'crank_axis' in power_common['abstract_datums']
    anchors = {anchor['member']: anchor for anchor in power_common['anchors']}
    assert anchors['housing']['host'] == 'crank_axis'
    assert anchors['housing']['host_kind'] == 'abstract_datum'
    assert anchors['battery']['host'] == 'down_tube'
    assert anchors['battery']['host_kind'] == 'frame_member'
    assert 'down_tube' not in {member['id'] for member in power_common['members']}

    cases = (('beam', beam_study, beam_expected), ('power-unit', power_study, power_expected))
    async with stdio_client(params) as (reader, writer), ClientSession(reader, writer) as session:
        await session.initialize()
        for label, study, expected in cases:
            saved = tmp_path / f'{label}.json'
            saved.write_text(json.dumps(study))
            output = subprocess.run([sys.executable, '-m', 'bikecraft.cli',
                                     'project-connectivity', str(saved)], env=env,
                                    text=True, capture_output=True)
            assert output.returncode == 0, output.stderr
            cli = json.loads(output.stdout)
            reply = await session.call_tool('project_connectivity', {'document': study})
            assert not reply.isError
            mcp = decode_result(reply)
            assert cli == mcp == expected
            assert cli['graph'] == expected['graph']
